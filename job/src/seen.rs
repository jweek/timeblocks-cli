//! The part of a span seen in a window.

use crate::stretch::Stretch;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// None if it began before the window
    pub start: Option<i64>,
    /// None if it lasts past the window
    pub end: Option<i64>,
    /// its start activates nothing: it is joined to the span before
    pub quiet_start: bool,
    /// its end deactivates nothing: it is joined to the span after
    pub quiet_end: bool,
    /// of a span from the hour the clocks skipped: the whole of it where it moved to, and by how much
    /// its wall clock is ahead of the instant
    pub moved: Option<(Stretch, i64)>,
}

impl Seen {
    pub fn of(start: Option<i64>, end: Option<i64>) -> Seen {
        Seen { start, end, quiet_start: false, quiet_end: false, moved: None }
    }

    /// when it is to be activated, if in the window
    pub fn activation(&self) -> Option<i64> {
        self.start.filter(|_| !self.quiet_start)
    }

    /// when it is to be deactivated, if in the window
    pub fn deactivation(&self) -> Option<i64> {
        self.end.filter(|_| !self.quiet_end)
    }
}
