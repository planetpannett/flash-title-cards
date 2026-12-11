//! Number and text formatting that matches Python's f-strings, so the ImageMagick commands built
//! here are character-for-character the same as TitleCardMaker's.

/// `f'{x}'` for a Python float.
pub fn f(x: f64) -> String {
    if x.is_nan() {
        return "nan".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if x == 0.0 {
        return if x.is_sign_negative() { "-0.0".into() } else { "0.0".into() };
    }
    // shortest round-trip digits, e.g. "1.2000000000000001e2"
    let sci = format!("{:e}", x);
    let (mant, exp) = sci.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let neg = mant.starts_with('-');
    let digits: String = mant.chars().filter(|c| c.is_ascii_digit()).collect();
    let sign = if neg { "-" } else { "" };
    if (-4..16).contains(&exp) {
        let n = digits.len() as i32;
        let point = exp + 1; // digits before the decimal point
        let s = if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point >= n {
            format!("{}{}.0", digits, "0".repeat((point - n) as usize))
        } else {
            format!("{}.{}", &digits[..point as usize], &digits[point as usize..])
        };
        format!("{sign}{s}")
    } else {
        let m = if digits.len() > 1 { format!("{}.{}", &digits[..1], &digits[1..]) } else { digits.clone() };
        let es = if exp < 0 { "-" } else { "+" };
        format!("{sign}{m}e{es}{:02}", exp.abs())
    }
}

/// `f'{x:+}'` for a Python float.
pub fn fs(x: f64) -> String {
    let s = f(x);
    if s.starts_with('-') { s } else { format!("+{s}") }
}

/// `f'{x:.Nf}'`
pub fn fx(x: f64, n: usize) -> String {
    let s = format!("{:.*}", n, x);
    // Python prints "-0" for negative values that round to zero, as Rust does
    s
}

/// `f'{x:+.Nf}'`
pub fn fxs(x: f64, n: usize) -> String {
    let s = fx(x, n);
    if s.starts_with('-') { s } else { format!("+{s}") }
}

/// `f'{n:+}'` for a Python int.
pub fn is(n: i64) -> String {
    if n < 0 { n.to_string() } else { format!("+{n}") }
}

/// A Python number that may be an int or a float (keeps Python's printing rules).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Num {
    I(i64),
    F(f64),
}

impl Num {
    pub fn v(self) -> f64 {
        match self {
            Num::I(i) => i as f64,
            Num::F(x) => x,
        }
    }
    pub fn s(self) -> String {
        match self {
            Num::I(i) => i.to_string(),
            Num::F(x) => f(x),
        }
    }
    pub fn signed(self) -> String {
        match self {
            Num::I(i) => is(i),
            Num::F(x) => fs(x),
        }
    }
    pub fn add(self, o: Num) -> Num {
        match (self, o) {
            (Num::I(a), Num::I(b)) => Num::I(a + b),
            _ => Num::F(self.v() + o.v()),
        }
    }
    pub fn sub(self, o: Num) -> Num {
        match (self, o) {
            (Num::I(a), Num::I(b)) => Num::I(a - b),
            _ => Num::F(self.v() - o.v()),
        }
    }
    pub fn mul(self, o: Num) -> Num {
        match (self, o) {
            (Num::I(a), Num::I(b)) => Num::I(a * b),
            _ => Num::F(self.v() * o.v()),
        }
    }
    /// Python `/` (always a float)
    pub fn div(self, o: Num) -> Num {
        Num::F(self.v() / o.v())
    }
    /// Python `//`
    pub fn floordiv(self, o: Num) -> Num {
        match (self, o) {
            (Num::I(a), Num::I(b)) => Num::I(floordiv(a, b)),
            _ => Num::F((self.v() / o.v()).floor()),
        }
    }
    pub fn neg(self) -> Num {
        match self {
            Num::I(a) => Num::I(-a),
            Num::F(x) => Num::F(-x),
        }
    }
}

impl std::fmt::Display for Num {
    fn fmt(&self, fm: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        fm.write_str(&self.s())
    }
}

/// Python `a // b` for ints
pub fn floordiv(a: i64, b: i64) -> i64 {
    let q = a / b;
    if (a % b != 0) && ((a < 0) != (b < 0)) { q - 1 } else { q }
}

/// Python's `int(x)` (truncate toward zero)
pub fn int(x: f64) -> i64 {
    x.trunc() as i64
}

/// Python's `round(x)` (half to even), returns an int
pub fn round(x: f64) -> i64 {
    let r = x.round();
    if (x - x.trunc()).abs() == 0.5 {
        let t = x.trunc();
        if (t as i64) % 2 == 0 { t as i64 } else { r as i64 }
    } else {
        r as i64
    }
}

/// Python `str(bool)`
pub fn b(x: bool) -> &'static str {
    if x { "True" } else { "False" }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn floats() {
        assert_eq!(f(1.0), "1.0");
        assert_eq!(f(120.00000000000001), "120.00000000000001");
        assert_eq!(f(0.1), "0.1");
        assert_eq!(f(1e-05), "1e-05");
        assert_eq!(f(1e16), "1e+16");
        assert_eq!(f(12345.6789), "12345.6789");
        assert_eq!(f(-2.5), "-2.5");
        assert_eq!(f(157.41 * 1.2), "188.892");
        assert_eq!(f(0.0001), "0.0001");
        assert_eq!(fs(1.0), "+1.0");
        assert_eq!(fx(2.5, 0), "2");
        assert_eq!(fx(-2.5, 0), "-2");
        assert_eq!(fx(12345.6789, 2), "12345.68");
        assert_eq!(fx(188.892, 0), "189");
        assert_eq!(is(5), "+5");
        assert_eq!(round(2.5), 2);
        assert_eq!(round(3.5), 4);
        assert_eq!(round(-2.5), -2);
    }
}

/// Python's `str.splitlines()`
pub fn splitlines(s: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                out.push(std::mem::take(&mut cur));
            }
            '\n' | '\x0b' | '\x0c' | '\x1c' | '\x1d' | '\x1e' | '\u{85}' | '\u{2028}' | '\u{2029}' => {
                out.push(std::mem::take(&mut cur))
            }
            _ => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Python's `str.split()` with no arguments
pub fn split_ws(s: &str) -> Vec<String> {
    s.split_whitespace().map(|x| x.to_string()).collect()
}

/// Python `repr()` of a str
pub fn repr_str(s: &str) -> String {
    let quote = if s.contains('\'') && !s.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c)
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// Python `repr()` of a list of str
pub fn repr_list(v: &[String]) -> String {
    format!("[{}]", v.iter().map(|s| repr_str(s)).collect::<Vec<_>>().join(", "))
}
