//! Runs the built `tb` and checks what it prints and the exit codes.

use std::io::Write;
use std::process::{Command, Stdio};

struct Run {
    code: i32,
    out: String,
    err: String,
}

fn tb(args: &[&str]) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_tb")).args(args).env("COLORTERM", "truecolor").output().expect("tb runs");
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).trim_end().to_string(),
        err: String::from_utf8_lossy(&output.stderr).trim_end().to_string(),
    }
}

const OFFICE: &str = "DW(mon-fri) AND H(9-17)";

#[test]
fn check_exits_0_when_on_and_1_when_off() {
    assert_eq!(tb(&["check", OFFICE, "--tz", "America/Chicago", "--at", "2026/12/22 10:00"]).code, 0);
    assert_eq!(tb(&["check", OFFICE, "--tz", "America/Chicago", "--at", "2026/12/22 17:00"]).code, 1);
    assert_eq!(tb(&["check", OFFICE, "--tz", "America/Chicago", "--at", "2026/12/26 10:00"]).code, 1);
    let on = tb(&["check", OFFICE, "--tz", "UTC", "--at", "2026/12/22 10:00"]);
    assert!(on.out == "on" && on.err.is_empty());
    assert_eq!(tb(&["check", OFFICE, "--tz", "UTC", "--at", "2026/12/26 10:00"]).out, "off");
}

#[test]
fn quiet_prints_nothing_and_keeps_the_exit_code() {
    let on = tb(&["check", OFFICE, "--tz", "UTC", "--at", "2026/12/22 10:00", "-q"]);
    assert!(on.code == 0 && on.out.is_empty() && on.err.is_empty());
    assert_eq!(tb(&["check", OFFICE, "--tz", "UTC", "--at", "2026/12/26 10:00", "--quiet"]).code, 1);
    let next = tb(&["next", OFFICE, "--tz", "UTC", "--at", "2026/12/26", "-q"]);
    assert!(next.code == 0 && next.out.is_empty());
    assert_eq!(tb(&["check", "XX", "--tz", "UTC", "-q"]).code, 2);
}

#[test]
fn at_takes_the_forms_of_an_r_start() {
    let check = |at: &str| tb(&["check", "M(12) AND DM(24) AND H(9)", "--tz", "UTC", "--at", at]).code;
    assert_eq!(check("2026/12/24 9"), 0);
    assert_eq!(check("9:30 2026/12/24"), 0);
    assert_eq!(check("2026/12/24 9:30:15"), 0);
    assert_eq!(check("2026/12/24 8:59"), 1);
    // a date alone is midnight, M/D is this year, YYYY/M is the first of the month
    assert_eq!(tb(&["check", "H(0)", "--tz", "UTC", "--at", "2026/12/24"]).code, 0);
    assert_eq!(tb(&["check", "DM(1) AND H(0)", "--tz", "UTC", "--at", "2026/12"]).code, 0);
    assert_eq!(tb(&["check", "DM(24) AND M(12)", "--tz", "UTC", "--at", "12/24 10:00"]).code, 0);
}

#[test]
fn next_and_prev_print_a_wall_clock_that_is_a_valid_at() {
    let next = tb(&["next", "DW(fri) AND RDM(1-7)", "--tz", "America/Chicago", "--at", "2026/12/22"]);
    assert_eq!((next.code, next.out.as_str()), (0, "2026/12/25 00:00:00"));
    let prev = tb(&["prev", "M(nov) AND DW(thu) AND DM(22-28)", "--tz", "UTC", "--at", "2026/12/22"]);
    assert_eq!((prev.code, prev.out.as_str()), (0, "2026/11/26 23:59:59"));
    let again = tb(&["check", "DW(fri) AND RDM(1-7)", "--tz", "America/Chicago", "--at", &next.out]);
    assert_eq!(again.code, 0);
}

#[test]
fn next_json_and_none() {
    let json = tb(&["next", "DW(fri) AND RDM(1-7)", "--tz", "America/Chicago", "--at", "2026/12/22", "--format", "json"]);
    assert_eq!(
        json.out,
        "{\"wall\": \"2026/12/25 00:00:00\", \"instant\": \"2026-12-25T06:00:00Z\", \"zone\": \"America/Chicago\"}"
    );
    let none = tb(&["next", "Y(2000)", "--tz", "UTC", "--at", "2026/12/22", "--format", "json"]);
    assert_eq!(none.code, 1);
    assert_eq!(none.out, "{\"wall\": null, \"instant\": null, \"zone\": \"UTC\"}");
    let plain = tb(&["next", "Y(2000)", "--tz", "UTC", "--at", "2026/12/22"]);
    assert_eq!((plain.code, plain.out.as_str()), (1, ""));
}

#[test]
fn explain_parenthesises_left_to_right() {
    let run = tb(&["explain", "DW(mon) OR DW(tue) AND H(9-17) - T(12-13)", "--tz", "UTC"]);
    assert_eq!((run.code, run.out.as_str()), (0, "(((DW(mon) OR DW(tue)) AND H(9-17)) - T(12-13))"));
    assert_eq!(tb(&["explain", "NOT H(9)", "--tz", "UTC"]).out, "NOT H(9)");
}

#[test]
fn errors_exit_2_with_the_library_message_on_standard_error() {
    let parse = tb(&["check", "XX", "--tz", "UTC"]);
    assert_eq!((parse.code, parse.err.as_str()), (2, "Unrecognized token at row:1, col:1-2 \"XX\""));
    assert!(parse.out.is_empty());
    let zone = tb(&["check", "H(9)", "--tz", "Mars/Base"]);
    assert_eq!((zone.code, zone.err.as_str()), (2, "Unknown time zone: Mars/Base"));
    assert_eq!(tb(&["check", "H(9)", "--tz", "UTC", "--at", "nonsense"]).code, 2);
    assert_eq!(tb(&["check", "H(9)", "--tz", "UTC", "--at", "2026/2/30"]).code, 2);
    assert_eq!(tb(&["check", "--tz", "UTC"]).code, 2);
    assert_eq!(tb(&["bogus"]).code, 2);
    assert_eq!(tb(&["check", "H(9)", "--nope"]).code, 2);
}

#[test]
fn a_schedule_of_dash_is_read_from_standard_input() {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tb"))
        .args(["check", "-", "--tz", "UTC", "--at", "2026/12/22 9:30"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("tb runs");
    child.stdin.take().unwrap().write_all(b"H(9) // morning\n").unwrap();
    assert_eq!(child.wait().unwrap().code(), Some(0));
}

#[test]
fn skipped_and_repeated_hours_follow_the_library() {
    // the clocks skip 2:00 on 2023/3/12 in New York; the next 2:30 is the day after
    let run = tb(&["next", "T(2:30)", "--tz", "America/New_York", "--at", "2023/3/12 0:00"]);
    assert_eq!(run.out, "2023/3/13 02:30:00");
}

#[test]
fn help_and_version() {
    assert_eq!(tb(&[]).code, 0);
    assert!(tb(&["--help"]).out.contains("usage: tb"));
    assert!(tb(&["--version"]).out.starts_with("tb "));
}

#[test]
fn show_draws_one_row_per_schedule_in_plain_text() {
    let run = tb(&["show", "@office: DW(mon-fri)", "--tz", "UTC", "--from", "2026/12/21", "--width", "28", "--color", "never"]);
    let lines: Vec<&str> = run.out.lines().take(3).collect();
    assert_eq!(run.code, 0);
    assert_eq!(lines[0], "2026/12/21 00:00 to 2026/12/28 00:00  UTC  6h per column");
    assert_eq!(lines[1], "        Mon 21  Wed 23  Fri 25");
    assert_eq!(lines[2], "office  ####################........");
}

#[test]
fn show_names_unnamed_rows_by_their_expression_and_keeps_the_order() {
    let run = tb(&["show", "H(9)", "@late: H(22)", "--tz", "UTC", "--from", "2026/12/22", "-i", "1h", "-w", "24", "--color", "never"]);
    let rows: Vec<&str> = run.out.lines().skip(2).take(2).collect();
    assert!(rows[0].starts_with("H(9)  "));
    assert!(rows[1].starts_with("late  "));
}

#[test]
fn show_draws_a_column_on_if_the_schedule_is_on_at_any_moment_of_it() {
    // 20 minutes a day, in columns of 2 hours
    let beep = ["show", "@beep: n(1-20) AND h(12)", "--tz", "UTC", "--from", "2026/12/21", "--width", "100"];
    let plain = tb(&[&beep[..], &["--color", "never"]].concat());
    assert!(plain.out.lines().next().unwrap().ends_with("2h per column"));
    assert_eq!(plain.out.lines().nth(2).unwrap().matches('#').count(), 7);
    let colour = tb(&[&beep[..], &["--color", "always"]].concat());
    assert_eq!(colour.out.matches("\x1b[38;2;59;130;246m\x1b[48;2;38;44;56m█").count(), 7);
    assert!(colour.out.contains("\x1b[0m"));
}

#[test]
fn show_starts_the_window_on_a_clean_point_for_its_columns() {
    let run = tb(&["show", "@a: H(10)", "--tz", "UTC", "--from", "2026/12/22 10:20", "--interval", "1h", "--width", "25", "--color", "never"]);
    assert_eq!(run.out.lines().next().unwrap(), "2026/12/22 10:00 to 2026/12/23 11:00  UTC  1h per column");
}

#[test]
fn show_errors_name_the_row() {
    let run = tb(&["show", "@ok: H(9)", "@bad: XX", "--tz", "UTC"]);
    assert_eq!((run.code, run.err.as_str()), (2, "bad: Unrecognized token at row:1, col:2-3 \"XX\""));
    assert_eq!(tb(&["show", "--tz", "UTC"]).code, 2);
    assert_eq!(tb(&["show", "H(9)", "-i", "5x"]).code, 2);
    assert_eq!(tb(&["show", "H(9)", "-i", "1m"]).code, 2);
    assert_eq!(tb(&["show", "H(9)", "-w", "0"]).code, 2);
    assert_eq!(tb(&["show", "H(9)", "--color", "rainbow"]).code, 2);
}

#[test]
fn show_takes_any_interval_expression_for_its_columns() {
    let run = tb(&["show", "@a: H(9)", "--tz", "UTC", "--from", "2026/12/22", "-i", "1h + 30n", "-w", "16", "--color", "never"]);
    assert_eq!(run.out.lines().next().unwrap(), "2026/12/22 00:00 to 2026/12/23 00:00  UTC  90m per column");
}

#[test]
fn duration_asks_whether_it_is_on_at_any_moment_of_the_span() {
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00"];
    let check = |duration: &str| tb(&[&["check", "H(12)"][..], &at, &["-d", duration]].concat());
    assert_eq!((check("3h").code, check("3h").out.as_str()), (0, "on"));
    assert_eq!((check("1h").code, check("1h").out.as_str()), (1, "off"));
    assert_eq!(check("1d + 2h - 15n").code, 0);
    assert_eq!(check("2h").code, 1); // 10:00 to 11:59:59
    assert_eq!(check("2h + 1s").code, 0);
    assert_eq!(check("0s").code, 2);
    assert_eq!(check("1h - 2h").code, 2);
    assert_eq!(check("1m").code, 0);
    assert_eq!(check("soon").code, 2);
    assert!(check("1h - 2h").err.starts_with("--duration \"1h - 2h\" must be longer than 0"));
}

#[test]
fn duration_limits_how_far_next_and_prev_look() {
    let next = |duration: &str| tb(&["next", "DW(fri)", "--tz", "UTC", "--at", "2026/12/22", "-d", duration]).code;
    assert_eq!((next("1d"), next("5d")), (1, 0));
    let prev = |duration: &str| tb(&["prev", "DW(fri)", "--tz", "UTC", "--at", "2026/12/28", "-d", duration]).code;
    assert_eq!((prev("1d"), prev("4d")), (1, 0));
}

#[test]
fn check_without_duration_looks_at_the_finest_part_of_at() {
    let on = |schedule: &str, at: &str| tb(&["check", schedule, "--tz", "UTC", "--at", at]).code;
    // a date is a day, a month is a month
    assert_eq!((on("H(9)", "2026/12/24"), on("H(9)", "2026/12/24 0:00")), (0, 1));
    assert_eq!((on("DM(31) AND M(12)", "2026/12"), on("DM(30)", "2027/2")), (0, 1));
    // an hour, a minute and a second, and a zero still counts as written
    assert_eq!((on("N(30)", "2026/12/24 9"), on("N(30)", "2026/12/24 9:00")), (0, 1));
    assert_eq!((on("N(0) AND S(30)", "1:00"), on("N(0) AND S(30)", "1:00:00")), (0, 1));
    // -d wins, and with no --at it is the current second
    assert_eq!(tb(&["check", "H(9)", "--tz", "UTC", "--at", "2026/12/24", "-d", "1s"]).code, 1);
    assert_eq!(tb(&["check", "H(9)", "--tz", "UTC", "--at", "2026/12/24", "-d", "1d"]).code, 0);
}

const AT: [&str; 4] = ["--tz", "UTC", "--at", "2026/12/22 10:00"];

fn with(args: &[&str], more: &[&str]) -> Run {
    tb(&[args, more].concat())
}

#[test]
fn spans_lists_the_next_stretches_the_schedule_is_on() {
    let run = with(&["spans", "H(9-17)", "-n", "3"], &AT);
    assert_eq!(run.code, 0);
    assert_eq!(
        run.out,
        "2026/12/22 10:00:00 to 2026/12/22 17:00:00\n2026/12/23 09:00:00 to 2026/12/23 17:00:00\n2026/12/24 09:00:00 to 2026/12/24 17:00:00"
    );
    // the default is five, and a run cut by the far edge of the window ends in ...
    assert_eq!(with(&["spans", "H(9-17)"], &AT).out.lines().count(), 5);
    assert_eq!(with(&["spans", "ALL", "-d", "1d"], &AT).out, "2026/12/22 10:00:00 to ...");
}

#[test]
fn spans_back_lists_the_nearest_in_time_order() {
    let run = with(&["spans", "H(9-17)", "-n", "2", "--back"], &AT);
    assert_eq!(run.out, "2026/12/21 09:00:00 to 2026/12/21 17:00:00\n2026/12/22 09:00:00 to 2026/12/22 10:00:00");
    assert_eq!(with(&["spans", "ALL", "--back", "-d", "1d"], &AT).out, "... to 2026/12/22 10:00:00");
}

#[test]
fn spans_json_quiet_and_exits() {
    let json = with(&["spans", "H(9-17)", "-n", "1", "--format", "json"], &AT);
    assert_eq!(
        json.out,
        "{\"zone\": \"UTC\", \"spans\": [{\"start\": \"2026/12/22 10:00:00\", \"end\": \"2026/12/22 17:00:00\", \"startInstant\": \"2026-12-22T10:00:00Z\", \"endInstant\": \"2026-12-22T17:00:00Z\", \"seconds\": 25200}]}"
    );
    let none = with(&["spans", "NONE", "-q"], &AT);
    assert!(none.code == 1 && none.out.is_empty());
    assert_eq!(with(&["spans", "H(9-17)", "-q"], &AT).code, 0);
    assert_eq!(with(&["spans", "H(9-17)", "-n", "0"], &AT).code, 2);
    assert_eq!(with(&["spans", "H(9-17)", "-n", "10001"], &AT).code, 2);
    assert_eq!(with(&["spans", "XX"], &AT).code, 2);
    let open = with(&["spans", "ALL", "--format", "json", "-d", "1d"], &AT);
    assert!(open.out.contains("\"end\": null") && open.out.contains("\"seconds\": null"));
}

#[test]
fn spans_follow_a_skipped_hour() {
    // New York skips 2:00 to 3:00 on 2023/3/12: a run of the wall hours 1 to 4 lasts two real hours
    let run = tb(&["spans", "H(1-4)", "--tz", "America/New_York", "--at", "2023/3/12", "-n", "1"]);
    assert_eq!(run.out, "2023/3/12 01:00:00 to 2023/3/12 04:00:00");
    let json = tb(&["spans", "H(1-4)", "--tz", "America/New_York", "--at", "2023/3/12", "-n", "1", "--format", "json"]);
    assert!(json.out.contains("\"seconds\": 7200"));
}

const WEEK: [&str; 6] = ["--tz", "UTC", "--from", "2026/12/21", "--to", "2026/12/28"];

#[test]
fn sum_adds_up_the_time_the_schedule_is_on() {
    assert_eq!(with(&["sum", "H(9-17)"], &WEEK).out, "2d 8h"); // 7 days of 8 hours
    assert_eq!(with(&["sum", "DM(21-22)"], &WEEK).out, "2d");
    assert_eq!(with(&["sum", "DM(31)"], &WEEK).out, "0s");
    assert_eq!(with(&["sum", "DM(31)"], &WEEK).code, 1);
    assert_eq!(with(&["sum", "S(0) AND N(0)"], &WEEK).out, "2m 48s"); // 168 hours, one second each
    // a date-only --to is the start of that day: the 27th is the last day counted
    let day = tb(&["sum", "ALL", "--tz", "UTC", "--from", "2026/12/21", "--to", "2026/12/22"]);
    assert_eq!(day.out, "1d");
}

#[test]
fn sum_counts_ticks_with_u_and_checks_the_window() {
    assert_eq!(with(&["sum", "H(9-17)", "-u", "1d"], &WEEK).out, "7 of 7");
    assert_eq!(with(&["sum", "DW(sat)", "-u", "1d"], &WEEK).out, "1 of 7");
    assert_eq!(with(&["sum", "H(9-17)", "-u", "6h"], &WEEK).out, "14 of 28");
    let json = with(&["sum", "DW(sat)", "-u", "1d", "--format", "json"], &WEEK);
    assert_eq!(json.out, "{\"zone\": \"UTC\", \"seconds\": 86400, \"ticks\": 1, \"of\": 7}");
    let bad = with(&["sum", "H(9-17)", "-u", "5d"], &WEEK);
    assert_eq!(bad.code, 2);
    assert!(bad.err.contains("not a whole number of ticks"));
    assert_eq!(tb(&["sum", "H(9)", "--tz", "UTC", "--from", "2026/12/21"]).code, 2);
    assert_eq!(tb(&["sum", "H(9)", "--tz", "UTC", "--from", "2026/12/22", "--to", "2026/12/21"]).code, 2);
}

#[test]
fn sum_counts_the_seconds_that_pass_over_a_clock_change() {
    // New York: the day the clocks skip an hour has 23 hours, and the day one repeats has 25
    let day = |from: &str, to: &str| tb(&["sum", "ALL", "--tz", "America/New_York", "--from", from, "--to", to]).out;
    assert_eq!(day("2023/3/12", "2023/3/13"), "23h");
    assert_eq!(day("2023/11/5", "2023/11/6"), "1d 1h");
    assert_eq!(day("2023/6/20", "2023/6/21"), "1d");
}

#[test]
fn check_json_says_what_was_asked_and_answered() {
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00"];
    assert_eq!(with(&["check", "H(10)", "--format", "json"], &at).out, "{\"on\": true, \"wall\": \"2026/12/22 10:00:00\", \"seconds\": 60, \"zone\": \"UTC\"}");
    let day = with(&["check", "H(23)", "--format", "json", "--at", "2026/12/22"], &["--tz", "UTC"]);
    assert_eq!(day.out, "{\"on\": true, \"wall\": \"2026/12/22 00:00:00\", \"seconds\": 86400, \"zone\": \"UTC\"}");
    let off = with(&["check", "H(9)", "--format", "json", "-d", "30n"], &at);
    assert!(off.code == 1 && off.out.contains("\"on\": false") && off.out.contains("\"seconds\": 1800"));
    assert!(with(&["check", "H(10)", "--format", "json", "-q"], &at).out.is_empty());
}

fn tb_env(args: &[&str], zone: &str) -> Run {
    let output = Command::new(env!("CARGO_BIN_EXE_tb")).args(args).env("TB_TZ", zone).output().expect("tb runs");
    Run {
        code: output.status.code().unwrap_or(-1),
        out: String::from_utf8_lossy(&output.stdout).trim_end().to_string(),
        err: String::from_utf8_lossy(&output.stderr).trim_end().to_string(),
    }
}

#[test]
fn tb_tz_is_the_zone_unless_tz_is_given() {
    // 15:00 UTC is 10:00 in New York in December
    let ask = ["check", "H(10)", "--at", "2026/12/22 10:00", "--format", "json"];
    assert!(tb_env(&ask, "America/New_York").out.contains("\"zone\": \"America/New_York\"") && tb_env(&ask, "America/New_York").code == 0);
    let both = [&ask[..], &["--tz", "UTC"]].concat();
    assert!(tb_env(&both, "America/New_York").out.contains("\"zone\": \"UTC\""));
    let bad = tb_env(&ask, "Mars/Base");
    assert_eq!(bad.code, 2);
    assert!(bad.err.starts_with("TB_TZ \"Mars/Base\" is not a time zone"));
}

// tb files

/// writes a tb file in the temporary directory and returns its path
fn file_with(name: &str, text: &str) -> String {
    let dir = std::env::temp_dir().join(format!("tb-tests-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path.to_string_lossy().to_string()
}

const FILE: &str = "@office:\ndw(mon-fri)\n\n and h(9-17) // work\n\n@weekend:\ndw(sat-sun)\n@weekend.color: #FF8800\n@office.label: Office hours\n@weekend.x-on-activated: echo hi\n";

#[test]
fn a_whole_at_name_is_that_query_for_every_command() {
    let f = file_with("every.tb", FILE);
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00", "-f", &f];
    assert_eq!(with(&["check", "@office"], &at).out, "on");
    assert_eq!(with(&["check", "@OFFICE"], &at).code, 0);
    assert_eq!(with(&["check", "@weekend"], &at).code, 1);
    assert_eq!(with(&["next", "@weekend"], &at).out, "2026/12/26 00:00:00");
    assert_eq!(with(&["spans", "@weekend", "-n", "1"], &at).out, "2026/12/26 00:00:00 to 2026/12/28 00:00:00");
    assert_eq!(with(&["explain", "@office"], &["--tz", "UTC", "-f", &f]).out, "(dw(mon-fri) AND h(9-17))");
    assert_eq!(tb(&["sum", "@weekend", "--tz", "UTC", "--from", "2026/12/21", "--to", "2026/12/28", "-f", &f]).out, "2d");
}

#[test]
fn at_arguments_that_cannot_be_read_exit_2() {
    let f = file_with("errors.tb", FILE);
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00"];
    let no_file = with(&["check", "@office"], &at);
    assert_eq!((no_file.code, no_file.err.as_str()), (2, "@office needs a file: give -f <file>"));
    let unknown = with(&["check", "@nope", "-f", &f], &at);
    assert!(unknown.code == 2 && unknown.err.starts_with("there is no query named nope in "));
    let undefined = with(&["check", "@office AND @nobody", "-f", &f], &at);
    assert_eq!((undefined.code, undefined.err.as_str()), (2, "@nobody is not defined"));
    let missing = with(&["check", "@office", "-f", "no/such/file.tb"], &at);
    assert!(missing.code == 2 && missing.err.starts_with("cannot read no/such/file.tb"));
}

#[test]
fn a_file_with_a_bad_layout_or_a_bad_query_names_the_problem() {
    let colon = file_with("colon.tb", "@john\nh(1)\n");
    let run = tb(&["check", "@john", "-f", &colon, "--tz", "UTC"]);
    assert_eq!(run.code, 2);
    assert!(run.err.ends_with(":1: error: a header needs a colon: @john:"), "{}", run.err);
    let bad = file_with("bad.tb", "@good:\nALL\n@bad:\nh(1\n");
    assert_eq!(tb(&["check", "@good", "-f", &bad, "--tz", "UTC"]).code, 0);
    let run = tb(&["check", "@bad", "-f", &bad, "--tz", "UTC"]);
    assert!(run.code == 2 && run.err.starts_with("bad: "), "{}", run.err);
    let empty = file_with("empty.tb", "@nothing:\n// no query\n");
    assert_eq!(tb(&["check", "@nothing", "-f", &empty, "--tz", "UTC"]).err, "nothing has no expression");
}

#[test]
fn unnamed_queries_are_asked_for_as_query_n() {
    let f = file_with("unnamed.tb", "@: // first\nh(9)\n@:\nh(10)\n");
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00", "-f", &f];
    assert_eq!(with(&["check", "@query 1"], &at).code, 1);
    assert_eq!(with(&["check", "@query 2"], &at).code, 0);
}

#[test]
fn show_f_draws_every_query_and_uses_color() {
    let f = file_with("show.tb", FILE);
    let plain = tb(&["show", "--all", "-f", &f, "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    let rows: Vec<&str> = plain.out.lines().skip(2).take(2).collect();
    assert_eq!(rows, ["Office hours  #####..", "weekend       .....##"]);
    // a row set to #FF8800 draws in it
    let colour = tb(&["show", "--all", "-f", &f, "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "always"]);
    assert!(colour.out.contains("\x1b[38;2;255;136;0m"));
    // chosen queries
    let some = tb(&["show", "--subset", "@weekend @office", "-f", &f, "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    let rows: Vec<&str> = some.out.lines().skip(2).take(2).collect();
    assert_eq!(rows, ["weekend       .....##", "Office hours  #####.."]);
    assert_eq!(tb(&["show", "--tz", "UTC", "@office"]).code, 2);
}

#[test]
fn lint_prints_findings_and_exits_by_their_level() {
    let text = "@good:\nh(1)\n@bad:\nh(1\n@good.colour: #fff\n@joh.note: x\n";
    let f = file_with("lint.tb", text);
    let run = tb(&["lint", "-f", &f]);
    assert_eq!(run.code, 1);
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(lines.len(), 3, "{}", run.out);
    assert!(lines[0].starts_with(&format!("{f}:3: error: bad: ")));
    assert_eq!(lines[1], format!("{f}:5: warning: good: \"colour\" is not a key tb knows"));
    assert_eq!(lines[2], format!("{f}:6: error: there is no query named joh"));
}

#[test]
fn lint_exits_0_for_a_clean_file_or_warnings_and_2_when_it_cannot_run() {
    let clean = file_with("clean.tb", FILE);
    let run = tb(&["lint", "-f", &clean]);
    assert!(run.code == 0 && run.out.is_empty());
    let warn = file_with("warn.tb", "@a:\nh(1)\n@a.colour: #fff\n");
    let run = tb(&["lint", "-f", &warn]);
    assert!(run.code == 0 && run.out.contains("warning"));
    assert_eq!(tb(&["lint"]).code, 2);
    assert_eq!(tb(&["lint", "-f", "no/such.tb"]).code, 2);
}

#[test]
fn completions_scripts_hold_every_command_and_option_of_the_help() {
    let help = tb(&["--help"]).out;
    let mut commands = Vec::new();
    let mut options = Vec::new();
    let mut in_commands = false;
    for line in help.lines() {
        let line_trim = line.trim();
        if line.starts_with("commands:") {
            in_commands = true;
            continue;
        }
        if line_trim.is_empty() {
            in_commands = false;
        }
        if in_commands {
            commands.push(line_trim.split_whitespace().next().unwrap().to_string());
        } else if line_trim.starts_with('-') && line.starts_with("  ") {
            for word in line_trim.split_whitespace() {
                let word = word.trim_end_matches(',');
                if word.starts_with('-') && word.len() > 1 && word.chars().skip(1).all(|c| c.is_ascii_lowercase() || c == '-') {
                    options.push(word.to_string());
                }
            }
        }
    }
    assert!(commands.len() >= 9 && options.len() >= 18, "{commands:?} {options:?}");
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let script = tb(&["completions", shell]);
        assert_eq!(script.code, 0, "{shell}");
        for command in &commands {
            assert!(script.out.contains(command.as_str()), "{shell} lacks the command {command}");
        }
        for option in &options {
            let wanted = if shell == "fish" { option.trim_start_matches('-').to_string() } else { option.clone() };
            assert!(script.out.contains(&wanted), "{shell} lacks the option {option}");
        }
        assert!(script.out.contains("always never auto") || script.out.contains("'always', 'never', 'auto'"), "{shell} lacks the colors");
    }
    assert_eq!(tb(&["completions", "csh"]).code, 2);
    assert_eq!(tb(&["completions"]).code, 2);
}

#[test]
fn show_reads_several_named_rows_from_one_argument() {
    let run = tb(&["show", "@office: DW(mon-fri) AND H(9-17) @oncall: DW(sat,sun)", "DW(wed)", "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    let rows: Vec<&str> = run.out.lines().skip(2).take(3).collect();
    assert_eq!(rows, ["office   #####..", "oncall   .....##", "DW(wed)  ..#...."]);
    // a lone @handle with no file is an error, and so is an @handle with a bad expression
    assert_eq!(tb(&["show", "@office", "--tz", "UTC"]).code, 2);
    let bad = tb(&["show", "@ok: H(9) @bad: XX", "--tz", "UTC"]);
    assert!(bad.code == 2 && bad.err.starts_with("bad: "), "{}", bad.err);
}

const LINKED: &str = "@holiday: D(12/25)\n@work: DW(mon-fri) AND H(9-17)\n@working: @work AND NOT @holiday\n@loop: @loop AND h(1)\n@broken: h(1\n@uses: @broken\n";

#[test]
fn a_typed_schedule_and_a_query_can_use_other_queries() {
    let f = file_with("linked.tb", LINKED);
    let at = |day: &str| ["--tz", "UTC", "--at", day, "-f", &f.clone()].map(String::from);
    let run = |args: &[&str], day: &str| {
        let mut all: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        all.extend(at(day));
        let refs: Vec<&str> = all.iter().map(String::as_str).collect();
        tb(&refs)
    };
    assert_eq!(run(&["check", "@working"], "2026/12/22 10:00").out, "on");
    assert_eq!(run(&["check", "@working"], "2026/12/25 10:00").out, "off");
    assert_eq!(run(&["check", "@work AND NOT @holiday AND h(10)"], "2026/12/24 10:00").out, "on");
    assert_eq!(run(&["next", "@work AND NOT @holiday"], "2026/12/25 18:00").out, "2026/12/28 09:00:00");
    assert_eq!(tb(&["explain", "@work OR h(1)", "--tz", "UTC", "-f", &f]).out, "((DW(mon-fri) AND H(9-17)) OR h(1))");
}

#[test]
fn reference_errors_name_the_query_that_has_them() {
    let f = file_with("linked_errors.tb", LINKED);
    let run = |q: &str| tb(&["check", q, "-f", &f, "--tz", "UTC"]);
    assert_eq!(run("@loop").err, "loop: a cycle: loop -> loop");
    assert!(run("@uses").err.starts_with("broken: ") || run("@uses").err.starts_with("uses: "), "{}", run("@uses").err);
    assert_eq!(run("h(1) AND @nobody").err, "@nobody is not defined");
    let lint = tb(&["lint", "-f", &f]);
    assert_eq!(lint.code, 1);
    let lines: Vec<&str> = lint.out.lines().collect();
    assert!(lines.iter().any(|l| l.ends_with(":4: error: loop: a cycle: loop -> loop")), "{}", lint.out);
    assert!(lines.iter().any(|l| l.contains(":5: error: broken: ")), "{}", lint.out);
}

#[test]
fn show_rows_can_use_each_other_and_the_file() {
    let f = file_with("showlinked.tb", LINKED);
    let argument = "@a: DW(mon-fri) AND T(9-17) @b: h(10) and n(0-20) and @a";
    let run = tb(&["show", argument, "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    let rows: Vec<&str> = run.out.lines().skip(2).take(2).collect();
    assert_eq!(run.code, 0, "{}", run.err);
    assert_eq!(rows, ["a  #####..", "b  #####.."]);
    // rows and the file together, with metadata inline
    let mixed = tb(&["show", "--subset", "@working@x", "@x: @holiday\n@x.label: Day off", "-f", &f, "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    let rows: Vec<&str> = mixed.out.lines().skip(2).take(2).collect();
    assert_eq!(mixed.code, 0, "{}", mixed.err);
    assert_eq!(rows, ["working  ####...", "Day off  ....#.."]);
    // a name defined in the file and in an argument is an error
    let twice = tb(&["show", "@work: h(1)", "-f", &f, "--tz", "UTC"]);
    assert!(twice.code == 2 && twice.err == "work is defined twice", "{}", twice.err);
    // a reference with no file
    assert_eq!(tb(&["show", "@a: h(1) @b: @c", "--tz", "UTC"]).err, "b: @c is not defined");
}

const PRIMED: &str = "@first: h(9)\n@second: h(10)\n@third: h(11)\n";

#[test]
fn with_a_file_and_no_schedule_commands_use_the_primary_query() {
    let first = file_with("primed_first.tb", PRIMED);
    let named = file_with("primed_named.tb", &format!("{PRIMED}@.primary: @Third\n"));
    let at = ["--tz", "UTC", "--at", "2026/12/22 10:00"];
    let run = |cmd: &str, f: &str| with(&[cmd, "-f", f], &at);
    assert_eq!(run("check", &first).out, "off");
    assert_eq!(run("check", &named).out, "off");
    assert_eq!(with(&["next", "-f", &first], &at).out, "2026/12/23 09:00:00");
    assert_eq!(with(&["next", "-f", &named], &at).out, "2026/12/22 11:00:00");
    assert_eq!(with(&["spans", "-f", &named, "-n", "1"], &at).out, "2026/12/22 11:00:00 to 2026/12/22 12:00:00");
    assert_eq!(with(&["explain", "-f", &named], &["--tz", "UTC"]).out, "h(11)");
    // an unnamed first query is the primary too
    let unnamed = file_with("primed_unnamed.tb", "@: h(10)\n@b: h(11)\n");
    assert_eq!(run("check", &unnamed).out, "on");
    // an empty file
    let empty = file_with("primed_empty.tb", "// nothing\n");
    let none = run("check", &empty);
    assert!(none.code == 2 && none.err.ends_with(" has no queries"), "{}", none.err);
}

#[test]
fn show_draws_the_primary_and_all_draws_every_query() {
    let f = file_with("primed_show.tb", &format!("{PRIMED}@.primary: @second\n"));
    let args = ["--tz", "UTC", "--from", "2026/12/22", "-i", "1h", "-w", "12", "--color", "never"];
    let one = with(&["show", "-f", &f], &args);
    let rows: Vec<&str> = one.out.lines().skip(2).take(5).filter(|l| l.contains('#') || l.contains('.')).collect();
    assert_eq!(rows.len(), 1, "{}", one.out);
    assert!(rows[0].starts_with("second  "), "{}", rows[0]);
    let all = with(&["show", "--all", "-f", &f], &args);
    assert!(all.out.contains("first ") && all.out.contains("second") && all.out.contains("third"), "{}", all.out);
    // --all adds the schedules given
    let more = with(&["show", "--all", "@extra: h(1)", "-f", &f], &args);
    assert!(more.out.contains("third") && more.out.contains("extra"), "{}", more.out);
    let none = tb(&["show", "--all", "H(1)", "--tz", "UTC"]);
    assert_eq!((none.code, none.err.as_str()), (2, "--all needs a file: give -f <file>"));
}

#[test]
fn lint_checks_settings() {
    let f = file_with("primed_lint.tb", "@a: h(1)\n@.primary: @nope\n@.nonsense: UTC\n");
    let run = tb(&["lint", "-f", &f]);
    assert_eq!(run.code, 1);
    assert!(run.out.contains(":2: error: @nope is not defined") && run.out.contains(":3: warning: \"nonsense\" is not a key tb knows"), "{}", run.out);
}

/// runs `tb` and collects what it prints, each drawing ending at a form feed
struct Running {
    child: std::process::Child,
    seen: std::sync::Arc<std::sync::Mutex<String>>,
}

impl Running {
    fn start(args: &[&str]) -> Running {
        use std::io::Read;
        let mut child = Command::new(env!("CARGO_BIN_EXE_tb"))
            .args(args)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .expect("tb runs");
        let seen = std::sync::Arc::new(std::sync::Mutex::new(String::new()));
        let mut stdout = child.stdout.take().unwrap();
        let sink = seen.clone();
        std::thread::spawn(move || {
            let mut buffer = [0u8; 4096];
            while let Ok(n) = stdout.read(&mut buffer) {
                if n == 0 {
                    break;
                }
                sink.lock().unwrap().push_str(&String::from_utf8_lossy(&buffer[..n]));
            }
        });
        Running { child, seen }
    }

    /// waits until `count` drawings have arrived and returns them
    fn drawings(&self, count: usize) -> Vec<String> {
        for _ in 0..80 {
            let text = self.seen.lock().unwrap().clone();
            let parts: Vec<String> = text.split("\x0c\n").map(String::from).collect();
            // the last piece is whatever follows the last form feed
            if parts.len() > count {
                return parts[..parts.len() - 1].to_vec();
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        panic!("no drawing {count}; got {:?}", self.seen.lock().unwrap());
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[test]
fn watch_draws_again_when_the_file_changes_and_keeps_the_last_good_drawing_on_an_error() {
    let f = file_with("watched.tb", "@a: h(9)\n");
    let args = ["show", "-f", &f, "--watch", "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"];
    let run = Running::start(&args);
    let first = run.drawings(1);
    assert!(first[0].contains("a  #######"), "{}", first[0]);

    // a new file: two rows now
    std::fs::write(&f, "@a: h(9)\n@b: dw(sat)\n@.primary: @b\n").unwrap();
    let second = run.drawings(2);
    assert!(second[1].contains("b  .....#."), "{}", second[1]);

    // a syntax error: the old rows stay, the error follows
    std::fs::write(&f, "@a: h(9)\n@b: dw(sat\n@.primary: @b\n").unwrap();
    let third = run.drawings(3);
    assert!(third[2].contains("b  .....#.") && third[2].contains("b: Unrecognized token"), "{}", third[2]);

    // fixed: new rows again
    std::fs::write(&f, "@a: h(9)\n@b: dw(sun)\n@.primary: @b\n").unwrap();
    let fourth = run.drawings(4);
    assert!(fourth[3].contains("b  ......#") && !fourth[3].contains("Unrecognized"), "{}", fourth[3]);
}

#[test]
fn watch_draws_typed_queries_with_no_file() {
    let run = Running::start(&["show", "h(9)", "--watch", "--tz", "UTC", "--from", "2026/12/21", "-i", "1d", "-w", "7", "--color", "never"]);
    assert!(run.drawings(1)[0].contains("h(9)  #######"));
    let calendar = Running::start(&["cal", "ALL", "--watch", "--tz", "UTC", "--from", "2026/12/21", "--color", "never"]);
    assert!(calendar.drawings(1)[0].contains("December 2026"));
    // with no file to correct, a mistake ends it
    for command in ["show", "cal"] {
        let bad = tb(&[command, "h(9", "--watch", "--tz", "UTC"]);
        assert!(bad.code == 2 && !bad.err.is_empty(), "{command}: {}", bad.err);
    }
}

#[test]
fn file_settings_set_the_interval_and_width_of_show_and_options_override_them() {
    let f = file_with("settings.tb", "@a: DW(mon-fri)\n@.interval: 1d\n@.x-width: 7\n");
    let base = ["--tz", "UTC", "--from", "2026/12/21", "--color", "never"];
    let run = |extra: &[&str]| {
        let mut args = vec!["show", "-f", &f];
        args.extend_from_slice(extra);
        with(&args, &base)
    };
    let rows = |r: &Run| r.out.lines().nth(2).unwrap().to_string();
    let setting = run(&[]);
    assert!(setting.out.starts_with("2026/12/21 00:00 to 2026/12/28 00:00  UTC  1d per column"), "{}", setting.out);
    assert_eq!(rows(&setting), "a  #####..");
    // options win
    assert_eq!(rows(&run(&["-w", "3"])), "a  ###");
    assert!(run(&["-i", "2d", "-w", "3"]).out.contains("2d per column"));
    // a setting in an argument wins over the file's
    let argued = with(&["show", "-f", &f, "@b: h(1)\n@.x-width: 2"], &base);
    assert_eq!(argued.out.lines().nth(2).unwrap(), "b  ##");
    // a bad setting names itself
    let bad = file_with("settings_bad.tb", "@a: h(1)\n@.x-width: wide\n");
    let r = with(&["show", "-f", &bad], &base);
    assert_eq!((r.code, r.err.as_str()), (2, "@.x-width \"wide\" is not a number of columns, 1 to 100000"));
    let bad = file_with("settings_bad2.tb", "@a: h(1)\n@.interval: 3m\n");
    assert!(with(&["show", "-f", &bad], &base).err.starts_with("@.interval "));
}

#[test]
fn lint_checks_the_interval_and_width_settings() {
    let f = file_with("settings_lint.tb", "@a: h(1)\n@.interval: 3x\n@.x-width: 0\n@.duration: 0d\n");
    let run = tb(&["lint", "-f", &f]);
    assert_eq!(run.code, 1);
    assert!(run.out.contains(":2: error: interval \"3x\" is not a duration"), "{}", run.out);
    assert!(run.out.contains(":4: error: duration it must be longer than 0"), "{}", run.out);
    assert!(run.out.contains(":3: error: x-width \"0\" is not a number of columns, 1 to 100000"), "{}", run.out);
    let col = file_with("settings_column.tb", "@a: h(1)\n@.column: fortnight\n@.locale: de-DE\n");
    let run = tb(&["lint", "-f", &col]);
    assert!(run.out.contains(":2: error: column \"fortnight\" is not hour, day, week, month or year") && !run.out.contains("locale"), "{}", run.out);
    let ok = file_with("settings_ok.tb", "@a: h(1)\n@.interval: 1d + 2h\n@.x-width: 40\n@.duration: 1y + 6m\n");
    let run = tb(&["lint", "-f", &ok]);
    assert!(run.code == 0 && run.out.is_empty(), "{}", run.out);
}

#[test]
fn rows_choose_the_queries_show_draws() {
    let f = file_with("rows.tb", "@a: h(1)\n@a.label: First\n@b: h(2)\n@c: h(3)\n@.subset: @c, @a\n");
    let base = ["--tz", "UTC", "--from", "2026/12/22", "-i", "1h", "-w", "6", "--color", "never"];
    let labels = |r: &Run| r.out.lines().skip(2).filter(|l| l.contains('#') || l.contains('.')).map(|l| l.split_whitespace().next().unwrap().to_string()).collect::<Vec<_>>();
    // the file's @.subset, in its order and with its labels
    let by_file = with(&["show", "-f", &f], &base);
    assert_eq!(labels(&by_file), ["c", "First"], "{}", by_file.out);
    // --subset overrides it
    let by_option = with(&["show", "-f", &f, "--subset", "@b,@a"], &base);
    assert_eq!(labels(&by_option), ["b", "First"], "{}", by_option.out);
    // a subset and inline text: the subset names what is drawn, inline queries included
    let more = with(&["show", "-f", &f, "--subset", "@b", "@x: h(5)"], &base);
    assert_eq!(labels(&more), ["b"], "{}", more.out);
    let named = with(&["show", "-f", &f, "@x: h(5)", "@x@b"], &base);
    assert_eq!(labels(&named), ["x", "b"], "{}", named.out);
    // arguments alone: only those
    assert_eq!(labels(&with(&["show", "-f", &f, "@x: h(5)"], &base)), ["x"]);
    // --all
    assert_eq!(labels(&with(&["show", "-f", &f, "--all"], &base)), ["First", "b", "c"]);
    // a handles-only argument is a subset of its own
    assert_eq!(labels(&with(&["show", "-f", &f, "@b"], &base)), ["b"]);
    assert_eq!(labels(&with(&["show", "-f", &f, "@b@a"], &base)), ["b", "First"]);
    // --all with a subset, an undefined handle, and no file
    assert_eq!(with(&["show", "-f", &f, "--all", "@b"], &base).err, "--all and --subset cannot be used together");
    assert_eq!(with(&["show", "-f", &f, "@nope"], &base).err, format!("there is no query named nope in {f}"));
    assert_eq!(with(&["show", "@b"], &base).err, "@b needs a file: give -f <file>");
    // but an expression that uses one is a row
    assert!(with(&["show", "-f", &f, "@b OR h(9)"], &base).out.contains("@b OR h(9)  "));
    // without @.subset the primary is drawn
    let plain = file_with("rows_plain.tb", "@a: h(1)\n@b: h(2)\n");
    assert_eq!(labels(&with(&["show", "-f", &plain], &base)), ["a"]);
}

#[test]
fn rows_errors() {
    let f = file_with("rows_errors.tb", "@a: h(1)\n@b: h(2)\n");
    let base = ["--tz", "UTC"];
    let err = |args: &[&str]| {
        let r = with(args, &base);
        (r.code, r.err)
    };
    assert_eq!(err(&["show", "--subset", "@a"]), (2, "--subset needs a file: give -f <file>".to_string()));
    assert_eq!(err(&["show", "-f", &f, "--all", "--subset", "@a"]), (2, "--all and --subset cannot be used together".to_string()));
    assert_eq!(err(&["show", "-f", &f, "--subset", "a"]), (2, "--subset \"a\" is not a list of @handles".to_string()));
    assert!(err(&["show", "-f", &f, "--subset", "@nope"]).1.starts_with("there is no query named nope in "));
    let bad = file_with("rows_setting.tb", "@a: h(1)\n@.subset: @nope\n");
    let r = with(&["show", "-f", &bad], &base);
    assert!(r.code == 2 && r.err.starts_with("there is no query named nope in "), "{}", r.err);
    let lint = tb(&["lint", "-f", &bad]);
    assert!(lint.out.contains(":2: error: @nope is not defined"), "{}", lint.out);
}

#[test]
fn several_targets_are_checked_each_and_joined_for_the_rest() {
    let f = file_with("targets.tb", "@a: h(9)\n@a.label: Nine\n@b: h(10)\n");
    let at = ["--tz", "UTC", "--at", "2026/12/22 9:30:00"];
    let one = with(&["check", "-f", &f, "@a"], &at);
    assert_eq!((one.code, one.out.trim()), (0, "on"));
    let both = with(&["check", "-f", &f, "@a@b"], &at);
    assert_eq!((both.code, both.out.as_str()), (1, "Nine: on\nb: off"));
    let json = with(&["check", "-f", &f, "--all", "--format", "json"], &at);
    assert!(json.out.starts_with("[{\"label\": \"Nine\", \"on\": true"), "{}", json.out);
    // next, prev, spans and sum work on the union
    let next = with(&["next", "-f", &f, "@a@b"], &["--tz", "UTC", "--at", "2026/12/22 0:00:00"]);
    assert_eq!(next.out.trim(), "2026/12/22 09:00:00");
    let explained = with(&["explain", "-f", &f, "--all"], &["--tz", "UTC"]);
    assert!(explained.out.starts_with("Nine: ") && explained.out.contains("\nb: "), "{}", explained.out);
}

#[test]
fn watch_draws_again_when_the_time_reaches_the_next_tick() {
    let f = file_with("ticking.tb", "@a: ALL\n");
    // the current minute in UTC, so the window of 60 one-second columns holds now
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64;
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (day, month) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    let year = yoe + era * 400 + i64::from(month <= 2);
    let from = format!("{year}/{month}/{day} {}:{}", rest / 3_600, rest % 3_600 / 60);
    let run = Running::start(&["show", "-f", &f, "--watch", "--tz", "UTC", "--from", &from, "-i", "1s", "-w", "60", "--color", "never"]);
    let drawn = run.drawings(2);
    assert_ne!(drawn[0], drawn[1]);
}

#[test]
fn spans_each_lists_each_target_with_its_handle_and_label() {
    let f = file_with("each.tb", "@a: h(9)\n@a.label: Nine\n@b: h(10)\n");
    let base = ["--tz", "UTC", "--at", "2026/12/22 0:00:00", "-n", "1"];
    let text = with(&["spans", "-f", &f, "--each", "@a@b"], &base);
    assert_eq!(text.out, "Nine: 2026/12/22 09:00:00 to 2026/12/22 10:00:00\nb: 2026/12/22 10:00:00 to 2026/12/22 11:00:00");
    let joined = with(&["spans", "-f", &f, "@a@b"], &base);
    assert_eq!(joined.out, "2026/12/22 09:00:00 to 2026/12/22 11:00:00");
    let json = with(&["spans", "-f", &f, "--each", "--format", "json", "@a"], &base);
    assert!(json.out.contains("\"handle\": \"a\", \"label\": \"Nine\", \"spans\": [{"), "{}", json.out);
}

#[test]
fn describe_writes_each_target_in_english() {
    let f = file_with("describe.tb", "@a: DW(mon-fri) AND T(9-17) - T(12-13)\n@a.label: Work\n@b: @a OR DW(sat)\n");
    let one = tb(&["describe", "DW(mon-fri) AND T(9-17)"]);
    assert_eq!((one.code, one.out.trim()), (0, "Mon–Fri 9–17"));
    assert_eq!(with(&["describe", "-f", &f], &[]).out.trim(), "Mon–Fri 9–17 except 12–13");
    let many = with(&["describe", "-f", &f, "--all"], &[]);
    assert_eq!(many.out.lines().next().unwrap(), "Work: Mon–Fri 9–17 except 12–13");
    assert!(many.out.lines().nth(1).unwrap().starts_with("b: "), "{}", many.out);
    let bad = tb(&["describe", "DW(mon"]);
    assert_eq!(bad.code, 2);
    assert_eq!(tb(&["describe", "@x: ALL", "@y: NONE", "@y@x"]).out, "y: never\nx: always");
}

#[test]
fn bits_prints_a_line_of_handle_label_and_bits_for_each_query() {
    let f = file_with("bits.tb", "@office: DW(mon-fri)\n@office.label: Office hours\n@weekend: DW(sat,sun)\n");
    let window = ["--tz", "UTC", "--from", "2026/12/21", "-i", "1d"];
    let all = with(&["bits", "-f", &f, "--all", "-d", "7d"], &window);
    assert_eq!(all.code, 0, "{}", all.err);
    assert_eq!(all.out, "office\tOffice hours\t1111100\nweekend\tweekend\t0000011");
    // the same window drawn by show: # is 1, . is 0
    let shown = with(&["show", "-f", &f, "--all", "--color", "never", "-w", "7"], &window);
    let rows: Vec<&str> = shown.out.lines().skip(2).take(2).collect();
    assert_eq!(rows, ["Office hours  #####..", "weekend       .....##"]);
    // an inline query has no handle, and a tab in a label is a space
    let inline = with(&["bits", "DW(mon)", "@t: DW(tue)\n@t.label: a\tb", "-d", "7d"], &window);
    assert_eq!(inline.out, "\tDW(mon)\t1000000\nt\ta b\t0100000");
    // the defaults: one hour ticks, 168 of them
    let default = tb(&["bits", "ALL", "--tz", "UTC"]);
    assert_eq!(default.out.rsplit('\t').next().unwrap().len(), 168);
    assert_eq!(with(&["bits", "ALL"], &["--tz", "UTC", "-q"]).out, "");
}

#[test]
fn bits_hex_json_settings_and_errors() {
    let f = file_with("bitsets.tb", "@a: DW(mon-wed)\n@.interval: 1d\n@.duration: 10d\n");
    let base = ["--tz", "UTC", "--from", "2026/12/21"];
    // 1110000111 packed four to a digit, the last padded: 1110 0001 1100
    let hex = with(&["bits", "-f", &f, "--format", "hex"], &base);
    assert_eq!(hex.out, "a\ta\te1c", "{}", hex.err);
    let json = with(&["bits", "-f", &f, "--format", "json"], &base);
    assert_eq!(
        json.out,
        "{\"zone\": \"UTC\", \"from\": \"2026/12/21 00:00:00\", \"fromInstant\": \"2026-12-21T00:00:00Z\", \"interval\": 86400, \"months\": null, \"count\": 10, \"format\": \"01\", \"queries\": [{\"handle\": \"a\", \"label\": \"a\", \"bits\": \"1110000111\"}]}"
    );
        // -w wins over the setting
    assert_eq!(with(&["bits", "-f", &f, "-d", "3d"], &base).out, "a\ta\t111");
    assert_eq!(with(&["bits", "-f", &f, "--format", "x"], &base).err.lines().next(), Some("bits has no --format x: it has 01, hex, json"));
    assert_eq!(with(&["bits", "ALL", "-d", "1000001s", "-i", "1s"], &base).err, "the window is more than 1,000,000 ticks");
    assert_eq!(with(&["bits", "ALL", "-d", "0d"], &base).err, "-d must be longer than 0");
    assert_eq!(with(&["bits", "DW(mon"], &base).code, 2);
}

#[test]
fn bits_window_is_a_duration_of_days_months_and_years() {
    let base = ["--tz", "UTC", "--from", "2026/12/21"];
    let count = |extra: &[&str]| {
        let mut args = vec!["bits", "ALL"];
        args.extend(extra);
        let run = with(&args, &base);
        assert_eq!(run.code, 0, "{}", run.err);
        run.out.rsplit('\t').next().unwrap().len()
    };
    assert_eq!(count(&["-d", "1d", "-i", "2h"]), 12);
    assert_eq!(count(&["-d", "1d", "-i", "5h"]), 5);
    assert_eq!(count(&["-d", "1d + 2h - 15n", "-i", "15n"]), 103);
    assert_eq!(count(&["-d", "1y"]), 8760);
    let leap = tb(&["bits", "ALL", "--tz", "UTC", "--from", "2027/12/21", "-d", "1y", "-i", "1d"]);
    assert_eq!(leap.out.rsplit('\t').next().unwrap().len(), 366);
    // calendar ticks
    assert_eq!(count(&["-d", "1y", "-i", "1m"]), 12);
    assert_eq!(count(&["-d", "10y", "-i", "1y"]), 10);
    assert_eq!(count(&["-d", "1y", "-i", "3m"]), 4);
    assert_eq!(count(&["-d", "45d", "-i", "1m"]), 2);
    let months = with(&["bits", "M(feb)", "-d", "1y", "-i", "1m"], &base);
    assert_eq!(months.out.rsplit('\t').next().unwrap(), "001000000000");
    assert_eq!(with(&["bits", "ALL", "-i", "1m + 1d"], &base).err, "--interval \"1m + 1d\" mixes months or years with days or less");
    assert!(with(&["bits", "ALL", "-d", "1x"], &base).err.starts_with("-d \"1x\" is not a duration"));
}

#[test]
fn bits_with_a_day_that_does_not_exist_has_no_ticks() {
    let empty = tb(&["bits", "DW(mon)", "--tz", "UTC", "--from", "2026/2/30", "-d", "1d"]);
    assert_eq!((empty.code, empty.out.as_str()), (0, "\tDW(mon)"));
    let json = tb(&["bits", "DW(mon)", "--tz", "UTC", "--from", "2026/2/30", "--format", "json"]);
    assert!(json.out.contains("\"from\": null, \"fromInstant\": null") && json.out.contains("\"count\": 0"), "{}", json.out);
    // an end that lands on a day that does not exist
    assert_eq!(tb(&["bits", "ALL", "--tz", "UTC", "--from", "2026/1/31", "-d", "1m"]).out, "\tALL");
    assert_eq!(tb(&["bits", "ALL", "--tz", "UTC", "--from", "2028/2/29", "-d", "1y"]).out, "\tALL");
    // other commands keep the error
    assert_eq!(tb(&["check", "ALL", "--tz", "UTC", "--at", "2026/2/30"]).code, 2);
    assert_eq!(tb(&["show", "ALL", "--tz", "UTC", "--from", "2026/2/30"]).code, 2);
}

#[test]
fn a_method_refuses_the_options_it_does_not_use() {
    let refused = |args: &[&str]| tb(args).err.lines().next().unwrap_or("").to_string();
    assert_eq!(refused(&["bits", "ALL", "-w", "5"]), "bits does not use -w");
    assert_eq!(refused(&["cal", "ALL", "-i", "1d"]), "cal does not use -i");
    assert_eq!(refused(&["explain", "ALL", "--at", "2026/12/21"]), "explain does not use --at");
    assert_eq!(refused(&["describe", "ALL", "--format", "json"]), "describe does not use --format");
    assert_eq!(refused(&["check", "ALL", "--format", "hex"]), "check has no --format hex: it has json");
    assert_eq!(refused(&["explain", "ALL", "-d", "1d"]), "explain does not use -d");
    assert_eq!(refused(&["spans", "ALL", "--watch"]), "spans does not use --watch");
    assert_eq!(refused(&["lint", "--tz", "UTC"]), "lint does not use --tz");
    assert_eq!(tb(&["check", "ALL", "--tz", "UTC", "-q"]).code, 0);
    assert_eq!(tb(&["bits", "ALL", "--tz", "UTC", "-d", "1d", "-i", "1h"]).code, 0);
}

fn cal(extra: &[&str]) -> Run {
    tb(&[&["cal", "--tz", "UTC", "--color", "never"][..], extra].concat())
}

#[test]
fn cal_month_marks_days_with_any_coverage() {
    let run = cal(&["DM(1,15) AND H(9)", "--from", "2026/2/10"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let lines: Vec<&str> = run.out.lines().collect();
    assert_eq!(lines[0], "February 2026  UTC");
    assert_eq!(lines[1], " Mo  Tu  We  Th  Fr  Sa  Su");
    // 1 February 2026 is a Sunday
    assert_eq!(lines[2], "                         1*");
    
    assert!(lines[4].contains("15*"), "{}", lines[4]);
    assert_eq!(lines[5 + 1].trim_end(), "23  24  25  26  27  28");
    assert_eq!(lines.last().unwrap(), &"* on at some time: DM(1,15) AND H(9)");
    // a leap February and weeks starting on Sunday
    let leap = cal(&["NONE", "--from", "2028/2/1", "--week-start", "sun"]);
    assert!(leap.out.contains("27  28  29"), "{}", leap.out);
    assert!(leap.out.lines().nth(1).unwrap().starts_with(" Su  Mo"));
}

#[test]
fn cal_week_day_and_year_views() {
    let week = cal(&["H(9)", "--view", "week", "--from", "2026/12/31"]);
    assert_eq!(week.out.lines().next().unwrap(), "2026/12/28 to 2027/01/03  UTC");
    assert!(week.out.contains("09 *      *"), "{}", week.out);
    assert!(week.out.lines().nth(2).unwrap().starts_with("00 "));
    let day = cal(&["H(9) OR H(13-15)", "--view", "day", "--from", "2026/12/23"]);
    assert_eq!(day.out.lines().next().unwrap(), "Wed 2026/12/23  UTC");
    assert!(day.out.lines().last().unwrap().ends_with("09:00 to 10:00, 13:00 to 15:00"), "{}", day.out);
    let year = cal(&["DM(31)", "--view", "year", "--from", "2026/6/1"]);
    assert_eq!(year.out.lines().next().unwrap(), "2026  UTC");
    assert!(year.out.contains("January") && year.out.contains("December"));
}

#[test]
fn cal_colours_blend_and_dst_days_are_whole() {
    let run = tb(&["cal", "--tz", "UTC", "--color", "always", "H(0-12)", "--from", "2026/12/23"]);
    assert!(run.out.contains("\x1b[48;2;"), "{}", run.out);
    assert!(run.out.contains("■"));
    // a 23 hour day in New York is covered by its 23 hours
    let spring = tb(&["cal", "--tz", "America/New_York", "--color", "never", "ALL", "--view", "day", "--from", "2026/3/8"]);
    assert!(spring.out.ends_with("ALL: 00:00 to 24:00"), "{}", spring.out);
}

#[test]
fn a_file_zone_sits_between_tz_and_tb_tz() {
    let f = file_with("zone.tb", "@a: H(9)\n@.zone: America/New_York\n");
    let ask = ["check", "-f", &f, "--at", "2026/12/22 9:00", "--format", "json"];
    assert!(tb_env(&ask, "UTC").out.contains("\"zone\": \"America/New_York\""));
    let over = [&ask[..], &["--tz", "UTC"]].concat();
    assert!(tb_env(&over, "Asia/Tokyo").out.contains("\"zone\": \"UTC\""));
    let bad = file_with("zone_bad.tb", "@a: H(9)\n@.zone: Mars/Base\n");
    assert_eq!(tb(&["check", "-f", &bad]).err, "@.zone \"Mars/Base\" is not a time zone");
    assert!(tb(&["lint", "-f", &bad]).out.contains(":2: error: zone \"Mars/Base\" is not a time zone"));
}

#[test]
fn cal_refuses_what_it_cannot_draw() {
    assert!(cal(&["ALL", "-n", "1"]).err.starts_with("cal does not use -n"));
    assert!(cal(&["ALL", "--view", "decade"]).err.starts_with("--view \"decade\" is not day, week, month or year"));
    assert!(cal(&["ALL", "--from", "2/30"]).err.contains("does not exist"));
}

#[test]
fn from_and_at_are_the_same_option() {
    let next = |name: &str| tb(&["next", "DW(fri)", "--tz", "UTC", name, "2026/12/22"]).out;
    assert_eq!(next("--from"), next("--at"));
    assert_eq!(tb(&["check", "H(9)", "--tz", "UTC", "--from", "2026/12/22 9"]).code, 0);
    let sum = tb(&["sum", "ALL", "--tz", "UTC", "--at", "2026/12/21", "-d", "2d"]);
    assert_eq!(sum.out, "2d");
    let both = tb(&["check", "H(9)", "--tz", "UTC", "--from", "2026/12/22", "--at", "2026/12/22"]);
    assert_eq!(both.code, 2);
    assert!(both.err.contains("the same option"));
    let ends = tb(&["check", "H(9)", "--tz", "UTC", "-d", "1d", "--to", "2027/1/1"]);
    assert_eq!(ends.code, 2);
    assert!(ends.err.contains("not both"));
}

#[test]
fn to_ends_the_window_and_is_not_included() {
    let at = |command: &str, schedule: &str, from: &str, to: &str| tb(&[command, schedule, "--tz", "UTC", "--from", from, "--to", to]);
    // check: on at any moment before --to
    assert_eq!(at("check", "H(12)", "2026/12/22 10:00", "2026/12/22 12:00").code, 1);
    assert_eq!(at("check", "H(12)", "2026/12/22 10:00", "2026/12/22 12:00:01").code, 0);
    // next: Friday starts at 0:00, which --to leaves out
    assert_eq!(at("next", "DW(fri)", "2026/12/22", "2026/12/25").code, 1);
    assert_eq!(at("next", "DW(fri)", "2026/12/22", "2026/12/25 0:00:01").out, "2026/12/25 00:00:00");
    // prev looks back, so --to is earlier than the start
    assert_eq!(at("prev", "DW(fri)", "2026/12/28", "2026/12/24").out, "2026/12/25 23:59:59");
    assert_eq!(at("prev", "DW(fri)", "2026/12/28", "2026/12/25 23:59:59").code, 1);
    assert_eq!(at("prev", "DW(fri)", "2026/12/28", "2026/12/29").code, 2);
    assert_eq!(at("next", "DW(fri)", "2026/12/28", "2026/12/22").code, 2);
    assert_eq!(at("next", "ALL", "2026/12/22", "2026/12/22 0:00:01").code, 1);
    let spans = tb(&["spans", "H(9)", "--tz", "UTC", "--from", "2026/12/22", "--to", "2026/12/24"]);
    assert_eq!(spans.out.lines().count(), 2);
    let back = tb(&["spans", "H(9)", "--tz", "UTC", "--from", "2026/12/24", "--to", "2026/12/22", "--back"]);
    assert_eq!(back.out.lines().count(), 2);
}

#[test]
fn duration_takes_months_and_years_everywhere() {
    let next = |d: &str| tb(&["next", "M(3)", "--tz", "UTC", "--from", "2026/12/22", "-d", d]).code;
    assert_eq!((next("2m"), next("3m")), (1, 0));
    let prev = tb(&["prev", "Y(2025)", "--tz", "UTC", "--from", "2026/6/1", "-d", "1y"]);
    assert_eq!(prev.out, "2025/12/31 23:59:59");
    assert_eq!(tb(&["sum", "ALL", "--tz", "UTC", "--from", "2027/2/1", "-d", "1m"]).out, "28d");
    let missing = tb(&["next", "ALL", "--tz", "UTC", "--from", "2027/1/31", "-d", "1m"]);
    assert_eq!(missing.code, 2);
    assert!(missing.err.contains("does not exist"));
}

#[test]
fn show_and_bits_cover_the_window() {
    let show = |more: &[&str]| tb(&[&["show", "@a: ALL", "--tz", "UTC", "--from", "2026/12/21", "--color", "never"][..], more].concat());
    let days = show(&["-d", "3d", "-i", "1d"]);
    assert!(days.out.starts_with("2026/12/21 00:00 to 2026/12/24 00:00"), "{}", days.out);
    let to = show(&["--to", "2026/12/24", "-w", "12"]);
    assert!(to.out.starts_with("2026/12/21 00:00 to 2026/12/24 00:00"), "{}", to.out);
    assert!(to.out.contains("6h per column"), "{}", to.out);
    let year = show(&["-d", "1y", "-w", "100"]);
    assert!(year.out.contains("4d per column"), "{}", year.out);
    let fitted = show(&["-d", "1d"]);
    assert!(fitted.out.starts_with("2026/12/21 00:00 to 2026/12/22 00:00"), "{}", fitted.out);
    assert_eq!(show(&["-d", "1d", "-i", "1h", "-w", "10"]).code, 2);
    assert_eq!(show(&["-d", "1y", "-i", "1s"]).code, 2);
    let bits = tb(&["bits", "@a: ALL", "--tz", "UTC", "--from", "2026/12/21", "--to", "2026/12/21 3:00"]);
    assert!(bits.out.ends_with("111"), "{}", bits.out);
}

#[test]
fn cal_draws_every_period_the_window_touches() {
    let cal = |more: &[&str]| tb(&[&["cal", "DW(mon)", "--tz", "UTC", "--from", "2026/12/15", "--color", "never"][..], more].concat()).out;
    let titles = |out: &str| ["December 2026", "January 2027", "February 2027", "March 2027"].iter().filter(|t| out.contains(*t)).count();
    assert_eq!(titles(&cal(&[])), 1);
    assert_eq!(titles(&cal(&["-d", "2m"])), 3);
    // --to is not included, so March is not touched
    assert_eq!(titles(&cal(&["--to", "2027/3/1"])), 3);
    assert_eq!(cal(&["--view", "day", "-d", "3d"]).matches("UTC").count(), 3);
    let many = tb(&["cal", "ALL", "--tz", "UTC", "--view", "day", "-d", "10y"]);
    assert_eq!(many.code, 2);
}

const PROPERTIES: &str = "@.zone: UTC\n@Call: H(9)\n@Call.label: Call\n@call.x-on-activated: echo hi\n@call.Label: On \"call\"\n@bad: H(\n@bad.note: broken\n";

#[test]
fn get_and_keys_read_the_properties() {
    let f = file_with("read.tb", PROPERTIES);
    let run = tb(&["get", "@CALL.label", "-f", &f]);
    assert_eq!((run.code, run.out.as_str()), (0, "On \"call\""));
    assert_eq!(tb(&["get", "@.zone", "-f", &f]).out, "UTC");
    let unset = tb(&["get", "@call.color", "-f", &f]);
    assert_eq!((unset.code, unset.out.as_str(), unset.err.as_str()), (1, "", ""));
    // a query with a syntax error still has its properties
    assert_eq!(tb(&["get", "@bad.note", "-f", &f]).out, "broken");
    assert_eq!(tb(&["keys", "@call", "-f", &f]).out, "label\nx-on-activated");
    assert_eq!(tb(&["keys", "@.", "-f", &f]).out, "zone");
    assert_eq!(tb(&["keys", "--all", "-f", &f]).out, "@.zone\n@Call.label\n@Call.x-on-activated\n@bad.note");
    // the text of an argument is a source too
    assert_eq!(tb(&["get", "@a.label", "@a: H(9)\n@a.label: typed"]).out, "typed");
}

#[test]
fn get_and_keys_print_json() {
    let f = file_with("json.tb", PROPERTIES);
    assert_eq!(tb(&["get", "@call.label", "-f", &f, "--format", "json"]).out, r#"{"handle": "Call", "key": "label", "value": "On \"call\""}"#);
    let unset = tb(&["get", "@.column", "-f", &f, "--format", "json"]);
    assert_eq!((unset.code, unset.out.as_str()), (1, r#"{"handle": null, "key": "column", "value": null}"#));
    assert_eq!(tb(&["keys", "@bad", "-f", &f, "--format", "json"]).out, r#"{"handle": "bad", "keys": ["note"]}"#);
    assert_eq!(
        tb(&["keys", "--all", "-f", &f, "--format", "json"]).out,
        r#"{"set": {"zone": "UTC"}, "queries": [{"handle": "Call", "label": "On \"call\"", "properties": {"label": "On \"call\"", "x-on-activated": "echo hi"}}, {"handle": "bad", "label": "bad", "properties": {"note": "broken"}}]}"#
    );
}

#[test]
fn set_writes_the_file() {
    let f = file_with("write.tb", PROPERTIES);
    let run = tb(&["set", "@call.color", "#F59E0B", "-f", &f]);
    assert_eq!((run.code, run.out.as_str(), run.err.as_str()), (0, "", ""));
    assert_eq!(tb(&["get", "@call.color", "-f", &f]).out, "#F59E0B");
    assert_eq!(std::fs::read_to_string(&f).unwrap(), PROPERTIES.replace("@call.Label: On \"call\"\n", "@call.Label: On \"call\"\n@Call.color: #F59E0B\n"));
    // after --, a value may start with a dash
    assert_eq!(tb(&["set", "@call.x-args", "-f", &f, "--", "-q"]).code, 0);
    assert_eq!(tb(&["get", "@call.x-args", "-f", &f]).out, "-q");
}

#[test]
fn properties_that_cannot_be_read_or_set_exit_2() {
    let f = file_with("refused.tb", PROPERTIES);
    for args in [
        &["get", "@nope.label", "-f", &f][..],
        &["get", "call.label", "-f", &f],
        &["get", "@call", "-f", &f],
        &["keys", "@call.label", "-f", &f],
        &["get", "@call.label"],
        &["set", "@nope.k", "v", "-f", &f],
        &["set", "@call.k", "a\nb", "-f", &f],
        &["set", "@call", "v", "-f", &f],
        &["set", "@call.k", "-f", &f],
        &["set", "@call.k", "v"],
        &["set", "@call.k", "v", "-f", "no/such.tb"],
        &["keys", "@call", "--tz", "UTC", "-f", &f],
    ] {
        assert_eq!(tb(args).code, 2, "{args:?}");
    }
    assert_eq!(std::fs::read_to_string(&f).unwrap(), PROPERTIES);
}

/// the text of HTML output, with its tags taken out and its entities undone
fn untagged(html: &str) -> String {
    let mut text = String::new();
    let mut tag = false;
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => text.push(c),
            _ => {}
        }
    }
    let mut out = String::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let end = at + rest[at..].find(';').unwrap();
        out.push(match &rest[at + 1..end] {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            number => char::from_u32(u32::from_str_radix(number.strip_prefix("#x").unwrap(), 16).unwrap()).unwrap(),
        });
        rest = &rest[end + 1..];
    }
    out + rest
}

#[test]
fn html_holds_the_same_text_as_the_drawing() {
    let f = file_with("html.tb", "@a: DW(mon-fri) AND H(9-17)\n@a.label: R&D <é>\n@a.color: #FF8800\n@b: H(1)\n");
    let base = ["-f", &f, "--all", "--tz", "UTC", "--from", "2026/12/23"];
    let drawings: [&[&str]; 5] = [&["show"], &["cal", "--view", "day"], &["cal", "--view", "week"], &["cal", "--view", "month"], &["cal", "--view", "year"]];
    for drawing in drawings {
        let plain = with(drawing, &[&base[..], &["--color", "never"]].concat());
        let html = with(drawing, &[&base[..], &["--color", "never", "--format", "html"]].concat());
        assert_eq!(html.code, 0, "{drawing:?}: {}", html.err);
        assert!(html.out.starts_with("<pre style=\"") && html.out.ends_with("</pre>") && !html.out.contains("<span"), "{}", html.out);
        assert!(html.out.is_ascii(), "{drawing:?}");
        assert_eq!(untagged(&html.out).trim_end(), plain.out, "{drawing:?}");

        let colour = with(drawing, &[&base[..], &["--format", "html"]].concat());
        assert!(colour.out.is_ascii() && colour.out.contains("#ff8800"), "{drawing:?}: {}", colour.out);
        assert!(colour.out.lines().all(|line| line.len() <= 998), "{drawing:?}");
        assert!(!colour.out.contains('\x1b'));
        assert_eq!(colour.out.matches("<span").count(), colour.out.matches("</span>").count());
    }
}

#[test]
fn html_marks_today_and_is_only_for_drawings() {
    let today = tb(&["cal", "H(1)", "--tz", "UTC", "--format", "html"]);
    assert!(today.out.contains("text-decoration:underline"), "{}", today.out);
    for command in ["show", "cal"] {
        for (other, why) in [("--watch", "--format html draws once: it cannot be used with --watch".to_string()), ("--json", "--json is now --format json".to_string())] {
            let run = tb(&[command, "H(1)", "--tz", "UTC", "--format", "html", other]);
            assert_eq!((run.code, run.out.as_str(), run.err.lines().next()), (2, "", Some(why.as_str())));
        }
    }
    assert_eq!(tb(&["spans", "H(1)", "--tz", "UTC", "--format", "html"]).err.lines().next(), Some("spans has no --format html: it has json"));
}

#[test]
fn a_plain_timeline_is_ascii() {
    let f = file_with("ascii.tb", "@a: ALL\n@a.label: a label far too long for a row\n");
    let run = tb(&["show", "-f", &f, "--tz", "UTC", "--color", "never"]);
    assert!(run.out.is_ascii() && run.out.contains("a label far too l...  #") && run.out.ends_with("^ now"), "{}", run.out);
}

#[test]
fn utf8_draws_in_squares() {
    let f = file_with("utf8.tb", "@a: DW(mon-fri) AND H(9-17)\n@a.label: Office\n@a.color: #F59E0B\n@b: DW(fri) AND H(12-24)\n@b.color: #F59E0B\n");
    let base = ["-f", &f, "--all", "--tz", "UTC", "--from", "2026/12/21", "--format", "utf8"];
    let show = with(&["show", "-w", "7", "-d", "7d"], &base);
    assert_eq!(show.out, "2026/12/21 00:00 to 2026/12/28 00:00  UTC  1d per square\n🟧🟧🟧🟧🟧⬜\u{FE0F}⬜\u{FE0F}  Office\n⬜\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}🟨⬜\u{FE0F}⬜\u{FE0F}  b", "{}", show.err);
    assert_eq!(with(&["show"], &base).out.lines().nth(1).map(|l| l.split("  ").next().unwrap_or("").chars().filter(|&c| c != '\u{FE0F}').count()), Some(14));

    let month = with(&["cal"], &base);
    let lines: Vec<&str> = month.out.lines().collect();
    assert_eq!(lines[..3], ["December 2026  UTC", "🔳🟧🟧🟧⬛\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}  1-6", "🟧🟧🟧🟧⬛\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}  7-13"], "{}", month.err);
    assert_eq!(lines[5..], ["🟧🟧🟧🟧🔳🔳🔳  28-31", "🟧 Office", "🟨 b", "⬛\u{FE0F} more than one"]);

    let week = with(&["cal", "--view", "week"], &base);
    let lines: Vec<&str> = week.out.lines().collect();
    assert_eq!(lines[1], "Mon 21, Tue 22, Wed 23, Thu 24, Fri 25, Sat 26, Sun 27");
    assert_eq!((lines[2 + 9], lines[2 + 12], lines[2 + 17]), ("09 🟧🟧🟧🟧🟧⬜\u{FE0F}⬜\u{FE0F}", "12 🟧🟧🟧🟧⬛\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}", "17 ⬜\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}⬜\u{FE0F}🟨⬜\u{FE0F}⬜\u{FE0F}"));

    let day = with(&["cal", "--view", "day"], &base);
    assert_eq!(day.out.lines().nth(1 + 9), Some("09 🟧"), "{}", day.out);
    for run in [show, month, week, day] {
        assert!(!run.out.contains('\x1b'));
    }
}

#[test]
fn each_command_has_its_own_formats() {
    let refused = |words: &[&str]| {
        let run = tb(words);
        assert_eq!((run.code, run.out.as_str()), (2, ""), "{words:?}");
        run.err.lines().next().unwrap_or("").to_string()
    };
    assert_eq!(refused(&["cal", "ALL", "--format", "json"]), "cal has no --format json: it has html, utf8");
    assert_eq!(refused(&["bits", "ALL", "--format", "utf8"]), "bits has no --format utf8: it has 01, hex, json");
    assert_eq!(refused(&["lint", "--format", "json"]), "lint does not use --format");
    assert_eq!(refused(&["show", "ALL", "--format", "utf8", "--watch"]), "--format utf8 draws once: it cannot be used with --watch");
    assert_eq!(refused(&["show", "ALL", "--format", "utf8", "--color", "never"]), "--format utf8 has its own colors: it cannot be used with --color");
    assert_eq!(refused(&["cal", "ALL", "--format", "utf8", "--view", "year"]), "--format utf8 has no year view: use day, week or month");
}
