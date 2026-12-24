use crate::error::LimitError;
use crate::jsnum::floor_div;
use crate::source::{Source, INF};
use crate::stepbudget::StepBudget;
use crate::tick::DAY_SECONDS;

/// H, N and S blocks and any expression of only those. the same every day
pub struct TimeOfDay {
    pub values: Vec<u8>,
    pub step: i64,
    /// seconds into the day where the value flips
    changes: Vec<i64>,
    first: bool,
}

impl TimeOfDay {
    pub fn new(values: Vec<u8>, step: i64) -> TimeOfDay {
        let first = values[0] == 1;
        let mut changes = Vec::new();
        for i in 1..values.len() {
            if values[i] != values[i - 1] {
                changes.push(i as i64 * step);
            }
        }
        TimeOfDay { values, step, changes, first }
    }
}

impl Source for TimeOfDay {
    fn next(&self, t: i64, want: bool, _limit: i64, _budget: &StepBudget) -> Result<i64, LimitError> {
        let day = floor_div(t, DAY_SECONDS);
        let second = t - day * DAY_SECONDS;
        let mut low = 0usize;
        let mut high = self.changes.len();
        while low < high {
            let middle = (low + high) >> 1;
            if self.changes[middle] <= second {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let value = if low % 2 == 0 { self.first } else { !self.first };
        if value == want {
            return Ok(t);
        }
        if low < self.changes.len() {
            return Ok(day * DAY_SECONDS + self.changes[low]);
        }
        if self.changes.is_empty() {
            return Ok(INF);
        }
        // the next day starts over
        Ok(if self.first == want {
            (day + 1) * DAY_SECONDS
        } else {
            (day + 1) * DAY_SECONDS + self.changes[0]
        })
    }
}
