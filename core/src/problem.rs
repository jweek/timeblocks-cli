/// What is wrong in a text: the query that holds it (empty for the text as a whole), the row, and what is wrong
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub label: String,
    pub row: usize,
    pub message: String,
}

impl Problem {
    pub fn new(label: &str, row: usize, message: impl Into<String>) -> Problem {
        Problem { label: label.to_string(), row, message: message.into() }
    }
}
