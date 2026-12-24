use crate::describelabels::DescribeLabels;
use crate::describetime::DescribeTime;
use crate::jsnum::fmt_num;
use crate::token::{DateParts, RArgs};

/// The text of an R block.
pub struct DescribeRepeat;

impl DescribeRepeat {
    fn code(units: i64) -> &'static str {
        match units {
            1 => "S",
            60 => "N",
            3_600 => "H",
            86_400 => "D",
            604_800 => "W",
            2_592_000 => "M",
            31_536_000 => "Y",
            _ => "UNKNOWN",
        }
    }

    fn name(units: i64) -> &'static str {
        match Self::code(units) {
            "Y" => "year",
            "M" => "month",
            "W" => "week",
            "D" => "day",
            "H" => "hour",
            "N" => "min",
            _ => "sec",
        }
    }

    /// the date of a start, as `Dec 25`, `Mar 2023` or `2023-01-05`, or "" when it has none
    pub fn date(date: &DateParts) -> String {
        let pad = |n: f64| format!("{:0>2}", fmt_num(n));
        let month = |m: f64| DescribeLabels::month(m as i64);
        match (date.y, date.m, date.d) {
            (Some(y), Some(m), Some(d)) => format!("{}-{}-{}", fmt_num(y), pad(m), pad(d)),
            (Some(y), Some(m), None) => format!("{} {}", month(m), fmt_num(y)),
            (Some(y), None, _) => fmt_num(y),
            (None, Some(m), Some(d)) => format!("{} {}", month(m), fmt_num(d)),
            _ => String::new(),
        }
    }

    fn unit(count: i64, units: i64) -> String {
        let name = Self::name(units);
        if count == 1 || name == "min" || name == "sec" {
            name.to_string()
        } else {
            format!("{name}s")
        }
    }

    pub fn text(r: &RArgs) -> String {
        let (interval, duration) = (&r.interval, &r.duration);
        let mut text = if interval.value == 1 {
            format!("every {}", Self::unit(1, interval.units))
        } else {
            format!("every {} {}", interval.value, Self::unit(interval.value, interval.units))
        };
        text.push_str(&format!(" for {} {}", duration.value, Self::unit(duration.value, duration.units)));
        let date = Self::date(&r.start_date);
        let time = if r.start_time.is_empty() { String::new() } else { DescribeTime::clock(&r.start_time) };
        let from = [date.as_str(), time.as_str()].iter().filter(|s| !s.is_empty()).cloned().collect::<Vec<_>>().join(" ");
        if !from.is_empty() {
            text.push_str(&format!(" from {from}"));
        }
        if date.is_empty() && !time.is_empty() {
            text.push_str(" each day");
        } else if !date.is_empty() && r.start_date.y.is_none() && !(Self::code(interval.units) == "Y" && interval.value == 1) {
            text.push_str(" each year");
        }
        let times = |n: i64| if n == 1 { "time" } else { "times" };
        if r.count > 0 {
            text.push_str(&format!(", {} {}", r.count, times(r.count)));
        } else if r.count < 0 {
            text.push_str(&format!(", {} {} ending at {from}", -r.count, times(-r.count)));
        }
        text
    }
}
