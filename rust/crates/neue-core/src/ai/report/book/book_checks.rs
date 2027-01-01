//! `core/ai/report/book/BookWriter.kt`, what is wrong with a chapter before it is kept: names that are not cards, a
//! block of the wrong shape, a claim with nothing behind it, a sentence said twice, a reference that names nothing. Thin
//! is refused; short never is.
//!
//! Three limits are borrowed from the layout's slice: what a chart may hold (`BookCharts`) and the designer's one
//! composer (`BookVisuals.KNOWN`).
//!
//! Parity lane: `guide-writer`.

use std::sync::LazyLock;

use super::book_charts::{MAX_BARS, MAX_POINTS, MAX_SERIES};
use super::book_refs::BookRefs;
use super::book_visuals::KNOWN;
use super::book_writer::{Context, chapter_at};
use super::guide_book::{
    self, Block, CHART_COMPUTED, CHART_WRITTEN, CLAIM_KINDS, Chapter, Chart, Choice, Claim, GuideBook, Lookup, Matrix,
    SideLedger, Stepper, Visual, WORKED_COMPUTED, Worked,
};
use super::lookups::{self, Cannons};
use super::{book_glossary, book_math, book_prose, pen};
use crate::ai::lint::claim::{self, Move};
use crate::ai::report::reader_guide;
use crate::ai::siding_judge;
use crate::ai::style::writing_style::letter_or_digit;
use crate::ai::{distinct, take};
use crate::json::Element;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{Config, Failure, Typed};
use crate::update::app_version::AppVersion;

/// `BookWriter.TYPES`: every kind of block a writer may write.
pub(crate) const TYPES: &[&str] = &[
    "text",
    "lesson",
    "odds",
    "cells",
    "engine",
    "line",
    "lanes",
    "board",
    "ledger",
    "hands",
    "checklist",
    "table",
    "cards",
    "callout",
    "chart",
    "formula",
    "worked",
    "matrix",
    "lookup",
    "stepper",
    "claim",
    "choice",
    "abstract",
    "objectives",
    "term",
    "caption",
    "note",
    "visual",
];

/// `BookWriter.TEXTBOOK_KINDS`: the kinds an older build reads as unknown.
const TEXTBOOK_KINDS: &[&str] = &[
    "chart",
    "formula",
    "worked",
    "matrix",
    "lookup",
    "stepper",
    "claim",
    "choice",
    "abstract",
    "objectives",
    "term",
    "caption",
    "note",
    "visual",
];

/// `BookWriter.KEEPS_SINCE`.
const KEEPS_SINCE: &str = "neue-v1.2.15 / v1.4.92";

/// `BookWriter.MAX_FRAMES`.
const MAX_FRAMES: usize = 12;

/// `BookWriter.NUMBER_WORDS`: a number written in words is a number too.
const NUMBER_WORDS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "eleven", "twelve", "twenty",
    "forty", "sixty", "half", "third", "thirds", "quarter", "quarters", "twice",
];

static QUOTED: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\"\u{201c}][^\"\u{201d}]{8,}[\"\u{201d}]", false));
pub(super) static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?<=[.!?])\s+", false));
static REFERENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([#^])([^\]]+)]]", false));

fn blank(text: &str) -> bool {
    kotlin::is_blank(text)
}

fn has_digit(text: &str) -> bool {
    text.encode_utf16().any(kotlin::is_digit)
}

/// `BookWriter.check(c, ctx, held)`: what is wrong with a chapter, a sentence each. `held` is the chapter one block or section is
/// put into: siding it has already is not judged again, or an old plan would stand in the way of mending anything beside it.
#[must_use]
pub(crate) fn check(c: &Chapter, ctx: &Context, held: Option<&Chapter>) -> Vec<String> {
    let mut out = Vec::new();
    if c.sections.is_empty() {
        out.push("A chapter needs sections.".to_string());
    }
    // Before the app has read its cards no name can be told from a card's: a chapter that sides is asked for again, and told only
    // that.
    let stood = |b: &Block| held.is_some_and(|h| h.sections.iter().any(|s| s.blocks.0.contains(b)));
    let unread = |b: &Block| match b {
        Block::Ledger(ledger) => !stood(b) && siding_judge::unread(&siding(ledger, ctx)),
        _ => false,
    };
    if c.sections.iter().flat_map(|s| &s.blocks.0).any(unread) {
        out.push(format!("{}.", siding_judge::UNREAD.replacen('t', "T", 1)));
        return out;
    }
    for s in &c.sections {
        let place = format!("Section \"{}\"", s.title);
        if s.blocks.0.is_empty() {
            out.push(format!("{place} has no blocks."));
        }
        for b in &s.blocks.0 {
            out.extend(block(b, c, ctx).into_iter().map(|why| format!("{place}: {why}")));
            if let Block::Ledger(ledger) = b
                && !stood(b)
            {
                let who = if blank(&ledger.side.matchup) { "nobody" } else { &ledger.side.matchup };
                out.extend(siding(ledger, ctx).iter().map(|why| format!("{place}: the siding against {who}: {why}.")));
            }
        }
        let named = reader_guide::named_once(s.blocks.0.iter().flat_map(Block::cards).collect());
        let unknown: Vec<String> = named.into_iter().filter(|n| (ctx.known)(n).is_none()).collect();
        if !unknown.is_empty() {
            out.push(format!(
                "{place}: not cards \u{2014} {}. Names as printed (resolve_cards finds them).",
                unknown.join(", ")
            ));
        }
    }
    out
}

/// What the deck's rules refuse of a chapter that everything else lets through: its new words and blocks alone. `had` is the chapter
/// as it stood.
pub(super) fn ruled(c: &Chapter, ctx: &Context, had: Option<&Chapter>) -> Vec<String> {
    let Some(ruled) = ctx.ruled else { return Vec::new() };
    let said =
        |(place, claim): (String, claim::Claim)| ruled(&claim).into_iter().map(move |why| format!("{place}{why}"));
    claims(c, had).into_iter().flat_map(said).collect()
}

/// A chapter as the deck's rules are asked of it, each of its claims with the words its place is said in: what is new in it alone. `had`
/// is the chapter as it stood.
pub(crate) fn claims(c: &Chapter, had: Option<&Chapter>) -> Vec<(String, claim::Claim)> {
    let titles = |c: &Chapter| -> Vec<String> {
        [&c.title, &c.summary].into_iter().chain(c.sections.iter().map(|s| &s.title)).cloned().collect()
    };
    let stood = had.map(titles).unwrap_or_default();
    let fresh: Vec<String> = titles(c).into_iter().filter(|t| !blank(t) && !stood.contains(t)).collect();
    let mut out = Vec::new();
    if !fresh.is_empty() {
        out.push((String::new(), claim::of_words(fresh, Vec::new())));
    }
    for s in &c.sections {
        let new = |b: &&Block| !had.is_some_and(|h| h.blocks().any(|x| x.with_id("") == b.with_id("")));
        out.extend(s.blocks.0.iter().filter(new).map(|b| (format!("Section \"{}\": ", s.title), claimed(b))));
    }
    out
}

/// What the deck's rules refuse of the guide's front, or of the chapters it plans: what `next` says there and `was` did not. How the
/// guide is to be written is told to Ai alone, and no part of it.
pub(super) fn ruled_front(was: &GuideBook, next: &GuideBook, ctx: &Context) -> Result<Vec<String>, Failure> {
    fn words(e: &Element, out: &mut Vec<String>) {
        match e {
            Element::Object(of) => of.entries().for_each(|(k, e)| {
                out.push(k.to_string());
                words(e, out);
            }),
            Element::Array(all) => all.iter().for_each(|e| words(e, out)),
            Element::Primitive { content, is_string: true } if !blank(content) => out.push(content.clone()),
            _ => {}
        }
    }
    let Some(ruled) = ctx.ruled else { return Ok(Vec::new()) };
    let front = |book: &GuideBook| -> Result<Vec<String>, Failure> {
        let front = GuideBook {
            chapters: Vec::new(),
            writing_style: String::new(),
            deck_print: String::new(),
            notes_hash: String::new(),
            ..book.clone()
        };
        let mut out = Vec::new();
        words(&front.write(&Config { encode_defaults: true, ..Config::DEFAULT })?, &mut out);
        out.extend(book.chapters.iter().flat_map(|c| [c.title.clone(), c.summary.clone(), c.part.clone()]));
        Ok(out)
    };
    let stood = front(was)?;
    let fresh: Vec<String> = front(next)?.into_iter().filter(|t| !blank(t) && !stood.contains(t)).collect();
    let mut out = if fresh.is_empty() { Vec::new() } else { ruled(&claim::of_words(fresh, Vec::new())) };
    // What is noted beside a card is said of that card.
    let noted = |book: &GuideBook| -> Vec<(String, String)> {
        book.roles.iter().flat_map(|r| &r.cards).map(|c| (c.card.clone(), c.note.clone())).collect()
    };
    let had = noted(was);
    for (card, note) in noted(next).into_iter().filter(|one| !blank(&one.1) && !had.contains(one)) {
        out.extend(ruled(&claim::of_words(vec![note], vec![card])));
    }
    Ok(distinct(out))
}

/// A block as the deck's rules are asked of it.
fn claimed(b: &Block) -> claim::Claim {
    let words = claim::Claim { cards: b.cards(), ..claim::of_words(book_prose::words_of(b), Vec::new()) };
    let Block::Ledger(ledger) = b else { return words };
    let side = &ledger.side;
    let plan = Move { out: side.side_out.clone(), into: side.side_in.clone(), ..Move::default() };
    claim::Claim { texts: words.texts, ..claim::of_plan(("", &side.matchup), plan, "") }
}

fn block(b: &Block, c: &Chapter, ctx: &Context) -> Vec<String> {
    let when = |wrong: bool, why: &str| if wrong { vec![why.to_string()] } else { Vec::new() };
    match b {
        Block::Line(b) => b
            .line
            .steps
            .iter()
            .enumerate()
            .filter(|(_, st)| blank(&st.card))
            .map(|(i, _)| format!("step {} of \"{}\" names no card.", i + 1, b.line.name))
            .collect(),
        Block::Lanes(b) => when(b.line.steps.is_empty(), "lanes with no steps."),
        Block::Table(b) => when(b.header.is_empty(), "a table needs a header."),
        Block::Odds(b) => when(
            b.rows.is_empty() || b.rows.iter().any(|r| r.cards.is_empty() && blank(&r.role)),
            "each odds row needs cards or a role.",
        ),
        Block::Chart(b) => chart(b, ctx),
        Block::Formula(b) => formula(&b.math).into_iter().collect(),
        Block::Worked(b) => worked(b),
        Block::Matrix(b) => matrix(b),
        Block::Lookup(b) => lookup(b, ctx).into_iter().collect(),
        Block::Stepper(b) => stepper(b, ctx),
        Block::Claim(b) => claim(b),
        Block::Choice(b) => choice(b, ctx),
        Block::Abstract(b) => when(blank(&b.text), "an abstract needs its text."),
        Block::Objectives(b) => when(b.items.is_empty(), "objectives need items, each what a reader can now do."),
        Block::Term(b) => when(blank(&b.term) || blank(&b.definition), "a term needs the term and its definition."),
        Block::Caption(b) => when(blank(&b.text), "a caption needs its words."),
        Block::Note(b) => when(blank(&b.text), "a note needs its words."),
        Block::Visual(b) => visual(b, c),
        // Kept when read from a later version's file, never written new.
        Block::Unknown(_) => vec![format!(
            "a block's \"type\" is one of {}, with its fields \u{2014} \"{}\" is not, or its fields are not that type's.",
            TYPES.join(", "),
            b.kind()
        )],
        _ => Vec::new(),
    }
}

/// `BookWriter.siding(b, ctx)`: a matchup's siding, judged whole on the guide's deck (B1391); a name that is no card is said by
/// [`check`].
fn siding(b: &SideLedger, ctx: &Context) -> Vec<String> {
    let (out, into) = (&b.side.side_out, &b.side.side_in);
    let wrong = ctx.sided.map(|sided| sided(out, into)).unwrap_or_default();
    let known = || out.iter().chain(into).all(|n| blank(n) || (ctx.known)(n).is_some());
    if siding_judge::unread(&wrong) || known() { wrong } else { Vec::new() }
}

/// `BookWriter.chart(b, ctx, book)`.
fn chart(b: &Chart, ctx: &Context) -> Vec<String> {
    let kinds: Vec<&str> = CHART_COMPUTED.iter().chain(CHART_WRITTEN).copied().collect();
    if !kinds.contains(&b.kind.as_str()) {
        return vec![format!("a chart's kind is one of {}, not \"{}\".", kinds.join(", "), b.kind)];
    }
    let mut out = Vec::new();
    if b.computed() && blank(&b.role) && b.cards.is_empty() {
        out.push(format!("a \"{}\" chart counts a role or cards: give \"role\" or \"cards\".", b.kind));
    }
    // A deck runs at most three of a card, fewer when the list in force limits it.
    if b.kind == "copies" && blank(&b.role) && !b.cards.is_empty() {
        let cards = reader_guide::distinct(b.cards.clone());
        let limit = |card: &String| {
            let printed = (ctx.known)(card).unwrap_or_else(|| card.clone());
            (ctx.stats)(&printed).map_or(3, |s| s.limit).clamp(0, 3)
        };
        let most: i32 = cards.iter().map(limit).sum();
        if b.from.max(b.to).is_some_and(|asked| asked > most) {
            out.push(format!(
                "a deck runs at most {most} of {}: a copies chart of named cards stops there. Chart a role (\"role\") for four and more.",
                cards.join(" and ")
            ));
        }
    }
    if b.kind == "bars" {
        if b.bars.is_empty() {
            out.push("a \"bars\" chart needs bars: [{label, value, low, high}].".to_string());
        }
        if b.bars.len() > MAX_BARS {
            out.push(format!("a chart holds at most {MAX_BARS} bars; split it."));
        }
    }
    if b.kind == "line" {
        if b.series.iter().all(|s| s.points.is_empty()) {
            out.push("a \"line\" chart needs series: [{name, points: [[x, y], \u{2026}]}].".to_string());
        }
        if b.series.len() > MAX_SERIES {
            out.push(format!("a chart holds at most {MAX_SERIES} series."));
        }
        if b.series.iter().any(|s| s.points.len() > MAX_POINTS) {
            out.push(format!("a series holds at most {MAX_POINTS} points."));
        }
        if b.series.iter().any(|s| s.points.iter().any(|p| p.len() != 2)) {
            out.push("each point is [x, y].".to_string());
        }
    }
    if !b.computed() {
        let top = if kotlin::trim(&b.unit) == "%" { 100.0 } else { 1.0 };
        let bars = b.bars.iter().flat_map(|x| [Some(x.value), x.low, x.high]).flatten();
        let points = b.series.iter().flat_map(|s| s.points.iter().filter_map(|p| p.get(1).copied()));
        if bars.chain(points).any(|v| v < 0.0 || v > top) {
            out.push(format!(
                "a chart's values are shares: 0 to {} with unit \"{}\".",
                kotlin::double_to_string(top),
                b.unit
            ));
        }
        if blank(&b.source) {
            out.push(
                "a written chart says where its numbers come from in \"source\" (the proof's word under it)."
                    .to_string(),
            );
        }
    }
    out
}

/// `BookWriter.formula(math)`: why a formula cannot be set.
fn formula(math: &str) -> Option<String> {
    if blank(math) {
        return Some("a formula needs \"math\".".to_string());
    }
    book_math::check(math).map(|why| format!("the formula \"{math}\" does not read: {why}"))
}

/// `BookWriter.worked(b)`.
fn worked(b: &Worked) -> Vec<String> {
    let mut out = Vec::new();
    if blank(&b.compute) {
        if b.steps.len() < 2 {
            out.push("a worked example written out has at least two steps, each {math, words}.".to_string());
        }
        if b.result.is_none() {
            out.push("a worked example ends on its result: {value, words}.".to_string());
        }
        out.extend(b.steps.iter().filter(|s| !blank(&s.math)).filter_map(|s| formula(&s.math)));
        return out;
    }
    if !WORKED_COMPUTED.contains(&b.compute.as_str()) {
        out.push(format!("a worked example computes one of {}, not \"{}\".", WORKED_COMPUTED.join(", "), b.compute));
    }
    if blank(&b.role) && b.cards.is_empty() {
        out.push("a computed worked example counts a role or cards.".to_string());
    }
    if b.compute == "both" && blank(&b.other) && b.other_cards.is_empty() {
        out.push("\"both\" needs the second group: \"other\" (a role) or \"otherCards\".".to_string());
    }
    if !(1..=10).contains(&b.hand) {
        out.push("a hand is 1 to 10 cards.".to_string());
    }
    out
}

/// `BookWriter.matrix(b)`.
fn matrix(b: &Matrix) -> Vec<String> {
    let mut out = Vec::new();
    let cols = b.cols.heads.len();
    if cols == 0 {
        out.push("a matrix needs cols: {label, heads: [...]}.".to_string());
    }
    if cols > 5 {
        out.push("a matrix holds at most five columns of cells beside its row heads; split it.".to_string());
    }
    if b.cells.len() != b.rows.heads.len() {
        out.push(format!(
            "a matrix has a row of cells for each of rows.heads: {} heads, {} rows.",
            b.rows.heads.len(),
            b.cells.len()
        ));
    }
    for (i, row) in b.cells.iter().enumerate().filter(|(_, row)| row.len() != cols) {
        out.push(format!("a matrix's row {} has {} cells for {cols} columns.", i + 1, row.len()));
    }
    out
}

/// `BookWriter.visual(b, chapter)`.
fn visual(b: &Visual, chapter: &Chapter) -> Vec<String> {
    let mut out = Vec::new();
    if !KNOWN.contains(&b.of.as_str()) {
        out.push(format!("a visual's \"of\" is one of {}, not \"{}\".", KNOWN.join(", "), b.of));
    }
    if !blank(&b.explains) && !chapter.blocks().any(|x| x.id() == b.explains) {
        out.push(format!(
            "a visual's \"for\" names the block it explains, in this chapter: \"{}\" is not one.",
            b.explains
        ));
    }
    let off: Vec<String> = b.targets.iter().filter(|t| !(1..=13).contains(*t)).map(ToString::to_string).collect();
    if !off.is_empty() {
        out.push(format!("a visual's targets are Levels or Ranks from 1 to 13, not {}.", off.join(", ")));
    }
    out
}

fn or_null(n: Option<i32>) -> String {
    n.map_or_else(|| "null".to_string(), |n| n.to_string())
}

/// `BookWriter.lookup(b, ctx)`: why a lookup cannot be drawn for this deck; none when it can, or the deck is not known.
fn lookup(b: &Lookup, ctx: &Context) -> Option<String> {
    if !lookups::NAMES.contains(&b.of.as_str()) {
        return Some(format!("a lookup is one of {}, not \"{}\".", lookups::NAMES.join(", "), b.of));
    }
    if b.of == lookups::SMALL_WORLD {
        if b.cards.is_empty() {
            return Some("a small-world lookup names the cards to find in \"cards\".".to_string());
        }
        let deck = ctx.deck?;
        let printed: Vec<String> = b.cards.iter().map(|c| (ctx.known)(c).unwrap_or_else(|| c.clone())).collect();
        let none: Vec<String> = lookups::small_world(deck, ctx.stats, &printed)
            .into_iter()
            .filter(|(_, routes)| routes.is_empty())
            .map(|(name, _)| name)
            .collect();
        return (!none.is_empty()).then(|| {
            format!(
                "Small World reaches none of {} in this deck: name cards it can find, or leave them out.",
                none.join(", ")
            )
        });
    }
    let extra = ctx.extra?;
    if lookups::of(&b.of, extra, ctx.stats, b.from, b.to).is_some() {
        return None;
    }
    let c = Cannons::of(extra, ctx.stats);
    let why = if c.ranks.is_empty() {
        ": it needs two Xyz Monsters of one Rank.".to_string()
    } else if c.levels.is_empty() {
        ": it needs a Fusion Monster.".to_string()
    } else {
        format!(
            " between {} and {}: its totals run {}.",
            or_null(b.from),
            or_null(b.to),
            totals(&c).unwrap_or_else(|| "null".to_string())
        )
    };
    Some(format!("this Extra Deck has no Cannons to work out{why}"))
}

/// An `IntRange` as Kotlin writes one.
fn totals(c: &Cannons) -> Option<String> {
    c.totals().map(|(a, b)| format!("{a}..{b}"))
}

/// `BookWriter.stepper(b, ctx)`.
fn stepper(b: &Stepper, ctx: &Context) -> Vec<String> {
    let mut out = Vec::new();
    if blank(&b.of) {
        if b.frames.is_empty() {
            out.push("a stepper is \"of\" a lookup's method with a \"position\", or written \"frames\".".to_string());
        }
        if b.frames.len() > MAX_FRAMES {
            out.push(format!("a stepper holds at most {MAX_FRAMES} frames."));
        }
        let lines = b.frames.iter().flat_map(|f| f.math.split('\n')).filter(|m| !blank(m));
        out.extend(lines.filter_map(formula));
        return out;
    }
    if !lookups::NAMES.contains(&b.of.as_str()) {
        return vec![format!("a stepper's method is one of {}, not \"{}\".", lookups::NAMES.join(", "), b.of)];
    }
    let Some(pos) = &b.position else {
        return vec![format!(
            "a \"{}\" stepper starts from a position: {{you: {{hand, monsters, spells}}, them: {{\u{2026}}}}}.",
            b.of
        )];
    };
    let Some(extra) = ctx.extra else { return out };
    if b.of == lookups::CANNONS {
        let c = Cannons::of(extra, ctx.stats);
        if lookups::cannons_frames(&c, pos, &b.target, ctx.stats, "").is_none() {
            let n = lookups::in_all(pos);
            let run = totals(&c).map(|t| format!(" (its totals run {t})")).unwrap_or_default();
            out.push(format!(
                "the position counts {n} cards, and this Extra Deck has no pair for {n}{run}: choose another board."
            ));
        }
        if !blank(&b.target) && (ctx.stats)(&b.target).and_then(|s| s.level).is_none() {
            out.push(format!(
                "{} has no Level or Rank to clear by: choose a monster that has one, or leave \"target\" out.",
                b.target
            ));
        }
    }
    out
}

/// `BookWriter.claim(b)`: a part missing, a mechanism with nothing concrete, evidence with nothing behind it, or a part
/// that says the claim again.
fn claim(b: &Claim) -> Vec<String> {
    let mut out = Vec::new();
    let said = take(&b.claim, 60);
    if !CLAIM_KINDS.contains(&kotlin::lowercase(&b.kind).as_str()) {
        out.push(format!("a claim's kind is one of {}, not \"{}\".", CLAIM_KINDS.join(", "), b.kind));
    }
    if blank(&b.claim) {
        out.push("a claim needs the claim.".to_string());
    }
    if blank(&b.mechanism) {
        out.push(format!("the claim \"{said}\" needs its mechanism: how it works, card by card."));
    } else if !concrete(&b.mechanism) {
        out.push(format!(
            "the mechanism of \"{said}\" names nothing concrete: name the [[cards]], the rule or the figure it works by."
        ));
    }
    if blank(&b.evidence) {
        out.push(format!("the claim \"{said}\" needs its evidence."));
    } else if !grounded(&b.evidence) {
        out.push(format!(
            "the evidence for \"{said}\" rests on nothing: give a number the app worked out, a [[#figure]], a [[^note]] with its source, or a card's words in quotes."
        ));
    }
    if blank(&b.consequence) {
        out.push(format!("the claim \"{said}\" needs what follows for the player."));
    }
    for (part, text) in [("mechanism", &b.mechanism), ("evidence", &b.evidence), ("consequence", &b.consequence)] {
        if !blank(text) && same(text, &b.claim) {
            out.push(format!(
                "the {part} of \"{said}\" says the claim again: say how, what shows it, or what follows."
            ));
        }
    }
    out
}

/// `BookWriter.choice(b, ctx)`.
fn choice(b: &Choice, ctx: &Context) -> Vec<String> {
    let mut out = Vec::new();
    if blank(&b.card) {
        out.push("a choice names its card.".to_string());
    }
    if blank(&b.why) {
        out.push(format!("the choice of {} needs why it is in the deck.", b.card));
    }
    if blank(&b.count) {
        let many = if b.copies > 0 { b.copies.to_string() } else { "that many".to_string() };
        out.push(format!("the choice of {} needs why {many} copies, and not one fewer or more.", b.card));
    } else if !blank(&b.why) && same(&b.count, &b.why) {
        out.push(format!(
            "why {}'s count says what its reason says: say what one copy fewer or more would cost.",
            b.card
        ));
    }
    if let Some(deck) = ctx.deck.filter(|_| b.copies > 0) {
        let printed = (ctx.known)(&b.card).unwrap_or_else(|| b.card.clone());
        let runs = deck.iter().filter(|c| kotlin::equals_ignore_case(c, &printed)).count();
        if runs > 0 && i32::try_from(runs).ok() != Some(b.copies) {
            out.push(format!("the deck runs {runs} {printed}, not {}.", b.copies));
        }
    }
    out
}

/// Whether a text names something concrete: a card, a reference, a glossary term or a number.
fn concrete(text: &str) -> bool {
    text.contains("[[") || book_glossary::marked(text) != text || has_digit(text)
}

/// Whether a text carries something to check: a number, a reference or a note, or words in quotes.
fn grounded(text: &str) -> bool {
    has_digit(text)
        || text.contains("[[#")
        || text.contains("[[^")
        || QUOTED.contains_match_in(text)
        || kotlin::lowercase(&pen::clean(text)).split([' ', ',', '.', ';', ':']).any(|w| NUMBER_WORDS.contains(&w))
}

/// Whether two parts say the same: most of the shorter's words are in the longer.
fn same(a: &str, b: &str) -> bool {
    let words = |t: &str| {
        let low = kotlin::lowercase(&pen::clean(t));
        let long = low.split(|c| !letter_or_digit(c)).filter(|w| kotlin::length(w) > 2);
        reader_guide::distinct(long.map(ToString::to_string).collect())
    };
    let (x, y) = (words(a), words(b));
    if x.is_empty() || y.is_empty() {
        return false;
    }
    let (small, big) = if x.len() <= y.len() { (&x, &y) } else { (&y, &x) };
    let count = |n: usize| f64::from(u32::try_from(n).unwrap_or(u32::MAX));
    let shared = small.iter().filter(|w| big.contains(w)).count();
    count(shared) >= 0.8 * count(small.len()) && small.len() >= 3
}

/// `BookWriter.repeated(c, held)`: the sentences a chapter says more than once; one the chapter it replaces already
/// repeated passes again, so long as neither is said more often than it was.
#[must_use]
pub(crate) fn repeated(c: &Chapter, held: Option<&Chapter>) -> Vec<String> {
    let now = sentences(c);
    let before = held.map(sentences).unwrap_or_default();
    let held_pairs: Vec<(String, String)> = pairs(&before).into_iter().map(|(_, a, b)| (a, b)).collect();
    let said = |all: &[(String, String)], s: &str| all.iter().filter(|(_, bare)| bare == s).count();
    let carried = |a: &String, b: &String| {
        held_pairs.iter().any(|(x, y)| (x == a && y == b) || (x == b && y == a))
            && said(&now, a) <= said(&before, a)
            && said(&now, b) <= said(&before, b)
    };
    let again = pairs(&now).into_iter().filter(|(_, a, b)| !carried(a, b)).map(|(as_said, _, _)| as_said);
    reader_guide::distinct(again.collect())
}

/// A chapter's sentences of eight words or more: each as written, and as its bare words.
fn sentences(c: &Chapter) -> Vec<(String, String)> {
    let bare = |t: &str| {
        let mut out = String::new();
        for ch in kotlin::lowercase(&pen::clean(t)).chars() {
            if letter_or_digit(ch) {
                out.push(ch);
            } else if !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
        }
        kotlin::trim(&out).to_string()
    };
    c.blocks()
        .flat_map(prose)
        .flat_map(|t| SENTENCE.split(&pen::clean(t)))
        .map(|s| (kotlin::trim(&s).to_string(), bare(&s)))
        .filter(|(_, words)| words.split(' ').count() >= 8)
        .collect()
}

/// Every two sentences of which one says the other: the first as written, and both bare.
fn pairs(sentences: &[(String, String)]) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for (i, (said, a)) in sentences.iter().enumerate() {
        for (_, b) in &sentences[i + 1..] {
            let (x, y) = (format!(" {a} "), format!(" {b} "));
            if y.contains(&x) || x.contains(&y) {
                out.push((said.clone(), a.clone(), b.clone()));
            }
        }
    }
    out
}

/// The prose a block holds, for the repetition check.
pub(super) fn prose(b: &Block) -> Vec<&str> {
    match b {
        Block::Text(b) => vec![&b.text],
        Block::Claim(b) => vec![&b.mechanism, &b.evidence, &b.consequence],
        Block::Choice(b) => vec![&b.why, &b.count],
        Block::Callout(b) => vec![&b.text],
        Block::Abstract(b) => vec![&b.text],
        _ => Vec::new(),
    }
}

/// `BookWriter.dangling(book, c)`: the references in `c` that name nothing in the book with `c` in it.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub(crate) fn dangling(book: &GuideBook, c: &Chapter) -> Result<Vec<String>, Failure> {
    let mut with = book.clone();
    if let Some(at) = chapter_at(book, &c.id, &c.title) {
        with.chapters.remove(at);
    }
    with.chapters.push(c.clone());
    let refs = BookRefs::new(&with, false)?;
    let mut texts: Vec<String> = Vec::new();
    for b in c.blocks() {
        strings(&guide_book::tree(b)?, &mut texts);
    }
    let mut out: Vec<String> = Vec::new();
    for m in REFERENCE.find_all(&texts.join("\n")) {
        let key = kotlin::trim(m.group(2));
        let found = if m.group(1) == "#" { refs.labels.contains_key(key) } else { refs.notes.contains_key(key) };
        if !found {
            out.push(m.value().to_string());
        }
    }
    for b in c.blocks() {
        if let Block::Stepper(b) = b
            && !blank(&b.equation)
            && !refs.labels.contains_key(&b.equation)
        {
            out.push(format!("a stepper's equation \"{}\"", b.equation));
        }
    }
    Ok(reader_guide::distinct(out))
}

/// Every string of a value, at any depth.
pub(crate) fn strings(e: &Element, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => o.entries().for_each(|(_, v)| strings(v, out)),
        Element::Array(items) => items.iter().for_each(|x| strings(x, out)),
        Element::Primitive { content, is_string: true } => out.push(content.clone()),
        _ => {}
    }
}

/// `BookWriter.numberTexts(chapter)`: the numbers a chapter states, as words the evidence check reads: every string,
/// and each written chart's values as the percentages they are.
#[must_use]
pub fn number_texts(chapter: Option<&Element>) -> Vec<String> {
    let mut out = Vec::new();
    let mut charts = Vec::new();
    if let Some(chapter) = chapter {
        strings(chapter, &mut out);
        chart_texts(chapter, &mut charts);
    }
    out.extend(charts);
    out
}

fn chart_texts(e: &Element, out: &mut Vec<String>) {
    match e {
        Element::Object(o) => {
            if o.get("type").and_then(Element::content) == Some("chart")
                && let Ok(Block::Chart(c)) = guide_book::from_tree::<Block>(e)
                && !c.computed()
            {
                let whole = kotlin::trim(&c.unit) == "%";
                let share = |name: &str, v: f64| format!("{name}: {}%", figure(if whole { v } else { v * 100.0 }));
                for b in &c.bars {
                    out.extend([Some(b.value), b.low, b.high].into_iter().flatten().map(|v| share(&b.label, v)));
                }
                for s in &c.series {
                    out.extend(s.points.iter().filter_map(|p| p.get(1)).map(|v| share(&s.name, *v)));
                }
            }
            o.entries().for_each(|(_, v)| chart_texts(v, out));
        }
        Element::Array(items) => items.iter().for_each(|x| chart_texts(x, out)),
        _ => {}
    }
}

fn figure(v: f64) -> String {
    if v.to_bits() == v.floor().to_bits() || (v == 0.0) {
        crate::ai::double_to_long(v).to_string()
    } else {
        kotlin::double_to_string(v)
    }
}

/// `BookWriter.keepsUnknownBlocks(version)`: whether a build keeps a block it cannot read; a version that is no version,
/// a build from source, is taken to be this one.
pub(crate) fn keeps_unknown_blocks(version: &str) -> bool {
    let v = AppVersion::parse(version);
    match v.numbers[..] {
        [major, minor, patch, ..] => {
            major > 1 || (major == 1 && (minor > 4 || (minor == 4 && patch >= 92) || (minor == 2 && patch >= 15)))
        }
        _ => true,
    }
}

/// A chapter with one of the textbook's kinds, refused on a build that would not keep it.
pub(crate) fn version_guard(c: &Chapter, ctx: &Context) -> Vec<String> {
    if blank(ctx.app_version) || keeps_unknown_blocks(ctx.app_version) {
        return Vec::new();
    }
    let mut kinds = reader_guide::distinct(c.blocks().map(Block::kind).collect());
    kinds.retain(|k| TEXTBOOK_KINDS.contains(&k.as_str()));
    if kinds.is_empty() {
        return Vec::new();
    }
    vec![format!(
        "this version ({}) is older than {KEEPS_SINCE}, which an older device needs to keep {} blocks: write the chapter with the older blocks.",
        ctx.app_version,
        kinds.join(", ")
    )]
}
