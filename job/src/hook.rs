//! When a command of a job runs.

/// The order is that of triggers due at the same moment
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Hook {
    Miss,
    Deactivated,
    Activated,
    Tick,
}

impl Hook {
    pub const ALL: [Hook; 4] = [Hook::Miss, Hook::Deactivated, Hook::Activated, Hook::Tick];

    /// the key of the hook in a tb file
    pub fn key(self) -> &'static str {
        match self {
            Hook::Miss => "x-on-miss",
            Hook::Deactivated => "x-on-deactivated",
            Hook::Activated => "x-on-activated",
            Hook::Tick => "x-on-tick",
        }
    }

    pub fn of(key: &str) -> Option<Hook> {
        Self::ALL.into_iter().find(|hook| hook.key() == key)
    }
}
