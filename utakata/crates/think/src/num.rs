//! Numbers without rounding errors: fractions of two whole numbers of any size. A result that is no
//! fraction (a root, a sine) becomes one with more digits than are ever shown.
use crate::ways::Ways;
use num_bigint::{BigInt, Sign};
use num_integer::Integer;
pub use num_rational::BigRational as Num;
use num_traits::{One, Signed, ToPrimitive, Zero};

/// A number larger than this is rounded to `DIGITS`, so that a long note cannot build one that
/// takes for ever.
const BITS: u64 = 2048;
const DIGITS: i64 = 60;
/// No numbers beyond 10 to this power, up or down.
const FAR: u64 = 1000;

pub fn int(n: i64) -> Num {
    Num::from_integer(n.into())
}
pub fn ratio(a: i64, b: i64) -> Num {
    Num::new(a.into(), b.into())
}
fn ten(n: u64) -> BigInt {
    const SMALL: [u64; 19] = {
        let mut t = [1; 19];
        let mut i = 1;
        while i < 19 {
            t[i] = t[i - 1] * 10;
            i += 1;
        }
        t
    };
    if n < 19 { SMALL[n as usize].into() } else { BigInt::from(10u8).pow(n.min(4 * FAR) as u32) }
}

/// "12.5", "1e-3": digits, a decimal point, and a power of ten.
pub fn read(text: &str) -> Option<Num> {
    let (digits, power) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], text[i + 1..].parse::<i64>().ok()?),
        None => (text, 0),
    };
    if power.unsigned_abs() > FAR || digits.len() > FAR as usize {
        return None;
    }
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let (neg, whole) = match whole.strip_prefix('-') {
        Some(w) => (true, w),
        None => (false, whole),
    };
    if whole.is_empty() && part.is_empty() || !whole.bytes().chain(part.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    let n: BigInt = if whole.len() + part.len() < 19 {
        format!("{whole}{part}").parse::<i64>().ok()?.into()
    } else {
        format!("{whole}{part}").parse().ok()?
    };
    let n = if neg { -n } else { n };
    let power = power - part.len() as i64;
    Some(if power == 0 {
        Num::from_integer(n)
    } else if power > 0 {
        Num::from_integer(n * ten(power as u64))
    } else {
        Num::new(n, ten(power.unsigned_abs()))
    })
}

/// The number a float stands for, to the digits it is good for.
pub fn rough(x: f64) -> Option<Num> {
    if !x.is_finite() {
        return None;
    }
    if x == 0. || x.abs() < 1e-15 {
        return Some(Num::zero());
    }
    read(&format!("{x:.14e}"))
}
/// A rate as it was written: 1.0707, not the float nearest to it.
pub fn written(x: f64) -> Option<Num> {
    if x.is_finite() { read(&format!("{x:e}")) } else { None }
}

pub fn float(n: &Num) -> f64 {
    n.to_f64().unwrap_or(f64::NAN)
}

/// The power of ten of the first digit: 2 for 345, -3 for 0.0012.
pub fn tens(n: &Num) -> i64 {
    if n.is_zero() {
        return 0;
    }
    let (a, b) = (n.numer().magnitude(), n.denom().magnitude());
    let mut e = ((a.bits() as f64 - b.bits() as f64) * std::f64::consts::LOG10_2).floor() as i64;
    let least =
        |e: i64| if e >= 0 { *a >= b * ten(e as u64).magnitude() } else { a * ten(e.unsigned_abs()).magnitude() >= *b };
    while !least(e) {
        e -= 1;
    }
    while least(e + 1) {
        e += 1;
    }
    e
}

/// `n` times ten to `places`, rounded to a whole number; a half goes away from zero.
fn scaled(n: &Num, places: i64) -> BigInt {
    let (mut a, mut b) = (n.numer().abs(), n.denom().clone());
    if places >= 0 {
        a *= ten(places as u64);
    } else {
        b *= ten(places.unsigned_abs());
    }
    let twice: BigInt = &b * 2;
    let half: BigInt = a * 2 + b;
    let r = half.div_floor(&twice);
    if n.is_negative() { -r } else { r }
}
pub fn round(n: &Num, places: i64) -> Num {
    let r = scaled(n, places);
    if places >= 0 { Num::new(r, ten(places as u64)) } else { Num::from_integer(r * ten(places.unsigned_abs())) }
}

/// Rounds a number that has grown too long. `None` if it is too large or too small to go on with.
pub fn tame(n: Num) -> Option<Num> {
    if n.numer().bits() + n.denom().bits() <= BITS {
        return Some(n);
    }
    let e = tens(&n);
    if e.unsigned_abs() > FAR {
        return None;
    }
    if n.is_integer() && n.numer().bits() < 4 * BITS {
        return Some(n);
    }
    Some(round(&n, DIGITS - 1 - e))
}

/// `n` to the power `by`, exact as long as that is not too long.
pub fn power(n: &Num, by: &Num) -> Option<Num> {
    if by.is_integer() {
        let k = by.numer().to_i64()?;
        if n.is_zero() {
            return if k > 0 {
                Some(Num::zero())
            } else if k == 0 {
                Some(Num::one())
            } else {
                None
            };
        }
        let size = k.unsigned_abs().checked_mul(n.numer().bits().max(n.denom().bits()))?;
        if size <= 4 * BITS {
            let k32 = k.unsigned_abs() as u32;
            let (a, b) = (n.numer().pow(k32), n.denom().pow(k32));
            return tame(if k < 0 {
                if a.sign() == Sign::Minus { Num::new(-b, -a) } else { Num::new(b, a) }
            } else {
                Num::new(a, b)
            });
        }
    } else if *by == ratio(1, 2) {
        return root(n);
    }
    let x = float(n).powf(float(by));
    if x == 0. {
        return None;
    }
    rough(x)
}

/// The square root, exact where possible.
pub fn root(n: &Num) -> Option<Num> {
    if n.is_negative() {
        return None;
    }
    let (a, b) = (n.numer().sqrt(), n.denom().sqrt());
    if &a * &a == *n.numer() && &b * &b == *n.denom() {
        return Some(Num::new(a, b));
    }
    // Forty digits after the first.
    let up = (40 - tens(n) / 2).clamp(0, 2 * FAR as i64);
    let big = (n * Num::from_integer(ten(2 * up as u64))).to_integer().sqrt();
    tame(Num::new(big, ten(up as u64)))
}

/// As a whole number with thirty decimals, for totals: these can be added and taken away without
/// end and never drift.
pub fn fixed(n: &Num) -> BigInt {
    scaled(n, 30)
}
pub fn unfixed(n: &BigInt) -> Num {
    Num::new(n.clone(), ten(30))
}

/// With this many decimals, zeros included.
pub fn places(n: &Num, places: i64) -> String {
    let r = scaled(n, places);
    if places <= 0 {
        return if places < 0 { (r * ten(places.unsigned_abs())).to_string() } else { r.to_string() };
    }
    let s = r.magnitude().to_string();
    let p = places as usize;
    let s = if s.len() <= p { format!("{}{s}", "0".repeat(p + 1 - s.len())) } else { s };
    format!("{}{}.{}", if r.is_negative() { "-" } else { "" }, &s[..s.len() - p], &s[s.len() - p..])
}
/// The same without zeros at the end.
pub fn short(n: &Num, p: i64) -> String {
    let s = places(n, p);
    if !s.contains('.') {
        return s;
    }
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// How a number is written: as a sum (twelve digits), as a measure (five significant ones), or as
/// money (with its cents).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum How {
    Sum,
    Unit,
    /// With so many decimals: `units::cents`.
    Money(i64),
}

/// For copying: digits with a point, or with an "e" if it is very large or small.
pub fn plain(n: &Num, how: How) -> String {
    if n.is_zero() {
        return "0".into();
    }
    let e = tens(n);
    if how == How::Sum && n.is_integer() && e < 60 {
        return n.numer().to_string();
    }
    if !(-9..15).contains(&e) {
        let d = if how == How::Sum { 11 } else { 5 };
        if (0..21).contains(&e) {
            return short(n, d - e);
        }
        let mut m = n / Num::from_integer(ten(e.unsigned_abs()));
        if e < 0 {
            m = n * Num::from_integer(ten(e.unsigned_abs()));
        }
        let (mut m, mut e) = (short(&m, d), e);
        if m.trim_start_matches('-') == "10" {
            m = m.replace("10", "1");
            e += 1;
        }
        return format!("{m}e{}{}", if e < 0 { "-" } else { "+" }, e.unsigned_abs());
    }
    match how {
        How::Sum => short(n, 11 - e),
        // Less than its smallest coin is still worth a few digits.
        How::Money(p) => {
            if e < if p == 0 { 0 } else { -1 } {
                short(n, 3 - e)
            } else {
                places(n, p)
            }
        }
        How::Unit => short(n, if e >= 6 { 0 } else { (4 - e).max(2) }),
    }
}

/// A sum's answer for display. A number that ends within nine digits is written in full, any other
/// with six; the whole part is never cut.
pub fn seen(n: &Num, w: &Ways) -> String {
    if n.is_zero() {
        return "0".into();
    }
    let e = tens(n);
    // The user's number of decimals, unless nothing would be left.
    if let Some(p) = w.places
        && (-9..15).contains(&e)
        && !n.is_integer()
        && !round(n, p.into()).is_zero()
    {
        return w.parted(&short(n, i64::from(p).min((if e < 8 { 8 } else { 5 } - e).max(0))));
    }
    let up = |by: i64| Num::from_integer(ten(by.unsigned_abs()));
    let even = e >= 8 && n.is_integer() || e < 8 && (n * up(8 - e)).is_integer();
    if (-9..15).contains(&e) || n.is_integer() && e < 21 {
        return w.parted(&short(n, (if even { 8 } else { 5 } - e).max(0)));
    }
    let m = short(&if e < 0 { n * up(e) } else { n / up(e) }, if even && e < 9 { 8 } else { 5 });
    let (m, e) = match m.as_str() {
        "10" => ("1", e + 1),
        "-10" => ("-1", e + 1),
        m => (m, e),
    };
    look(&format!("{m}e{e}"), w)
}

/// For display: thousands separated, and powers of ten as people write them.
pub fn look(plain: &str, w: &Ways) -> String {
    let (mut m, mut e) = (plain.to_string(), None);
    if let Some((a, b)) = plain.split_once('e') {
        m = a.into();
        e = b.parse::<i64>().ok();
    }
    let whole = m.trim_start_matches('-').split('.').next().map_or(0, str::len);
    if e.is_none() && whole > 21 {
        let from = m.len() - whole;
        let first: String = m[from..].chars().take(30).collect();
        let n = read(&format!("{}.{}", &first[..1], &first[1..])).map_or(first, |n| short(&n, 11));
        e = Some(whole as i64 - 1);
        m = format!("{}{n}", &m[..from]);
    }
    if let Some(e) = e {
        let up: String = e
            .to_string()
            .chars()
            .map(|c| {
                if c == '-' {
                    '⁻'
                } else {
                    ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][c.to_digit(10).unwrap_or(0) as usize]
                }
            })
            .collect();
        return format!("{} × 10{up}", w.pointed(&m));
    }
    w.parted(&m)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn n(s: &str) -> Num {
        read(s).unwrap()
    }
    #[test]
    fn exact() {
        assert_eq!(n("0.1") + n("0.2"), n("0.3"));
        assert_eq!(plain(&ratio(1, 3), How::Sum), "0.333333333333");
        assert_eq!(plain(&power(&int(2), &int(100)).unwrap(), How::Sum), "1267650600228229401496703205376");
        assert_eq!(look("1267650600228229401496703205376", &Ways::default()), "1.26765060023 × 10³⁰");
        assert_eq!(plain(&root(&int(2)).unwrap(), How::Sum), "1.41421356237");
        assert_eq!(root(&n("2.25")).unwrap(), n("1.5"));
        assert_eq!(plain(&n("999999.999"), How::Unit), "1000000");
        assert_eq!(plain(&n("-0.004"), How::Money(2)), "-0.004");
        assert_eq!(plain(&n("1234.5"), How::Money(2)), "1234.50");
        assert_eq!(plain(&n("38400"), How::Money(0)), "38400");
        assert_eq!(plain(&n("0.6"), How::Money(0)), "0.6");
        assert_eq!(plain(&n("7.5"), How::Money(3)), "7.500");
        assert_eq!(plain(&n("1e300"), How::Sum), "1e+300");
        assert_eq!(plain(&n("9.9999999999999e-300"), How::Sum), "1e-299");
        assert_eq!(tens(&n("0.0012")), -3);
        assert_eq!(tens(&int(1000)), 3);
        assert_eq!(tens(&int(999)), 2);
        assert_eq!(places(&n("-0.05"), 1), "-0.1");
    }
    #[test]
    fn out_of_reach() {
        assert!(power(&int(9), &power(&int(9), &int(9)).unwrap()).is_none());
        assert!(read("1e99999").is_none());
        assert!(power(&Num::zero(), &int(-1)).is_none());
    }
    #[test]
    fn no_more_than_one_reads() {
        for (s, is) in [
            ("0.3", "0.3"),
            ("1234.5678", "1234.5678"),
            ("-2.33333333333", "-2.33333"),
            ("0.00012345678912", "0.000123457"),
            ("1234567.891234", "1\u{2009}234\u{2009}568"),
            ("123456789012", "123\u{2009}456\u{2009}789\u{2009}012"),
            ("99999.9999999", "100\u{2009}000"),
            ("1e30", "1 × 10³⁰"),
            ("9.99999999999e-20", "1 × 10⁻¹⁹"),
            ("1.23456789012e-20", "1.23457 × 10⁻²⁰"),
        ] {
            assert_eq!(seen(&n(s), &Ways::default()), is, "{s}");
        }
    }
    #[test]
    fn no_more_after_the_point_than_wanted() {
        let w = Ways { places: Some(2), ..Ways::default() };
        for (s, is) in [
            ("0.33333", "0.33"),
            ("4", "4"),
            ("2.5", "2.5"),
            ("0.00012", "0.00012"),
            ("12345.678", "12\u{2009}345.68"),
            ("-1.005", "-1.01"),
        ] {
            assert_eq!(seen(&n(s), &w), is, "{s}");
        }
    }
}
