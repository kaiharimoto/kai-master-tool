//! The keys withheld from everything the operator reads and says (`OperatorHost.scrub`). Every value kept with the app's keys is
//! looked for, and the tokens inside one that is kept as JSON ([`withheld::held`], the app's one rule for that); each as it
//! stands, and as JSON or an address writes it, however many times over. What is left of a long one that was cut short before
//! it was written down is found by its pieces ([`withheld::keys`]).

use neue_core::ai::withheld;

/// `WITHHELD`: what stands in a key's place. It has no letter JSON writes another way, so a file still reads without its keys.
pub const WITHHELD: &str = withheld::KEY;

/// How many times over an address is taken to write a `%`.
const DEEPEST: usize = 4;

/// How much of a text its pieces are looked for in at a time, in bytes: that takes some twenty times as much memory.
const BLOCK: usize = 256 * 1024;

/// What is looked for: whole, and as it is kept.
#[derive(Clone, Default)]
pub struct Keys(Vec<Vec<char>>, Vec<String>);

impl std::fmt::Debug for Keys {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Keys({})", self.0.len())
    }
}

impl Keys {
    /// The keys among `secrets`; one shorter than eight characters is a word.
    #[must_use]
    pub fn new(secrets: &[String]) -> Self {
        // A text's backslashes are passed over wherever they stand, so a key's own are too.
        let bare = |key: String| key.chars().filter(|c| *c != '\\').collect::<Vec<char>>();
        Self(withheld::held(secrets).into_iter().map(bare).filter(|key| !key.is_empty()).collect(), secrets.to_vec())
    }

    /// `text` with every key withheld, and every piece of a long one.
    #[must_use]
    pub fn withhold(&self, text: &str) -> String {
        let text = self.whole(text);
        if self.0.is_empty() {
            return text;
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while !rest.is_empty() {
            let (block, after) = rest.split_at(block_of(rest));
            out.push_str(&withheld::keys(block, &self.1));
            rest = after;
        }
        out
    }

    fn whole(&self, text: &str) -> String {
        let mut found: Vec<(usize, usize)> = self.0.iter().flat_map(|key| places(text, key)).collect();
        found.sort_unstable();
        let mut out = String::with_capacity(text.len());
        let mut to = 0;
        for (from, end) in found {
            // One that begins another, or stands across its edge, leaves nothing of either.
            if from >= to {
                out.push_str(&text[to..from]);
                out.push_str(WITHHELD);
            }
            to = to.max(end);
        }
        out.push_str(&text[to..]);
        out
    }
}

/// Where the first block of `text` ends: after a line, or a word where no line ends in it, so that no key stands across it.
fn block_of(text: &str) -> usize {
    if text.len() <= BLOCK {
        return text.len();
    }
    let most = &text[..text.floor_char_boundary(BLOCK)];
    most.rfind('\n').or_else(|| most.rfind(' ')).map_or(most.len(), |at| at + 1)
}

/// Where `key` stands in `text`, however it is written there.
fn places(text: &str, key: &[char]) -> Vec<(usize, usize)> {
    let Some(first) = key.first() else { return Vec::new() };
    let mut start = [0; 4];
    let start = first.encode_utf8(&mut start).as_bytes()[0];
    let mut out = Vec::new();
    let mut before = 0;
    let mut to = 0;
    for (at, byte) in text.bytes().enumerate() {
        // Backslashes are looked at from the first of them, and once.
        let begins = byte == start || matches!(byte, b'%' | b'+') || (byte == b'\\' && before != b'\\');
        before = byte;
        if begins
            && at >= to
            && let Some(end) = standing(text, at, key)
        {
            out.push((at, end));
            to = end;
        }
    }
    out
}

/// Where `key` ends, if it stands at `at`.
fn standing(text: &str, at: usize, key: &[char]) -> Option<usize> {
    let mut ends = vec![at];
    for want in key {
        let mut next = Vec::new();
        for end in ends {
            written(&text[end..], *want, |length| next.push(end + length));
        }
        if next.is_empty() {
            return None;
        }
        next.sort_unstable();
        next.dedup();
        ends = next;
    }
    ends.into_iter().max()
}

/// How long `want` is at the beginning of `rest`, in every way it may be written there.
fn written(rest: &str, want: char, mut is: impl FnMut(usize)) {
    let bare = rest.trim_start_matches('\\');
    let slashes = rest.len() - bare.len();
    if bare.starts_with(want) || (want == ' ' && bare.starts_with('+')) {
        is(slashes + want.len_utf8());
    }
    if slashes > 0 {
        let short = match want {
            '\n' => Some('n'),
            '\r' => Some('r'),
            '\t' => Some('t'),
            '\u{8}' => Some('b'),
            '\u{c}' => Some('f'),
            _ => None,
        };
        if short.is_some_and(|short| bare.starts_with(short)) {
            is(slashes + 1);
        }
        let mut units = [0; 2];
        let end = want.encode_utf16(&mut units).iter().try_fold(rest, |rest, unit| {
            let four = rest.trim_start_matches('\\').strip_prefix('u')?;
            hex(four, 4).filter(|said| *said == u32::from(*unit)).map(|_| &four[4..])
        });
        if let Some(end) = end {
            is(rest.len() - end.len());
        }
    }
    let mut bytes = [0; 4];
    let end = want.encode_utf8(&mut bytes).bytes().try_fold(rest, |rest, byte| {
        // `%25` is a `%` that was itself written so.
        let two = rest.strip_prefix('%')?.trim_start_matches("25");
        hex(two, 2).filter(|said| *said == u32::from(byte)).map(|_| &two[2..])
    });
    if let Some(end) = end {
        is(rest.len() - end.len());
    }
    if want == '%' && rest.starts_with('%') {
        // Its own `25` cannot be told from one that follows it: each is tried, as deep as anything here is written.
        let deep = rest.as_bytes()[1..].chunks_exact(2).take(DEEPEST).take_while(|two| *two == b"25").count();
        (1..=deep).for_each(|n| is(1 + 2 * n));
    }
}

/// The number its first `digits` characters are.
fn hex(text: &str, digits: usize) -> Option<u32> {
    let text = text.get(..digits).filter(|t| t.bytes().all(|b| b.is_ascii_hexdigit()))?;
    u32::from_str_radix(text, 16).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "ab/cd+ef=gh\"ij kl%mn\u{e9}\u{1d552}";

    fn left(text: &str, keys: &[&str]) -> String {
        Keys::new(&keys.iter().map(ToString::to_string).collect::<Vec<_>>()).withhold(text)
    }

    /// Every character of `key` that `out` picks, written as an address does.
    fn address(key: &str, out: impl Fn(u8) -> bool) -> String {
        key.bytes().map(|b| if out(b) { format!("%{b:02X}") } else { char::from(b).to_string() }).collect()
    }

    #[test]
    fn a_key_is_found_however_it_is_written() {
        let json = |text: &str| neue_core::json::to_text(&neue_core::json::Element::string(text));
        let inner = |text: &str| json(text).trim_matches('"').to_string();
        let once = inner(KEY);
        let units = |key: &str| key.encode_utf16().map(|u| format!("\\u{u:04x}")).collect::<Vec<_>>().concat();
        let odd = |b: u8| !b.is_ascii_alphanumeric();
        let escaped = address(KEY, odd);
        for written in [
            KEY.to_string(),
            once.clone(),
            inner(&once),
            inner(&inner(&once)),
            KEY.replace('/', "\\/").replace('"', "\\\""),
            units(KEY),
            units(KEY).replace('\\', "\\\\"),
            escaped.clone(),
            escaped.to_lowercase(),
            escaped.replace("%20", "+"),
            escaped.replace('%', "%25"),
            escaped.replace('%', "%2525"),
            address(KEY, |_| true),
        ] {
            assert_eq!(left(&format!("a {written} b"), &[KEY]), format!("a {WITHHELD} b"), "{written}");
        }
        assert_eq!(left("x a\\\\b\\nc-made-up y", &["a\\b\nc-made-up"]), format!("x {WITHHELD} y"));
        assert_eq!(left("a%2525b%25c-made-up", &["a%25b%c-made-up"]), WITHHELD);
        let near = KEY.replace('=', "-");
        assert_eq!(Keys::new(&[KEY.to_string()]).whole(&near), near);
        for text in ["", "%", "\\", "%2", "\\u00", "a%\u{e9}", "\\u\u{e9}\u{e9}", "%25", "ab/cd+e"] {
            assert_eq!(left(text, &[KEY]), text);
        }
    }

    #[test]
    fn keys_that_share_letters_leave_nothing_of_either() {
        let keys = ["made-up-0123", "0123-and-more", "made-up-0123-and"];
        for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
            let said = left("x made-up-0123-and-more y made-up-0123 z", &order.map(|n| keys[n]));
            assert_eq!(said, format!("x {WITHHELD} y {WITHHELD} z"));
        }
        assert_eq!(left("seven77 eight888", &["seven77", " eight888 "]), format!("seven77 {WITHHELD}"));
    }

    #[test]
    fn a_token_in_a_kept_document_is_found_alone() {
        let kept = r#"{"refresh":"1//made-up-0123456789abcdef","access":"ya29.made-up\/0123456789","expires":12}"#;
        for token in ["1//made-up-0123456789abcdef", "ya29.made-up/0123456789", kept] {
            assert_eq!(left(&format!("a {token} b"), &[kept]), format!("a {WITHHELD} b"));
        }
        assert_eq!(format!("{:?}", Keys::new(&[kept.to_string()])), "Keys(3)");
    }

    #[test]
    fn a_piece_is_found_in_every_block_and_a_block_is_never_all_of_a_long_text() {
        let key = "sk-made-up-0123456789-and-its-end";
        for between in ["\n", " "] {
            let one = format!("some words said{between}");
            let text = one.repeat(BLOCK / one.len() - 1) + &format!("{}{between}", &key[..20]) + &one.repeat(40_000);
            assert!(
                block_of(&text) <= BLOCK && block_of(&text) < text.len() && text[..block_of(&text)].ends_with(between)
            );
            let said = left(&format!("{text}{}", &key[5..]), &[key]);
            assert_eq!(said.matches(WITHHELD).count(), 2);
            assert_eq!(said.len(), text.len() - 20 + 2 * WITHHELD.len());
        }
        let text = "\u{e9}".repeat(BLOCK);
        assert_eq!(left(&text, &[key]), text);
        assert_eq!(left("sk-made-up", &["a-short-key"]), "sk-made-up");
    }

    #[test]
    fn a_long_line_of_nothing_but_what_may_begin_one_is_gone_over_once() {
        for piece in ["\\", "%", "%25", "+", "a", "\\u0061"] {
            let text = piece.repeat(200_000);
            assert_eq!(left(&text, &[KEY, "\\\\a%made-up-0123"]), text);
        }
    }
}
