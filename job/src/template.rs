//! The placeholders of a command line.

use crate::job::Job;
use crate::shell::Shell;
use crate::stamp::Stamp;
use crate::stretch::Stretch;
use crate::trigger::Trigger;
use serde_json::{json, Value};

pub struct Template;

impl Template {
    /// the command of a trigger with its placeholders filled
    pub fn fill(job: &Job, trigger: &Trigger, shell: Shell) -> Result<String, String> {
        let command = job.commands.get(&trigger.hook).ok_or_else(|| format!("no {}", trigger.hook.key()))?;
        let zone = job.schedule.zone();
        let known = |ms: i64| (ms != Stretch::UNKNOWN).then(|| Stamp::of(zone, ms));
        let start = match trigger.spans.iter().map(|s| s.start).min().and_then(known) {
            Some(start) => start,
            None => shell.quote("")?,
        };
        // the last end: none if one of them has none
        let end = trigger.spans.iter().map(|s| s.end).try_fold(None, |last: Option<i64>, end| end.map(|end| last.max(Some(end)))).flatten();
        let end = match end {
            Some(ms) => Stamp::of(zone, ms),
            None => shell.quote("")?,
        };

        let mut line = String::new();
        let mut rest = command.as_str();
        while let Some(open) = rest.find('{') {
            line.push_str(&rest[..open]);
            rest = &rest[open..];
            let Some(close) = rest.find('}') else { break };
            let inside = &rest[1..close];
            let escaped = inside.starts_with('!');
            let name = inside.strip_prefix('!').unwrap_or(inside);
            let value = match name.to_ascii_lowercase().as_str() {
                "handle" => Some(job.name.clone()),
                "label" => Some(if escaped { String::new() } else { shell.quote(&job.label)? }),
                "start" => Some(start.clone()),
                "end" => Some(end.clone()),
                "count" => Some(trigger.spans.len().to_string()),
                "spans" => Some(
                    trigger
                        .spans
                        .iter()
                        .map(|s| format!("{}/{}", known(s.start).unwrap_or_default(), s.end.map(|e| Stamp::of(zone, e)).unwrap_or_default()))
                        .collect::<Vec<_>>()
                        .join(" "),
                ),
                _ => None,
            };
            match value {
                Some(_) if escaped => line.push_str(&format!("{{{name}}}")),
                Some(value) => line.push_str(&value),
                // not a placeholder: only the brace is taken, so that one inside it is still found
                None => {
                    line.push('{');
                    rest = &rest[1..];
                    continue;
                }
            }
            rest = &rest[close + 1..];
        }
        line.push_str(rest);
        if line.len() > shell.limit() {
            return Err(format!("the command line is {} characters, more than the {} the shell takes", line.len(), shell.limit()));
        }
        Ok(line)
    }

    /// what the command reads on its standard input
    pub fn input(job: &Job, trigger: &Trigger) -> String {
        let zone = job.schedule.zone();
        let spans: Vec<Value> = trigger
            .spans
            .iter()
            .map(|s| json!({"start": (s.start != Stretch::UNKNOWN).then(|| Stamp::of(zone, s.start)), "end": s.end.map(|e| Stamp::of(zone, e))}))
            .collect();
        json!({"handle": job.name, "label": job.label, "hook": trigger.hook.key(), "spans": spans}).to_string()
    }
}
