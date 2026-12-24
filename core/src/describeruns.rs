use crate::jsnum::number;
use crate::token::{Token, TokenData, TokenType};
use std::collections::BTreeSet;

/// Values written as runs: 3 or more in a row are `a-b`, fewer are listed.
pub struct DescribeRuns;

impl DescribeRuns {
    /// the values of a block's arguments, sorted, without repeats. `min` and `max` are given when
    /// a range may wrap; a time range does not include its end
    pub fn expand(args: &[Token], min: Option<i64>, max: Option<i64>, inclusive: bool) -> Vec<i64> {
        let mut found = BTreeSet::new();
        for arg in args {
            match (&arg.data, arg.ty) {
                (TokenData::Arg(text), TokenType::ArgInt) => {
                    found.insert(number(text) as i64);
                }
                (TokenData::Range { lhs, rhs }, _) => {
                    let (lhs, rhs) = (number(lhs) as i64, number(rhs) as i64);
                    let end = |v: i64| if inclusive { v <= rhs } else { v < rhs };
                    if lhs == rhs {
                        found.insert(lhs);
                    } else if lhs < rhs {
                        let mut v = lhs;
                        while end(v) {
                            found.insert(v);
                            v += 1;
                        }
                    } else if let (Some(min), Some(max)) = (min, max) {
                        for v in lhs..=max {
                            found.insert(v);
                        }
                        let mut v = min;
                        while end(v) {
                            found.insert(v);
                            v += 1;
                        }
                    }
                }
                _ => {}
            }
        }
        found.into_iter().collect()
    }

    /// the runs of sorted values. With a wrap, a run that ends at `max` joins one that starts at `min`
    pub fn runs(values: &[i64], min: Option<i64>, max: Option<i64>) -> Vec<Vec<i64>> {
        let mut runs: Vec<Vec<i64>> = Vec::new();
        for &v in values {
            match runs.last_mut() {
                Some(last) if *last.last().unwrap() == v - 1 => last.push(v),
                _ => runs.push(vec![v]),
            }
        }
        if let (true, Some(min), Some(max)) = (runs.len() > 1, min, max) {
            if runs[0][0] == min && *runs.last().unwrap().last().unwrap() == max {
                let first = runs.remove(0);
                runs.last_mut().unwrap().extend(first);
            }
        }
        runs
    }

    /// the values as text, such as `Mon-Fri` or `Mon, Wed`
    pub fn format(values: &[i64], name: &dyn Fn(i64) -> String, min: Option<i64>, max: Option<i64>) -> String {
        let mut out: Vec<String> = Vec::new();
        for run in Self::runs(values, min, max) {
            if run.len() >= 3 {
                out.push(format!("{}–{}", name(run[0]), name(*run.last().unwrap())));
            } else {
                out.extend(run.iter().map(|&v| name(v)));
            }
        }
        out.join(", ")
    }
}
