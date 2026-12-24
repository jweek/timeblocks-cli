//! A duration with calendar units, such as `1y + 6m` or `1d + 2h - 15n`.

use jiff::civil::{Date, DateTime};

/// a length of time: whole months of the calendar, and seconds of elapsed time
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duration {
    pub months: i64,
    pub seconds: i64,
}

impl Duration {
    /// terms of a number and a unit joined by + and -: y, m (month), w, d, h, n (minute) and s
    pub fn parse(text: &str) -> Result<Duration, String> {
        let bad = |why: &str| format!("\"{text}\" is not a duration such as 1y, 6m or 1d + 2h - 15n: {why}");
        let chars: Vec<char> = text.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        if chars.is_empty() {
            return Err(bad("it is empty"));
        }
        let (mut months, mut seconds) = (0i64, 0i64);
        let mut i = 0;
        while i < chars.len() {
            let mut sign = 1;
            if chars[i] == '+' || chars[i] == '-' {
                if chars[i] == '-' {
                    sign = -1;
                }
                i += 1;
            } else if i > 0 {
                return Err(bad("terms are joined with + or -"));
            }
            let from = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if from == i {
                return Err(bad("each term is a number and a unit"));
            }
            let number: i64 = chars[from..i].iter().collect::<String>().parse().map_err(|_| bad("a number is too large"))?;
            let overflow = || bad("it is too large");
            match chars.get(i) {
                Some('y') => months = months.checked_add(sign * number.checked_mul(12).ok_or_else(overflow)?).ok_or_else(overflow)?,
                Some('m') => months = months.checked_add(sign * number).ok_or_else(overflow)?,
                Some(unit @ ('s' | 'n' | 'h' | 'd' | 'w')) => {
                    let each = match unit {
                        's' => 1,
                        'n' => 60,
                        'h' => 3600,
                        'd' => 86_400,
                        _ => 7 * 86_400,
                    };
                    seconds = seconds.checked_add(sign * number.checked_mul(each).ok_or_else(overflow)?).ok_or_else(overflow)?;
                }
                Some(other) => return Err(bad(&format!("\"{other}\" is not a unit; use y, m, w, d, h, n or s"))),
                None => return Err(bad("each term is a number and a unit")),
            }
            i += 1;
        }
        Ok(Duration { months, seconds })
    }

    /// whether it is longer than nothing, a month counting as 28 days or more
    pub fn is_positive(&self) -> bool {
        self.months.saturating_mul(28 * 86_400).saturating_add(self.seconds) > 0 && self.months >= 0
    }

    /// the wall clock `months` after `start`, or None if the month has no such day
    pub fn add_months(start: DateTime, months: i64) -> Option<DateTime> {
        let total = i64::from(start.year()) * 12 + i64::from(start.month()) - 1 + months;
        let year = i16::try_from(total.div_euclid(12)).ok()?;
        let month = (total.rem_euclid(12) + 1) as i8;
        let date = Date::new(year, month, start.day()).ok()?;
        Some(date.to_datetime(start.time()))
    }
}
