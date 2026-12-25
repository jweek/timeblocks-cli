//! The library's timings for the home page, on the schedules `tests/core/benchsite.js` times in Node. Each figure is
//! the median of many runs after a warm-up.
//! Run: `cargo run --release -p timeblocks-core --example speed`

use std::hint::black_box;
use std::time::{Duration, Instant};
use timeblocks_core::{Limits, Schedule, Tick};

const SCHEDULES: [&str; 4] = [
    "DW(1-5) AND T(9-17) - T(12-13)",
    "M(nov) AND DW(thu) AND DM(22-28)",
    "DW(1-5) AND T(9-17) - D(12/25) - D(1/1) - D(7/4) - D(11/22-11/28)",
    "R(2W, 1D, 2023/1/2)",
];
/// 2023/1/1 0:00 UTC, in milliseconds
const START: i64 = 1_672_531_200_000;

/// the median milliseconds of a call, from at least 15 and at most 2000 calls in 1.5 seconds
fn time(mut f: impl FnMut()) -> f64 {
    for _ in 0..3 {
        f();
    }
    let started = Instant::now();
    let mut runs = Vec::new();
    while runs.len() < 15 || (runs.len() < 2000 && started.elapsed() < Duration::from_millis(1500)) {
        let run = Instant::now();
        f();
        runs.push(run.elapsed().as_secs_f64() * 1000.0);
    }
    runs.sort_by(f64::total_cmp);
    runs[runs.len() / 2]
}

fn main() {
    let limits = Limits::default();
    for text in SCHEDULES {
        let parse = time(|| {
            black_box(Schedule::new(black_box(text), "UTC").expect("parses"));
        });
        let schedule = Schedule::new(text, "UTC").expect("parses");
        let [days, hours, minutes] = [(86_400, 365), (3600, 8760), (60, 525_600)].map(|(tick, count)| {
            time(|| {
                black_box(schedule.range(black_box(START), Tick::Seconds(tick), count, &limits).expect("a range"));
            })
        });
        let next = time(|| {
            black_box(schedule.next(black_box(START), Some(5 * 365 * 86_400), &limits).expect("a search"));
        });
        let active = time(|| {
            black_box(schedule.is_active(black_box(START)).expect("an instant"));
        });
        println!("{text}\n  parse {parse:.4}  days {days:.4}  hours {hours:.4}  minutes {minutes:.3}  next {next:.4}  is_active {active:.4} ms");
    }
}
