use timeblocks_core::{Error, Limits, Schedule, Tick};

const DAY: i64 = 86_400;

fn explain(text: &str) -> String {
    Schedule::new(text, "UTC").unwrap().explain()
}

#[test]
fn explain_flat_precedence() {
    assert_eq!(explain("DW(1) OR H(9) AND N(5)"), "((DW(1) OR H(9)) AND N(5))");
    assert_eq!(explain("DW(1) AND H(9) OR N(5)"), "((DW(1) AND H(9)) OR N(5))");
    assert_eq!(explain("H(9)"), "H(9)");
    assert_eq!(explain("DW(1) + DW(2) - DW(3)"), "((DW(1) + DW(2)) - DW(3))");
}

#[test]
fn explain_not_and_groups() {
    assert_eq!(explain("NOT H(9)"), "NOT H(9)");
    assert_eq!(explain("! (DW(1) || DW(2))"), "NOT (DW(1) OR DW(2))");
    assert_eq!(explain("DW(1) AND NOT (H(9) OR H(10))"), "(DW(1) AND NOT (H(9) OR H(10)))");
    assert_eq!(explain("(DW(1) OR DW(2)) AND (H(1) OR H(2))"), "((DW(1) OR DW(2)) AND (H(1) OR H(2)))");
}

#[test]
fn explain_keeps_blocks_as_written() {
    assert_eq!(explain("dw(mon-fri) and t(9:00-17:00)"), "(dw(mon-fri) AND t(9:00-17:00))");
    assert_eq!(explain("R(2D, 1D, 2023/1/1) // note\n OR ALL"), "(R(2D, 1D, 2023/1/1) OR ALL)");
}

fn run(schedule: &str, tick: i64, count: usize, limits: Limits) -> Result<timeblocks_core::Bits, Error> {
    let tb = Schedule::new(schedule, "UTC").unwrap();
    let start = tb.to_instant(2023, 1, 1, 0, 0, 0).unwrap();
    tb.range(start, Tick::Seconds(tick), count, &limits)
}

const NEVER: &str = "R(90N, 3H, 1/1 0:00:01, 1000) AND NOT Y(2030-2020) - NOT M(feb) OR NOT (R(3D, 1H, 2/27 9:30) + R(10S, 7S, 1/1 0:00) + NOT S(1))";
const DISJOINT: &str = "R(2S, 1S, 0:00:00) AND R(2S, 1S, 0:00:01)";
const YEAR: i64 = 31_536_000;

fn is_limit(r: &Result<timeblocks_core::Bits, Error>) -> bool {
    matches!(r, Err(Error::Limit(_)))
}

#[test]
fn limits() {
    assert!(is_limit(&run(NEVER, DAY, 3650, Limits::default())));
    assert!(is_limit(&run(NEVER, DAY, 3650, Limits { max_steps: Some(1000), ..Limits::default() })));
    assert!(run(DISJOINT, YEAR, 100, Limits::default()).is_ok());
    assert!(run(NEVER, DAY, 30, Limits::none()).is_ok());
    assert!(run("DW(mon-fri) AND H(9-17)", DAY, 3650, Limits::default()).is_ok());
    // a failure leaves the next query working
    let _ = run(NEVER, DAY, 3650, Limits::default());
    assert!(run("DW(mon) AND H(9)", DAY, 365, Limits::default()).is_ok());
    match run(NEVER, DAY, 3650, Limits::default()) {
        Err(Error::Limit(e)) => assert!(e.message.contains("too complex")),
        other => panic!("{:?}", other.is_ok()),
    }
}

#[test]
fn tick_limit_and_arguments() {
    let r = run("ALL", 1, 11, Limits { max_ticks: Some(10), max_steps: None });
    match r {
        Err(Error::Limit(e)) => assert_eq!(e.message, "A query may have at most 10 ticks, and this one has 11."),
        _ => panic!("expected a limit"),
    }
    assert!(matches!(run("ALL", 0, 1, Limits::default()), Err(Error::Argument(_))));
    assert!(matches!(run("ALL", 1, 0, Limits::default()), Err(Error::Argument(_))));
    let tb = Schedule::new("ALL", "UTC").unwrap();
    assert!(matches!(tb.next(0, Some(0), &Limits::default()), Err(Error::Argument(_))));
    assert!(matches!(Schedule::new("ALL", "Nowhere/Land"), Err(Error::Argument(m)) if m == "Unknown time zone: Nowhere/Land"));
    assert_eq!(tb.next(0, None, &Limits::default()).unwrap(), Some(1000));
    assert_eq!(tb.prev(5000, None, &Limits::default()).unwrap(), Some(4000));
}

#[test]
fn parse_error_positions() {
    let e = match Schedule::new("H(9) AND XX", "UTC") {
        Err(Error::Parse(e)) => e,
        _ => panic!(),
    };
    assert_eq!((e.row, e.col_start, e.col_end), (1, 10, 11));
    let e = match Schedule::new("", "UTC") {
        Err(Error::Parse(e)) => e,
        _ => panic!(),
    };
    assert_eq!((e.message.as_str(), e.row, e.col_start, e.col_end), ("Invalid primary expression", 1, 1, 1));
}

fn iso(ms: i64) -> String {
    jiff::Timestamp::from_millisecond(ms).unwrap().to_string()
}

#[test]
fn zone_edges() {
    let ny = Schedule::new("ALL", "America/New_York").unwrap();
    // skipped hour moves forward by the length of the skip
    assert_eq!(iso(ny.to_instant(2023, 3, 12, 2, 30, 0).unwrap()), "2023-03-12T07:30:00Z");
    // repeated hour gives the earlier instant
    assert_eq!(iso(ny.to_instant(2023, 11, 5, 1, 30, 0).unwrap()), "2023-11-05T05:30:00Z");
    assert!(ny.to_instant(2023, 2, 30, 0, 0, 0).is_err());
    assert!(ny.to_instant(2023, 1, 1, 24, 0, 0).is_err());
    let w = ny.wall_clock(ny.to_instant(2023, 3, 12, 3, 0, 0).unwrap());
    assert_eq!((w.hour, w.weekday), (3, 7));
    // a Lord Howe style half hour shift
    let lh = Schedule::new("ALL", "Australia/Lord_Howe").unwrap();
    assert_eq!(iso(lh.to_instant(2023, 10, 1, 2, 15, 0).unwrap()), "2023-09-30T15:45:00Z");
}

// spans: Mon 2023/1/2 is a Monday, and each case reads off the calendar by hand

fn spans(text: &str, from: (i64, i64, i64, i64), to: (i64, i64, i64, i64), max: usize, back: bool) -> Vec<(Option<i64>, Option<i64>)> {
    let tb = Schedule::new(text, "UTC").unwrap();
    let at = |t: (i64, i64, i64, i64)| tb.to_instant(t.0, t.1, t.2, t.3, 0, 0).unwrap();
    let list = if back {
        tb.spans_back(at(from), at(to), max, &Limits::default())
    } else {
        tb.spans(at(from), at(to), max, &Limits::default())
    }
    .unwrap();
    list.iter().map(|r| (r.start_ms, r.end_ms)).collect()
}

fn hour(day: i64, h: i64) -> Option<i64> {
    // 2023/1/day h:00 UTC, in ms
    Some(Schedule::new("ALL", "UTC").unwrap().to_instant(2023, 1, day, h, 0, 0).unwrap())
}

#[test]
fn spans_are_cut_at_the_window() {
    // 9:00 to 17:00 each day, from the 2nd at 10:00 to the 4th at 12:00
    let office = "H(9-17)";
    let got = spans(office, (2023, 1, 2, 10), (2023, 1, 4, 12), 10, false);
    assert_eq!(got, vec![(hour(2, 10), hour(2, 17)), (hour(3, 9), hour(3, 17)), (hour(4, 9), None)]);
    // back from the 4th at 12:00: the run in progress ends at the window edge, the first begins before it
    let back = spans(office, (2023, 1, 2, 10), (2023, 1, 4, 12), 10, true);
    assert_eq!(back, vec![(None, hour(2, 17)), (hour(3, 9), hour(3, 17)), (hour(4, 9), hour(4, 12))]);
}

#[test]
fn spans_stop_at_the_count_and_the_nearest_come_first() {
    let office = "H(9-17)";
    assert_eq!(spans(office, (2023, 1, 2, 0), (2023, 1, 9, 0), 2, false), vec![(hour(2, 9), hour(2, 17)), (hour(3, 9), hour(3, 17))]);
    assert_eq!(spans(office, (2023, 1, 2, 0), (2023, 1, 9, 0), 2, true), vec![(hour(7, 9), hour(7, 17)), (hour(8, 9), hour(8, 17))]);
}

#[test]
fn spans_of_all_none_and_not() {
    assert_eq!(spans("ALL", (2023, 1, 2, 0), (2023, 1, 3, 0), 5, false), vec![(hour(2, 0), None)]);
    assert_eq!(spans("ALL", (2023, 1, 2, 0), (2023, 1, 3, 0), 5, true), vec![(None, hour(3, 0))]);
    assert!(spans("NONE", (2023, 1, 2, 0), (2023, 1, 3, 0), 5, false).is_empty());
    assert!(spans("ALL", (2023, 1, 3, 0), (2023, 1, 3, 0), 5, false).is_empty());
    let tb = Schedule::new("H(9)", "UTC").unwrap();
    let now = tb.to_instant(2023, 1, 2, 9, 30, 0).unwrap();
    assert!(tb.is_active(now).unwrap() && !tb.not().is_active(now).unwrap());
}

#[test]
fn spans_ask_for_at_least_one() {
    let tb = Schedule::new("H(9)", "UTC").unwrap();
    assert!(matches!(tb.spans(0, 86_400_000, 0, &Limits::default()), Err(Error::Argument(_))));
    assert!(matches!(tb.spans_back(0, 86_400_000, 0, &Limits::default()), Err(Error::Argument(_))));
}

#[test]
fn spans_hit_the_step_limit() {
    let tb = Schedule::new(NEVER, "UTC").unwrap();
    let from = tb.to_instant(2023, 1, 1, 0, 0, 0).unwrap();
    let limits = Limits { max_steps: Some(100), ..Limits::default() };
    assert!(matches!(tb.spans(from, from + 86_400_000 * 3000, 5, &limits), Err(Error::Limit(_))));
}

#[test]
fn preparser_keys_values_and_set_value() {
    use timeblocks_core::Preparser;
    let mut f = Preparser::parse("@a: H(1)\n@a.label: One\n@.zone: UTC\n@b: H(2)");
    f.set_value("@A", "Label", "  Uno ").unwrap();
    assert_eq!((f.value("a", "label"), f.keys("a"), f.meta("a", "label").map(|m| m.1)), (Some("Uno"), vec!["label".to_string()], Some(2)));
    f.set_value("b", "color", "#fff").unwrap();
    assert_eq!((f.keys("b"), f.value("b", "color")), (vec!["color".to_string()], Some("#fff")));
    f.set_value("", "x-width", "40").unwrap();
    assert_eq!((f.keys(""), f.value("", "x-width")), (vec!["zone".to_string(), "x-width".to_string()], Some("40")));
    assert_eq!((f.query("a").unwrap(), f.problems().len()), (" H(1)".to_string(), 0));
    assert_eq!(f.set_value("zz", "label", "x"), Err("@zz is not defined".to_string()));
    assert_eq!(f.set_value("a", "la bel", "x"), Err("a key is letters, digits, _ and -: \"la bel\"".to_string()));
    assert_eq!(f.set_value("a", "label", "x\ny"), Err("a value is one line".to_string()));
}
