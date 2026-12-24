//! The window the command line asks for: `--from` (or `--at`) is its start, and `-d` or `--to` says how far it goes.

use crate::at::At;
use crate::duration::Duration;
use crate::window::Window;
use timeblocks_core::Schedule;

pub struct Extent;

impl Extent {
    /// the instant at the other end of the window from `start_ms`, or None with neither `-d` nor `--to`. A window
    /// that runs `backward` ends before it starts
    pub fn end(to: Option<&str>, duration: Option<&str>, clock: &Schedule, start_ms: i64, now_ms: i64, backward: bool) -> Result<Option<i64>, String> {
        if let Some(text) = to {
            let to = At::instant("--to", text, clock, now_ms)?;
            if backward && to >= start_ms {
                return Err("--to must be before the start when looking back".into());
            }
            if !backward && to <= start_ms {
                return Err("--to must be after the start".into());
            }
            return Ok(Some(to));
        }
        let Some(text) = duration else { return Ok(None) };
        let length = Duration::parse(text).map_err(|e| format!("--duration {e}"))?;
        if !length.is_positive() {
            return Err(format!("--duration \"{text}\" must be longer than 0"));
        }
        let sign = if backward { -1 } else { 1 };
        let mut end = start_ms;
        if length.months != 0 {
            let wall = Window::datetime(clock, start_ms)?;
            let moved = Duration::add_months(wall, sign * length.months).ok_or(format!("--duration \"{text}\" ends on a day that does not exist"))?;
            end += Window::instant(clock, moved)? - Window::instant(clock, wall)?;
        }
        Ok(Some(end.saturating_add(length.seconds.saturating_mul(sign * 1000))))
    }

    /// the whole seconds between the ends of a window, a part of one counting as one
    pub fn seconds(start_ms: i64, end_ms: i64) -> i64 {
        end_ms.saturating_sub(start_ms).saturating_abs().saturating_add(999) / 1000
    }

    /// how far a search looks: `seconds`, and one less for `--to`, which is not included
    pub fn within(to: Option<&str>, start_ms: i64, end_ms: i64) -> i64 {
        Self::seconds(start_ms, end_ms) - i64::from(to.is_some())
    }
}
