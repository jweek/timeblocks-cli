//! An interval expression such as `1d + 2h - 15n`: whole numbers of seconds, minutes, hours, days
//! and weeks, added and taken away.

pub struct Interval;

impl Interval {
    /// the seconds the expression comes to, which must be 1 or more
    pub fn seconds(text: &str) -> Result<i64, String> {
        let bad = |why: &str| format!("\"{text}\" is not an interval such as 90n, 2h or 1d + 2h - 15n: {why}");
        let chars: Vec<char> = text.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
        if chars.is_empty() {
            return Err(bad("it is empty"));
        }
        let mut total: i64 = 0;
        let mut i = 0;
        while i < chars.len() {
            let mut sign = 1;
            if chars[i] == '+' || chars[i] == '-' {
                if chars[i] == '-' {
                    sign = -1;
                }
                i += 1;
            } else if i > 0 {
                return Err(bad("terms are joined with + or -"));
            }
            let from = i;
            while i < chars.len() && chars[i].is_ascii_digit() {
                i += 1;
            }
            if from == i {
                return Err(bad("each term is a number and a unit"));
            }
            let number: i64 = chars[from..i].iter().collect::<String>().parse().map_err(|_| bad("a number is too large"))?;
            let unit = match chars.get(i) {
                Some('s') => 1,
                Some('n') => 60,
                Some('h') => 3600,
                Some('d') => 86_400,
                Some('w') => 7 * 86_400,
                Some('m') | Some('y') => return Err(bad("months and years are not supported yet")),
                Some(other) => return Err(bad(&format!("\"{other}\" is not a unit; use s, n, h, d or w"))),
                None => return Err(bad("each term is a number and a unit")),
            };
            i += 1;
            let seconds = number.checked_mul(unit).ok_or_else(|| bad("a number is too large"))?;
            total = total.checked_add(sign * seconds).ok_or_else(|| bad("it is too large"))?;
        }
        if total < 1 {
            return Err(bad("it must come to at least 1 second"));
        }
        Ok(total)
    }
}
