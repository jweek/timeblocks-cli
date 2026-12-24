//! One moment at which a command of a job is due.

use crate::hook::Hook;
use crate::stretch::Stretch;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    /// the handle of the job, as written
    pub job: String,
    pub hook: Hook,
    /// when it was due, in milliseconds
    pub time: i64,
    /// the span it is about; for a miss, every span it covers
    pub spans: Vec<Stretch>,
    /// the runs that were interrupted whose spans a miss takes over
    pub recovers: Vec<u64>,
}

impl Trigger {
    pub fn new(job: &str, hook: Hook, time: i64, span: Stretch) -> Trigger {
        Trigger { job: job.to_string(), hook, time, spans: vec![span], recovers: Vec::new() }
    }
}
