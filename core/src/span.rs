/// A stretch of consecutive seconds a schedule is on, cut to the window that was asked about.
///
/// Times are instants in milliseconds, on whole seconds. `end_ms` is the first second after the span
/// that the schedule is off. A side that is `None` goes on past the edge of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
}
