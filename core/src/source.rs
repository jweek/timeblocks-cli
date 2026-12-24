use crate::combine::Combine;
use crate::days::Days;
use crate::error::LimitError;
use crate::overlap::Overlap;
use crate::repeat::Repeat;
use crate::repeating::Repeating;
use crate::stepbudget::StepBudget;
use crate::timeofday::TimeOfDay;
use std::rc::Rc;

/// "never": a moment too far for any answer. A result of this, or of the limit or later, means
/// none before the limit. It stands for JavaScript's Infinity, so no arithmetic is done on it.
pub const INF: i64 = i64::MAX;

/// a part of the expression that can be asked about exact moments
pub trait Source {
    /// the first moment from t on at which the source is on (want = true) or off.
    /// a result of limit or later means there is none before limit. Times are wall seconds
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError>;
}

/// One compiled part of a schedule. Cloning shares the part
#[derive(Clone)]
pub enum Src {
    Constant(bool),
    Days(Rc<Days>),
    TimeOfDay(Rc<TimeOfDay>),
    Not(Rc<Src>),
    Combine(Rc<Combine>),
    Repeat(Rc<Repeat>),
    Repeating(Rc<Repeating>),
    Overlap(Rc<Overlap>),
}

impl Src {
    /// the same part, not an equal one
    pub fn same(&self, other: &Src) -> bool {
        match (self, other) {
            (Src::Days(a), Src::Days(b)) => Rc::ptr_eq(a, b),
            (Src::TimeOfDay(a), Src::TimeOfDay(b)) => Rc::ptr_eq(a, b),
            (Src::Not(a), Src::Not(b)) => Rc::ptr_eq(a, b),
            (Src::Combine(a), Src::Combine(b)) => Rc::ptr_eq(a, b),
            (Src::Repeat(a), Src::Repeat(b)) => Rc::ptr_eq(a, b),
            (Src::Repeating(a), Src::Repeating(b)) => Rc::ptr_eq(a, b),
            (Src::Overlap(a), Src::Overlap(b)) => Rc::ptr_eq(a, b),
            _ => false,
        }
    }
}

impl Source for Src {
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError> {
        match self {
            Src::Constant(value) => Ok(if *value == want { t } else { INF }),
            Src::Days(s) => s.next(t, want, limit, budget),
            Src::TimeOfDay(s) => s.next(t, want, limit, budget),
            Src::Not(child) => child.next(t, !want, limit, budget),
            Src::Combine(s) => s.next(t, want, limit, budget),
            Src::Repeat(s) => s.next(t, want, limit, budget),
            Src::Repeating(s) => s.next(t, want, limit, budget),
            Src::Overlap(s) => s.next(t, want, limit, budget),
        }
    }
}
