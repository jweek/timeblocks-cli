use crate::jsnum::parse_int;
use crate::token::ValueUnits;

/// seconds of the units an R block counts in
pub struct Interval;

impl Interval {
    pub const UNKNOWN: i64 = 0;
    pub const SECOND: i64 = 1;
    pub const MINUTE: i64 = 60;
    pub const HOUR: i64 = 3600;
    pub const DAY: i64 = 86_400;
    pub const WEEK: i64 = 604_800;
    pub const MONTH: i64 = 2_592_000;
    pub const YEAR: i64 = 31_536_000;

    /// the seconds of a unit code such as D, DAYS or Y. 0 if it is not one
    pub fn unit_from_code(code: &str) -> i64 {
        match code.to_uppercase().as_str() {
            "S" | "SECOND" | "SECONDS" => Self::SECOND,
            "N" | "MINUTE" | "MINUTES" => Self::MINUTE,
            "H" | "HOUR" | "HOURS" => Self::HOUR,
            "D" | "DAY" | "DAYS" => Self::DAY,
            "W" | "WEEK" | "WEEKS" => Self::WEEK,
            "M" | "MONTH" | "MONTHS" => Self::MONTH,
            "Y" | "YEAR" | "YEARS" => Self::YEAR,
            _ => Self::UNKNOWN,
        }
    }

    /// the count and unit of text such as "3D". The count is 0 if there are no digits
    pub fn value_and_units(text: &str) -> ValueUnits {
        let digits: String = text.chars().filter(|c| c.is_ascii_digit()).collect();
        let code: String = text
            .chars()
            .filter(|c| !c.is_ascii_digit() && !c.is_whitespace() && *c != '\u{feff}')
            .collect();
        let units = Self::unit_from_code(&code);
        // a count too big to use is held at a size the arithmetic can take
        let value = parse_int(&digits).map(|v| v.min(1e10) as i64).unwrap_or(0);
        ValueUnits { value, units }
    }
}
