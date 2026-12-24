//! The commands that are running. None is waited for.

use crate::hook::Hook;
use crate::shell::Shell;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

/// how long a command has to end after it is asked to
#[cfg(unix)]
const GRACE: Duration = Duration::from_secs(10);

pub struct Running {
    pub run: u64,
    pub job: String,
    pub hook: Hook,
    child: Child,
    deadline: Option<Instant>,
}

/// a command that has ended
pub struct Ended {
    pub run: u64,
    pub job: String,
    pub hook: Hook,
    /// None if a signal ended it, or it was killed for its timeout
    pub code: Option<i32>,
    pub timed_out: bool,
}

#[derive(Default)]
pub struct Runner {
    list: Vec<Running>,
    /// where commands run
    pub folder: PathBuf,
}

impl Runner {
    pub fn new(folder: PathBuf) -> Runner {
        Runner { list: Vec::new(), folder }
    }

    pub fn busy(&self, job: &str, hook: Hook) -> bool {
        self.list.iter().any(|r| r.hook == hook && r.job.eq_ignore_ascii_case(job))
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// starts `line` and hands it `input`. `timeout` is in seconds, 0 for none
    pub fn start(&mut self, run: u64, job: &str, hook: Hook, line: &str, input: String, timeout: i64) -> Result<(), String> {
        let mut child = Shell::native()
            .command(line)
            .current_dir(&self.folder)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|e| format!("cannot start the command: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            // a command that does not read it must not hold anything up
            std::thread::spawn(move || {
                let _ = stdin.write_all(input.as_bytes());
            });
        }
        let deadline = (timeout > 0).then(|| Instant::now().checked_add(Duration::from_secs(timeout as u64))).flatten();
        self.list.push(Running { run, job: job.to_string(), hook, child, deadline });
        Ok(())
    }

    /// the commands that have ended, killing those past their time
    pub fn poll(&mut self) -> Vec<Ended> {
        let mut ended = Vec::new();
        let mut i = 0;
        while i < self.list.len() {
            let running = &mut self.list[i];
            let timed_out = running.deadline.is_some_and(|at| Instant::now() >= at);
            let code = match running.child.try_wait() {
                Ok(Some(status)) => Some((status.code(), false)),
                Ok(None) if timed_out => {
                    Self::kill(&mut running.child);
                    Some((None, true))
                }
                Ok(None) => None,
                Err(_) => Some((None, false)),
            };
            match code {
                Some((code, timed_out)) => {
                    let running = self.list.swap_remove(i);
                    ended.push(Ended { run: running.run, job: running.job, hook: running.hook, code, timed_out });
                }
                None => i += 1,
            }
        }
        ended
    }

    /// ends every command and returns those that were running: on Unix each is asked first and killed
    /// after 10 seconds, on Windows they are ended at once
    pub fn stop(&mut self) -> Vec<(u64, String)> {
        let mut list = std::mem::take(&mut self.list);
        #[cfg(unix)]
        {
            for running in &list {
                Self::signal(running.child.id(), 15);
            }
            let until = Instant::now() + GRACE;
            while Instant::now() < until {
                let mut left = false;
                for running in &mut list {
                    let _ = running.child.try_wait();
                    // signal 0 asks whether anything of the group is left
                    left |= Self::signal(running.child.id(), 0);
                }
                if !left {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        for running in &mut list {
            Self::kill(&mut running.child);
        }
        list.into_iter().map(|r| (r.run, r.job)).collect()
    }

    /// ends the command and everything it started
    fn kill(child: &mut Child) {
        #[cfg(unix)]
        Self::signal(child.id(), 9);
        #[cfg(windows)]
        {
            let _ = std::process::Command::new("taskkill")
                .args(["/T", "/F", "/PID", &child.id().to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
        let _ = child.kill();
        let _ = child.wait();
    }

    /// sends a signal to the process group of a command. True if there was anyone to get it
    #[cfg(unix)]
    fn signal(group: u32, signal: i32) -> bool {
        extern "C" {
            fn kill(pid: i32, signal: i32) -> i32;
        }
        // a negative pid is a process group
        unsafe { kill(-(group as i32), signal) == 0 }
    }
}
