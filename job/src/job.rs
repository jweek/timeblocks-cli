//! A named query with at least one hook.

use crate::hook::Hook;
use std::collections::BTreeMap;
use timeblocks_core::Schedule;

/// how late a trigger may be, in seconds, unless the file says
pub const DEFAULT_MISS_TIMER: i64 = 60;

pub struct Job {
    /// the handle, as written
    pub name: String,
    /// the `label`, else the handle
    pub label: String,
    /// the query with its references expanded
    pub expression: String,
    pub schedule: Schedule,
    /// the query read in UTC, which is its wall clock with nothing skipped
    pub wall: Schedule,
    /// the command of each hook the job has
    pub commands: BTreeMap<Hook, String>,
    /// seconds each command may run, 0 for no limit
    pub timeouts: BTreeMap<Hook, i64>,
    /// seconds between ticks
    pub interval: i64,
    /// seconds a trigger may be late
    pub miss_timer: i64,
}

impl Job {
    pub fn timeout(&self, hook: Hook) -> i64 {
        self.timeouts.get(&hook).copied().unwrap_or(0)
    }

    /// what tells jobs apart: names are not case sensitive
    pub fn key(&self) -> String {
        self.name.to_lowercase()
    }
}
