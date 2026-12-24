//! How times and results are written.

use timeblocks_core::{Schedule, Span};

pub struct Output;

impl Output {
    /// `YYYY/M/D hh:mm:ss` on the wall clock of the schedule's zone. It is a valid `--at`
    pub fn wall(schedule: &Schedule, ms: i64) -> String {
        let w = schedule.wall_clock(ms);
        format!("{}/{}/{} {:02}:{:02}:{:02}", w.year, w.month, w.day, w.hour, w.minute, w.second)
    }

    /// the result of `next` or `prev` as one JSON object
    pub fn json(schedule: &Schedule, found: Option<i64>) -> String {
        let zone = Self::quote(schedule.zone().name());
        match found {
            Some(ms) => {
                let instant = jiff::Timestamp::from_millisecond(ms).map(|t| t.to_string()).unwrap_or_default();
                format!(
                    "{{\"wall\": {}, \"instant\": {}, \"zone\": {}}}",
                    Self::quote(&Self::wall(schedule, ms)),
                    Self::quote(&instant),
                    zone
                )
            }
            None => format!("{{\"wall\": null, \"instant\": null, \"zone\": {zone}}}"),
        }
    }

    /// the answer of `check` as one JSON object: whether it is on, from when, and for how many seconds
    pub fn check_json(schedule: &Schedule, on: bool, at: i64, seconds: i64) -> String {
        format!(
            "{{\"on\": {}, \"wall\": {}, \"seconds\": {}, \"zone\": {}}}",
            on,
            Self::quote(&Self::wall(schedule, at)),
            seconds,
            Self::quote(schedule.zone().name())
        )
    }

    /// check_json with the label of the query first
    pub fn check_json_labelled(label: &str, schedule: &Schedule, on: bool, at: i64, seconds: i64) -> String {
        let body = Self::check_json(schedule, on, at, seconds);
        format!("{{\"label\": {}, {}", Self::quote(label), &body[1..])
    }

    /// `YYYY-MM-DDThh:mm:ssZ`, or null
    pub fn instant_json(ms: Option<i64>) -> String {
        match ms {
            Some(ms) => Self::quote(&jiff::Timestamp::from_millisecond(ms).map(|t| t.to_string()).unwrap_or_default()),
            None => "null".to_string(),
        }
    }

    /// one span as `start to end`, with `...` for a side that goes past the window
    pub fn span_line(schedule: &Schedule, span: &Span) -> String {
        let side = |ms: Option<i64>| ms.map(|ms| Self::wall(schedule, ms)).unwrap_or_else(|| "...".to_string());
        format!("{} to {}", side(span.start_ms), side(span.end_ms))
    }

    /// one query's spans: its handle and label, then the spans as `spans_json` has them
    pub fn query_spans_json(handle: Option<&str>, label: &str, schedule: &Schedule, spans: &[Span]) -> String {
        let all = Self::spans_json(schedule, spans);
        let list = &all[all.find("\"spans\"").unwrap_or(0)..all.len() - 1];
        let handle = handle.map(Self::quote).unwrap_or_else(|| "null".to_string());
        format!("{{\"handle\": {handle}, \"label\": {}, {list}}}", Self::quote(label))
    }

    /// the spans as one JSON object
    pub fn spans_json(schedule: &Schedule, spans: &[Span]) -> String {
        let wall = |ms: Option<i64>| ms.map(|ms| Self::quote(&Self::wall(schedule, ms))).unwrap_or_else(|| "null".to_string());
        let items: Vec<String> = spans
            .iter()
            .map(|r| {
                let seconds = match (r.start_ms, r.end_ms) {
                    (Some(a), Some(b)) => ((b - a) / 1000).to_string(),
                    _ => "null".to_string(),
                };
                format!(
                    "{{\"start\": {}, \"end\": {}, \"startInstant\": {}, \"endInstant\": {}, \"seconds\": {}}}",
                    wall(r.start_ms),
                    wall(r.end_ms),
                    Self::instant_json(r.start_ms),
                    Self::instant_json(r.end_ms),
                    seconds
                )
            })
            .collect();
        format!("{{\"zone\": {}, \"spans\": [{}]}}", Self::quote(schedule.zone().name()), items.join(", "))
    }

    /// seconds as the parts of `Nd Nh Nm Ns` that are not zero, or `0s`
    pub fn duration(seconds: i64) -> String {
        if seconds <= 0 {
            return "0s".to_string();
        }
        let parts = [(seconds / 86_400, "d"), (seconds % 86_400 / 3600, "h"), (seconds % 3600 / 60, "m"), (seconds % 60, "s")];
        parts.iter().filter(|(n, _)| *n > 0).map(|(n, u)| format!("{n}{u}")).collect::<Vec<_>>().join(" ")
    }

    pub fn sum_json(schedule: &Schedule, seconds: i64, ticks: Option<(usize, usize)>) -> String {
        let zone = Self::quote(schedule.zone().name());
        match ticks {
            Some((on, of)) => format!("{{\"zone\": {zone}, \"seconds\": {seconds}, \"ticks\": {on}, \"of\": {of}}}"),
            None => format!("{{\"zone\": {zone}, \"seconds\": {seconds}}}"),
        }
    }

    pub fn quote(text: &str) -> String {
        let mut out = String::from("\"");
        for c in text.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
}
