//! `core/ai/report/book/BookMath.kt`: the book's small formula language as a tree, why an expression does not read, its words
//! on one line, and a formula set on the grid.
//!
//! Parity lanes: `guide-style` for the reading, `guide-drawings` for what is set.

use super::book_grid::{self, Type};
use super::ink::{Seg, Shape};
use super::pen::{INK, Pen};
use crate::ai::{text_of, units};
use crate::kotlin;
use crate::layout::{max, narrow};

/// `BookMath.Node`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Node {
    /// Words and numbers as written, the writer's ASCII signs as the book's.
    Words(String),
    /// Nodes one after another.
    Row(Vec<Node>),
    /// `frac(a, b)`.
    Frac(Box<Node>, Box<Node>),
    /// `binom(n, k)`.
    Binom(Box<Node>, Box<Node>),
    /// `sum(lower, upper, body)`.
    Sum(Box<Node>, Box<Node>, Box<Node>),
    /// `sub(x, i)`.
    Sub(Box<Node>, Box<Node>),
}

/// `BookMath.Fault`: why an expression did not read, and where, from 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    /// Why, in words.
    pub message: String,
    /// The column.
    pub at: usize,
}

/// `BookMath.FUNCTIONS`, with how many parts each takes.
const FUNCTIONS: &[(&str, usize)] = &[("frac", 2), ("binom", 2), ("sum", 3), ("sub", 2)];

/// The deepest nesting read. Kotlin runs out of its stack some way past this; the port says so before it does.
const DEPTH: usize = 300;

const OPEN: u16 = 0x28;
const CLOSE: u16 = 0x29;
const COMMA: u16 = 0x2c;
const SPACE: u16 = 0x20;

struct Parser {
    s: Vec<u16>,
    i: usize,
    depth: usize,
}

fn fault(message: String, at: usize) -> Fault {
    Fault { message, at }
}

impl Parser {
    /// The function whose name and bracket start here, a letter before them ruling it out.
    fn function(&self) -> Option<(&'static str, usize)> {
        if self.i > 0 && kotlin::is_letter_code_point(u32::from(self.s[self.i - 1])) {
            return None;
        }
        FUNCTIONS.iter().copied().find(|(name, _)| {
            let word: Vec<u16> = name.encode_utf16().chain([OPEN]).collect();
            self.s[self.i..].starts_with(&word)
        })
    }

    /// A run of items until a top-level comma or bracket closes it; at the `top`, until the end.
    fn row(&mut self, top: bool) -> Result<Node, Fault> {
        self.depth += 1;
        if self.depth > DEPTH {
            return Err(fault(format!("The formula nests past {DEPTH} at column {}.", self.i + 1), self.i + 1));
        }
        let mut items: Vec<Node> = Vec::new();
        let mut words: Vec<u16> = Vec::new();
        let flush = |items: &mut Vec<Node>, words: &mut Vec<u16>| {
            if !words.is_empty() {
                items.push(Node::Words(symbols(&text_of(words))));
                words.clear();
            }
        };
        while let Some(&c) = self.s.get(self.i) {
            if !top && (c == CLOSE || (c == COMMA && !self.thousands(self.i))) {
                break;
            }
            if let Some((name, want)) = self.function() {
                flush(&mut items, &mut words);
                items.push(self.call(name, want)?);
                continue;
            }
            if c == OPEN {
                flush(&mut items, &mut words);
                let at = self.i;
                self.i += 1;
                let inner = self.row(false)?;
                if self.s.get(self.i) != Some(&CLOSE) {
                    return Err(fault(format!("\"(\" at column {} is never closed.", at + 1), at + 1));
                }
                self.i += 1;
                items.push(Node::Words("(".to_string()));
                items.push(inner);
                items.push(Node::Words(")".to_string()));
                continue;
            }
            words.push(c);
            self.i += 1;
        }
        flush(&mut items, &mut words);
        self.depth -= 1;
        Ok(if items.len() == 1 { items.remove(0) } else { Node::Row(items) })
    }

    fn call(&mut self, name: &str, want: usize) -> Result<Node, Fault> {
        let at = self.i;
        self.i += name.len() + 1;
        let mut args: Vec<Node> = Vec::new();
        loop {
            args.push(self.row(false)?);
            match self.s.get(self.i) {
                None => return Err(fault(format!("{name}( at column {} is never closed.", at + 1), at + 1)),
                Some(&CLOSE) => {
                    self.i += 1;
                    break;
                }
                Some(_) => {
                    self.i += 1;
                    while self.s.get(self.i) == Some(&SPACE) {
                        self.i += 1;
                    }
                }
            }
        }
        if args.len() != want {
            let words =
                format!("{name}( at column {} takes {want} parts, separated by \", \"; it has {}.", at + 1, args.len());
            return Err(fault(words, at + 1));
        }
        let mut parts = args.into_iter().map(Box::new);
        let mut next = || parts.next().ok_or_else(|| fault("a part".to_string(), at + 1));
        Ok(match name {
            "frac" => Node::Frac(next()?, next()?),
            "binom" => Node::Binom(next()?, next()?),
            "sum" => Node::Sum(next()?, next()?, next()?),
            _ => Node::Sub(next()?, next()?),
        })
    }

    /// Whether the comma at `at` is a thousands mark: a digit before it, exactly three after it.
    fn thousands(&self, at: usize) -> bool {
        let digit = |k: usize| self.s.get(k).is_some_and(|u| kotlin::is_digit(*u));
        at > 0 && digit(at - 1) && (1..=3).all(|k| digit(at + k)) && !digit(at + 4)
    }
}

/// `BookMath.parse(text)`.
///
/// # Errors
///
/// The expression does not read.
pub fn parse(text: &str) -> Result<Node, Fault> {
    let mut p = Parser { s: units(text), i: 0, depth: 0 };
    let node = p.row(true)?;
    if p.i < p.s.len() {
        return Err(fault(format!("A \")\" or \",\" with nothing open at column {}.", p.i + 1), p.i + 1));
    }
    Ok(node)
}

/// `BookMath.check(text)`: why an expression does not read, or none.
#[must_use]
pub fn check(text: &str) -> Option<String> {
    parse(text).err().map(|f| f.message)
}

/// `BookMath.symbols(t)`: the writer's ASCII as the book's signs.
#[must_use]
pub fn symbols(t: &str) -> String {
    let signed = t
        .replace(">=", "\u{2265}")
        .replace("<=", "\u{2264}")
        .replace("~=", "\u{2248}")
        .replace("!=", "\u{2260}")
        .replace(" - ", " \u{2212} ")
        .replace('*', "\u{d7}");
    match signed.strip_prefix("- ") {
        Some(rest) => format!("\u{2212} {rest}"),
        None => signed,
    }
}

/// The words of a node with no structure.
fn flat(n: &Node) -> String {
    match n {
        Node::Words(text) => text.clone(),
        Node::Row(items) => items.iter().map(flat).collect(),
        Node::Frac(num, den) => format!("{}/{}", flat(num), flat(den)),
        Node::Binom(n, k) => format!("C({}, {})", flat(n), flat(k)),
        Node::Sum(_, _, body) => format!("\u{3a3} {}", flat(body)),
        Node::Sub(base, index) => format!("{}{}", flat(base), flat(index)),
    }
}

/// `BookMath.plain(text)`: the formula on one line of words, for where it cannot be set.
#[must_use]
pub fn plain(text: &str) -> String {
    parse(text).map_or_else(|_| symbols(text), |n| flat(&n))
}

// ---- set on the grid ---------------------------------------------------------------------------------------------------

/// `BookMath.Box`: a node laid out round its axis, the line a fraction's bar and a minus sign stand on.
#[derive(Debug, Clone, PartialEq)]
pub struct MathBox {
    /// Its width.
    pub w: f32,
    /// How far above the axis it reaches.
    pub up: f32,
    /// How far below.
    pub down: f32,
    drawn: Drawn,
}

#[derive(Debug, Clone, PartialEq)]
enum Drawn {
    Words(String, Type),
    Row(Vec<MathBox>),
    /// The two, and each one's axis from the bar.
    Frac([Box<MathBox>; 2], [f32; 2]),
    /// The two, each one's axis, and the wider's width.
    Binom([Box<MathBox>; 2], [f32; 2], f32),
    /// The sign, what stands under it and over it, and what is summed.
    Sum([Box<MathBox>; 4], f32),
    Sub([Box<MathBox>; 2]),
}

const PAD: f32 = 3.0;
const BRACKET: f32 = 7.0;
/// Between a sum's sign and what is summed.
const GAP: f32 = 4.0;

fn up8(v: f32) -> f32 {
    (v / 8.0 - 1e-3).ceil() * 8.0
}

fn words(pen: &Pen, text: &str, kind: Type) -> MathBox {
    let w = pen.face(kind).width(text, kind.size, pen.tracking(kind));
    MathBox { w, up: 8.0, down: 8.0, drawn: Drawn::Words(text.to_string(), kind) }
}

/// `box(pen, n)`.
#[must_use]
pub fn laid(pen: &Pen, n: &Node) -> MathBox {
    let label = pen.grid.scale.label;
    let part = |n: &Node| Box::new(laid(pen, n));
    match n {
        Node::Words(text) => words(pen, text, pen.grid.scale.body),
        Node::Row(items) => row(pen, items),
        Node::Frac(num, den) => {
            let (num, den) = (part(num), part(den));
            // The denominator's capital at least 8 under the bar; a bracket may come to 7 under it.
            let axes = [up8(num.down + 8.0), up8(den.up + 6.0)];
            let w = max(num.w, den.w) + 2.0 * PAD;
            MathBox { w, up: axes[0] + num.up, down: axes[1] + den.down, drawn: Drawn::Frac([num, den], axes) }
        }
        Node::Binom(top, bottom) => {
            let (top, bottom) = (part(top), part(bottom));
            let axes = [up8(max(8.0, top.down)), up8(max(16.0, bottom.up + 8.0))];
            let inner = max(top.w, bottom.w);
            // The brackets reach a little past the numbers, and the box holds them.
            let (up, down) = (axes[0] + top.up + 2.0, axes[1] + bottom.down);
            let w = inner + 2.0 * BRACKET + 2.0;
            MathBox { w, up, down, drawn: Drawn::Binom([top, bottom], axes, inner) }
        }
        Node::Sum(lower, upper, body) => {
            let sign = Box::new(words(pen, "\u{3a3}", pen.grid.scale.big));
            let (low, high) = (Box::new(words(pen, &flat(lower), label)), Box::new(words(pen, &flat(upper), label)));
            let body = part(body);
            let col = max(max(sign.w, low.w), high.w);
            let (up, down) = (max(24.0, body.up), max(32.0, body.down));
            MathBox { w: col + GAP + body.w, up, down, drawn: Drawn::Sum([sign, low, high, body], col) }
        }
        Node::Sub(base, index) => {
            let base = part(base);
            let index = Box::new(words(pen, &flat(index), label));
            let (up, down) = (base.up, max(base.down, 16.0));
            MathBox { w: base.w + index.w + 1.0, up, down, drawn: Drawn::Sub([base, index]) }
        }
    }
}

fn row(pen: &Pen, items: &[Node]) -> MathBox {
    let parts: Vec<MathBox> = items.iter().map(|n| laid(pen, n)).collect();
    let w = narrow(parts.iter().fold(0.0, |sum, p| sum + f64::from(p.w)));
    let most = |of: &dyn Fn(&MathBox) -> f32| parts.iter().map(of).reduce(max).unwrap_or(8.0);
    MathBox { w, up: most(&|p| p.up), down: most(&|p| p.down), drawn: Drawn::Row(parts) }
}

impl MathBox {
    /// `draw(pen, x, y)`: its left at `x`, its axis at `y`.
    pub fn draw(&self, pen: &mut Pen, x: f32, y: f32) {
        match &self.drawn {
            Drawn::Words(text, kind) => {
                let base = y - 8.0 + pen.face(*kind).cap_height(kind.size);
                let tracking = pen.tracking(*kind);
                pen.ink.text(kind.weight, kind.size, (x, base), text, INK, tracking);
            }
            Drawn::Row(parts) => {
                let mut at = x;
                for part in parts {
                    part.draw(pen, at, y);
                    at += part.w;
                }
            }
            Drawn::Frac([num, den], axes) => {
                num.draw(pen, x + (self.w - num.w) / 2.0, y - axes[0]);
                den.draw(pen, x + (self.w - den.w) / 2.0, y + axes[1]);
                pen.ink.line((x + 1.0, y), (x + self.w - 1.0, y), INK, 1.0);
            }
            Drawn::Binom([top, bottom], axes, inner) => {
                top.draw(pen, x + BRACKET + 1.0 + (inner - top.w) / 2.0, y - axes[0]);
                bottom.draw(pen, x + BRACKET + 1.0 + (inner - bottom.w) / 2.0, y + axes[1]);
                let (from, to) = (y - self.up + 1.0, y + self.down - 1.0);
                bracket(pen, x + BRACKET - 1.5, from, to, true);
                bracket(pen, x + self.w - BRACKET + 1.5, from, to, false);
            }
            Drawn::Sum([sign, low, high, body], col) => {
                high.draw(pen, x + (col - high.w) / 2.0, y - 16.0);
                sign.draw(pen, x + (col - sign.w) / 2.0, y);
                low.draw(pen, x + (col - low.w) / 2.0, y + 24.0);
                body.draw(pen, x + col + GAP, y);
            }
            Drawn::Sub([base, index]) => {
                base.draw(pen, x, y);
                index.draw(pen, x + base.w + 1.0, y + 8.0);
            }
        }
    }
}

/// A tall round bracket, its belly toward the outside.
fn bracket(pen: &mut Pen, x: f32, top: f32, bottom: f32, left: bool) {
    let bow = if left { -4.5 } else { 4.5 };
    let h = bottom - top;
    let curve = Seg::Curve([x + bow, top + h * 0.25, x + bow, bottom - h * 0.25, x, bottom]);
    pen.ink.stroke(Shape { segs: vec![Seg::Move(x, top), curve] }, INK, 1.1, None, true);
}

/// `BookMath.SIGNS`: where a formula too wide may break, before each of these at its top level.
const SIGNS: &[&str] = &[" = ", " + ", " \u{2212} ", " \u{2248} "];

/// The pieces between a formula's top-level signs, each starting with its sign; the first is what stands before any.
fn pieces(items: &[Node]) -> Vec<Vec<Node>> {
    let mut out: Vec<Vec<Node>> = Vec::new();
    let mut piece: Vec<Node> = Vec::new();
    for item in items {
        let Node::Words(text) = item else {
            piece.push(item.clone());
            continue;
        };
        let mut rest = text.as_str();
        // Of two signs at one place, the first of the list: they never share one.
        while let Some((k, sign)) = SIGNS.iter().filter_map(|s| rest.find(s).map(|k| (k, *s))).min_by_key(|(k, _)| *k) {
            if k > 0 {
                piece.push(Node::Words(format!("{} ", &rest[..k])));
            }
            out.push(std::mem::replace(&mut piece, vec![Node::Words(format!("{} ", kotlin::trim(sign)))]));
            rest = &rest[k + sign.len()..];
        }
        if !rest.is_empty() {
            piece.push(Node::Words(rest.to_string()));
        }
    }
    out.push(piece);
    out
}

/// `rows(pen, text, room)`: the whole formula, or broken at its signs under its first "="; none when a piece is still too
/// wide, or it does not read (where Kotlin throws the reason).
///
/// # Errors
///
/// The expression does not read.
pub fn rows(pen: &Pen, text: &str, room: f32) -> Result<Option<Vec<(MathBox, f32)>>, Fault> {
    let n = parse(text)?;
    let whole = laid(pen, &n);
    if whole.w <= room {
        return Ok(Some(vec![(whole, 0.0)]));
    }
    let Node::Row(items) = &n else { return Ok(None) };
    let pieces = pieces(items);
    if pieces.len() < 2 {
        return Ok(None);
    }
    let equals = |p: &Vec<Node>| matches!(p.first(), Some(Node::Words(t)) if t.starts_with('='));
    let first = pieces.iter().position(equals).filter(|i| *i > 0).unwrap_or(1);
    let mut line: Vec<Node> = pieces[..first].concat();
    let under = row(pen, &line).w;
    let mut out: Vec<(MathBox, f32)> = Vec::new();
    let mut x = 0.0;
    for piece in &pieces[first..] {
        let trial: Vec<Node> = line.iter().chain(piece).cloned().collect();
        if !line.is_empty() && x + row(pen, &trial).w > room {
            out.push((row(pen, &line), x));
            line.clone_from(piece);
            x = under;
        } else {
            line = trial;
        }
    }
    if !line.is_empty() {
        out.push((row(pen, &line), x));
    }
    Ok(out.iter().all(|(b, at)| at + b.w <= room + 0.01).then_some(out))
}

/// `set(pen, text, x, lineTop, room)`: the height it took, or none when it does not fit.
///
/// # Errors
///
/// The expression does not read.
pub fn set(pen: &mut Pen, text: &str, x: f32, line_top: f32, room: f32) -> Result<Option<f32>, Fault> {
    let Some(rows) = rows(pen, text, room)? else { return Ok(None) };
    let mut y = line_top;
    pen.group("math", |pen| {
        for (i, (b, dx)) in rows.iter().enumerate() {
            if i > 0 {
                y += 8.0;
            }
            let axis = y + up8(b.up);
            b.draw(pen, x + dx, axis);
            y = axis + b.down;
        }
    });
    // Words hang from the next line by their capital: 8 under the last descender.
    let lines = pen.grid.lines_of(y - line_top + 8.0);
    Ok(Some(crate::layout::float(lines) * pen.grid.line()))
}

/// `fitsPhone(pen, text)`.
///
/// # Errors
///
/// The expression does not read.
pub fn fits_phone(pen: &Pen, text: &str) -> Result<bool, Fault> {
    Ok(rows(pen, text, book_grid::PHONE.span(5))?.is_some())
}

#[cfg(test)]
mod tests {
    use super::{DEPTH, parse};

    /// The port's own limit, which Kotlin has no answer for: it goes on until its stack runs out.
    #[test]
    fn nesting_past_the_limit_is_a_fault_at_its_column() {
        // The whole formula is the first row, each bracket one more.
        let nested = |n: usize| format!("{}x{}", "(".repeat(n), ")".repeat(n));
        assert!(parse(&nested(DEPTH - 1)).is_ok());
        assert_eq!(parse(&nested(DEPTH)).map_err(|f| f.at), Err(DEPTH + 1));
    }
}
