use crate::blockbits::BlockBits;
use crate::civil::Civil;
use crate::combine::Combine;
use crate::days::{DayTest, Days};
use crate::error::Error;
use crate::jsnum::{number, trim};
use crate::node::{BlockData, Node, Op};
use crate::overlap::Overlap;
use crate::pattern::Pattern;
use crate::repeat::Repeat;
use crate::repeating::Repeating;
use crate::source::Src;
use crate::tick::DAY_SECONDS;
use crate::timeofday::TimeOfDay;
use crate::token::{Token, TokenData, TokenType};
use std::rc::Rc;

/// Builds the sources from a tree.
pub struct Compiler;

fn index_of(list: &[Src], target: &Src) -> Option<usize> {
    list.iter().position(|s| s.same(target))
}

impl Compiler {
    pub fn time_of_day(step: i64, test: impl Fn(i64) -> bool) -> Src {
        let n = (DAY_SECONDS / step) as usize;
        let values: Vec<u8> = (0..n).map(|i| if test(i as i64 * step) { 1 } else { 0 }).collect();
        Src::TimeOfDay(Rc::new(TimeOfDay::new(values, step)))
    }

    fn days(test: DayTest) -> Src {
        Src::Days(Rc::new(Days::new(test)))
    }

    pub fn invert(source: &Src) -> Src {
        match source {
            Src::Constant(v) => Src::Constant(!v),
            Src::Days(d) => {
                let inner = d.predicate();
                Compiler::days(Rc::new(move |day: &Civil| !inner(day)))
            }
            Src::TimeOfDay(t) => {
                let values = t.values.iter().map(|v| 1 - v).collect();
                Src::TimeOfDay(Rc::new(TimeOfDay::new(values, t.step)))
            }
            other => Src::Not(Rc::new(other.clone())),
        }
    }

    fn on(t: &TimeOfDay, second: i64) -> bool {
        t.values[(second / t.step) as usize] == 1
    }

    /// joins sources, merging those that are all about days or all about times
    pub fn combine(is_and: bool, sources: Vec<Src>) -> Src {
        let mut flat: Vec<Src> = Vec::new();
        for source in sources {
            match &source {
                Src::Combine(c) if c.is_and == is_and => flat.extend(c.children.iter().cloned()),
                Src::Constant(v) => {
                    // ALL in an AND and NONE in an OR change nothing, the others decide it
                    if *v != is_and {
                        return source;
                    }
                }
                _ => flat.push(source),
            }
        }
        // blocks of times of day are one table, so they are joined before anything else
        let early: Vec<Rc<TimeOfDay>> = flat
            .iter()
            .filter_map(|s| if let Src::TimeOfDay(t) = s { Some(t.clone()) } else { None })
            .collect();
        if early.len() > 1 {
            let step = early.iter().map(|t| t.step).min().unwrap();
            let merged = Compiler::time_of_day(step, |second| {
                if is_and {
                    early.iter().all(|t| Compiler::on(t, second))
                } else {
                    early.iter().any(|t| Compiler::on(t, second))
                }
            });
            for t in &early {
                let target = Src::TimeOfDay(t.clone());
                if let Some(i) = index_of(&flat, &target) {
                    flat.remove(i);
                }
            }
            flat.push(merged);
        }
        if !is_and {
            // repeating parts, any of which will do, are worked out together
            let mut combined: Option<Pattern> = None;
            let mut used: Vec<Src> = Vec::new();
            for source in &flat {
                let pattern = match Pattern::of(source) {
                    Some(p) => p,
                    None => continue,
                };
                let joined = match &combined {
                    Some(c) => c.union(&pattern),
                    None => Some(pattern),
                };
                if let Some(j) = joined {
                    combined = Some(j);
                    used.push(source.clone());
                }
            }
            if let Some(combined) = combined {
                if used.len() >= 2 {
                    for source in &used {
                        if let Some(i) = index_of(&flat, source) {
                            flat.remove(i);
                        }
                    }
                    if combined.is_full() {
                        return Src::Constant(true);
                    }
                    flat.push(Src::Repeating(Rc::new(Repeating::new(combined))));
                }
            }
        }
        if is_and {
            // repeating parts that are all required are worked out together
            let mut combined: Option<Pattern> = None;
            let mut used: Vec<Src> = Vec::new();
            for source in &flat {
                let pattern = match Pattern::of(source) {
                    Some(p) => p,
                    None => continue,
                };
                let joined = match &combined {
                    Some(c) => c.intersect(&pattern),
                    None => Some(pattern),
                };
                if let Some(j) = joined {
                    combined = Some(j);
                    used.push(source.clone());
                }
            }
            if let Some(combined) = combined {
                if used.len() >= 2 {
                    for source in &used {
                        if let Some(i) = index_of(&flat, source) {
                            flat.remove(i);
                        }
                    }
                    if combined.windows.is_empty() {
                        return Src::Constant(false);
                    }
                    if !combined.is_full() {
                        flat.push(Src::Repeating(Rc::new(Repeating::new(combined))));
                    }
                }
            }
            // a repeating part with a group of alternatives: A AND (B OR C) is (A AND B) OR (A AND C).
            // the parts that never meet A then drop out, instead of being searched for
            let group = flat.iter().find_map(|s| match s {
                Src::Combine(c) if !c.is_and => Some(c.clone()),
                _ => None,
            });
            let base = flat
                .iter()
                .find(|s| matches!(s, Src::Repeating(_)))
                .cloned()
                .or_else(|| if used.len() == 1 { Some(used[0].clone()) } else { None });
            if let (Some(group), Some(base)) = (group, base) {
                if group.children.iter().any(|c| Pattern::of(c).is_some()) {
                    let group_src = Src::Combine(group.clone());
                    if let Some(i) = index_of(&flat, &group_src) {
                        flat.remove(i);
                    }
                    if let Some(i) = index_of(&flat, &base) {
                        flat.remove(i);
                    }
                    let alternatives: Vec<Src> = group
                        .children
                        .iter()
                        .map(|c| Compiler::combine(true, vec![base.clone(), c.clone()]))
                        .collect();
                    let mut all = flat;
                    all.push(Compiler::combine(false, alternatives));
                    return Compiler::combine(true, all);
                }
            }
            let repeats: Vec<Rc<Repeat>> = flat
                .iter()
                .filter_map(|s| match s {
                    Src::Repeat(r) if r.periodic().is_some() => Some(r.clone()),
                    _ => None,
                })
                .collect();
            if repeats.len() >= 2 {
                let (first, second) = (repeats[0].clone(), repeats[1].clone());
                let overlap = Overlap::new(
                    first.periodic().unwrap(),
                    second.periodic().unwrap(),
                    vec![Src::Repeat(first.clone()), Src::Repeat(second.clone())],
                );
                if overlap.never {
                    return Src::Constant(false);
                }
                if let Some(i) = index_of(&flat, &Src::Repeat(second)) {
                    flat.remove(i);
                }
                if let Some(i) = index_of(&flat, &Src::Repeat(first)) {
                    flat[i] = Src::Overlap(Rc::new(overlap));
                }
            }
        }
        let days: Vec<Rc<Days>> = flat
            .iter()
            .filter_map(|s| if let Src::Days(d) = s { Some(d.clone()) } else { None })
            .collect();
        let times: Vec<Rc<TimeOfDay>> = flat
            .iter()
            .filter_map(|s| if let Src::TimeOfDay(t) = s { Some(t.clone()) } else { None })
            .collect();
        let mut rest: Vec<Src> = flat
            .iter()
            .filter(|s| !matches!(s, Src::Days(_) | Src::TimeOfDay(_)))
            .cloned()
            .collect();
        if !days.is_empty() {
            if days.len() == 1 {
                rest.push(Src::Days(days[0].clone()));
            } else {
                let tests: Vec<DayTest> = days.iter().map(|d| d.predicate()).collect();
                rest.push(Compiler::days(Rc::new(move |day: &Civil| {
                    if is_and {
                        tests.iter().all(|t| t(day))
                    } else {
                        tests.iter().any(|t| t(day))
                    }
                })));
            }
        }
        if times.len() == 1 {
            rest.push(Src::TimeOfDay(times[0].clone()));
        } else if !times.is_empty() {
            let step = times.iter().map(|t| t.step).min().unwrap();
            rest.push(Compiler::time_of_day(step, |second| {
                if is_and {
                    times.iter().all(|t| Compiler::on(t, second))
                } else {
                    times.iter().any(|t| Compiler::on(t, second))
                }
            }));
        }
        if rest.is_empty() {
            return Src::Constant(is_and);
        }
        if rest.len() == 1 {
            rest.pop().unwrap()
        } else {
            Src::Combine(Rc::new(Combine::new(is_and, rest)))
        }
    }

    fn arg_number(arg: &Token) -> (f64, f64) {
        match &arg.data {
            TokenData::Range { lhs, rhs } => (number(trim(lhs)), number(trim(rhs))),
            TokenData::Arg(v) => {
                let n = number(v);
                (n, n)
            }
            _ => (f64::NAN, f64::NAN),
        }
    }

    pub fn compile_block(ty: TokenType, data: &BlockData) -> Result<Src, Error> {
        match (ty, data) {
            (TokenType::BlockAll, _) => Ok(Src::Constant(true)),
            (TokenType::BlockNone, _) => Ok(Src::Constant(false)),
            (TokenType::BlockR, BlockData::R(args)) => {
                let repeat = Repeat::new(args);
                Ok(if repeat.is_always() { Src::Constant(true) } else { Src::Repeat(Rc::new(repeat)) })
            }
            (TokenType::BlockY, BlockData::Args(args)) => {
                let ranges: Vec<(f64, f64)> = args.iter().map(Compiler::arg_number).collect();
                Ok(Compiler::days(Rc::new(move |day: &Civil| {
                    let year = day.year as f64;
                    // a range that runs backwards wraps around
                    ranges.iter().any(|&(from, to)| {
                        if from <= to { year >= from && year <= to } else { year >= from || year <= to }
                    })
                })))
            }
            (_, BlockData::Args(args)) => {
                let bits = BlockBits::get_block(ty, args)?;
                match ty {
                    TokenType::BlockM => {
                        Ok(Compiler::days(Rc::new(move |day: &Civil| bits[day.month0 as usize])))
                    }
                    TokenType::BlockDm => {
                        Ok(Compiler::days(Rc::new(move |day: &Civil| bits[(day.date - 1) as usize])))
                    }
                    // 1 is the last day of the month
                    TokenType::BlockRdm => Ok(Compiler::days(Rc::new(move |day: &Civil| {
                        bits[(day.days_in_month - day.date) as usize]
                    }))),
                    // bit 0 is Monday. dow counts from Sunday
                    TokenType::BlockDw => {
                        Ok(Compiler::days(Rc::new(move |day: &Civil| bits[((day.dow + 6) % 7) as usize])))
                    }
                    TokenType::BlockH => Ok(Compiler::time_of_day(3600, |second| bits[(second / 3600) as usize])),
                    TokenType::BlockN => {
                        Ok(Compiler::time_of_day(60, |second| bits[((second / 60) % 60) as usize]))
                    }
                    TokenType::BlockS => Ok(Compiler::time_of_day(1, |second| bits[(second % 60) as usize])),
                    _ => Err(Error::Argument(format!("Unknown block type: {:?}", ty))),
                }
            }
            _ => Err(Error::Argument(format!("Unknown block type: {:?}", ty))),
        }
    }

    /// the whole tree as one source
    pub fn compile(node: &Node) -> Result<Src, Error> {
        match node {
            Node::Block { ty, data, .. } => Compiler::compile_block(*ty, data),
            Node::Not(expr) => Ok(Compiler::invert(&Compiler::compile(expr)?)),
            Node::Converted(inner, _) => Compiler::compile(inner),
            Node::Op(l, op, r) => {
                let left = Compiler::compile(l)?;
                let right = Compiler::compile(r)?;
                Ok(match op {
                    Op::Add | Op::Or => Compiler::combine(false, vec![left, right]),
                    Op::And => Compiler::combine(true, vec![left, right]),
                    Op::Subtract => Compiler::combine(true, vec![left, Compiler::invert(&right)]),
                })
            }
        }
    }
}
