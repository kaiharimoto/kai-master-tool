//! `core/ai/report/book/GuideReview.kt`: the Review Center's passages, worked out from the book as it is. Finding what to
//! check is mechanical; deciding that a claim is true is a person's, so nothing here approves a passage, and an import
//! only asks questions.
//!
//! A hash's parts are prefixed with their length in UTF-16 units, as Kotlin counts them, and hashed as UTF-8.
//!
//! Parity lane: `guide-review`.

use std::sync::LazyLock;

use super::book_notes::BookNotes;
use super::guide_book::{self, Block, Chapter, GuideBook};
use super::key_tagline::KeyTagline;
use super::review_record::{ReviewRecord, ReviewStatus};
use crate::ai::evidence::ledger;
use crate::ai::report::reader_guide;
use crate::json::{self, Element};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{Failure, Map};
use crate::model::deck::Deck;
use crate::sync::sha256;

/// `ReviewItem`: one passage, or one release check.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Kotlin's data class: four facts of a passage, each read alone.
pub struct ReviewItem {
    /// Its key.
    pub key: String,
    /// Where it is, in words.
    pub location: String,
    /// Its words.
    pub text: String,
    /// What it holds that wants checking.
    pub signals: Vec<String>,
    /// Where it stands.
    pub status: ReviewStatus,
    /// Whether it changed since its decision.
    pub stale: bool,
    /// Whether its decision stands.
    pub complete: bool,
    /// What it is now, hashed.
    pub revision: String,
    /// Its chapter.
    pub chapter_id: String,
    /// Its section.
    pub section_id: String,
    /// Whether a second person must check it.
    pub needs_second: bool,
    /// Whether it is a release check.
    pub release: bool,
    /// What stands in the way of signing it off.
    pub blocker: String,
    /// Its block.
    pub block_id: String,
}

/// `GuideReview.release`: the checks before a guide is published.
const RELEASE: &[(&str, &str)] = &[
    ("scope", "Check the region, format, effective list and all three zones against dated sources."),
    ("authorship", "Confirm every personal account and result with the pilot. Identify constructed examples."),
    ("rules", "Obtain independent rulings review, including disputed cases and regional limits."),
    ("math", "Reproduce the numbers independently. Test an overlap, a miss and a counted hand that fails."),
    ("reader", "Run blind reader tasks on unfamiliar positions. Retain misses and the results of retesting."),
    ("delivery", "Test the release candidate, phone, keyboard, reduced motion, download and shared links."),
    ("rights", "Check credits, AI disclosure, permissions, private data and distribution scope."),
    ("corrections", "Verify the public correction route, release history, responsible person and rollback."),
];

static PATTERNS: LazyLock<Vec<(&str, Regex)>> = LazyLock::new(|| {
    [
        ("Number", r"\d[\d.,]*\s*%|\b(odds|probability|chances?|percentage points?)\b"),
        (
            "Ruling",
            r"\b(can't|cannot|must|illegal|ruling|negat\w*|chains?|restrict\w*|resolv\w*|instead|timing|cost|once per turn|unaffected|activat\w*)\b",
        ),
        ("Result", r"\b(top \d+|tops|ycs|went \d|regionals?|undefeated|record)\b"),
        ("Matchup", r"\b(usually|rarely|favou?red|unfavou?red|edge|often|almost|most decks|likely|matchups?)\b"),
        ("Absolute", r"\b(always|never|guarantee\w*|only|must|every time|automatically)\b"),
        ("Source", r"\b(ocg|tcg|faq|judge|q&a|by analogy)\b"),
        (
            "Personal",
            r"\b(i (?:usually|often|rarely|remember|once|learned|found|tried|lost|won|played|tested|kept|cut|prefer|took|sided|finished|started|switched|dropped|chose|went|stopped playing)|i've|in my experience|my (?:last|results|record|tops|locals|side plan|usual))\b",
        ),
    ]
    .into_iter()
    .map(|(name, pattern)| (name, Regex::new(pattern, false)))
    .collect()
});

/// `hash(parts)`: each part after its length in UTF-16 units and a colon.
fn hash(parts: &[&str]) -> String {
    let each: Vec<String> = parts.iter().map(|p| format!("{}:{p}", kotlin::length(p))).collect();
    sha256::hex_text(&each.concat())
}

/// The words of a block's JSON, its kinds and ids left out.
fn words(data: &Element) -> String {
    match data {
        Element::Array(items) => items.iter().map(words).collect::<Vec<_>>().join(" \u{b7} "),
        Element::Object(o) => o
            .entries()
            .filter(|(k, _)| *k != "id" && *k != "type")
            .map(|(_, v)| words(v))
            .collect::<Vec<_>>()
            .join(" \u{b7} "),
        other => other.content().unwrap_or_default().to_string(),
    }
}

fn valid(s: &str) -> bool {
    let low = kotlin::lowercase(kotlin::trim(s));
    !["", "?", "-", "none", "tbd", "todo", "n/a", "pending"].contains(&low.as_str())
}

fn signs_off(status: ReviewStatus) -> bool {
    matches!(status, ReviewStatus::Verified | ReviewStatus::Corrected)
}

/// `GuideReview.problem(item, decision)`: why a decision cannot be saved; a note alone can be. Kotlin reads the clock for
/// `now`.
#[must_use]
pub fn problem(item: &ReviewItem, decision: &ReviewRecord, now: i64) -> Option<String> {
    if item.revision != decision.revision {
        return Some("The passage changed. Reopen it before saving.".to_string());
    }
    if !signs_off(decision.status) {
        return None;
    }
    let same_person = kotlin::equals_ignore_case(kotlin::trim(&decision.independent), kotlin::trim(&decision.reviewer));
    let why = if !kotlin::is_blank(&item.blocker) {
        &item.blocker
    } else if !valid(&decision.reviewer) {
        "Name the person who reviewed this passage."
    } else if !valid(&decision.reason) {
        "Record the reason for the decision."
    } else if !valid(&decision.evidence) {
        "Add the source or evidence ID."
    } else if item.needs_second && (!valid(&decision.independent) || same_person) {
        "A different reviewer must check this claim."
    } else if item.needs_second && !valid(&decision.counterexample) {
        "Record the exception or counterexample tested."
    } else if decision.at <= 0 || decision.at > now {
        "Check the review date."
    } else {
        return None;
    };
    Some(why.to_string())
}

/// What a scan is made against, beside the book and the notes.
#[derive(Clone, Copy)]
pub struct Against<'a> {
    /// The deck's print; the book's own when none is known.
    pub deck_print: &'a str,
    /// The deck, all three zones in their order.
    pub deck: Option<&'a Deck>,
    /// Ai's notes' print now.
    pub teaching_hash: Option<&'a str>,
    /// When it is.
    pub now: i64,
}

/// One passage before its decision is read.
#[derive(Default)]
struct Passage<'a> {
    key: String,
    location: String,
    text: String,
    source: String,
    chapter: &'a str,
    section: &'a str,
    kind: String,
    technical: bool,
    gate: bool,
    blocker: String,
    block: String,
}

struct Scan<'a> {
    notes: &'a BookNotes,
    common: String,
    now: i64,
    out: Vec<ReviewItem>,
}

impl Scan<'_> {
    fn add(&mut self, p: Passage) {
        let revision = hash(&[&self.common, &p.key, &p.location, &p.source]);
        let saved = self.notes.review(&p.key);
        let stale = saved.is_some_and(|s| s.revision != revision);
        let lower = kotlin::lowercase(&p.text).replace('\u{2019}', "'");
        let flags: Vec<&str> = if p.gate {
            Vec::new()
        } else {
            PATTERNS.iter().filter(|(_, r)| r.contains_match_in(&lower)).map(|(name, _)| *name).collect()
        };
        let need = p.technical || flags.iter().any(|f| *f != "Personal");
        let check = if kotlin::is_blank(&p.blocker) { "" } else { "Check" };
        let signals: Vec<String> = [p.kind.as_str(), check]
            .into_iter()
            .filter(|s| !kotlin::is_blank(s))
            .chain(flags.iter().copied())
            .map(ToString::to_string)
            .collect();
        let fallback = if flags.contains(&"Personal") || flags.contains(&"Result") {
            ReviewStatus::Author
        } else if need {
            ReviewStatus::External
        } else {
            ReviewStatus::Open
        };
        let mut item = ReviewItem {
            key: p.key,
            location: p.location,
            text: p.text,
            signals,
            status: fallback,
            stale,
            complete: false,
            revision,
            chapter_id: p.chapter.to_string(),
            section_id: p.section.to_string(),
            needs_second: need,
            release: p.gate,
            blocker: p.blocker,
            block_id: p.block,
        };
        if let Some(saved) = saved {
            item.complete = signs_off(saved.status) && problem(&item, saved, self.now).is_none();
            if !stale && (item.complete || !signs_off(saved.status)) {
                item.status = saved.status;
            }
        }
        self.out.push(item);
    }
}

fn joined(parts: &[&str]) -> String {
    parts.iter().filter(|p| !kotlin::is_blank(p)).copied().collect::<Vec<_>>().join("\n")
}

/// Keys given out once each, a passage's never one of the front's.
fn fresh(taken: &mut Vec<String>, raw: &str) -> String {
    let mut s = raw.to_string();
    while taken.contains(&s) {
        s = format!("passage:{s}");
    }
    taken.push(s.clone());
    s
}

/// `GuideReview.scan(book, notes, deckPrint, deck, teachingHash)`: every passage of the guide as it is, with where it
/// stands.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn scan(book: &GuideBook, notes: &BookNotes, against: Against) -> Result<Vec<ReviewItem>, Failure> {
    let deck_print = against.deck_print;
    let normalized = book.with_ids();
    // The odds' print ignores the Side Deck and the order; both can change a guide.
    let ordered = against.deck.map_or_else(String::new, |d| {
        let zone =
            |cards: &[crate::model::card::CardId]| cards.iter().map(|c| c.0.to_string()).collect::<Vec<_>>().join(",");
        [zone(&d.main), zone(&d.extra), zone(&d.side)].join("|")
    });
    let legacy = against.deck.map(ledger::fingerprint_v1);
    let live = against.teaching_hash.filter(|h| !kotlin::is_blank(h) && *h != reader_guide::hash_of(""));
    let mut bare = normalized.clone();
    bare.chapters.clear();
    bare.updated_at = 0;
    for text in
        [&mut bare.writing_style, &mut bare.methodology, &mut bare.title, &mut bare.subtitle, &mut bare.big_idea]
    {
        text.clear();
    }
    bare.key_tagline = KeyTagline::default();
    let common = hash(&[
        "guide-review/1",
        kotlin::trim(&notes.review_scope),
        deck_print,
        &ordered,
        live.unwrap_or_default(),
        &guide_book::write(&bare)?,
    ]);
    let mut scan = Scan { notes, common, now: against.now, out: Vec::new() };
    let mismatch = |stamp: &str| {
        !kotlin::is_blank(deck_print)
            && !kotlin::is_blank(stamp)
            && stamp != deck_print
            && legacy.as_deref() != Some(stamp)
    };
    front(&mut scan, book, mismatch(&book.deck_print))?;
    let mut taken: Vec<String> = RELEASE.iter().map(|(k, _)| format!("release:{k}")).collect();
    taken.extend(["front", "aliases", "methodology", "elements"].map(ToString::to_string));
    taken.extend(book.archetypes.0.iter().map(|(k, _)| format!("archetype:{k}")));
    for (i, chapter) in normalized.chapters.iter().enumerate().filter(|(_, c)| guide_book::kept(c)) {
        let blocker = if mismatch(&chapter.deck_print) {
            "The deck changed. Check this chapter in Update before sign-off."
        } else {
            ""
        };
        let from = if kotlin::is_blank(&chapter.notes_hash) { &book.notes_hash } else { &chapter.notes_hash };
        let taught = live.is_some_and(|l| !kotlin::is_blank(from) && from != l);
        passages(&mut scan, &mut taken, i, chapter, blocker, taught)?;
    }
    let mut candidate = normalized;
    candidate.updated_at = 0;
    candidate.writing_style.clear();
    let candidate = sha256::hex_text(&guide_book::write(&candidate)?);
    for (key, task) in RELEASE {
        let flagged = scan.out.iter().any(|i| !i.release && !kotlin::is_blank(&i.blocker));
        let blocker = if kotlin::is_blank(&notes.review_scope) {
            "Set the region, format and list date under Scope first."
        } else if kotlin::is_blank(deck_print) {
            "Open a saved deck before release review."
        } else if *key == "scope" && flagged {
            "Resolve the flagged passages first."
        } else {
            ""
        };
        scan.add(Passage {
            key: format!("release:{key}"),
            location: format!("Release \u{b7} {}", guide_book::capitalised(key)),
            text: (*task).to_string(),
            source: hash(&[&candidate, task]),
            kind: "Release".to_string(),
            technical: true,
            gate: true,
            blocker: blocker.to_string(),
            ..Passage::default()
        });
    }
    Ok(scan.out)
}

/// The cover, its custom elements, the methodology, and the names.
fn front(scan: &mut Scan, book: &GuideBook, mismatch: bool) -> Result<(), Failure> {
    let tagline = words(&guide_book::tree(&book.key_tagline)?);
    let parts = [book.title.as_str(), &book.subtitle, &book.big_idea, &tagline];
    scan.add(Passage {
        key: "front".to_string(),
        location: "Cover".to_string(),
        text: joined(&parts),
        source: hash(&parts),
        kind: "Cover".to_string(),
        technical: true,
        blocker: if mismatch { "Check this cover against the current deck in Update." } else { "" }.to_string(),
        ..Passage::default()
    });
    let mut part = |key: &str, location: &str, text: &str, kind: &str, technical: bool| {
        scan.add(Passage {
            key: key.to_string(),
            location: location.to_string(),
            text: text.to_string(),
            source: text.to_string(),
            kind: kind.to_string(),
            technical,
            ..Passage::default()
        });
    };
    if !kotlin::is_blank(&book.home.elements) {
        part("elements", "Cover \u{b7} custom elements", &book.home.elements, "Cover", true);
    }
    if !kotlin::is_blank(&book.methodology) {
        part("methodology", "Methodology", &book.methodology, "Public", false);
    }
    let Map(aliases) = &book.card_aliases;
    if !aliases.is_empty() {
        let text = aliases.iter().map(|(k, v)| format!("{k} \u{2192} {v}")).collect::<Vec<_>>().join("\n");
        part("aliases", "Card names", &text, "Index", true);
    }
    for (name, entry) in &book.archetypes.0 {
        part(&format!("archetype:{name}"), &format!("Archetype \u{b7} {name}"), entry, "Index", true);
    }
    Ok(())
}

/// A chapter's heading and each of its blocks.
fn passages(
    scan: &mut Scan,
    taken: &mut Vec<String>,
    i: usize,
    chapter: &Chapter,
    blocker: &str,
    taught: bool,
) -> Result<(), Failure> {
    let path = format!("{:02} \u{b7} {}", i + 1, chapter.title);
    let mut heading = chapter.clone();
    heading.sections.clear();
    let context = guide_book::text_of(&heading)?;
    scan.add(Passage {
        key: fresh(taken, &chapter.id),
        location: path.clone(),
        text: joined(&[&chapter.title, &chapter.part, &chapter.summary]),
        source: context.clone(),
        chapter: &chapter.id,
        kind: if taught { "Teaching notes changed" } else { "Heading" }.to_string(),
        blocker: blocker.to_string(),
        ..Passage::default()
    });
    for section in &chapter.sections {
        for (n, block) in section.blocks.0.iter().enumerate() {
            let unknown = matches!(block, Block::Unknown(_));
            let data = match block {
                Block::Unknown(json) => Element::Object(json.clone()),
                known => guide_book::tree(known)?,
            };
            let kind = data.as_object().and_then(|o| o.get("type")).and_then(Element::content).unwrap_or_default();
            let said = words(&data);
            scan.add(Passage {
                key: fresh(taken, &block.id()),
                location: format!("{path} / {} \u{b7} {}", section.title, n + 1),
                text: if kotlin::is_blank(&said) { format!("Inspect the rendered {kind}.") } else { said },
                source: hash(&[&context, &section.id, &section.title, &json::to_text(&data)]),
                chapter: &chapter.id,
                section: &section.id,
                kind: guide_book::capitalised(kind),
                technical: !["text", "abstract", "caption", "callout"].contains(&kind),
                blocker: if unknown { "Update Master Tool to inspect this block type." } else { "" }.to_string(),
                block: block.id(),
                ..Passage::default()
            });
        }
    }
    Ok(())
}

/// `GuideReview.triage(input, original, items, notes, at)`: a file of findings as questions to a person. It never grants
/// an approval or writes over a decision, and belongs to the exact bytes of one book.
///
/// # Errors
///
/// Why the file is refused, in words.
pub fn triage(
    input: &str,
    original: &str,
    items: &[ReviewItem],
    notes: &BookNotes,
    at: i64,
) -> Result<Vec<(String, ReviewRecord)>, String> {
    let said = |why: &str| why.to_string();
    if kotlin::length(input) > 500_000 {
        return Err(said("Use a smaller set of findings."));
    }
    let text = kotlin::trim(input);
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let Element::Object(data) = json::parse_strict(text).map_err(|e| e.to_string())? else {
        return Err(said("Expected a findings object."));
    };
    if data.get("book_sha256").and_then(Element::content) != Some(sha256::hex_text(original).as_str()) {
        return Err(said("This report belongs to another version. Run the review on the current book."));
    }
    let Some(Element::Object(list)) = data.get("notes") else { return Err(said("The report has no findings.")) };
    let mut out = Vec::new();
    for (key, value) in list.entries() {
        let item =
            items.iter().rev().find(|i| i.key == key).ok_or_else(|| said("The report contains an unknown passage."))?;
        let parts: Vec<&str> = match value {
            Element::Array(parts) if !item.release => parts
                .iter()
                .filter_map(|p| match p {
                    Element::Primitive { content, is_string: true } => Some(content.as_str()),
                    _ => None,
                })
                .collect(),
            _ => Vec::new(),
        };
        if parts.len() != 2 || !matches!(value, Element::Array(all) if all.len() == 2) {
            return Err(said("Each finding needs a passage, title and reason."));
        }
        let reason = parts.join("\n");
        if !(1..=6000).contains(&kotlin::length(&reason)) {
            return Err(said("A finding is empty or too long."));
        }
        if notes.review(key).is_none() && !notes.unread_reviews.iter().any(|(k, _)| k == key) {
            let status =
                if item.status == ReviewStatus::External { ReviewStatus::External } else { ReviewStatus::Author };
            out.push((
                key.to_string(),
                ReviewRecord {
                    revision: item.revision.clone(),
                    status,
                    evidence: String::new(),
                    reason,
                    reviewer: String::new(),
                    independent: String::new(),
                    counterexample: String::new(),
                    at,
                },
            ));
        }
    }
    if out.is_empty() {
        return Err(said("There are no new findings for this version."));
    }
    Ok(out)
}

/// `GuideReview.csv(items, notes)`: the private hand-off, each field quoted and none a spreadsheet's formula.
#[must_use]
pub fn csv(items: &[ReviewItem], notes: &BookNotes) -> String {
    let field = |value: &str| {
        let formula = kotlin::trim_start(value).starts_with(['=', '+', '-', '@', '\'']);
        format!("\"{}{}\"", if formula { "'" } else { "" }, value.replace('"', "\"\""))
    };
    let mut out = "key,revision,location,signals,status,complete,stale,scope,reviewer,independent,checked_epoch_ms,evidence,reason,counterexample,saved_revision\n".to_string();
    for item in items {
        let r = notes.review(&item.key);
        let of = |f: fn(&ReviewRecord) -> &str| r.map_or("", f);
        let at = r.map(|r| r.at.to_string()).unwrap_or_default();
        let signals = item.signals.join(" ");
        let (complete, stale) = (item.complete.to_string(), item.stale.to_string());
        let row = [
            item.key.as_str(),
            &item.revision,
            &item.location,
            &signals,
            item.status.serial_name(),
            &complete,
            &stale,
            &notes.review_scope,
            of(|r| &r.reviewer),
            of(|r| &r.independent),
            &at,
            of(|r| &r.evidence),
            of(|r| &r.reason),
            of(|r| &r.counterexample),
            of(|r| &r.revision),
        ];
        out.push_str(&row.map(field).join(","));
        out.push('\n');
    }
    out
}
