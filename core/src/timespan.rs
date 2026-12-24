use crate::civil::{days_from_civil, days_in_month, civil_from_days};
use crate::interval::Interval;
use crate::jsnum::{floor_div, modulo};
use crate::tick::DAY_SECONDS;

/// A length of time: a number of seconds, or of calendar months.
#[derive(Clone, Copy, Debug)]
pub struct TimeSpan {
    pub seconds: i64,
    pub months: i64,
}

impl TimeSpan {
    pub fn new(seconds: i64, months: i64) -> TimeSpan {
        TimeSpan { seconds, months }
    }

    /// the span of `value` units. A unit of a month or a year is months, otherwise seconds
    pub fn of(value: i64, unit: i64) -> TimeSpan {
        if unit == Interval::MONTH {
            return TimeSpan::new(0, value);
        }
        if unit == Interval::YEAR {
            return TimeSpan::new(0, value * 12);
        }
        TimeSpan::new(value * unit, 0)
    }

    /// the moment `times` of this span after t. A month too short for the day gives the last day of it
    pub fn add(&self, t: i64, times: i64) -> i64 {
        if self.months == 0 {
            return t + self.seconds * times;
        }
        let day = floor_div(t, DAY_SECONDS);
        let secs = modulo(t, DAY_SECONDS);
        let (year, m, date) = civil_from_days(day);
        let index = year * 12 + (m - 1) + self.months * times;
        let ny = floor_div(index, 12);
        let nm = modulo(index, 12) + 1;
        let last_day = days_in_month(ny, nm);
        (days_from_civil(ny, nm, date.min(last_day))) * DAY_SECONDS + secs
    }

    /// whether an occurrence every this span, lasting `lasts`, always lasts until the next one starts or
    /// later. a span of months varies in length, so a mix of months and seconds is judged by the
    /// shortest and longest a month can be
    pub fn joins(&self, lasts: &TimeSpan) -> bool {
        if self.months != 0 && lasts.months != 0 {
            return lasts.months >= self.months;
        }
        if self.months == 0 && lasts.months == 0 {
            return lasts.seconds >= self.seconds;
        }
        if self.months != 0 {
            return lasts.seconds >= 31 * DAY_SECONDS * self.months;
        }
        self.seconds <= 28 * DAY_SECONDS * lasts.months
    }

    /// about how long the span is, in seconds
    pub fn length(&self) -> f64 {
        if self.seconds != 0 {
            self.seconds as f64
        } else {
            self.months as f64 * 30.4375 * DAY_SECONDS as f64
        }
    }
}
