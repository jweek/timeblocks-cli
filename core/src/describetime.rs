use crate::describeruns::DescribeRuns;
use crate::describespan::DescribeSpan;
use crate::jsnum::{fmt_num, number};
use crate::token::{Token, TokenData, TokenType};

/// Times of day as text, on a 24 hour clock.
pub struct DescribeTime;

impl DescribeTime {
    /// `9`, `9:30` or `9:30:15` from a time as written
    pub fn clock(text: &str) -> String {
        let parts: Vec<f64> = text.split(':').map(number).collect();
        let pad = |n: f64| format!("{:0>2}", fmt_num(n));
        match parts.len() {
            1 => fmt_num(parts[0]),
            2 => format!("{}:{}", fmt_num(parts[0]), pad(parts[1])),
            _ => format!("{}:{}:{}", fmt_num(parts[0]), pad(parts[1]), pad(parts[2])),
        }
    }

    /// the seconds into the day of a time as written, to sort by
    pub fn seconds(text: &str) -> f64 {
        let parts: Vec<f64> = text.split(':').map(number).collect();
        let at = |i: usize| parts.get(i).copied().unwrap_or(0.0);
        at(0) * 3600.0 + at(1) * 60.0 + at(2)
    }

    /// the hours as spans, such as `9–17`, an hour `9–10`, and a wrapped span `22–2`
    pub fn hours(values: &[i64]) -> Vec<DescribeSpan> {
        DescribeRuns::runs(values, Some(0), Some(23))
            .iter()
            .map(|run| {
                let end = run.last().unwrap() + 1;
                DescribeSpan { from: (run[0] * 3600) as f64, to: (end * 3600) as f64, point: false, from_text: run[0].to_string(), to_text: end.to_string() }
            })
            .collect()
    }

    /// one argument of a T block as a span or a point
    pub fn item(arg: &Token) -> DescribeSpan {
        match (&arg.data, arg.ty) {
            (TokenData::Arg(data), TokenType::ArgTH) => Self::hour(number(data)),
            (TokenData::Arg(data), _) => DescribeSpan::point(Self::seconds(data), Self::clock(data)),
            (TokenData::Range { lhs, rhs }, _) => {
                let (from_text, to_text) = (Self::clock(lhs), Self::clock(rhs));
                let from = Self::seconds(lhs);
                if from == Self::seconds(rhs) {
                    // a range with equal ends is the point, or the hour
                    return if from_text.contains(':') { DescribeSpan::point(from, from_text) } else { Self::hour(number(&from_text)) };
                }
                DescribeSpan { from, to: Self::seconds(rhs), point: false, from_text, to_text }
            }
            _ => DescribeSpan::point(0.0, String::new()),
        }
    }

    /// the span of one whole hour, `9–10`
    fn hour(h: f64) -> DescribeSpan {
        DescribeSpan { from: h * 3600.0, to: (h + 1.0) * 3600.0, point: false, from_text: fmt_num(h), to_text: fmt_num(h + 1.0) }
    }
}
