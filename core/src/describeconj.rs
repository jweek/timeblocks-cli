use crate::describegroup::DescribeGroup;
use crate::describelabels::DescribeLabels;
use crate::describeordinal::DescribeOrdinal;
use crate::describeruns::DescribeRuns;
use std::collections::BTreeMap;

/// Blocks joined by AND, kept by what they say so that they read in a fixed order.
#[derive(Clone)]
pub struct DescribeConj {
    parts: BTreeMap<&'static str, Vec<DescribeGroup>>,
}

/// the order the parts are written in
const KINDS: [&str; 10] = ["weekday", "monthday", "reverseday", "date", "month", "year", "time", "minute", "second", "repeat"];
const ORDINALS: [(i64, i64, &str); 5] = [(1, 7, "1st"), (8, 14, "2nd"), (15, 21, "3rd"), (22, 28, "4th"), (25, 31, "last")];
/// the same weeks counted from the end of the month
const REVERSE_ORDINALS: [(i64, i64, &str); 4] = [(1, 7, "last"), (8, 14, "2nd last"), (15, 21, "3rd last"), (22, 28, "4th last")];

impl DescribeConj {
    pub fn of(kind: &'static str, group: DescribeGroup) -> DescribeConj {
        DescribeConj { parts: BTreeMap::from([(kind, vec![group])]) }
    }

    /// how many kinds of part there are
    pub fn size(&self) -> usize {
        self.parts.len()
    }

    pub fn and(&self, other: &DescribeConj) -> DescribeConj {
        let mut parts: BTreeMap<&'static str, Vec<DescribeGroup>> = BTreeMap::new();
        for side in [&self.parts, &other.parts] {
            for (kind, groups) in side {
                parts.entry(kind).or_default().extend(groups.iter().cloned());
            }
        }
        DescribeConj { parts }
    }

    /// one conjunction that holds either, when they differ in the values of one kind only
    pub fn or_merge(&self, other: &DescribeConj) -> Option<DescribeConj> {
        if self.parts.len() != other.parts.len() || self.parts.keys().any(|k| !other.parts.contains_key(k)) {
            return None;
        }
        let differing: Vec<&'static str> = self.parts.keys().copied().filter(|k| self.render(k) != other.render(k)).collect();
        if differing.is_empty() {
            return Some(self.clone());
        }
        if differing.len() > 1 {
            return None;
        }
        let kind = differing[0];
        let (mine, theirs) = (&self.parts[kind], &other.parts[kind]);
        if mine.len() != 1 || theirs.len() != 1 || kind == "repeat" {
            return None;
        }
        let mut parts = self.parts.clone();
        parts.insert(kind, vec![mine[0].union(&theirs[0])]);
        Some(DescribeConj { parts })
    }

    pub fn text(&self) -> String {
        let (ordinal, joined) = self.ordinal_weekday();
        let mut out: Vec<String> = Vec::new();
        for kind in KINDS {
            if ordinal.is_some() && kind == joined {
                continue;
            }
            if let (Some(ordinal), "weekday") = (&ordinal, kind) {
                out.push(ordinal.clone());
                continue;
            }
            if self.parts.contains_key(kind) {
                out.push(self.render(kind));
            }
        }
        out.join(" ")
    }

    /// `4th Thu` when one weekday is joined to days 22-28 of the month, `last Thu` to the last
    /// seven days (`RDM(1-7)`), and so on. Gives the text and the kind it replaces
    fn ordinal_weekday(&self) -> (Option<String>, &'static str) {
        let Some(weekday) = self.parts.get("weekday") else { return (None, "") };
        if weekday.len() != 1 {
            return (None, "");
        }
        let Some(days) = &weekday[0].values else { return (None, "") };
        if days.len() != 1 {
            return (None, "");
        }
        if self.parts.contains_key("monthday") && self.parts.contains_key("reverseday") {
            return (None, "");
        }
        let tables: [(&'static str, &[(i64, i64, &str)]); 2] = [("monthday", &ORDINALS), ("reverseday", &REVERSE_ORDINALS)];
        for (kind, ordinals) in tables {
            let Some(groups) = self.parts.get(kind) else { continue };
            if groups.len() != 1 {
                continue;
            }
            let Some(dates) = &groups[0].values else { continue };
            let found = ordinals.iter().find(|&&(lo, hi, _)| {
                dates.len() as i64 == hi - lo + 1 && dates.first() == Some(&lo) && dates.last() == Some(&hi)
            });
            if let Some((_, _, name)) = found {
                return (Some(format!("{name} {}", DescribeLabels::weekday(days[0]))), kind);
            }
        }
        (None, "")
    }

    fn render(&self, kind: &str) -> String {
        self.parts[kind].iter().map(|group| self.render_group(kind, group)).collect::<Vec<_>>().join(" and ")
    }

    fn render_group(&self, kind: &str, group: &DescribeGroup) -> String {
        let values = group.values.as_deref().unwrap_or(&[]);
        let number = |n: i64| n.to_string();
        match kind {
            "weekday" => DescribeRuns::format(values, &|n| DescribeLabels::weekday(n).to_string(), Some(1), Some(7)),
            "monthday" => {
                let lead = if values.len() == 1 { "day " } else { "days " };
                format!("{lead}{}", DescribeRuns::format(values, &number, Some(1), Some(31)))
            }
            "reverseday" => Self::reverse_days(values),
            "month" => {
                let lead = if self.parts.len() > 1 { "in " } else { "" };
                format!("{lead}{}", DescribeRuns::format(values, &|n| DescribeLabels::month(n).to_string(), Some(1), Some(12)))
            }
            "year" => DescribeRuns::format(values, &number, None, None),
            "minute" => format!("min {}", DescribeRuns::format(values, &number, Some(0), Some(59))),
            "second" => format!("sec {}", DescribeRuns::format(values, &number, Some(0), Some(59))),
            _ => group.items.join(", "),
        }
    }

    /// the days counted back from the last: `last day`, `2nd last day`, `last 3 days`, `2nd last to 4th last day`
    fn reverse_days(values: &[i64]) -> String {
        let name = |n: i64| if n == 1 { "last".to_string() } else { format!("{} last", DescribeOrdinal::of(n)) };
        let mut out: Vec<String> = Vec::new();
        for run in DescribeRuns::runs(values, None, None) {
            let (first, last) = (run[0], *run.last().unwrap());
            if run.len() == 1 {
                out.push(format!("{} day", name(first)));
            } else if first == 1 {
                out.push(format!("last {} days", run.len()));
            } else {
                out.push(format!("{} to {} day", name(first), name(last)));
            }
        }
        out.join(", ")
    }
}
