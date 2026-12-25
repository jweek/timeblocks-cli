//! The scheduling logic, given the time.

use std::collections::HashSet;
use tbjob::hook::Hook;
use tbjob::jobs::Jobs;
use tbjob::memory::Memory;
use tbjob::scheduler::{Plan, Scheduler};
use tbjob::stretch::Stretch;
use tbjob::timetable::Timetable;
use timeblocks_core::Schedule;

/// an instant of December 2026 in UTC: Monday the 21st and on
fn at(day: i64, hour: i64, minute: i64, second: i64) -> i64 {
    Schedule::new("NONE", "UTC").unwrap().to_instant(2026, 12, day, hour, minute, second).unwrap()
}

fn jobs(text: &str) -> Jobs {
    Jobs::parse(text, Some("UTC")).unwrap()
}

const ALL_HOOKS: &str = "@a: H(9)\n@a.x-on-activated: on\n@a.x-on-deactivated: off\n@a.x-on-tick: tick\n@a.x-on-miss: miss\n@a.x-interval: 15n\n";

fn start(text: &str, now: i64) -> Scheduler {
    let mut scheduler = Scheduler::new(jobs(text).list, Memory::default(), HashSet::new(), now);
    scheduler.step(now);
    scheduler
}

fn ran(plan: &Plan) -> Vec<(Hook, i64)> {
    plan.run.iter().map(|t| (t.hook, t.time)).collect()
}

/// steps a second at a time and gathers what runs
fn run_through(scheduler: &mut Scheduler, from: i64, to: i64) -> Vec<(Hook, i64)> {
    let mut all = Vec::new();
    let mut now = from;
    while now <= to {
        all.extend(ran(&scheduler.step(now)));
        now += 1000;
    }
    all
}

#[test]
fn each_hook_runs_once_at_its_time() {
    let mut s = start(ALL_HOOKS, at(21, 8, 59, 50));
    let all = run_through(&mut s, at(21, 8, 59, 51), at(21, 10, 0, 5));
    let tick = |m| (Hook::Tick, at(21, 9, m, 0));
    assert_eq!(all, [(Hook::Activated, at(21, 9, 0, 0)), tick(0), tick(15), tick(30), tick(45), (Hook::Deactivated, at(21, 10, 0, 0))]);
}

#[test]
fn a_span_of_one_second_is_seen() {
    let mut s = start("@a: S(30)\n@a.x-on-activated: on\n@a.x-on-deactivated: off\n", at(21, 9, 0, 0));
    let all = run_through(&mut s, at(21, 9, 0, 1), at(21, 9, 0, 40));
    assert_eq!(all, [(Hook::Activated, at(21, 9, 0, 30)), (Hook::Deactivated, at(21, 9, 0, 31))]);
}

#[test]
fn a_new_job_that_is_on_is_activated_and_misses_nothing() {
    let mut s = Scheduler::new(jobs(ALL_HOOKS).list, Memory::default(), HashSet::new(), at(21, 9, 30, 10));
    let plan = s.step(at(21, 9, 30, 10));
    assert_eq!(ran(&plan), [(Hook::Activated, at(21, 9, 30, 10))]);
    assert_eq!(plan.run[0].spans, [Stretch { start: at(21, 9, 0, 0), end: Some(at(21, 10, 0, 0)) }]);
}

#[test]
fn a_late_trigger_runs_and_one_past_the_timer_is_missed() {
    // 60 seconds is late, 61 is missed
    let mut s = start(ALL_HOOKS, at(21, 8, 59, 0));
    assert_eq!(ran(&s.step(at(21, 9, 1, 0))), [(Hook::Activated, at(21, 9, 0, 0)), (Hook::Tick, at(21, 9, 0, 0))]);

    let mut s = start(ALL_HOOKS, at(21, 8, 59, 0));
    let plan = s.step(at(21, 9, 1, 1));
    assert_eq!(ran(&plan), [(Hook::Miss, at(21, 9, 1, 1))]);
    assert_eq!(plan.run[0].spans, [Stretch { start: at(21, 9, 0, 0), end: Some(at(21, 10, 0, 0)) }]);
    // it was never activated, and its end is on time
    assert_eq!(ran(&s.step(at(21, 10, 0, 0))), [(Hook::Miss, at(21, 10, 0, 0)), (Hook::Deactivated, at(21, 10, 0, 0))]);
}

#[test]
fn the_miss_timer_is_the_jobs_own() {
    let text = format!("{ALL_HOOKS}@a.x-miss-timer: 2h\n");
    let mut s = start(&text, at(21, 8, 59, 0));
    let plan = s.step(at(21, 10, 30, 0));
    // late: the start, the latest tick and the end all run
    assert_eq!(ran(&plan), [(Hook::Activated, at(21, 9, 0, 0)), (Hook::Tick, at(21, 9, 45, 0)), (Hook::Deactivated, at(21, 10, 0, 0))]);
}

#[test]
fn downtime_gives_one_miss_for_all_the_spans() {
    let mut s = start(ALL_HOOKS, at(21, 8, 0, 0));
    let plan = s.step(at(24, 12, 0, 0));
    assert_eq!(ran(&plan), [(Hook::Miss, at(24, 12, 0, 0))]);
    let starts: Vec<i64> = plan.run[0].spans.iter().map(|s| s.start).collect();
    assert_eq!(starts, [at(21, 9, 0, 0), at(22, 9, 0, 0), at(23, 9, 0, 0), at(24, 9, 0, 0)]);
}

#[test]
fn an_activated_span_that_ended_unseen_is_deactivated_however_late() {
    let mut s = start(ALL_HOOKS, at(21, 8, 59, 59));
    s.step(at(21, 9, 0, 0));
    let plan = s.step(at(21, 15, 0, 0));
    // its ticks were missed, so the miss lists it too, and goes first
    assert_eq!(ran(&plan), [(Hook::Miss, at(21, 15, 0, 0)), (Hook::Deactivated, at(21, 10, 0, 0))]);
    assert_eq!(plan.run[1].spans[0].start, at(21, 9, 0, 0));
}

#[test]
fn a_restart_does_not_run_a_trigger_twice() {
    let mut s = start(ALL_HOOKS, at(21, 8, 59, 59));
    let first = s.step(at(21, 9, 0, 0));
    assert_eq!(first.run.len(), 2);
    let seen: HashSet<_> = first.run.iter().map(|t| ("a".to_string(), t.hook, t.time)).collect();
    let mut memory = s.memory.clone();
    // the heartbeat was saved before the triggers
    memory.heartbeat = Some(at(21, 9, 0, 0));
    let mut again = Scheduler::new(jobs(ALL_HOOKS).list, memory.clone(), seen, at(21, 9, 0, 20));
    assert!(again.step(at(21, 9, 0, 20)).run.is_empty());
    // a crash between the heartbeat and the log leaves them to run, late
    let mut crashed = Scheduler::new(jobs(ALL_HOOKS).list, Memory { jobs: memory.jobs.clone(), ..memory }, HashSet::new(), at(21, 9, 0, 20));
    assert_eq!(crashed.step(at(21, 9, 0, 20)).run.len(), 2);
}

#[test]
fn interrupted_runs_reach_the_miss() {
    let mut s = start(ALL_HOOKS, at(21, 12, 0, 0));
    let span = Stretch { start: at(21, 9, 0, 0), end: Some(at(21, 10, 0, 0)) };
    s.interrupt("A", vec![span], 7);
    let plan = s.step(at(21, 12, 0, 1));
    assert_eq!(ran(&plan), [(Hook::Miss, at(21, 12, 0, 1))]);
    assert_eq!((plan.run[0].spans.clone(), plan.run[0].recovers.clone()), (vec![span], vec![7]));
    // with no x-on-miss it is only logged
    let mut s = start("@a: H(9)\n@a.x-on-activated: on\n", at(21, 12, 0, 0));
    s.interrupt("a", vec![span], 7);
    let plan = s.step(at(21, 12, 0, 1));
    assert!(plan.run.is_empty());
    assert_eq!(plan.passed[0].1, "no x-on-miss");
}

#[test]
fn an_edit_activates_or_deactivates() {
    let off = "@a: H(9)\n@a.x-on-activated: on\n@a.x-on-deactivated: off\n";
    let on = "@a: H(12)\n@a.x-on-activated: on\n@a.x-on-deactivated: off\n";
    let mut s = start(off, at(21, 12, 0, 0));
    s.replace(jobs(on).list, at(21, 12, 0, 5));
    assert_eq!(ran(&s.step(at(21, 12, 0, 5))), [(Hook::Activated, at(21, 12, 0, 5))]);
    s.replace(jobs(off).list, at(21, 12, 0, 9));
    assert_eq!(ran(&s.step(at(21, 12, 0, 9))), [(Hook::Deactivated, at(21, 12, 0, 9))]);
    // a removed job is forgotten and runs nothing
    s.replace(Vec::new(), at(21, 12, 1, 0));
    assert!(s.step(at(21, 12, 1, 0)).run.is_empty() && s.memory.jobs.is_empty());
}

#[test]
fn a_clock_set_back_runs_nothing_again() {
    let mut s = start(ALL_HOOKS, at(21, 8, 59, 59));
    assert_eq!(s.step(at(21, 9, 0, 0)).run.len(), 2);
    assert!(s.step(at(21, 8, 59, 0)).run.is_empty());
    assert!(run_through(&mut s, at(21, 8, 59, 1), at(21, 9, 0, 30)).is_empty());
}

#[test]
fn ticks_follow_the_clock_changes() {
    let zone = Schedule::new("NONE", "America/New_York").unwrap();
    let ticks = |from: (i64, i64, i64, i64), count: usize, interval: i64| {
        let mut at = zone.to_instant(2026, from.0, from.1, from.2, from.3, 0).unwrap();
        (0..count)
            .map(|_| {
                at = Timetable::next_boundary(zone.zone(), at, interval);
                let w = zone.wall_clock(at);
                (w.day, w.hour, w.minute)
            })
            .collect::<Vec<_>>()
    };
    // the hour from 2:00 is skipped on 8 March
    assert_eq!(ticks((3, 8, 0, 30), 3, 3600), [(8, 1, 0), (8, 3, 0), (8, 4, 0)]);
    // the hour from 1:00 happens twice on 1 November
    assert_eq!(ticks((11, 1, 0, 30), 3, 3600), [(1, 1, 0), (1, 1, 0), (1, 2, 0)]);
    // days are midnights, and weeks start on Monday
    assert_eq!(ticks((3, 7, 12, 0), 2, 86_400), [(8, 0, 0), (9, 0, 0)]);
    assert_eq!(ticks((12, 23, 0, 0), 2, 7 * 86_400), [(28, 0, 0), (4, 0, 0)]);
}

#[test]
fn a_long_downtime_keeps_the_last_ten_thousand_spans() {
    let text = "@a: S(30)\n@a.x-on-miss: miss\n@a.x-on-tick: tick\n@a.x-interval: 1s\n";
    let mut s = start(text, at(1, 0, 0, 0));
    let began = std::time::Instant::now();
    let plan = s.step(at(28, 0, 0, 0));
    assert!(began.elapsed().as_secs() < 30, "{:?}", began.elapsed());
    // the span 30 seconds ago is only late: its tick runs
    assert_eq!(ran(&plan), [(Hook::Miss, at(28, 0, 0, 0)), (Hook::Tick, at(27, 23, 59, 30))]);
    // the limit is of the spans looked at, the late one among them
    assert_eq!(plan.run[0].spans.len(), 9_999);
    assert_eq!(plan.run[0].spans.last().unwrap().start, at(27, 23, 58, 30));
}

#[test]
fn a_command_has_no_timeout_and_a_trigger_is_late_for_a_minute_unless_the_file_says() {
    let jobs = jobs("@a: H(9)\n@a.x-on-activated: on\n@a.x-on-tick: tick\n@a.x-on-tick-timeout: 6h\n");
    let job = &jobs.list[0];
    assert_eq!((job.timeout(Hook::Activated), job.timeout(Hook::Tick), job.miss_timer), (0, 21_600, 60));
}
