//! `--from`, `--at` and `--to`: a wall clock written as the start of an R block is: a date, a time or both.

use timeblocks_core::Schedule;

/// a moment on the wall clock of a zone, and how much time the text names
pub struct Moment {
    pub ms: i64,
    /// seconds in the finest part written: a day for a date, a month for YYYY/M, an hour, a minute
    /// or a second for a time, as many parts as were written
    pub seconds: i64,
}

pub struct At;

impl At {
    /// the instant, in milliseconds, that `text` shows on the wall clock of the schedule's zone.
    /// `now_ms` fills in what the text leaves out: today for a time alone, this year for M/D
    pub fn instant(name: &str, text: &str, schedule: &Schedule, now_ms: i64) -> Result<i64, String> {
        Self::parse(name, text, schedule, now_ms).map(|moment| moment.ms)
    }

    /// the instant, and the length of the finest part written
    pub fn parse(name: &str, text: &str, schedule: &Schedule, now_ms: i64) -> Result<Moment, String> {
        let bad = || format!("{name} \"{text}\" is not a date and time such as 2026/12/24 9:00");
        let parts: Vec<&str> = text.split_whitespace().collect();
        let today = schedule.wall_clock(now_ms);
        let mut date: Option<(i64, i64, i64)> = None;
        let mut time: Option<(i64, i64, i64)> = None;
        let mut date_seconds = 86_400;
        let mut time_seconds = 0;
        if parts.is_empty() || parts.len() > 2 {
            return Err(bad());
        }
        for part in &parts {
            if part.contains('/') {
                if date.is_some() {
                    return Err(bad());
                }
                let words: Vec<&str> = part.split('/').collect();
                let n = Self::numbers(part, '/').ok_or_else(bad)?;
                date = Some(match n.as_slice() {
                    [y, m, d] => (*y, *m, *d),
                    // YYYY/M is the first of that month, M/D is that day of this year
                    [y, m] if words[0].len() == 4 => {
                        date_seconds = Self::month_seconds(*y, *m).ok_or_else(bad)?;
                        (*y, *m, 1)
                    }
                    [m, d] => (today.year, *m, *d),
                    _ => return Err(bad()),
                });
            } else {
                if time.is_some() {
                    return Err(bad());
                }
                let n = Self::numbers(part, ':').ok_or_else(bad)?;
                time = Some(match n.as_slice() {
                    [h] => {
                        time_seconds = 3600;
                        (*h, 0, 0)
                    }
                    [h, m] => {
                        time_seconds = 60;
                        (*h, *m, 0)
                    }
                    [h, m, s] => {
                        time_seconds = 1;
                        (*h, *m, *s)
                    }
                    _ => return Err(bad()),
                });
            }
        }
        let (y, m, d) = date.unwrap_or((today.year, today.month, today.day));
        let (h, n, s) = time.unwrap_or((0, 0, 0));
        let ms = schedule.to_instant(y, m, d, h, n, s).map_err(|e| format!("{name} \"{text}\": {}", e.message()))?;
        Ok(Moment { ms, seconds: if time_seconds > 0 { time_seconds } else { date_seconds } })
    }

    /// true if `text` is a date of the right form whose month has no such day, such as 2/30
    pub fn missing_day(text: &str, schedule: &Schedule, now_ms: i64) -> bool {
        let Some(part) = text.split_whitespace().find(|p| p.contains('/')) else { return false };
        let words: Vec<&str> = part.split('/').collect();
        let Some(n) = Self::numbers(part, '/') else { return false };
        let (y, m, d) = match n.as_slice() {
            [y, m, d] => (*y, *m, *d),
            [m, d] if words[0].len() != 4 => (i64::from(schedule.wall_clock(now_ms).year), *m, *d),
            _ => return false,
        };
        let valid = |y: i64| i16::try_from(y).ok().and_then(|y| jiff::civil::Date::new(y, i8::try_from(m).ok()?, i8::try_from(d).ok()?).ok());
        (1..=12).contains(&m) && (1..=31).contains(&d) && valid(y).is_none() && i16::try_from(y).is_ok_and(|y| (1..=9999).contains(&y))
    }

    /// the seconds in a calendar month, counting every day as 24 hours
    fn month_seconds(year: i64, month: i64) -> Option<i64> {
        let date = jiff::civil::Date::new(i16::try_from(year).ok()?, i8::try_from(month).ok()?, 1).ok()?;
        Some(i64::from(date.days_in_month()) * 86_400)
    }

    /// "a/b/c" or "a:b:c" as numbers
    fn numbers(text: &str, separator: char) -> Option<Vec<i64>> {
        text.split(separator).map(|p| p.parse::<i64>().ok()).collect()
    }
}
