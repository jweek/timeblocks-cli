//! The program itself: its options, the dry run, and real commands.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

fn tbjob() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_tbjob"));
    command.env("TB_TZ", "UTC");
    command
}

/// a folder of its own with `jobs.tb` in it
fn folder(name: &str, jobs: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("jobs.tb"), jobs).unwrap();
    folder
}

struct Result_ {
    code: i32,
    out: String,
    err: String,
}

fn run(folder: &Path, args: &[&str]) -> Result_ {
    let done = tbjob().current_dir(folder).args(args).output().unwrap();
    let text = |bytes: Vec<u8>| String::from_utf8_lossy(&bytes).replace("\r\n", "\n");
    Result_ { code: done.status.code().unwrap_or(-1), out: text(done.stdout), err: text(done.stderr) }
}

/// a running tbjob that is ended when the test is
struct Daemon(Child);

impl Daemon {
    fn start(folder: &Path) -> Daemon {
        let log = std::fs::File::create(folder.join("stderr.txt")).unwrap();
        Daemon(tbjob().current_dir(folder).args(["-f", "jobs.tb"]).stdout(Stdio::null()).stderr(log).spawn().unwrap())
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// waits up to 15 seconds for a file to hold `wanted`
fn wait_for(path: &Path, wanted: &str) -> String {
    let until = Instant::now() + Duration::from_secs(15);
    loop {
        let text = std::fs::read_to_string(path).unwrap_or_default();
        if text.contains(wanted) {
            return text;
        }
        assert!(Instant::now() < until, "no \"{wanted}\" in {}: {text}", path.display());
        std::thread::sleep(Duration::from_millis(100));
    }
}

const REPORT: &str = "@report: DW(mon-fri) AND H(9-17)\n@report.label: Day's report\n@report.x-on-activated: run {handle} {label} {start} {END} {!end} {nope} {{!SPANS}}\n@report.x-on-deactivated: done {count} {spans}\n";

#[test]
fn a_dry_run_prints_the_triggers_in_time_order() {
    let folder = folder("dry", REPORT);
    let done = run(&folder, &["-f", "jobs.tb", "--dry-run", "--from", "2026/12/21", "-d", "1d"]);
    assert_eq!(done.code, 0, "{}", done.err);
    let label = if cfg!(windows) { "\"Day's report\"" } else { "'Day'\\''s report'" };
    let lines: Vec<&str> = done.out.lines().collect();
    assert_eq!(
        lines,
        [
            format!("2026-12-21T09:00:00+00:00  report  x-on-activated  run report {label} 2026-12-21T09:00:00+00:00 2026-12-21T17:00:00+00:00 {{end}} {{nope}} {{{{SPANS}}}}"),
            "2026-12-21T17:00:00+00:00  report  x-on-deactivated  done 1 2026-12-21T09:00:00+00:00/2026-12-21T17:00:00+00:00".to_string(),
        ]
    );
    // --at is --from, and --to is not included
    let to = run(&folder, &["-f", "jobs.tb", "--dry-run", "--at", "2026/12/21", "--to", "2026/12/21 17:00"]);
    assert_eq!(to.out.lines().count(), 1);
    assert!(!folder.join("jobs.tb.state").exists());
}

#[test]
fn a_dry_run_shows_ticks() {
    let folder = folder("ticks", "@a: H(9)\n@a.x-on-tick: t {start}\n@a.x-interval: 20n\n");
    let done = run(&folder, &["-f", "jobs.tb", "--dry-run", "--from", "2026/12/21", "-d", "2d"]);
    let times: Vec<&str> = done.out.lines().map(|l| &l[..16]).collect();
    assert_eq!(times, ["2026-12-21T09:00", "2026-12-21T09:20", "2026-12-21T09:40", "2026-12-22T09:00", "2026-12-22T09:20", "2026-12-22T09:40"]);
}

#[test]
fn mistakes_stop_the_start() {
    let cases = [
        ("@a: H(9)\n@a.x-on-boot: ls\n", "is not a hook"),
        ("@a: H(9)\n@a.x-on-tick:\n", "has no command"),
        ("@.x-on-tick: ls\n@a: H(9)\n", "belongs to a query"),
        ("@a: H(9)\n@a.x-on-tick: ls\n@a.x-interval: soon\n", "x-interval"),
        ("@a: H(9)\n@a.x-on-tick: ls\n@a.x-on-tick-timeout: 60 // default\n", "x-on-tick-timeout"),
        ("@a: H(9)\n@a.x-on-tick: ls\n@a.x-miss-timer: 0\n", "x-miss-timer"),
        ("@a: H(99\n@a.x-on-tick: ls\n", "error"),
        ("@b.x-on-tick: ls\n@a: H(9)\n", "no query named b"),
    ];
    let folder = folder("mistakes", "");
    for (text, wanted) in cases {
        std::fs::write(folder.join("jobs.tb"), text).unwrap();
        let done = run(&folder, &["-f", "jobs.tb", "--dry-run"]);
        assert_eq!(done.code, 2, "{text}");
        assert!(done.err.contains(wanted), "{text}: {}", done.err);
    }
}

#[test]
fn options_that_do_not_go_together_are_refused() {
    let folder = folder("options", REPORT);
    for (args, wanted) in [
        (&["--dry-run"][..], "give the file"),
        (&["-f", "jobs.tb", "--from", "9:00"], "are for --dry-run"),
        (&["-f", "jobs.tb", "--dry-run", "--from", "9:00", "--at", "9:00"], "the same option"),
        (&["-f", "jobs.tb", "--dry-run", "-d", "1d", "--to", "2030/1/1"], "not both"),
        (&["-f", "jobs.tb", "--dry-run", "--to", "2000/1/1"], "--to must be after"),
    ] {
        let done = run(&folder, args);
        assert_eq!(done.code, 2, "{args:?}");
        assert!(done.err.contains(wanted), "{args:?}: {}", done.err);
    }
}

#[test]
fn a_command_gets_its_input_and_its_end_is_logged() {
    let read = if cfg!(windows) { "findstr x-on-activated > got.txt" } else { "cat > got.txt" };
    let folder = folder("input", &format!("@a: ALL\n@a.x-on-activated: {read}\n"));
    let _daemon = Daemon::start(&folder);
    let got = wait_for(&folder.join("got.txt"), "x-on-activated");
    assert!(got.contains("\"handle\":\"a\""), "{got}");
    let log = wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"exit\"");
    assert!(log.contains("\"event\":\"start\"") && log.contains("\"note\":\"0\""), "{log}");
    // a second one may not use the same state
    let second = run(&folder, &["-f", "jobs.tb"]);
    assert_eq!(second.code, 2);
    assert!(second.err.contains("another tbjob"), "{}", second.err);
}

/// a command that takes far longer than a test
fn slow() -> &'static str {
    if cfg!(windows) { "ping -n 60 127.0.0.1 > NUL" } else { "sleep 60" }
}

#[test]
fn a_command_past_its_timeout_is_killed_while_others_run() {
    let text = format!("@a: ALL\n@a.x-on-activated: {}\n@a.x-on-activated-timeout: 2\n@a.x-on-tick: echo tick>>ticks.txt\n@a.x-interval: 1s\n", slow());
    let folder = folder("timeout", &text);
    let _daemon = Daemon::start(&folder);
    wait_for(&folder.join("ticks.txt"), "tick");
    wait_for(&folder.join("jobs.tb.state/tbjob.log"), "killed after its timeout");
}

#[test]
fn a_run_cut_off_reaches_the_miss_at_the_next_start() {
    let text = format!("@a: ALL\n@a.x-on-activated: {}\n@a.x-on-miss: echo n{{count}}>>missed.txt\n", slow());
    let folder = folder("cut_off", &text);
    {
        let _daemon = Daemon::start(&folder);
        wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"start\"");
    }
    assert!(!folder.join("missed.txt").exists());
    {
        let _daemon = Daemon::start(&folder);
        wait_for(&folder.join("missed.txt"), "n1");
        wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"recovered\"");
        wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"exit\"");
    }
    // taken over once: a third start has nothing to do
    let _daemon = Daemon::start(&folder);
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(std::fs::read_to_string(folder.join("missed.txt")).unwrap().lines().count(), 1);
}

#[test]
fn a_changed_file_is_read_and_a_bad_one_is_not() {
    let folder = folder("reload", "@a: NONE\n@a.x-on-activated: echo ran>>on.txt\n");
    let _daemon = Daemon::start(&folder);
    wait_for(&folder.join("jobs.tb.state/state.json"), "heartbeat");
    std::fs::write(folder.join("jobs.tb"), "@a: ALL AND\n@a.x-on-activated: echo ran>>on.txt\n").unwrap();
    wait_for(&folder.join("stderr.txt"), "keeping the last good file");
    std::fs::write(folder.join("jobs.tb"), "@a: ALL\n@a.x-on-activated: echo ran>>on.txt\n").unwrap();
    wait_for(&folder.join("on.txt"), "ran");
}

/// asks a tbjob started in a group of its own to stop, as Ctrl-Break or SIGTERM does
fn ask_to_stop(child: &Child) {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        }
        assert_ne!(unsafe { GenerateConsoleCtrlEvent(1, child.id()) }, 0, "cannot send the console event");
    }
    #[cfg(unix)]
    assert!(Command::new("sh").arg("-c").arg(format!("kill -TERM {}", child.id())).status().unwrap().success());
}

#[test]
fn a_stop_ends_the_commands_and_logs_them_as_interrupted() {
    let text = format!("@a: ALL\n@a.x-on-activated: {}\n", slow());
    let folder = folder("stop", &text);
    let mut command = tbjob();
    command.current_dir(&folder).args(["-f", "jobs.tb"]).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x200);
    }
    let mut daemon = Daemon(command.spawn().unwrap());
    wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"start\"");
    ask_to_stop(&daemon.0);
    let until = Instant::now() + Duration::from_secs(15);
    let status = loop {
        if let Some(status) = daemon.0.try_wait().unwrap() {
            break status;
        }
        assert!(Instant::now() < until, "tbjob did not stop");
        std::thread::sleep(Duration::from_millis(100));
    };
    assert_eq!(status.code(), Some(0));
    let log = std::fs::read_to_string(folder.join("jobs.tb.state/tbjob.log")).unwrap();
    assert!(log.contains("\"event\":\"interrupted\"") && !log.contains("\"event\":\"exit\""), "{log}");
}

#[test]
fn a_hook_still_running_is_skipped() {
    let text = format!("@a: ALL\n@a.x-on-tick: {}\n@a.x-interval: 1s\n", slow());
    let folder = folder("skipped", &text);
    let _daemon = Daemon::start(&folder);
    let log = wait_for(&folder.join("jobs.tb.state/tbjob.log"), "\"event\":\"skipped\"");
    assert_eq!(log.matches("\"event\":\"start\"").count(), 1, "{log}");
}

/// what `tb set` writes is read by a running tbjob
#[test]
fn a_property_set_in_the_file_is_read() {
    let text = "@a: ALL\n@a.label: before\n";
    let folder = folder("set", &format!("{text}@b: NONE\n@b.x-on-miss: echo b\n"));
    let _daemon = Daemon::start(&folder);
    wait_for(&folder.join("jobs.tb.state/state.json"), "heartbeat");
    let file = std::fs::read_to_string(folder.join("jobs.tb")).unwrap();
    let new = tbfile::PropertyEdit::apply(&file, "a", "x-on-activated", "echo ran>>on.txt").unwrap();
    std::fs::write(folder.join("jobs.tb"), new).unwrap();
    wait_for(&folder.join("on.txt"), "ran");
}
