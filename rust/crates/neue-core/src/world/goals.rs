//! `core/world/HandMath.kt`'s `Goal` and `Goals`: a condition on a hand, read once.
//!
//! Kotlin reads a clause with `^(.+?)\s*(>=|<=|==|=|>|<)\s*(\d+)\s*$`, where `.` stops at a line's end, `\s` and `\d`
//! are ASCII's, and `$` also stands before one last line break.
//!
//! Parity lanes: `goal-count`, `world-hands` (a condition as a page's words).

use std::sync::LazyLock;

use crate::ai::distinct_by;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `Instruments.Clause`: between `min` and `max` of what `word` names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    /// `word`.
    pub word: String,
    /// `min`.
    pub min: i32,
    /// `max`.
    pub max: i32,
}

/// `Goal`: met when every clause of any one of its alternatives holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Goal {
    /// `text`.
    pub text: String,
    /// `any`.
    pub any: Vec<Vec<Clause>>,
}

impl Goal {
    /// `words`: the groups and cards it names, each once, in the order written.
    #[must_use]
    pub fn words(&self) -> Vec<&str> {
        let all = self.any.iter().flatten().map(|c| c.word.as_str());
        distinct_by(all, |w| kotlin::lowercase(w))
    }
}

/// `Goals.NO_MAX`: a count no hand reaches.
pub const NO_MAX: i32 = 99;

/// `Goals.EXAMPLE`.
pub const EXAMPLE: &str = "Starters>=1 & Hand traps>=1 | Extenders>=2";

/// The comparisons, in the order Kotlin's pattern tries them.
const OPS: [&str; 6] = [">=", "<=", "==", "=", ">", "<"];

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Whether `\s*$` matches here.
fn ends(rest: &str) -> bool {
    matches!(rest.trim_start_matches(space), "" | "\u{85}" | "\u{2028}" | "\u{2029}")
}

/// `ENDS.containsMatchIn(cur)`: whether what is written so far ends at a clause's number.
fn complete(cur: &str) -> bool {
    let cur = cur.strip_suffix(['\u{85}', '\u{2028}', '\u{2029}']).unwrap_or(cur).trim_end_matches(space);
    let before = cur.trim_end_matches(|c: char| c.is_ascii_digit());
    before.len() < cur.len() && before.trim_end_matches(space).ends_with(['=', '>', '<'])
}

/// `Goals.words(text)`: a condition as a page's words, the comparisons spaced and set as signs.
#[must_use]
pub fn words(text: &str) -> String {
    static COMPARE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*(>=|<=|==|=|>|<)\s*(\d+)", false));
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));
    let plain = text.replace(['"', '\u{201c}', '\u{201d}'], "");
    let signed = COMPARE.replace_with(&plain, |m| {
        let op = match m.group(1) {
            ">=" => "\u{2265}",
            "<=" => "\u{2264}",
            "==" | "=" => "=",
            other => other,
        };
        format!(" {op} {}", m.group(2))
    });
    let said = kotlin::trim(&SPACES.replace(&signed, " ")).to_string();
    if said.is_empty() { kotlin::trim(text).to_string() } else { said }
}

/// `Goals.parse(text)`: "Starters>=1 & Hand traps>=1", `|` and "or" between alternatives, `any(a, b)>=1`, a name in
/// quotes; an `&` or an "and" inside a name is part of it, since a clause only ends at its number.
///
/// # Errors
///
/// The text does not read, in Kotlin's words.
pub fn parse(text: &str) -> Result<Goal, String> {
    let mut alternatives: Vec<Vec<String>> = vec![Vec::new()];
    let mut cur = String::new();
    let mut quoted = false;
    let mut depth = 0_u32;
    let mut close = |cur: &mut String, or: bool| {
        alternatives.last_mut().expect("an alternative").push(std::mem::take(cur));
        if or {
            alternatives.push(Vec::new());
        }
    };
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        let free = !quoted && depth == 0;
        let at = |word: &str| rest.get(..word.len()).is_some_and(|w| w.eq_ignore_ascii_case(word));
        let mut step = c.len_utf8();
        if c == '"' {
            quoted = !quoted;
            cur.push(c);
        } else if !quoted && c == '(' {
            depth += 1;
            cur.push(c);
        } else if !quoted && c == ')' {
            depth = depth.saturating_sub(1);
            cur.push(c);
        } else if free && (c == '&' || c == '|') && complete(&cur) {
            close(&mut cur, c == '|');
            if rest[step..].starts_with(c) {
                step *= 2;
            }
        } else if free && at(" and ") && complete(&cur) {
            close(&mut cur, false);
            step = 5;
        } else if free && at(" or ") && complete(&cur) {
            close(&mut cur, true);
            step = 4;
        } else {
            cur.push(c);
        }
        rest = &rest[step..];
    }
    close(&mut cur, false);
    let parts: Vec<Vec<&str>> =
        alternatives.iter().map(|a| a.iter().map(|p| kotlin::trim(p)).filter(|p| !p.is_empty()).collect()).collect();
    if parts.iter().all(Vec::is_empty) {
        return Err(format!("an empty condition: write one like {EXAMPLE}"));
    }
    if parts.iter().any(Vec::is_empty) {
        return Err(format!("\u{201c}{text}\u{201d} has an empty side of an or: write one like {EXAMPLE}"));
    }
    let any = parts.into_iter().map(|all| all.into_iter().map(clause).collect()).collect::<Result<_, _>>()?;
    Ok(Goal { text: kotlin::trim(text).to_string(), any })
}

/// The names of a list as a person or a model writes it, `Bell, Warden of Dusk, Paper Heron`: many cards have a comma in their own name, so
/// the longest run between commas that `is` a name is one, and only what is none is taken apart. Quotes and brackets hold what is in
/// them together, and what is quoted is a name by itself. Not Kotlin's, which cut such a name in two and knew neither half.
#[must_use]
pub fn listed(list: &str, is: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut parts = vec![(String::new(), false)];
    let (mut quoted, mut depth) = (false, 0_i32);
    for c in list.chars() {
        match c {
            '"' => {
                quoted = !quoted;
                parts.last_mut().expect("a part").1 = true;
                continue;
            }
            '(' if !quoted => depth += 1,
            ')' if !quoted => depth -= 1,
            ',' if !quoted && depth == 0 => {
                parts.push((String::new(), false));
                continue;
            }
            _ => {}
        }
        parts.last_mut().expect("a part").0.push(c);
    }
    let mut out = Vec::new();
    let mut at = 0;
    while at < parts.len() {
        let joined = |to: usize| {
            let all: Vec<&str> = parts[at..to].iter().map(|(part, _)| part.as_str()).collect();
            kotlin::trim(&all.join(",")).to_string()
        };
        let bare = |to: &usize| parts[at..*to].iter().all(|(_, quoted)| !quoted);
        let to = (at + 2..=parts.len()).rev().filter(bare).find(|to| is(&joined(*to))).unwrap_or(at + 1);
        out.push(joined(to));
        at = to;
    }
    out.retain(|name| !name.is_empty());
    out
}

/// `OPS.find(p)`: the word, the comparison and the number, at the first place one can stand.
fn split(p: &str) -> Option<(&str, &str, &str)> {
    for (i, c) in p.char_indices() {
        if matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}') {
            return None;
        }
        let end = i + c.len_utf8();
        let after = p[end..].trim_start_matches(space);
        for op in OPS {
            let Some(number) = after.strip_prefix(op).map(|n| n.trim_start_matches(space)) else { continue };
            let digits = number.len() - number.trim_start_matches(|c: char| c.is_ascii_digit()).len();
            if digits > 0 && ends(&number[digits..]) {
                return Some((&p[..end], op, &number[..digits]));
            }
        }
    }
    None
}

fn clause(p: &str) -> Result<Clause, String> {
    let (raw, op, number) = split(p).ok_or_else(|| {
        format!(
            "\u{201c}{p}\u{201d} is not a clause: a group or card, then >=, <=, =, > or <, then a number \u{2014} like \
             Starters>=1, \"Ash Blossom & Joyous Spring\"=0 or any(Ash Blossom & Joyous Spring, Infinite Impermanence)>=1"
        )
    })?;
    let raw = kotlin::trim(raw);
    let quoted = raw.strip_prefix('"').and_then(|r| r.strip_suffix('"'));
    let word = quoted.map_or(raw, kotlin::trim);
    if word.is_empty() {
        return Err(format!("\u{201c}{p}\u{201d} names nothing before its comparison"));
    }
    let n = kotlin::to_int(number).map_err(|_| format!("For input string: \"{number}\""))?;
    let (min, max) = match op {
        ">=" => (n, NO_MAX),
        ">" => (n.wrapping_add(1), NO_MAX),
        "<=" => (0, n),
        "<" => (0, n - 1),
        _ => (n, n),
    };
    Ok(Clause { word: word.to_string(), min, max })
}
