/// How much work a query may do. `None` is no limit
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// the most ticks a range may have
    pub max_ticks: Option<u64>,
    /// the most steps the evaluator may take
    pub max_steps: Option<u64>,
}

impl Limits {
    /// ticks a query may have unless the caller says otherwise
    pub const DEFAULT_MAX_TICKS: u64 = 1_000_000;
    /// steps a query may take unless the caller says otherwise
    pub const DEFAULT_MAX_STEPS: u64 = 5_000_000;

    /// no limit at all
    pub fn none() -> Limits {
        Limits { max_ticks: None, max_steps: None }
    }
}

impl Default for Limits {
    fn default() -> Limits {
        Limits { max_ticks: Some(Self::DEFAULT_MAX_TICKS), max_steps: Some(Self::DEFAULT_MAX_STEPS) }
    }
}
