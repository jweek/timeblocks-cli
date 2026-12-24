//! Calendar arithmetic on days since 1970-01-01, proleptic Gregorian, like a JavaScript Date in UTC.

use crate::jsnum::{floor_div, modulo};

/// days since 1970-01-01 of a year, month (1 to 12) and day (1 to 31 and beyond: it rolls on)
pub fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = floor_div(y, 400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// the year, month (1 to 12) and day of a count of days since 1970-01-01
pub fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = floor_div(z, 146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// `Date.UTC(year, month0, day) / 86400000` for whole days: a month or a day out of range rolls on
pub fn utc_days(year: i64, month0: i64, day: i64) -> i64 {
    let y = year + floor_div(month0, 12);
    let m0 = modulo(month0, 12);
    days_from_civil(y, m0 + 1, 1) + day - 1
}

pub fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// the days in a month (1 to 12) of a year
pub fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        _ => {
            if is_leap(y) { 29 } else { 28 }
        }
    }
}

/// the day of the week of a count of days: 0 is Sunday, as `getUTCDay`
pub fn weekday(days: i64) -> i64 {
    modulo(days + 4, 7)
}

/// the parts of one day, as a JavaScript Date in UTC gives them
#[derive(Clone, Copy, Debug)]
pub struct Civil {
    pub year: i64,
    /// 0 to 11
    pub month0: i64,
    /// 1 to 31
    pub date: i64,
    /// 0 is Sunday
    pub dow: i64,
    pub days_in_month: i64,
}

impl Civil {
    pub fn of_day(day: i64) -> Civil {
        let (year, m, date) = civil_from_days(day);
        Civil { year, month0: m - 1, date, dow: weekday(day), days_in_month: days_in_month(year, m) }
    }
}
