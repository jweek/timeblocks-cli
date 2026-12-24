use crate::jsnum::{floor_div, modulo};
use crate::modular::Modular;
use crate::source::Src;
use crate::tick::DAY_SECONDS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub start: i64,
    pub length: i64,
}

/// A set of moments that repeats exactly: on during the windows of every period,
/// counted from the epoch. Windows are sorted, apart and inside one period
#[derive(Clone, Debug)]
pub struct Pattern {
    pub period: i64,
    pub windows: Vec<Window>,
}

impl Pattern {
    pub const MAX_WINDOWS: usize = 100_000;

    pub fn new(period: i64, windows: Vec<Window>) -> Pattern {
        Pattern { period, windows }
    }

    /// sorts, splits at the end of the period and joins windows that touch
    pub fn make(period: i64, raw: Vec<Window>) -> Pattern {
        let mut parts: Vec<Window> = Vec::new();
        for Window { start, length } in raw {
            if start + length > period {
                parts.push(Window { start, length: period - start });
                parts.push(Window { start: 0, length: start + length - period });
            } else {
                parts.push(Window { start, length });
            }
        }
        parts.sort_by_key(|w| w.start);
        let mut windows: Vec<Window> = Vec::new();
        for part in parts {
            if let Some(last) = windows.last_mut() {
                if part.start <= last.start + last.length {
                    last.length = last.length.max(part.start + part.length - last.start);
                    continue;
                }
            }
            windows.push(part);
        }
        Pattern { period, windows }
    }

    /// the pattern a source repeats as, if it has one
    pub fn of(source: &Src) -> Option<Pattern> {
        match source {
            Src::Repeat(r) => r.pattern(),
            Src::Repeating(r) => Some(r.pattern.clone()),
            Src::TimeOfDay(t) => {
                let mut raw: Vec<Window> = Vec::new();
                for (i, v) in t.values.iter().enumerate() {
                    if *v == 0 {
                        continue;
                    }
                    let at = i as i64 * t.step;
                    if let Some(last) = raw.last_mut() {
                        if last.start + last.length == at {
                            last.length += t.step;
                            continue;
                        }
                    }
                    raw.push(Window { start: at, length: t.step });
                }
                Some(Pattern::make(DAY_SECONDS, raw))
            }
            Src::Not(child) => Pattern::of(child).map(|p| p.complement()),
            _ => None,
        }
    }

    /// on at every moment
    pub fn is_full(&self) -> bool {
        self.windows.len() == 1 && self.windows[0].length >= self.period
    }

    /// the moments this pattern is off
    pub fn complement(&self) -> Pattern {
        let mut windows = Vec::new();
        let mut at = 0;
        for w in &self.windows {
            if w.start > at {
                windows.push(Window { start: at, length: w.start - at });
            }
            at = w.start + w.length;
        }
        if at < self.period {
            windows.push(Window { start: at, length: self.period - at });
        }
        Pattern { period: self.period, windows }
    }

    /// where windows repeating from s1 every p1 for l1 meet windows repeating from
    /// s2 every p2 for l2: one window per way they can line up, inside one period
    /// of length lcm. None if there are too many to list
    #[allow(clippy::too_many_arguments)]
    pub fn align(s1: i64, p1: i64, l1: i64, s2: i64, p2: i64, l2: i64, lcm: i64, cap: i64) -> Option<Vec<Window>> {
        let g = Modular::gcd(p1, p2);
        let pg = p1 / g;
        let qg = p2 / g;
        let gap = s2 - s1;
        let lowest = -(l2 - 1);
        let first = lowest + modulo(modulo(gap, g) - lowest, g);
        if first > l1 - 1 {
            return Some(Vec::new());
        }
        let count = floor_div(l1 - 1 - first, g) + 1;
        if count > cap {
            return None;
        }
        let inv = Modular::inverse(qg, pg);
        let mut out = Vec::with_capacity(count as usize);
        for n in 0..count {
            let delta = first + n * g;
            let r = (delta - gap) / g;
            // j * qg - i * pg = r, solved for the smallest j >= 0
            let j0 = if pg == 1 { 0 } else { Modular::mul_mod(modulo(r, pg), inv, pg) };
            let i0 = (j0 * qg - r) / pg;
            out.push(Window {
                start: modulo(s1 + i0 * p1 + delta.max(0), lcm),
                length: l1.min(delta + l2) - delta.max(0),
            });
        }
        Some(out)
    }

    fn lcm_of(&self, other: &Pattern) -> i128 {
        (self.period / Modular::gcd(self.period, other.period)) as i128 * other.period as i128
    }

    /// the moments both patterns are on, or None if that is too big to work out
    pub fn intersect(&self, other: &Pattern) -> Option<Pattern> {
        if self.windows.is_empty() || other.windows.is_empty() {
            return Some(Pattern::new(self.period, Vec::new()));
        }
        if self.is_full() {
            return Some(other.clone());
        }
        if other.is_full() {
            return Some(self.clone());
        }
        let lcm = self.lcm_of(other);
        if lcm > Modular::SAFE as i128 || self.windows.len() * other.windows.len() > 400_000 {
            return None;
        }
        let lcm = lcm as i64;
        let mut raw: Vec<Window> = Vec::new();
        for x in &self.windows {
            for y in &other.windows {
                let found = Pattern::align(
                    x.start, self.period, x.length, y.start, other.period, y.length, lcm,
                    Pattern::MAX_WINDOWS as i64,
                )?;
                raw.extend(found);
                if raw.len() > Pattern::MAX_WINDOWS {
                    return None;
                }
            }
        }
        Some(Pattern::make(lcm, raw))
    }

    /// the moments either pattern is on, or None if that is too big to list
    pub fn union(&self, other: &Pattern) -> Option<Pattern> {
        let lcm = self.lcm_of(other);
        if lcm > Modular::SAFE as i128 {
            return None;
        }
        let lcm = lcm as i64;
        let copies = lcm / self.period;
        let others = lcm / other.period;
        if self.windows.len() as i128 * copies as i128 + other.windows.len() as i128 * others as i128
            > Pattern::MAX_WINDOWS as i128
        {
            return None;
        }
        let mut raw = Vec::new();
        for c in 0..copies {
            for w in &self.windows {
                raw.push(Window { start: w.start + c * self.period, length: w.length });
            }
        }
        for c in 0..others {
            for w in &other.windows {
                raw.push(Window { start: w.start + c * other.period, length: w.length });
            }
        }
        Some(Pattern::make(lcm, raw))
    }
}
