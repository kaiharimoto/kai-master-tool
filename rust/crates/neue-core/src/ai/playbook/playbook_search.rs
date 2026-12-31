//! `core/ai/playbook/PlaybookSearch.kt`: finding what the playbook knows, by words and by the cards in play. At the table
//! the entries that fit the hand and the board come first, a line the hand can start above all.
//!
//! Parity lane: `ai-playbook`.

use std::cmp::Ordering;
use std::fmt::Write as _;

use crate::ai::{count, distinct, spaced, take, text_of, units};
use crate::kotlin;

use super::playbook::{Going, Kind, Play, Playbook};
use super::playbook_ids;

/// `PlaybookSearch.Hit`.
#[derive(Debug, Clone, PartialEq)]
pub struct Hit {
    /// The entry.
    pub play: Play,
    /// How well it matches.
    pub score: f64,
}

/// `PlaybookSearch.Page`: `hits`, from the `from`th of `total` that match.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The entries on it.
    pub hits: Vec<Hit>,
    /// Where it begins.
    pub from: usize,
    /// How many match.
    pub total: usize,
}

/// What a search asks for: `page`'s and `search`'s arguments.
#[derive(Debug, Clone, Copy)]
pub struct Asked<'a> {
    /// The words.
    pub query: &'a str,
    /// The kind, when given.
    pub kind: Option<Kind>,
    /// The cards it must touch, when given.
    pub cards: &'a [String],
    /// Where it was learned, when given.
    pub source: Option<&'a str>,
    /// Where the page begins.
    pub from: i32,
    /// How many a page holds.
    pub limit: i32,
}

/// `PlaybookSearch.search(book, query, kind, cards, limit)`: entries for the query, best first.
#[must_use]
pub fn search(book: &Playbook, query: &str, kind: Option<Kind>, cards: &[String], limit: i32) -> Vec<Hit> {
    page(book, &Asked { query, kind, cards, source: None, from: 0, limit }).hits
}

/// `PlaybookSearch.page(book, …)`: one page of a search, best first.
#[must_use]
pub fn page(book: &Playbook, asked: &Asked<'_>) -> Page {
    let words = terms(asked.query);
    let wanted: Vec<String> = asked.cards.iter().map(|c| norm(c)).filter(|c| !c.is_empty()).collect();
    let origin = asked.source.map(norm).filter(|o| !o.is_empty());
    let touches = |p: &Play| p.all_cards().iter().filter(|c| wanted.contains(&norm(c))).count();
    let mut all: Vec<Hit> = book
        .entries
        .iter()
        .filter(|p| asked.kind.is_none_or(|k| p.kind == k))
        .filter(|p| wanted.is_empty() || touches(p) > 0)
        .filter(|p| origin.as_ref().is_none_or(|o| p.sources.iter().any(|s| learned_from(&s.ref_, o))))
        .map(|p| {
            let cards = if wanted.is_empty() { 0.0 } else { count(touches(p)) * 2.0 };
            Hit { play: p.clone(), score: score(p, &words) + cards }
        })
        .filter(|h| words.is_empty() || h.score > 0.0)
        .collect();
    all.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| b.play.sources.len().cmp(&a.play.sources.len()))
            .then_with(|| kotlin::compare(&playbook_ids::plain(&a.play.id), &playbook_ids::plain(&b.play.id)))
            .then_with(|| kotlin::compare(&a.play.id, &b.play.id))
    });
    let total = all.len();
    let start = usize::try_from(asked.from).unwrap_or(0).min(total);
    let limit = usize::try_from(asked.limit.clamp(1, 100)).unwrap_or(1);
    Page { hits: all.into_iter().skip(start).take(limit).collect(), from: start, total }
}

/// `PlaybookSearch.learnedFrom(ref, origin)`: whether a source is `origin` (normalised) or within it: "ch. 4 §2" is in
/// "ch 4", "ch. 41" is not.
#[must_use]
pub fn learned_from(reference: &str, origin: &str) -> bool {
    let r = norm(reference);
    r == origin || r.strip_prefix(origin).is_some_and(|rest| rest.starts_with(' '))
}

/// `PlaybookSearch.Position`: what the cards in play are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Position {
    /// The seat's hand.
    pub hand: Vec<String>,
    /// Its field and the piles it can use.
    pub mine: Vec<String>,
    /// The other seat's known cards.
    pub theirs: Vec<String>,
    /// Whether the seat went first, when known.
    pub first: Option<bool>,
    /// The library deck the other seat plays, by id, when known.
    pub against: Option<String>,
}

/// `PlaybookSearch.ByState`: W.2b's retrieval, off unless the person turns it on.
pub struct ByState<'a> {
    /// A card's name as its card, by id.
    pub key: &'a dyn Fn(&str) -> String,
    /// The brain's computed states, by item id ("p:<id>" to its word).
    pub states: &'a [(String, String)],
    /// Sleep's cooled items: a cold entry ranks after every warm one.
    pub cold: &'a [String],
}

/// `ByState.CONTRADICTED`.
pub const CONTRADICTED: &str = "contradicted";

impl ByState<'_> {
    fn state(&self, p: &Play) -> Option<&str> {
        let id = format!("p:{}", p.id);
        self.states.iter().find(|(k, _)| *k == id).map(|(_, v)| v.as_str())
    }

    fn cooled(&self, p: &Play) -> bool {
        self.cold.contains(&format!("p:{}", p.id))
    }
}

/// `ByState.weight(state)`: how much an entry's state weighs at the table.
#[must_use]
pub fn weight(state: Option<&str>) -> f64 {
    match state {
        Some("checked" | "measured") => 1.5,
        Some("shown") => 1.1,
        Some("stale") => 0.7,
        _ => 1.0,
    }
}

/// `ByState.tag(state)`: the state in a few letters, before the entry.
#[must_use]
pub fn tag(state: Option<&str>) -> &'static str {
    match state {
        Some("checked") => "[chk]",
        Some("measured") => "[msr]",
        Some("shown") => "[shown]",
        Some("stale") => "[stale]",
        Some("uncheckable") => "[unchk]",
        _ => "[said]",
    }
}

/// The table as an entry is weighed against it: the cards in play by the key the entries' cards are read by.
struct Table<'a> {
    key: &'a dyn Fn(&str) -> String,
    hand: Vec<String>,
    mine: Vec<String>,
    theirs: Vec<String>,
    /// A matchup's `against` is a deck's name, read against these: always by name, whatever key the cards take.
    their_names: Vec<String>,
    first: Option<bool>,
    against: Option<&'a str>,
}

impl Table<'_> {
    /// This matchup's entry (1), another deck's (-1), or about no deck in particular (0).
    fn facing(&self, p: &Play) -> i32 {
        match self.against {
            Some(vs) if !kotlin::is_blank(&p.against_id) => {
                if p.against_id == vs {
                    1
                } else {
                    -1
                }
            }
            _ => 0,
        }
    }

    fn fit(&self, p: &Play) -> f64 {
        let cards = distinct(p.all_cards().iter().map(|c| (self.key)(c)));
        let on = |side: &[String]| count(cards.iter().filter(|c| side.contains(c)).count());
        let going = match self.first {
            None => 0.0,
            Some(_) if p.going == Going::Either => 0.0,
            Some(first) if (p.going == Going::First) == first => 2.0,
            Some(_) => -4.0,
        };
        let evidence = count(p.sources.len().min(5)) * 0.2;
        let base = match p.kind {
            Kind::Line => self.line(p),
            Kind::Decision => on(&self.mine) * 3.0 + on(&self.theirs) * 3.0 + 0.5,
            Kind::Card => on(&self.mine) * 4.0 + on(&self.theirs) * 2.0,
            Kind::Matchup => {
                let against = norm(&p.against);
                let named = self.their_names.iter().any(|t| against.contains(t.as_str()));
                on(&self.theirs) * 4.0 + if named { 6.0 } else { 0.0 }
            }
            Kind::Ruling => {
                count(cards.iter().filter(|c| self.mine.contains(c) || self.theirs.contains(c)).count()) * 3.0
            }
            Kind::Principle => 2.0,
        };
        let matchup = match (self.facing(p), p.kind) {
            (1, Kind::Matchup) => 14.0,
            (1, Kind::Decision) => 8.0,
            (1, _) => 3.0,
            (-1, Kind::Matchup | Kind::Decision) => -8.0,
            (-1, _) => -2.0,
            _ => 0.0,
        };
        base + going + evidence + matchup
    }

    /// The hand starts a line; what is elsewhere may carry it on, and counts for less.
    fn line(&self, p: &Play) -> f64 {
        let needs: Vec<String> = p.needs.iter().map(|n| (self.key)(n)).collect();
        let held = needs.iter().filter(|n| self.hand.contains(n)).count();
        let near = needs.iter().filter(|n| self.mine.contains(n)).count();
        if !needs.is_empty() && held == needs.len() {
            20.0
        } else if near == needs.len() && held > 0 {
            10.0
        } else if held > 0 {
            6.0 + count(held)
        } else if near > 0 {
            1.0
        } else {
            0.5
        }
    }

    /// A line the hand can start comes first, whatever else scores.
    fn startable(&self, p: &Play) -> bool {
        p.kind == Kind::Line && !p.needs.is_empty() && p.needs.iter().all(|n| self.hand.contains(&(self.key)(n)))
    }
}

/// `PlaybookSearch.relevant(book, at, budget, by)`: the entries for `at`, most useful first, within `budget` UTF-16
/// units, written as [`render`] does, compactly; and how many more there are.
#[must_use]
pub fn relevant(book: &Playbook, at: &Position, budget: i32, by: Option<&ByState<'_>>) -> (String, usize) {
    if book.entries.is_empty() {
        return (String::new(), 0);
    }
    let key: &dyn Fn(&str) -> String = match by {
        Some(b) => b.key,
        None => &norm,
    };
    let hand = distinct(at.hand.iter().map(|c| key(c)));
    let table = Table {
        key,
        mine: at.mine.iter().map(|c| key(c)).chain(hand.iter().cloned()).collect(),
        hand,
        theirs: at.theirs.iter().map(|c| key(c)).collect(),
        // A name of marks alone reads as nothing, which every deck's name holds: it names no deck.
        their_names: at.theirs.iter().map(|c| norm(c)).filter(|n| !n.is_empty()).collect(),
        first: at.first,
        against: at.against.as_deref().filter(|a| !kotlin::is_blank(a)),
    };
    // A contradicted entry is never shown at the table; with the switch off nothing is filtered.
    let mut ranked: Vec<(&Play, f64)> = book
        .entries
        .iter()
        .filter(|p| by.is_none_or(|b| b.state(p) != Some(CONTRADICTED)))
        .map(|p| {
            let fit = table.fit(p);
            (p, by.map_or(fit, |b| fit * weight(b.state(p))))
        })
        .filter(|(_, fit)| *fit > 0.6)
        .collect();
    let cold = |p: &Play| by.is_some_and(|b| b.cooled(p));
    ranked.sort_by(|(a, fit_a), (b, fit_b)| {
        cold(a)
            .cmp(&cold(b))
            .then_with(|| table.startable(b).cmp(&table.startable(a)))
            .then_with(|| fit_b.partial_cmp(fit_a).unwrap_or(Ordering::Equal))
    });
    let budget = usize::try_from(budget).unwrap_or(0);
    let mut out = String::new();
    let mut length = 0;
    let mut shown = 0;
    for (p, _) in ranked {
        let tagged = by.map(|b| format!("{} ", tag(b.state(p)))).unwrap_or_default();
        let text = tagged + &render(p, true);
        let units = kotlin::length(&text) + 1;
        if length > 0 && length + units > budget {
            continue;
        }
        out.push_str(&text);
        out.push('\n');
        length += units;
        shown += 1;
    }
    (kotlin::trim_end(&out).to_string(), book.entries.len() - shown)
}

/// `PlaybookSearch.render(p, compact)`: one entry in words, whole, or `compact` at the table.
#[must_use]
pub fn render(p: &Play, compact: bool) -> String {
    let p = &p.on_lines();
    // A run proves the steps and the board; what is written beside them is somebody's word all the same.
    let ran = p.kind == Kind::Line && p.checked();
    let going = if p.going == Going::Either { String::new() } else { format!(" (going {})", p.going.word()) };
    let sure = match &p.check {
        _ if !compact && p.unchecked() => " (marked verified; nothing has checked it)".to_string(),
        Some(check) if !compact => {
            let seed = check.seed.map(|s| format!(", seed {s}")).unwrap_or_default();
            format!(" ({}{seed})", check.tool)
        }
        _ => String::new(),
    };
    let n = p.sources.len();
    let mut out = format!(
        "[{}] {} · {}{going} — {}{sure}, {n} source{}\n",
        p.id,
        kotlin::uppercase(p.kind.word()),
        p.title,
        if ran { "its steps and end board verified" } else { p.trust().word() },
        if n == 1 { "" } else { "s" }
    );
    let mut said = |head: &str, text: &str| {
        if !kotlin::is_blank(text) {
            let _ = writeln!(out, "{head}: {text}");
        }
    };
    if !compact
        && p.checked()
        && let Some(check) = &p.check
    {
        said("Checked", &check.note);
    }
    said("Against", &p.against);
    if !p.needs.is_empty() {
        let _ = writeln!(out, "Needs: {}", p.needs.join(", "));
    }
    let mut said = |head: &str, text: &str| {
        if !kotlin::is_blank(text) {
            let _ = writeln!(out, "{head}: {text}");
        }
    };
    said("When", &p.situation);
    said("Do", &p.choice);
    for (i, s) in p.steps.iter().enumerate() {
        let _ = write!(out, "  {}. {}: {}", i + 1, s.card, s.action);
        if !kotlin::is_blank(&s.result) {
            let _ = write!(out, " → {}{}", if ran { "(told) " } else { "" }, s.result);
        }
        out.push('\n');
    }
    if !kotlin::is_blank(&p.end_board) {
        let _ = writeln!(out, "Ends on: {}", p.end_board);
    }
    let beside =
        !p.through.is_empty() || !p.weak_to.is_empty() || !kotlin::is_blank(&p.why) || !kotlin::is_blank(&p.body);
    if ran && beside {
        out.push_str("Told, and not run:\n");
    }
    if !p.through.is_empty() {
        let _ = writeln!(out, "Plays through: {}", p.through.join("; "));
    }
    if !p.weak_to.is_empty() {
        let _ = writeln!(out, "Weak to: {}", p.weak_to.join("; "));
    }
    if !kotlin::is_blank(&p.why) {
        let _ = writeln!(out, "Why: {}", p.why);
    }
    if !kotlin::is_blank(&p.body) {
        out.push_str(&if compact { cut(&p.body, COMPACT_BODY) } else { p.body.clone() });
        out.push('\n');
    }
    if !compact && !p.cards.is_empty() {
        let _ = writeln!(out, "Cards: {}", p.cards.join(", "));
    }
    if !compact && !p.sources.is_empty() {
        let sources: Vec<String> = p
            .sources
            .iter()
            .map(|s| if kotlin::is_blank(&s.note) { s.ref_.clone() } else { format!("{} ({})", s.ref_, s.note) })
            .collect();
        let _ = writeln!(out, "Sources: {}", sources.join("; "));
    }
    kotlin::trim_end(&out).to_string()
}

/// `PlaybookSearch.line(p)`: one entry in a line, for lists.
#[must_use]
pub fn line(p: &Play) -> String {
    let p = &p.on_lines();
    let going = if p.going == Going::Either { String::new() } else { format!(", going {}", p.going.word()) };
    let gist = [&p.choice, &p.end_board].into_iter().find(|t| !kotlin::is_blank(t)).unwrap_or(&p.body);
    let gist = cut(&gist.replace('\n', " "), 140);
    format!("[{}] {} · {}{going} ({} src): {gist}", p.id, p.kind.word(), p.title, p.sources.len())
}

/// The words of an entry, weighted: its title and cards count most.
fn score(p: &Play, words: &[String]) -> f64 {
    if words.is_empty() {
        return 1.0;
    }
    let title = norm(&p.title);
    let cards = p.all_cards().iter().map(|c| norm(c)).collect::<Vec<_>>().join(" ");
    let steps = p.steps.iter().map(|s| format!("{} {}", s.action, s.result)).collect::<Vec<_>>().join(" ");
    let (through, weak_to) = (p.through.join(" "), p.weak_to.join(" "));
    let rest = norm(
        &[&p.body, &p.situation, &p.choice, &p.why, &p.end_board, &p.against, &through, &weak_to, &steps]
            .map(String::as_str)
            .join(" "),
    );
    words
        .iter()
        .map(|w| {
            let worth = |text: &str, points: f64| if text.contains(w.as_str()) { points } else { 0.0 };
            worth(&title, 3.0) + worth(&cards, 3.0) + worth(&rest, 1.0)
        })
        .sum()
}

fn terms(query: &str) -> Vec<String> {
    let normal = norm(query);
    distinct(kotlin::split(&normal, ' ').filter(|w| kotlin::length(w) >= 2 && !STOP.contains(w)).map(str::to_string))
}

/// `STOP`: the words a query is read without.
const STOP: &[&str] = &[
    "the", "a", "an", "of", "to", "in", "on", "and", "or", "for", "with", "is", "it", "my", "your", "how", "what",
    "when", "do", "i",
];

/// `PlaybookSearch.norm(s)`: lower case, everything but letters and digits a space, runs of space as one.
#[must_use]
pub fn norm(s: &str) -> String {
    let spread: Vec<u16> = units(&kotlin::lowercase(s))
        .into_iter()
        .map(|u| if kotlin::is_letter_or_digit(u) { u } else { u16::from(b' ') })
        .collect();
    spaced(&text_of(&spread)).collect::<Vec<_>>().join(" ")
}

fn cut(text: &str, cap: usize) -> String {
    if kotlin::length(text) <= cap {
        text.to_string()
    } else {
        format!("{}…", kotlin::trim_end(&take(text, cap - 1)))
    }
}

/// `COMPACT_BODY`: how much of an entry's body the table reads.
pub const COMPACT_BODY: usize = 500;
