//! `core/ai/code/Mutants.kt`: the app's own mutation rewriter: small, wrong changes to a package's `main`, each of which
//! its tests should catch. Text inside strings and comments is never touched. The changes are spread over the kinds, in
//! the code's order.
//!
//! Parity lane: `ai-code`.

use crate::ai::{text_of, units};
use crate::kotlin;

/// `COMPARISON`: `<` for `>=`, `==` for `!=` and so on.
pub const COMPARISON: &str = "comparison";
/// `BOUND`: a whole number moved by one.
pub const BOUND: &str = "bound";
/// `LOGIC`: `&&` for `||`.
pub const LOGIC: &str = "logic";
/// `CONSTANT`: a number replaced by 0, or by 1 when it was 0.
pub const CONSTANT: &str = "constant";
/// `BRANCH`: an `if` body emptied.
pub const BRANCH: &str = "branch";
/// `RETURN`: a returned value replaced by `null`.
pub const RETURN: &str = "return";

const FLIP: &[(&str, &str)] =
    &[("===", "!=="), ("!==", "==="), ("<=", ">"), (">=", "<"), ("==", "!="), ("!=", "=="), ("<", ">="), (">", "<=")];

/// `Mutants.Mutant`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mutant {
    /// `kind`.
    pub kind: &'static str,
    /// `at`: where it changes the code, in UTF-16 units.
    pub at: usize,
    /// `code`: the changed `main`.
    pub code: String,
    /// `words`.
    pub words: String,
}

fn unit(c: char) -> u16 {
    u16::try_from(u32::from(c)).unwrap_or(0)
}

/// Where `c` next stands in `src`, from `from`.
fn index_of(src: &[u16], c: char, from: usize) -> Option<usize> {
    src.get(from..).and_then(|rest| rest.iter().position(|u| *u == unit(c))).map(|i| from + i)
}

/// Whether `word` stands at `at`.
fn at_word(src: &[u16], at: usize, word: &str) -> bool {
    src.get(at..).is_some_and(|rest| rest.starts_with(&units(word)))
}

/// `codeMask(src)`: which units are code, not inside a string, a template or a comment.
fn code_mask(src: &[u16]) -> Vec<bool> {
    let mut m = vec![true; src.len()];
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        if at_word(src, i, "//") {
            while i < src.len() && src[i] != unit('\n') {
                m[i] = false;
                i += 1;
            }
        } else if at_word(src, i, "/*") {
            let end = (i + 2..src.len()).find(|k| at_word(src, *k, "*/")).map_or(src.len(), |k| k + 2);
            m[i..end].fill(false);
            i = end;
        } else if [unit('"'), unit('\''), unit('`')].contains(&c) {
            m[i] = false;
            i += 1;
            while i < src.len() && src[i] != c {
                if src[i] == unit('\\') {
                    m[i] = false;
                    i += 1;
                }
                if i < src.len() {
                    m[i] = false;
                }
                i += 1;
            }
            if i < src.len() {
                m[i] = false;
            }
            i += 1;
        } else {
            i += 1;
        }
    }
    m
}

struct Rewriter<'a> {
    src: &'a [u16],
    m: Vec<bool>,
    by_kind: Vec<(&'static str, Vec<Mutant>)>,
}

impl Rewriter<'_> {
    fn code(&self, at: usize, len: usize) -> bool {
        (at..at + len).all(|i| self.m.get(i).copied().unwrap_or(false))
    }

    fn is(&self, at: usize, c: char) -> bool {
        self.src.get(at) == Some(&unit(c))
    }

    /// Whether the unit before `i` is one of `of`.
    fn after(&self, i: usize, of: &str) -> bool {
        i > 0 && units(of).contains(&self.src[i - 1])
    }

    /// Whether the `word` at `i` stands alone, and is no part of a name.
    fn alone(&self, word: &str, i: usize) -> bool {
        let named = |c: u16| kotlin::is_letter_or_digit(c) || units("_$").contains(&c);
        at_word(self.src, i, word)
            && self.code(i, word.len())
            && !(i > 0 && named(self.src[i - 1]))
            && self.src.get(i + word.len()).is_some_and(|c| !named(*c))
    }

    /// Whether a number may begin at `i`: the unit before it is no letter or digit.
    fn begins(&self, i: usize) -> bool {
        i == 0 || !kotlin::is_letter_or_digit(self.src[i - 1])
    }

    fn text(&self, from: usize, to: usize) -> String {
        text_of(&self.src[from..to])
    }

    fn add(&mut self, kind: &'static str, at: usize, len: usize, with: &str, words: String) {
        let code = [&self.src[..at], &units(with), &self.src[at + len..]].concat();
        let made = Mutant { kind, at, code: text_of(&code), words };
        match self.by_kind.iter_mut().find(|(k, _)| *k == kind) {
            Some((_, all)) => all.push(made),
            None => self.by_kind.push((kind, vec![made])),
        }
    }

    /// `matching(src, m, open)`: the brace that closes the one at `open`.
    fn matching(&self, open: usize) -> Option<usize> {
        let mut depth = 0;
        for k in open..self.src.len() {
            if !self.m[k] {
                continue;
            }
            if self.is(k, '{') {
                depth += 1;
            }
            if self.is(k, '}') {
                depth -= 1;
                if depth == 0 {
                    return Some(k);
                }
            }
        }
        None
    }

    /// A comparison at `i` (not part of an arrow, a shift or a longer operator), changed: how long it is.
    fn comparison(&mut self, i: usize) -> Option<usize> {
        let (from, to) = *FLIP.iter().find(|(o, _)| at_word(self.src, i, o) && self.code(i, o.len()))?;
        let shift = (from == "<" && at_word(self.src, i, "<<")) || (from == ">" && at_word(self.src, i, ">>"));
        if shift || (from == ">" && self.after(i, "=")) || self.after(i, "<>!=") {
            return None;
        }
        self.add(COMPARISON, i, from.len(), to, format!("{from} → {to}"));
        Some(from.len())
    }

    /// `&&` or `||` at `i`, changed.
    fn logic(&mut self, i: usize) -> bool {
        let (from, to) = if at_word(self.src, i, "&&") { ("&&", "||") } else { ("||", "&&") };
        if !at_word(self.src, i, from) || !self.code(i, 2) {
            return false;
        }
        self.add(LOGIC, i, 2, to, format!("{from} → {to}"));
        true
    }

    /// A number at `i`, moved by one and replaced: where it ends.
    fn number(&mut self, i: usize) -> Option<usize> {
        if !kotlin::is_digit(self.src[i]) || !self.begins(i) || self.after(i, "_.") {
            return None;
        }
        let mut j = i;
        while j < self.src.len() && (kotlin::is_digit(self.src[j]) || self.is(j, '.')) {
            j += 1;
        }
        let word = |c: &u16| kotlin::is_letter_code_point(u32::from(*c)) || *c == unit('_');
        if !self.src.get(j).is_some_and(word) {
            let lit = self.text(i, j);
            if let Some(n) = kotlin::to_long_or_null(&lit) {
                let next = n.wrapping_add(1);
                self.add(BOUND, i, j - i, &next.to_string(), format!("{lit} → {next}"));
            }
            let to = if kotlin::to_double_or_null(&lit) == Some(0.0) { "1" } else { "0" };
            self.add(CONSTANT, i, j - i, to, format!("{lit} → {to}"));
        }
        Some(j)
    }

    /// A returned value replaced by `null`, up to its `;` or its line's end; one that is `null` already is no other code.
    fn returned(&mut self, i: usize) {
        let end = index_of(self.src, ';', i).or_else(|| index_of(self.src, '\n', i));
        if let Some(end) = end
            && !matches!(kotlin::trim(&self.text(i + 6, end)), "" | "null")
        {
            self.add(RETURN, i, end - i, "return null", "return … → return null".to_string());
        }
    }

    /// The body of the `if` at `i` emptied, where anything stands in it.
    fn branch(&mut self, i: usize) {
        if let Some(open) = index_of(self.src, '{', i)
            && let Some(close) = self.matching(open)
            && (open + 1..close).any(|k| self.m[k] && !kotlin::is_blank(&self.text(k, k + 1)))
            && kotlin::trim(&self.text(i + 2, open)).starts_with('(')
        {
            self.add(BRANCH, open + 1, close - open - 1, "", "an if body emptied".to_string());
        }
    }
}

/// `Mutants.all(src)`.
#[must_use]
pub fn all(src: &str) -> Vec<Mutant> {
    let src = units(src);
    let mut r = Rewriter { m: code_mask(&src), src: &src, by_kind: Vec::new() };
    let mut i = 0;
    while i < src.len() {
        if !r.m[i] {
            i += 1;
        } else if let Some(len) = r.comparison(i) {
            i += len;
        } else if r.logic(i) {
            i += 2;
        } else if let Some(end) = r.number(i) {
            i = end;
        } else if r.alone("return", i) {
            r.returned(i);
            i += 6;
        } else {
            if r.alone("if", i) {
                r.branch(i);
            }
            i += 1;
        }
    }
    // Spread over the kinds: one of each in turn, in the code's order within each.
    let mut queues: Vec<_> = r.by_kind.into_iter().map(|(_, all)| all.into_iter()).collect();
    let mut out = Vec::new();
    loop {
        let before = out.len();
        out.extend(queues.iter_mut().filter_map(Iterator::next));
        if out.len() == before {
            return out;
        }
    }
}

/// `Mutants.pick(src, most)`.
#[must_use]
pub fn pick(src: &str, most: usize) -> Vec<Mutant> {
    all(src).into_iter().take(most).collect()
}
