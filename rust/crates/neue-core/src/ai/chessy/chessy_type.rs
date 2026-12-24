//! `core/ai/chessy/ChessyType.kt`: how Chessy's words are typed into her box: the whole line laid out from the first letter,
//! and an emoticon one unit and one unbreakable piece, glued to the word before it.
//!
//! Parity lane: `chessy-words`.

use std::sync::LazyLock;

use crate::kotlin::length;
use crate::kotlin::regex::Regex;

/// `KAOMOJI`: a kaomoji: a bracketed face with something not ASCII inside, the paw and whisker faces, or a lone heart or
/// star.
static KAOMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new("♡?[(（][^()（）\\n]*[^\u{0}-\u{7F}][^()（）\\n]*[)）][♡✧≡]?|ฅ\\S*ฅ|≽\\S*≼|[♡✧]", false)
});

const NBSP: char = '\u{A0}';
const JOIN: char = '\u{2060}';

/// `Laid`: a text set for display, and where each typed unit ends in it, in UTF-16 units: `ends[0]` is 0.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Laid {
    pub text: String,
    pub ends: Vec<usize>,
}

impl Laid {
    /// `units`: how many units are typed.
    #[must_use]
    pub fn units(&self) -> usize {
        self.ends.len() - 1
    }

    /// `typedTo`: how much of the text is typed after `n` units.
    #[must_use]
    pub fn typed_to(&self, n: i32) -> usize {
        self.ends[usize::try_from(n).unwrap_or_default().min(self.units())]
    }
}

/// `units`: the units `text` is typed in: a character, or a kaomoji.
#[must_use]
pub fn units(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut out = Vec::new();
    let mut last = 0;
    for m in KAOMOJI.find_all(text) {
        out.extend(chars[last..m.start].iter().map(char::to_string));
        out.push(m.value().to_string());
        last = m.end;
    }
    out.extend(chars[last..].iter().map(char::to_string));
    out
}

/// `isKaomoji`.
#[must_use]
pub fn is_kaomoji(u: &str) -> bool {
    u == "♡" || u == "✧" || (length(u) > 1 && KAOMOJI.matches(u))
}

/// `layout`: `text` as it is set: each kaomoji held together and to the word before it.
#[must_use]
pub fn layout(text: &str) -> Laid {
    let u = units(text);
    let faces: Vec<bool> = u.iter().map(|x| is_kaomoji(x)).collect();
    // the piece each kaomoji is glued into: the word before it and the space between
    let mut glued = vec![false; u.len()];
    for i in (0..u.len()).filter(|i| faces[*i]) {
        let mut from = i;
        if from > 0 && u[from - 1] == " " {
            from -= 1;
        }
        while from > 0 && u[from - 1] != " " && u[from - 1] != "\n" && !faces[from - 1] {
            from -= 1;
        }
        glued[from..=i].fill(true);
    }
    let mut out = String::new();
    let mut ends = vec![0];
    for (i, unit) in u.iter().enumerate() {
        if glued[i] && unit == " " {
            out.push(NBSP);
        } else if faces[i] {
            // a joiner before it (after the word) and between its characters: no break anywhere inside
            if i > 0 && glued[i - 1] {
                out.push(JOIN);
            }
            for (k, ch) in unit.chars().enumerate() {
                if k > 0 {
                    out.push(JOIN);
                }
                out.push(if ch == ' ' { NBSP } else { ch });
            }
        } else {
            out.push_str(unit);
        }
        ends.push(length(&out));
    }
    Laid { text: out, ends }
}
