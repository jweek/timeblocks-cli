//! `tbjob`: a cron that takes its schedules from a tb file.

pub mod app;
pub mod args;
pub mod change;
pub mod daylight;
pub mod dryrun;
pub mod hook;
pub mod job;
pub mod jobs;
pub mod journal;
pub mod memory;
pub mod record;
pub mod runner;
pub mod scheduler;
pub mod seen;
pub mod shell;
pub mod signals;
pub mod stamp;
pub mod stretch;
pub mod template;
pub mod timetable;
pub mod trigger;

/// runs the command line and returns the exit code
pub fn run() -> i32 {
    app::App::run(std::env::args().skip(1).collect())
}
