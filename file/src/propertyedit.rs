use timeblocks_core::{Meta, Preparser};

/// One property set in the text of a tb file. Only its line changes, or one line is added
pub struct PropertyEdit;

impl PropertyEdit {
    /// `handle` is a query's name, blank for the set. The checks are those of `Preparser::set_value`
    pub fn apply(text: &str, handle: &str, key: &str, value: &str) -> Result<String, String> {
        let mut file = Preparser::parse(text);
        file.set_value(handle, key, value)?;
        let name = handle.trim().trim_start_matches('@').to_lowercase();
        let key = key.trim().to_lowercase();
        let value = value.trim();
        let before = Preparser::parse(text);
        let lines: Vec<&str> = text.split_inclusive('\n').collect();
        if let Some((_, row)) = before.meta(&name, &key) {
            return Ok(Self::changed(&lines, row, value));
        }

        let written = before.index_of(&name).and_then(|i| before.entries()[i].name.clone()).unwrap_or_default();
        let line = if value.is_empty() { format!("@{written}.{key}:") } else { format!("@{written}.{key}: {value}") };
        if let Some(last) = before.metas().iter().filter(|m| m.name == name).map(|m: &Meta| m.row).max() {
            return Ok(Self::added(&lines, last, &line));
        }
        let Some(index) = before.index_of(&name) else { return Ok(Self::added(&lines, lines.len(), &line)) };
        // after the last line of the query, and past a comment that is still open there: a line in one is not read
        for row in before.last_row(index).unwrap_or(lines.len())..=lines.len() {
            let candidate = Self::added(&lines, row, &line);
            if Preparser::parse(&candidate).meta(&name, &key).is_some() {
                return Ok(candidate);
            }
        }
        Err(format!("there is no place for a line after @{written}"))
    }

    /// the line at `row` with a new value: what is before the value and after it stays
    fn changed(lines: &[&str], row: usize, value: &str) -> String {
        let whole = lines[row - 1];
        let content = whole.trim_end_matches(['\r', '\n']);
        let colon = content.find(':').map_or(content.len(), |i| i + 1);
        let (head, rest) = content.split_at(colon);
        let old = rest.trim();
        let (lead, tail) = if old.is_empty() {
            (if value.is_empty() { rest } else { " " }, "")
        } else {
            let start = rest.len() - rest.trim_start().len();
            (&rest[..start], &rest[start + old.len()..])
        };
        let new = format!("{head}{lead}{value}{tail}{}", &whole[content.len()..]);
        let mut out: String = lines[..row - 1].concat();
        out.push_str(&new);
        out.push_str(&lines[row..].concat());
        out
    }

    /// `line` as a new line after `row`, with the line ending of the file
    fn added(lines: &[&str], row: usize, line: &str) -> String {
        let windows = lines.iter().any(|l| l.ends_with("\r\n"));
        let ending = if windows { "\r\n" } else { "\n" };
        let mut out: String = lines[..row].concat();
        // the last line of a file may have no ending, and then the new last line has none either
        let open = !out.trim_start_matches('\u{feff}').is_empty() && !out.ends_with('\n');
        if open {
            out.push_str(ending);
            out.push_str(line);
        } else {
            out.push_str(line);
            out.push_str(ending);
        }
        out.push_str(&lines[row..].concat());
        out
    }
}
