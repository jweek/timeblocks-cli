//! Decides what is due. It reads no clock and runs nothing: each `step` is told the time.

use crate::hook::Hook;
use crate::job::Job;
use crate::memory::{Known, Memory};
use crate::stretch::Stretch;
use crate::timetable::Timetable;
use crate::trigger::Trigger;
use std::collections::{BTreeMap, HashSet};

/// the most spans a miss takes
pub const MOST_MISSED: usize = 10_000;
/// how far before the heartbeat triggers are looked for
const LOOK_BACK: i64 = 60_000;

/// a trigger by its job (lower case), hook and time
pub type Key = (String, Hook, i64);

#[derive(Debug, Default)]
pub struct Plan {
    /// what is to run, a job's miss first
    pub run: Vec<Trigger>,
    /// what was dealt with and runs nothing, with why: kept in the log so that it is not found again
    pub passed: Vec<(Trigger, &'static str)>,
    /// errors of a query, such as one over the evaluator's limit
    pub errors: Vec<String>,
}

pub struct Scheduler {
    pub jobs: Vec<Job>,
    pub memory: Memory,
    seen: HashSet<Key>,
    /// the time everything has been dealt with up to
    cursor: i64,
    /// jobs that are new or edited, to be brought in line with their query
    fresh: HashSet<String>,
    /// by job: the spans of runs that were interrupted, and those runs
    interrupted: BTreeMap<String, (Vec<Stretch>, Vec<u64>)>,
}

impl Scheduler {
    pub fn new(jobs: Vec<Job>, memory: Memory, seen: HashSet<Key>, now: i64) -> Scheduler {
        let now = Self::floor(now);
        let cursor = memory.heartbeat.map(|beat| Self::floor(beat) - LOOK_BACK).unwrap_or(now).min(now);
        let mut scheduler = Scheduler { jobs: Vec::new(), memory, seen, cursor, fresh: HashSet::new(), interrupted: BTreeMap::new() };
        scheduler.replace(jobs, now);
        scheduler
    }

    fn floor(ms: i64) -> i64 {
        ms.div_euclid(1000) * 1000
    }

    pub fn cursor(&self) -> i64 {
        self.cursor
    }

    /// takes the jobs of a file that was read at `now`
    pub fn replace(&mut self, jobs: Vec<Job>, now: i64) {
        let now = Self::floor(now);
        let mut known = BTreeMap::new();
        for job in &jobs {
            let key = job.key();
            let kept = match self.memory.jobs.remove(&key) {
                Some(mut kept) => {
                    if kept.expression != job.expression {
                        kept.expression = job.expression.clone();
                        self.fresh.insert(key.clone());
                    }
                    kept
                }
                None => {
                    self.fresh.insert(key.clone());
                    Known { first_seen: now, active: None, expression: job.expression.clone() }
                }
            };
            known.insert(key, kept);
        }
        // a job that is gone is forgotten
        self.memory.jobs = known;
        self.jobs = jobs;
    }

    /// a run that was cut off: its spans go to the job's next miss
    pub fn interrupt(&mut self, job: &str, spans: Vec<Stretch>, run: u64) {
        let entry = self.interrupted.entry(job.to_lowercase()).or_default();
        entry.0.extend(spans);
        entry.1.push(run);
    }

    /// forgets triggers too old to be looked for again
    pub fn prune(&mut self) {
        let oldest = self.cursor - 86_400_000;
        self.seen.retain(|key| key.2 >= oldest);
    }

    pub fn step(&mut self, now: i64) -> Plan {
        let now = Self::floor(now);
        let mut plan = Plan::default();
        // a clock that was set back: go on from where it is now. What has run is remembered
        let from = self.cursor.min(now);
        let jobs = std::mem::take(&mut self.jobs);
        for job in &jobs {
            if let Err(message) = self.job(job, from, now, &mut plan) {
                plan.errors.push(format!("{}: {message}", job.name));
            }
        }
        self.jobs = jobs;
        self.fresh.clear();
        self.cursor = now;
        plan
    }

    /// what is due for one job in (from, now]
    fn job(&mut self, job: &Job, from: i64, now: i64, plan: &mut Plan) -> Result<(), String> {
        let key = job.key();
        let mut known = self.memory.jobs.get(&key).cloned().unwrap_or_default();
        // a new job misses nothing
        let from = from.max(known.first_seen).min(now);
        // a trigger before this is missed
        let limit = now - job.miss_timer * 1000;
        let zone = job.schedule.zone();
        let mut missed: Vec<Stretch> = Vec::new();
        let mut run: Vec<Trigger> = Vec::new();

        if from < now {
            let mut due: Vec<Trigger> = Vec::new();
            let mut latest_tick: Option<Trigger> = None;
            for seen in Timetable::spans(&job.schedule, from, now, MOST_MISSED)? {
                let mut whole: Option<Stretch> = None;
                let mut span = |schedule| -> Result<Stretch, String> {
                    if whole.is_none() {
                        whole = Some(Timetable::whole(schedule, seen, from, now)?);
                    }
                    Ok(whole.expect("just set"))
                };
                if let Some(start) = seen.start {
                    due.push(Trigger::new(&job.name, Hook::Activated, start, span(&job.schedule)?));
                }
                if let Some(end) = seen.end {
                    due.push(Trigger::new(&job.name, Hook::Deactivated, end, span(&job.schedule)?));
                }
                if !job.commands.contains_key(&Hook::Tick) {
                    continue;
                }
                // the ticks of this span that are after `from`
                let low = seen.start.unwrap_or(from + 1000);
                let high = seen.end.map(|end| end - 1000).unwrap_or(now);
                // of the late ones only the latest runs
                if let Some(at) = Timetable::last_boundary(zone, low.max(limit), high, job.interval) {
                    latest_tick = Some(Trigger::new(&job.name, Hook::Tick, at, span(&job.schedule)?));
                }
                // one missed tick is enough to list the span
                let mut at = Timetable::next_boundary(zone, low - 1000, job.interval);
                while at <= high && at < limit {
                    if !self.seen.contains(&(key.clone(), Hook::Tick, at)) {
                        due.push(Trigger::new(&job.name, Hook::Tick, at, span(&job.schedule)?));
                        break;
                    }
                    at = Timetable::next_boundary(zone, at, job.interval);
                }
            }
            due.extend(latest_tick);
            due.sort_by_key(|t| (t.time, t.hook));

            for mut trigger in due {
                let span = trigger.spans[0];
                let new = self.seen.insert((key.clone(), trigger.hook, trigger.time));
                let late = trigger.time >= limit;
                match trigger.hook {
                    Hook::Activated => {
                        if new && late {
                            known.active = Some(span.start);
                        }
                    }
                    Hook::Deactivated => {
                        // the end of a span whose activation ran is never missed
                        let paired = known.active.take();
                        if let Some(start) = paired {
                            trigger.spans[0].start = start;
                        }
                        if new && (late || paired.is_some()) {
                            Self::sort_out(job, trigger, &mut run, plan);
                        } else if new {
                            plan.passed.push((trigger, "missed"));
                        }
                        continue;
                    }
                    _ => {}
                }
                if !new {
                    continue;
                }
                if late {
                    Self::sort_out(job, trigger, &mut run, plan);
                } else {
                    missed.push(span);
                    plan.passed.push((trigger, "missed"));
                }
            }
        }

        // bring the job in line with its query
        let on = Timetable::on(&job.schedule, now)?;
        let listed = missed.iter().any(|s| s.start <= now && s.end.is_none_or(|end| end > now));
        if on && known.active.is_none() && self.fresh.contains(&key) && !listed {
            let span = Timetable::stretch_at(&job.schedule, now)?;
            known.active = Some(span.start);
            if self.seen.insert((key.clone(), Hook::Activated, now)) {
                Self::sort_out(job, Trigger::new(&job.name, Hook::Activated, now, span), &mut run, plan);
            }
        } else if !on {
            // a span that starts after now means the clock was set back: it has not ended
            if let Some(start) = known.active.filter(|&start| start <= now) {
                known.active = None;
                let span = Stretch { start, end: Some(now) };
                if self.seen.insert((key.clone(), Hook::Deactivated, now)) {
                    Self::sort_out(job, Trigger::new(&job.name, Hook::Deactivated, now, span), &mut run, plan);
                }
            }
        }

        let (cut_off, recovers) = self.interrupted.remove(&key).unwrap_or_default();
        missed.extend(cut_off);
        if !missed.is_empty() {
            missed.sort_by_key(|s| s.start);
            missed.dedup_by_key(|s| s.start);
            let spans = missed.split_off(missed.len().saturating_sub(MOST_MISSED));
            let trigger = Trigger { job: job.name.clone(), hook: Hook::Miss, time: now, spans, recovers };
            // the miss goes before the job's other hooks
            if job.commands.contains_key(&Hook::Miss) {
                run.insert(0, trigger);
            } else {
                plan.passed.push((trigger, "no x-on-miss"));
            }
        }
        plan.run.extend(run);
        self.memory.jobs.insert(key, known);
        Ok(())
    }

    /// to run if the job has a command for it
    fn sort_out(job: &Job, trigger: Trigger, run: &mut Vec<Trigger>, plan: &mut Plan) {
        if job.commands.contains_key(&trigger.hook) {
            run.push(trigger);
        } else {
            plan.passed.push((trigger, "no command"));
        }
    }
}
