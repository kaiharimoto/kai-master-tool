//! Words cut as Kotlin cuts them, by UTF-16 units, and a file's name fitted to a pattern.

use neue_core::kotlin;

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
