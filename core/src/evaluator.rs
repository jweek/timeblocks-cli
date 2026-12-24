use crate::bits::Bits;
use crate::error::Error;
use crate::source::{Source, Src};
use crate::stepbudget::StepBudget;
use crate::tick::TickStep;
use crate::zone::Zone;

/// any and all are only meaningful for ticks that are not unsure
struct Layer {
    any: Vec<u32>,
    all: Vec<u32>,
    unsure: Vec<u32>,
}

/// Evaluates a compiled schedule over a range of ticks
pub struct Evaluator<'a> {
    count: usize,
    starts: Vec<i64>,
    ends: Vec<i64>,
    budget: StepBudget,
    zone: &'a Zone,
}

impl<'a> Evaluator<'a> {
    /// the ticks of a range that the schedule is on in. `interval` is the seconds of a tick, with a
    /// month or a year counted from the calendar, as TickStep does
    pub fn range(
        root: &Src,
        zone: &'a Zone,
        start_ms: i64,
        interval: i64,
        count: usize,
        max_steps: Option<u64>,
    ) -> Result<Bits, Error> {
        let mut ev = Evaluator {
            count,
            starts: Vec::with_capacity(count),
            ends: Vec::with_capacity(count),
            budget: StepBudget::new(max_steps),
            zone,
        };
        ev.find_ticks(start_ms, interval)?;
        let layer = ev.layer(root)?;
        let mut bits = Bits::new(count);
        for i in 0..count {
            let word = i >> 5;
            let mask = 1u32 << (i & 31);
            let active = if layer.unsure[word] & mask != 0 {
                root.next(ev.starts[i], true, ev.ends[i], &ev.budget)? < ev.ends[i]
            } else {
                layer.any[word] & mask != 0
            };
            if active {
                bits.set(i);
            }
        }
        Ok(bits)
    }

    /// the wall clock start and end of every tick
    fn find_ticks(&mut self, start_ms: i64, interval: i64) -> Result<(), Error> {
        let step = TickStep::of(interval)?;
        // tick 0 starts at the wall clock of the start. a month or a year varies in length,
        // so those step the calendar. anything else is the same number of seconds each time
        let mut start = self.zone.wall_seconds(start_ms);
        for _ in 0..self.count {
            let following = step.add_to(start);
            self.starts.push(start);
            self.ends.push(following);
            start = following;
        }
        Ok(())
    }

    fn layer(&self, source: &Src) -> Result<Layer, Error> {
        let words = self.count.div_ceil(32);
        match source {
            Src::Not(child) => {
                let child = self.layer(child)?;
                let mut layer = Layer { any: vec![0; words], all: vec![0; words], unsure: Vec::new() };
                for w in 0..words {
                    layer.any[w] = !child.all[w];
                    layer.all[w] = !child.any[w];
                }
                layer.unsure = child.unsure;
                Ok(layer)
            }
            Src::Combine(combine) => {
                let mut layers = Vec::with_capacity(combine.children.len());
                for c in &combine.children {
                    layers.push(self.layer(c)?);
                }
                let mut iter = layers.into_iter();
                let mut first = iter.next().expect("a combination has children");
                for other in iter {
                    for w in 0..words {
                        // two parts that each cover some of a tick may or may not meet
                        let partial = first.any[w] & !first.all[w] & other.any[w] & !other.all[w];
                        let mut unsure = first.unsure[w] | other.unsure[w] | partial;
                        // one side can settle it: off for an AND, on throughout for an OR
                        unsure &= if combine.is_and {
                            !(!first.any[w] & !first.unsure[w]) & !(!other.any[w] & !other.unsure[w])
                        } else {
                            !(first.all[w] & !first.unsure[w]) & !(other.all[w] & !other.unsure[w])
                        };
                        if combine.is_and {
                            first.any[w] &= other.any[w];
                            first.all[w] &= other.all[w];
                        } else {
                            first.any[w] |= other.any[w];
                            first.all[w] |= other.all[w];
                        }
                        first.unsure[w] = unsure;
                    }
                }
                Ok(first)
            }
            _ => {
                let mut layer = Layer { any: vec![0; words], all: vec![0; words], unsure: vec![0; words] };
                self.fill_from_source(source, &mut layer)?;
                Ok(layer)
            }
        }
    }

    /// Sets which ticks a single source is on in, at some moment (any) and the
    /// whole way through (all). A source that stays on, or off, for many ticks in
    /// a row is asked once for the whole stretch, not once per tick
    fn fill_from_source(&self, source: &Src, layer: &mut Layer) -> Result<(), Error> {
        let last = self.ends[self.count - 1];
        let set_ticks = |bits: &mut Vec<u32>, from: usize, to: usize| {
            for i in from..to {
                bits[i >> 5] |= 1u32 << (i & 31);
            }
        };
        // the first tick that ends after the moment, from tick i on
        let skip_to = |mut i: usize, moment: i64| {
            while i < self.count && self.ends[i] <= moment {
                i += 1;
            }
            i
        };
        let mut i = 0;
        while i < self.count {
            let start = self.starts[i];
            let on_at = source.next(start, true, last, &self.budget)?;
            let off_at = source.next(start, false, last, &self.budget)?;
            if on_at == start {
                // on now: every tick that ends before it goes off is on all the way through
                let next = skip_to(i, off_at);
                if next > i {
                    set_ticks(&mut layer.any, i, next);
                    set_ticks(&mut layer.all, i, next);
                    i = next;
                } else {
                    i += 1;
                    set_ticks(&mut layer.any, i - 1, i); // it goes off inside this tick
                }
            } else {
                // off now: every tick that ends before it comes on is off all the way through
                let next = skip_to(i, on_at);
                if next > i {
                    i = next;
                } else {
                    i += 1;
                    set_ticks(&mut layer.any, i - 1, i); // it comes on inside this tick
                }
            }
        }
        Ok(())
    }
}
