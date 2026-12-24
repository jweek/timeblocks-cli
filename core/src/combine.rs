use crate::error::LimitError;
use crate::source::{Source, Src, INF};
use crate::stepbudget::StepBudget;

/// AND, or OR when is_and is false
pub struct Combine {
    pub is_and: bool,
    pub children: Vec<Src>,
}

impl Combine {
    pub fn new(is_and: bool, children: Vec<Src>) -> Combine {
        Combine { is_and, children }
    }
}

impl Source for Combine {
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError> {
        if want != self.is_and {
            // one child is enough: the earliest of them
            let mut best = INF;
            for child in &self.children {
                let found = child.next(t, want, limit.min(best), budget)?;
                best = best.min(found);
                if best == t {
                    break;
                }
            }
            return Ok(best);
        }
        // every child is needed: move forward until they all agree
        let n = self.children.len();
        let mut at = t;
        let mut agreed = 0usize;
        let mut i = 0usize;
        while agreed < n && at < limit {
            budget.step()?;
            let found = self.children[i % n].next(at, want, limit, budget)?;
            if found > at {
                at = found;
                agreed = 1;
            } else {
                agreed += 1;
            }
            i += 1;
        }
        Ok(at)
    }
}
