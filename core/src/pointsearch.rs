use crate::error::Error;
use crate::schedule::Schedule;
use crate::tick::{TickStep, MONTH_SECONDS, YEAR_SECONDS};

/// Point queries: the first or last second a schedule is on.
///
/// The window is cut where the zone's offset changes. Inside one piece every wall second is
/// exactly one instant, so a skipped wall clock never turns up and a repeated one turns up
/// once in each piece. Inside a piece the search goes down through year, month, day, hour,
/// minute and second ticks. A tick is on if any moment in it matches, so a tick that is off
/// is skipped whole, and a tick that is on but holds no match inside the window is skipped
/// after a look.
pub struct PointSearch<'a> {
    schedule: &'a Schedule,
    forward: bool,
    max_steps: Option<u64>,
}

/// the levels a search goes down through, from years to seconds
const LEVELS: [i64; 6] = [YEAR_SECONDS, MONTH_SECONDS, 86_400, 3_600, 60, 1];
/// the furthest instant, in seconds, that a search reaches. Leaves room for the ticks past the end
const REACH: i64 = 8_640_000_000_000 - 2 * 366 * 86_400;

impl<'a> PointSearch<'a> {
    /// the first (forward) or last (backward) instant, in seconds, in [lo, hi] that the schedule is on
    pub fn search(
        schedule: &'a Schedule,
        lo: i64,
        hi: i64,
        forward: bool,
        max_steps: Option<u64>,
    ) -> Result<Option<i64>, Error> {
        let ps = PointSearch { schedule, forward, max_steps };
        let lo = lo.max(-REACH);
        let hi = hi.min(REACH);
        let mut cur = if forward { lo } else { hi };
        while if forward { cur <= hi } else { cur >= lo } {
            let off = ps.offset_at(cur);
            let end = ps.edge(cur, if forward { hi } else { lo }, off);
            let first = cur.min(end) + off;
            let last = cur.max(end) + off;
            if let Some(found) = ps.descend(first, last + 1, 0, off)? {
                return Ok(Some(found - off));
            }
            cur = if forward { end + 1 } else { end - 1 };
        }
        Ok(None)
    }

    fn offset_at(&self, instant: i64) -> i64 {
        self.schedule.zone().offset_at(instant)
    }

    /// the last instant from `from` towards `limit` that has the same offset as `from`
    fn edge(&self, from: i64, limit: i64, off: i64) -> i64 {
        let dir = if self.forward { 1 } else { -1 };
        let mut same = from;
        let mut step = 86_400;
        while same != limit {
            // a day at a time for a long while, then wider as the transitions are the regular kind
            if (same - from).abs() > 100 * 365 * 86_400 {
                step = 30 * 86_400;
            }
            let mut probe = same + dir * step;
            if if self.forward { probe > limit } else { probe < limit } {
                probe = limit;
            }
            if self.offset_at(probe) == off {
                same = probe;
                continue;
            }
            // the change is between `same` and `probe`
            let mut other = probe;
            while (other - same).abs() > 1 {
                let mid = same + dir * ((other - same).abs() / 2);
                if self.offset_at(mid) == off {
                    same = mid;
                } else {
                    other = mid;
                }
            }
            return same;
        }
        same
    }

    /// the first or last wall second in [wlo, whi) that is on, with the offset that holds there
    fn descend(&self, wlo: i64, whi: i64, level: usize, off: i64) -> Result<Option<i64>, Error> {
        let step = TickStep::of(LEVELS[level])?;
        let mut starts = vec![wlo];
        while *starts.last().unwrap() < whi {
            let last = *starts.last().unwrap();
            starts.push(step.add_to(last));
        }
        let count = starts.len() - 1;
        let bits = self.schedule.range_bits(
            (wlo - off) * 1000,
            LEVELS[level],
            count,
            self.max_steps,
            None,
        )?;
        for k in 0..count {
            let i = if self.forward { k } else { count - 1 - k };
            if !bits.get(i) {
                continue;
            }
            if level == LEVELS.len() - 1 {
                return Ok(Some(starts[i]));
            }
            let found =
                self.descend(starts[i].max(wlo), starts[i + 1].min(whi), level + 1, off)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }
}
