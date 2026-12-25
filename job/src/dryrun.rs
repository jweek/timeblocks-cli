//! `tbjob --dry-run`: the triggers of a window, as if nothing were ever down.

use crate::args::Args;
use crate::daylight::Daylight;
use crate::hook::Hook;
use crate::job::Job;
use crate::jobs::Jobs;
use crate::shell::Shell;
use crate::stamp::Stamp;
use crate::template::Template;
use crate::trigger::Trigger;
use std::io::Write;
use timeblocks::at::At;
use timeblocks::clock::Clock;
use timeblocks::extent::Extent;
use timeblocks_core::Schedule;

/// the window is worked through a day at a time, so a long one prints as it goes
const PIECE: i64 = 86_400_000;
/// more spans than a day can hold
const MOST: usize = 100_000;

pub struct DryRun;

impl DryRun {
    pub fn run(args: &Args, jobs: &Jobs, out: &mut impl Write) -> Result<(), String> {
        let clock = Schedule::new("NONE", &jobs.zone).map_err(|e| e.message().to_string())?;
        let now = Clock::now_ms();
        let from = match &args.from {
            Some(text) => At::instant(args.from_name, text, &clock, now)?,
            None => now,
        };
        let from = from.div_euclid(1000) * 1000;
        let duration = args.duration.as_deref().or(args.to.is_none().then_some("1d"));
        let end = Extent::end(args.to.as_deref(), duration, &clock, from, now, false)?.ok_or("the window has no end")?;

        let mut low = from;
        while low < end {
            let high = end.min(low + PIECE);
            let mut due = Vec::new();
            for job in &jobs.list {
                due.extend(Self::triggers(job, low, high)?.into_iter().map(|t| (t, job)));
            }
            due.sort_by_key(|(t, _)| (t.time, t.hook));
            for (trigger, job) in due {
                let command = Template::fill(job, &trigger, Shell::native()).unwrap_or_else(|e| format!("error: {e}"));
                let line = format!("{}  {}  {}  {command}", Stamp::of(job.schedule.zone(), trigger.time), job.name, trigger.hook.key());
                // a reader that has had enough, such as `head`, is not an error
                if writeln!(out, "{line}").is_err() {
                    return Ok(());
                }
            }
            low = high;
        }
        Ok(())
    }

    /// what a job does in [from, end)
    pub fn triggers(job: &Job, from: i64, end: i64) -> Result<Vec<Trigger>, String> {
        let (before, last) = (from - 1000, (end - 1).div_euclid(1000) * 1000);
        let mut due = Vec::new();
        if last <= before {
            return Ok(due);
        }
        let daylight = Daylight::of(job);
        let has = |hook| job.commands.contains_key(&hook);
        for seen in daylight.spans(before, last, MOST)? {
            let low = seen.start.unwrap_or(from);
            let high = seen.end.map(|end| end - 1000).unwrap_or(last);
            let mut at = daylight.next_tick(&seen, low - 1000)?;
            let ticks = has(Hook::Tick) && at <= high;
            let starts = seen.activation().filter(|_| has(Hook::Activated));
            let ends = seen.deactivation().filter(|_| has(Hook::Deactivated));
            if !ticks && starts.is_none() && ends.is_none() {
                continue;
            }
            let span = daylight.whole(seen, before, last)?;
            due.extend(starts.map(|at| Trigger::new(&job.name, Hook::Activated, at, span)));
            due.extend(ends.map(|at| Trigger::new(&job.name, Hook::Deactivated, at, span)));
            while ticks && at <= high {
                due.push(Trigger::new(&job.name, Hook::Tick, at, span));
                at = daylight.next_tick(&seen, at)?;
            }
        }
        Ok(due)
    }
}
