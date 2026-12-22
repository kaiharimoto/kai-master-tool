//! `core/ai/course/CourseReading.kt`: a course read closely. A chapter's numbered sections and which of them the notes
//! cover (`Sections`), the cards a text names (`CardMentions`), the whole course searched at once (`CourseSearch`), and
//! the replays held out for the exam (`ReplayExam`).
//!
//! Parity lane: `course-study`.

use std::collections::BTreeSet;
use std::sync::LazyLock;

use super::course::{Course, ReplayRef};
use super::{chapters, db_replay, study_chunks, words_of};
use crate::ai::{take, text_of, units};
use crate::kotlin::{self, regex::Regex};

/// `Sections.Section`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Its number, from 1.
    pub n: i32,
    /// Its title.
    pub title: String,
    /// Its text.
    pub text: String,
}

impl Section {
    /// `words`.
    #[must_use]
    pub fn words(&self) -> usize {
        chapters::words(&self.text)
    }

    /// Its heading and its text, as the study reads it.
    fn headed(&self) -> String {
        format!("## \u{a7}{} {}\n\n{}", self.n, self.title, self.text)
    }
}

/// `Sections.MIN_WORDS`: a section under this is not one the notes must cite.
pub const MIN_WORDS: usize = 40;
/// `Sections.PART`: a chapter without headings is cut into parts about this long, in UTF-16 units.
pub const SECTION_PART: usize = 2_400;
/// `Sections.LONGEST`: the most words a section holds.
pub const LONGEST: usize = study_chunks::WORDS;

static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(#{1,6})\s+(.+?)\s*#*\s*$", false));
static CITE: LazyLock<Regex> = LazyLock::new(|| Regex::new("\u{a7}\\s*(\\d{1,3})", false));
static BRACKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[(\[][^)\]\n]{0,200}[)\]]", false));
static UNIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b(ch(?:apter)?|replay)\.?\s*(\d{1,3})", true));

/// `Sections.of(text)`: the sections, at the headings, else in parts at blank lines, a long one cut further.
#[must_use]
pub fn sections(text: &str) -> Vec<Section> {
    let lines = kotlin::lines(text);
    let heads: Vec<usize> = (0..lines.len()).filter(|i| HEADING.matches(lines[*i])).collect();
    let raw: Vec<(String, String)> = if heads.len() >= 2 {
        let mut titled: Vec<(String, String)> = Vec::new();
        if heads[0] > 0 {
            titled.push(("Opening".to_string(), lines[..heads[0]].join("\n")));
        }
        for (k, at) in heads.iter().enumerate() {
            let end = heads.get(k + 1).copied().unwrap_or(lines.len());
            let title = HEADING.find(lines[*at]).map_or(String::new(), |m| kotlin::trim(m.group(2)).to_string());
            titled.push((title, lines[at + 1..end].join("\n")));
        }
        titled
            .into_iter()
            .flat_map(|(title, body)| {
                cut(&body, LONGEST).into_iter().enumerate().map(move |(k, piece)| {
                    (if k == 0 { title.clone() } else { format!("{title}, part {}", k + 1) }, piece)
                })
            })
            .collect()
    } else {
        let mut pieces: Vec<String> = Vec::new();
        let mut buffer = String::new();
        for line in &lines {
            buffer.push_str(line);
            buffer.push('\n');
            if kotlin::is_blank(line) && kotlin::length(&buffer) >= SECTION_PART {
                pieces.push(std::mem::take(&mut buffer));
            }
        }
        if !kotlin::is_blank(&buffer) {
            pieces.push(buffer);
        }
        pieces
            .iter()
            .flat_map(|p| cut(p, LONGEST))
            .enumerate()
            .map(|(i, body)| (format!("Part {}", i + 1), body))
            .collect()
    };
    (1..)
        .zip(raw.into_iter().filter(|(t, body)| !kotlin::is_blank(body) || !kotlin::is_blank(t)))
        .map(|(n, (title, body))| Section { n, title, text: kotlin::trim(&body).to_string() })
        .collect()
}

const NEWLINE: u16 = 0x0a;

/// `cut(body, limit)`: `body` in pieces of at most `limit` words, each cut at the last blank line past the limit's
/// half, else at the last line break, else at the space after the limit's last word.
fn cut(body: &str, limit: usize) -> Vec<String> {
    let all = units(body);
    let mut rest = &all[..];
    let mut out: Vec<String> = Vec::new();
    while let Some(end) = word_end(rest, limit) {
        let half = word_end(rest, (limit / 2).max(1)).unwrap_or(0);
        let first = word_end(rest, 1).unwrap_or(0);
        let at = last_blank_line(rest, half, end)
            .or_else(|| rest[..=end.min(rest.len() - 1)].iter().rposition(|u| *u == NEWLINE).filter(|i| *i >= first))
            .unwrap_or(end);
        out.push(text_of(&rest[..at]));
        rest = &rest[at..];
    }
    out.push(text_of(rest));
    out.retain(|p| !kotlin::is_blank(p));
    if out.is_empty() { vec![body.to_string()] } else { out }
}

/// Where the last blank line (`\n[ \t\r]*\n`) found from `from` on starts, at or before `end`.
fn last_blank_line(s: &[u16], from: usize, end: usize) -> Option<usize> {
    let mut last = None;
    let mut i = from;
    while i < s.len() && i <= end {
        if s[i] == NEWLINE {
            let mut j = i + 1;
            while j < s.len() && matches!(s[j], 0x20 | 0x09 | 0x0d) {
                j += 1;
            }
            if s.get(j) == Some(&NEWLINE) {
                last = Some(i);
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    last
}

fn white(unit: u16) -> bool {
    char::from_u32(u32::from(unit)).is_some_and(kotlin::is_whitespace_char)
}

/// Where the `n`th word of `s` ends, when more words follow it; none when `s` holds no more than `n` words.
fn word_end(s: &[u16], n: usize) -> Option<usize> {
    let mut count = 0;
    let mut i = 0;
    let mut end = None;
    while i < s.len() {
        while i < s.len() && white(s[i]) {
            i += 1;
        }
        let from = i;
        while i < s.len() && !white(s[i]) {
            i += 1;
        }
        if s[from..i].iter().any(|u| kotlin::is_letter_or_digit(*u)) {
            count += 1;
            if count == n {
                end = Some(i);
            }
            if count > n {
                return end;
            }
        }
    }
    None
}

/// `Sections.numbered(text)`: each section headed by its number: what the notes cite.
#[must_use]
pub fn numbered(text: &str) -> String {
    let parts = sections(text);
    if parts.is_empty() {
        return text.to_string();
    }
    parts.iter().map(Section::headed).collect::<Vec<_>>().join("\n\n")
}

/// `Sections.only(text, first, last)`: sections `first` to `last` alone, headed as [`numbered`] heads them.
#[must_use]
pub fn only(text: &str, first: i32, last: i32) -> String {
    let kept: Vec<String> =
        sections(text).iter().filter(|s| (first..=last).contains(&s.n)).map(Section::headed).collect();
    kept.join("\n\n")
}

fn numbers(text: &str) -> Vec<i32> {
    CITE.find_all(text).iter().filter_map(|m| kotlin::to_int_or_null(m.group(1))).collect()
}

/// The units a text names: "ch. 7" is `(true, 7)`, "replay 3" is `(false, 3)`.
fn units_named(text: &str) -> Vec<(bool, Option<i32>)> {
    UNIT.find_all(text)
        .iter()
        .map(|m| (kotlin::lowercase(m.group(1)).starts_with('c'), kotlin::to_int_or_null(m.group(2))))
        .collect()
}

/// `Sections.cited(notes, unit)`: the sections the notes cite of the chapter or replay `unit` ("ch. 7", "replay 3"; none
/// for any). A citation in brackets that names another unit is that unit's.
#[must_use]
pub fn cited(notes: &str, unit: Option<&str>) -> BTreeSet<i32> {
    let Some(own) = unit.and_then(|u| units_named(u).into_iter().next()) else {
        return numbers(notes).into_iter().collect();
    };
    let chars: Vec<char> = notes.chars().collect();
    let text = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let mut out = BTreeSet::new();
    let mut last = 0;
    // Each bracket on its own: it counts unless it names a unit that is not this one; what is outside counts.
    for b in BRACKET.find_all(notes) {
        out.extend(numbers(&text(last, b.start)));
        let named = units_named(b.value());
        if named.is_empty() || named.contains(&own) {
            out.extend(numbers(b.value()));
        }
        last = b.end;
    }
    out.extend(numbers(&text(last, chars.len())));
    out
}

/// `Sections.uncovered(text, notes, unit)`: the sections worth citing that the notes do not cite yet.
#[must_use]
pub fn uncovered(text: &str, notes: &str, unit: Option<&str>) -> Vec<Section> {
    let cited = cited(notes, unit);
    sections(text).into_iter().filter(|s| s.words() >= MIN_WORDS && !cited.contains(&s.n)).collect()
}

/// `Sections.coverage(text, notes, unit)`: sections cited of the sections worth citing.
#[must_use]
pub fn coverage(text: &str, notes: &str, unit: Option<&str>) -> (usize, usize) {
    let worth: Vec<i32> = sections(text).iter().filter(|s| s.words() >= MIN_WORDS).map(|s| s.n).collect();
    let cited = cited(notes, unit);
    (worth.iter().filter(|n| cited.contains(n)).count(), worth.len())
}

/// `CardMentions.find(text, names)`: every card of `names` that `text` names, in the order first named, each once: whole
/// names only, the longest at each place.
#[must_use]
pub fn mentions(text: &str, names: &[String]) -> Vec<String> {
    let mut known: Vec<(Vec<String>, &String)> = names
        .iter()
        .map(|name| (words_of(name), name))
        .filter(|(w, _)| w.len() > 1 || w.first().is_some_and(|w| kotlin::length(w) >= 4))
        .collect();
    known.sort_by_key(|(w, _)| std::cmp::Reverse(w.len()));
    let words = words_of(text);
    let mut found: Vec<String> = Vec::new();
    let mut i = 0;
    while i < words.len() {
        match known.iter().find(|(w, _)| words[i..].starts_with(w)) {
            Some((w, name)) => {
                if !found.contains(name) {
                    found.push((*name).clone());
                }
                i += w.len();
            }
            None => i += 1,
        }
    }
    found
}

/// `CourseSearch.Doc`: a document of the course; `reference` is how it is cited and read ("ch. 4", "replay 12").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    /// `ref`.
    pub reference: String,
    /// Its title.
    pub title: String,
    /// Its text.
    pub text: String,
}

/// `CourseSearch.Hit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// `ref`.
    pub reference: String,
    /// The document's title.
    pub title: String,
    /// The line, from 1.
    pub line: usize,
    /// The line with a little around it.
    pub excerpt: String,
    /// How well it fits.
    pub score: usize,
}

/// `CourseSearch.EXCERPT`.
pub const EXCERPT: usize = 360;

const STOP: [&str; 17] =
    ["the", "and", "of", "to", "in", "on", "for", "with", "is", "it", "a", "an", "or", "at", "by", "you", "your"];

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"([^\"]+)\"", false));
static ANY_QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("\"[^\"]*\"", false));

/// `CourseSearch.search(docs, query, limit)`: quoted words must stand together; other words may be anywhere in the line.
#[must_use]
pub fn search(docs: &[Doc], query: &str, limit: usize) -> Vec<Hit> {
    let norm = |s: &str| words_of(s).join(" ");
    let phrases: Vec<String> =
        QUOTED.find_all(query).iter().map(|m| norm(m.group(1))).filter(|p| !p.is_empty()).collect();
    let mut words: Vec<String> = Vec::new();
    for w in words_of(&ANY_QUOTED.replace(query, " ")) {
        if kotlin::length(&w) >= 2 && !STOP.contains(&w.as_str()) && !words.contains(&w) {
            words.push(w);
        }
    }
    if phrases.is_empty() && words.is_empty() {
        return Vec::new();
    }
    let mut hits = Vec::new();
    for d in docs {
        let lines = kotlin::lines(&d.text);
        for (i, line) in lines.iter().enumerate() {
            let n = norm(line);
            if n.is_empty() || !phrases.iter().all(|p| n.contains(p)) {
                continue;
            }
            let got = words.iter().filter(|w| n.contains(w.as_str())).count();
            if phrases.is_empty() && got < words.len().clamp(1, 2) {
                continue;
            }
            let around = &lines[i.saturating_sub(1)..(i + 2).min(lines.len())];
            hits.push(Hit {
                reference: d.reference.clone(),
                title: d.title.clone(),
                line: i + 1,
                excerpt: take(&around.iter().map(|l| kotlin::trim(l)).collect::<Vec<_>>().join(" "), EXCERPT),
                score: got * 2 + phrases.len() * 4 + usize::from(d.reference.contains("notes")),
            });
        }
    }
    hits.sort_by(|a, b| {
        b.score.cmp(&a.score).then_with(|| kotlin::compare(&a.reference, &b.reference)).then(a.line.cmp(&b.line))
    });
    hits.truncate(limit.clamp(1, 60));
    hits
}

/// `ReplayExam.EVERY`: one in this many replays is held out.
pub const EVERY: u32 = 5;

/// `ReplayExam.held(url)`: whether a replay is drawn for the exam, by its id alone, so it is always in or always out.
#[must_use]
pub fn replay_held(url: &str) -> bool {
    let id = db_replay::id(url).unwrap_or_else(|| url.to_string());
    fnv(&id).is_multiple_of(EVERY)
}

/// FNV-1a in 32 bits over a text's UTF-16 units.
pub(crate) fn fnv(text: &str) -> u32 {
    text.encode_utf16().fold(0x811c_9dc5, |h: u32, u| (h ^ u32::from(u)).wrapping_mul(0x0100_0193))
}

/// `ReplayExam.heldFor(url, courses, studied)`: the one answer to "may a study open or read this replay". Held out when
/// any course that records it holds it out; recorded by none, when it would be drawn and Ai has not read it already.
#[must_use]
pub fn held_for(url: &str, courses: &[Course], studied: &[String]) -> bool {
    let Some(id) = db_replay::id(url) else { return false };
    let records: Vec<&ReplayRef> = courses
        .iter()
        .flat_map(|c| &c.replays)
        .filter(|r| db_replay::id(&r.url).as_deref() == Some(id.as_str()))
        .collect();
    if records.is_empty() { replay_held(url) && !studied.contains(&id) } else { records.iter().any(|r| r.exam) }
}
