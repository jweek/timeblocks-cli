/// A colour written `#RGB` or `#RRGGBB`
pub struct HexColor;

impl HexColor {
    pub fn parse(text: &str) -> Option<(u8, u8, u8)> {
        let hex = text.strip_prefix('#')?;
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let part = |s: &str| u8::from_str_radix(s, 16).ok();
        match hex.len() {
            3 => {
                let one = |i: usize| part(&hex[i..i + 1]).map(|v| v * 17);
                Some((one(0)?, one(1)?, one(2)?))
            }
            6 => Some((part(&hex[0..2])?, part(&hex[2..4])?, part(&hex[4..6])?)),
            _ => None,
        }
    }
}
