//! What a log and a crash leave out: anything that reads as a key or a login, whoever wrote the words it stands in, and
//! any text from a file or an answer (`core/files/KeyScrub.kt`).
//!
//! Kotlin asks its patterns one after another. Each is a function here that reads one match from a place, as Java's
//! `Pattern` reads it: `\w` and `\s` are ASCII's, a letter's case is Unicode's where Kotlin ignores it (`K` is a `k`), and
//! `\b` looks through a mark over a letter.
//!
//! Parity lane: `key-scrub`.

use crate::kotlin;

/// What stands where something was left out.
pub const PLACE: &str = "<left out>";

/// The most of a quoted text looked through for the trace's first frame, in characters.
const QUOTED_MOST: usize = 4_000;

/// The most pieces of a quoted value read: Kotlin's bound, which it needs and a long line shows.
const PIECES_MOST: usize = 500;

/// The most of a long line gone over, in UTF-16 units.
const LINE: usize = 4_000;

/// The names that say what follows is a key.
const NAMES: [&str; 7] = ["key", "token", "secret", "password", "passcode", "authorization", "cookie"];

/// What a pattern read from a place, and where it ends.
enum Match {
    /// Left out, but for what stands before `keeps`.
    Out { keeps: usize, ends: usize },
    /// Left out from `keeps` to `from`, the rest of what was read kept.
    Within { keeps: usize, from: usize, ends: usize },
    /// Left as it stands.
    Stays { ends: usize },
}

type Text<'a> = &'a [char];

/// What reads one of the patterns from a place.
type Reads = fn(Text<'_>, usize) -> Option<Match>;

/// `text` without them.
#[must_use]
pub fn scrub(text: &str) -> String {
    let mut out: Vec<char> = text.chars().collect();
    let patterns: [(Reads, &str, &str); 19] = [
        (quoted, " ", ""),
        (literal, "", ""),
        (kept, "", ""),
        (escaped_value, "", ""),
        (quoted_value, "", ""),
        (single_quoted, "", ""),
        (header_line, "", ""),
        (header, " ", ""),
        (flag, "", ""),
        (scheme, "", ""),
        (answer, "", ""),
        (provided, "", ""),
        (bare_password, "", ""),
        (bare_key, "", ""),
        (password, "", ""),
        (key, "", ""),
        (shapes, "", ""),
        (login, "", ""),
        (name, "", "@"),
    ];
    for (reads, before, after) in patterns {
        out = replaced(&out, reads, &format!("{before}{PLACE}{after}"));
    }
    out.into_iter().collect()
}

/// `text` without them on one line of a log, `most` UTF-16 units of it at the most. A long text is cut first, at a space, so
/// that no key is cut in two and passed over; one with none is left out whole.
#[must_use]
pub fn line(text: &str, most: usize) -> String {
    let (mut units, mut cut) = (0, None);
    for (at, c) in text.char_indices() {
        units += c.len_utf16();
        if units > LINE {
            break;
        }
        if kotlin::is_whitespace_char(c) {
            cut = Some(at + c.len_utf8());
        }
    }
    let cut = if units <= LINE { text } else { cut.map_or(PLACE, |cut| &text[..cut]) };
    let kept: Vec<u16> = scrub(cut).replace(['\n', '\r'], " ").encode_utf16().take(most).collect();
    String::from_utf16_lossy(&kept)
}

/// Every match that `reads` finds in `text`, from the left, what it keeps kept and `with` in the rest's place.
fn replaced(text: Text<'_>, reads: Reads, with: &str) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        at = match reads(text, at) {
            Some(Match::Out { keeps, ends }) => {
                out.extend_from_slice(&text[at..keeps]);
                out.extend(with.chars());
                ends
            }
            Some(Match::Within { keeps, from, ends }) => {
                out.extend_from_slice(&text[at..keeps]);
                out.extend(with.chars());
                out.extend_from_slice(&text[from..ends]);
                ends
            }
            Some(Match::Stays { ends }) => {
                out.extend_from_slice(&text[at..ends]);
                ends
            }
            None => {
                out.push(text[at]);
                at + 1
            }
        };
    }
    out
}

/// Text from a file or an answer, to the trace's first frame, or its line's end where none follows.
fn quoted(t: Text<'_>, at: usize) -> Option<Match> {
    let from = word(t, at, "JSON input:")?;
    let last = t.len().min(from + QUOTED_MOST);
    let frame = (from..=last).find(|i| word(t, *i, "\n\tat ").or_else(|| word(t, *i, "\\n\\tat ")).is_some());
    Some(Match::Out { keeps: from, ends: frame.unwrap_or_else(|| run(t, from, |c| c != '\n')) })
}

/// The number or word a reader quotes after its error, to its closing quote, or its line's end where a cut took that.
fn literal(t: Text<'_>, at: usize) -> Option<Match> {
    let said = ["for input", "parse literal", "input string:"].iter().find_map(|w| any_case(t, at, w))?;
    let from = optional(t, said, ' ');
    let mark = *t.get(from).filter(|c| matches!(c, '\'' | '"'))?;
    let ends = run(t, from + 1, |c| c != mark && c != '\n');
    Some(Match::Out { keeps: from, ends: optional(t, ends, mark) })
}

/// A member of the keys file itself, whose names are `connection:…`, `sync:…` and the like.
fn kept(t: Text<'_>, at: usize) -> Option<Match> {
    let name = word(t, optional(t, at, '\\'), "\"")?;
    let kind = least(t, name, 1, |c| c.is_ascii_lowercase())?;
    let rest = least(t, word(t, kind, ":")?, 1, |c| is_word(c) || matches!(c, '.' | ':' | '-'))?;
    let ends = word(t, optional(t, rest, '\\'), "\"")?;
    let value = run(t, word(t, run(t, ends, is_space), ":")?, is_space);
    let keeps = word(t, optional(t, value, '\\'), "\"")?;
    Some(Match::Out { keeps, ends: least(t, keeps, 1, |c| !matches!(c, '"' | '\\' | '\n'))? })
}

/// A header that is a login whatever its scheme: the rest of its line. What Kotlin reads before the name, `proxy-` or `set-`,
/// is kept either way.
fn header_line(t: Text<'_>, at: usize) -> Option<Match> {
    let name = ["authorization", "cookie"].iter().find_map(|w| any_case(t, at, w)).filter(|_| starts_word(t, at))?;
    let keeps = run(t, word(t, run(t, name, is_blank), ":")?, is_blank);
    t.get(keeps).filter(|c| !is_space(**c) && !matches!(c, '"' | '\'' | '\\'))?;
    let ends = run(t, keeps, |c| !matches!(c, '\\' | '\n'));
    Some(if word(t, keeps, "<left").is_some() { Match::Stays { ends } } else { Match::Out { keeps, ends } })
}

/// The names a program's flag ends with, when what follows is a key, and the most before one.
const FLAGS: [&str; 5] = ["key", "token", "secret", "password", "passcode"];
const FLAG_MOST: usize = 40;

/// Whether one of [`FLAGS`] may begin with `c`: asked first, since a line of dashes asks for all of them at every one of its
/// places. What is not ASCII may be a letter whose capital is.
fn begins_flag(c: char) -> bool {
    !c.is_ascii() || matches!(c, 'k' | 'K' | 't' | 'T' | 's' | 'S' | 'p' | 'P')
}

/// What a program is started with: `--token value`, or the two as members of a list.
fn flag(t: Text<'_>, at: usize) -> Option<Match> {
    let from = word(t, at, "--")?;
    let ends = |at: usize| {
        t.get(at).filter(|c| begins_flag(**c))?;
        let end = FLAGS.iter().find_map(|w| any_case(t, at, w))?;
        least(t, end, 1, is_blank).or_else(|| {
            let quote = optional(t, end, '\\');
            t.get(quote).filter(|c| matches!(c, '"' | '\''))?;
            Some(run(t, word(t, run(t, quote + 1, is_blank), ",")?, is_blank))
        })
    };
    let of_name = |at: usize| t.get(at).is_some_and(|c| is_word(*c) || *c == '-');
    let after = (from..=from + FLAG_MOST).take_while(|at| *at == from || of_name(at - 1)).find_map(ends)?;
    let keeps = maybe_quote(t, optional(t, after, '\\'));
    t.get(keeps).filter(|c| !matches!(c, ',' | ']' | '-'))?;
    Some(told(t, keeps, least(t, keeps, 1, |c| !is_space(c) && !matches!(c, '"' | '\'' | '\\'))?))
}

/// A scheme and its key after an equals sign, where a header has a colon.
fn scheme(t: Text<'_>, at: usize) -> Option<Match> {
    let name = any_case(t, at, "authorization")?;
    let keeps = run(t, word(t, run(t, name, is_blank), "=")?, is_blank);
    let said = least(t, keeps, 1, is_word).filter(|end| end - keeps <= 20)?;
    let from = least(t, said, 1, is_blank)?;
    let of_value = |c: char| !is_space(c) && !matches!(c, '"' | '\'' | '\\' | '&' | ',' | ';');
    Some(told(t, keeps, least(t, from, 6, of_value)?))
}

/// A login's one-time answer in an address, and a signed address's sign.
fn answer(t: Text<'_>, at: usize) -> Option<Match> {
    t.get(at).filter(|c| matches!(c, '?' | '&'))?;
    let names = ["code=", "state=", "sig=", "signature=", "code_verifier=", "x-amz-signature="];
    let keeps = names.iter().find_map(|w| any_case(t, at + 1, w))?;
    let of_value = |c: char| !is_space(c) && !matches!(c, '"' | '\'' | '\\' | '&' | '#' | '<' | '>');
    Some(told(t, keeps, least(t, keeps, 1, of_value)?))
}

/// A service saying back the key it was sent.
fn provided(t: Text<'_>, at: usize) -> Option<Match> {
    let said = ["key provided", "token provided"].iter().find_map(|w| any_case(t, at, w))?;
    let keeps = least(t, optional(t, said, ':'), 1, is_blank)?;
    Some(told(t, keeps, least(t, keeps, 6, |c| !is_space(c) && !matches!(c, '"' | '\'' | '\\'))?))
}

/// What a request's header says after its scheme.
fn header(t: Text<'_>, at: usize) -> Option<Match> {
    let scheme = ["bearer", "basic"].iter().find_map(|w| any_case(t, at, w)).filter(|_| starts_word(t, at))?;
    let from = least(t, scheme, 1, is_blank)?;
    let ends = least(t, from, 6, |c| is_word(c) || matches!(c, '.' | '~' | '+' | '/' | '=' | ':' | '-'))?;
    Some(Match::Out { keeps: scheme, ends })
}

/// Where the value begins under one of `names` at `at`: past what `closes` the name, then a colon or an equals sign.
fn value_of(t: Text<'_>, at: usize, names: &[&str], closes: impl Fn(usize) -> Option<usize>) -> Option<usize> {
    let name = names.iter().find_map(|w| any_case(t, at, w))?;
    let is = run(t, closes(name)?, is_space);
    matches!(t.get(is), Some(':' | '=')).then(|| run(t, is + 1, is_space))
}

/// A quote or an apostrophe, or none.
fn maybe_quote(t: Text<'_>, at: usize) -> usize {
    if matches!(t.get(at), Some('"' | '\'')) { at + 1 } else { at }
}

/// Where a run of pieces from `from` ends, each read by `piece`: one at the least, and Kotlin's bound at the most.
fn pieces(from: usize, piece: impl Fn(usize) -> Option<usize>) -> Option<usize> {
    let mut end = piece(from)?;
    for _ in 1..PIECES_MOST {
        let Some(next) = piece(end) else { break };
        end = next;
    }
    Some(end)
}

/// The words of a quoted value up to a quote, a backslash or the line's end.
fn plain(t: Text<'_>, at: usize) -> Option<usize> {
    least(t, at, 1, |c| !matches!(c, '"' | '\\' | '\n'))
}

/// A quoted value under a name that says it is a key: all of it, to the quote that closes it, or its line's end.
fn quoted_value(t: Text<'_>, at: usize) -> Option<Match> {
    let keeps = word(t, value_of(t, at, &NAMES, |end| Some(maybe_quote(t, end)))?, "\"")?;
    let escape = |at| word(t, at, "\\").filter(|next| t.get(*next).is_some_and(|c| *c != '\n')).map(|next| next + 1);
    Some(Match::Out { keeps, ends: pieces(keeps, |at| plain(t, at).or_else(|| escape(at)))? })
}

/// The same in apostrophes.
fn single_quoted(t: Text<'_>, at: usize) -> Option<Match> {
    let keeps = word(t, value_of(t, at, &NAMES, |end| Some(maybe_quote(t, end)))?, "'")?;
    Some(Match::Out { keeps, ends: least(t, keeps, 1, |c| !matches!(c, '\'' | '\n'))? })
}

/// The same inside another string, its quotes escaped once.
fn escaped_value(t: Text<'_>, at: usize) -> Option<Match> {
    let keeps = word(t, value_of(t, at, &NAMES, |end| word(t, end, "\\\""))?, "\\\"")?;
    let inner = |at| word(t, at, "\\\\\\\"");
    let escape = |at| {
        let next = word(t, at, "\\")?;
        t.get(next).is_some_and(|c| !matches!(c, '"' | '\n')).then_some(next + 1)
    };
    Some(Match::Out { keeps, ends: pieces(keeps, |at| inner(at).or_else(|| plain(t, at)).or_else(|| escape(at)))? })
}

/// The names that say a password.
const PASSWORDS: [&str; 3] = ["secret", "password", "passcode"];
/// The names that say a key, whose value is told by its length.
const KEYS: [&str; 3] = ["key", "token", "authorization"];

/// A bare value after a quoted name, a JSON number most likely: to the comma or the bracket that ends it, `shortest` or longer.
fn bare(t: Text<'_>, at: usize, names: &[&str], shortest: usize) -> Option<Match> {
    let closes = |end| {
        let quote = optional(t, end, '\\');
        matches!(t.get(quote), Some('"' | '\'')).then_some(quote + 1)
    };
    let keeps = value_of(t, at, names, closes)?;
    let of_value = |c: char| !is_space(c) && !matches!(c, '"' | '\'' | '\\' | ',' | ']' | '}');
    Some(told(t, keeps, least(t, keeps, shortest, of_value)?))
}

fn bare_password(t: Text<'_>, at: usize) -> Option<Match> {
    bare(t, at, &PASSWORDS, 1)
}

fn bare_key(t: Text<'_>, at: usize) -> Option<Match> {
    bare(t, at, &KEYS, 6)
}

/// A value found: left out, but for one that says there is none, and what was left out once, which stays as it was said.
fn told(t: Text<'_>, keeps: usize, ends: usize) -> Match {
    let nothing = ["null", "true", "false"].iter().any(|w| word(t, keeps, w) == Some(ends));
    if nothing || word(t, keeps, "<left").is_some() { Match::Stays { ends } } else { Match::Out { keeps, ends } }
}

/// A password with no quotes, to the next space, since it may hold anything.
fn password(t: Text<'_>, at: usize) -> Option<Match> {
    let keeps = value_of(t, at, &PASSWORDS, Some)?;
    let ends = least(t, keeps, 1, |c| !is_space(c) && !matches!(c, '"' | '\'' | '\\'))?;
    Some(told(t, keeps, ends))
}

/// A key with no quotes, by its length, since "token: 4" is none; it may stand in brackets.
fn key(t: Text<'_>, at: usize) -> Option<Match> {
    let from = value_of(t, at, &KEYS, Some)?;
    let of_value =
        |c: char| !is_space(c) && !matches!(c, '"' | '\'' | '\\' | '&' | ',' | ';' | '<' | '>' | ')' | ']' | '}');
    let long = |keeps| least(t, keeps, 6, of_value).map(|ends| told(t, keeps, ends));
    // Too short past its bracket, the bracket is the value's own first letter where it may be.
    let bracket = matches!(t.get(from), Some('<' | '[' | '(')).then(|| long(from + 1)).flatten();
    bracket.or_else(|| long(from))
}

/// The shapes services give their keys.
fn shapes(t: Text<'_>, at: usize) -> Option<Match> {
    if !starts_word(t, at) {
        return None;
    }
    let dashed = |c: char| is_word(c) || c == '-';
    let ends = |start: &str, n: usize, of: &dyn Fn(char) -> bool| least(t, word(t, at, start)?, n, of);
    let hub = || {
        let letter = word(t, at, "gh")?;
        t.get(letter).filter(|c| c.is_ascii_lowercase())?;
        least(t, word(t, letter + 1, "_")?, 6, is_word)
    };
    let three = || Some(run(t, ends("eyJ", 6, &dashed)?, |c| dashed(c) || c == '.'));
    let end = ends("sk-", 6, &dashed)
        .or_else(|| ends("xai-", 6, &dashed))
        .or_else(|| ends("gsk_", 6, &is_word))
        .or_else(hub)
        .or_else(|| ends("github_pat_", 6, &is_word))
        .or_else(|| ends("AIza", 6, &dashed))
        .or_else(|| ends("ya29.", 6, &|c| dashed(c) || c == '.'))
        .or_else(|| ends("GOCSPX-", 6, &dashed))
        .or_else(three)
        .or_else(|| ends("1//", 10, &dashed))?;
    Some(Match::Out { keeps: at, ends: end })
}

/// The first name and password in an address, or in several run together, that stand before a host: to the last `@`, since the
/// password may hold a `/` or an `@` of its own; `https://host:8443/@name` has a port and a path, and one
/// after it may have a login. The run goes to the first space, quote or bracket, and is read once.
fn login(t: Text<'_>, at: usize) -> Option<Match> {
    let first = word(t, at, "://")?;
    let ends = least(t, first, 1, |c| !is_space(c) && !matches!(c, '"' | '\'' | '<' | '>'))?;
    let stays = Some(Match::Stays { ends });
    let Some(last) = t[first..ends].iter().rposition(|c| *c == '@').map(|i| first + i) else { return stays };
    let mut keeps = first;
    loop {
        let stop = run(t, keeps, |c| !matches!(c, '/' | ':' | '@'));
        if stop >= last {
            return stays;
        }
        if t[stop] == ':' {
            let digits = run(t, stop + 1, |c| c.is_ascii_digit());
            let port = (1..=5).contains(&(digits - stop - 1)) && digits < last && t[digits] == '/';
            // One with a port has no login of its own; one after it may.
            if !port {
                return Some(Match::Within { keeps, from: last, ends });
            }
        }
        let Some(next) = (stop..ends).find(|at| word(t, *at, "://").is_some_and(|end| end <= ends)) else {
            return stays;
        };
        keeps = next + 3;
    }
}

/// A name alone before an address's host.
fn name(t: Text<'_>, at: usize) -> Option<Match> {
    let keeps = word(t, at, "://")?;
    let ends = least(t, keeps, 1, |c| !is_space(c) && !matches!(c, '/' | '"' | '\'' | '<' | '>' | '@'))?;
    Some(Match::Out { keeps, ends: word(t, ends, "@")? })
}

/// Where `w` ends, when it stands at `at`.
fn word(t: Text<'_>, at: usize, w: &str) -> Option<usize> {
    let mut end = at;
    for c in w.chars() {
        if t.get(end) != Some(&c) {
            return None;
        }
        end += 1;
    }
    Some(end)
}

/// The same whatever the case of its letters, each put into capitals and back as Java does; `w` in small letters.
fn any_case(t: Text<'_>, at: usize, w: &str) -> Option<usize> {
    let end = at + w.len();
    // An ASCII letter's answer is known without the tables, and a long line asks for millions of them.
    let small = |c: char| match c {
        '\0'..='\x7f' => u32::from(c.to_ascii_lowercase()),
        _ => kotlin::lowercase_code_point(kotlin::uppercase_code_point(u32::from(c))),
    };
    let stands = t.get(at..end)?.iter().zip(w.chars()).all(|(c, w)| *c == w || small(*c) == u32::from(w));
    stands.then_some(end)
}

/// Past `c`, when it stands at `at`.
fn optional(t: Text<'_>, at: usize, c: char) -> usize {
    if t.get(at) == Some(&c) { at + 1 } else { at }
}

/// Past every character from `at` that `of` holds for.
fn run(t: Text<'_>, at: usize, of: impl Fn(char) -> bool) -> usize {
    let mut end = at;
    while t.get(end).is_some_and(|c| of(*c)) {
        end += 1;
    }
    end
}

/// The same, when there are `n` or more.
fn least(t: Text<'_>, at: usize, n: usize, of: impl Fn(char) -> bool) -> Option<usize> {
    let end = run(t, at, of);
    (end >= at + n).then_some(end)
}

/// `\w`.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A space or a tab.
fn is_blank(c: char) -> bool {
    matches!(c, ' ' | '\t')
}

/// `\s`: Java's six.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `\b` before a character of a word: none stands before it, nor a mark over a letter or a digit. Java looks for what a mark
/// is over a UTF-16 unit at a time, so half a pair ends the look: such a mark, or such a letter, is over nothing.
fn starts_word(t: Text<'_>, at: usize) -> bool {
    if !t.get(at).is_some_and(|c| is_word(*c)) {
        return false;
    }
    let mark = |c: char| kotlin::is_non_spacing_mark(u32::from(c));
    let Some(before) = at.checked_sub(1).map(|b| t[b]) else { return true };
    if !mark(before) {
        return !is_word(before);
    }
    let mut over = t[..at].iter().rev().map(|c| u16::try_from(u32::from(*c)).ok());
    let base = over.find(|unit| !unit.is_some_and(|u| kotlin::is_non_spacing_mark(u32::from(u)))).flatten();
    !base.is_some_and(kotlin::is_letter_or_digit)
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::*;

    /// The first letters looked at are the names' own, in either case, and a letter that is one of them only once folded.
    #[test]
    fn a_flag_is_known_by_its_first_letter_whatever_its_case() {
        for name in FLAGS {
            let (small, large) = (name.to_string(), name.to_uppercase());
            for name in [small.as_str(), large.as_str()] {
                assert!(name.starts_with(begins_flag), "{name}");
                assert_eq!(scrub(&format!("run --my-{name} abc1")), format!("run --my-{name} {PLACE}"));
            }
        }
        for folded in ["\u{212a}ey", "\u{17f}ecret"] {
            assert_eq!(scrub(&format!("--{folded} abc1")), format!("--{folded} {PLACE}"));
        }
        assert_eq!(scrub("--level abc1"), "--level abc1");
    }

    /// A line that begins the same thing over and over is not read again from each beginning (`aVeryLongLineIsGoneOver`).
    #[test]
    fn a_very_long_line_is_gone_over_once() {
        let pieces = [
            "-",
            "--a",
            "--key",
            "--my-",
            "://",
            "://a:",
            "://a:b",
            "https://a:b/c?d=",
            "@",
            "://@",
            "Bearer ",
            "authorization=a ",
            "authorization",
            "key ",
            "key=",
            "token:",
            "JSON input:",
            "for input '",
            "\"a:",
            "\\\"",
            "eyJ",
            "eyJaaaaaa.",
            "sk-",
            "1//",
            "?code=",
            "cookie:",
            "key provided ",
            " ",
            "\u{301}",
        ];
        let took = |piece: &str, length: usize| {
            let line = piece.repeat(length / piece.len());
            let began = Instant::now();
            assert!(!scrub(&line).is_empty());
            began.elapsed()
        };
        for piece in pieces {
            // A slow machine is slow at both lengths. Gone over once, eight times the line is eight times the time; read again
            // from each beginning, it is sixty-four. A computer that is called away for a moment is timed again, five times at most.
            let mut times = Vec::new();
            let once = (0..5).any(|_| {
                let (short, long) = (took(piece, 12_500), took(piece, 100_000));
                times.push((short, long));
                long < 24 * short + Duration::from_millis(100)
            });
            assert!(once, "{piece} took, short and then long, {times:?}");
        }
    }
}
