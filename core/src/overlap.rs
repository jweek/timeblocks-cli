use crate::combine::Combine;
use crate::error::LimitError;
use crate::jsnum::{ceil_div, floor_div, modulo};
use crate::modular::Modular;
use crate::periodic::Periodic;
use crate::source::{Source, Src, INF};
use crate::stepbudget::StepBudget;

/// one way two repeats can line up: a start in each, this far apart
struct Alignment {
    base: i64,
    low: Option<i64>,
    high: Option<i64>,
}

/// Two repeats of fixed length at once. The starts of A and B are always a
/// multiple of g = gcd(every A, every B) apart, plus a fixed difference, so
/// whether they ever overlap, and when first, is worked out directly.
pub struct Overlap {
    pub never: bool,
    /// the pattern of overlaps repeats after this long
    step: i64,
    alignments: Vec<Alignment>,
    fallback: Option<Combine>,
    a: Periodic,
    b: Periodic,
}

impl Overlap {
    pub fn new(a: Periodic, b: Periodic, repeats: Vec<Src>) -> Overlap {
        let g = Modular::gcd(a.every, b.every);
        let pg = a.every / g;
        let qg = b.every / g;
        let step = a.every * qg;
        let gap = b.origin - a.origin;
        // starts differ by delta, which must fall where the two spans touch
        let lowest = -(b.lasts - 1);
        let first = lowest + modulo(modulo(gap, g) - lowest, g);
        let count = if first > a.lasts - 1 { 0 } else { floor_div(a.lasts - 1 - first, g) + 1 };
        let mut o = Overlap { never: count == 0, step, alignments: Vec::new(), fallback: None, a, b };
        if o.never {
            return o;
        }
        if step > Modular::SAFE || count > 256 {
            // too big to solve exactly, or the overlaps are so dense that hopping finds one at once
            o.fallback = Some(Combine::new(true, repeats));
            return o;
        }
        let inv = Modular::inverse(qg, pg);
        for n in 0..count {
            let delta = first + n * g;
            let r = (delta - gap) / g;
            // j * qg - i * pg = r, solved for the smallest j >= 0
            let j0 = if pg == 1 { 0 } else { Modular::mul_mod(modulo(r, pg), inv, pg) };
            let i0 = (j0 * qg - r) / pg;
            // the k-th pair is i = i0 + s * qg, j = j0 + s * pg
            let mut low: Option<i64> = None;
            let mut high: Option<i64> = None;
            let raise = |low: &mut Option<i64>, v: i64| *low = Some(low.map_or(v, |l| l.max(v)));
            let lower = |high: &mut Option<i64>, v: i64| *high = Some(high.map_or(v, |h| h.min(v)));
            if let Some(f) = a.first {
                raise(&mut low, ceil_div(f - i0, qg));
            }
            if let Some(l) = a.last {
                lower(&mut high, floor_div(l - i0, qg));
            }
            if let Some(f) = b.first {
                raise(&mut low, ceil_div(f - j0, pg));
            }
            if let Some(l) = b.last {
                lower(&mut high, floor_div(l - j0, pg));
            }
            let ok = match (low, high) {
                (Some(l), Some(h)) => l <= h,
                _ => true,
            };
            if ok {
                o.alignments.push(Alignment {
                    base: a.origin + i0 * a.every + delta.max(0),
                    low,
                    high,
                });
            }
        }
        if o.alignments.is_empty() {
            o.never = true;
        }
        o
    }

    /// the end of the occurrence of p that holds t, or t if none does
    fn end_of(p: &Periodic, t: i64) -> i64 {
        let k = floor_div(t - p.origin, p.every);
        if p.first.map_or(false, |f| k < f) || p.last.map_or(false, |l| k > l) {
            return t;
        }
        let end = p.origin + k * p.every + p.lasts;
        if end > t { end } else { t }
    }
}

impl Source for Overlap {
    fn next(&self, t: i64, want: bool, limit: i64, budget: &StepBudget) -> Result<i64, LimitError> {
        if let Some(fallback) = &self.fallback {
            return fallback.next(t, want, limit, budget);
        }
        if self.never {
            return Ok(if want { INF } else { t });
        }
        let end_a = Self::end_of(&self.a, t);
        let end_b = Self::end_of(&self.b, t);
        if end_a > t && end_b > t {
            // both are on now
            if !want {
                return Ok(end_a.min(end_b));
            }
            return Ok(t);
        }
        if !want {
            return Ok(t);
        }
        let mut best = INF;
        for al in &self.alignments {
            let mut s = ceil_div(t - al.base, self.step);
            if let Some(l) = al.low {
                s = s.max(l);
            }
            if al.high.map_or(true, |h| s <= h) {
                best = best.min(al.base + s * self.step);
            }
        }
        Ok(best)
    }
}
