use crate::color::HexColor;
use crate::finding::Finding;
use crate::keys::Keys;
use std::ops::Range;
use timeblocks_core::{Entry, Meta, Preparser, Problem};

/// A tb file: named queries and the metadata about them. The preparser reads its text; this gives the keys a meaning
#[derive(Clone)]
pub struct TbFile {
    pre: Preparser,
}

impl TbFile {
    pub fn empty() -> TbFile {
        TbFile { pre: Preparser::empty() }
    }

    /// reads a file. It never fails: what is wrong with it is in `problems` and `lint`
    pub fn parse(text: &str) -> TbFile {
        TbFile { pre: Preparser::parse(text) }
    }

    /// reads the text of a `show` argument. Text before the first header is a query too, and an
    /// unnamed query is labelled by its expression
    pub fn parse_arg(text: &str) -> TbFile {
        TbFile { pre: Preparser::parse_inline(text) }
    }

    /// adds the queries of `other`, such as a `show` argument, and returns where they are. A name
    /// defined in both is an error
    pub fn merge(&mut self, other: TbFile) -> Result<Range<usize>, String> {
        self.pre.merge(other.pre)
    }

    /// the errors in the layout of the file. A file with any cannot be used
    pub fn problems(&self) -> Vec<Finding> {
        self.pre.problems().iter().map(|p| Finding::error(p.row, &p.label, p.message.clone())).collect()
    }

    pub fn entries(&self) -> Vec<&Entry> {
        self.pre.entries()
    }

    pub fn entry(&self, label: &str) -> Option<&Entry> {
        self.pre.entry(label)
    }

    /// the text of an entry, with its comments replaced by spaces and its references as written
    pub fn query(&self, label: &str) -> Option<String> {
        self.pre.query(label)
    }

    /// the text of the entry at `index`, as `query`
    pub fn query_at(&self, index: usize) -> Option<String> {
        self.pre.query_at(index)
    }

    /// the colour set with `@handle.color: #RGB` or `#RRGGBB`, the last one written
    pub fn color(&self, label: &str) -> Option<(u8, u8, u8)> {
        HexColor::parse(self.pre.meta(label, "color")?.0)
    }

    /// the text set with `@handle.label: On Call`, the last one written. `show` names the row by it
    pub fn label(&self, label: &str) -> Option<&str> {
        self.pre.meta(label, "label").map(|(v, _)| v).filter(|v| !v.is_empty())
    }

    /// every metadata line, in the order written. A file setting has an empty name
    pub fn metas(&self) -> &[Meta] {
        self.pre.metas()
    }

    /// the keys set for a query, or for the set with a blank name, in the order first written
    pub fn keys(&self, name: &str) -> Vec<String> {
        self.pre.keys(name)
    }

    /// the last value written for a key of a query, or of the set with a blank name
    pub fn value(&self, name: &str, key: &str) -> Option<&str> {
        self.pre.value(name, key)
    }

    /// the last value written for a file setting, `@.key: value`, and its row
    pub fn setting(&self, key: &str) -> Option<(&str, usize)> {
        self.pre.meta("", key)
    }

    /// the query a command uses when given the file and no schedule: the one `@.primary` names,
    /// else the first. None for a file with no queries
    pub fn primary(&self) -> Option<usize> {
        let named = self.setting("primary").and_then(|(v, _)| Self::handle(v)).and_then(|name| self.pre.index_of(&name));
        named.or(if self.pre.entries().is_empty() { None } else { Some(0) })
    }

    /// the handles in `@a @b`, `@a, @b` or `@a@b`, as names: the value of `--subset` and `@.subset`
    pub fn handles(text: &str) -> Result<Vec<String>, String> {
        let bad = || format!("subset \"{}\" is not a list of @handles", text.trim());
        let separators = |c: char| c.is_whitespace() || c == ',';
        let mut pieces = text.split('@');
        // what comes before the first @ is only separators
        if !pieces.next().unwrap_or("").chars().all(separators) {
            return Err(bad());
        }
        let mut names = Vec::new();
        for piece in pieces {
            let piece = piece.trim_matches(separators);
            let plain = !piece.is_empty()
                && piece.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                && piece.chars().next().map_or(false, |c| c.is_ascii_alphabetic());
            // `@query 1`, an unnamed query of the file
            let unnamed = piece.split_once(char::is_whitespace).filter(|(word, digits)| {
                word.eq_ignore_ascii_case("query") && !digits.trim().is_empty() && digits.trim().chars().all(|c| c.is_ascii_digit())
            });
            if plain {
                names.push(piece.to_string());
            } else if let Some((_, digits)) = unnamed {
                names.push(format!("query {}", digits.trim()));
            } else {
                return Err(bad());
            }
        }
        if names.is_empty() {
            return Err(if text.trim().is_empty() { "subset is empty".to_string() } else { bad() });
        }
        Ok(names)
    }

    /// true if the text is nothing but handles, such as `@a`, `@a@b` or `@a, @b`
    pub fn is_subset(text: &str) -> bool {
        text.trim_start().starts_with('@') && Self::handles(text).is_ok()
    }

    /// the name in `@handle`, if that is all the text is
    fn handle(text: &str) -> Option<String> {
        let name = text.trim().strip_prefix('@')?;
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && name.chars().next()?.is_ascii_alphabetic() {
            Some(name.to_string())
        } else {
            None
        }
    }

    /// the query at `index` with every `@handle` in it replaced by `( that query )`
    pub fn expand_entry(&self, index: usize) -> Result<String, Problem> {
        self.pre.expand_entry(index)
    }

    /// a typed expression with every `@handle` in it expanded
    pub fn expand_text(&self, text: &str) -> Result<String, Problem> {
        self.pre.expand_text(text)
    }

    /// the message `Schedule::new` gives for an expression read alone, every `@handle` standing for `ALL`
    pub fn check_text(&self, text: &str) -> Option<String> {
        self.pre.check_text(text)
    }

    /// whether a command has `//`, or `/* */`, after a space and outside quotes
    fn has_comment(command: &str) -> bool {
        let mut quote = None;
        let mut spaced = false;
        for (at, c) in command.char_indices() {
            let rest = &command[at..];
            match quote {
                Some(open) if c == open => quote = None,
                Some(_) => {}
                None if c == '"' || c == '\'' => quote = Some(c),
                None if spaced && (rest.starts_with("//") || rest.starts_with("/*") && rest.ends_with("*/")) => return true,
                None => {}
            }
            spaced = c.is_whitespace();
        }
        false
    }

    /// everything wrong with the file, in row order: its layout, each entry read on its own, and what its keys say
    pub fn lint(&self) -> Vec<Finding> {
        let mut found: Vec<Finding> = self.pre.check().into_iter().map(|p| Finding::error(p.row, &p.label, p.message)).collect();
        for meta in self.pre.metas() {
            if meta.name.is_empty() {
                if meta.key.starts_with("x-") {
                    // an x- key is for any tool: it is never warned about
                } else if !Keys::FILE.contains(&meta.key.as_str()) {
                    found.push(Finding::warning(meta.row, "", format!("\"{}\" is not a key tb knows", meta.key)));
                } else if meta.key == "subset" {
                    match Self::handles(&meta.value) {
                        Err(message) => found.push(Finding::error(meta.row, "", message)),
                        Ok(names) => {
                            for name in names.iter().filter(|n| self.pre.index_of(n).is_none()) {
                                found.push(Finding::error(meta.row, "", format!("@{name} is not defined")));
                            }
                        }
                    }
                } else if meta.key == "column" {
                    if !["hour", "day", "week", "month", "year"].contains(&meta.value.to_lowercase().as_str()) {
                        found.push(Finding::error(meta.row, "", format!("column \"{}\" is not hour, day, week, month or year", meta.value)));
                    }
                } else if meta.key == "primary" {
                    match Self::handle(&meta.value) {
                        None => found.push(Finding::error(meta.row, "", format!("primary \"{}\" is not @handle", meta.value))),
                        Some(name) if self.pre.index_of(&name).is_none() => found.push(Finding::error(meta.row, "", format!("@{name} is not defined"))),
                        Some(_) => {}
                    }
                }
                continue;
            }
            if self.pre.index_of(&meta.name).is_none() {
                found.push(Finding::error(meta.row, "", format!("there is no query named {}", meta.name)));
            }
            if meta.key == "color" && HexColor::parse(&meta.value).is_none() {
                found.push(Finding::error(meta.row, &meta.name, format!("color \"{}\" is not #RGB or #RRGGBB", meta.value)));
            }
            if !meta.key.starts_with("x-") && !Keys::QUERY.contains(&meta.key.as_str()) {
                found.push(Finding::warning(meta.row, &meta.name, format!("\"{}\" is not a key tb knows", meta.key)));
            }
            // a hook of tbjob is a command line, so what looks like a comment goes to the shell
            if meta.key.starts_with("x-on-") && !meta.key.ends_with("-timeout") && Self::has_comment(&meta.value) {
                found.push(Finding::warning(meta.row, &meta.name, format!("{} ends in what looks like a comment, which is part of the command", meta.key)));
            }
        }
        found.sort_by_key(|f| f.row);
        found
    }
}
