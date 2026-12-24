//! `tb keys`, `tb get` and `tb set`: the properties of the queries and of the set.

use crate::args::{Args, Command};
use crate::files::Files;
use crate::output::Output;
use crate::property::Property;
use crate::replace::Replace;
use crate::subset::Subset;
use tbfile::{PropertyEdit, TbFile};

pub struct Properties;

impl Properties {
    pub fn run(args: &Args) -> Result<i32, String> {
        match args.command {
            Command::Set => Self::set(args),
            Command::Get => Self::get(args),
            _ if args.all => Self::all(args),
            _ => Self::keys(args),
        }
    }

    fn set(args: &Args) -> Result<i32, String> {
        let [target, value] = args.schedules.as_slice() else {
            return Err("give a property and its value, such as tb set '@call.color' '#F59E0B' -f team.tb".into());
        };
        let Some(path) = &args.file else { return Err("set writes a file: give -f <file>".into()) };
        let property = Property::parse(target)?;
        let Some(key) = &property.key else { return Err(format!("\"{target}\" names no key")) };
        Files::load(args)?;
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        let new = PropertyEdit::apply(&text, &property.name, key, value)?;
        if new != text {
            Replace::write(path, &new)?;
        }
        Ok(0)
    }

    fn get(args: &Args) -> Result<i32, String> {
        let (property, source) = Self::target(args, "tb get '@call.label' -f team.tb")?;
        let Some(key) = &property.key else { return Err("get needs a key, such as '@call.label'".into()) };
        let handle = Self::handle(&source, &property.name)?;
        let value = source.value(&property.name, key);
        if args.json {
            let text = |v: Option<&str>| v.map_or("null".to_string(), Output::quote);
            println!("{{\"handle\": {}, \"key\": {}, \"value\": {}}}", text(handle.as_deref()), Output::quote(key), text(value));
        } else if let Some(value) = value {
            println!("{value}");
        }
        Ok(if value.is_some() { 0 } else { 1 })
    }

    fn keys(args: &Args) -> Result<i32, String> {
        let (property, source) = Self::target(args, "tb keys '@call' -f team.tb")?;
        if property.key.is_some() {
            return Err("keys takes a query or '@.', with no key".into());
        }
        let handle = Self::handle(&source, &property.name)?;
        let keys = source.keys(&property.name);
        if args.json {
            let list = keys.iter().map(|k| Output::quote(k)).collect::<Vec<_>>().join(", ");
            println!("{{\"handle\": {}, \"keys\": [{list}]}}", handle.as_deref().map_or("null".to_string(), Output::quote));
        } else {
            keys.iter().for_each(|k| println!("{k}"));
        }
        Ok(0)
    }

    /// the set, then each query in the order of the source
    fn all(args: &Args) -> Result<i32, String> {
        let source = Self::source(args, &args.schedules)?;
        let object = |name: &str| {
            let pairs: Vec<String> = source.keys(name).iter().map(|k| format!("{}: {}", Output::quote(k), Output::quote(source.value(name, k).unwrap_or("")))).collect();
            format!("{{{}}}", pairs.join(", "))
        };
        if args.json {
            let queries: Vec<String> = source
                .entries()
                .iter()
                .map(|entry| {
                    let name = entry.name.as_deref();
                    let handle = name.map_or("null".to_string(), Output::quote);
                    let label = name.and_then(|n| source.label(n)).unwrap_or(&entry.label);
                    let properties = name.map_or("{}".to_string(), object);
                    format!("{{\"handle\": {handle}, \"label\": {}, \"properties\": {properties}}}", Output::quote(label))
                })
                .collect();
            println!("{{\"set\": {}, \"queries\": [{}]}}", object(""), queries.join(", "));
        } else {
            source.keys("").iter().for_each(|k| println!("@.{k}"));
            for name in source.entries().iter().filter_map(|e| e.name.as_deref()) {
                source.keys(name).iter().for_each(|k| println!("@{name}.{k}"));
            }
        }
        Ok(0)
    }

    /// the property asked for, and the source after it on the line
    fn target(args: &Args, example: &str) -> Result<(Property, TbFile), String> {
        let Some((first, rest)) = args.schedules.split_first() else { return Err(format!("say what to read, such as {example}")) };
        Ok((Property::parse(first)?, Self::source(args, rest)?))
    }

    /// the queries and properties of `-f` and of the text given
    fn source(args: &Args, texts: &[String]) -> Result<TbFile, String> {
        if args.file.is_none() && texts.is_empty() {
            return Err("give a file with -f, or the text".into());
        }
        let mut source = Files::load(args)?.map(|f| f.file).unwrap_or_else(TbFile::empty);
        for text in texts {
            let text = if text == "-" { Subset::standard_input()? } else { text.clone() };
            let part = TbFile::parse_arg(&text);
            if let Some(problem) = part.problems().first() {
                return Err(problem.text());
            }
            source.merge(part)?;
        }
        Ok(source)
    }

    /// the name of the query as its header writes it, None for the set
    fn handle(source: &TbFile, name: &str) -> Result<Option<String>, String> {
        if name.is_empty() {
            return Ok(None);
        }
        source.entry(name).and_then(|e| e.name.clone()).map(Some).ok_or(format!("there is no query named {name}"))
    }
}
