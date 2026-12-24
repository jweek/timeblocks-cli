use crate::error::LimitError;
use crate::modular::Modular;
use crate::pattern::Pattern;
use crate::source::{Source, INF};
use crate::stepbudget::StepBudget;

/// a pattern as a source
pub struct Repeating {
    pub pattern: Pattern,
}

impl Repeating {
    pub fn new(pattern: Pattern) -> Repeating {
        Repeating { pattern }
    }
}

impl Source for Repeating {
    fn next(&self, t: i64, want: bool, _limit: i64, _budget: &StepBudget) -> Result<i64, LimitError> {
        let period = self.pattern.period;
        let windows = &self.pattern.windows;
        if windows.is_empty() {
            // never on
            return Ok(if want { INF } else { t });
        }
        let phase = Modular::modulo(t, period);
        let base = t - phase;
        let mut low = 0usize;
        let mut high = windows.len();
        while low < high {
            let middle = (low + high) >> 1;
            if windows[middle].start <= phase {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        let idx = low as i64 - 1;
        let inside = idx >= 0 && phase < windows[idx as usize].start + windows[idx as usize].length;
        if inside == want {
            return Ok(t);
        }
        if want {
            return Ok(if ((idx + 1) as usize) < windows.len() {
                base + windows[(idx + 1) as usize].start
            } else {
                base + period + windows[0].start
            });
        }
        let idx = idx as usize;
        let end = windows[idx].start + windows[idx].length;
        // a window that ends with the period runs into one that starts it
        if end >= period && windows[0].start == 0 && idx != 0 {
            return Ok(base + period + windows[0].length);
        }
        Ok(base + end)
    }
}
