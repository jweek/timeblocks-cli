use crate::civil::{civil_from_days, utc_days};
use crate::error::LimitError;
use crate::jsnum::{floor_div, number};
use crate::pattern::{Pattern, Window};
use crate::periodic::Periodic;
use crate::source::{Source, INF};
use crate::stepbudget::StepBudget;
use crate::tick::DAY_SECONDS;
use crate::timespan::TimeSpan;
use crate::token::RArgs;

const NEG_INF: i64 = i64::MIN;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Period {
    Day,
    Year,
}

/// R block: occurrences at anchor + k * interval. A start without a date repeats
/// every day, and one without a year every year, each from its own anchor.
pub struct Repeat {
    every: TimeSpan,
    lasts: TimeSpan,
    count: i64,
    time_of_day: i64,
    year: Option<i64>,
    month: Option<i64>,
    day: Option<i64>,
    period: Option<Period>,
    always: bool,
    /// each occurrence lasts until the next one has started or later
    joined: bool,
}

fn part(x: Option<f64>) -> Option<i64> {
    // a part that is not a number never matches anything. it is held at 0
    x.map(|v| if v.is_nan() { 0 } else { v as i64 })
}

impl Repeat {
    pub fn new(args: &RArgs) -> Repeat {
        let every = TimeSpan::of(args.interval.value, args.interval.units);
        let lasts = TimeSpan::of(args.duration.value, args.duration.units);
        let time = if args.start_time.is_empty() { "0" } else { args.start_time.as_str() };
        let mut it = time.split(':').map(|p| number(p) as i64);
        let h = it.next().unwrap_or(0);
        let n = it.next().unwrap_or(0);
        let s = it.next().unwrap_or(0);
        let time_of_day = h * 3600 + n * 60 + s;
        let (y, m, d) = (part(args.start_date.y), part(args.start_date.m), part(args.start_date.d));
        let period = if y.is_some() {
            None
        } else if m.is_none() && d.is_none() {
            Some(Period::Day)
        } else {
            Some(Period::Year)
        };
        let joined = every.joins(&lasts);
        // without a fixed start date the pattern starts over each day or year, which
        // can leave a gap before the next start
        let always = (args.count == 0 && joined && period.is_none())
            // a start every day that lasts a day or more runs into the next one
            || (period == Some(Period::Day) && (lasts.months > 0 || lasts.seconds >= DAY_SECONDS));
        Repeat {
            every,
            lasts,
            count: args.count,
            time_of_day,
            year: y,
            month: m,
            day: d,
            period,
            always,
            joined,
        }
    }

    /// on at every moment, so it needs no working out
    pub fn is_always(&self) -> bool {
        self.always
    }

    /// the occurrences as start = origin + k * every, each lasting a fixed number
    /// of seconds, when that is all there is to them. None for month and year
    /// spans and for repeats that start over every year or each day unevenly
    pub fn periodic(&self) -> Option<Periodic> {
        let (every, lasts) = (&self.every, &self.lasts);
        if every.months != 0 || lasts.months != 0 {
            return None;
        }
        if lasts.seconds <= 0 || lasts.seconds >= every.seconds {
            return None;
        }
        let origin = if self.period.is_none() {
            self.anchor(0)
        } else if self.period == Some(Period::Day) && self.count == 0 && DAY_SECONDS % every.seconds == 0 {
            self.time_of_day
        } else {
            return None;
        };
        Some(Periodic {
            origin,
            every: every.seconds,
            lasts: lasts.seconds,
            first: if self.count != 0 { Some(self.first_k()) } else { None },
            last: if self.count != 0 { Some(self.last_k()) } else { None },
        })
    }

    /// the first and last occurrence numbers a count allows. the start is number 0
    fn first_k(&self) -> i64 {
        if self.count > 0 { 0 } else { self.count + 1 }
    }

    fn last_k(&self) -> i64 {
        if self.count > 0 { self.count - 1 } else { 0 }
    }

    /// the repeat as a pattern, when it is periodic and has no count
    pub fn pattern(&self) -> Option<Pattern> {
        let p = self.periodic()?;
        if p.first.is_some() {
            return None;
        }
        Some(Pattern::make(
            p.every,
            vec![Window { start: crate::jsnum::modulo(p.origin, p.every), length: p.lasts }],
        ))
    }

    fn period_of(&self, t: i64) -> i64 {
        if self.period == Some(Period::Year) {
            return civil_from_days(floor_div(t, DAY_SECONDS)).0;
        }
        floor_div(t, DAY_SECONDS)
    }

    fn period_start(&self, p: i64) -> i64 {
        if self.period == Some(Period::Year) {
            return utc_days(p, 0, 1) * DAY_SECONDS;
        }
        p * DAY_SECONDS
    }

    fn anchor(&self, p: i64) -> i64 {
        if self.period == Some(Period::Day) {
            return p * DAY_SECONDS + self.time_of_day;
        }
        let year = if self.period == Some(Period::Year) { p } else { self.year.unwrap_or(0) };
        utc_days(year, self.month.unwrap_or(1) - 1, self.day.unwrap_or(1)) * DAY_SECONDS + self.time_of_day
    }

    /// when occurrence k ends. month ends are counted from the anchor, so that a
    /// start on the 31st does not leave gaps after shorter months
    fn end_of(&self, anchor: i64, k: i64) -> i64 {
        if self.every.months != 0 && self.lasts.months != 0 {
            let months = self.every.months * k + self.lasts.months;
            return TimeSpan::new(0, months).add(anchor, 1);
        }
        self.lasts.add(self.every.add(anchor, k), 1)
    }

    /// the last k whose occurrence starts at or before t
    fn last_at(&self, anchor: i64, t: i64) -> i64 {
        let mut k = ((t - anchor) as f64 / self.every.length()).floor() as i64;
        if self.every.months != 0 {
            while self.every.add(anchor, k) > t {
                k -= 1;
            }
            while self.every.add(anchor, k + 1) <= t {
                k += 1;
            }
        }
        k
    }

    /// the occurrences that start in period p (all of them without a period)
    fn bounds(&self, p: i64) -> (i64, i64, i64) {
        let anchor = self.anchor(p);
        let mut from = if self.count != 0 { self.first_k() } else { NEG_INF };
        let mut to = if self.count != 0 { self.last_k() } else { INF };
        if self.period.is_some() {
            from = from.max(self.last_at(anchor, self.period_start(p) - 1) + 1);
            to = to.min(self.last_at(anchor, self.period_start(p + 1) - 1));
        }
        (anchor, from, to)
    }

    /// when the occurrences covering t end, or t if none does
    fn covered_until(&self, t: i64) -> i64 {
        let mut until = t;
        let current = if self.period.is_some() { self.period_of(t) } else { 0 };
        // earlier periods can run on into this one
        let period_length = if self.period == Some(Period::Year) { 365 * DAY_SECONDS } else { DAY_SECONDS };
        let back = if self.period.is_some() {
            (self.lasts.length() / period_length as f64).ceil() as i64
        } else {
            0
        };
        let mut p = current - back;
        while p <= current {
            let (anchor, from, to) = self.bounds(p);
            let k = self.last_at(anchor, t).min(to);
            if self.joined && k >= from && to != INF {
                // each one runs into the next, so it lasts until the last one ends
                if self.end_of(anchor, k) > t {
                    until = until.max(self.end_of(anchor, to));
                }
                p += 1;
                continue;
            }
            // month lengths vary, so the one before may reach further
            let mut i = if from == NEG_INF { k - 1 } else { from.max(k - 1) };
            while i <= k {
                let end = self.end_of(anchor, i);
                if end > until {
                    until = end;
                }
                i += 1;
            }
            p += 1;
        }
        until
    }

    fn next_start(&self, t: i64) -> i64 {
        let current = if self.period.is_some() { self.period_of(t) } else { 0 };
        let last = current + if self.period.is_some() { 2 } else { 0 };
        let mut p = current;
        while p <= last {
            let (anchor, from, to) = self.bounds(p);
            let k = (self.last_at(anchor, t) + 1).max(from);
            if k <= to {
                return self.every.add(anchor, k);
            }
            p += 1;
        }
        INF
    }
}

impl Source for Repeat {
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError> {
        if self.always {
            return Ok(if want { t } else { INF });
        }
        if want {
            return Ok(if self.covered_until(t) > t { t } else { self.next_start(t) });
        }
        let mut at = t;
        while at < limit {
            budget.step()?;
            let until = self.covered_until(at);
            if until == at {
                break;
            }
            at = until;
        }
        Ok(at)
    }
}

