/// Reads and checks the time text of a schedule, such as 9:30.
pub struct TimeText;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precision {
    H,
    N,
    S,
    Unknown,
}


impl TimeText {
    /// ^([01]?[0-9]|2[0-3])(?::([0-5]?[0-9])(?::([0-5]?[0-9]))?)?$
    pub fn is_time_format(text: &str) -> bool {
        let parts: Vec<&str> = text.split(':').collect();
        if parts.len() > 3 {
            return false;
        }
        let digits = |p: &str| !p.is_empty() && p.len() <= 2 && p.bytes().all(|b| b.is_ascii_digit());
        for (i, p) in parts.iter().enumerate() {
            if !digits(p) {
                return false;
            }
            let b = p.as_bytes();
            if b.len() == 2 {
                let first = b[0] - b'0';
                let second = b[1] - b'0';
                if i == 0 {
                    if first > 2 || (first == 2 && second > 3) {
                        return false;
                    }
                } else if first > 5 {
                    return false;
                }
            }
        }
        true
    }

    /// the precision of a time: hours, minutes or seconds
    pub fn precision(text: &str) -> Precision {
        if !Self::is_time_format(text) {
            return Precision::Unknown;
        }
        match text.matches(':').count() {
            0 => Precision::H,
            1 => Precision::N,
            _ => Precision::S,
        }
    }
}
