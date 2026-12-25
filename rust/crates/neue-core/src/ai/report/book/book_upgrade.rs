//! `core/ai/report/book/BookUpgrade.kt`: what the textbook's blocks would add to chapters written before them, planned
//! and never written. Chapters are found by their titles and named by section and block id, never by position, and no
//! block and no word is taken out.
//!
//! Parity lane: `guide-writer`.

use std::sync::LazyLock;

use super::book_prose;
use super::guide_book::{Block, Chapter, GuideBook, Section, Table, Text};
use super::lookups;
use crate::ai::report::reader_guide;
use crate::ai::style::writing_style::letter_or_digit;
use crate::ai::take;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Failure;

/// `BookUpgrade.TEXTBOOK_TITLES`: the chapters written before the textbook, by the titles they were given.
pub const TEXTBOOK_TITLES: &[&str] = &[
    "Start here",
    "Why this deck is good",
    "Strengths and weaknesses",
    "The theory of the card choices",
    "The math",
    lookups::CARD_NAME,
];

/// `BookUpgrade.Step`: one block the upgrade would add, after a block or at a section's start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The section it would stand in.
    pub section: String,
    /// The id it would stand after.
    pub after: String,
    /// Its kind.
    pub kind: String,
    /// What it would be drawn from.
    pub what: String,
    /// The words nobody has written yet.
    pub needs: String,
}

/// `BookUpgrade.ChapterPlan`: what an asked-for title found, and what it would gain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterPlan {
    /// The title asked for.
    pub asked: String,
    /// The chapter's id and its title, when there is one.
    pub found: Option<(String, String)>,
    /// What it would gain.
    pub steps: Vec<Step>,
    /// Every word it holds now, all kept.
    pub words: usize,
}

static MATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\bmath", false));
static ODDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d+(\.\d+)?\s?%", false));
static HANDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"at least|open|hand|draw", true));
static SUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"F\s*\+\s*2R|2R\s*\+\s*F|Rank.*Level|Level.*Rank", false));
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<=[.!?])\s+", false));
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));

/// Lower case, every run of anything but a letter or a digit of the alphabet one space.
fn norm(s: &str) -> String {
    let low = kotlin::lowercase(s);
    let words = low.split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit())).filter(|w| !w.is_empty());
    words.collect::<Vec<_>>().join(" ")
}

/// `BookUpgrade.find(book, title)`: the chapter an asked-for title names: its id, its title, a title that holds or is
/// held by it, else the one that shares at least half its words.
#[must_use]
pub(crate) fn find<'a>(book: &'a GuideBook, title: &str) -> Option<&'a Chapter> {
    if kotlin::is_blank(title) {
        return None;
    }
    let by = |f: &dyn Fn(&Chapter) -> bool| book.chapters.iter().find(|c| f(c));
    let whole = kotlin::trim(title);
    let named = by(&|c| c.id == title).or_else(|| by(&|c| kotlin::equals_ignore_case(kotlin::trim(&c.title), whole)));
    if named.is_some() {
        return named;
    }
    // Words in Latin letters from here on: a title that has none holds, and is held by, every other.
    let asked = norm(title);
    if asked.is_empty() {
        return None;
    }
    let near = by(&|c| norm(&c.title) == asked).or_else(|| {
        by(&|c| {
            let held = norm(&c.title);
            !held.is_empty() && (held.contains(&asked) || asked.contains(&held))
        })
    });
    if near.is_some() {
        return near;
    }
    let words = reader_guide::distinct(asked.split(' ').filter(|w| w.len() > 2).map(ToString::to_string).collect());
    if words.is_empty() {
        return None;
    }
    let mut best: Option<(&Chapter, usize)> = None;
    for c in &book.chapters {
        let n = norm(&c.title).split(' ').filter(|w| words.iter().any(|x| x == w)).count();
        if n * 2 >= words.len() && best.is_none_or(|(_, most)| n > most) {
            best = Some((c, n));
        }
    }
    best.map(|(c, _)| c)
}

/// `BookUpgrade.plan(book, titles)`.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn plan(book: &GuideBook, titles: &[&str]) -> Result<Vec<ChapterPlan>, Failure> {
    let with_ids = book.with_ids();
    titles
        .iter()
        .map(|asked| {
            let asked_for = (*asked).to_string();
            Ok(match find(&with_ids, asked) {
                None => ChapterPlan { asked: asked_for, found: None, steps: Vec::new(), words: 0 },
                Some(c) => ChapterPlan {
                    asked: asked_for,
                    found: Some((c.id.clone(), c.title.clone())),
                    steps: steps(c),
                    words: count_words(c)?,
                },
            })
        })
        .collect()
}

/// `BookUpgrade.words(plans)`: the plan in words.
#[must_use]
pub fn words(plans: &[ChapterPlan]) -> String {
    let mut out = "The upgrade, planned: nothing is written. Every block stays, and every word stays where it is; each new block sits after the one named.\n".to_string();
    for p in plans {
        out.push('\n');
        let Some((id, title)) = &p.found else {
            out.push_str(&format!("\"{}\": no chapter by that title.\n", p.asked));
            continue;
        };
        let gain = if p.steps.is_empty() { "Nothing to add." } else { "Would gain:" };
        out.push_str(&format!("\"{title}\" (chapter {id}), {} words, all kept. {gain}\n", p.words));
        for s in &p.steps {
            let needs = if s.needs.is_empty() { String::new() } else { format!(" Needs: {}", s.needs) };
            out.push_str(&format!("- after {}: {}. {}{needs}\n", s.after, s.kind, s.what));
        }
    }
    kotlin::trim_end(&out).to_string()
}

fn step(section: &str, after: &str, kind: &str, what: impl Into<String>, needs: &str) -> Step {
    Step {
        section: section.to_string(),
        after: after.to_string(),
        kind: kind.to_string(),
        what: what.into(),
        needs: needs.to_string(),
    }
}

/// What a chapter's title says it is about.
#[derive(Clone, Copy)]
#[allow(clippy::struct_excessive_bools)] // Four things a title may say, each read alone.
struct About {
    arguing: bool,
    choosing: bool,
    maths: bool,
    cannons: bool,
}

/// The first block of a section, or the section itself.
fn first_of(s: &Section) -> String {
    s.blocks.0.first().map_or_else(|| s.id.clone(), Block::id)
}

/// The last block of a section, or the section itself.
fn last_of(s: &Section) -> String {
    s.blocks.0.last().map_or_else(|| s.id.clone(), Block::id)
}

fn steps(c: &Chapter) -> Vec<Step> {
    let title = norm(&c.title);
    let says = |w: &str| title.contains(w);
    let about = About {
        arguing: says("why") || says("strength") || says("weak") || says("good"),
        choosing: says("choice") || (says("card") && says("theory")),
        maths: MATH.contains_match_in(&title) || says("odds") || says("ratio"),
        cannons: says("cannons") || says("equation"),
    };
    let any = |f: &dyn Fn(&Block) -> bool| c.blocks().any(f);
    let (Some(first), Some(last)) = (c.sections.first(), c.sections.last()) else {
        // A planned chapter has no section for a block to stand in.
        return Vec::new();
    };
    let mut out = Vec::new();
    if !any(&|b| matches!(b, Block::Abstract(_))) {
        let teaches = "Says in a sentence or two what the chapter teaches";
        out.push(if kotlin::is_blank(&c.summary) {
            let needs = "the words: the chapter has no summary to start from.";
            step(&first.id, &first.id, "abstract", format!("{teaches}."), needs)
        } else {
            let what = format!("{teaches}, starting from its summary: \"{}\"", take(&c.summary, 80));
            step(&first.id, &first.id, "abstract", what, "")
        });
    }
    let has_odds = any(&|b| matches!(b, Block::Odds(_)));
    for s in &c.sections {
        for b in &s.blocks.0 {
            from_block(s, b, about, has_odds, &mut out);
        }
    }
    let planned = |out: &[Step], kind: &str| out.iter().any(|s| s.kind == kind);
    if about.arguing && !any(&|b| matches!(b, Block::Claim(b) if b.kind == "thesis")) {
        out.push(step(&first.id, &first_of(first), "claim (thesis)", "The chapter's case in one sentence, with how it works, what shows it and what it means at the table.", "the thesis itself, if no sentence in the chapter states it; its evidence must be a number the facts give or a figure."));
    }
    let has_formula = any(&|b| matches!(b, Block::Formula(_)));
    let has_chart = |kind: &str| any(&|b| matches!(b, Block::Chart(b) if b.kind == kind));
    if about.maths {
        if !has_formula && !planned(&out, "formula") {
            out.push(step(
                &first.id,
                &first_of(first),
                "formula",
                "P(at least one) = 1 \u{2212} C(D \u{2212} c, h) / C(D, h), numbered only if the text refers to it.",
                "",
            ));
        }
        if !has_chart("copies") {
            out.push(step(
                &first.id,
                &last_of(first),
                "chart (copies)",
                "For the deck's key card: one copy to three (its limit on the list in force), what each copy adds.",
                "",
            ));
        }
        if !has_chart("distribution") {
            out.push(step(
                &first.id,
                &last_of(first),
                "chart (distribution)",
                "How many of a role a hand holds, nought to five: the shape behind \"at least one\".",
                "",
            ));
        }
    }
    if about.cannons {
        if !has_formula && !planned(&out, "formula") {
            let after = first.blocks.0.last().map_or_else(|| last.id.clone(), Block::id);
            out.push(step(&last.id, &after, "formula", "F + 2R = N and F + R = T, then R = N \u{2212} T and F = 2T \u{2212} N, the step between them in words.", ""));
        }
        let looked = any(&|b| matches!(b, Block::Lookup(b) if b.of == lookups::CANNONS));
        if !looked && !planned(&out, "lookup (cannons)") {
            out.push(step(&last.id, &last_of(last), "lookup (cannons)", "Every total from this Extra Deck: the Fusion's Level by the Rank of the two Xyz, a total no pair makes said in words.", ""));
        }
        if !any(&|b| matches!(b, Block::Stepper(_))) {
            out.push(step(&last.id, &last_of(last), "stepper", "One board worked through a frame at a time: count, read the table, check the second payment, the board after.", "a board: the cards in each hand and on each field, and the monster to clear."));
        }
    }
    if !any(&|b| matches!(b, Block::Objectives(_))) {
        out.push(step(
            &last.id,
            &last_of(last),
            "objectives",
            "What a reader can now do, a line each.",
            "the lines: they are a promise about this chapter, so the writer says them.",
        ));
    }
    out
}

fn from_block(s: &Section, b: &Block, about: About, has_odds: bool, out: &mut Vec<Step>) {
    let id = b.id();
    match b {
        Block::Table(b) => out.extend(from_table(s, &id, b, about)),
        Block::CardNotes(b) if about.choosing => out.extend(b.cards.iter().map(|rc| {
            let copies = if rc.copies > 0 { rc.copies.to_string() } else { "?".to_string() };
            let what = format!("[[{}]] \u{d7}{copies}: its note becomes why it is here; the deck's odds for one copy fewer or more are drawn by the app.", rc.card);
            step(&s.id, &id, "choice", what, "the reason for its count, which the note does not give.")
        })),
        Block::Odds(b) => {
            for r in &b.rows {
                let cards = r.cards.join(" or ");
                let what = [&r.role, &cards].into_iter().find(|w| !kotlin::is_blank(w)).unwrap_or(&r.label);
                let role = if kotlin::is_blank(&r.role) { String::new() } else { format!(", role {}", r.role) };
                out.push(step(&s.id, &id, "chart", format!("\"{}\" by cards seen, five to ten (kind hand{role}): the odds block's number, drawn for every hand size, computed by the app.", r.label), ""));
                if about.maths {
                    out.push(step(&s.id, &id, "worked", format!("The sum behind \"{}\" step by step (compute at-least-one, {what}): the same number, shown worked.", r.label), ""));
                }
            }
        }
        Block::Text(b) => out.extend(from_text(s, b, about, about.maths && !has_odds)),
        _ => {}
    }
}

fn from_table(s: &Section, id: &str, b: &Table, about: About) -> Vec<Step> {
    let head: Vec<String> = b.header.iter().map(|h| norm(h)).collect();
    let col = |names: &[&str]| head.iter().position(|h| names.iter().any(|n| h.contains(n)));
    let any_head = |names: &[&str]| head.iter().any(|h| names.iter().any(|n| h.contains(n)));
    let (card, copies) = (col(&["card", "name"]), col(&["copies", "count", "run", "number"]));
    let cell = |row: &[String], at: Option<usize>| at.and_then(|i| row.get(i).cloned());
    if card.is_some() && (about.choosing || copies.is_some()) {
        let needs = if any_head(&["why", "count", "reason"]) { "" } else { "the reason for its count." };
        return b
            .rows
            .iter()
            .map(|row| {
                let digits = |c: String| {
                    let units: Vec<u16> = c.encode_utf16().filter(|u| kotlin::is_digit(*u)).collect();
                    kotlin::to_int_or_null(&crate::ai::text_of(&units))
                };
                let n = cell(row, copies).and_then(digits).map(|n| format!(" \u{d7}{n}")).unwrap_or_default();
                let others = (0..row.len()).filter(|i| Some(*i) != card && Some(*i) != copies);
                let rest: Vec<&str> = others.map(|i| b.header.get(i).map(String::as_str).unwrap_or_default()).collect();
                let rest = rest.join(" / ");
                let rest = if kotlin::is_blank(&rest) { "words" } else { &rest };
                let name = cell(row, card).unwrap_or_default();
                let what = format!("[[{name}]]{n}: the row's {rest} become why it is here; the table stays.");
                step(&s.id, id, "choice", what, needs)
            })
            .collect();
    }
    if about.arguing && any_head(&["strength", "weak"]) {
        let weak = head.first().is_some_and(|h| h.contains("weak"));
        let kind = if weak { "claim (weakness)" } else { "claim (strength)" };
        let needs = "what shows it (a number the facts give, or a figure) and what it means at the table.";
        return b
            .rows
            .iter()
            .map(|row| {
                let said = take(row.first().map(String::as_str).unwrap_or_default(), 70);
                let what = format!("\"{said}\" as the claim, the rest of the row as how it works; the table stays.");
                step(&s.id, id, kind, what, needs)
            })
            .collect();
    }
    if about.cannons && any_head(&["rank", "level"]) {
        return vec![step(
            &s.id,
            id,
            "lookup (cannons)",
            "The same table computed from this Extra Deck, every total from five to fifteen; the written one stays, to compare and keep or take out.",
            "",
        )];
    }
    let number = |c: &String| kotlin::is_blank(c) || c.encode_utf16().any(kotlin::is_digit);
    if head.len() >= 3 && !b.rows.is_empty() && b.rows.iter().all(|r| r.iter().skip(1).all(number)) {
        return vec![step(
            &s.id,
            id,
            "matrix",
            "Its numbers as a grid with labelled rows and columns, the numbers checked as the book's are.",
            "",
        )];
    }
    Vec::new()
}

/// `work`: a number here is worked in its own block; a chapter's odds blocks give theirs, so a sentence does not.
fn from_text(s: &Section, b: &Text, about: About, work: bool) -> Vec<Step> {
    let mut out = Vec::new();
    let t = b.text.as_str();
    let label = norm(&b.label);
    let start = kotlin::trim_start(t);
    let opener = kotlin::lowercase(start.split_once(' ').map_or(start, |(w, _)| w));
    let opener = opener.trim_matches([':', ',', '.']);
    if about.arguing
        && (["strength", "weakness", "why"].contains(&label.as_str()) || ["strength", "weakness"].contains(&opener))
    {
        let weak = label.contains("weak") || opener == "weakness";
        let kind = if weak { "claim (weakness)" } else { "claim (strength)" };
        let said = take(&first_sentence(t), 80);
        out.push(step(
            &s.id,
            &b.id,
            kind,
            format!("\"{said}\" as the claim, the rest of the paragraph as how it works; the paragraph stays."),
            "what shows it and what it means at the table, if the paragraph does not say.",
        ));
    }
    let odds: Vec<String> = ODDS.find_all(t).iter().map(|m| m.value().to_string()).collect();
    if !odds.is_empty() && (!about.maths || work) && (about.maths || HANDS.contains_match_in(t)) {
        let mut named = reader_guide::distinct(odds);
        named.truncate(3);
        let (kind, how) = if about.maths {
            ("worked", "worked step by step from the deck")
        } else {
            ("chart", "drawn for every hand size")
        };
        let what = format!("{} said here, {how} by the app; the sentence stays.", named.join(", "));
        out.push(step(&s.id, &b.id, kind, what, ""));
    }
    if about.cannons && SUM.contains_match_in(t) {
        out.push(step(
            &s.id,
            &b.id,
            "formula",
            "The sum this paragraph describes, set as an equation the text can refer to.",
            "",
        ));
    }
    out
}

fn first_sentence(t: &str) -> String {
    SENTENCE.split(kotlin::trim(t)).into_iter().next().unwrap_or_default()
}

/// Every word a chapter holds: its summary, its sections' titles, its prose and its tables' cells.
fn count_words(c: &Chapter) -> Result<usize, Failure> {
    let mut texts = book_prose::paragraphs(c)?;
    texts.extend(c.sections.iter().map(|s| s.title.clone()));
    for b in c.blocks() {
        if let Block::Table(b) = b {
            texts.extend(b.header.iter().chain(b.rows.iter().flatten()).cloned());
        }
    }
    let count = |t: &String| SPACE.split(t).iter().filter(|w| w.chars().any(letter_or_digit)).count();
    Ok(texts.iter().map(count).sum())
}
