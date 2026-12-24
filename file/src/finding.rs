use crate::level::Level;

/// A problem found in a file. `label` is the entry it is about, or empty for the file as a whole
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub row: usize,
    pub level: Level,
    pub label: String,
    pub message: String,
}

impl Finding {
    pub fn error(row: usize, label: &str, message: impl Into<String>) -> Finding {
        Finding { row, level: Level::Error, label: label.to_string(), message: message.into() }
    }

    pub fn warning(row: usize, label: &str, message: impl Into<String>) -> Finding {
        Finding { row, level: Level::Warning, label: label.to_string(), message: message.into() }
    }

    /// `row: error: label: message`, with no label part for the file as a whole
    pub fn text(&self) -> String {
        if self.label.is_empty() {
            format!("{}: {}: {}", self.row, self.level.word(), self.message)
        } else {
            format!("{}: {}: {}: {}", self.row, self.level.word(), self.label, self.message)
        }
    }
}
