//! Around the changes of the clocks, in New York (8 March and 1 November 2026) and on Lord Howe Island.

use std::collections::HashSet;
use tbjob::dryrun::DryRun;
use tbjob::hook::Hook;
use tbjob::jobs::Jobs;
use tbjob::memory::Memory;
use tbjob::scheduler::{Key, Scheduler};
use tbjob::stamp::Stamp;
use timeblocks_core::Schedule;

const HOOKS: &str = "@a.x-on-activated: on\n@a.x-on-deactivated: off\n";

fn jobs(text: &str, zone: &str) -> Jobs {
    Jobs::parse(&format!("@a: {text}\n{HOOKS}"), Some(zone)).unwrap()
}

/// an instant of 2026 in the zone: of a repeated time the first
fn at(zone: &str, month: i64, day: i64, hour: i64, minute: i64) -> i64 {
    Schedule::new("NONE", zone).unwrap().to_instant(2026, month, day, hour, minute, 0).unwrap()
}

/// a trigger as `on 01:30-05`
fn said(zone: &str, hook: Hook, time: i64) -> String {
    let stamp = Stamp::of(Schedule::new("NONE", zone).unwrap().zone(), time);
    let hook = match hook {
        Hook::Activated => "on",
        Hook::Deactivated => "off",
        Hook::Tick => "tick",
        Hook::Miss => "miss",
    };
    format!("{hook} {}{}", &stamp[11..16], &stamp[19..22])
}

/// what a running tbjob does from `from` to `to`, a step every `pace` seconds. With `restart` it is stopped
/// and started again before every step
fn run(jobs_of: &dyn Fn() -> Jobs, zone: &str, from: i64, to: i64, pace: i64, restart: bool) -> Vec<String> {
    let mut seen: HashSet<Key> = HashSet::new();
    let mut scheduler = Scheduler::new(jobs_of().list, Memory::default(), HashSet::new(), from);
    scheduler.step(from);
    let mut all = Vec::new();
    let mut now = from;
    while now < to {
        now += pace * 1000;
        if restart {
            let mut memory = scheduler.memory.clone();
            memory.heartbeat = Some(now - pace * 1000);
            scheduler = Scheduler::new(jobs_of().list, memory, seen.clone(), now);
        }
        for trigger in scheduler.step(now).run {
            seen.insert(("a".to_string(), trigger.hook, trigger.time));
            all.push(said(zone, trigger.hook, trigger.time));
        }
    }
    all
}

/// the triggers of a window, which a run a second or a minute at a time, and one restarted at every step,
/// must also give
fn check(text: &str, zone: &str, from: i64, to: i64, expected: &[&str]) {
    let file = || jobs(text, zone);
    let dry: Vec<String> = DryRun::triggers(&file().list[0], from + 1000, to + 1000)
        .unwrap()
        .into_iter()
        .map(|t| (t.time, t.hook))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|(time, hook)| said(zone, hook, time))
        .collect();
    assert_eq!(dry, expected, "{text}: dry run");
    for (pace, restart) in [(1, false), (60, false), (60, true)] {
        assert_eq!(run(&file, zone, from, to, pace, restart), expected, "{text}: every {pace} s, restarted {restart}");
    }
}

/// New York, the night the clocks fall back from 2:00 to 1:00: midnight to 5:00
fn autumn(text: &str, expected: &[&str]) {
    let zone = "America/New_York";
    check(text, zone, at(zone, 11, 1, 0, 0), at(zone, 11, 1, 5, 0), expected);
}

/// New York, the night the clocks spring forward from 2:00 to 3:00: midnight to 6:00
fn spring(text: &str, expected: &[&str]) {
    let zone = "America/New_York";
    check(text, zone, at(zone, 3, 8, 0, 0), at(zone, 3, 8, 6, 0), expected);
}

#[test]
fn a_daily_job_in_the_repeated_hour_runs_once() {
    autumn("T(1:30)", &["on 01:30-04", "off 01:31-04"]);
}

#[test]
fn a_frequent_job_runs_as_the_clock_does() {
    autumn(
        "N(0)",
        &[
            // 0:00 is when the run begins
            "off 00:01-04", "on 01:00-04", "off 01:01-04", "on 01:00-05", "off 01:01-05", "on 02:00-05", "off 02:01-05",
            "on 03:00-05", "off 03:01-05", "on 04:00-05", "off 04:01-05", "on 05:00-05",
        ],
    );
}

#[test]
fn a_repeated_span_is_left_out_whole() {
    autumn("T(1:00-1:30)", &["on 01:00-04", "off 01:30-04"]);
    autumn("T(0:30-1:30)", &["on 00:30-04", "off 01:30-04"]);
}

#[test]
fn a_span_past_the_repeated_hour_is_joined() {
    autumn("T(1:30-3:15)", &["on 01:30-04", "off 03:15-05"]);
}

#[test]
fn a_span_over_the_repeated_hour_is_one_already() {
    autumn("H(1)", &["on 01:00-04", "off 02:00-05"]);
}

#[test]
fn a_daily_job_in_the_skipped_hour_runs_an_hour_later() {
    spring("T(2:30)", &["on 03:30-04", "off 03:31-04"]);
    spring("T(2:00-2:30)", &["on 03:00-04", "off 03:30-04"]);
    spring("H(2)", &["on 03:00-04", "off 04:00-04"]);
}

#[test]
fn a_span_partly_skipped_runs_as_before() {
    spring("T(2:30-4:15)", &["on 03:00-04", "off 04:15-04"]);
    spring("T(1:30-2:30)", &["on 01:30-05", "off 03:00-04"]);
}

#[test]
fn a_skipped_trigger_near_another_is_dropped() {
    spring("T(2:30) OR T(4:00)", &["on 04:00-04", "off 04:01-04"]);
    spring("T(2:30) OR H(3-5)", &["on 03:00-04", "off 05:00-04"]);
    spring(
        "N(0)",
        &[
            "off 00:01-05", "on 01:00-05", "off 01:01-05", "on 03:00-04", "off 03:01-04", "on 04:00-04", "off 04:01-04",
            "on 05:00-04", "off 05:01-04", "on 06:00-04",
        ],
    );
}

#[test]
fn ticks_around_the_changes() {
    let zone = "America/New_York";
    let ticks = |text: &str, interval: &str, month: i64, day: i64| {
        let file = Jobs::parse(&format!("@a: {text}\n@a.x-on-tick: t\n@a.x-interval: {interval}\n"), Some(zone)).unwrap();
        let (from, to) = (at(zone, month, day, 0, 0), at(zone, month, day, 6, 0));
        let dry: Vec<String> = DryRun::triggers(&file.list[0], from + 1000, to).unwrap().iter().map(|t| said(zone, t.hook, t.time)).collect();
        let jobs_of = || Jobs::parse(&format!("@a: {text}\n@a.x-on-tick: t\n@a.x-interval: {interval}\n"), Some(zone)).unwrap();
        assert_eq!(run(&jobs_of, zone, from, to - 1000, 1, false), dry, "{text}");
        dry
    };
    // ticks close together run on both passes
    assert_eq!(ticks("H(1)", "30n", 11, 1), ["tick 01:00-04", "tick 01:30-04", "tick 01:00-05", "tick 01:30-05"]);
    // ticks far apart run once
    assert_eq!(ticks("H(1)", "3h", 11, 1), Vec::<String>::new());
    assert_eq!(ticks("H(0-3)", "1h", 11, 1), ["tick 01:00-04", "tick 01:00-05", "tick 02:00-05"]);
    // the ticks of a span left out do not run
    assert_eq!(ticks("T(1:00-1:30)", "15n", 11, 1), ["tick 01:00-04", "tick 01:15-04"]);
    // those of a skipped span move with it
    assert_eq!(ticks("T(2:00-2:30)", "15n", 3, 8), ["tick 03:00-04", "tick 03:15-04"]);
}

#[test]
fn a_joined_span_stays_on_and_gives_its_whole_times() {
    let zone = "America/New_York";
    let file = jobs("T(1:30-3:15)", zone);
    let due = DryRun::triggers(&file.list[0], at(zone, 11, 1, 0, 0), at(zone, 11, 1, 5, 0)).unwrap();
    let (start, end) = (at(zone, 11, 1, 1, 30), at(zone, 11, 1, 3, 15));
    for trigger in &due {
        assert_eq!((trigger.spans[0].start, trigger.spans[0].end), (start, Some(end)));
    }
    // a job first seen in the half hour between the two is on
    let gap = start + 45 * 60_000;
    let mut scheduler = Scheduler::new(jobs("T(1:30-3:15)", zone).list, Memory::default(), HashSet::new(), gap);
    let plan = scheduler.step(gap);
    assert_eq!(plan.run.len(), 1);
    assert_eq!((plan.run[0].hook, plan.run[0].spans[0].start, plan.run[0].spans[0].end), (Hook::Activated, start, Some(end)));
}

#[test]
fn a_change_of_half_an_hour() {
    // Lord Howe goes back from 2:00 to 1:30 on 5 April, and forward from 2:00 to 2:30 on 4 October
    let zone = "Australia/Lord_Howe";
    check("T(1:45)", zone, at(zone, 4, 5, 0, 0), at(zone, 4, 5, 4, 0), &["on 01:45+11", "off 01:46+11"]);
    check("T(2:15)", zone, at(zone, 10, 4, 0, 0), at(zone, 10, 4, 4, 0), &["on 02:45+11", "off 02:46+11"]);
}
