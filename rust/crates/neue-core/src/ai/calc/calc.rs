//! `core/ai/calc/Calc.kt`: the calculator Ai can hand arithmetic to, a recursive-descent parser over a closed grammar
//! with deck maths built in (`atleast(40,3,5,1)` is the chance of at least one of three copies in a five-card hand).
//!
//! The grammar, loosest first: `+ -`, then `* /`, then unary minus, then `^` (right associative, so `2^3^2` is 512 and
//! `-2^2` is -4), then a postfix `%` that divides by a hundred. Input is capped in length and nesting, and every error
//! is a sentence a person can act on ("Expected ) at 7").
//!
//! As Kotlin reads it: positions and the length cap count UTF-16 units; a digit, a letter and white space are the JVM's
//! (any script's decimal digit starts a number, which then fails to read as one); `min` and `max` are `Math.min` and
//! `Math.max`, so a NaN wins and -0 is below 0; `round` inside `format` is `Math.rint`, ties to even.
//!
//! Parity lane: `ai-calc`.

use std::f64::consts::{E, PI};

use crate::everywhere;
use crate::kotlin;
use crate::layout::double_to_int;

use super::super::double_to_long;

/// The longest expression read, in UTF-16 units.
pub const MAX_LENGTH: usize = 500;

/// The deepest nesting read.
pub const MAX_DEPTH: i32 = 64;

/// The loops of the deck functions count one by one: past this they would run for ever (1.0.97, the red team).
pub const LARGEST: f64 = 10_000_000.0;

const FUNCTIONS: &[&str] =
    &["c", "choose", "fact", "hypergeo", "atleast", "atmost", "min", "max", "round", "sqrt", "ln", "log10"];

/// `Calc.eval(expr)`: the expression's value, or why it has none, in words.
///
/// # Errors
///
/// The expression is too long, blank, does not parse, calls a function wrongly, or is not a finite real number.
pub fn eval(expr: &str) -> Result<f64, String> {
    read(expr).map(|(value, _)| value)
}

/// Whether `expr` puts nothing together: a number by itself, with a sign, in brackets, as a percentage, rounded or picked out of others. What
/// does not read is not known to be bare: a sum kept with a key withheld from it is one.
#[must_use]
pub fn bare(expr: &str) -> bool {
    read(expr).is_ok_and(|(_, worked)| !worked)
}

/// The value, and whether anything was worked out on the way to it.
fn read(expr: &str) -> Result<(f64, bool), String> {
    if kotlin::length(expr) > MAX_LENGTH {
        return Err(format!("Expression is too long ({MAX_LENGTH} characters at most)"));
    }
    if kotlin::is_blank(expr) {
        return Err("Empty expression".to_string());
    }
    let mut parser = Parser { src: expr.encode_utf16().collect(), pos: 0, depth: 0, worked: false };
    let value = parser.parse()?;
    if value.is_nan() {
        Err("Not a real number".to_string())
    } else if value.is_infinite() {
        Err("Result is too large".to_string())
    } else {
        Ok((value, parser.worked))
    }
}

/// `Calc.format(x)`: a number as a person reads it, at most six significant digits, no trailing zeros, no exponent
/// unless it is huge or tiny; a whole number below 10^15 in full.
#[must_use]
#[allow(clippy::float_cmp)] // Kotlin's `==` on doubles: `a == floor(a)` is whether `a` is whole.
pub fn format(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity" } else { "-Infinity" }.to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    let sign = if x < 0.0 { "-" } else { "" };
    let a = x.abs();
    if a < 1e15 && a == a.floor() {
        return format!("{sign}{}", double_to_long(a));
    }
    let exp = double_to_int(everywhere::log10(a).floor());
    if (-5..=14).contains(&exp) {
        let decimals = (5 - exp).max(0);
        let scaled = double_to_long((a * pow10(f64::from(decimals))).round_ties_even());
        let text = fixed(scaled, decimals);
        return if text == "0" { "0".to_string() } else { format!("{sign}{text}") };
    }
    // Scientific: a mantissa of six significant digits and a power of ten.
    let mut e = exp;
    let mut m = double_to_long((a / pow10(f64::from(e)) * 1e5).round_ties_even());
    if m >= 1_000_000 {
        m /= 10;
        e += 1;
    }
    format!("{sign}{}e{e}", fixed(m, 5))
}

/// `10.0.pow(n)`: Java's `Math.pow` gives a power of ten exactly whenever the power is a double, which is up to 10^22;
/// those are made by multiplying, which is exact, and the rest are [`everywhere`]'s.
#[allow(clippy::float_cmp)] // Whether the power is whole, exactly.
fn pow10(n: f64) -> f64 {
    if (0.0..=22.0).contains(&n) && n == n.floor() {
        let mut out = 1.0;
        let mut i = 0.0;
        while i < n {
            out *= 10.0;
            i += 1.0;
        }
        out
    } else {
        everywhere::pow(10.0, n)
    }
}

/// `digits` written with `decimals` of them after a point, trailing zeros dropped.
fn fixed(digits: i64, decimals: i32) -> String {
    if decimals == 0 {
        return digits.to_string();
    }
    let width = usize::try_from(decimals).unwrap_or(0);
    let s = format!("{digits:0>w$}", w = width + 1);
    let cut = s.len() - width;
    let whole = &s[..cut];
    let frac = s[cut..].trim_end_matches('0');
    if frac.is_empty() { whole.to_string() } else { format!("{whole}.{frac}") }
}

/// Java's `Math.min`: a NaN wins, and -0 is below 0.
fn min_of(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && b.is_sign_negative() {
        return b;
    }
    if a <= b { a } else { b }
}

/// Java's `Math.max`: a NaN wins, and 0 is above -0.
fn max_of(a: f64, b: f64) -> f64 {
    if a.is_nan() {
        return a;
    }
    if a == 0.0 && b == 0.0 && a.is_sign_negative() {
        return b;
    }
    if a >= b { a } else { b }
}

/// `Double.coerceIn(0.0, 1.0)`: a NaN passes.
fn coerce_unit(p: f64) -> f64 {
    p.clamp(0.0, 1.0)
}

fn too_large(n: f64) -> Result<(), String> {
    if !n.is_finite() || n > LARGEST {
        return Err(format!("{} is too large to count: at most {}", double_to_long(n), double_to_long(LARGEST)));
    }
    Ok(())
}

/// `Calc.choose(n, k)`: n choose k by the multiplicative formula, rounded while it is below 10^15.
///
/// # Errors
///
/// `n` is not finite or past [`LARGEST`].
pub fn choose(n: f64, k: f64) -> Result<f64, String> {
    if k < 0.0 || k > n {
        return Ok(0.0);
    }
    too_large(n)?;
    let kk = double_to_int(min_of(k, n - k));
    let mut r = 1.0;
    for i in 1..=kk {
        r = r * (n - f64::from(kk) + f64::from(i)) / f64::from(i);
    }
    // The running product is whole at every step; rounding sheds the float error.
    Ok(if r < 1e15 { r.round_ties_even() } else { r })
}

/// `Calc.hypergeo(total, successes, n, k)`: the chance of exactly `k` successes drawing `n`.
///
/// # Errors
///
/// A count past [`LARGEST`], as [`choose`] says.
pub fn hypergeo(total: f64, successes: f64, n: f64, k: f64) -> Result<f64, String> {
    if k < 0.0 || k > n || k > successes || n - k > total - successes {
        return Ok(0.0);
    }
    Ok(choose(successes, k)? * choose(total - successes, n - k)? / choose(total, n)?)
}

/// `Calc.atLeast(total, successes, n, k)`.
///
/// # Errors
///
/// `total` or `n` past [`LARGEST`].
pub fn at_least(total: f64, successes: f64, n: f64, k: f64) -> Result<f64, String> {
    too_large(total)?;
    too_large(n)?;
    let mut p = 0.0;
    let mut i = max_of(k, 0.0);
    while i <= min_of(n, successes) {
        p += hypergeo(total, successes, n, i)?;
        i += 1.0;
    }
    Ok(coerce_unit(p))
}

/// `Calc.atMost(total, successes, n, k)`.
///
/// # Errors
///
/// `total` or `n` past [`LARGEST`].
pub fn at_most(total: f64, successes: f64, n: f64, k: f64) -> Result<f64, String> {
    too_large(total)?;
    too_large(n)?;
    let mut p = 0.0;
    let mut i = 0.0;
    while i <= min_of(k, n) {
        p += hypergeo(total, successes, n, i)?;
        i += 1.0;
    }
    Ok(coerce_unit(p))
}

/// A UTF-16 unit as Kotlin's `"$c"` writes it; half of a pair, which a Rust string cannot hold, as `?`.
fn unit_text(unit: u16) -> String {
    char::from_u32(u32::from(unit)).map_or_else(|| "?".to_string(), String::from)
}

/// `Char.isLetter()`: a letter is a letter or a digit that is not a decimal digit, the two being apart in Unicode.
fn is_letter(unit: u16) -> bool {
    kotlin::is_letter_or_digit(unit) && !kotlin::is_digit(unit)
}

const fn unit(b: u8) -> u16 {
    // An ASCII byte is its own UTF-16 unit.
    u16::from_be_bytes([0, b])
}

type Step = Result<f64, String>;

struct Parser {
    src: Vec<u16>,
    pos: usize,
    depth: i32,
    /// Whether two numbers were put together, or one changed by a function.
    worked: bool,
}

impl Parser {
    fn at(&self, i: usize) -> Option<u16> {
        self.src.get(i).copied()
    }

    fn parse(&mut self) -> Step {
        let v = self.expression()?;
        self.skip();
        if let Some(c) = self.at(self.pos) {
            return Err(format!("Unexpected '{}' at {}", unit_text(c), self.pos + 1));
        }
        Ok(v)
    }

    fn skip(&mut self) {
        while self.at(self.pos).is_some_and(kotlin::is_whitespace) {
            self.pos += 1;
        }
    }

    /// The next unit after white space, with the common typographic signs read as ASCII.
    fn peek(&mut self) -> Option<u16> {
        self.skip();
        let c = self.at(self.pos)?;
        Some(match c {
            0x00d7 => unit(b'*'),
            0x00f7 => unit(b'/'),
            0x2212 => unit(b'-'),
            other => other,
        })
    }

    fn nested(&mut self, block: fn(&mut Self) -> Step) -> Step {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err("Expression is nested too deeply".to_string());
        }
        let out = block(self);
        self.depth -= 1;
        out
    }

    fn expression(&mut self) -> Step {
        self.nested(Self::sum)
    }

    fn sum(&mut self) -> Step {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some(c) if c == unit(b'+') => {
                    self.pos += 1;
                    v += self.term()?;
                    self.worked = true;
                }
                Some(c) if c == unit(b'-') => {
                    self.pos += 1;
                    v -= self.term()?;
                    self.worked = true;
                }
                _ => return Ok(v),
            }
        }
    }

    fn term(&mut self) -> Step {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some(c) if c == unit(b'*') => {
                    self.pos += 1;
                    v *= self.unary()?;
                    self.worked = true;
                }
                Some(c) if c == unit(b'/') => {
                    self.pos += 1;
                    let d = self.unary()?;
                    if d == 0.0 {
                        return Err("Division by zero".to_string());
                    }
                    v /= d;
                    self.worked = true;
                }
                _ => return Ok(v),
            }
        }
    }

    fn unary(&mut self) -> Step {
        self.nested(|p| match p.peek() {
            Some(c) if c == unit(b'-') => {
                p.pos += 1;
                Ok(-p.unary()?)
            }
            Some(c) if c == unit(b'+') => {
                p.pos += 1;
                p.unary()
            }
            _ => p.power(),
        })
    }

    fn power(&mut self) -> Step {
        let base = self.postfix()?;
        if self.peek() == Some(unit(b'^')) {
            self.pos += 1;
            // The exponent is a unary, so 2^-1 works and 2^3^2 groups to the right.
            let exponent = self.unary()?;
            if base == 0.0 && exponent < 0.0 {
                return Err("Division by zero".to_string());
            }
            self.worked = true;
            return Ok(everywhere::pow(base, exponent));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Step {
        let mut v = self.primary()?;
        while self.peek() == Some(unit(b'%')) {
            self.pos += 1;
            v /= 100.0;
        }
        Ok(v)
    }

    fn primary(&mut self) -> Step {
        let c = self.peek().ok_or_else(|| "Expression ends too soon".to_string())?;
        if c == unit(b'(') {
            self.pos += 1;
            let v = self.expression()?;
            self.expect(b')')?;
            Ok(v)
        } else if kotlin::is_digit(c) || c == unit(b'.') {
            self.number()
        } else if is_letter(c) {
            self.call()
        } else {
            Err(format!("Unexpected '{}' at {}", unit_text(c), self.pos + 1))
        }
    }

    fn expect(&mut self, c: u8) -> Result<(), String> {
        if self.peek() != Some(unit(c)) {
            return Err(format!("Expected {} at {}", char::from(c), self.pos + 1));
        }
        self.pos += 1;
        Ok(())
    }

    fn digit_at(&self, i: usize) -> bool {
        self.at(i).is_some_and(kotlin::is_digit)
    }

    fn number(&mut self) -> Step {
        let start = self.pos;
        while self.digit_at(self.pos) || self.at(self.pos) == Some(unit(b'.')) {
            self.pos += 1;
        }
        if matches!(self.at(self.pos), Some(c) if c == unit(b'e') || c == unit(b'E')) {
            let mut p = self.pos + 1;
            if matches!(self.at(p), Some(c) if c == unit(b'+') || c == unit(b'-')) {
                p += 1;
            }
            if self.digit_at(p) {
                self.pos = p;
                while self.digit_at(self.pos) {
                    self.pos += 1;
                }
            }
        }
        let text = String::from_utf16_lossy(&self.src[start..self.pos]);
        kotlin::to_double_or_null(&text).ok_or_else(|| format!("Bad number '{text}' at {}", start + 1))
    }

    fn call(&mut self) -> Step {
        let start = self.pos;
        while self.at(self.pos).is_some_and(|c| kotlin::is_letter_or_digit(c) || c == unit(b'_')) {
            self.pos += 1;
        }
        let name = String::from_utf16_lossy(&self.src[start..self.pos]);
        let key = kotlin::lowercase(&name);
        if self.peek() != Some(unit(b'(')) {
            return match key.as_str() {
                "pi" => Ok(PI),
                "e" => Ok(E),
                _ if FUNCTIONS.contains(&key.as_str()) => Err(format!("Expected ( after {name} at {}", self.pos + 1)),
                _ => Err(format!("Unknown name {name}")),
            };
        }
        if !FUNCTIONS.contains(&key.as_str()) {
            return Err(format!("Unknown function {name}"));
        }
        self.pos += 1;
        let mut args = Vec::new();
        if self.peek() != Some(unit(b')')) {
            args.push(self.expression()?);
            while self.peek() == Some(unit(b',')) {
                self.pos += 1;
                args.push(self.expression()?);
            }
        }
        self.expect(b')')?;
        self.worked |= !["min", "max", "round"].contains(&key.as_str());
        apply(&name, &key, &args)
    }
}

fn arity(name: &str, a: &[f64], n: usize) -> Result<(), String> {
    if a.len() == n {
        Ok(())
    } else {
        Err(format!("{name} takes {n} argument{}, not {}", if n == 1 { "" } else { "s" }, a.len()))
    }
}

#[allow(clippy::float_cmp)] // Kotlin's `x != floor(x)`: a NaN is not whole either.
fn whole(name: &str, x: f64, what: &str) -> Step {
    if x != x.floor() || x < 0.0 {
        return Err(format!("{name} needs {what} to be a whole number of 0 or more"));
    }
    if x > 1_000_000.0 {
        return Err(format!("{name}: {what} is too large"));
    }
    Ok(x)
}

fn deck(name: &str, a: &[f64]) -> Result<(), String> {
    arity(name, a, 4)?;
    let total = whole(name, a[0], "the deck size")?;
    let succ = whole(name, a[1], "the number of hits")?;
    let drawn = whole(name, a[2], "the number drawn")?;
    whole(name, a[3], "the count")?;
    if succ > total {
        return Err(format!("{name}: more hits ({}) than cards ({})", format(succ), format(total)));
    }
    if drawn > total {
        return Err(format!("{name}: drawing more ({}) than the deck holds ({})", format(drawn), format(total)));
    }
    Ok(())
}

#[allow(clippy::float_cmp)] // Kotlin's `digits != floor(digits)`.
fn apply(name: &str, key: &str, a: &[f64]) -> Step {
    match key {
        "c" | "choose" => {
            arity(name, a, 2)?;
            choose(whole(name, a[0], "n")?, whole(name, a[1], "k")?)
        }
        "fact" => {
            arity(name, a, 1)?;
            let n = whole(name, a[0], "n")?;
            if n > 170.0 {
                return Err("fact needs n of 170 or less".to_string());
            }
            let mut r = 1.0;
            for i in 2..=double_to_int(n) {
                r *= f64::from(i);
            }
            Ok(r)
        }
        "hypergeo" => {
            deck(name, a)?;
            hypergeo(a[0], a[1], a[2], a[3])
        }
        "atleast" => {
            deck(name, a)?;
            at_least(a[0], a[1], a[2], a[3])
        }
        "atmost" => {
            deck(name, a)?;
            at_most(a[0], a[1], a[2], a[3])
        }
        "min" => a.iter().copied().reduce(min_of).ok_or_else(|| "min needs at least one argument".to_string()),
        "max" => a.iter().copied().reduce(max_of).ok_or_else(|| "max needs at least one argument".to_string()),
        "round" => {
            if !(1..=2).contains(&a.len()) {
                return Err(format!("round takes 1 or 2 arguments, not {}", a.len()));
            }
            let digits = if a.len() == 2 { a[1] } else { 0.0 };
            if digits != digits.floor() || !(0.0..=12.0).contains(&digits) {
                return Err("round needs 0 to 12 digits".to_string());
            }
            let scale = pow10(digits);
            // Half away from zero, as a person rounds.
            let x = a[0];
            Ok((if x < 0.0 { -1.0 } else { 1.0 }) * (x.abs() * scale + 0.5).floor() / scale)
        }
        "sqrt" => {
            arity(name, a, 1)?;
            if a[0] < 0.0 {
                return Err("sqrt needs a number of 0 or more".to_string());
            }
            Ok(a[0].sqrt())
        }
        "ln" => {
            arity(name, a, 1)?;
            if a[0] <= 0.0 {
                return Err("ln needs a positive number".to_string());
            }
            Ok(everywhere::ln(a[0]))
        }
        "log10" => {
            arity(name, a, 1)?;
            if a[0] <= 0.0 {
                return Err("log10 needs a positive number".to_string());
            }
            Ok(everywhere::log10(a[0]))
        }
        _ => Err(format!("Unknown function {name}")),
    }
}
