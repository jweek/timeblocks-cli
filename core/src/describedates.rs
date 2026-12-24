use crate::describerepeat::DescribeRepeat;
use crate::jsnum::fmt_num;
use crate::token::{DateParts, Token, TokenData};

/// the days a to b of one month
#[derive(Clone, Copy)]
pub struct Month {
    y: Option<f64>,
    m: f64,
    a: f64,
    b: f64,
}

/// a date or range of dates as text, where it sorts, and the days of one month it is, if it is only that
#[derive(Clone)]
pub struct DescribeDateEntry {
    text: String,
    at: f64,
    month: Option<Month>,
}

impl DescribeDateEntry {
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The arguments of a D block as dates and ranges of dates. Days of one month that touch are joined.
pub struct DescribeDates;

impl DescribeDates {
    pub fn entries(args: &[Token]) -> Vec<DescribeDateEntry> {
        let key = |d: &DateParts| d.y.unwrap_or(0.0) * 10_000.0 + d.m.unwrap_or(f64::NAN) * 100.0 + d.d.unwrap_or(0.0);
        let mut entries = Vec::new();
        for arg in args {
            match &arg.data {
                TokenData::DateRange { lhs, rhs } => {
                    let (from, to) = (DescribeRepeat::date(lhs), DescribeRepeat::date(rhs));
                    let same_month = lhs.y == rhs.y && lhs.m == rhs.m && lhs.y.is_none();
                    let day = rhs.d.map(fmt_num).unwrap_or_else(|| "null".into());
                    let within = lhs.y == rhs.y && lhs.m == rhs.m && matches!((lhs.d, rhs.d), (Some(a), Some(b)) if a <= b);
                    entries.push(DescribeDateEntry {
                        text: if same_month { format!("{from}–{day}") } else { format!("{from}–{to}") },
                        at: key(lhs),
                        month: if within { Some(Month { y: lhs.y, m: lhs.m.unwrap(), a: lhs.d.unwrap(), b: rhs.d.unwrap() }) } else { None },
                    });
                }
                TokenData::Date(date) => entries.push(DescribeDateEntry {
                    text: DescribeRepeat::date(date),
                    at: key(date),
                    month: match (date.m, date.d) {
                        (Some(m), Some(d)) => Some(Month { y: date.y, m, a: d, b: d }),
                        _ => None,
                    },
                }),
                _ => {}
            }
        }
        entries
    }

    /// the days of one month that touch or overlap joined into the first of them. A block's own
    /// arguments are put in date order first
    pub fn join(entries: &[DescribeDateEntry], sort: bool) -> Vec<DescribeDateEntry> {
        let mut out: Vec<DescribeDateEntry> = entries.to_vec();
        if sort {
            out.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap_or(std::cmp::Ordering::Equal));
        }
        let mut changed = true;
        while changed {
            changed = false;
            'scan: for i in 0..out.len() {
                for j in i + 1..out.len() {
                    let (Some(a), Some(b)) = (out[i].month, out[j].month) else { continue };
                    if a.y != b.y || a.m != b.m || b.a > a.b + 1.0 || a.a > b.b + 1.0 {
                        continue;
                    }
                    let month = Month { a: a.a.min(b.a), b: a.b.max(b.b), ..a };
                    out[i] = DescribeDateEntry { text: Self::text(&month), at: out[i].at.min(out[j].at), month: Some(month) };
                    out.remove(j);
                    changed = true;
                    break 'scan;
                }
            }
        }
        out
    }

    /// the days a to b of one month as text: `Mar 5`, `Mar 5–10`, `2023-03-05–2023-03-10`
    fn text(month: &Month) -> String {
        let date = |d: f64| DescribeRepeat::date(&DateParts { y: month.y, m: Some(month.m), d: Some(d) });
        if month.a == month.b {
            date(month.a)
        } else if month.y.is_none() {
            format!("{}–{}", date(month.a), fmt_num(month.b))
        } else {
            format!("{}–{}", date(month.a), date(month.b))
        }
    }
}
