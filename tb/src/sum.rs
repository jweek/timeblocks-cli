//! `tb sum`: how long a schedule is on between two moments.

use crate::args::Args;
use crate::at::At;
use crate::extent::Extent;
use crate::interval::Interval;
use crate::output::Output;
use timeblocks_core::{Limits, Schedule, Tick};

/// spans asked for at a time, so a long window of short spans is counted in pieces
const BATCH: usize = 10_000;

pub struct SumCommand;

impl SumCommand {
    /// prints the on-time and returns the exit code: 0 if on at any moment, 1 if never
    pub fn run(args: &Args, schedule: &Schedule, now: i64) -> Result<i32, String> {
        const NEEDS: &str = "sum needs --from, and -d or --to";
        let from = At::instant(args.from_name, args.from.as_deref().ok_or(NEEDS)?, schedule, now)?;
        let to = Extent::end(args.to.as_deref(), args.duration.as_deref(), schedule, from, now, false)?.ok_or(NEEDS)?;
        let limits = Limits::default();
        let error = |e: timeblocks_core::Error| e.message().to_string();

        let mut seconds = 0;
        let mut t = from;
        loop {
            let batch = schedule.spans(t, to, BATCH, &limits).map_err(error)?;
            for run in &batch {
                seconds += (run.end_ms.unwrap_or(to) - run.start_ms.unwrap_or(t)) / 1000;
            }
            match batch.last() {
                Some(last) if batch.len() == BATCH && last.end_ms.is_some() => t = last.end_ms.unwrap_or(to),
                _ => break,
            }
        }

        let mut ticks = None;
        if let Some(text) = &args.unit {
            let unit = Interval::seconds(text).map_err(|e| format!("--unit {e}"))?;
            let window = (to - from) / 1000;
            if window % unit != 0 {
                return Err(format!("the window is {} seconds, not a whole number of ticks of {text}", window));
            }
            let count = (window / unit) as usize;
            let bits = schedule.range(from, Tick::Seconds(unit), count, &limits).map_err(error)?;
            ticks = Some((bits.ones().len(), count));
        }

        if !args.quiet {
            if args.json {
                println!("{}", Output::sum_json(schedule, seconds, ticks));
            } else if let Some((on, of)) = ticks {
                println!("{on} of {of}");
            } else {
                println!("{}", Output::duration(seconds));
            }
        }
        let any = match ticks {
            Some((on, _)) => on > 0,
            None => seconds > 0,
        };
        Ok(if any { 0 } else { 1 })
    }
}
