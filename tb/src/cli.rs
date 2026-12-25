//! The commands: check, next, prev and explain.

use crate::args::{Args, Command};
use crate::at::At;
use crate::bits::BitsCommand;
use crate::cal::Cal;
use crate::clock::Clock;
use crate::completions::Completions;
use crate::extent::Extent;
use crate::lint::Lint;
use crate::output::Output;
use crate::properties::Properties;
use crate::spans::SpansCommand;
use crate::sum::SumCommand;
use crate::subset::Subset;
use crate::show::Show;
use crate::watch::Watch;
use timeblocks_core::{Limits, Schedule};

const USAGE: &str = "\
tb: ask a TimeBlocks schedule whether it is on

usage: tb <command> '<schedule>' [options]

commands:
  check    print on or off; exit 0 if on, 1 if off, 2 on an error
  next     the next second it is on, after --from
  prev     the last second it was on, before --from
  spans    the next -n stretches it is on (--back for the last ones), as start to end
  sum      how long it is on from --from for -d or to --to
  lint     everything wrong with the tb file of -f
  keys     the property keys of a query or the set: tb keys '@call' (--all for every one)
  get      the value of a property: tb get '@call.label'; exit 1 if it is not set
  set      set a property in the file of -f: tb set '@call.color' '#F59E0B'
  completions  print a completion script for bash, zsh, fish or powershell
  explain  the schedule with every operation in parentheses
  bits     the bits of a window of ticks for each query, as handle, label and bits on a line (--format hex or json)
  describe a short English description, such as 'Mon–Fri 9–17 except 12–13'
  cal      a day, week, month or year as a calendar coloured by how much the queries cover it (--view, --watch)
  show     draw one timeline row per schedule: tb show '@office: DW(mon-fri) AND H(9-17) @oncall: DW(sat,sun)' ...

options:
  --tz <zone>   an IANA time zone, such as America/Chicago (default: the file's '@.zone', else $TB_TZ, else the machine's)
  --from <time> the start: a date, a time or both, such as '2026/12/24 9:00' (default: now; today 00:00 for
                show and bits). --at is the same option. check looks at the finest part written: a date is
                a day, 2026/12 a month, 9 an hour, 9:00 a minute and 9:00:00 a second
  -d, --duration <duration>
                the length of the window, in y, m, w, d, h, n (minute) and s terms: '90n', '1y + 6m'
  --to <time>   the other end of the window, written as --from is, and not included. prev and spans
                --back look back, so it is before the start. -d or --to, not both
  --format <f>  json: check, next, prev, spans, sum, keys, get and bits print one JSON object.
                html or utf8: how show and cal draw. bits also has 01 and hex
  -n <count>    spans: how many (default 5)
  --back        spans: the last ones before --from, not the next
  --each        spans: the spans of each query of the subset, labelled, not of them joined
  -u <interval> sum: count the ticks of this length that are ever on
  -q, --quiet   print nothing; the exit code is the answer
  -f, --file <file>
                a tb file of queries: '@handle' as a schedule is the query of that name; with no schedule, the primary query
                (the one '@.primary: @handle' names, else the first), and
                with no schedule, the primary (or '@.subset'). An argument of only handles ('@a@b') is a subset;
                show, explain and check give a row or line for each; next, prev, spans and sum join them with OR

the window: check asks if it is on at any moment of it (default: the finest part of --from); next, prev
and spans look no further (default: 5 years); sum needs --from and an end

bits options:
  -i <interval> the length of a tick, also whole months and years: 1m, 3m, 1y (default: the file's '@.interval', else 1h)
  -d <duration> the length of the window (default: the file's '@.duration', else 1w)
  --format <f>  01 (default), hex or json

cal options:
  --view <v>    day, week, month (default) or year; --from <time> is the date it holds
  --week-start <d>
                mon (default) or sun
  -d, --to      draw every period of the view that the window touches
  --color, --watch, --format
                as for show; with --watch: h/l move a period, k/j change the view, t resets, q quits

show options:
  --subset <@a @b>
                the queries of the -f file to work on (default: the file's '@.subset', else its primary)
  --watch       draw again as time passes and whenever the -f file changes (until interrupted). On a terminal: h/l scroll, k/j zoom,
                t resets, q quits (arrows, a/d and w/s also work)
  --all         every query of the -f file
  -d, --to      how much to draw. -i or -w may go with it, not both
  -i, --interval <interval>
                the length of a column (default: the file's '@.interval', else the shortest that fits a week)
  -w, --width <n>
                the number of columns (default: the file's '@.x-width', else the width of $COLUMNS, else 100, less the labels)
  --color <c>   always, never or auto (default: auto)
  --format html one <pre> of HTML, in full colour, to save, paste or mail. Not with --watch
  --format utf8 coloured squares, to paste into a message: 14 to a row unless -w says. cal has no year
                view in it. Not with --watch or --color

keys and get read -f or the text given after the property, and keys --all prints every @name.key.
A word -- ends the options, so a value of set may start with a dash.

A schedule of - is read from standard input. The syntax is at https://timeblocks.org/docs/syntax
";

pub struct Cli;

impl Cli {
    /// runs the command line and returns the exit code
    pub fn run(words: Vec<String>) -> i32 {
        let args = match Args::parse(words) {
            Ok(args) => args,
            Err(message) => return Self::fail(&format!("{message}\n\n{USAGE}")),
        };
        match args.command {
            Command::Help => {
                print!("{USAGE}");
                0
            }
            Command::Version => {
                println!("tb {}", env!("CARGO_PKG_VERSION"));
                0
            }
            _ => Self::query(&args).unwrap_or_else(|message| Self::fail(&message)),
        }
    }

    fn fail(message: &str) -> i32 {
        eprintln!("{}", message.trim_end());
        2
    }

    /// the queries of the subset as one schedule: on at any second one of them is on
    fn schedule(args: &Args, subset: &Subset) -> Result<Schedule, String> {
        let zone = Self::zone(args, &subset.source)?;
        Schedule::new(&subset.union(), &zone).map_err(|e| match subset.only_prefix() {
            Some(name) => format!("{name}: {}", e.message()),
            None => e.message().to_string(),
        })
    }

    /// each query as a schedule of its own, with its label
    pub fn schedules(args: &Args, subset: &Subset) -> Result<Vec<(String, Schedule)>, String> {
        let zone = Self::zone(args, &subset.source)?;
        subset
            .list
            .iter()
            .map(|t| {
                Schedule::new(&t.expression, &zone)
                    .map(|s| (t.label.clone(), s))
                    .map_err(|e| match &t.prefix {
                        Some(name) => format!("{name}: {}", e.message()),
                        None => e.message().to_string(),
                    })
            })
            .collect()
    }

    /// check with several queries: one line each, on only if every one is
    fn check_each(args: &Args, subset: &Subset) -> Result<i32, String> {
        let now = Clock::now_ms();
        let mut all = true;
        let mut json = Vec::new();
        for (label, schedule) in Self::schedules(args, subset)? {
            let (on, at, seconds) = Self::checked(args, &schedule, now)?;
            all &= on;
            if args.json {
                json.push(Output::check_json_labelled(&label, &schedule, on, at, seconds));
            } else if !args.quiet {
                println!("{label}: {}", if on { "on" } else { "off" });
            }
        }
        if args.json && !args.quiet {
            println!("[{}]", json.join(","));
        }
        Ok(if all { 0 } else { 1 })
    }

    /// whether a schedule is on at any moment of the window, and the moment and length used
    fn checked(args: &Args, schedule: &Schedule, now: i64) -> Result<(bool, i64, i64), String> {
        let (at, named) = Self::start(args, schedule, now)?;
        let seconds = Extent::end(args.to.as_deref(), args.duration.as_deref(), schedule, at, now, false)?.map_or(named, |end| Extent::seconds(at, end));
        let error = |e: timeblocks_core::Error| e.message().to_string();
        let on = if seconds <= 1 {
            schedule.is_active(at).map_err(error)?
        } else {
            schedule.next(at - 1000, Some(seconds), &Limits::default()).map_err(error)?.is_some()
        };
        Ok((on, at, seconds))
    }

    /// the start of the window, default now, and the length of the finest part written
    fn start(args: &Args, schedule: &Schedule, now: i64) -> Result<(i64, i64), String> {
        match &args.from {
            Some(text) => At::parse(args.from_name, text, schedule, now).map(|moment| (moment.ms, moment.seconds)),
            None => Ok((now, 1)),
        }
    }

    /// the zone of --tz, else the file's `@.zone`, else TB_TZ, else the machine's
    pub fn zone(args: &Args, source: &tbfile::TbFile) -> Result<String, String> {
        Self::zone_of(args.tz.as_deref(), source)
    }

    /// as `zone`, from the value of --tz
    pub fn zone_of(tz: Option<&str>, source: &tbfile::TbFile) -> Result<String, String> {
        if let Some(zone) = tz {
            return Ok(zone.to_string());
        }
        if let Some((zone, _)) = source.setting("zone") {
            timeblocks_core::Zone::of(zone).map_err(|_| format!("@.zone \"{zone}\" is not a time zone"))?;
            return Ok(zone.to_string());
        }
        match std::env::var("TB_TZ") {
            Ok(zone) if !zone.is_empty() => {
                timeblocks_core::Zone::of(&zone).map_err(|_| format!("TB_TZ \"{zone}\" is not a time zone"))?;
                Ok(zone)
            }
            _ => Ok(Clock::machine_zone()),
        }
    }

    fn query(args: &Args) -> Result<i32, String> {
        if args.command == Command::Show {
            if args.watch {
                return Watch::run(args);
            }
            return Show::run(args).map(|()| 0);
        }
        if args.command == Command::Cal {
            if args.watch {
                return Watch::run(args);
            }
            return Cal::run(args).map(|()| 0);
        }
        if args.command == Command::Bits {
            return BitsCommand::run(args);
        }
        if args.command == Command::Lint {
            return Lint::run(args);
        }
        if matches!(args.command, Command::Keys | Command::Get | Command::Set) {
            return Properties::run(args);
        }
        if args.command == Command::Completions {
            return Completions::run(args);
        }
        let subset = Subset::resolve(args)?;
        if args.command == Command::Explain || args.command == Command::Describe {
            let many = subset.list.len() > 1;
            for (label, schedule) in Self::schedules(args, &subset)? {
                let text = if args.command == Command::Explain { schedule.explain() } else { schedule.describe() };
                if many {
                    println!("{label}: {text}");
                } else {
                    println!("{text}");
                }
            }
            return Ok(0);
        }
        if args.command == Command::Check && subset.list.len() > 1 {
            return Self::check_each(args, &subset);
        }
        let schedule = Self::schedule(args, &subset)?;
        let now = Clock::now_ms();
        if args.command == Command::Sum {
            return SumCommand::run(args, &schedule, now);
        }
        if args.command == Command::Check {
            let (on, at, seconds) = Self::checked(args, &schedule, now)?;
            if args.quiet {
            } else if args.json {
                println!("{}", Output::check_json(&schedule, on, at, seconds));
            } else {
                println!("{}", if on { "on" } else { "off" });
            }
            return Ok(if on { 0 } else { 1 });
        }
        let (at, _) = Self::start(args, &schedule, now)?;
        let backward = args.command == Command::Prev || args.back;
        let end = Extent::end(args.to.as_deref(), args.duration.as_deref(), &schedule, at, now, backward)?;
        // next, prev and a look back leave out --to; spans forward already stop short of their end
        let duration = end.map(|end| if args.command == Command::Spans && !args.back { Extent::seconds(at, end) } else { Extent::within(args.to.as_deref(), at, end) });
        let limits = Limits::default();
        let error = |e: timeblocks_core::Error| e.message().to_string();
        match args.command {
            Command::Next | Command::Prev => {
                let found = if duration == Some(0) {
                    Ok(None)
                } else if args.command == Command::Next {
                    schedule.next(at, duration, &limits)
                } else {
                    schedule.prev(at, duration, &limits)
                }
                .map_err(error)?;
                if args.quiet {
                } else if args.json {
                    println!("{}", Output::json(&schedule, found));
                } else if let Some(ms) = found {
                    println!("{}", Output::wall(&schedule, ms));
                }
                Ok(if found.is_some() { 0 } else { 1 })
            }
            Command::Spans if args.each => SpansCommand::each(args, &Self::schedules(args, &subset)?, &subset, at, duration),
            Command::Spans => SpansCommand::run(args, &schedule, at, duration),
            _ => Ok(0),
        }
    }
}
