//! The program: it keeps time, runs what is due and writes down what happened.

use crate::args::{Args, USAGE};
use crate::dryrun::DryRun;
use crate::hook::Hook;
use crate::jobs::Jobs;
use crate::journal::Journal;
use crate::memory::Memory;
use crate::record::Record;
use crate::runner::Runner;
use crate::scheduler::{Plan, Scheduler};
use crate::shell::Shell;
use crate::signals::Signals;
use crate::stamp::Stamp;
use crate::template::Template;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use timeblocks::clock::Clock;

const HEARTBEAT: i64 = 60_000;
/// how often the clock, the commands and the signals are looked at
const PAUSE: Duration = Duration::from_millis(100);

/// a command that is in the log and about to start
struct Start {
    run: u64,
    job: String,
    hook: Hook,
    line: Result<String, String>,
    input: String,
    timeout: i64,
}

pub struct App {
    path: String,
    tz: Option<String>,
    scheduler: Scheduler,
    journal: Journal,
    runner: Runner,
    state: PathBuf,
    saved: Memory,
    /// the last run number given out
    last_run: u64,
}

impl App {
    pub fn run(words: Vec<String>) -> i32 {
        if words.iter().any(|w| w == "-h" || w == "--help") {
            print!("{USAGE}");
            return 0;
        }
        if words.iter().any(|w| w == "-V" || w == "--version") {
            println!("tbjob {}", env!("CARGO_PKG_VERSION"));
            return 0;
        }
        let done = Args::parse(words).map_err(|message| format!("{message}\n\n{USAGE}")).and_then(|args| {
            if args.dry_run {
                let jobs = Jobs::read(&args.file, args.tz.as_deref())?;
                DryRun::run(&args, &jobs, &mut std::io::stdout().lock())
            } else {
                Self::open(&args).and_then(|(mut app, _lock)| app.serve())
            }
        });
        Signals::done();
        match done {
            Ok(()) => 0,
            Err(message) => {
                eprintln!("{}", message.trim_end());
                2
            }
        }
    }

    /// reads the jobs and the state. The file returned holds the lock for as long as it is kept
    fn open(args: &Args) -> Result<(App, std::fs::File), String> {
        let jobs = Jobs::read(&args.file, args.tz.as_deref())?;
        let state = PathBuf::from(args.state.clone().unwrap_or_else(|| format!("{}.state", args.file)));
        std::fs::create_dir_all(&state).map_err(|e| format!("cannot make {}: {e}", state.display()))?;
        let lock = std::fs::File::create(state.join("lock")).map_err(|e| format!("cannot open the lock in {}: {e}", state.display()))?;
        lock.try_lock().map_err(|_| format!("another tbjob is using {}", state.display()))?;

        let now = Clock::now_ms();
        let journal = Journal::new(&state.join("tbjob.log"));
        let (seen, unfinished) = journal.open(now)?;
        let memory = Memory::load(&state.join("state.json"))?;
        let saved = memory.clone();
        let mut scheduler = Scheduler::new(jobs.list, memory, seen, now);
        for run in unfinished {
            eprintln!("tbjob: {}: a run was interrupted", run.job);
            scheduler.interrupt(&run.job, run.spans, run.run);
        }
        // the commands of a file run in its folder
        let folder = Path::new(&args.file).parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
        let runner = Runner::new(folder.to_path_buf());
        Ok((App { path: args.file.clone(), tz: args.tz.clone(), scheduler, journal, runner, state, saved, last_run: 0 }, lock))
    }

    fn serve(&mut self) -> Result<(), String> {
        Signals::listen();
        let mut stamp = self.stamp();
        let mut second = 0;
        let mut pruned = Clock::now_ms();
        let mut first = true;
        while !Signals::stopped() {
            let now = Clock::now_ms();
            for ended in self.runner.poll() {
                // a command that ends once we are told to stop may have been cut off by the same signal
                let event = if Signals::stopped() { "interrupted" } else { "exit" };
                let note = match ended.code {
                    _ if ended.timed_out => "killed after its timeout".to_string(),
                    Some(code) => code.to_string(),
                    None => "ended by a signal".to_string(),
                };
                if ended.timed_out || ended.code != Some(0) {
                    eprintln!("tbjob: {}: {}: {note}", ended.job, ended.hook.key());
                }
                self.journal.add(&[Record::about(now, event, ended.run, &ended.job, &note)])?;
            }
            if now / 1000 != second {
                second = now / 1000;
                let fresh = self.stamp();
                if fresh != stamp && fresh.is_some() {
                    stamp = fresh;
                    self.reload(now);
                }
                // at the start, and after a stall, the heartbeat waits until the triggers are written down
                let behind = first || now - self.scheduler.cursor() > HEARTBEAT;
                let beat = self.scheduler.memory.heartbeat.is_none_or(|at| now - at >= HEARTBEAT || now < at);
                if beat && !behind {
                    self.beat(now)?;
                }
                let plan = self.scheduler.step(now);
                // the log first, then the state, and only then the commands
                let starting = self.write_down(plan, now)?;
                if first || (beat && behind) {
                    self.beat(now)?;
                } else if self.scheduler.memory != self.saved {
                    self.save()?;
                }
                first = false;
                for command in starting {
                    self.start(command, now)?;
                }
                if now - pruned >= 3_600_000 {
                    pruned = now;
                    self.scheduler.prune();
                    // no run may be lost while its start is being dropped
                    if self.runner.is_empty() {
                        self.journal.open(now)?;
                    }
                }
            }
            std::thread::sleep(PAUSE);
        }
        let now = Clock::now_ms();
        let records: Vec<Record> = self.runner.stop().into_iter().map(|(run, job)| Record::about(now, "interrupted", run, &job, "tbjob stopped")).collect();
        self.journal.add(&records)?;
        self.beat(now)
    }

    fn beat(&mut self, now: i64) -> Result<(), String> {
        self.scheduler.memory.heartbeat = Some(now);
        self.save()
    }

    fn save(&mut self) -> Result<(), String> {
        self.scheduler.memory.save(&self.state.join("state.json"))?;
        self.saved = self.scheduler.memory.clone();
        Ok(())
    }

    /// what tells that the file has changed
    fn stamp(&self) -> Option<(u64, Option<SystemTime>)> {
        std::fs::metadata(&self.path).ok().map(|m| (m.len(), m.modified().ok()))
    }

    fn reload(&mut self, now: i64) {
        match Jobs::read(&self.path, self.tz.as_deref()) {
            Ok(jobs) => {
                self.scheduler.replace(jobs.list, now);
                eprintln!("tbjob: {} was read again", self.path);
            }
            Err(message) => eprintln!("tbjob: {message}\ntbjob: keeping the last good file"),
        }
    }

    /// writes what is due in the log, and returns the commands to start
    fn write_down(&mut self, plan: Plan, now: i64) -> Result<Vec<Start>, String> {
        for error in &plan.errors {
            eprintln!("tbjob: {error}");
        }
        let mut records: Vec<Record> = Vec::new();
        for (trigger, why) in &plan.passed {
            records.push(Record::of(now, why, None, trigger));
            // with nowhere to send them, interrupted runs are done with
            records.extend(trigger.recovers.iter().map(|&run| Record::about(now, "recovered", run, &trigger.job, "no x-on-miss")));
        }
        let mut starting: Vec<Start> = Vec::new();
        for trigger in plan.run {
            let Some(job) = self.scheduler.jobs.iter().find(|j| j.name == trigger.job) else { continue };
            let taken = starting.iter().any(|s| s.job == job.name && s.hook == trigger.hook);
            if taken || self.runner.busy(&job.name, trigger.hook) {
                eprintln!("tbjob: {}: {} is still running, so this one is skipped", job.name, trigger.hook.key());
                records.push(Record::of(now, "skipped", None, &trigger));
                continue;
            }
            self.last_run = (now as u64 * 1000).max(self.last_run + 1);
            let run = self.last_run;
            records.push(Record::of(now, "start", Some(run), &trigger));
            // the new run now stands for the ones it took over
            if trigger.hook == Hook::Miss {
                records.extend(trigger.recovers.iter().map(|&old| Record::about(now, "recovered", old, &job.name, "")));
            }
            eprintln!("tbjob: {}: {} of {}", job.name, trigger.hook.key(), Stamp::of(job.schedule.zone(), trigger.time));
            starting.push(Start {
                run,
                job: job.name.clone(),
                hook: trigger.hook,
                line: Template::fill(job, &trigger, Shell::native()),
                input: Template::input(job, &trigger),
                timeout: job.timeout(trigger.hook),
            });
        }
        self.journal.add(&records)?;
        Ok(starting)
    }

    fn start(&mut self, command: Start, now: i64) -> Result<(), String> {
        let Start { run, job, hook, line, input, timeout } = command;
        if let Err(message) = line.and_then(|line| self.runner.start(run, &job, hook, &line, input, timeout)) {
            eprintln!("tbjob: {job}: {message}");
            self.journal.add(&[Record::about(now, "failed", run, &job, &message)])?;
        }
        Ok(())
    }
}
