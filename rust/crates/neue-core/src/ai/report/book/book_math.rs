//! `core/ai/report/book/BookMath.kt`, its reading half: the book's small formula language as a tree, why an expression
//! does not read, and its words on one line. Setting a formula on the grid is the layout's slice.
//!
//! Parity lane: `guide-style`.

use crate::ai::{text_of, units};
use crate::kotlin;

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
