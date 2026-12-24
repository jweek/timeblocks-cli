/// A number as an English ordinal: 1st, 2nd, 3rd, 4th, 11th, 21st.
pub struct DescribeOrdinal;

impl DescribeOrdinal {
    pub fn of(n: i64) -> String {
        let tens = n % 100;
        if (11..=13).contains(&tens) {
            return format!("{n}th");
        }
        let suffix = match n % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        };
        format!("{n}{suffix}")
    }
}
