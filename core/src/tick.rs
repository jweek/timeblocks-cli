use crate::civil::{civil_from_days, days_from_civil};
use crate::error::Error;
use crate::jsnum::{floor_div, modulo};

/// seconds in the year and month of an interval, as TBInterval has them
pub const YEAR_SECONDS: i64 = 31_536_000;
pub const MONTH_SECONDS: i64 = 2_592_000;
pub const DAY_SECONDS: i64 = 86_400;
/// the longest window a point search looks at unless told otherwise: five years
pub const MAX_WITHIN: i64 = 157_680_000;

/// How long one tick of a range is
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    /// a whole number of seconds, 1 or more
    Seconds(i64),
    /// one calendar month
    Month,
}

impl Tick {
    /// the interval in seconds, as the JavaScript library takes it (a month is 30 days)
    pub fn interval(self) -> i64 {
        match self {
            Tick::Seconds(s) => s,
            Tick::Month => MONTH_SECONDS,
        }
    }
}

/// How far one tick runs on the wall clock: a number of calendar months, or of seconds
#[derive(Clone, Copy, Debug)]
pub struct TickStep {
    months: i64,
    seconds: i64,
}

impl TickStep {
    /// a whole number of years or months steps the calendar. Anything else is the same number of seconds each time
    pub fn of(interval: i64) -> Result<TickStep, Error> {
        if interval < 1 {
            return Err(Error::Argument("tickInterval must be a whole number of seconds, 1 or more".into()));
        }
        if interval % YEAR_SECONDS == 0 {
            return Ok(TickStep { months: interval / YEAR_SECONDS * 12, seconds: 0 });
        }
        if interval % MONTH_SECONDS == 0 {
            return Ok(TickStep { months: interval / MONTH_SECONDS, seconds: 0 });
        }
        Ok(TickStep { months: 0, seconds: interval })
    }

    /// the wall seconds one tick later. A month that is too short for the day overflows as `setUTCMonth` does
    pub fn add_to(&self, wall: i64) -> i64 {
        if self.months == 0 {
            return wall + self.seconds;
        }
        let day = floor_div(wall, DAY_SECONDS);
        let secs = modulo(wall, DAY_SECONDS);
        let (y, m, d) = civil_from_days(day);
        let index = y * 12 + (m - 1) + self.months;
        let ny = floor_div(index, 12);
        let nm = modulo(index, 12);
        (days_from_civil(ny, nm + 1, 1) + d - 1) * DAY_SECONDS + secs
    }
}
