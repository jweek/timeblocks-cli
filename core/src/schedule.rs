use crate::bits::Bits;
use crate::compiler::Compiler;
use crate::error::{Error, ParseError, Pos};
use crate::evaluator::Evaluator;
use crate::explain::Explain;
use crate::jsnum::floor_div;
use crate::limits::Limits;
use crate::node::Node;
use crate::parser::Parser;
use crate::pointsearch::PointSearch;
use crate::span::Span;
use crate::spans::Spans;
use crate::source::Src;
use crate::tick::{Tick, MAX_WITHIN};
use crate::describer::Describer;
use crate::tokenizer::Tokenizer;
use crate::validator::TokenValidator;
use crate::zone::{WallClock, Zone};
use std::cell::RefCell;

/// A parsed schedule. It never changes. To use another schedule, make another Schedule.
///
/// Instants are milliseconds since 1970-01-01T00:00:00Z, floored to whole seconds.
pub struct Schedule {
    text: String,
    /// the text the spans of the tree point into: upper case, as it was read
    read: String,
    zone: Zone,
    tree: Node,
    compiled: RefCell<Option<Src>>,
}

impl Schedule {
    /// parses a schedule read on the wall clock of the zone
    pub fn new(text: &str, zone_name: &str) -> Result<Schedule, Error> {
        let zone = Zone::of(zone_name)?;
        let read = text.to_uppercase();
        let tokens = Tokenizer::tokenize(&read)
            .map_err(|m| ParseError::from_message(m, Pos { row: 1, col_start: 1, col_end: 1 }))?;
        // a problem with no position of its own points at the last token, or at the start
        let fallback = tokens.last().map(|t| t.pos).unwrap_or(Pos { row: 1, col_start: 1, col_end: 1 });
        if let Some(message) = TokenValidator::validate(&tokens) {
            return Err(ParseError::from_message(message, fallback).into());
        }
        let tree = Parser::get_tree(&tokens).map_err(|m| ParseError::from_message(m, fallback))?;
        // the text of blocks is quoted as written, when upper casing did not move the columns
        let kept = if text.chars().count() == read.chars().count() { text.to_string() } else { read.clone() };
        Ok(Schedule { text: kept, read, zone, tree, compiled: RefCell::new(None) })
    }

    /// the schedule that is on exactly when this one is off: the same tree under NOT
    pub fn not(&self) -> Schedule {
        Schedule {
            text: self.text.clone(),
            read: self.read.clone(),
            zone: self.zone.clone(),
            tree: Node::Not(Box::new(self.tree.clone())),
            compiled: RefCell::new(None),
        }
    }

    /// the spans, or stretches of consecutive seconds the schedule is on, in [from_ms, to_ms), nearest
    /// first, at most `max_spans` of them. See [`Span`]
    pub fn spans(&self, from_ms: i64, to_ms: i64, max_spans: usize, limits: &Limits) -> Result<Vec<Span>, Error> {
        Spans::forward(self, from_ms, to_ms, max_spans, limits)
    }

    /// as `spans`, but the nearest `max_spans` spans to `to_ms`, going back, returned in time order
    pub fn spans_back(&self, from_ms: i64, to_ms: i64, max_spans: usize, limits: &Limits) -> Result<Vec<Span>, Error> {
        Spans::backward(self, from_ms, to_ms, max_spans, limits)
    }

    /// the zone the schedule is read in
    pub fn zone(&self) -> &Zone {
        &self.zone
    }

    /// the schedule text as it was given
    pub fn text(&self) -> &str {
        &self.text
    }

    /// the text of the schedule in upper case, as it was read
    pub fn read_text(&self) -> &str {
        &self.read
    }

    fn source(&self) -> Result<Src, Error> {
        if let Some(src) = self.compiled.borrow().as_ref() {
            return Ok(src.clone());
        }
        let src = Compiler::compile(&self.tree)?;
        *self.compiled.borrow_mut() = Some(src.clone());
        Ok(src)
    }

    pub(crate) fn range_bits(
        &self,
        start_ms: i64,
        interval: i64,
        count: usize,
        max_steps: Option<u64>,
        max_ticks: Option<u64>,
    ) -> Result<Bits, Error> {
        let start = floor_div(start_ms, 1000) * 1000;
        crate::tick::TickStep::of(interval)?;
        if count < 1 {
            return Err(Error::Argument("tickCount must be a whole number, 1 or more".into()));
        }
        if let Some(max) = max_ticks {
            if count as u64 > max {
                return Err(Error::Limit(crate::error::LimitError {
                    message: format!("A query may have at most {} ticks, and this one has {}.", max, count),
                    limit: max,
                }));
            }
        }
        let root = self.source()?;
        Evaluator::range(&root, &self.zone, start, interval, count, max_steps)
    }

    /// which of `count` ticks, each `tick` long from `start_ms` on, the schedule is on in.
    /// A tick is on if the schedule is on at any moment of it
    pub fn range(&self, start_ms: i64, tick: Tick, count: usize, limits: &Limits) -> Result<Bits, Error> {
        self.range_bits(start_ms, tick.interval(), count, limits.max_steps, limits.max_ticks)
    }

    /// true if the schedule is on at the instant. An instant is on when the second of its wall clock in the zone matches
    pub fn is_active(&self, instant_ms: i64) -> Result<bool, Error> {
        Ok(self.range_bits(instant_ms, 1, 1, Limits::default().max_steps, Limits::default().max_ticks)?.get(0))
    }

    fn check_within(within: Option<i64>) -> Result<i64, Error> {
        match within {
            None => Ok(MAX_WITHIN),
            Some(w) if w >= 1 => Ok(w),
            Some(_) => Err(Error::Argument("within must be a whole number of seconds, 1 or more".into())),
        }
    }

    /// the earliest instant after `after_ms` at which the schedule is on, no later than `within`
    /// seconds after it. `within` defaults to five years. None if the schedule is never on in the window
    pub fn next(&self, after_ms: i64, within: Option<i64>, limits: &Limits) -> Result<Option<i64>, Error> {
        let from = floor_div(after_ms, 1000);
        let within = Self::check_within(within)?;
        let found = PointSearch::search(self, from + 1, from.saturating_add(within), true, limits.max_steps)?;
        Ok(found.map(|s| s * 1000))
    }

    /// the latest instant before `before_ms` at which the schedule is on, no earlier than `within`
    /// seconds before it. `within` defaults to five years. None if the schedule is never on in the window
    pub fn prev(&self, before_ms: i64, within: Option<i64>, limits: &Limits) -> Result<Option<i64>, Error> {
        let from = floor_div(before_ms, 1000);
        let within = Self::check_within(within)?;
        let found = PointSearch::search(self, from.saturating_sub(within), from - 1, false, limits.max_steps)?;
        Ok(found.map(|s| s * 1000))
    }

    /// the year, month, day, hour, minute, second and weekday an instant has in the zone
    pub fn wall_clock(&self, instant_ms: i64) -> WallClock {
        self.zone.wall_clock(floor_div(instant_ms, 1000) * 1000)
    }

    /// the instant a wall clock shows in the zone. a time the clocks skipped is moved forward by the
    /// length of the skip. a time that happens twice gives the earlier instant
    pub fn to_instant(
        &self,
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
    ) -> Result<i64, Error> {
        self.zone.to_instant(year, month, day, hour, minute, second)
    }

    /// a short English description, such as `Mon–Fri 9–17 except 12–13`
    pub fn describe(&self) -> String {
        Describer::describe(&self.text)
    }

    /// the expression with every operation in parentheses in the order it is applied, blocks as written
    pub fn explain(&self) -> String {
        Explain::of(&self.tree, &self.text)
    }
}
