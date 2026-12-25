//! `tb show`: one timeline row per schedule.

use crate::args::Args;
use crate::axis::Axis;
use crate::cli::Cli;
use crate::html::Html;
use crate::color::{Color, Rgb};
use crate::square::Square;
use crate::subset::Subset;
use std::fmt::Write;
use crate::glyph::Glyph;
use crate::timeline::Timeline;
use crate::view::View;
use crate::window::Window;
use jiff::civil::DateTime;
use jiff::SignedDuration;
use timeblocks_core::{Limits, Schedule, Tick};

/// the widest a row's label is drawn
const LABEL_MAX: usize = 20;

struct Row {
    label: String,
    schedule: Schedule,
    color: Option<Rgb>,
}

pub struct Show;

impl Show {
    /// draws the rows and prints them
    pub fn run(args: &Args) -> Result<(), String> {
        let drawing = Self::render(args)?;
        print!("{}", if args.format.as_deref() == Some("html") { Html::pre(&drawing) } else { drawing });
        Ok(())
    }

    /// the drawing, as text
    pub fn render(args: &Args) -> Result<String, String> {
        Self::render_view(args, &View::default(), false).map(|(text, _)| text)
    }

    /// the drawing of the window moved and zoomed by `view`, and the window the command line gave. With `keys` the
    /// last line says what the keys do
    pub fn render_view(args: &Args, view: &View, keys: bool) -> Result<(String, Timeline), String> {
        let mut out = String::new();
        let subset = Subset::resolve(args)?;
        let source = &subset.source;
        let zone = Cli::zone(args, &subset.source)?;
        let color = match args.format.as_deref() {
            // the squares carry the color
            Some("utf8") => Color::Plain,
            format => Color::detect(args.color.as_deref(), format == Some("html"))?,
        };
        let mut rows = Vec::new();
        for query in &subset.list {
            let schedule = Schedule::new(&query.expression, &zone).map_err(|e| match &query.prefix {
                Some(name) => format!("{name}: {}", e.message()),
                None => e.message().to_string(),
            })?;
            let utf8 = args.format.as_deref() == Some("utf8");
            let label = if utf8 { query.label.clone() } else { Self::fit(&query.label, color) };
            rows.push(Row { label, schedule, color: query.color });
        }

        let label_width = rows.iter().map(|r| r.label.chars().count()).max().unwrap_or(0) + 2;
        let width = match (&args.width, source.setting("x-width")) {
            (Some(text), _) => Some((text.clone(), "--width")),
            (None, Some((text, _))) => Some((text.to_string(), "@.x-width")),
            _ => None,
        };
        // a line of squares has to fit a phone
        let squares = args.format.as_deref() == Some("utf8");
        let width = width.or_else(|| squares.then(|| ("14".to_string(), "--width")));
        let columns = Self::columns(width, label_width)?;
        let window = Window::build(args, &zone, Window::interval(args, source)?, columns)?;
        let base = window.timeline;
        let timeline = &view.apply(base);
        let (clock, now) = (&window.clock, window.now);
        let from = if *view == View::default() { window.from } else { Window::instant(clock, timeline.start)? };
        let start = timeline.start;
        let end = start.checked_add(SignedDuration::from_secs(timeline.span)).map_err(|e| e.to_string())?;
        let cell = if squares { "square" } else { "column" };
        let _ = writeln!(out, "{} to {}  {}  {} per {cell}", Self::stamp(start), Self::stamp(end), zone, timeline.column_text());
        if squares {
            return Ok((out + &Self::squares(&rows, from, timeline)?, base));
        }
        let _ = writeln!(out, "{}{}", " ".repeat(label_width), Axis::line(&timeline));

        let limits = Limits::default();
        for (i, row) in rows.iter().enumerate() {
            let bits = row
                .schedule
                .range(from, Tick::Seconds(timeline.column), timeline.columns, &limits)
                .map_err(|e| format!("{}: {}", row.label, e.message()))?;
            let rgb = row.color.unwrap_or(Color::ROWS[i % Color::ROWS.len()]);
            let mut line = format!("{:<width$}", row.label, width = label_width);
            for column in 0..timeline.columns {
                line.push_str(&Glyph::draw(bits.get(column), rgb, color));
            }
            if color != Color::Plain {
                line.push_str(Color::RESET);
            }
            let _ = writeln!(out, "{line}");
        }

        match timeline.column_of(Window::datetime(clock, now)?) {
            Some(column) => {
                // plain output is often piped, where a character past ASCII can be misread
                let marker = if color == Color::Plain { '^' } else { '▲' };
                let _ = writeln!(out, "{}{marker} now", " ".repeat(label_width + column));
            }
            // the line stays, so the keys below do not move when now leaves the window
            None if keys => out.push('\n'),
            None => {}
        }
        if keys {
            let _ = writeln!(out, "h/l scroll  j/k zoom  t reset  q quit");
        }
        Ok((out, base))
    }

    /// a line of squares for each row, with its label after them
    fn squares(rows: &[Row], from: i64, timeline: &Timeline) -> Result<String, String> {
        let squares = Square::assign(&rows.iter().map(|r| r.color).collect::<Vec<_>>());
        let mut out = String::new();
        for (row, square) in rows.iter().zip(squares) {
            let bits = row
                .schedule
                .range(from, Tick::Seconds(timeline.column), timeline.columns, &Limits::default())
                .map_err(|e| format!("{}: {}", row.label, e.message()))?;
            let line: String = (0..timeline.columns).map(|i| Square::cell(&[bits.get(i)], &[square])).collect();
            let _ = writeln!(out, "{line}  {}", row.label);
        }
        Ok(out)
    }

    /// a long label is cut short and says so
    fn fit(label: &str, color: Color) -> String {
        if label.chars().count() <= LABEL_MAX {
            return label.to_string();
        }
        let more = if color == Color::Plain { "..." } else { "…" };
        label.chars().take(LABEL_MAX - more.chars().count()).chain(more.chars()).collect()
    }

    /// the number of columns: --width, else what is left of the terminal after the labels
    pub fn columns(width: Option<(String, &str)>, label_width: usize) -> Result<usize, String> {
        if let Some((text, source)) = &width {
            return Self::width_of(text).ok_or(format!("{source} \"{text}\" is not a number of columns, 1 to 100000"));
        }
        let terminal: usize = std::env::var("COLUMNS").ok().and_then(|c| c.parse().ok()).filter(|w| *w >= 20).unwrap_or(100);
        Ok(usize::max(terminal.saturating_sub(label_width), 8))
    }

    /// the number of columns a width setting or option says
    pub fn width_of(text: &str) -> Option<usize> {
        text.trim().parse::<usize>().ok().filter(|w| (1..=100_000).contains(w))
    }

    fn stamp(at: DateTime) -> String {
        format!("{}/{:02}/{:02} {:02}:{:02}", at.year(), at.month(), at.day(), at.hour(), at.minute())
    }
}
