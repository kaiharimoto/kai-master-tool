//! A key a server says back, taken out of what is shown, however it is written there: as it is, with JSON's escapes
//! (`\/`, `\u002b`), or with an address's (`%2B`). An error's words are read before they are cut and after they are decoded,
//! so both are looked through.

/// What stands in a secret's place.
pub const HELD: &str = "[your key]";

/// The shortest secret looked for: a shorter one stands in ordinary words too, and nobody's key is so short.
const SHORTEST: usize = 4;

/// The most slashes before one letter: a text quoted four times over.
const DEEPEST: usize = 16;

/// Whether a header of this name carries a secret.
#[must_use]
pub fn is_secret(header: &str) -> bool {
    let name = header.to_ascii_lowercase();
    ["auth", "key", "token", "secret", "cookie", "credential", "password"].iter().any(|word| name.contains(word))
}

/// `said` with each of `secrets` held back. The longest goes first, so that one inside another leaves nothing of it.
#[must_use]
pub fn held_back<'a>(said: &str, secrets: impl IntoIterator<Item = &'a str>) -> String {
    let mut all: Vec<&str> = secrets.into_iter().filter(|s| s.len() >= SHORTEST).collect();
    all.sort_by_key(|s| std::cmp::Reverse(s.len()));
    all.into_iter().fold(said.to_string(), |said, secret| without(&said, secret))
}

fn without(said: &str, secret: &str) -> String {
    let mut out = String::with_capacity(said.len());
    let mut rest = said;
    while let Some(c) = rest.chars().next() {
        if let Some(length) = written(rest, secret) {
            out += HELD;
            rest = &rest[length..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// How much of the beginning of `text` is `secret`, however it is written; none when it is something else.
fn written(text: &str, secret: &str) -> Option<usize> {
    let mut at = 0;
    for wanted in secret.chars() {
        at += one(&text[at..], wanted)?;
    }
    Some(at)
}

/// How much of the beginning of `text` is one letter of a secret.
fn one(text: &str, wanted: char) -> Option<usize> {
    if text.starts_with(wanted) {
        return Some(wanted.len_utf8());
    }
    let code = |digits: Option<&str>| digits.and_then(|d| u32::from_str_radix(d, 16).ok());
    if let Some(after) = text.strip_prefix('%') {
        return (code(after.get(..2)) == Some(u32::from(wanted))).then_some(3);
    }
    // A text quoted inside a text has its escapes escaped again. Only so many are looked at: a body that is nothing but
    // slashes is not counted through again at each of them.
    let slashes = text.bytes().take(DEEPEST + 1).take_while(|b| *b == b'\\').count();
    let after = &text[slashes..];
    if slashes == 0 {
        None
    } else if after.starts_with(wanted) {
        Some(slashes + wanted.len_utf8())
    } else {
        let digits = after.strip_prefix(['u', 'U'])?;
        (code(digits.get(..4)) == Some(u32::from(wanted))).then_some(slashes + 5)
    }
}

#[cfg(test)]
mod tests {
    use super::{HELD, held_back, is_secret};

    #[test]
    fn a_secret_is_held_back_however_it_is_written() {
        let key = "made-up/key+1";
        for written in [
            "made-up/key+1",
            "made-up\\/key+1",
            "made-up/key\\u002b1",
            "made-up\\u002fkey\\u002B1",
            "made-up\\\\/key\\\\u002b1",
            "made-up%2Fkey%2b1",
            "\\u006d\\u0061de-up/key+1",
            "made\\u002Dup/key+1",
            "made\\U002Dup/key+1",
        ] {
            assert_eq!(held_back(&format!("bad {written}, no"), [key]), format!("bad {HELD}, no"), "{written}");
        }
        for other in
            ["made-up/key+2", "made-up/key", "made-up\\/", "made-up%2", "\\", "%", "\\u00", "caf\u{e9} \\u00zz"]
        {
            assert_eq!(held_back(other, [key]), other);
        }
    }

    /// Whatever a server sends back is looked through in one go, however it is made up: what is slow here is not stopped.
    #[test]
    fn a_body_made_to_be_slow_is_not() {
        let began = std::time::Instant::now();
        for body in ["\\", "\\u0", "%2", "made-up", "\\u006d"] {
            let body = body.repeat(2_000_000 / body.len());
            assert_eq!(held_back(&body, ["made-up/key+1"]).len(), body.len());
        }
        assert!(began.elapsed() < std::time::Duration::from_secs(20), "{:?}", began.elapsed());
    }

    #[test]
    fn each_is_held_back_and_none_is_left_in_part() {
        assert_eq!(
            held_back("made-up-longer and made-up", ["made-up", "made-up-longer"]),
            format!("{HELD} and {HELD}")
        );
        assert_eq!(held_back("a key of one", ["", "a", "key"]), "a key of one");
        assert_eq!(held_back("a word of one", ["word"]), format!("a {HELD} of one"));
        assert_eq!(held_back("made-made-up", ["made-up"]), format!("made-{HELD}"));
    }

    #[test]
    fn a_header_that_carries_one_is_known_by_its_name() {
        for name in ["Authorization", "x-api-key", "X-Goog-Api-Key", "Cookie", "X-Auth-Token"] {
            assert!(is_secret(name), "{name}");
        }
        assert!(!is_secret("HTTP-Referer") && !is_secret("X-Title") && !is_secret("Accept"));
    }
}
