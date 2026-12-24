/// The English short names of weekdays and months.
pub struct DescribeLabels;

impl DescribeLabels {
    /// the name of a weekday, 1 (Mon) to 7 (Sun)
    pub fn weekday(n: i64) -> &'static str {
        ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][(n - 1).rem_euclid(7) as usize]
    }

    /// the name of a month, 1 to 12
    pub fn month(n: i64) -> &'static str {
        ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"][(n - 1).rem_euclid(12) as usize]
    }
}
