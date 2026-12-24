//! What a method works on: the queries of `-f` and of the arguments, and which of them are asked for.

use crate::args::Args;
use crate::files::Files;
use std::io::Read;
use tbfile::TbFile;

/// one query a method works on
pub struct Query {
    /// the name of the query, if it has one
    pub handle: Option<String>,
    /// what names it in output: its `label`, else its name, else its text
    pub label: String,
    /// the query with its references expanded
    pub expression: String,
    pub color: Option<(u8, u8, u8)>,
    /// the name an error is given under, for a query that has one
    pub prefix: Option<String>,
}

pub struct Subset {
    pub list: Vec<Query>,
    /// the queries of the file and of the arguments, and the settings of both
    pub source: TbFile,
}

impl Subset {
    /// reads `-f` and the arguments and picks the subset by its rules
    pub fn resolve(args: &Args) -> Result<Subset, String> {
        let files = Files::load(args)?;
        let mut source = files.as_ref().map(|f| f.file.clone()).unwrap_or_else(TbFile::empty);
        let file_count = source.entries().len();

        // the handles listed by --subset (true) and by arguments that are only handles (false)
        let mut listed: Vec<(String, bool)> = Vec::new();
        if let Some(text) = &args.subset {
            for name in TbFile::handles(text).map_err(|e| format!("--{e}"))? {
                listed.push((name, true));
            }
        }
        let mut inline: Vec<usize> = Vec::new();
        for argument in &args.schedules {
            let text = if argument == "-" { Self::standard_input()? } else { argument.clone() };
            if TbFile::is_subset(&text) {
                for name in TbFile::handles(&text)? {
                    listed.push((name, false));
                }
                continue;
            }
            if ["and", "or", "not"].contains(&text.trim().to_lowercase().as_str()) {
                return Err("give the schedule as one argument, in quotes".into());
            }
            let part = TbFile::parse_arg(&text);
            if let Some(problem) = part.problems().first() {
                return Err(problem.text());
            }
            inline.extend(source.merge(part)?);
        }

        if args.all && !listed.is_empty() {
            return Err("--all and --subset cannot be used together".into());
        }
        let indices: Vec<usize> = if args.all {
            if files.is_none() {
                return Err("--all needs a file: give -f <file>".into());
            }
            (0..source.entries().len()).collect()
        } else if !listed.is_empty() {
            Self::named(&source, &files, &listed)?
        } else if !inline.is_empty() {
            inline
        } else if let Some(files) = &files {
            match source.setting("subset") {
                Some((text, _)) => {
                    let names = TbFile::handles(text).map_err(|e| format!("@.{e}"))?;
                    let names: Vec<(String, bool)> = names.into_iter().map(|n| (n, false)).collect();
                    Self::named(&source, &Some(Files { path: files.path.clone(), file: files.file.clone() }), &names)?
                }
                None => vec![source.primary().ok_or(format!("{} has no queries", files.path))?],
            }
        } else {
            return Err("give a schedule, such as tb check 'DW(mon-fri)'".into());
        };

        let mut list = Vec::new();
        for index in indices {
            let entry = source.entries()[index].clone();
            // an expression typed on the command line is not named in its errors
            let typed = index >= file_count && entry.name.is_none();
            let resolved = Files::entry(&source, index, !typed)?;
            let label = resolved.title.clone().or(entry.name.clone()).unwrap_or(entry.label.clone());
            list.push(Query { handle: entry.name.clone(), label, expression: resolved.expression, color: resolved.color, prefix: if typed { None } else { Some(entry.label) } });
        }
        Ok(Subset { list, source })
    }

    /// the indices of the queries a list of handles names, in order, each once
    fn named(source: &TbFile, files: &Option<Files>, names: &[(String, bool)]) -> Result<Vec<usize>, String> {
        let mut indices: Vec<usize> = Vec::new();
        for (name, option) in names {
            let Some(entry) = source.entry(name) else {
                return Err(match files {
                    None if *option => "--subset needs a file: give -f <file>".to_string(),
                    None => format!("@{name} needs a file: give -f <file>"),
                    Some(files) => format!("there is no query named {name} in {}", files.path),
                });
            };
            if !indices.contains(&entry.index) {
                indices.push(entry.index);
            }
        }
        Ok(indices)
    }

    /// read once and kept: a watch resolves its queries again for every drawing
    pub fn standard_input() -> Result<String, String> {
        static TEXT: std::sync::OnceLock<Result<String, String>> = std::sync::OnceLock::new();
        TEXT.get_or_init(|| {
            let mut text = String::new();
            std::io::stdin().read_to_string(&mut text).map(|_| text).map_err(|e| format!("cannot read standard input: {e}"))
        })
        .clone()
    }

    /// the queries of the subset as one expression, on at any second one of them is on
    pub fn union(&self) -> String {
        if self.list.len() == 1 {
            return self.list[0].expression.clone();
        }
        self.list.iter().map(|t| format!("( {} )", t.expression)).collect::<Vec<_>>().join(" OR ")
    }

    /// the name an error is given under when one named query is the whole subset
    pub fn only_prefix(&self) -> Option<&str> {
        match self.list.as_slice() {
            [one] => one.prefix.as_deref(),
            _ => None,
        }
    }
}
