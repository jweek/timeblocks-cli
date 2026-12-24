//! What a schedule does over time: its spans and its tick boundaries.

use crate::stretch::Stretch;
use timeblocks_core::{Limits, Schedule, Zone};

/// how far a search for the start or end of a span goes: five years
const REACH: i64 = 157_680_000_000;
const DAY: i64 = 86_400;
/// the Monday that intervals of a day or more are counted from, in wall seconds
const MONDAY: i64 = 4 * DAY;

/// the part of a span seen in a window: a side is None if it lies outside
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub start: Option<i64>,
    pub end: Option<i64>,
}

pub struct Timetable;

impl Timetable {
    pub fn on(schedule: &Schedule, at: i64) -> Result<bool, String> {
        schedule.is_active(at).map_err(|e| e.message().to_string())
    }

    /// the last `most` spans on in [from, to]. A span has a start only if it began after `from`, and an end
    /// only if it was off again by `to`
    pub fn spans(schedule: &Schedule, from: i64, to: i64, most: usize) -> Result<Vec<Seen>, String> {
        let spans = schedule.spans_back(from, to + 1000, most, &Limits::default()).map_err(|e| e.message().to_string())?;
        Ok(spans.iter().map(|s| Seen { start: s.start_ms, end: s.end_ms.filter(|&end| end <= to) }).collect())
    }

    /// the whole of the span that is on at `at`
    pub fn stretch_at(schedule: &Schedule, at: i64) -> Result<Stretch, String> {
        let error = |e: timeblocks_core::Error| e.message().to_string();
        let back = schedule.spans_back(at - REACH, at + 1000, 1, &Limits::default()).map_err(error)?;
        let ahead = schedule.spans(at, at + REACH, 1, &Limits::default()).map_err(error)?;
        Ok(Stretch {
            start: back.first().and_then(|s| s.start_ms).unwrap_or(Stretch::UNKNOWN),
            end: ahead.first().and_then(|s| s.end_ms),
        })
    }

    /// the whole of a span seen in the window [from, to]
    pub fn whole(schedule: &Schedule, seen: Seen, from: i64, to: i64) -> Result<Stretch, String> {
        let start = match seen.start {
            Some(start) => start,
            None => Self::stretch_at(schedule, from)?.start,
        };
        let end = match seen.end {
            Some(end) => Some(end),
            None => Self::stretch_at(schedule, to)?.end,
        };
        Ok(Stretch { start, end })
    }

    /// the first tick boundary after `after`. Boundaries fall on the wall clock: under a day, multiples of the
    /// interval from midnight; else multiples of it from a Monday
    pub fn next_boundary(zone: &Zone, after: i64, interval: i64) -> i64 {
        let mut from = after.div_euclid(1000);
        loop {
            let wall = from + zone.offset_at(from);
            let base = if interval < DAY { wall.div_euclid(DAY) * DAY } else { MONDAY };
            let mut next = base + ((wall - base).div_euclid(interval) + 1) * interval;
            if interval < DAY {
                next = next.min(base + DAY);
            }
            let found = from + (next - wall);
            if zone.offset_at(found) == zone.offset_at(from) {
                return found * 1000;
            }
            // the clocks change on the way: find the first second with the new offset
            let (mut old, mut new) = (from, found);
            while new - old > 1 {
                let middle = old + (new - old) / 2;
                if zone.offset_at(middle) == zone.offset_at(from) {
                    old = middle;
                } else {
                    new = middle;
                }
            }
            if Self::is_boundary(zone, new, interval) {
                return new * 1000;
            }
            from = new;
        }
    }

    fn is_boundary(zone: &Zone, second: i64, interval: i64) -> bool {
        let wall = second + zone.offset_at(second);
        let base = if interval < DAY { wall.div_euclid(DAY) * DAY } else { MONDAY };
        (wall - base).rem_euclid(interval) == 0
    }

    /// the last tick boundary from `low` to `high`
    pub fn last_boundary(zone: &Zone, low: i64, high: i64, interval: i64) -> Option<i64> {
        // far enough back to hold a boundary, past any change of the clocks
        let near = high - (2 * interval + 3 * 3600) * 1000;
        let mut at = Self::next_boundary(zone, low.max(near) - 1000, interval);
        let mut found = None;
        while at <= high {
            found = Some(at);
            at = Self::next_boundary(zone, at, interval);
        }
        found
    }
}
