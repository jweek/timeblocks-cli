use crate::error::LimitError;
use std::cell::Cell;

/// The steps a query may take before it fails with a LimitError. One budget is shared by every
/// source while a query runs, and it is passed down explicitly.
pub struct StepBudget {
    left: Cell<i64>,
    allowed: Option<u64>,
}

impl StepBudget {
    /// a budget of `allowed` steps. `None` means no limit
    pub fn new(allowed: Option<u64>) -> StepBudget {
        let left = match allowed {
            Some(n) => n.min(i64::MAX as u64) as i64,
            None => i64::MAX,
        };
        StepBudget { left: Cell::new(left), allowed }
    }

    /// takes one step. Fails if the budget is spent
    #[inline]
    pub fn step(&self) -> Result<(), LimitError> {
        let left = self.left.get() - 1;
        self.left.set(left);
        if left < 0 {
            let allowed = self.allowed.unwrap_or(u64::MAX);
            return Err(LimitError {
                message: format!(
                    "Schedule is too complex for this range: it needed more than {} steps. \
                     R blocks that never overlap are a common cause.",
                    allowed
                ),
                limit: allowed,
            });
        }
        Ok(())
    }
}
