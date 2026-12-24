//! Times the operations of `cli/bench/workload.json` and prints one JSON line for each.
//! Run: `cargo run --release -p timeblocks --example bench`. `tests/bench/compare.js` runs this
//! and the JavaScript library on the same workload.

use std::hint::black_box;
use std::time::{Duration, Instant};
use timeblocks_core::{Limits, Schedule, Tick};

/// calls `f` until half a second has passed (at least 5 times) and gives the microseconds a call takes
fn measure(mut f: impl FnMut()) -> f64 {
    for _ in 0..3 {
        f();
    }
    let started = Instant::now();
    let mut runs = 0u64;
    while runs < 5 || started.elapsed() < Duration::from_millis(500) {
        f();
        runs += 1;
    }
    started.elapsed().as_secs_f64() * 1e6 / runs as f64
}

fn main() {
    let path = std::env::args().nth(1).unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../bench/workload.json").to_string());
    let data: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("workload")).expect("json");
    let zone = data["zone"].as_str().unwrap();
    let limits = Limits::default();
    for c in data["cases"].as_array().unwrap() {
        let schedule = c["schedule"].as_str().unwrap();
        let from = c["fromMs"].as_i64().unwrap();
        let us = match c["op"].as_str().unwrap() {
            "parse" => measure(|| {
                black_box(Schedule::new(black_box(schedule), zone).unwrap());
            }),
            // each call starts from a schedule that has not been compiled, as a new object does in JavaScript
            "active" => measure(|| {
                let s = Schedule::new(schedule, zone).unwrap();
                black_box(s.is_active(from).unwrap());
            }),
            "range" => {
                let tick = Tick::Seconds(c["tick"].as_i64().unwrap());
                let count = c["count"].as_u64().unwrap() as usize;
                let s = Schedule::new(schedule, zone).unwrap();
                measure(|| {
                    black_box(s.range(from, tick, count, &limits).unwrap());
                })
            }
            "next" => {
                let s = Schedule::new(schedule, zone).unwrap();
                measure(|| {
                    black_box(s.next(from, None, &limits).unwrap());
                })
            }
            "prev" => {
                let s = Schedule::new(schedule, zone).unwrap();
                measure(|| {
                    black_box(s.prev(from, None, &limits).unwrap());
                })
            }
            "describe" => {
                let s = Schedule::new(schedule, zone).unwrap();
                measure(|| {
                    black_box(s.describe());
                })
            }
            other => panic!("unknown op {other}"),
        };
        println!("{{\"name\": {:?}, \"us\": {:.3}}}", c["name"].as_str().unwrap(), us);
    }
}
