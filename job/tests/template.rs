//! Quoting and the length of a command line.

use tbjob::hook::Hook;
use tbjob::jobs::Jobs;
use tbjob::shell::Shell;
use tbjob::stretch::Stretch;
use tbjob::template::Template;
use tbjob::trigger::Trigger;

fn filled(label: &str, command: &str, shell: Shell) -> Result<String, String> {
    let jobs = Jobs::parse(&format!("@a: H(9)\n@a.label: {label}\n@a.x-on-miss: {command}\n"), Some("America/Chicago")).unwrap();
    let span = Stretch { start: 1_798_210_800_000, end: None };
    Template::fill(&jobs.list[0], &Trigger::new("a", Hook::Miss, 0, span), shell)
}

#[test]
fn a_label_is_one_argument_of_either_shell() {
    assert_eq!(filled("it's $HOME", "x {label}", Shell::Sh).unwrap(), "x 'it'\\''s $HOME'");
    assert_eq!(filled("a & b", "x {Label}", Shell::Cmd).unwrap(), "x \"a & b\"");
    assert!(filled("100%", "x {label}", Shell::Cmd).is_err());
    assert!(filled("say \"hi\"", "x {label}", Shell::Cmd).is_err());
    // a label that is not used is not a problem
    assert_eq!(filled("100%", "x {handle} {!label}", Shell::Cmd).unwrap(), "x a {label}");
}

#[test]
fn times_carry_the_offset_and_an_unknown_end_is_empty() {
    assert_eq!(filled("a", "{start} {end} {spans}", Shell::Sh).unwrap(), "2026-12-25T09:00:00-06:00 '' 2026-12-25T09:00:00-06:00/");
}

#[test]
fn a_line_too_long_for_the_shell_is_an_error() {
    let long = "x".repeat(8_200);
    assert!(filled("a", &long, Shell::Cmd).unwrap_err().contains("8191"));
    assert!(filled("a", &long, Shell::Sh).is_ok());
}

#[test]
fn a_start_too_far_back_is_empty() {
    let jobs = Jobs::parse("@a: ALL\n@a.x-on-tick: x {start} {spans}\n", Some("UTC")).unwrap();
    let span = tbjob::timetable::Timetable::stretch_at(&jobs.list[0].schedule, 1_798_210_800_000).unwrap();
    assert_eq!((span.start, span.end), (Stretch::UNKNOWN, None));
    let trigger = Trigger::new("a", Hook::Tick, 0, span);
    assert_eq!(Template::fill(&jobs.list[0], &trigger, Shell::Sh).unwrap(), "x '' /");
    assert!(Template::input(&jobs.list[0], &trigger).contains("\"start\":null"));
}
