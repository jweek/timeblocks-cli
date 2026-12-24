//! `@name.key`, `@.key`, `@name` or `@.`, as typed.

/// a query or the set, and perhaps one of its keys
pub struct Property {
    /// blank for the set
    pub name: String,
    /// lower case
    pub key: Option<String>,
}

impl Property {
    pub fn parse(text: &str) -> Result<Property, String> {
        let bad = || format!("\"{text}\" is not @name, @name.key, @. or @.key");
        let rest = text.trim().strip_prefix('@').ok_or_else(bad)?;
        let (name, key) = match rest.split_once('.') {
            Some((name, key)) => (name, Some(key).filter(|k| !k.is_empty())),
            None => (rest, None),
        };
        let named = name.chars().next().map_or(false, |c| c.is_ascii_alphabetic()) && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        let set = name.is_empty() && rest.starts_with('.');
        if !(named || set) || key.map_or(false, |k| !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
            return Err(bad());
        }
        Ok(Property { name: name.to_string(), key: key.map(str::to_lowercase) })
    }
}
