//! What a job does over time, which is what its query does but around a change of the clocks. A job that
//! runs seldom runs once in a repeated hour, and still runs for a skipped one.
//!
//! All of it follows from the query and the time, so nothing is kept for it.

use crate::change::Change;
use crate::job::Job;
use crate::seen::Seen;
use crate::stretch::Stretch;
use crate::timetable::Timetable;

/// a job that would run again within this is left to run as the clock does
const NEAR: i64 = 7_200_000;

pub struct Daylight<'a> {
    job: &'a Job,
}

impl<'a> Daylight<'a> {
    pub fn of(job: &'a Job) -> Daylight<'a> {
        Daylight { job }
    }

    /// whether the job is on at `at`
    pub fn on(&self, at: i64) -> Result<bool, String> {
        let on = Timetable::on(&self.job.schedule, at)?;
        for change in self.changes(at, at) {
            if change.by > 0 {
                if !on && self.moved(&change)?.iter().any(|(s, _)| s.start <= at && s.end.is_some_and(|end| at < end)) {
                    return Ok(true);
                }
                continue;
            }
            // between two joined spans
            if let Some((first, second)) = self.join(&change)? {
                if first.end.is_some_and(|end| end <= at) && at < second.start {
                    return Ok(true);
                }
            }
            // in a span that is left out
            if on {
                let span = Timetable::stretch_at(&self.job.schedule, at)?;
                if span.end.is_some_and(|end| end <= change.over()) && self.repeats(&change, span.start)? {
                    return Ok(false);
                }
            }
        }
        Ok(on)
    }

    /// the last `most` spans of the job in [from, to]
    pub fn spans(&self, from: i64, to: i64, most: usize) -> Result<Vec<Seen>, String> {
        let schedule = &self.job.schedule;
        let mut list = Timetable::spans(schedule, from, to, most)?;
        for change in self.changes(from, to) {
            if change.by > 0 {
                for (whole, ahead) in self.moved(&change)? {
                    let Some(end) = whole.end else { continue };
                    if whole.start <= to && end > from {
                        let start = Some(whole.start).filter(|&start| start > from);
                        list.push(Seen { moved: Some((whole, ahead)), ..Seen::of(start, Some(end).filter(|&end| end <= to)) });
                    }
                }
                continue;
            }
            let join = self.join(&change)?;
            let mut kept = Vec::with_capacity(list.len());
            for mut seen in list {
                let start = match seen.start {
                    Some(start) => Some(start),
                    // it began before the window, which may be after it was left out
                    None if from >= change.at && from <= change.over() && seen.moved.is_none() => {
                        Some(Timetable::stretch_at(schedule, from)?.start)
                    }
                    None => None,
                };
                if join.is_some_and(|(first, _)| seen.end.is_some() && seen.end == first.end) {
                    seen.quiet_end = true;
                }
                if let Some(start) = start {
                    if join.is_some_and(|(_, second)| second.start == start) {
                        seen.quiet_start = true;
                    } else if self.repeats(&change, start)? {
                        let end = match seen.end {
                            Some(end) => Some(end),
                            None => Timetable::stretch_at(schedule, to)?.end,
                        };
                        if end.is_some_and(|end| end <= change.over()) {
                            continue;
                        }
                    }
                }
                kept.push(seen);
            }
            list = kept;
        }
        Ok(list)
    }

    /// the whole of the span that is on at `at`
    pub fn stretch_at(&self, at: i64) -> Result<Stretch, String> {
        for change in self.changes(at, at) {
            if change.by > 0 {
                let found = self.moved(&change)?.into_iter().find(|(s, _)| s.start <= at && s.end.is_some_and(|end| at < end));
                if let Some((span, _)) = found {
                    return Ok(span);
                }
            } else if let Some((first, second)) = self.join(&change)? {
                if first.start <= at && second.end.is_none_or(|end| at < end) {
                    return Ok(Stretch { start: first.start, end: second.end });
                }
            }
        }
        self.joined(Timetable::stretch_at(&self.job.schedule, at)?)
    }

    /// the whole of a span seen in the window [from, to]
    pub fn whole(&self, seen: Seen, from: i64, to: i64) -> Result<Stretch, String> {
        match seen.moved {
            Some((span, _)) => Ok(span),
            None => self.joined(Timetable::whole(&self.job.schedule, seen, from, to)?),
        }
    }

    /// the first tick of a span after `after`
    pub fn next_tick(&self, seen: &Seen, after: i64) -> Result<i64, String> {
        let interval = self.job.interval;
        if let Some((_, ahead)) = seen.moved {
            return Ok(Timetable::next_boundary(self.job.wall.zone(), after + ahead, interval) - ahead);
        }
        let mut at = Timetable::next_boundary(self.job.schedule.zone(), after, interval);
        while !self.ticks_at(at) {
            at = Timetable::next_boundary(self.job.schedule.zone(), at, interval);
        }
        Ok(at)
    }

    /// the last tick of a span from `low` to `high`
    pub fn last_tick(&self, seen: &Seen, low: i64, high: i64) -> Result<Option<i64>, String> {
        let interval = self.job.interval;
        if let Some((_, ahead)) = seen.moved {
            let found = Timetable::last_boundary(self.job.wall.zone(), low + ahead, high.saturating_add(ahead), interval);
            return Ok(found.map(|wall| wall - ahead));
        }
        let mut high = high;
        while let Some(at) = Timetable::last_boundary(self.job.schedule.zone(), low, high, interval) {
            if self.ticks_at(at) {
                return Ok(Some(at));
            }
            high = at - 1000;
        }
        Ok(None)
    }

    /// the changes of the clocks that have to do with [from, to]
    fn changes(&self, from: i64, to: i64) -> Vec<Change> {
        Change::touching(self.job.schedule.zone(), from, to)
    }

    /// a span that starts in a repeated hour, with no other one starting soon after
    fn repeats(&self, change: &Change, start: i64) -> Result<bool, String> {
        if start < change.at || start >= change.over() {
            return Ok(false);
        }
        let ahead = Timetable::spans(&self.job.schedule, start, start + NEAR, 1)?;
        Ok(!ahead.iter().any(|seen| seen.start.is_some()))
    }

    /// whether a tick at `at` runs: one in a repeated hour does if ticks are close together
    fn ticks_at(&self, at: i64) -> bool {
        self.job.interval * 1000 <= NEAR || !self.changes(at, at).iter().any(|c| c.by < 0 && at >= c.at && at < c.over())
    }

    /// The two spans that run as one when the clocks fall back: the one on when they do, and the one still
    /// on when the repeated hour is over, if that one started in it and would be left out
    fn join(&self, change: &Change) -> Result<Option<(Stretch, Stretch)>, String> {
        let schedule = &self.job.schedule;
        let (last, over) = (change.at - 1000, change.over());
        if !Timetable::on(schedule, last)? || !Timetable::on(schedule, over)? {
            return Ok(None);
        }
        let second = Timetable::stretch_at(schedule, over)?;
        if !self.repeats(change, second.start)? {
            return Ok(None);
        }
        let first = Timetable::stretch_at(schedule, last)?;
        Ok(first.end.is_some_and(|end| end < second.start).then_some((first, second)))
    }

    /// a span, or the one it is joined into
    fn joined(&self, span: Stretch) -> Result<Stretch, String> {
        for edge in [Some(span.start).filter(|&start| start != Stretch::UNKNOWN), span.end].into_iter().flatten() {
            for change in self.changes(edge, edge) {
                if change.by > 0 {
                    continue;
                }
                if let Some((first, second)) = self.join(&change)? {
                    if span == first || span == second {
                        return Ok(Stretch { start: first.start, end: second.end });
                    }
                }
            }
        }
        Ok(span)
    }

    /// The spans wholly inside a skipped hour, moved on by the skip, but for those with the job on within
    /// reach anyway. Each with how far its wall clock is ahead of its instants
    fn moved(&self, change: &Change) -> Result<Vec<(Stretch, i64)>, String> {
        let low = change.at + change.before;
        let high = low + change.by;
        let mut found = Vec::new();
        // read in UTC, the query has the hour the zone's clocks skip
        for seen in Timetable::spans(&self.job.wall, low - 1000, high, usize::MAX)? {
            let (Some(start), Some(end)) = (seen.start, seen.end) else { continue };
            let span = Stretch { start: start - change.before, end: Some(end - change.before) };
            let near = Timetable::on(&self.job.schedule, span.start)?
                || Timetable::spans(&self.job.schedule, span.start, span.start + NEAR, 1)?.iter().any(|s| s.start.is_some());
            if !near {
                found.push((span, change.before));
            }
        }
        Ok(found)
    }
}
