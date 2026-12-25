//! `tb cal`: a day, week, month or year drawn as a calendar, each cell coloured by how much of it the queries cover.

use crate::args::Args;
use crate::at::At;
use crate::blend::Blend;
use crate::cli::Cli;
use crate::clock::Clock;
use crate::html::Html;
use crate::color::{Color, Rgb};
use crate::extent::Extent;
use crate::period::{CalView, Period};
use crate::square::Square;
use crate::subset::Subset;
use crate::window::Window;
use jiff::civil::{Date, DateTime, Weekday};
use jiff::ToSpan;
use std::fmt::Write;
use timeblocks_core::{Limits, Schedule, Tick};

const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
/// the most periods one drawing has
const MOST: usize = 1000;
/// the width of a month grid: 7 cells of 3 and 6 spaces
const GRID: usize = 27;

struct Row {
    label: String,
    schedule: Schedule,
    rgb: Rgb,
    /// the color the query names, if it names one
    named: Option<Rgb>,
}

/// what a drawing needs to colour its cells
struct Paint<'a> {
    rows: &'a [Row],
    color: Color,
    today: Date,
    /// --format utf8: the square of each row
    squares: Option<Vec<&'static str>>,
}

pub struct Cal;

impl Cal {
    pub fn run(args: &Args) -> Result<(), String> {
        let drawing = Self::render(args, None, false)?.0;
        print!("{}", if args.format.as_deref() == Some("html") { Html::pre(&drawing) } else { drawing });
        Ok(())
    }

    /// the drawing of `period` (default: the one the command line gives) and the period the command line gave. With
    /// `keys` the last line says what the keys do
    pub fn render(args: &Args, period: Option<Period>, keys: bool) -> Result<(String, Period), String> {
        let subset = Subset::resolve(args)?;
        let zone = Cli::zone(args, &subset.source)?;
        let utf8 = args.format.as_deref() == Some("utf8");
        // the squares carry the color
        let color = if utf8 { Color::Plain } else { Color::detect(args.color.as_deref(), args.format.as_deref() == Some("html"))? };
        let mut rows = Vec::new();
        for (i, query) in subset.list.iter().enumerate() {
            let schedule = Schedule::new(&query.expression, &zone).map_err(|e| match &query.prefix {
                Some(name) => format!("{name}: {}", e.message()),
                None => e.message().to_string(),
            })?;
            rows.push(Row { label: query.label.clone(), schedule, rgb: query.color.unwrap_or(Color::ROWS[i % Color::ROWS.len()]), named: query.color });
        }
        let clock = Schedule::new("NONE", &zone).map_err(|e| e.message().to_string())?;
        let now = Clock::now_ms();
        let today = Window::datetime(&clock, now)?.date();
        let (given, days) = Self::period(args, &clock, now)?;
        let squares = utf8.then(|| Square::assign(&rows.iter().map(|r| r.named).collect::<Vec<_>>()));
        if utf8 && given.view == CalView::Year {
            return Err("--format utf8 has no year view: use day, week or month".into());
        }
        let paint = Paint { rows: &rows, color, today, squares };

        // every period from the one shown to the one that holds the last day of the window
        let mut shown = period.unwrap_or(given);
        let last_day = shown.anchor.checked_add(days.days()).map_err(|e| e.to_string())?;
        let mut out = String::new();
        for count in 1.. {
            if count > MOST {
                return Err(format!("the window is more than {MOST} periods of the view"));
            }
            out.push_str(&match &paint.squares {
                Some(squares) => Self::squared(&paint, squares, &clock, &zone, shown)?,
                None => Self::draw(&paint, &clock, &zone, shown)?,
            });
            let next = shown.moved(1);
            if next == shown || shown.bounds().is_none_or(|(_, end)| end > last_day) {
                break;
            }
            out.push('\n');
            shown = next;
        }
        if keys {
            let _ = writeln!(out, "h/l move  j/k zoom  t reset  q quit");
        }
        Ok((out, given))
    }

    /// one period: its title, grid and legend
    fn draw(paint: &Paint, clock: &Schedule, zone: &str, shown: Period) -> Result<String, String> {
        let (first, end) = shown.bounds().ok_or("the calendar does not reach that far")?;
        let mut out = String::new();
        let _ = writeln!(out, "{}", Self::title(zone, shown.view, first, end)?);
        match shown.view {
            CalView::Month => {
                for line in Self::month(&paint, &clock, first, shown.week_start)? {
                    let _ = writeln!(out, "{line}");
                }
            }
            CalView::Year => {
                for quarter in 0..4 {
                    let blocks = (0..3)
                        .map(|i| Self::month_block(&paint, &clock, first.checked_add((quarter * 3 + i).months()).map_err(|e| e.to_string())?, shown.week_start))
                        .collect::<Result<Vec<_>, String>>()?;
                    for line in 0..blocks[0].len() {
                        let _ = writeln!(out, "{}", blocks.iter().map(|b| b[line].as_str()).collect::<Vec<_>>().join("  ").trim_end());
                    }
                }
            }
            CalView::Week => {
                let days: Vec<Date> = (0..7).map(|i| first.checked_add(i.days()).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
                let head: Vec<String> = days.iter().map(|d| format!("{} {:>2}", DAYS[d.weekday().to_monday_zero_offset() as usize], d.day())).collect();
                let _ = writeln!(out, "   {}", head.join(" "));
                for hour in 0..24 {
                    let mut line = format!("{hour:02} ");
                    let cells: Vec<String> = days.iter().map(|d| Self::hour_cell(&paint, &clock, *d, hour, 6)).collect::<Result<_, _>>()?;
                    line.push_str(&cells.join(" "));
                    let _ = writeln!(out, "{line}");
                }
            }
            CalView::Day => {
                for hour in 0..24 {
                    let _ = writeln!(out, "{hour:02}:00 {}", Self::hour_cell(&paint, &clock, first, hour, 20)?);
                }
            }
        }
        let _ = writeln!(out, "{}", Self::legend(&paint));
        if shown.view == CalView::Day {
            for row in paint.rows {
                let _ = writeln!(out, "{}: {}", row.label, Self::spans(&clock, row, first)?);
            }
        }
        Ok(out)
    }

    fn title(zone: &str, view: CalView, first: Date, end: Date) -> Result<String, String> {
        Ok(match view {
            CalView::Month => format!("{} {}  {}", MONTHS[first.month() as usize - 1], first.year(), zone),
            CalView::Year => format!("{}  {}", first.year(), zone),
            CalView::Week => {
                let last = end.checked_sub(1.day()).map_err(|e| e.to_string())?;
                format!("{}/{:02}/{:02} to {}/{:02}/{:02}  {}", first.year(), first.month(), first.day(), last.year(), last.month(), last.day(), zone)
            }
            CalView::Day => format!("{} {}/{:02}/{:02}  {}", DAYS[first.weekday().to_monday_zero_offset() as usize], first.year(), first.month(), first.day(), zone),
        })
    }

    /// one period in squares. Text goes after the squares of a line, as squares are not as wide as letters
    fn squared(paint: &Paint, squares: &[&'static str], clock: &Schedule, zone: &str, shown: Period) -> Result<String, String> {
        let (first, end) = shown.bounds().ok_or("the calendar does not reach that far")?;
        let mut out = String::new();
        let _ = writeln!(out, "{}", Self::title(zone, shown.view, first, end)?);
        let mut several = false;
        let mut square = |a: DateTime, b: DateTime, tick: i64| -> Result<&'static str, String> {
            let on = paint.rows.iter().map(|r| Ok(Self::coverage(clock, r, a, b, tick)? > 0.0)).collect::<Result<Vec<_>, String>>()?;
            let found = Square::cell(&on, squares);
            several |= found == Square::SEVERAL;
            Ok(found)
        };
        let next = |day: Date| day.checked_add(1.day()).map_err(|e| e.to_string());
        let hour_of = |day: Date, hour: i8| -> Result<(DateTime, DateTime), String> {
            let until = if hour == 23 { next(day)?.at(0, 0, 0, 0) } else { day.at(hour + 1, 0, 0, 0) };
            Ok((day.at(hour, 0, 0, 0), until))
        };
        match shown.view {
            CalView::Month => {
                let lead = if shown.week_start == Weekday::Sunday { first.weekday().to_sunday_zero_offset() } else { first.weekday().to_monday_zero_offset() } as usize;
                let days = first.days_in_month() as usize;
                for week in 0..(lead + days).div_ceil(7) {
                    let mut line = String::new();
                    let mut dates = Vec::new();
                    for cell in week * 7..week * 7 + 7 {
                        if cell < lead || cell >= lead + days {
                            line.push_str(Square::OUTSIDE);
                            continue;
                        }
                        let day = first.with().day((cell - lead + 1) as i8).build().map_err(|e| e.to_string())?;
                        line.push_str(square(day.at(0, 0, 0, 0), next(day)?.at(0, 0, 0, 0), 900)?);
                        dates.push(day.day());
                    }
                    let (from, to) = (dates.first().copied().unwrap_or(0), dates.last().copied().unwrap_or(0));
                    let range = if from == to { from.to_string() } else { format!("{from}-{to}") };
                    let _ = writeln!(out, "{line}  {range}");
                }
            }
            CalView::Week => {
                let days: Vec<Date> = (0..7).map(|i| first.checked_add(i.days()).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
                let head: Vec<String> = days.iter().map(|d| format!("{} {}", DAYS[d.weekday().to_monday_zero_offset() as usize], d.day())).collect();
                let _ = writeln!(out, "{}", head.join(", "));
                for hour in 0..24 {
                    let mut line = format!("{hour:02} ");
                    for day in &days {
                        let (a, b) = hour_of(*day, hour)?;
                        line.push_str(square(a, b, 60)?);
                    }
                    let _ = writeln!(out, "{line}");
                }
            }
            CalView::Day => {
                for hour in 0..24 {
                    let (a, b) = hour_of(first, hour)?;
                    let _ = writeln!(out, "{hour:02} {}", square(a, b, 60)?);
                }
            }
            CalView::Year => return Err("--format utf8 has no year view: use day, week or month".into()),
        }
        for (row, own) in paint.rows.iter().zip(squares) {
            let _ = writeln!(out, "{own} {}", row.label);
        }
        if several {
            let _ = writeln!(out, "{} more than one", Square::SEVERAL);
        }
        Ok(out)
    }

    /// the period the command line gives: `--view` around `--from`, and the days the window goes on past that date
    fn period(args: &Args, clock: &Schedule, now: i64) -> Result<(Period, i64), String> {
        let view = match args.view.as_deref() {
            None => CalView::Month,
            Some(text) => CalView::parse(text).ok_or(format!("--view \"{text}\" is not day, week, month or year"))?,
        };
        let week_start = match args.week_start.as_deref() {
            None | Some("mon") | Some("monday") => Weekday::Monday,
            Some("sun") | Some("sunday") => Weekday::Sunday,
            Some(text) => return Err(format!("--week-start \"{text}\" is not mon or sun")),
        };
        let at = match &args.from {
            Some(text) => {
                if At::missing_day(text, clock, now) {
                    return Err(format!("{} \"{text}\" is a day that does not exist", args.from_name));
                }
                At::instant(args.from_name, text, clock, now)?
            }
            None => now,
        };
        let anchor = Window::datetime(clock, at)?.date();
        let days = match Extent::end(args.to.as_deref(), args.duration.as_deref(), clock, at, now, false)? {
            // the end is not included, so the last day drawn is that of the moment before it
            Some(end) => i64::from((Window::datetime(clock, end - 1)?.date() - anchor).get_days()),
            None => 0,
        };
        Ok((Period { view, anchor, week_start }, days))
    }

    /// the fraction of the wall time from `a` to `b` that the query is on
    fn coverage(clock: &Schedule, row: &Row, a: DateTime, b: DateTime, tick: i64) -> Result<f64, String> {
        let (from, to) = (Window::instant(clock, a)?, Window::instant(clock, b)?);
        let count = (((to - from) / 1000) / tick).max(1);
        let bits = row.schedule.range(from, Tick::Seconds(tick), count as usize, &Limits::default()).map_err(|e| format!("{}: {}", row.label, e.message()))?;
        let on = (0..count as usize).filter(|&i| bits.get(i)).count();
        Ok(on as f64 / count as f64)
    }

    /// the cell text `text`, coloured by what the queries cover from `a` to `b`
    fn cell(paint: &Paint, clock: &Schedule, a: DateTime, b: DateTime, tick: i64, text: String, today: bool) -> Result<String, String> {
        let mut items = Vec::new();
        for row in paint.rows {
            items.push((row.rgb, Self::coverage(clock, row, a, b, tick)?));
        }
        if paint.color == Color::Plain {
            return Ok(text);
        }
        let underline = if today { "\x1b[4m" } else { "" };
        Ok(match Blend::background(&items) {
            Some(bg) => format!("{}{}{underline}{text}{}", paint.color.escape(bg, false), paint.color.escape(Blend::label(bg), true), Color::RESET),
            None => format!("{underline}{text}{}", if today { Color::RESET } else { "" }),
        })
    }

    /// an hour of a day: `width` characters
    fn hour_cell(paint: &Paint, clock: &Schedule, day: Date, hour: i8, width: usize) -> Result<String, String> {
        let a = day.at(hour, 0, 0, 0);
        let b = if hour == 23 { day.checked_add(1.day()).map_err(|e| e.to_string())?.at(0, 0, 0, 0) } else { day.at(hour + 1, 0, 0, 0) };
        let mut text = " ".repeat(width);
        if paint.color == Color::Plain {
            let covered = paint.rows.iter().map(|r| Self::coverage(clock, r, a, b, 60)).collect::<Result<Vec<_>, _>>()?.iter().any(|c| *c > 0.0);
            if covered {
                text.replace_range(0..1, "*");
            }
            return Ok(text);
        }
        Self::cell(paint, clock, a, b, 60, text, false)
    }

    /// a day of a month: its number, 3 characters
    fn day_cell(paint: &Paint, clock: &Schedule, day: Date) -> Result<String, String> {
        let a = day.at(0, 0, 0, 0);
        let b = day.checked_add(1.day()).map_err(|e| e.to_string())?.at(0, 0, 0, 0);
        let mut mark = " ";
        if paint.color == Color::Plain {
            let covered = paint.rows.iter().map(|r| Self::coverage(clock, r, a, b, 900)).collect::<Result<Vec<_>, _>>()?.iter().any(|c| *c > 0.0);
            if covered {
                mark = "*";
            }
        }
        Self::cell(paint, clock, a, b, 900, format!("{:>2}{mark}", day.day()), day == paint.today)
    }

    /// the lines of one month, its name first: each is `GRID` characters wide, and there are always 6 weeks
    fn month_block(paint: &Paint, clock: &Schedule, first: Date, week_start: Weekday) -> Result<Vec<String>, String> {
        let mut lines = vec![format!("{:<w$}", MONTHS[first.month() as usize - 1], w = GRID)];
        lines.extend(Self::month_lines(paint, clock, first, week_start)?);
        while lines.len() < 8 {
            lines.push(" ".repeat(GRID));
        }
        Ok(lines)
    }

    /// the header and the weeks of one month
    fn month_lines(paint: &Paint, clock: &Schedule, first: Date, week_start: Weekday) -> Result<Vec<String>, String> {
        let names = if week_start == Weekday::Sunday { [6, 0, 1, 2, 3, 4, 5] } else { [0, 1, 2, 3, 4, 5, 6] };
        let head: Vec<String> = names.iter().map(|&i| format!("{:>3}", &DAYS[i][..2])).collect();
        let mut lines = vec![head.join(" ")];
        let lead = if week_start == Weekday::Sunday { first.weekday().to_sunday_zero_offset() } else { first.weekday().to_monday_zero_offset() } as usize;
        let mut cells: Vec<String> = vec!["   ".to_string(); lead];
        for d in 1..=first.days_in_month() {
            cells.push(Self::day_cell(paint, clock, first.with().day(d).build().map_err(|e| e.to_string())?)?);
        }
        for week in cells.chunks(7) {
            let mut row = week.to_vec();
            row.resize(7, "   ".to_string());
            lines.push(row.join(" "));
        }
        Ok(lines)
    }

    fn month(paint: &Paint, clock: &Schedule, first: Date, week_start: Weekday) -> Result<Vec<String>, String> {
        Self::month_lines(paint, clock, first, week_start)
    }

    fn legend(paint: &Paint) -> String {
        if paint.color == Color::Plain {
            return format!("* on at some time: {}", paint.rows.iter().map(|r| r.label.as_str()).collect::<Vec<_>>().join(", "));
        }
        paint.rows.iter().map(|r| format!("{}■{} {}", paint.color.escape(r.rgb, true), Color::RESET, r.label)).collect::<Vec<_>>().join("  ")
    }

    /// the spans of a query in a day, as `09:00 to 17:00, 19:00 to 20:30`
    fn spans(clock: &Schedule, row: &Row, day: Date) -> Result<String, String> {
        let from = Window::instant(clock, day.at(0, 0, 0, 0))?;
        let next = Window::instant(clock, day.checked_add(1.day()).map_err(|e| e.to_string())?.at(0, 0, 0, 0))?;
        let count = ((next - from) / 60_000) as usize;
        let bits = row.schedule.range(from, Tick::Seconds(60), count, &Limits::default()).map_err(|e| format!("{}: {}", row.label, e.message()))?;
        let at = |i: usize| -> Result<String, String> {
            if i >= count {
                return Ok("24:00".to_string());
            }
            let d = Window::datetime(clock, from + i as i64 * 60_000)?;
            Ok(format!("{:02}:{:02}", d.hour(), d.minute()))
        };
        let mut found = Vec::new();
        let mut i = 0;
        while i < count {
            if bits.get(i) {
                let start = i;
                while i < count && bits.get(i) {
                    i += 1;
                }
                found.push(format!("{} to {}", at(start)?, at(i)?));
            } else {
                i += 1;
            }
        }
        Ok(if found.is_empty() { "none".to_string() } else { found.join(", ") })
    }
}
