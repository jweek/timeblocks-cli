use crate::describedates::{DescribeDateEntry, DescribeDates};
use crate::describespan::DescribeSpan;
use std::collections::BTreeSet;

/// One part of a conjunction: numbers that are written as runs, or ready-made items.
#[derive(Clone)]
pub struct DescribeGroup {
    pub values: Option<Vec<i64>>,
    pub items: Vec<String>,
    /// the times of day the items are, when they are times
    pub spans: Option<Vec<DescribeSpan>>,
    /// the dates the items are, when they are dates
    pub dates: Option<Vec<DescribeDateEntry>>,
}

impl DescribeGroup {
    pub fn of_values(values: Vec<i64>) -> DescribeGroup {
        DescribeGroup { values: Some(values), items: Vec::new(), spans: None, dates: None }
    }

    pub fn of_items(items: Vec<String>) -> DescribeGroup {
        DescribeGroup { values: None, items, spans: None, dates: None }
    }

    /// times of day, with those that touch joined
    pub fn of_spans(spans: &[DescribeSpan]) -> DescribeGroup {
        let joined = DescribeSpan::join(spans);
        DescribeGroup { values: None, items: joined.iter().map(DescribeSpan::text).collect(), spans: Some(joined), dates: None }
    }

    /// dates, with the days of one month that touch joined
    pub fn of_dates(entries: &[DescribeDateEntry], sort: bool) -> DescribeGroup {
        let joined = DescribeDates::join(entries, sort);
        DescribeGroup { values: None, items: joined.iter().map(|e| e.text().to_string()).collect(), spans: None, dates: Some(joined) }
    }

    /// the values and items of both
    pub fn union(&self, other: &DescribeGroup) -> DescribeGroup {
        if let (Some(a), Some(b)) = (&self.values, &other.values) {
            let all: BTreeSet<i64> = a.iter().chain(b.iter()).copied().collect();
            return DescribeGroup::of_values(all.into_iter().collect());
        }
        if let (Some(a), Some(b)) = (&self.dates, &other.dates) {
            let all: Vec<DescribeDateEntry> = a.iter().chain(b.iter()).cloned().collect();
            return DescribeGroup::of_dates(&all, false);
        }
        if let (Some(a), Some(b)) = (&self.spans, &other.spans) {
            let all: Vec<DescribeSpan> = a.iter().chain(b.iter()).cloned().collect();
            return DescribeGroup::of_spans(&all);
        }
        DescribeGroup::of_items(self.items.iter().chain(other.items.iter()).cloned().collect())
    }
}
