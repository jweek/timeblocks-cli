use crate::jsnum::parse_int;
use crate::token::DateParts;

/// Reads and checks the date text of a schedule, such as 3/5 or 2023/3/5.
pub struct DateText;

impl DateText {
    pub fn is_valid_date(text: &str) -> bool {
        let p = Self::get_date_parts(text);
        !(p.d.is_none() && p.m.is_none() && p.y.is_none())
    }

    /// breaks a date into day, month and year: YYYY, YYYY/M, YYYY/M/D or M/D. All None if it is invalid.
    pub fn get_date_parts(text: &str) -> DateParts {
        let parts: Vec<&str> = text.split('/').collect();
        let int = |s: &str| Some(parse_int(s).unwrap_or(f64::NAN));
        let mut r = DateParts { d: None, m: None, y: None };
        if parts.len() == 3 {
            r.d = int(parts[2]);
            r.m = int(parts[1]);
            r.y = int(parts[0]);
        } else if parts.len() == 2 {
            if parts[0].chars().count() == 4 {
                r.y = int(parts[0]);
                r.m = int(parts[1]);
                r.d = Some(1.0);
            } else {
                r.d = int(parts[1]);
                r.m = int(parts[0]);
                r.y = None;
            }
        } else if parts.len() == 1 {
            r.y = int(parts[0]);
        } else {
            return r;
        }
        let mut valid = true;
        if let Some(d) = r.d {
            if d < 1.0 || d > 31.0 {
                valid = false;
            }
        }
        if let Some(m) = r.m {
            if m < 1.0 || m > 12.0 {
                valid = false;
            }
        }
        if let Some(y) = r.y {
            if y < 1000.0 || y > 9999.0 {
                valid = false;
            }
        }
        if !valid {
            r = DateParts { d: None, m: None, y: None };
        }
        r
    }
}
