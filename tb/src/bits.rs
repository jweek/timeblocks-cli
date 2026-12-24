//! `tb bits`: the bits of a window of ticks, one line for each query of the subset.

use crate::args::Args;
use crate::at::At;
use crate::cli::Cli;
use crate::duration::Duration;
use crate::output::Output;
use crate::subset::Subset;
use crate::timeline::Timeline;
use crate::window::Window;
use jiff::civil::{DateTime, Time};
use timeblocks_core::{Bits, Limits, Schedule, Tick};

/// the most ticks a window may have
const MAX_TICKS: i64 = 1_000_000;

/// how long a tick is
#[derive(Clone, Copy)]
enum Step {
    Seconds(i64),
    Months(i64),
}

/// where a window is: its first instant, and how many ticks of what length
struct Frame {
    from: i64,
    step: Step,
    count: usize,
}

pub struct BitsCommand;

impl BitsCommand {
    pub fn run(args: &Args) -> Result<i32, String> {
        let hex = match args.format.as_deref() {
            None | Some("01") => false,
            Some("hex") => true,
            Some(other) => return Err(format!("--format \"{other}\" is not 01 or hex")),
        };
        let subset = Subset::resolve(args)?;
        let zone = Cli::zone(args, &subset.source)?;
        let clock = Schedule::new("NONE", &zone).map_err(|e| e.message().to_string())?;
        let step = Self::step(args, &subset)?;
        // --to is the end itself; -d and @.duration are counted from where the first tick starts
        let duration = if args.to.is_some() { Duration { months: 0, seconds: 0 } } else { Self::duration(args, &subset)? };
        let frame = Self::frame(args, &clock, step, duration)?;

        let mut lines = Vec::new();
        for (query, (label, schedule)) in subset.list.iter().zip(Cli::schedules(args, &subset)?) {
            let text = match &frame {
                None => String::new(),
                Some(frame) => {
                    let bits = Self::bits(&schedule, frame).map_err(|e| format!("{label}: {e}"))?;
                    if hex { Self::hex(&bits) } else { bits.iter().map(|&b| if b { '1' } else { '0' }).collect() }
                }
            };
            lines.push((query.handle.clone(), label, text));
        }
        if args.quiet {
            return Ok(0);
        }
        if args.json {
            let items: Vec<String> = lines
                .iter()
                .map(|(handle, label, bits)| {
                    let handle = handle.as_deref().map(Output::quote).unwrap_or_else(|| "null".to_string());
                    format!("{{\"handle\": {handle}, \"label\": {}, \"bits\": {}}}", Output::quote(label), Output::quote(bits))
                })
                .collect();
            let (from, instant, interval, months, count) = match &frame {
                None => ("null".to_string(), "null".to_string(), "null".to_string(), "null".to_string(), 0),
                Some(f) => {
                    let (interval, months) = match f.step {
                        Step::Seconds(s) => (s.to_string(), "null".to_string()),
                        Step::Months(m) => ("null".to_string(), m.to_string()),
                    };
                    (Output::quote(&Output::wall(&clock, f.from)), Output::instant_json(Some(f.from)), interval, months, f.count)
                }
            };
            println!(
                "{{\"zone\": {}, \"from\": {from}, \"fromInstant\": {instant}, \"interval\": {interval}, \"months\": {months}, \"count\": {count}, \"format\": {}, \"queries\": [{}]}}",
                Output::quote(&zone),
                Output::quote(if hex { "hex" } else { "01" }),
                items.join(", ")
            );
        } else {
            for (handle, label, bits) in &lines {
                println!("{}\t{}\t{bits}", handle.as_deref().unwrap_or(""), label.replace('\t', " "));
            }
        }
        Ok(0)
    }

    /// the tick: -i, else `@.interval`, else an hour
    fn step(args: &Args, subset: &Subset) -> Result<Step, String> {
        let (text, name) = match (&args.interval, subset.source.setting("interval")) {
            (Some(text), _) => (text.clone(), "--interval"),
            (None, Some((text, _))) => (text.to_string(), "@.interval"),
            _ => return Ok(Step::Seconds(3600)),
        };
        let d = Duration::parse(&text).map_err(|e| format!("{name} {e}"))?;
        if d.months != 0 {
            if d.seconds != 0 {
                return Err(format!("{name} \"{text}\" mixes months or years with days or less"));
            }
            return if d.months > 0 { Ok(Step::Months(d.months)) } else { Err(format!("{name} \"{text}\" must come to at least 1 second")) };
        }
        if d.seconds < 1 {
            return Err(format!("{name} \"{text}\" must come to at least 1 second"));
        }
        Ok(Step::Seconds(d.seconds))
    }

    /// the length of the window: -d, else `@.duration`, else a week
    fn duration(args: &Args, subset: &Subset) -> Result<Duration, String> {
        let (text, name) = match (&args.duration, subset.source.setting("duration")) {
            (Some(text), _) => (text.clone(), "-d"),
            (None, Some((text, _))) => (text.to_string(), "@.duration"),
            _ => return Ok(Duration { months: 0, seconds: 7 * 86_400 }),
        };
        let d = Duration::parse(&text).map_err(|e| format!("{name} {e}"))?;
        if !d.is_positive() {
            return Err(format!("{name} must be longer than 0"));
        }
        Ok(d)
    }

    /// the window, or None if the start or the end falls on a day that does not exist
    fn frame(args: &Args, clock: &Schedule, step: Step, duration: Duration) -> Result<Option<Frame>, String> {
        let now = crate::clock::Clock::now_ms();
        let from = match &args.from {
            Some(text) if At::missing_day(text, clock, now) => return Ok(None),
            Some(text) => At::instant(args.from_name, text, clock, now)?,
            None => {
                let today = clock.wall_clock(now);
                clock.to_instant(today.year, today.month, today.day, 0, 0, 0).map_err(|e| e.message().to_string())?
            }
        };
        let to = match &args.to {
            Some(text) if At::missing_day(text, clock, now) => return Ok(None),
            Some(text) => Some(At::instant("--to", text, clock, now)?),
            None => None,
        };
        if to.is_some_and(|to| to <= from) {
            return Err("--to must be after the start".into());
        }
        let wall = Window::datetime(clock, from)?;
        let start = match step {
            Step::Seconds(s) => Timeline::new(wall, s, 1).start,
            Step::Months(m) => Self::first_of(wall, m % 12 == 0),
        };
        let Some(end) = Duration::add_months(start, duration.months) else { return Ok(None) };
        let instant = |at: DateTime| {
            clock
                .to_instant(at.year().into(), at.month().into(), at.day().into(), at.hour().into(), at.minute().into(), at.second().into())
                .map_err(|e| e.message().to_string())
        };
        let from = instant(start)?;
        let end_ms = match to {
            Some(to) => to,
            None => instant(end)? + duration.seconds * 1000,
        };
        let count = match step {
            Step::Seconds(s) => (((end_ms - from) / 1000) + s - 1) / s,
            Step::Months(m) => {
                let end = Window::datetime(clock, end_ms)?;
                let whole = (i64::from(end.year()) - i64::from(start.year())) * 12 + i64::from(end.month()) - i64::from(start.month());
                // a part of a month counts as a month
                let wanted = whole + i64::from(end > Self::first_of(end, false));
                (wanted + m - 1) / m
            }
        };
        if count > MAX_TICKS || (matches!(step, Step::Months(m) if count.saturating_mul(m) > MAX_TICKS)) {
            return Err("the window is more than 1,000,000 ticks".into());
        }
        Ok(Some(Frame { from, step, count: count.max(1) as usize }))
    }

    /// the first day of the month, or January 1, at midnight
    fn first_of(at: DateTime, year: bool) -> DateTime {
        jiff::civil::Date::new(at.year(), if year { 1 } else { at.month() }, 1).map(|d| d.to_datetime(Time::midnight())).unwrap_or(at)
    }

    fn bits(schedule: &Schedule, frame: &Frame) -> Result<Vec<bool>, String> {
        let limits = Limits::default();
        let error = |e: timeblocks_core::Error| e.message().to_string();
        match frame.step {
            Step::Seconds(s) => {
                let bits: Bits = schedule.range(frame.from, Tick::Seconds(s), frame.count, &limits).map_err(error)?;
                Ok((0..frame.count).map(|i| bits.get(i)).collect())
            }
            Step::Months(m) => {
                let months = frame.count * m as usize;
                let bits: Bits = schedule.range(frame.from, Tick::Month, months, &limits).map_err(error)?;
                Ok((0..frame.count).map(|i| (0..m as usize).any(|j| bits.get(i * m as usize + j))).collect())
            }
        }
    }

    /// four ticks to a lowercase hex digit, the first in the high bit, the last digit padded with 0 bits
    fn hex(ticks: &[bool]) -> String {
        ticks
            .chunks(4)
            .map(|nibble| {
                let value = (0..4).fold(0u32, |acc, i| (acc << 1) | u32::from(nibble.get(i).copied().unwrap_or(false)));
                char::from_digit(value, 16).unwrap()
            })
            .collect()
    }
}
