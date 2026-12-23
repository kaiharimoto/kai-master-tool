//! `core/ai/swarm/RegionalView.kt`: the guide's front page, written whole by code: where the deck stands, readiness by part,
//! what to read first, how to win each matchup and what is still weak. Every number shows its source; one with none is not
//! drawn, and simulated and real results stand side by side, never added.
//!
//! Parity lane: `swarm-journal`.

use std::sync::LazyLock;

use super::progress_chapter::{self, section, table, text};
use super::rate::competency::{ESTIMATE, Rating, Readiness};
use super::rate::parts::{DECISIONS, FIELD, GUIDE, LINES, MATCHUP, PLAN, Part, RULINGS, SIDING};
use crate::ai::report::book::guide_book::{Block, Callout, Chapter, GuideBook, Section, Text};
use crate::ai::round_to_int;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `RegionalView.ID`.
pub const ID: &str = progress_chapter::RESERVED_FIRST;
/// `RegionalView.SOURCE`: the last head of every table.
pub const SOURCE: &str = progress_chapter::SOURCE;

/// `RegionalView.Sourced`: a number with its range and source.
#[derive(Debug, Clone, PartialEq)]
pub struct Sourced {
    /// The number.
    pub value: f64,
    /// The low end.
    pub low: f64,
    /// The high end.
    pub high: f64,
    /// Where it is from.
    pub source: String,
}

/// `RegionalView.Matchup`.
#[derive(Debug, Clone, PartialEq)]
pub struct Matchup {
    /// The part.
    pub part: Part,
    /// Their plan.
    pub their_plan: String,
    /// The line against it.
    pub your_line: String,
    /// The siding.
    pub side: String,
    /// The paired win rate.
    pub win: Option<Sourced>,
    /// The chapter that teaches it.
    pub chapter: String,
    /// What it lacks.
    pub missing: Vec<String>,
}

/// `RegionalView.Input`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Input {
    /// The deck's name.
    pub deck_name: String,
    /// The match win from the person's own games.
    pub from_games: Option<Sourced>,
    /// And from simulated series, never added to it.
    pub from_series: Option<Sourced>,
    /// The sealed exam, one number for the whole deck.
    pub exam: Option<Sourced>,
    /// The parts.
    pub parts: Vec<Part>,
    /// Their ratings, by id.
    pub ratings: Vec<(String, Rating)>,
    /// And readiness.
    pub readiness: Vec<(String, Readiness)>,
    /// The matchups.
    pub matchups: Vec<Matchup>,
    /// What the swarm does about each weak part.
    pub doing: Vec<(String, String)>,
    /// The chapter that teaches each part.
    pub chapters: Vec<(String, String)>,
}

fn pct(x: f64) -> String {
    format!("{} %", round_to_int(x * 100.0))
}

fn sourced(label: &str, s: Option<&Sourced>) -> Option<Vec<String>> {
    let s = s.filter(|s| !kotlin::is_blank(&s.source))?;
    let shown = format!("{} ({}–{})", pct(s.value), pct(s.low), pct(s.high));
    Some(vec![label.to_string(), shown, s.source.clone()])
}

fn of<'a, T>(all: &'a [(String, T)], id: &str) -> Option<&'a T> {
    all.iter().find(|(k, _)| k == id).map(|(_, v)| v)
}

/// The order a player needs the parts in: the plan, the openers, then the matchups by share.
const ORDER: [&str; 8] = [PLAN, LINES, DECISIONS, MATCHUP, SIDING, FIELD, RULINGS, GUIDE];

fn heavier(a: &Part, b: &Part) -> std::cmp::Ordering {
    b.weight.total_cmp(&a.weight)
}

fn ready_row(i: &Input, p: &Part) -> Vec<String> {
    let rated = of(&i.ratings, &p.id);
    let rating = rated.map_or_else(
        || "not rated".to_string(),
        |r| {
            let estimate = if r.kind == ESTIMATE { " (estimate)" } else { "" };
            format!("{}–{}{estimate}", pct(r.low), pct(r.high))
        },
    );
    let ready = match of(&i.readiness, &p.id).filter(|_| rated.is_some()) {
        None => "not measured yet".to_string(),
        Some(r) if r.ready() => "ready".to_string(),
        Some(r) => r.missing().join("; "),
    };
    let source = rated.map_or_else(
        || "nothing measured".to_string(),
        |r| {
            let from = r.readings.iter().map(|x| x.source.as_str()).collect::<Vec<_>>().join("; ");
            if kotlin::is_blank(&from) { "the planner's estimate".to_string() } else { from }
        },
    );
    vec![p.words.clone(), rating, ready, source]
}

fn matchup_blocks(m: &Matchup) -> Vec<Block> {
    let id = |what: &str| format!("{ID}/m/{}/{what}", m.part.target);
    let named = if kotlin::is_blank(&m.chapter) { String::new() } else { format!(" — chapter “{}”", m.chapter) };
    let mut out = vec![text(&format!("**{}**{named}", m.part.words), &id("head"))];
    if !m.missing.is_empty() {
        out.push(Block::Callout(Callout {
            text: m.missing.join("; "),
            kind: "warn".to_string(),
            card: String::new(),
            id: id("missing"),
        }));
    }
    for (words, label, what) in
        [(&m.their_plan, "Their plan", "plan"), (&m.your_line, "Your line", "line"), (&m.side, "Side", "side")]
    {
        if !kotlin::is_blank(words) {
            out.push(Block::Text(Text { label: label.to_string(), ..progress_chapter::words_of(words, &id(what)) }));
        }
    }
    if let Some(row) = sourced("Paired win rate", m.win.as_ref()) {
        out.push(table(&["What", "Value", SOURCE], vec![row], &id("win")));
    }
    out
}

/// `RegionalView.build(i)`.
#[must_use]
pub fn build(i: &Input) -> Chapter {
    let id = |what: &str| format!("{ID}/{what}");
    let stand: Vec<Vec<String>> = [
        ("Match win, from your games", &i.from_games),
        ("Match win, from simulated series", &i.from_series),
        ("The sealed exam, whole deck", &i.exam),
    ]
    .into_iter()
    .filter_map(|(label, s)| sourced(label, s.as_ref()))
    .collect();
    let stand = if stand.is_empty() {
        text("Nothing measured yet: log games in Prep, or let the swarm play series.", &id("stand/none"))
    } else {
        table(&["What", "Value", SOURCE], stand, &id("stand/t"))
    };

    let mut by_weight: Vec<&Part> = i.parts.iter().collect();
    by_weight.sort_by(|a, b| heavier(a, b));
    let ready = by_weight.iter().map(|p| ready_row(i, p)).collect();

    let place = |p: &Part| ORDER.iter().position(|k| *k == p.kind).unwrap_or(ORDER.len());
    let mut first: Vec<&Part> = i.parts.iter().filter(|p| of(&i.readiness, &p.id).is_some_and(|r| r.ready())).collect();
    first.sort_by(|a, b| place(a).cmp(&place(b)).then_with(|| heavier(a, b)));
    let mut first: Vec<Block> = first
        .iter()
        .filter_map(|p| of(&i.chapters, &p.id).map(|c| format!("**{}** — read chapter “{c}”", p.words)))
        .enumerate()
        .map(|(k, words)| text(&words, &id(&format!("first/{k}"))))
        .collect();
    if first.is_empty() {
        first.push(text("No part is ready yet.", &id("first/none")));
    }

    let mut matchups: Vec<&Matchup> = i.matchups.iter().collect();
    matchups.sort_by(|a, b| heavier(&a.part, &b.part));
    let matchups: Vec<Block> = matchups.into_iter().flat_map(matchup_blocks).collect();

    let weight = |p: &Part| (1.0 - of(&i.ratings, &p.id).map_or(0.0, |r| r.low)) * p.weight;
    let mut weak: Vec<(&Part, f64)> = i.parts.iter().map(|p| (p, weight(p))).collect();
    weak.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    let weak = weak
        .iter()
        .take(5)
        .map(|(p, _)| {
            let doing = of(&i.doing, &p.id).map_or("waiting its turn", String::as_str);
            text(&format!("**{}** — {doing}", p.words), &id(&format!("weak/{}", p.id)))
        })
        .collect();

    let mut sections: Vec<Section> = vec![
        section(&id("stand"), "Where you stand", vec![stand]),
        section(
            &id("ready"),
            "Readiness by part",
            vec![table(&["Part", "Rating", "Ready", SOURCE], ready, &id("ready/t"))],
        ),
        section(&id("first"), "Read first", first),
    ];
    if !matchups.is_empty() {
        sections.push(section(&id("matchups"), "How to win each matchup", matchups));
    }
    sections.push(section(&id("weak"), "Still weak", weak));
    Chapter {
        summary: "Written by the app from what was measured; every number names its source.".to_string(),
        sections,
        ..Chapter::new(ID, &format!("Winning the regional with {}", i.deck_name))
    }
}

/// `RegionalView.into(book, chapter, title)`: the book with the chapter first.
#[must_use]
pub fn into(book: &GuideBook, chapter: &Chapter) -> GuideBook {
    let mut next = book.clone();
    next.chapters.retain(|c| c.id != chapter.id);
    next.chapters.insert(0, chapter.clone());
    next
}

/// `RegionalView.everyNumberHasItsSource(c)`: every table's row names one, and no words hold a percentage.
#[must_use]
pub fn every_number_has_its_source(c: &Chapter) -> bool {
    static PERCENT: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\d+ ?%", false));
    c.sections.iter().flat_map(|s| &s.blocks.0).all(|b| match b {
        Block::Table(t) => progress_chapter::rows_sourced(t),
        Block::Text(t) => !PERCENT.contains_match_in(&t.text),
        Block::Callout(t) => !PERCENT.contains_match_in(&t.text),
        _ => true,
    })
}
