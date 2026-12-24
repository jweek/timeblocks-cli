use crate::entry::{Entry, Position};
use crate::meta::Meta;
use crate::prerefs::Refs;
use crate::prescanner::Scanner;
use crate::problem::Problem;
use crate::schedule::Schedule;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// the most characters a query may have once its references are expanded
const LIMIT: usize = 100_000;

/// the lines of one entry, each with the row it was written on, with comments replaced by spaces
#[derive(Clone)]
struct Body {
    entry: Entry,
    lines: Vec<(usize, String)>,
}

impl Body {
    fn text(&self) -> String {
        self.lines.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join("\n")
    }
}

/// The text of a tb file or of a typed expression, split into its queries and its metadata. A query is plain text
/// that a `Schedule` reads
#[derive(Clone)]
pub struct Preparser {
    bodies: Vec<Body>,
    metas: Vec<Meta>,
    /// the errors in the layout of the text, which stop it being used
    problems: Vec<Problem>,
}

impl Preparser {
    pub fn empty() -> Preparser {
        Preparser { bodies: Vec::new(), metas: Vec::new(), problems: Vec::new() }
    }

    /// reads a file. It never fails: what is wrong with it is in `problems` and `check`
    pub fn parse(text: &str) -> Preparser {
        Self::read(text, false)
    }

    /// reads typed text. Text before the first header is a query too, and an unnamed query is labelled by its
    /// expression
    pub fn parse_inline(text: &str) -> Preparser {
        Self::read(text, true)
    }

    fn read(text: &str, inline: bool) -> Preparser {
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let mut file = Preparser::empty();
        let mut scanner = Scanner::new();
        let mut unnamed = 0;
        let mut complained = false;
        for (index, raw) in text.split('\n').enumerate() {
            let row = index + 1;
            let line = raw.strip_suffix('\r').unwrap_or(raw);
            if !scanner.in_comment() {
                if let Some(meta) = Meta::read(line, row) {
                    file.metas.push(meta);
                    continue;
                }
            }
            let stripped = scanner.strip(line, row);
            let trimmed = stripped.trim();
            if let Some(message) = Self::line_error(trimmed) {
                file.problems.push(Problem::new("", row, message));
                continue;
            }
            let heads = match Self::headers(&stripped) {
                Ok(heads) => heads,
                Err(message) => {
                    file.problems.push(Problem::new("", row, message));
                    continue;
                }
            };
            let first = heads.first().map(|h| h.0).unwrap_or(stripped.len());
            // columns count characters, and the stripped line has as many as the line
            let chars: Vec<char> = line.chars().collect();
            let column = |byte: usize| stripped[..byte].chars().count();
            // the column after the last character of the line from `a` to `b` that is not blank, in the line as written
            let end_of = |a: usize, b: usize| -> Option<usize> {
                let (a, b) = (column(a), column(b));
                (a..b).rev().find(|&i| !chars[i].is_whitespace()).map(|i| i + 2)
            };
            // the text before a header belongs to the entry before it, unless it is blank
            if heads.is_empty() || !stripped[..first].trim().is_empty() {
                file.push_text(row, &stripped[..first], end_of(0, first), inline, &mut complained);
            }
            for (k, (_, after, name)) in heads.iter().enumerate() {
                let label = match name {
                    Some(name) => name.clone(),
                    None => {
                        unnamed += 1;
                        format!("query {unnamed}")
                    }
                };
                let index = file.bodies.len();
                let from = Position { row, column: column(*after) + 1 };
                file.bodies.push(Body { entry: Entry { label, name: name.clone(), row, index, from, to: from }, lines: Vec::new() });
                let stop = heads.get(k + 1).map(|h| h.0).unwrap_or(stripped.len());
                let rest = &stripped[*after..stop];
                if !rest.trim().is_empty() {
                    file.push_text(row, rest, end_of(*after, stop), inline, &mut complained);
                }
            }
        }
        if let Some(row) = scanner.unclosed() {
            file.problems.push(Problem::new("", row, "a /* comment is never closed"));
        }
        if inline {
            for body in file.bodies.iter_mut().filter(|b| b.entry.name.is_none()) {
                let text = body.lines.iter().map(|(_, l)| l.as_str()).collect::<Vec<_>>().join(" ");
                body.entry.label = text.split_whitespace().collect::<Vec<_>>().join(" ");
            }
        }
        file.check_names();
        file
    }

    /// an `@` line that is neither a header, metadata nor part of a query
    fn line_error(trimmed: &str) -> Option<String> {
        let rest = trimmed.strip_prefix('@')?;
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let (name, tail) = (&rest[..end], &rest[end..]);
        if tail.trim().is_empty() {
            return Some(format!("a header needs a colon: @{name}:"));
        }
        let letter = name.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false);
        if name.is_empty() && tail.starts_with('.') {
            return Some("a setting line is @.key: value".to_string());
        }
        if letter && tail.starts_with('.') {
            return Some("a metadata line is @handle.key: value".to_string());
        }
        None
    }

    /// the headers of a line: where each starts, where its text starts, and its name (None for `@:`)
    fn headers(line: &str) -> Result<Vec<(usize, usize, Option<String>)>, String> {
        let bytes: Vec<(usize, char)> = line.char_indices().collect();
        let mut found = Vec::new();
        let mut i = 0;
        while i < bytes.len() {
            let (at, c) = bytes[i];
            if c == '@' && (i == 0 || bytes[i - 1].1.is_whitespace()) {
                let mut j = i + 1;
                while j < bytes.len() && (bytes[j].1.is_ascii_alphanumeric() || bytes[j].1 == '_') {
                    j += 1;
                }
                if j < bytes.len() && bytes[j].1 == ':' {
                    let name: String = bytes[i + 1..j].iter().map(|b| b.1).collect();
                    if !name.is_empty() && !name.chars().next().map(|c| c.is_ascii_alphabetic()).unwrap_or(false) {
                        return Err(format!("a name starts with a letter: @{name}:"));
                    }
                    let after = bytes.get(j + 1).map(|b| b.0).unwrap_or(line.len());
                    found.push((at, after, if name.is_empty() { None } else { Some(name) }));
                    i = j + 1;
                    continue;
                }
            }
            i += 1;
        }
        Ok(found)
    }

    /// `end` is the column after the last character of the text as written that is not blank, if there is one
    fn push_text(&mut self, row: usize, text: &str, end: Option<usize>, inline: bool, complained: &mut bool) {
        if self.bodies.is_empty() {
            if text.trim().is_empty() {
                return;
            }
            if !inline {
                if !*complained {
                    *complained = true;
                    self.problems.push(Problem::new("", row, "an expression comes before the first header: start a query with @handle:"));
                }
                return;
            }
            let from = Position { row, column: 1 };
            self.bodies.push(Body { entry: Entry { label: String::new(), name: None, row, index: self.bodies.len(), from, to: from }, lines: Vec::new() });
        }
        if let Some(body) = self.bodies.last_mut() {
            if let Some(column) = end {
                body.entry.to = Position { row, column };
            }
            body.lines.push((row, text.to_string()));
        }
    }

    fn check_names(&mut self) {
        let mut seen: Vec<(String, usize)> = Vec::new();
        for body in &self.bodies {
            if let Some(name) = &body.entry.name {
                let key = name.to_lowercase();
                if let Some((_, first)) = seen.iter().find(|(k, _)| *k == key) {
                    self.problems.push(Problem::new(
                        &body.entry.label,
                        body.entry.row,
                        format!("{} is defined twice, at rows {} and {}", body.entry.label, first, body.entry.row),
                    ));
                } else {
                    seen.push((key, body.entry.row));
                }
            }
        }
    }

    /// adds the queries of `other`, such as a `show` argument, and returns where they are. A name
    /// defined in both is an error
    pub fn merge(&mut self, other: Preparser) -> Result<Range<usize>, String> {
        let start = self.bodies.len();
        for body in &other.bodies {
            if let Some(name) = &body.entry.name {
                if self.find(name).is_some() {
                    return Err(format!("{name} is defined twice"));
                }
            }
        }
        for mut body in other.bodies {
            body.entry.index += start;
            self.bodies.push(body);
        }
        self.metas.extend(other.metas);
        self.problems.extend(other.problems);
        Ok(start..self.bodies.len())
    }

    pub fn entries(&self) -> Vec<&Entry> {
        self.bodies.iter().map(|b| &b.entry).collect()
    }

    fn find(&self, label: &str) -> Option<&Body> {
        let want = label.trim().to_lowercase();
        self.bodies.iter().find(|b| b.entry.label.to_lowercase() == want)
    }

    pub fn entry(&self, label: &str) -> Option<&Entry> {
        self.find(label).map(|b| &b.entry)
    }

    /// the text of an entry, with its comments replaced by spaces and its references as written
    pub fn query(&self, label: &str) -> Option<String> {
        self.find(label).map(|b| b.text())
    }

    /// the text of the entry at `index`, as `query`
    pub fn query_at(&self, index: usize) -> Option<String> {
        self.bodies.get(index).map(|b| b.text())
    }

    /// the row of the last line of the query at `index` that holds more than comments, else of its header
    pub fn last_row(&self, index: usize) -> Option<usize> {
        let body = self.bodies.get(index)?;
        Some(body.lines.iter().rev().find(|(_, l)| !l.trim().is_empty()).map_or(body.entry.row, |(row, _)| *row))
    }

    /// the query at `index` with every `@handle` in it replaced by `( that query )`
    pub fn expand_entry(&self, index: usize) -> Result<String, Problem> {
        let mut memo = HashMap::new();
        self.expand_index(index, &mut Vec::new(), &mut memo)
    }

    /// a typed expression with every `@handle` in it expanded
    pub fn expand_text(&self, text: &str) -> Result<String, Problem> {
        let mut scanner = Scanner::new();
        let lines: Vec<(usize, String)> = text.split('\n').enumerate().map(|(i, l)| (i + 1, scanner.strip(l.strip_suffix('\r').unwrap_or(l), i + 1))).collect();
        let mut memo = HashMap::new();
        self.expand_lines("", &lines, &mut Vec::new(), &mut memo)
    }

    fn expand_index(&self, index: usize, stack: &mut Vec<usize>, memo: &mut HashMap<usize, String>) -> Result<String, Problem> {
        if let Some(done) = memo.get(&index) {
            return Ok(done.clone());
        }
        if let Some(pos) = stack.iter().position(|i| *i == index) {
            let mut cycle: Vec<usize> = stack[pos..].to_vec();
            // the same cycle reads the same from whichever query it was found from
            let low = cycle.iter().enumerate().min_by_key(|(_, i)| **i).map(|(k, _)| k).unwrap_or(0);
            cycle.rotate_left(low);
            let names: Vec<&str> = cycle.iter().chain(cycle.first()).map(|i| self.bodies[*i].entry.label.as_str()).collect();
            let head = &self.bodies[cycle[0]].entry;
            return Err(Problem { label: head.label.clone(), row: head.row, message: format!("a cycle: {}", names.join(" -> ")) });
        }
        stack.push(index);
        let body = &self.bodies[index];
        let result = self.expand_lines(&body.entry.label, &body.lines, stack, memo);
        stack.pop();
        let text = result?.trim().to_string();
        memo.insert(index, text.clone());
        Ok(text)
    }

    fn expand_lines(&self, label: &str, lines: &[(usize, String)], stack: &mut Vec<usize>, memo: &mut HashMap<usize, String>) -> Result<String, Problem> {
        let mut out = String::new();
        for (row, line) in lines {
            let problem = |message: String| Problem { label: label.to_string(), row: *row, message };
            let mut failure: Option<Problem> = None;
            let expanded = Refs::replace(line, |name| {
                let Some(index) = self.index_of(name) else { return Err(format!("@{name} is not defined")) };
                match self.expand_index(index, stack, memo) {
                    Ok(text) => Ok(format!("( {text} )")),
                    Err(p) => {
                        failure = Some(p);
                        Err(String::new())
                    }
                }
            });
            match expanded {
                Ok(text) => {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(&text);
                }
                Err(message) => return Err(failure.unwrap_or_else(|| problem(message))),
            }
            if out.len() > LIMIT {
                return Err(problem(format!("{} expands to more than {LIMIT} characters", if label.is_empty() { "the expression" } else { label })));
            }
        }
        Ok(out)
    }

    /// what `Schedule::new` makes of one query read alone, every `@handle` standing for `ALL`
    fn alone_error(lines: &[(usize, String)]) -> Option<String> {
        let text: Vec<String> = lines.iter().map(|(_, l)| Refs::replace(l, |_| Ok("ALL".to_string())).unwrap_or_else(|_| l.clone())).collect();
        Schedule::new(&text.join("\n"), "UTC").err().map(|e| e.message().to_string())
    }

    /// the message the parser gives for an expression read alone, every `@handle` standing for `ALL`
    pub fn check_text(&self, text: &str) -> Option<String> {
        let lines: Vec<(usize, String)> = text.split('\n').enumerate().map(|(i, l)| (i + 1, l.to_string())).collect();
        Self::alone_error(&lines)
    }

    /// the layout problems of the text
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    pub fn metas(&self) -> &[Meta] {
        &self.metas
    }

    /// the last value written for `@name.key: value`, and its row. A file setting, `@.key`, has the name ""
    pub fn meta(&self, name: &str, key: &str) -> Option<(&str, usize)> {
        let want = name.trim().to_lowercase();
        let m = self.metas.iter().rev().find(|m| m.name == want && m.key == key)?;
        Some((m.value.as_str(), m.row))
    }

    /// `name` as a handle: with or without the `@`, any case. Blank is the file
    fn handle_name(handle: &str) -> String {
        handle.trim().trim_start_matches('@').to_lowercase()
    }

    /// the keys set for a query, in the order first written. A blank handle gives the keys set for the file (`@.key`)
    pub fn keys(&self, handle: &str) -> Vec<String> {
        let want = Self::handle_name(handle);
        let mut keys: Vec<String> = Vec::new();
        for m in self.metas.iter().filter(|m| m.name == want) {
            if !keys.contains(&m.key) {
                keys.push(m.key.clone());
            }
        }
        keys
    }

    /// the last value written for a key of a query, or of the file for a blank handle
    pub fn value(&self, handle: &str, key: &str) -> Option<&str> {
        self.meta(&Self::handle_name(handle), &key.trim().to_lowercase()).map(|(v, _)| v)
    }

    /// sets a key of a query, or of the file for a blank handle: the last value written is replaced, else the key is added.
    /// The text this was read from is not changed. A query that is not in the file, a key that is not letters, digits, `_`
    /// and `-`, and a value of more than one line are errors
    pub fn set_value(&mut self, handle: &str, key: &str, value: &str) -> Result<(), String> {
        let name = Self::handle_name(handle);
        if !name.is_empty() && self.index_of(&name).is_none() {
            return Err(format!("@{name} is not defined"));
        }
        let key = key.trim().to_lowercase();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("a key is letters, digits, _ and -: \"{key}\""));
        }
        if value.contains('\n') || value.contains('\r') {
            return Err("a value is one line".to_string());
        }
        let value = value.trim().to_string();
        match self.metas.iter_mut().rev().find(|m| m.name == name && m.key == key) {
            Some(m) => m.value = value,
            None => self.metas.push(Meta { name, key, value, row: 0 }),
        }
        Ok(())
    }

    /// the position of the query called `name`
    pub fn index_of(&self, name: &str) -> Option<usize> {
        let want = name.to_lowercase();
        self.bodies.iter().position(|b| b.entry.name.as_ref().map(|n| n.to_lowercase()) == Some(want.clone()))
    }

    /// every problem, in row order: the layout, each query read alone, and each expansion
    pub fn check(&self) -> Vec<Problem> {
        let mut found: Vec<Problem> = self.problems.clone();
        for body in &self.bodies {
            let label = &body.entry.label;
            if body.lines.iter().all(|(_, l)| l.trim().is_empty()) {
                found.push(Problem::new(label, body.entry.row, format!("{label} has no expression")));
            } else if let Some(message) = Self::alone_error(&body.lines) {
                found.push(Problem::new(label, body.entry.row, message));
            }
        }
        let mut seen: HashSet<(String, usize, String)> = HashSet::new();
        for body in &self.bodies {
            if let Err(p) = self.expand_entry(body.entry.index) {
                if seen.insert((p.label.clone(), p.row, p.message.clone())) {
                    found.push(p);
                }
            }
        }
        if self.bodies.is_empty() && self.problems.is_empty() {
            found.push(Problem::new("", 1, "the file has no queries"));
        }
        found.sort_by_key(|f| f.row);
        found
    }
}
