//! The command line.

pub const USAGE: &str = "\
tbjob: run commands when the schedules of a tb file turn on and off

usage: tbjob -f <file> [--tz <zone>] [--state <dir>]
       tbjob -f <file> --dry-run [--from <time> | --at <time>] [-d <duration> | --to <time>] [--tz <zone>]

options:
  -f, --file <file>   the tb file of jobs
  --tz <zone>         an IANA time zone (default: the file's '@.zone', else $TB_TZ, else the machine's)
  --state <dir>       where the heartbeat and the log are kept (default: <file>.state)
  --dry-run           print the triggers of a window and run nothing
  --from <time>       the start of the window, as in tb (default: now). --at is the same option
  -d, --duration <d>  the length of the window, in y, m, w, d, h, n (minute) and s terms (default: 1d)
  --to <time>         the other end of the window, not included, instead of -d

A query with a key of x-on-activated, x-on-deactivated, x-on-tick or x-on-miss is a job.
";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub file: String,
    pub tz: Option<String>,
    pub state: Option<String>,
    pub dry_run: bool,
    pub from: Option<String>,
    /// which of --from and --at gave the start
    pub from_name: &'static str,
    pub duration: Option<String>,
    pub to: Option<String>,
}

impl Args {
    pub fn parse(words: Vec<String>) -> Result<Args, String> {
        let mut args = Args { from_name: "--from", ..Args::default() };
        let mut file = None;
        let mut starts: Vec<&'static str> = Vec::new();
        let mut words = words.into_iter();
        while let Some(word) = words.next() {
            let (name, inline) = match word.split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
                _ => (word.clone(), None),
            };
            if name == "--dry-run" && inline.is_none() {
                args.dry_run = true;
                continue;
            }
            if !matches!(name.as_str(), "-f" | "--file" | "--tz" | "--state" | "--from" | "--at" | "-d" | "--duration" | "--to") {
                return Err(format!("unknown option \"{word}\""));
            }
            let value = match inline {
                Some(value) => value,
                None => words.next().ok_or(format!("{name} needs a value"))?,
            };
            match name.as_str() {
                "-f" | "--file" => file = Some(value),
                "--tz" => args.tz = Some(value),
                "--state" => args.state = Some(value),
                "-d" | "--duration" => args.duration = Some(value),
                "--to" => args.to = Some(value),
                start => {
                    args.from_name = if start == "--at" { "--at" } else { "--from" };
                    starts.push(args.from_name);
                    args.from = Some(value);
                }
            }
        }
        args.file = file.ok_or("give the file of jobs: -f <file>")?;
        if starts.contains(&"--from") && starts.contains(&"--at") {
            return Err("--from and --at are the same option: give one".into());
        }
        if args.duration.is_some() && args.to.is_some() {
            return Err("give -d or --to, not both".into());
        }
        if !args.dry_run && (args.from.is_some() || args.duration.is_some() || args.to.is_some()) {
            return Err("--from, --at, -d and --to are for --dry-run".into());
        }
        if args.dry_run && args.state.is_some() {
            return Err("--dry-run does not use --state".into());
        }
        Ok(args)
    }
}
