use crate::error::Error;
use crate::jsnum::floor_div;
use crate::limits::Limits;
use crate::pointsearch::PointSearch;
use crate::span::Span;
use crate::schedule::Schedule;

/// Lists spans by alternating a point search for the schedule being on and for it being off
pub struct Spans;

impl Spans {
    fn check(max_spans: usize) -> Result<(), Error> {
        if max_spans < 1 {
            return Err(Error::Argument("maxSpans must be a whole number, 1 or more".into()));
        }
        Ok(())
    }

    /// the first `max_spans` spans in [from, to), the first one cut at `from` if it is already on
    pub fn forward(schedule: &Schedule, from_ms: i64, to_ms: i64, max_spans: usize, limits: &Limits) -> Result<Vec<Span>, Error> {
        Self::check(max_spans)?;
        let (from, to) = (floor_div(from_ms, 1000), floor_div(to_ms, 1000));
        let off = schedule.not();
        let mut spans = Vec::new();
        let mut t = from;
        while t < to && spans.len() < max_spans {
            let Some(start) = PointSearch::search(schedule, t, to - 1, true, limits.max_steps)? else { break };
            let end = if start + 1 <= to - 1 {
                PointSearch::search(&off, start + 1, to - 1, true, limits.max_steps)?
            } else {
                None
            };
            spans.push(Span { start_ms: Some(start * 1000), end_ms: end.map(|e| e * 1000) });
            match end {
                Some(e) => t = e,
                None => break,
            }
        }
        Ok(spans)
    }

    /// the last `max_spans` spans in [from, to), in time order, the last one cut at `to` if it is still on
    pub fn backward(schedule: &Schedule, from_ms: i64, to_ms: i64, max_spans: usize, limits: &Limits) -> Result<Vec<Span>, Error> {
        Self::check(max_spans)?;
        let (from, to) = (floor_div(from_ms, 1000), floor_div(to_ms, 1000));
        let off = schedule.not();
        let mut spans = Vec::new();
        let mut t = to - 1;
        while t >= from && spans.len() < max_spans {
            let Some(last) = PointSearch::search(schedule, from, t, false, limits.max_steps)? else { break };
            let before = if last - 1 >= from {
                PointSearch::search(&off, from, last - 1, false, limits.max_steps)?
            } else {
                None
            };
            spans.push(Span { start_ms: before.map(|o| (o + 1) * 1000), end_ms: Some((last + 1) * 1000) });
            match before {
                Some(o) => t = o,
                None => break,
            }
        }
        spans.reverse();
        Ok(spans)
    }
}
