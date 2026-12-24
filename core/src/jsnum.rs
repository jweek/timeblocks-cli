//! Number helpers that behave as the JavaScript ones the TypeScript source relies on:
//! `parseInt`, `Number(text)`, floor division and modulo, and number to text.

/// true for the characters JavaScript's `trim` removes
pub fn is_js_space(c: char) -> bool {
    c.is_whitespace() || c == '\u{feff}'
}

/// JavaScript's `trim`
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn digit_value(c: char, radix: u32) -> Option<u32> {
    c.to_digit(radix).filter(|_| c.is_ascii())
}

fn parse_int_radix(s: &str, radix: Option<u32>) -> Option<f64> {
    let s = s.trim_start_matches(is_js_space);
    let (negative, mut rest) = match s.chars().next() {
        Some('-') => (true, &s[1..]),
        Some('+') => (false, &s[1..]),
        _ => (false, s),
    };
    let radix = match radix {
        Some(r) => r,
        None => {
            if rest.starts_with("0x") || rest.starts_with("0X") {
                rest = &rest[2..];
                16
            } else {
                10
            }
        }
    };
    let mut value = 0f64;
    let mut any = false;
    for c in rest.chars() {
        match digit_value(c, radix) {
            Some(d) => {
                value = value * radix as f64 + d as f64;
                any = true;
            }
            None => break,
        }
    }
    if !any {
        return None;
    }
    Some(if negative { -value } else { value })
}

/// `parseInt(text)`: None is NaN. A leading 0x is hexadecimal
pub fn parse_int(s: &str) -> Option<f64> {
    parse_int_radix(s, None)
}

/// `parseInt(text, 10)`: None is NaN
pub fn parse_int10(s: &str) -> Option<f64> {
    parse_int_radix(s, Some(10))
}

/// `Number(text)`, with NaN for text that is not a number
pub fn number(s: &str) -> f64 {
    let t = trim(s);
    if t.is_empty() {
        return 0.0;
    }
    match t {
        "Infinity" | "+Infinity" => return f64::INFINITY,
        "-Infinity" => return f64::NEG_INFINITY,
        _ => {}
    }
    let bytes = t.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'0' {
        let radix = match bytes[1] {
            b'x' | b'X' => 16,
            b'o' | b'O' => 8,
            b'b' | b'B' => 2,
            _ => 0,
        };
        if radix != 0 {
            let mut value = 0f64;
            for c in t[2..].chars() {
                match digit_value(c, radix) {
                    Some(d) => value = value * radix as f64 + d as f64,
                    None => return f64::NAN,
                }
            }
            return value;
        }
    }
    // a decimal literal: sign, digits, point, digits, exponent
    let b = bytes;
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let int_start = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    let mut digits = i - int_start;
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        digits += i - frac_start;
    }
    if digits == 0 {
        return f64::NAN;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let exp_start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == exp_start {
            return f64::NAN;
        }
    }
    if i != b.len() {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

/// the `isNumeric` of TBDateText: the whole text is a number and it starts with digits
pub fn is_numeric(s: &str) -> bool {
    !number(s).is_nan() && parse_int(s).is_some()
}

/// a number as JavaScript writes it in a template string
pub fn fmt_num(x: f64) -> String {
    if x.is_nan() {
        "NaN".to_string()
    } else if x.is_infinite() {
        if x > 0.0 { "Infinity".to_string() } else { "-Infinity".to_string() }
    } else if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{}", x)
    }
}

/// `Math.floor(a / b)` for whole numbers
pub fn floor_div(a: i64, b: i64) -> i64 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// `Math.ceil(a / b)` for whole numbers
pub fn ceil_div(a: i64, b: i64) -> i64 {
    -floor_div(-a, b)
}

/// `((x % m) + m) % m`, the result is never negative for a positive m
pub fn modulo(x: i64, m: i64) -> i64 {
    ((x % m) + m) % m
}
