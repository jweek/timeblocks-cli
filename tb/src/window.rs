//! The window of ticks that `show` draws and `bits` prints: where it starts and how long a tick is.

use crate::args::Args;
use crate::at::At;
use crate::clock::Clock;
use crate::extent::Extent;
use crate::interval::Interval;
use crate::timeline::Timeline;
use jiff::civil::DateTime;
use tbfile::TbFile;
use timeblocks_core::Schedule;

pub struct Window {
    /// a schedule that is never on, for the wall clock of the zone
    pub clock: Schedule,
    pub now: i64,
    pub timeline: Timeline,
    /// the instant the first tick starts at
    pub from: i64,
}

impl Window {
    /// the length of a tick from `-i`, else `@.interval`: None if neither is given
    pub fn interval(args: &Args, source: &TbFile) -> Result<Option<i64>, String> {
        let given = match (&args.interval, source.setting("interval")) {
            (Some(text), _) => Some((text.clone(), "--interval")),
            (None, Some((text, _))) => Some((text.to_string(), "@.interval")),
            _ => None,
        };
        match given {
            Some((text, from)) => Interval::seconds(&text).map(Some).map_err(|e| format!("{from} {e}")),
            None => Ok(None),
        }
    }

    /// the window from `--from` (default today 00:00), snapped to a clean point. With `-d` or `--to` it covers that
    /// much; else it is `columns` ticks of `column` seconds, or one week if there is no length
    pub fn build(args: &Args, zone: &str, column: Option<i64>, columns: usize) -> Result<Window, String> {
        let clock = Schedule::new("NONE", zone).map_err(|e| e.message().to_string())?;
        let now = Clock::now_ms();
        let from = match &args.from {
            Some(text) => At::instant(args.from_name, text, &clock, now)?,
            None => {
                let today = clock.wall_clock(now);
                clock.to_instant(today.year, today.month, today.day, 0, 0, 0).map_err(|e| e.message().to_string())?
            }
        };
        let start = Self::datetime(&clock, from)?;
        let timeline = match Extent::end(args.to.as_deref(), args.duration.as_deref(), &clock, from, now, false)? {
            Some(end) => {
                let end = Self::datetime(&clock, end)?;
                // -w fixes the number of columns, so it wins over the file's @.interval
                match (&args.width, &args.interval) {
                    (Some(_), Some(_)) => return Err("with -d or --to give -i or -w, not both".into()),
                    (Some(_), None) => Timeline::stretched(start, end, columns),
                    _ => match column {
                        Some(column) => Timeline::covering(start, end, column).ok_or("the window is more than 100000 columns")?,
                        None => Timeline::fitting(start, end, columns),
                    },
                }
            }
            None => match column {
                Some(column) => Timeline::new(start, column, columns),
                None => Timeline::week(start, columns),
            },
        };
        let start = timeline.start;
        let from = clock
            .to_instant(start.year().into(), start.month().into(), start.day().into(), start.hour().into(), start.minute().into(), start.second().into())
            .map_err(|e| e.message().to_string())?;
        Ok(Window { clock, now, timeline, from })
    }

    /// the instant a wall clock shows in the zone of `clock`
    pub fn instant(clock: &Schedule, at: DateTime) -> Result<i64, String> {
        clock
            .to_instant(at.year().into(), at.month().into(), at.day().into(), at.hour().into(), at.minute().into(), at.second().into())
            .map_err(|e| e.message().to_string())
    }

    pub fn datetime(clock: &Schedule, ms: i64) -> Result<DateTime, String> {
        let w = clock.wall_clock(ms);
        DateTime::new(w.year as i16, w.month as i8, w.day as i8, w.hour as i8, w.minute as i8, w.second as i8, 0)
            .map_err(|e| e.to_string())
    }
}
