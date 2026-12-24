//! `core/ai/rules/Wikitext.kt`: `MediaWiki` wikitext as readable text, for the rulings and archetype pages fetched from
//! Yugipedia. Not a renderer: templates are not fetched or run. The few that carry the page's words are written out (a
//! ruling, a decklist, a combo, and those that stand for their first argument); every other is dropped. Links become
//! their label, references and comments go, lists become `- ` and `1. ` lines. Whatever quotes the text says where it is
//! from ([`super::yugipedia::ATTRIBUTION`]).
//!
//! Parity lane: `ai-rules`.

use std::borrow::Cow;
use std::sync::LazyLock;

use crate::ai::web::html_text;
use crate::kotlin::{self, regex::Regex};

/// `Wikitext.Ruling`: one ruling, where it comes from, and the headings it stands under, which say whose it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ruling {
    /// `question`: when it has one.
    pub question: Option<String>,
    /// `answer`.
    pub answer: String,
    /// `cite`: a question number in Konami's database, or a reference in words.
    pub cite: Option<String>,
    /// `section`: "OCG Rulings › Q&A Rulings".
    pub section: Option<String>,
}

impl Ruling {
    /// `source`: where it comes from, in words.
    #[must_use]
    pub fn source(&self) -> Option<String> {
        let cite = self.cite.as_ref()?;
        let number = cite.encode_utf16().all(kotlin::is_digit);
        Some(if number { format!("Konami OCG Card Database, Q&A #{cite}") } else { cite.clone() })
    }

    /// `line()`: one item of a list, for Ai.
    #[must_use]
    pub fn line(&self) -> String {
        let section = self.section.as_ref().map(|s| format!("[{s}] ")).unwrap_or_default();
        let said = match &self.question {
            Some(q) => format!("Q: {q}\n  A: {}", self.answer),
            None => self.answer.clone(),
        };
        let source = self.source().map(|s| format!(" (source: {s})")).unwrap_or_default();
        format!("- {section}{said}{source}")
    }
}

/// `Wikitext.Section`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// `level`: 0 for the text before the first heading.
    pub level: usize,
    /// `title`.
    pub title: String,
    /// `body`: its own text, a subsection being a section of its own.
    pub body: String,
}

/// Templates that stand for their first argument.
const LINKISH: &[&str] = &["card", "c", "arch", "archetype", "series", "char", "character", "nowrap", "ruby"];

/// Templates whose named parameters are the page's content.
const LISTS: &[&str] = &["decklist", "combo steps"];

/// Sections that hold no rulings, however their bullets look.
const NOT_RULINGS: &[&str] = &["references", "see also", "external links", "navigation", "sources"];

macro_rules! pattern {
    ($name:ident, $icase:literal, $pattern:literal) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern, $icase));
    };
}

pattern!(COMMENT, false, r"<!--[\s\S]*?(-->|$)");
pattern!(REF_SELF, true, r"<ref\b[^>]*/>");
pattern!(REF_PAIR, true, r"<ref\b[^>]*>[\s\S]*?</ref\s*>");
pattern!(REF_ANY, true, r"<ref\b([^>]*?)(/>|>([\s\S]*?)</ref\s*>)");
pattern!(REF_NAME, true, r#"name\s*=\s*"?([^"/>]+)"?"#);
pattern!(REF_NAMED, true, r#"<ref\s+name\s*=\s*"?([^"/>]+?)"?\s*>([\s\S]*?)</ref\s*>"#);
pattern!(REFERENCES, true, r"<references\b[^>]*/>|<references\b[^>]*>[\s\S]*?</references\s*>");
pattern!(EXTERNAL_LINK, false, r"\[((?:https?:)?//[^\s\]]+)(?:\s+([^\]]*))?\]");
pattern!(BOLD_ITALIC, false, "'{2,5}");
pattern!(BR, true, r"<br\s*/?>");
pattern!(HTML_TAG, false, r"</?[a-zA-Z][a-zA-Z0-9]*(\s[^<>]*)?/?>");
pattern!(MAGIC_WORD, false, "__[A-Z]+__");
pattern!(LINE_END, false, r"\s*\n\s*");
pattern!(SPACES, false, "[ \t\u{A0}]{2,}");

/// The most templates and links inside each other that are read. Each is read by a call inside the last one's, and anyone may
/// write a page: Kotlin throws and its caller says so, but here a few thousand would stop the app.
const DEEPEST: usize = 40;

/// `s` with the marks of what stands deeper than [`DEEPEST`] left out, and its words kept.
fn shallow(s: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let (mut from, mut at, mut depth) = (0, 0, 0_usize);
    while let Some(mark) = s[at..].find(['{', '[', '}', ']']).map(|i| at + i) {
        let opens = s[mark..].starts_with("{{") || s[mark..].starts_with("[[");
        if !opens && !s[mark..].starts_with("}}") && !s[mark..].starts_with("]]") {
            at = mark + 1;
            continue;
        }
        at = mark + 2;
        if depth + usize::from(opens) > DEEPEST {
            out.push_str(&s[from..mark]);
            from = at;
        }
        depth = if opens { depth + 1 } else { depth.saturating_sub(1) };
    }
    if from == 0 {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[from..]);
    Cow::Owned(out)
}

/// `plain(wikitext)`.
#[must_use]
pub fn plain(wikitext: &str) -> String {
    let s = expand_templates(&strip_refs(&strip_comments(&shallow(wikitext))));
    let s = EXTERNAL_LINK.replace(&links(&s), "$2");
    let s = BR.replace(&BOLD_ITALIC.replace(&s, ""), "\n");
    let s = MAGIC_WORD.replace(&HTML_TAG.replace(&s, ""), "");
    lines(&html_text::decode(&s))
}

/// `rulings(wikitext)`: every ruling on a page: the bullets of its ruling sections, as answers with no question, and each
/// `{{Ruling}}`. A bullet nested under another belongs to it.
#[must_use]
pub fn rulings(wikitext: &str) -> Vec<Ruling> {
    let s = strip_comments(wikitext);
    let mut out: Vec<Ruling> = Vec::new();
    let mut section = String::new();
    // The headings over the line, by level: "OCG Rulings" over "Q&A Rulings".
    let mut headings: Vec<(usize, String)> = Vec::new();
    let refs: Vec<(String, String)> =
        REF_NAMED.find_all(&s).iter().map(|m| (kotlin::trim(m.group(1)).to_string(), m.group(2).to_string())).collect();
    let mut last_was_bullet = false;
    for line in logical_lines(&s) {
        let t = kotlin::trim(line);
        let under: Vec<&str> = headings.iter().map(|(_, title)| title.as_str()).collect();
        let under = Some(under.join(" › ")).filter(|u| !u.is_empty());
        if let Some((level, title)) = heading(t) {
            let title = plain_inline(&title);
            headings.retain(|(l, _)| *l < level);
            headings.push((level, title.clone()));
            section = kotlin::lowercase(&title);
            last_was_bullet = false;
        } else if t.starts_with("{{") {
            last_was_bullet = false;
            out.extend(template_end(t, 0).and_then(|end| ruling(&template(&t[2..end - 2]), under)));
        } else if t.starts_with('*') && !NOT_RULINGS.contains(&section.as_str()) {
            let bullet = t.trim_start_matches('*');
            let depth = t.len() - bullet.len();
            let text = plain_inline(bullet);
            if text.is_empty() {
                continue;
            }
            match out.last_mut() {
                Some(last) if depth > 1 && last_was_bullet => last.answer += &format!("\n- {text}"),
                _ => out.push(Ruling { question: None, answer: text, cite: ref_cite(t, &refs), section: under }),
            }
            last_was_bullet = true;
        } else if !t.is_empty() {
            last_was_bullet = false;
        }
    }
    out
}

/// A `{{Ruling}}`, its parameters named or in order: the question, the answer, the cite (a source in words wins).
fn ruling(t: &Template, section: Option<String>) -> Option<Ruling> {
    if t.name != "ruling" {
        return None;
    }
    let at = |i: usize| t.positional.get(i).map(String::as_str);
    let some = |s: Option<&str>| s.map(plain_inline).filter(|s| !s.is_empty());
    let question = some(t.named(&["q", "question"]).or(at(0)));
    let answer = some(t.named(&["a", "answer"]).or(at(1))).unwrap_or_default();
    let cite = some(t.named(&["source"]).or(t.named(&["cite"])).or(at(2)));
    (question.is_some() || !answer.is_empty()).then_some(Ruling { question, answer, cite, section })
}

/// A bullet's source: its first reference, in words, written on the line, or only named there and written once elsewhere.
fn ref_cite(line: &str, refs: &[(String, String)]) -> Option<String> {
    let found = REF_ANY.find(line)?;
    let body = found.group(3);
    let named = || {
        let name = REF_NAME.find(found.group(1))?;
        let name = kotlin::trim(name.group(1)).to_string();
        refs.iter().rfind(|(n, _)| *n == name).map(|(_, body)| body.clone())
    };
    let body = if kotlin::is_blank(body) { named().unwrap_or_default() } else { body.to_string() };
    Some(plain_inline(&body)).filter(|b| !b.is_empty())
}

/// `sections(wikitext)`: the page cut at its headings.
#[must_use]
pub fn sections(wikitext: &str) -> Vec<Section> {
    let mut out = Vec::new();
    let mut open = Section { level: 0, title: String::new(), body: String::new() };
    let mut flush = |open: Section| {
        let body = plain(&open.body);
        if open.level > 0 || !body.is_empty() {
            out.push(Section { body, ..open });
        }
    };
    for line in logical_lines(&strip_comments(wikitext)) {
        if let Some((level, title)) = heading(kotlin::trim(line)) {
            let next = Section { level, title: plain_inline(&title), body: String::new() };
            flush(std::mem::replace(&mut open, next));
        } else {
            open.body += line;
            open.body.push('\n');
        }
    }
    flush(open);
    out
}

/// `HEADING.matchEntire(line)`, whose pattern looks back at its first group: `(={1,6})\s*(.+?)\s*\1`. The marks on each
/// side, as many as leave a title of one character or more on one line, and the title between.
fn heading(line: &str) -> Option<(usize, String)> {
    let space = |c: char| matches!(c, ' ' | '\t' | '\n' | '\u{B}' | '\u{C}' | '\r');
    let ends_line = |c: char| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}');
    let marks = |s: &mut dyn Iterator<Item = char>| s.take_while(|c| *c == '=').count();
    let most = marks(&mut line.chars()).min(marks(&mut line.chars().rev())).min(6);
    (1..=most).rev().filter(|n| line.len() > 2 * n).find_map(|n| {
        let middle = &line[n..line.len() - n];
        let title = middle.trim_matches(space);
        if title.is_empty() {
            // Only space between the marks: the last of it that `.` takes is the title.
            middle.chars().rev().find(|c| !ends_line(*c)).map(|c| (n, c.to_string()))
        } else {
            (!title.contains(ends_line)).then(|| (n, title.to_string()))
        }
    })
}

fn strip_comments(s: &str) -> String {
    COMMENT.replace(s, "")
}

fn strip_refs(s: &str) -> String {
    REFERENCES.replace(&REF_PAIR.replace(&REF_SELF.replace(s, ""), ""), "")
}

/// [`plain`] on one line: for a question, an answer, a title.
fn plain_inline(s: &str) -> String {
    kotlin::trim(&LINE_END.replace(&plain(s), " ")).to_string()
}

/// How many bytes the character at `i` takes.
fn step(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(1, char::len_utf8)
}

/// The text split into lines, but a template running over several stays in the line it began on.
fn logical_lines(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut i, mut depth) = (0, 0, 0);
    while i < s.len() {
        let rest = &s[i..];
        if rest.starts_with("{{") {
            depth += 1;
            i += 2;
        } else if rest.starts_with("}}") && depth > 0 {
            depth -= 1;
            i += 2;
        } else if rest.starts_with('\n') && depth == 0 {
            out.push(&s[start..i]);
            i += 1;
            start = i;
        } else {
            i += step(s, i);
        }
    }
    if start < s.len() {
        out.push(&s[start..]);
    }
    out
}

/// The place just past what closes what opens at `from`; none when it never closes.
fn closing(s: &str, from: usize, open: &str, close: &str) -> Option<usize> {
    let mut depth = 0;
    let mut i = from;
    while i < s.len() {
        let rest = &s[i..];
        if rest.starts_with(open) {
            depth += 1;
            i += open.len();
        } else if rest.starts_with(close) {
            depth -= 1;
            i += close.len();
            if depth == 0 {
                return Some(i);
            }
        } else {
            i += step(s, i);
        }
    }
    None
}

fn template_end(s: &str, from: usize) -> Option<usize> {
    closing(s, from, "{{", "}}")
}

struct Template {
    name: String,
    positional: Vec<String>,
    params: Vec<(String, String)>,
}

impl Template {
    fn named(&self, keys: &[&str]) -> Option<&str> {
        self.params.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.as_str())
    }
}

/// A template's inside cut into its name and parameters at top-level pipes.
fn template(inner: &str) -> Template {
    let mut parts = Vec::new();
    let (mut templates, mut links, mut start, mut i) = (0, 0, 0, 0);
    while i < inner.len() {
        let rest = &inner[i..];
        let two = |mark: &str| rest.starts_with(mark);
        if two("{{") || two("}}") {
            templates += if two("{{") { 1 } else { -1 };
            i += 2;
        } else if two("[[") || two("]]") {
            links += if two("[[") { 1 } else { -1 };
            i += 2;
        } else if two("|") && templates <= 0 && links <= 0 {
            parts.push(&inner[start..i]);
            i += 1;
            start = i;
        } else {
            i += step(inner, i);
        }
    }
    parts.push(&inner[start..]);
    let name = kotlin::lowercase(&kotlin::trim(parts[0]).replace('_', " "));
    let mut out = Template { name, positional: Vec::new(), params: Vec::new() };
    for p in &parts[1..] {
        let (key, value) = p.split_once('=').map_or(("", ""), |(k, v)| (kotlin::trim(k), v));
        let named = key.encode_utf16().all(|c| kotlin::is_letter_or_digit(c) || [32, 45, 95].contains(&c));
        if !key.is_empty() && named {
            out.params.push((kotlin::lowercase(key), kotlin::trim(value).to_string()));
        } else {
            out.positional.push(kotlin::trim(p).to_string());
        }
    }
    out
}

/// Every template replaced by the text it stands for, or by nothing.
fn expand_templates(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while let Some(open) = s[i..].find("{{").map(|o| i + o) {
        out += &s[i..open];
        // Never closed: drop the rest rather than show raw template syntax.
        let Some(end) = template_end(s, open) else { return out };
        out += &render(&template(&s[open + 2..end - 2]));
        i = end;
    }
    out + &s[i..]
}

fn render(t: &Template) -> String {
    let first = t.positional.first().map(|p| plain_inline(p));
    match t.name.as_str() {
        "ruling" => {
            let of = |keys: &[&str]| t.named(keys).map(plain_inline).unwrap_or_default();
            let (q, a) = (of(&["q", "question"]), of(&["a", "answer"]));
            let q = if q.is_empty() { q } else { format!("Q: {q}\n") };
            format!("\n{q}A: {a}\n")
        }
        name if LINKISH.contains(&name) => first.unwrap_or_default(),
        name if LISTS.contains(&name) => {
            let mut out = "\n".to_string();
            if let Some(first) = first {
                out += &format!("{first}\n");
            }
            for (key, value) in &t.params {
                let v = plain(value);
                if v.is_empty() {
                    continue;
                }
                let mut rest = key.chars();
                let label = rest.next().map(|c| kotlin::uppercase(&c.to_string())).unwrap_or_default() + rest.as_str();
                let list = v.contains('\n') || v.starts_with("- ") || v.starts_with("1. ");
                out += &if list { format!("{label}:\n{v}\n") } else { format!("{label}: {v}\n") };
            }
            out
        }
        _ => String::new(),
    }
}

/// `[[Page|label]]` to its label, `[[Page]]` to the page; files and categories removed.
fn links(s: &str) -> String {
    let mut out = String::new();
    let mut i = 0;
    while let Some(open) = s[i..].find("[[").map(|o| i + o) {
        out += &s[i..open];
        // Matching brackets, since a file's caption can hold links of its own.
        let Some(end) = closing(s, open, "[[", "]]") else { return out + &s[open..] };
        out += &link_text(&s[open + 2..end - 2]);
        i = end;
    }
    out + &s[i..]
}

fn link_text(inner: &str) -> String {
    let (target, label) = inner.split_once('|').map_or((inner, None), |(t, l)| (t, Some(l)));
    let target = kotlin::trim(target);
    let namespace = target.split_once(':').map_or("", |(ns, _)| ns);
    if ["file", "image", "category"].contains(&kotlin::lowercase(kotlin::trim(namespace)).as_str()) {
        return String::new();
    }
    if let Some(label) = label {
        return kotlin::trim(&links(label)).to_string();
    }
    let page = target.strip_prefix(':').unwrap_or(target);
    let page = page.split('#').next().unwrap_or(page);
    if page.is_empty() { target.split_once('#').map_or(target, |(_, at)| at).to_string() } else { page.to_string() }
}

/// Headings as plain lines, lists as `- ` and `1. `, table markup gone, spaces squeezed, one blank line at most.
fn lines(s: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut counters = [0; 8];
    for raw in s.split('\n') {
        let mut t = SPACES.replace(kotlin::trim(raw), " ");
        if let Some((_, title)) = heading(&t) {
            out.extend([String::new(), title, String::new()]);
            counters = [0; 8];
            continue;
        }
        if ["{|", "|}", "|-"].iter().any(|m| t.starts_with(m)) {
            continue;
        }
        if (t.starts_with('|') && !t.starts_with("||")) || t.starts_with('!') {
            let cell = t.strip_prefix("|+").unwrap_or(&t[1..]);
            t = kotlin::trim(&cell.replace("||", " | ").replace("!!", " | ")).to_string();
        }
        let text = t.trim_start_matches(['*', '#', ':', ';']);
        let marks = t.len() - text.len();
        if marks > 0 {
            let text = kotlin::trim(text);
            let depth = marks.min(counters.len());
            let indent = "  ".repeat(depth - 1);
            let mark = t.as_bytes()[marks - 1];
            // A numbered item counts on at its depth; anything else at a depth restarts the count there.
            counters[depth - 1] = if mark == b'#' { counters[depth - 1] + 1 } else { 0 };
            counters[depth..].fill(0);
            t = match mark {
                b'*' => format!("{indent}- {text}"),
                b'#' => format!("{indent}{}. {text}", counters[depth - 1]),
                _ => format!("{indent}{text}"),
            };
        } else if !t.is_empty() {
            counters = [0; 8];
        }
        out.push(t);
    }
    // One blank line at most, none at either end.
    let mut result = String::new();
    let mut blank = false;
    for line in &out {
        if kotlin::is_blank(line) {
            blank = !result.is_empty();
            continue;
        }
        if !result.is_empty() {
            result += if blank { "\n\n" } else { "\n" };
        }
        result += kotlin::trim_end(line);
        blank = false;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_of_templates_inside_each_other_is_read() {
        let small = std::thread::Builder::new().stack_size(1024 * 1024).spawn(|| {
            for (open, close) in [("{{card|", "}}"), ("[[a|", "]]"), ("{{card|[[a|", "]]}}")] {
                let page = format!("before {}a word{} after", open.repeat(2_000), close.repeat(2_000));
                let read = plain(&page);
                assert!(read.starts_with("before") && read.ends_with("after"), "{open}");
                assert_eq!(rulings(&format!("== Rulings ==\n* {page}")).len(), 1, "{open}");
                assert_eq!(sections(&format!("== One ==\n{page}")).len(), 1, "{open}");
            }
        });
        small.expect("a thread").join().expect("read to its end");
    }

    #[test]
    fn what_a_page_holds_is_kept_whole() {
        let deep = format!("{}a{}", "{{card|".repeat(DEEPEST), "}}".repeat(DEEPEST));
        assert!(matches!(shallow(&deep), Cow::Borrowed(_)));
        let left = shallow(&format!("[[x|{deep}]] {{{{b}}}}")).into_owned();
        assert_eq!(left, format!("[[x|{}card|a{}]] {{{{b}}}}", "{{card|".repeat(39), "}}".repeat(39)));
    }
}
