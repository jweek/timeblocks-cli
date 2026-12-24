use crate::civil::{civil_from_days, days_from_civil, days_in_month, weekday};
use crate::error::Error;
use crate::jsnum::floor_div;
use jiff::tz::TimeZone;
use jiff::Timestamp;

/// The date and time a clock shows
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WallClock {
    pub year: i64,
    /// 1 to 12
    pub month: i64,
    pub day: i64,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    /// 1 (Mon) to 7 (Sun)
    pub weekday: i64,
}

/// One IANA time zone. It is the only place that does zone math.
///
/// Its two basic moves are `wall_seconds`, an instant to the wall clock of the zone in "wall
/// seconds" (the clock read as if it were UTC), and `instant_ms`, a wall clock back to an instant.
#[derive(Clone)]
pub struct Zone {
    name: String,
    tz: TimeZone,
}

impl Zone {
    /// the most a JavaScript Date can hold, in ms, with two days to spare for looking either side of it
    pub const MAX_MS: i64 = 8_640_000_000_000_000 - 2 * 86_400_000;
    const DAY_MS: i64 = 86_400_000;

    /// the zone with this IANA name
    pub fn of(name: &str) -> Result<Zone, Error> {
        match TimeZone::get(name) {
            Ok(tz) => Ok(Zone { name: name.to_string(), tz }),
            Err(_) => Err(Error::Argument(format!("Unknown time zone: {}", name))),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// the offset from UTC in seconds at an instant, in seconds
    pub fn offset_at(&self, second: i64) -> i64 {
        let ts = Timestamp::from_second(second)
            .unwrap_or(if second < 0 { Timestamp::MIN } else { Timestamp::MAX });
        self.tz.to_offset(ts).seconds() as i64
    }

    /// the wall clock of an instant, in wall seconds
    pub fn wall_seconds(&self, ms: i64) -> i64 {
        let second = floor_div(ms, 1000);
        second + self.offset_at(second)
    }

    /// the instant, in milliseconds, that shows the given wall seconds in this zone.
    /// a wall clock that was skipped is moved forward by the length of the skip.
    /// a wall clock that happens twice gives the earlier instant.
    /// with `clamp`, a skipped wall clock gives the instant the clocks jump instead
    pub fn instant_ms(&self, wall: i64, clamp: bool) -> Result<i64, Error> {
        let w = wall.saturating_mul(1000);
        if w.abs() > Self::MAX_MS {
            return Err(Error::Argument("Date out of range".into()));
        }
        let day = Self::DAY_MS;
        let offset = |ms: i64| self.wall_seconds(ms) * 1000 - floor_div(ms, 1000) * 1000;
        let early = w - offset(w - day);
        let late = w - offset(w + day);
        let shows = |ms: i64| self.wall_seconds(ms) == wall;
        let early_ok = shows(early);
        let late_ok = late != early && shows(late);
        if early_ok && late_ok {
            return Ok(early.min(late));
        }
        if late_ok {
            return Ok(late);
        }
        if clamp && !early_ok && early != late {
            // skipped: find the first instant the clocks show the later offset
            let mut lo = early.min(late);
            let mut hi = early.max(late);
            let after = offset(hi);
            while hi - lo > 1000 {
                let mid = floor_div(lo + hi, 2000) * 1000;
                if offset(mid) == after {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            return Ok(hi);
        }
        Ok(early)
    }

    /// the year, month, day, hour, minute, second and weekday an instant has in this zone
    pub fn wall_clock(&self, ms: i64) -> WallClock {
        let wall = self.wall_seconds(ms);
        let day = floor_div(wall, 86_400);
        let secs = wall - day * 86_400;
        let (year, month, d) = civil_from_days(day);
        let wd = weekday(day);
        WallClock {
            year,
            month,
            day: d,
            hour: secs / 3600,
            minute: secs % 3600 / 60,
            second: secs % 60,
            weekday: if wd == 0 { 7 } else { wd },
        }
    }

    /// the instant a wall clock shows in this zone. a time the clocks skipped is moved forward by the
    /// length of the skip. a time that happens twice gives the earlier instant
    pub fn to_instant(
        &self,
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
    ) -> Result<i64, Error> {
        let bad = || Error::Argument("Date fields out of range".into());
        // a JavaScript Date reads the years 0 to 99 as 1900 to 1999, so they do not come back as given
        if (0..=99).contains(&year)
            || !(1..=12).contains(&month)
            || day < 1
            || hour < 0 || hour > 23
            || minute < 0 || minute > 59
            || second < 0 || second > 59
            || year.abs() > 1_000_000
            || day > days_in_month(year, month)
        {
            return Err(bad());
        }
        let wall = days_from_civil(year, month, day) * 86_400 + hour * 3600 + minute * 60 + second;
        if wall.abs() > 8_640_000_000_000 {
            return Err(bad());
        }
        let ms = self.instant_ms(wall, false)?;
        Ok(floor_div(ms, 1000) * 1000)
    }
}
