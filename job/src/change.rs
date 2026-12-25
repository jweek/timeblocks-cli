//! One change of the clocks of a zone.

use timeblocks_core::Zone;

const DAY: i64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// the first instant with the new offset, in milliseconds
    pub at: i64,
    /// the offset before, in milliseconds
    pub before: i64,
    /// how far the clocks go forward, in milliseconds: below 0 when they fall back
    pub by: i64,
}

impl Change {
    /// the end of the hour, or whatever the change is, that follows it: repeated, or making up for the skipped one
    pub fn over(&self) -> i64 {
        self.at + self.by.abs()
    }

    /// the changes that have `from` to `to` anywhere from their instant until they are over
    pub fn touching(zone: &Zone, from: i64, to: i64) -> Vec<Change> {
        let mut found = Vec::new();
        // no change is as long as a day, and no zone changes twice in one
        let mut low = from.div_euclid(1000) - DAY;
        let last = to.div_euclid(1000);
        let mut old = zone.offset_at(low);
        while low < last {
            let high = last.min(low + DAY);
            let new = zone.offset_at(high);
            if new != old {
                let (mut a, mut b) = (low, high);
                while b - a > 1 {
                    let middle = a + (b - a) / 2;
                    if zone.offset_at(middle) == old {
                        a = middle;
                    } else {
                        b = middle;
                    }
                }
                let change = Change { at: b * 1000, before: old * 1000, by: (new - old) * 1000 };
                if change.at <= to && change.over() >= from {
                    found.push(change);
                }
            }
            (low, old) = (high, new);
        }
        found
    }
}
