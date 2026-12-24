use crate::jsnum::{floor_div, modulo};

/// Whole-number arithmetic on moments, in seconds.
pub struct Modular;

impl Modular {
    /// the largest number that is still worked out exactly
    pub const SAFE: i64 = 1 << 50;

    pub fn modulo(x: i64, m: i64) -> i64 {
        modulo(x, m)
    }

    /// a * b mod m without losing digits
    pub fn mul_mod(a: i64, b: i64, m: i64) -> i64 {
        let mut result = 0i128;
        let mut a = modulo(a, m) as i128;
        let mut b = b;
        let m = m as i128;
        while b > 0 {
            if b % 2 == 1 {
                result = (result + a) % m;
            }
            a = (a * 2) % m;
            b = floor_div(b, 2);
        }
        result as i64
    }

    /// x such that a * x = 1 mod m. m = 1 gives 0
    pub fn inverse(a: i64, m: i64) -> i64 {
        let (mut r0, mut r1, mut t0, mut t1) = (m, modulo(a, m), 0i64, 1i64);
        while r1 != 0 {
            let q = floor_div(r0, r1);
            let nr = r0 - q * r1;
            r0 = r1;
            r1 = nr;
            let nt = t0 - q * t1;
            t0 = t1;
            t1 = nt;
        }
        modulo(t0, m)
    }

    pub fn gcd(a: i64, b: i64) -> i64 {
        if b != 0 { Self::gcd(b, a % b) } else { a }
    }
}
