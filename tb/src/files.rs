//! `-f <file>`: the queries a tb file holds, asked for as `@handle`.

use crate::args::Args;
use tbfile::{Problem, TbFile};

/// a query from a file, or a schedule typed on the command line
pub struct Resolved {
    pub expression: String,
    pub color: Option<(u8, u8, u8)>,
    /// the `label` of the entry, for a row
    pub title: Option<String>,
}

pub struct Files {
    pub path: String,
    pub file: TbFile,
}

impl Files {
    /// reads the file of `-f`, if there is one. A file with a layout error cannot be used
    pub fn load(args: &Args) -> Result<Option<Files>, String> {
        let Some(path) = &args.file else { return Ok(None) };
        let files = Self::read(path)?;
        if let Some(problem) = files.file.problems().first() {
            return Err(format!("{}:{}", files.path, problem.text()));
        }
        Ok(Some(files))
    }

    /// reads a file and does not look at what is wrong with it
    pub fn read(path: &str) -> Result<Files, String> {
        let text = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        let text = String::from_utf8(text).map_err(|_| format!("cannot read {path}: it is not UTF-8 text"))?;
        Ok(Files { path: path.to_string(), file: TbFile::parse(&text) })
    }

    /// `label: message`, or the message alone for an expression typed on the command line
    pub fn problem(p: &Problem) -> String {
        if p.label.is_empty() {
            p.message.clone()
        } else {
            format!("{}: {}", p.label, p.message)
        }
    }

    /// the query at `index` of `file`, read alone and then expanded, with its colour and title
    /// `prefix` is whether an error names the query: not for an expression typed on the command line
    pub fn entry(file: &TbFile, index: usize, prefix: bool) -> Result<Resolved, String> {
        let entry = file.entries()[index].clone();
        let text = file.query_at(index).unwrap_or_default();
        if text.trim().is_empty() {
            return Err(format!("{} has no expression", entry.label));
        }
        if let Some(message) = file.check_text(&text) {
            return Err(if prefix { format!("{}: {message}", entry.label) } else { message });
        }
        let expression = file.expand_entry(index).map_err(|p| if prefix { Self::problem(&p) } else { p.message.clone() })?;
        let name = entry.name.as_deref();
        Ok(Resolved {
            expression,
            color: name.and_then(|n| file.color(n)),
            title: name.and_then(|n| file.label(n)).map(str::to_string),
        })
    }
}
