use crate::error::Pos;

/// The kind of a token
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenType {
    OpenParen,
    CloseParen,
    And,
    Or,
    Not,
    Add,
    Subtract,
    ArgList,
    ArgInt,
    ArgTH,
    ArgTN,
    ArgTS,
    ArgR,
    ArgDMd,
    ArgDYmd,
    ArgDwRange,
    ArgDmRange,
    ArgRdmRange,
    ArgHRange,
    ArgNRange,
    ArgYRange,
    ArgMRange,
    ArgSRange,
    ArgTRangeHH,
    ArgTRangeHN,
    ArgTRangeHS,
    ArgTRangeNH,
    ArgTRangeNN,
    ArgTRangeNS,
    ArgTRangeSH,
    ArgTRangeSN,
    ArgTRangeSS,
    ArgDRangeMd,
    ArgDRangeYmd,
    BlockS,
    BlockN,
    BlockH,
    BlockT,
    BlockDw,
    BlockDm,
    BlockRdm,
    BlockD,
    BlockM,
    BlockY,
    BlockR,
    BlockAll,
    BlockNone,
}

/// the day, month and year of a date as written. A part that is absent is None. A part that is
/// text but not a number is NaN, as JavaScript's `parseInt` gives
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DateParts {
    pub d: Option<f64>,
    pub m: Option<f64>,
    pub y: Option<f64>,
}

/// a length of time as written: a count and the seconds of its unit
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValueUnits {
    pub value: i64,
    pub units: i64,
}

/// the arguments of an R block
#[derive(Clone, Debug, PartialEq)]
pub struct RArgs {
    pub interval: ValueUnits,
    pub duration: ValueUnits,
    pub start_date: DateParts,
    /// the time as written, "" if there is none
    pub start_time: String,
    pub count: i64,
}

/// Where the text of a converted T or D block is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SourceSpan {
    pub row: i64,
    pub col_start: i64,
    pub col_end: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum TokenData {
    None,
    /// the name of a block
    Block(String),
    /// the text of an argument
    Arg(String),
    /// the two ends of a range argument, as text
    Range { lhs: String, rhs: String },
    Date(DateParts),
    DateRange { lhs: DateParts, rhs: DateParts },
    R(RArgs),
    Args(Vec<Token>),
    /// an open parenthesis that stands for a T or D block that was converted
    Converted(SourceSpan),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Token {
    pub ty: TokenType,
    pub data: TokenData,
    pub pos: Pos,
}

impl Token {
    pub fn new(ty: TokenType, data: TokenData, pos: Pos) -> Token {
        Token { ty, data, pos }
    }

    pub fn plain(ty: TokenType, pos: Pos) -> Token {
        Token { ty, data: TokenData::None, pos }
    }

    /// the text of an argument or block name
    pub fn text(&self) -> &str {
        match &self.data {
            TokenData::Arg(s) | TokenData::Block(s) => s,
            _ => "",
        }
    }
}
