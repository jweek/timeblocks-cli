//! One span: an unbroken stretch in which a query is on.

/// Instants are in milliseconds. `end` is the first second it is off again, None if that is not within 5 years.
/// A start that far back is `Stretch::UNKNOWN`
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stretch {
    pub start: i64,
    pub end: Option<i64>,
}

impl Stretch {
    pub const UNKNOWN: i64 = i64::MIN;
}
