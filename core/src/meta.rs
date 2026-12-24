/// A metadata line: `@handle.key: value`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Meta {
    /// lower case
    pub name: String,
    /// lower case
    pub key: String,
    /// the rest of the line, trimmed and as written
    pub value: String,
    pub row: usize,
}

impl Meta {
    /// `@handle.key: value` if the line is one
    pub fn read(line: &str, row: usize) -> Option<Meta> {
        let rest = line.trim_start().strip_prefix('@')?;
        let name_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len());
        let name = &rest[..name_end];
        // an empty name is a setting of the file: `@.primary: @john`
        if !name.is_empty() && !name.chars().next()?.is_ascii_alphabetic() {
            return None;
        }
        let rest = rest[name_end..].strip_prefix('.')?;
        let key_end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
        let key = &rest[..key_end];
        if key.is_empty() {
            return None;
        }
        let value = rest[key_end..].strip_prefix(':')?;
        Some(Meta { name: name.to_lowercase(), key: key.to_lowercase(), value: value.trim().to_string(), row })
    }
}
