use crate::civil::Civil;
use crate::error::LimitError;
use crate::source::{Source, INF};
use crate::stepbudget::StepBudget;
use crate::tick::DAY_SECONDS;
use std::cell::Cell;
use std::rc::Rc;

pub type DayTest = Rc<dyn Fn(&Civil) -> bool>;

/// M, DM, DW and Y blocks and any expression of only those
pub struct Days {
    test: DayTest,
    last: Cell<Option<(i64, bool)>>,
}

impl Days {
    pub fn new(test: DayTest) -> Days {
        Days { test, last: Cell::new(None) }
    }


    pub fn predicate(&self) -> DayTest {
        self.test.clone()
    }

    fn on(&self, day: i64) -> bool {
        if let Some((d, v)) = self.last.get() {
            if d == day {
                return v;
            }
        }
        let v = (self.test)(&Civil::of_day(day));
        self.last.set(Some((day, v)));
        v
    }
}

impl Source for Days {
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError> {
        let mut day = crate::jsnum::floor_div(t, DAY_SECONDS);
        if self.on(day) == want {
            return Ok(t);
        }
        day += 1;
        while day.saturating_mul(DAY_SECONDS) < limit {
            budget.step()?;
            if self.on(day) == want {
                return Ok(day * DAY_SECONDS);
            }
            day += 1;
        }
        Ok(INF)
    }
}
