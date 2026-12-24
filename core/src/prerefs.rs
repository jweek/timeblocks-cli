/// Finds the `@handle` references in a line of text
pub struct Refs;

impl Refs {
    /// the line with each `@handle` replaced by what `with` answers for the name, or the error it gives.
    /// An `@` must follow a character that is not part of a name
    pub fn replace(line: &str, mut with: impl FnMut(&str) -> Result<String, String>) -> Result<String, String> {
        let chars: Vec<char> = line.chars().collect();
        let mut out = String::with_capacity(line.len());
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            let after_name = i > 0 && (chars[i - 1].is_ascii_alphanumeric() || chars[i - 1] == '_');
            if c == '@' && !after_name {
                let mut j = i + 1;
                while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '_') {
                    j += 1;
                }
                if j == i + 1 {
                    return Err("an @ must be followed by a name".to_string());
                }
                let name: String = chars[i + 1..j].iter().collect();
                out.push_str(&with(&name)?);
                i = j;
            } else {
                out.push(c);
                i += 1;
            }
        }
        Ok(out)
    }
}
