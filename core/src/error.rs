use std::fmt;

/// where a problem is in the schedule text. Rows and columns start at 1
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pos {
    pub row: i64,
    pub col_start: i64,
    pub col_end: i64,
}

/// A schedule text that is not valid. `message` is the message of the JavaScript `TBParseError`
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    pub row: usize,
    pub col_start: usize,
    pub col_end: usize,
}

impl ParseError {
    /// Makes a ParseError from a message that ends with "row:1, col:3-5" or "row:1, col:3".
    /// A message without a position gets the fallback instead. The last position in the message counts.
    pub fn from_message(message: String, fallback: Pos) -> ParseError {
        let found = last_position(&message);
        let pos = found.unwrap_or(fallback);
        ParseError {
            message,
            row: pos.row.max(0) as usize,
            col_start: pos.col_start.max(0) as usize,
            col_end: pos.col_end.max(0) as usize,
        }
    }
}

/// the last match of /row:(\d+), col:(\d+)(?:-(\d+))?/g
fn last_position(message: &str) -> Option<Pos> {
    let b = message.as_bytes();
    let digits = |from: usize| -> usize {
        let mut i = from;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut last = None;
    let mut i = 0;
    while i < b.len() {
        if message[i..].starts_with("row:") {
            let r0 = i + 4;
            let r1 = digits(r0);
            if r1 > r0 && message[r1..].starts_with(", col:") {
                let c0 = r1 + 6;
                let c1 = digits(c0);
                if c1 > c0 {
                    let mut end = c1;
                    let mut col_end = None;
                    if c1 < b.len() && b[c1] == b'-' {
                        let e1 = digits(c1 + 1);
                        if e1 > c1 + 1 {
                            col_end = message[c1 + 1..e1].parse::<i64>().ok();
                            end = e1;
                        }
                    }
                    let row = message[r0..r1].parse::<i64>().unwrap_or(0);
                    let col_start = message[c0..c1].parse::<i64>().unwrap_or(0);
                    last = Some(Pos { row, col_start, col_end: col_end.unwrap_or(col_start) });
                    i = end;
                    continue;
                }
            }
        }
        i += 1;
    }
    last
}

/// A query that is over a limit: too many steps, or too many ticks
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LimitError {
    pub message: String,
    pub limit: u64,
}

/// Every error the library gives
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// the schedule text is not valid
    Parse(ParseError),
    /// a query needed more steps or ticks than it was allowed
    Limit(LimitError),
    /// a bad argument, such as a time zone that is not known or a zero `within`
    Argument(String),
}

impl Error {
    pub fn message(&self) -> &str {
        match self {
            Error::Parse(e) => &e.message,
            Error::Limit(e) => &e.message,
            Error::Argument(m) => m,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for Error {}

impl From<LimitError> for Error {
    fn from(e: LimitError) -> Error {
        Error::Limit(e)
    }
}

impl From<ParseError> for Error {
    fn from(e: ParseError) -> Error {
        Error::Parse(e)
    }
}
