//! The command line: a command, one schedule and the options.

use crate::format::Format;

/// what was asked for on the command line
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Check,
    Next,
    Prev,
    Explain,
    Describe,
    Bits,
    Cal,
    Spans,
    Sum,
    Lint,
    Keys,
    Get,
    Set,
    Completions,
    Show,
    Help,
    Version,
}

#[derive(Debug)]
pub struct Args {
    pub command: Command,
    /// the schedule texts; a lone `-` means read it from standard input
    pub schedules: Vec<String>,
    pub tz: Option<String>,
    /// --format json
    pub json: bool,
    /// print nothing: the exit code is the answer
    pub quiet: bool,
    /// the tb file that `@handle` schedules are read from
    pub file: Option<String>,
    /// spans: look back from the start
    pub back: bool,
    /// show: draw again whenever the file changes
    pub watch: bool,
    /// spans: each query's own spans, not the joined ones
    pub each: bool,
    /// every query of the file
    pub all: bool,
    /// spans: how many spans
    pub count: Option<String>,
    /// the end of the window, written as the start is
    pub to: Option<String>,
    /// sum: count ticks of this length
    pub unit: Option<String>,
    /// the start of the window, from --from or --at
    pub from: Option<String>,
    /// which of the two names the start was given by
    pub from_name: &'static str,
    /// the length of the window
    pub duration: Option<String>,
    /// show: the length of a column, an interval expression
    pub interval: Option<String>,
    /// show: the number of columns
    pub width: Option<String>,
    /// the queries of the file to work on, `@a @b`
    pub subset: Option<String>,
    /// the format to write in, one of those the command has
    pub format: Option<String>,
    /// show: always, never or auto
    pub color: Option<String>,
    /// cal: day, week, month or year
    pub view: Option<String>,
    /// cal: the first day of the week, mon or sun
    pub week_start: Option<String>,
}

impl Args {
    /// a message for the user when the line is wrong
    pub fn parse(words: Vec<String>) -> Result<Args, String> {
        let mut words = words.into_iter();
        let command = match words.next().as_deref() {
            None | Some("help") | Some("--help") | Some("-h") => Command::Help,
            Some("--version") | Some("-V") => Command::Version,
            Some("check") => Command::Check,
            Some("next") => Command::Next,
            Some("prev") => Command::Prev,
            Some("explain") => Command::Explain,
            Some("describe") => Command::Describe,
            Some("bits") => Command::Bits,
            Some("cal") => Command::Cal,
            Some("spans") => Command::Spans,
            Some("sum") => Command::Sum,
            Some("lint") => Command::Lint,
            Some("keys") => Command::Keys,
            Some("get") => Command::Get,
            Some("set") => Command::Set,
            Some("completions") => Command::Completions,
            Some("show") => Command::Show,
            Some(other) => return Err(format!("unknown command \"{other}\"")),
        };
        let mut args = Args {
            command,
            schedules: Vec::new(),
            tz: None,
            json: false,
            quiet: false,
            file: None,
            back: false,
            watch: false,
            each: false,
            all: false,
            count: None,
            to: None,
            unit: None,
            from: None,
            from_name: "--from",
            duration: None,
            interval: None,
            width: None,
            subset: None,
            format: None,
            color: None,
            view: None,
            week_start: None,
        };
        // every option typed, as typed, to check against the method's own
        let mut typed: Vec<String> = Vec::new();
        while let Some(word) = words.next() {
            // the words after -- are not options, so a value may start with a dash
            if word == "--" {
                args.schedules.extend(words.by_ref());
                break;
            }
            let (name, inline) = match word.split_once('=') {
                Some((n, v)) if n.starts_with("--") => (n.to_string(), Some(v.to_string())),
                _ => (word.clone(), None),
            };
            if name.starts_with('-') && name != "-" {
                typed.push(name.clone());
            }
            match name.as_str() {
                "--json" => return Err("--json is now --format json".into()),
                "-q" | "--quiet" => args.quiet = true,
                "--back" => args.back = true,
                "--watch" => args.watch = true,
                "--each" => args.each = true,
                "--all" => args.all = true,
                "--tz" | "--at" | "-f" | "--file" | "--from" | "--to" | "-n" | "--count" | "-u" | "--unit" | "-d" | "--duration" | "-i" | "--interval" | "-w" | "--width" | "--subset" | "--format" | "--color" | "--view" | "--week-start" => {
                    let value = match inline {
                        Some(v) => v,
                        None => words.next().ok_or(format!("{name} needs a value"))?,
                    };
                    match name.as_str() {
                        "--tz" => args.tz = Some(value),
                        "--at" => (args.from, args.from_name) = (Some(value), "--at"),
                        "-f" | "--file" => args.file = Some(value),
                        "--from" => (args.from, args.from_name) = (Some(value), "--from"),
                        "--to" => args.to = Some(value),
                        "-n" | "--count" => args.count = Some(value),
                        "-u" | "--unit" => args.unit = Some(value),
                        "-d" | "--duration" => args.duration = Some(value),
                        "-i" | "--interval" => args.interval = Some(value),
                        "-w" | "--width" => args.width = Some(value),
                        "--subset" => args.subset = Some(value),
                        "--format" => args.format = Some(value),
                        "--view" => args.view = Some(value),
                        "--week-start" => args.week_start = Some(value),
                        _ => args.color = Some(value),
                    }
                }
                _ if name.starts_with("--") || (name.starts_with('-') && name.len() == 2 && name != "-") => return Err(format!("unknown option \"{name}\"")),
                _ => args.schedules.push(word),
            }
        }
        args.check_options(&typed)?;
        let given = |names: &[&str]| typed.iter().any(|t| names.contains(&t.as_str()));
        if given(&["--from"]) && given(&["--at"]) {
            return Err("--from and --at are the same option: give one".into());
        }
        if args.to.is_some() && args.duration.is_some() {
            return Err("give -d or --to, not both".into());
        }
        args.check_format()?;
        args.json = args.format.as_deref() == Some("json");
        Ok(args)
    }

    fn check_format(&self) -> Result<(), String> {
        let Some(format) = self.format.as_deref() else { return Ok(()) };
        let formats = Format::of(self.command);
        if !formats.is_empty() && !formats.contains(&format) {
            return Err(format!("{} has no --format {format}: it has {}", self.name(), formats.join(", ")));
        }
        if matches!(self.command, Command::Show | Command::Cal) {
            if self.watch {
                return Err(format!("--format {format} draws once: it cannot be used with --watch"));
            }
            if format == "utf8" && self.color.is_some() {
                return Err("--format utf8 has its own colors: it cannot be used with --color".into());
            }
        }
        Ok(())
    }

    /// the command as typed
    fn name(&self) -> &'static str {
        match self.command {
            Command::Check => "check",
            Command::Next => "next",
            Command::Prev => "prev",
            Command::Spans => "spans",
            Command::Sum => "sum",
            Command::Show => "show",
            Command::Bits => "bits",
            Command::Cal => "cal",
            Command::Explain => "explain",
            Command::Describe => "describe",
            Command::Lint => "lint",
            Command::Keys => "keys",
            Command::Get => "get",
            Command::Set => "set",
            Command::Completions => "completions",
            Command::Help => "help",
            Command::Version => "version",
        }
    }

    /// the options a method uses, by their long names. `--tz`, `-f`, `--subset` and `--all` are
    /// used by every method that reads queries
    fn allowed(command: Command) -> &'static [&'static str] {
        match command {
            Command::Check | Command::Next | Command::Prev => &["--tz", "--file", "--subset", "--all", "--from", "--duration", "--to", "--format", "--quiet"],
            Command::Spans => &["--tz", "--file", "--subset", "--all", "--from", "--duration", "--to", "--count", "--back", "--each", "--format", "--quiet"],
            Command::Sum => &["--tz", "--file", "--subset", "--all", "--from", "--duration", "--to", "--unit", "--format", "--quiet"],
            Command::Show => &["--tz", "--file", "--subset", "--all", "--from", "--duration", "--to", "--interval", "--width", "--color", "--watch", "--format"],
            Command::Cal => &["--tz", "--file", "--subset", "--all", "--from", "--duration", "--to", "--view", "--week-start", "--color", "--watch", "--format"],
            Command::Bits => &["--tz", "--file", "--subset", "--all", "--from", "--interval", "--duration", "--to", "--format", "--quiet"],
            Command::Explain | Command::Describe => &["--tz", "--file", "--subset", "--all"],
            Command::Lint => &["--file"],
            Command::Keys => &["--file", "--all", "--format"],
            Command::Get => &["--file", "--format"],
            Command::Set => &["--file"],
            Command::Completions | Command::Help | Command::Version => &[],
        }
    }

    fn check_options(&self, typed: &[String]) -> Result<(), String> {
        let long = |name: &str| match name {
            "--at" => "--from",
            "-q" => "--quiet",
            "-f" => "--file",
            "-n" => "--count",
            "-u" => "--unit",
            "-d" => "--duration",
            "-i" => "--interval",
            "-w" => "--width",
            other => other,
        }
        .to_string();
        if matches!(self.command, Command::Help | Command::Version) {
            return Ok(());
        }
        let allowed = Self::allowed(self.command);
        match typed.iter().find(|t| !allowed.contains(&long(t).as_str()) && !matches!(t.as_str(), "--help" | "-h" | "--version" | "-V")) {
            Some(option) => Err(format!("{} does not use {option}", self.name())),
            None => Ok(()),
        }
    }
}
