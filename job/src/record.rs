//! One line of `tbjob.log`, as JSON.

use crate::hook::Hook;
use crate::stretch::Stretch;
use crate::trigger::Trigger;
use serde_json::{json, Value};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    /// when the line was written, in milliseconds
    pub at: i64,
    /// `start`, `exit`, `failed`, `interrupted`, `recovered`, `missed`, `no command`, `no x-on-miss` or `skipped`
    pub event: String,
    /// the run, which ties its start to its end
    pub run: Option<u64>,
    pub job: String,
    pub hook: Option<Hook>,
    pub time: Option<i64>,
    pub spans: Vec<Stretch>,
    /// the exit code, or what went wrong
    pub note: String,
}

impl Record {
    pub fn of(at: i64, event: &str, run: Option<u64>, trigger: &Trigger) -> Record {
        Record {
            at,
            event: event.to_string(),
            run,
            job: trigger.job.clone(),
            hook: Some(trigger.hook),
            time: Some(trigger.time),
            spans: trigger.spans.clone(),
            note: String::new(),
        }
    }

    /// a line about a run that has started
    pub fn about(at: i64, event: &str, run: u64, job: &str, note: &str) -> Record {
        Record { at, event: event.to_string(), run: Some(run), job: job.to_string(), hook: None, time: None, spans: Vec::new(), note: note.to_string() }
    }

    pub fn write(&self) -> String {
        let spans: Vec<Value> = self.spans.iter().map(|s| json!([s.start, s.end])).collect();
        json!({
            "at": self.at, "event": self.event, "run": self.run, "job": self.job,
            "hook": self.hook.map(Hook::key), "time": self.time, "spans": spans, "note": self.note,
        })
        .to_string()
    }

    /// None for a line that is not a record, such as one cut off by a crash
    pub fn read(line: &str) -> Option<Record> {
        let v: Value = serde_json::from_str(line).ok()?;
        Some(Record {
            at: v["at"].as_i64()?,
            event: v["event"].as_str()?.to_string(),
            run: v["run"].as_u64(),
            job: v["job"].as_str()?.to_string(),
            hook: v["hook"].as_str().and_then(Hook::of),
            time: v["time"].as_i64(),
            spans: v["spans"]
                .as_array()
                .map(|a| a.iter().filter_map(|s| Some(Stretch { start: s[0].as_i64()?, end: s[1].as_i64() })).collect())
                .unwrap_or_default(),
            note: v["note"].as_str().unwrap_or("").to_string(),
        })
    }
}
