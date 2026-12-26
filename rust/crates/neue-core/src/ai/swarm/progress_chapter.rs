//! `core/ai/swarm/ProgressChapter.kt`: a chapter of the deck's book with a reserved id, written whole by code at each cycle's
//! end: no model writes a word of it, and every number stands in a table's row that says where it came from.
//!
//! Parity lane: `swarm-journal`.

use std::sync::LazyLock;

use super::campaign::Campaign;
use super::campaign_log::{CampaignEntry, CampaignView, kinds};
use super::failover::{self, Reading as Spend};
use super::keep::keep_journal::{self, JournalEntry, JournalOutcome};
use super::keep::keeper_calibration::Reading;
use crate::ai::report::book::guide_book::{Block, Blocks, Chapter, GuideBook, Section, Table, Text};
use crate::ai::take;
use crate::duel::text::capital;
use crate::kotlin;
use crate::kotlin::regex::Regex;
use crate::kotlinx::Map;

/// `ProgressChapter.ID`.
pub const ID: &str = "swarm-progress";
/// `ProgressChapter.SOURCE`: the last head of every table.
pub const SOURCE: &str = "Source";
/// `ProgressChapter.RESERVED_FIRST`: the regional view's id, always the book's first chapter.
pub const RESERVED_FIRST: &str = "swarm-regional";
/// How a unit that failed says so, first in its line.
const FAILED: &str = "failed";
const REASON_CHARS: usize = 160;
const SPEND_SOURCE: &str = "(the campaign's log, priced at list).";
const SLEEP_SOURCE: &str = "(Sleep's own thresholds).";

/// `ProgressChapter.Input`.
#[derive(Debug, Clone, PartialEq)]
pub struct Input<'a> {
    /// The campaign.
    pub campaign: &'a Campaign,
    /// Its log's fold.
    pub view: &'a CampaignView,
    /// Its journal.
    pub journal: &'a [JournalEntry],
    /// Entries after this one are since the last cycle.
    pub since: i32,
    /// How each class reads.
    pub calibration: &'a [Reading],
    /// The day's spend.
    pub spend: &'a Spend,
    /// Each connection's state, in words.
    pub providers: &'a [String],
    /// Sleep's own suggestion.
    pub sleep_suggestion: &'a str,
    /// The campaign's log as it stands before this cycle's end is in it: which units failed is read from it.
    pub log: &'a [CampaignEntry],
    /// When it is written, as this desk says a time: "26 Dec 2026, 07:14".
    pub written: &'a str,
}

/// `ProgressChapter.failures(log)`: why each unit that failed since the last cycle did, one line each.
fn failures(log: &[CampaignEntry]) -> Vec<String> {
    let since = log.iter().rposition(|e| e.kind == kinds::CYCLE_BEGAN).map_or(0, |at| at + 1);
    let whys = log.iter().skip(since).filter(|e| e.kind == kinds::UNIT_ENDED);
    whys.filter_map(|e| e.why.strip_prefix(FAILED))
        .map(|why| take(kotlin::trim(why.strip_prefix(':').unwrap_or(why)), REASON_CHARS))
        .map(|why| if kotlin::is_blank(&why) { "no reason was given".to_string() } else { why })
        .collect()
}

/// The one of `all` there is most of, the first met of as many.
fn commonest(all: &[String]) -> Option<&String> {
    let many = |of: &String| all.iter().filter(|one| *one == of).count();
    all.iter().fold(None, |best: Option<&String>, one| match best {
        Some(best) if many(best) >= many(one) => Some(best),
        _ => Some(one),
    })
}

/// `Block.Text(text, id = id)`, as its class.
pub(super) fn words_of(words: &str, id: &str) -> Text {
    Text {
        text: words.to_string(),
        label: String::new(),
        id: id.to_string(),
        links: Vec::new(),
        image_asset: String::new(),
        image_alt: String::new(),
        representative_card: String::new(),
    }
}

/// `Block.Text(text, id = id)`.
pub(super) fn text(words: &str, id: &str) -> Block {
    Block::Text(words_of(words, id))
}

/// `Block.Table(header, rows, id)`.
pub(super) fn table(header: &[&str], rows: Vec<Vec<String>>, id: &str) -> Block {
    Block::Table(Table {
        header: header.iter().map(ToString::to_string).collect(),
        rows,
        id: id.to_string(),
        mobile_cards: Map::default(),
        comparison: false,
    })
}

/// `GuideBook.Section(id, title, blocks)`.
pub(super) fn section(id: &str, title: &str, blocks: Vec<Block>) -> Section {
    Section { id: id.to_string(), title: title.to_string(), blocks: Blocks(blocks) }
}

/// The entries grouped by a word of theirs, a blank one by another, in the order each is first met.
fn grouped<'a>(
    entries: impl Iterator<Item = &'a JournalEntry>,
    word: impl Fn(&'a JournalEntry) -> &'a str,
    blank: &'a str,
) -> Vec<(&'a str, Vec<&'a JournalEntry>)> {
    let mut out: Vec<(&str, Vec<&JournalEntry>)> = Vec::new();
    for e in entries {
        let key = Some(word(e)).filter(|w| !kotlin::is_blank(w)).unwrap_or(blank);
        match out.iter_mut().find(|(k, _)| *k == key) {
            Some((_, es)) => es.push(e),
            None => out.push((key, vec![e])),
        }
    }
    out
}

const DECIDED: [JournalOutcome; 4] =
    [JournalOutcome::Kept, JournalOutcome::Undone, JournalOutcome::Held, JournalOutcome::Refused];

fn count(entries: &[&JournalEntry], outcome: JournalOutcome) -> String {
    entries.iter().filter(|e| e.outcome == outcome).count().to_string()
}

/// `ProgressChapter.build(i)`.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn build(i: &Input<'_>) -> Chapter {
    let id = |what: &str| format!("{ID}/{what}");
    let row = |cells: &[&str]| cells.iter().map(ToString::to_string).collect::<Vec<String>>();
    let standing = keep_journal::standing(i.journal);
    let recent: Vec<&JournalEntry> = keep_journal::decisions(i.journal).filter(|e| e.n > i.since).collect();
    let range = match (recent.iter().map(|e| e.n).min(), recent.iter().map(|e| e.n).max()) {
        (Some(from), Some(to)) => format!("the journal, entries {from}–{to}"),
        _ => "the journal (nothing new)".to_string(),
    };

    let counts = DECIDED.iter().map(|o| row(&[&capital(o.word()), &count(&recent, *o), &range])).collect();
    let mut since = vec![table(&["Outcome", "Drafts", SOURCE], counts, &id("since/counts"))];
    let kinds: Vec<Vec<String>> = grouped(recent.iter().copied(), |e| &e.kind, "other")
        .into_iter()
        .map(|(kind, es)| {
            let mut cells = row(&[kind]);
            cells.extend(DECIDED.iter().map(|o| count(&es, *o)));
            cells.push(range.clone());
            cells
        })
        .collect();
    if !kinds.is_empty() {
        since.push(table(&["Kind", "Kept", "Undone", "Held", "Refused", SOURCE], kinds, &id("since/kinds")));
    }
    let failed = failures(i.log);
    if let Some(reason) = commonest(&failed) {
        let rows = vec![row(&[&failed.len().to_string(), reason, "the campaign's log"])];
        since.push(table(&["Units that failed", "The commonest reason", SOURCE], rows, &id("since/failed")));
    }
    let mut sections = vec![section(&id("since"), "Since the last cycle", since)];

    let refused = recent.iter().copied().filter(|e| e.outcome == JournalOutcome::Refused);
    let refused: Vec<Vec<String>> = grouped(refused, |e| &e.by.gate, "a gate")
        .into_iter()
        .map(|(gate, es)| row(&[gate, &es.len().to_string(), &range]))
        .collect();
    if !refused.is_empty() {
        let blocks = vec![table(&["Gate", "Drafts", SOURCE], refused, &id("refused/t"))];
        sections.push(section(&id("refused"), "What the gates refused", blocks));
    }

    let held: Vec<&&JournalEntry> = standing.iter().filter(|e| e.outcome == JournalOutcome::Held).collect();
    let outside = standing.iter().filter(|e| e.outcome == JournalOutcome::Kept && e.outside_sourced()).count();
    let same = standing.iter().filter(|e| e.same_model).count();
    let stands = "the journal's standing decisions";
    let mut waiting = vec![table(
        &["What", "Count", SOURCE],
        vec![
            row(&["Held for you", &held.len().to_string(), stands]),
            row(&["Kept from outside the app", &outside.to_string(), stands]),
            row(&["Judged by the model that wrote it", &same.to_string(), stands]),
        ],
        &id("waiting/t"),
    )];
    if !held.is_empty() {
        let why = |e: &JournalEntry| e.reasons.first().map_or("held", String::as_str).to_string();
        let rows = held.iter().take(10).map(|e| row(&[&e.title, &why(e), &format!("journal entry {}", e.n)])).collect();
        waiting.push(table(&["Held", "Why", SOURCE], rows, &id("waiting/held")));
    }
    sections.push(section(&id("waiting"), "What waits for you", waiting));

    let classes = i.calibration.iter().map(|r| {
        let paused = if r.paused { format!("yes: {}", r.why) } else { "no".to_string() };
        row(&[&r.cls.words(), &r.agreed.to_string(), &r.sampled.to_string(), &paused, "your spot checks"])
    });
    let classes = table(&["Class", "Agreed", "Checked", "Paused", SOURCE], classes.collect(), &id("advisor/t"));
    sections.push(section(&id("advisor"), "The advisor, as you checked it", vec![classes]));

    let mut spending = vec![text(&format!("{} {SPEND_SOURCE}", failover::warn_words(i.spend)), &id("spend/today"))];
    if !i.providers.is_empty() {
        let rows = i.providers.iter().map(|p| row(&[p, "this desk's connections"])).collect();
        spending.push(table(&["Connection", SOURCE], rows, &id("spend/providers")));
    }
    sections.push(section(&id("spend"), "Spending", spending));

    let part = |p: &str| if kotlin::is_blank(p) { "—".to_string() } else { p.to_string() };
    let queue: Vec<Vec<String>> =
        i.view.queued().take(10).map(|u| row(&[&u.unit, &u.kind, &part(&u.part), "the campaign's log"])).collect();
    if !queue.is_empty() {
        let blocks = vec![table(&["Unit", "Kind", "Part", SOURCE], queue, &id("queue/t"))];
        sections.push(section(&id("queue"), "Next in the queue", blocks));
    }
    if !kotlin::is_blank(i.sleep_suggestion) {
        let blocks = vec![text(&format!("{} {SLEEP_SOURCE}", i.sleep_suggestion), &id("sleep/t"))];
        sections.push(section(&id("sleep"), "A sleep, suggested", blocks));
    }

    let name = if kotlin::is_blank(&i.campaign.name) { "the campaign" } else { &i.campaign.name };
    let on = if kotlin::is_blank(i.written) { String::new() } else { format!(" on {}", i.written) };
    Chapter {
        summary: format!("What the swarm did, written by the app from its journal and log{on}."),
        sections,
        ..Chapter::new(ID, &format!("Progress: {name}"))
    }
}

/// `ProgressChapter.into(book, chapter, title)`: the chapter in its place: where it was, else after the regional view, else
/// first.
#[must_use]
pub fn into(book: &GuideBook, chapter: &Chapter) -> GuideBook {
    let mut next = book.clone();
    if let Some(was) = next.chapters.iter_mut().find(|c| c.id == chapter.id) {
        *was = chapter.clone();
    } else {
        let after = next.chapters.iter().position(|c| c.id == RESERVED_FIRST).map_or(0, |i| i + 1);
        next.chapters.insert(after, chapter.clone());
    }
    next
}

/// Whether a table's last column is its source, and no row leaves it blank.
pub(super) fn rows_sourced(t: &Table) -> bool {
    t.header.last().is_some_and(|h| h == SOURCE)
        && t.rows.iter().all(|r| r.last().is_some_and(|c| !kotlin::is_blank(c)))
}

/// `ProgressChapter.everyNumberHasASource(chapter)`.
#[must_use]
pub fn every_number_has_a_source(chapter: &Chapter) -> bool {
    static DIGIT: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\d", false));
    let sourced = |words: &str| words.ends_with(SPEND_SOURCE) || words.ends_with(SLEEP_SOURCE);
    chapter.sections.iter().flat_map(|s| &s.blocks.0).all(|b| match b {
        Block::Table(t) => rows_sourced(t),
        Block::Text(t) => !DIGIT.contains_match_in(&t.text) || sourced(&t.text),
        _ => true,
    })
}
