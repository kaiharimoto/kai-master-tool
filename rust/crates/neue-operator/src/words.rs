//! Words cut as Kotlin cuts them, by UTF-16 units, and a file's name fitted to a pattern.

use neue_core::ai::questions::reading;
use neue_core::ai::web::one_line;
use neue_core::kotlin;

/// The most of one sentence of a run's: why it ended, what it asks, what it waits for.
pub const WHY: usize = 200;

/// The most of what the app said in a note, or of a row's words.
pub const NOTE: usize = 600;

/// A model's, a provider's, a page's or a person's words in a line of the app's own: between its quotation marks, on that line, `max` units of
/// them at most. What is longer, or has lines of its own, goes into an envelope.
#[must_use]
pub fn quote(text: &str, max: usize) -> String {
    reading::quote(text, max)
}

/// A name out of a file: as it is where it is one plain word, and else quoted.
#[must_use]
pub fn named(name: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_:/.~#@".contains(c);
    if !name.is_empty() && name.len() <= one_line::MAX && name.chars().all(plain) {
        name.to_string()
    } else {
        quote(name, one_line::MAX)
    }
}

/// What `text` says between two of its units.
#[must_use]
pub fn cut(text: &str, from: usize, to: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().skip(from).take(to.saturating_sub(from)).collect();
    String::from_utf16_lossy(&units)
}

/// `take(n)`.
#[must_use]
pub fn take(text: &str, n: usize) -> String {
    cut(text, 0, n)
}

/// `globToRegex(g)`, in any case: `*` for any run of characters and `?` for any one. Read a character at a time, so that no
/// pattern, however many stars it has, takes longer than its length times the name's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Glob(Vec<char>);

impl Glob {
    /// The pattern as it was typed.
    #[must_use]
    pub fn new(pattern: &str) -> Self {
        Self(kotlin::lowercase(pattern).chars().collect())
    }

    /// Whether the whole of `name` fits it.
    #[must_use]
    pub fn fits(&self, name: &str) -> bool {
        let name: Vec<char> = kotlin::lowercase(name).chars().collect();
        let (mut p, mut n) = (0, 0);
        // The last star, and how much of the name it has taken.
        let mut star: Option<(usize, usize)> = None;
        while n < name.len() {
            match self.0.get(p) {
                Some('*') => {
                    star = Some((p, n));
                    p += 1;
                }
                Some(c) if *c == '?' || *c == name[n] => (p, n) = (p + 1, n + 1),
                _ => {
                    let Some((at, taken)) = star else { return false };
                    star = Some((at, taken + 1));
                    (p, n) = (at + 1, taken + 1);
                }
            }
        }
        self.0[p..].iter().all(|c| *c == '*')
    }
}
