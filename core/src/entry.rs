/// A place in a text: the row and the column, both from 1. A column counts characters, not bytes
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Position {
    pub row: usize,
    pub column: usize,
}

/// One query of a file
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// the name as written, or `query 1`, `query 2` for the unnamed. In a `show` argument the
    /// unnamed are labelled by their expression
    pub label: String,
    pub name: Option<String>,
    /// the row of its header
    pub row: usize,
    /// its place among the queries of the file, in the order written
    pub index: usize,
    /// the first character after the colon of its header
    pub from: Position,
    /// just after the last character of its text that is not blank, comments included. `from` if it has none
    pub to: Position,
}
