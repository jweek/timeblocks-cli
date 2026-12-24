//! `tb spans`: the stretches of time a schedule is on.

use crate::args::Args;
use crate::output::Output;
use crate::subset::Subset;
use timeblocks_core::{Limits, Schedule};

/// the window when there is no --duration: five years
const WINDOW: i64 = 157_680_000;

pub struct SpansCommand;

impl SpansCommand {
    /// prints the spans and returns the exit code: 0 if there was one, 1 if none
    pub fn run(args: &Args, schedule: &Schedule, at: i64, duration: Option<i64>) -> Result<i32, String> {
        let count = Self::count(args)?;
        let window = duration.unwrap_or(WINDOW).saturating_mul(1000);
        let limits = Limits::default();
        let spans = if args.back {
            schedule.spans_back(at.saturating_sub(window), at, count, &limits)
        } else {
            schedule.spans(at, at.saturating_add(window), count, &limits)
        }
        .map_err(|e| e.message().to_string())?;
        if !args.quiet {
            if args.json {
                println!("{}", Output::spans_json(schedule, &spans));
            } else {
                for span in &spans {
                    println!("{}", Output::span_line(schedule, span));
                }
            }
        }
        Ok(if spans.is_empty() { 1 } else { 0 })
    }

    /// the spans of each query on its own, labelled
    pub fn each(args: &Args, schedules: &[(String, Schedule)], subset: &Subset, at: i64, duration: Option<i64>) -> Result<i32, String> {
        let count = Self::count(args)?;
        let window = duration.unwrap_or(WINDOW).saturating_mul(1000);
        let limits = Limits::default();
        let many = schedules.len() > 1;
        let mut found = false;
        let mut json = Vec::new();
        for ((label, schedule), query) in schedules.iter().zip(&subset.list) {
            let spans = if args.back {
                schedule.spans_back(at.saturating_sub(window), at, count, &limits)
            } else {
                schedule.spans(at, at.saturating_add(window), count, &limits)
            }
            .map_err(|e| format!("{label}: {}", e.message()))?;
            found |= !spans.is_empty();
            if args.json {
                json.push(Output::query_spans_json(query.handle.as_deref(), label, schedule, &spans));
            } else if !args.quiet {
                for span in &spans {
                    let line = Output::span_line(schedule, span);
                    println!("{}", if many { format!("{label}: {line}") } else { line });
                }
            }
        }
        if args.json && !args.quiet {
            let zone = schedules.first().map(|(_, s)| s.zone().name().to_string()).unwrap_or_default();
            println!("{{\"zone\": {}, \"queries\": [{}]}}", Output::quote(&zone), json.join(", "));
        }
        Ok(if found { 0 } else { 1 })
    }

    fn count(args: &Args) -> Result<usize, String> {
        match &args.count {
            None => Ok(5),
            Some(text) => text
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=10_000).contains(n))
                .ok_or(format!("-n \"{text}\" is not a number of spans, 1 to 10000")),
        }
    }
}
