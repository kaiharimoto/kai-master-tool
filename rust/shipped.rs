//! What of a source is shipped: everything but what stands there for its tests alone. For the tests that read the sources, whichever crate they
//! are of: `#[path = "../../../shipped.rs"] mod shipped;`.
//!
//! A test's item is taken out by itself and what follows it is read on (B1584). Cut off at the first `#[cfg(test)]`, a file whose `mod tests;`
//! or test's own function stands near its top was hardly read at all.

use std::fs;
use std::path::PathBuf;

/// What is on a test's item.
const ON: [&str; 2] = ["#[cfg(test)]", "#[cfg(all(test,"];

/// `text` without its items under `#[cfg(test)]` and `#[cfg(all(test, …))]`, wherever they stand. Its lines keep their numbers.
#[must_use]
pub fn own(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    // What stands after the last of them is taken as it is.
    let last = ON.iter().filter_map(|on| text.rfind(on)).max().map_or(0, |at| at + 1);
    while at < last {
        let rest = &text[at..];
        if ON.iter().any(|on| rest.starts_with(on)) {
            let end = at + item(rest);
            out.extend(text[at..end].chars().filter(|c| *c == '\n'));
            at = end;
        } else {
            let end = at + piece(rest);
            out.push_str(&text[at..end]);
            at = end;
        }
    }
    out.push_str(&text[at..]);
    out
}

/// The modules `text` brings in for its tests alone, each of which stands in a file of its own.
#[must_use]
#[allow(dead_code)] // Not every test that reads the sources has to know.
pub fn modules_of_tests(text: &str) -> Vec<&str> {
    let named = text.split("#[cfg(test)]\nmod ").skip(1).filter_map(|rest| rest.split_once(';'));
    named.map(|(name, _)| name).filter(|name| name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).collect()
}

/// `files` without those one of them brings in for its tests alone, and without what those bring in in turn. Such a module stands in a file of its
/// own, in the folder of its name, or beside the file that is its folder's own; and what it brings in, in a folder of its name.
#[must_use]
#[allow(dead_code)] // As above.
pub fn without_tests(files: Vec<PathBuf>) -> Vec<PathBuf> {
    let of_tests: Vec<PathBuf> = files
        .iter()
        .flat_map(|path| {
            let text = fs::read_to_string(path).expect("a source");
            let own = ["mod.rs", "lib.rs", "main.rs"].iter().any(|name| path.ends_with(name));
            let beside = path.parent().expect("a folder");
            let folder = if own { beside.to_path_buf() } else { path.with_extension("") };
            // Or by a path, from the folder this file is in.
            let by_path =
                text.split("#[cfg(test)]\n#[path = \"").skip(1).filter_map(|rest| rest.split_once("\"]\nmod "));
            let by_path = by_path.map(|(at, _)| beside.join(at));
            let named = modules_of_tests(&text).into_iter().map(|name| folder.join(format!("{name}.rs")));
            named.chain(by_path).collect::<Vec<_>>()
        })
        .collect();
    files
        .into_iter()
        .filter(|path| !of_tests.iter().any(|of| path == of || path.starts_with(of.with_extension(""))))
        .collect()
}

/// How long the first piece of `s` is: a comment, a string or a character whole, for what stands in one is no code; else one letter.
#[must_use]
pub fn piece(s: &str) -> usize {
    let through = |from: usize, end: &str| s[from..].find(end).map_or(s.len(), |at| from + at + end.len());
    if s.starts_with("//") {
        return s.find('\n').unwrap_or(s.len());
    }
    if s.starts_with("/*") {
        return through(2, "*/");
    }
    if let Some(hashes) = raw(s) {
        let opens = s.find('"').unwrap_or_default() + 1;
        return through(opens, &format!("\"{}", "#".repeat(hashes)));
    }
    let quote = s.chars().next();
    // A lifetime's mark opens nothing: 'a' is a letter, and 'a alone is not.
    let letter = quote == Some('\'') && (s[1..].starts_with('\\') || s.chars().nth(2) == Some('\''));
    if quote == Some('"') || letter {
        let mut escaped = false;
        for (at, c) in s.char_indices().skip(1) {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if Some(c) == quote {
                return at + 1;
            }
        }
        return s.len();
    }
    // A name is one piece: the r of `for"` begins no raw string.
    let name = s.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(s.len());
    if name > 0 { name } else { quote.map_or(0, char::len_utf8) }
}

/// With how many `#` a raw string that `s` begins with is framed; none where it begins with none.
fn raw(s: &str) -> Option<usize> {
    let framed = s.strip_prefix('b').or_else(|| s.strip_prefix('c')).unwrap_or(s).strip_prefix('r')?;
    let bare = framed.trim_start_matches('#');
    bare.starts_with('"').then_some(framed.len() - bare.len())
}

/// How long the item is that the attribute `s` begins with is on: its other attributes and its comments, and itself to its end.
fn item(s: &str) -> usize {
    let mut at = 0;
    // What stands before it.
    loop {
        let rest = &s[at..];
        let blank = rest.len() - rest.trim_ascii_start().len();
        if blank > 0 {
            at += blank;
        } else if rest.starts_with("//") || rest.starts_with("/*") {
            at += piece(rest);
        } else if rest.starts_with("#[") {
            at += bracketed(rest);
        } else {
            break;
        }
    }
    let words = s[at..].split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|word| !word.is_empty());
    let mut words = words.skip_while(|word| ["pub", "crate", "super", "self", "in"].contains(word));
    let (first, second) = (words.next().unwrap_or_default(), words.next().unwrap_or_default());
    // These go on to their semicolon past any bracket; a field, a branch and a value of a list end at a comma.
    let to_semicolon =
        ["use", "const", "static", "let", "type"].contains(&first) && !["fn", "unsafe"].contains(&second);
    let is_item = to_semicolon
        || [
            "fn",
            "mod",
            "impl",
            "struct",
            "enum",
            "trait",
            "unsafe",
            "async",
            "extern",
            "const",
            "macro_rules",
            "thread_local",
        ]
        .contains(&first);
    let mut deep = 0_i32;
    while at < s.len() {
        let rest = &s[at..];
        let long = piece(rest);
        match rest.as_bytes()[0] {
            b'(' | b'[' | b'{' => deep += 1,
            // What it stands in ends before it did.
            b')' | b']' | b'}' if deep == 0 => return at,
            b')' | b']' => deep -= 1,
            b'}' => {
                deep -= 1;
                if deep == 0 && !to_semicolon {
                    return at + long;
                }
            }
            b';' if deep == 0 => return at + long,
            b',' if deep == 0 && !is_item => return at + long,
            _ => {}
        }
        at += long;
    }
    s.len()
}

/// How long the bracket is that `s` begins with, a `#` before it.
fn bracketed(s: &str) -> usize {
    let (mut at, mut deep) = (0, 0);
    while at < s.len() {
        let rest = &s[at..];
        at += piece(rest);
        match rest.as_bytes()[0] {
            b'[' => deep += 1,
            b']' => {
                deep -= 1;
                if deep == 0 {
                    return at;
                }
            }
            _ => {}
        }
    }
    s.len()
}
