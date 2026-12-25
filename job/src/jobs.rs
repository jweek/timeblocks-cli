//! The jobs of a tb file.

use crate::hook::Hook;
use crate::job::{Job, DEFAULT_MISS_TIMER};
use std::collections::BTreeMap;
use tbfile::{Level, TbFile};
use timeblocks::cli::Cli;
use timeblocks::interval::Interval;
use timeblocks_core::Schedule;

pub struct Jobs {
    pub zone: String,
    pub list: Vec<Job>,
}

impl Jobs {
    /// reads the file at `path`, with the zone of `--tz` if given
    pub fn read(path: &str, tz: Option<&str>) -> Result<Jobs, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("cannot read {path}: {e}"))?;
        Self::parse(&text, tz).map_err(|message| format!("{path}: {message}"))
    }

    pub fn parse(text: &str, tz: Option<&str>) -> Result<Jobs, String> {
        let file = TbFile::parse(text);
        let problem = file.problems().into_iter().next().or_else(|| file.lint().into_iter().find(|f| f.level == Level::Error));
        if let Some(problem) = problem {
            return Err(problem.text());
        }
        let zone = Cli::zone_of(tz, &file)?;
        Schedule::new("NONE", &zone).map_err(|e| e.message().to_string())?;

        for meta in file.metas().iter().filter(|m| m.key.starts_with("x-on-")) {
            let hook = meta.key.strip_suffix("-timeout").unwrap_or(&meta.key);
            if Hook::of(hook).is_none() {
                return Err(format!("{}: \"{}\" is not a hook", meta.row, meta.key));
            }
            if meta.name.is_empty() {
                return Err(format!("{}: a hook belongs to a query, not to the file: @handle.{}", meta.row, meta.key));
            }
        }

        let mut list = Vec::new();
        for (index, entry) in file.entries().into_iter().enumerate() {
            let Some(name) = entry.name.clone() else { continue };
            // the last line written for a key is the one that counts
            let value = |key: &str| file.metas().iter().rev().find(|m| m.name == name.to_lowercase() && m.key == key);
            let mut commands = BTreeMap::new();
            let mut timeouts = BTreeMap::new();
            for hook in Hook::ALL {
                if let Some(meta) = value(hook.key()) {
                    if meta.value.is_empty() {
                        return Err(format!("{}: {} has no command", meta.row, meta.key));
                    }
                    commands.insert(hook, meta.value.clone());
                }
                let key = format!("{}-timeout", hook.key());
                if let Some(meta) = value(&key) {
                    let seconds = Self::seconds(&meta.value, 0).map_err(|e| format!("{}: {key} {e}", meta.row))?;
                    timeouts.insert(hook, seconds);
                }
            }
            if commands.is_empty() {
                continue;
            }
            let interval = match value("x-interval") {
                Some(meta) => Interval::seconds(&meta.value).map_err(|e| format!("{}: x-interval {e}", meta.row))?,
                None => 60,
            };
            let miss_timer = match value("x-miss-timer") {
                Some(meta) => Self::seconds(&meta.value, 1).map_err(|e| format!("{}: x-miss-timer {e}", meta.row))?,
                None => DEFAULT_MISS_TIMER,
            };
            let expression = file.expand_entry(index).map_err(|p| format!("{}: {}: {}", p.row, p.label, p.message))?;
            let schedule = Schedule::new(&expression, &zone).map_err(|e| format!("{}: {name}: {}", entry.row, e.message()))?;
            let wall = Schedule::new(&expression, "UTC").map_err(|e| format!("{}: {name}: {}", entry.row, e.message()))?;
            let label = file.label(&name).unwrap_or(&name).to_string();
            list.push(Job { name, label, expression, schedule, wall, commands, timeouts, interval, miss_timer });
        }
        Ok(Jobs { zone, list })
    }

    /// a number of seconds or an interval, `least` or more
    fn seconds(text: &str, least: i64) -> Result<i64, String> {
        let seconds = match text.parse::<i64>() {
            Ok(number) => number,
            Err(_) => Interval::seconds(text)?,
        };
        if seconds < least {
            return Err(format!("\"{text}\" must be {least} or more seconds"));
        }
        Ok(seconds)
    }
}
