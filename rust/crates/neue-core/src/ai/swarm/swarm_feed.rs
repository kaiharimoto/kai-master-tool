//! `core/ai/swarm/SwarmFeed.kt`: what the desk tells a paired phone of Heavy Swarm: words and states, bounded, never a
//! transcript, a brief, a key or a draft's whole text. What the phone signs is worked out from what it shows.
//!
//! Parity lane: `remote-feed`.

use std::collections::HashMap;

use super::keep::keep_journal::{JournalEntry, JournalOutcome};
use crate::ai::remote::remote_messages::SWARM_BATCH;
use crate::ai::{distinct, take, text_of, units};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::sync::sha256;

kotlinx_class! {
    /// `SwarmFeed.Target`: a part a steer mark may be put on.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Target {
        /// Its id.
        "id" => pub id: String,
        /// In words.
        "words" => pub words: String,
    }
}

kotlinx_class! {
    /// `SwarmFeed.CampaignCard`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CampaignCard {
        /// Its id.
        "id" => pub id: String,
        /// Its name.
        "name" => pub name: String,
        /// Its deck.
        "deck" => pub deck: String,
        /// Running, paused or stopped.
        "state" => pub state: String,
        /// Units at work.
        "running" => pub running: i32 = 0,
        /// Units queued.
        "queued" => pub queued: i32 = 0,
        /// Today's spot check.
        "spot" => pub spot: Vec<i32> = Vec::new(),
        /// Drafts waiting.
        "waiting" => pub waiting: i32 = 0,
        /// Drafts held.
        "held" => pub held: i32 = 0,
        /// The daily line's words.
        "spend" => pub spend: String = String::new(),
        /// The connections' states.
        "providers" => pub providers: String = String::new(),
        /// Counts by outcome.
        "counts" => pub counts: Map<String, i32> = Map::default(),
        /// What the phone signs for it.
        "print" => pub print: String = String::new(),
        /// What a mark may name.
        "targets" => pub targets: Vec<Target> = Vec::new(),
        /// "Waiting for you: 20 drafts to review" (`ForReview.words`), or empty.
        "review" => pub review: String = String::new(),
    }
}

kotlinx_class! {
    /// `SwarmFeed.Row`: a journal entry as the phone shows it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Row {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// Its number.
        "n" => pub n: i32,
        /// Its title.
        "title" => pub title: String,
        /// What was decided.
        "outcome" => pub outcome: String,
        /// By whom, in words.
        "by" => pub by: String,
        /// What it is about.
        "kind" => pub kind: String = String::new(),
        /// Why.
        "reasons" => pub reasons: Vec<String> = Vec::new(),
        /// How sure the advisor was.
        "sure" => pub sure: i32 = 0,
        /// Whether its task read outside the app.
        "outside" => pub outside: bool = false,
        /// Whether the model that wrote it judged it.
        "sameModel" => pub same_model: bool = false,
        /// Whether it was reversed.
        "reversed" => pub reversed: bool = false,
        /// The person's words.
        "why" => pub why: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// Its class.
        "cls" => pub cls: String = String::new(),
        /// What the phone signs for it.
        "print" => pub print: String = String::new(),
        /// The draft's standing decision when it was shown.
        "standing" => pub standing: i32 = 0,
        /// And what it was.
        "standingOutcome" => pub standing_outcome: String = String::new(),
    }
}

kotlinx_class! {
    /// `SwarmFeed.DraftStatus`: a draft's status, for the reader.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DraftStatus {
        /// The campaign.
        "campaign" => pub campaign: String,
        /// The draft.
        "draft" => pub draft: String,
        /// Its title.
        "title" => pub title: String,
        /// Where it stands.
        "outcome" => pub outcome: String,
        /// The entry that settled it.
        "entry" => pub entry: i32 = 0,
        /// Its chapter.
        "chapter" => pub chapter: String = String::new(),
    }
}

kotlinx_class! {
    /// `SwarmFeed.ClassCard`: a calibration class and how it reads.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ClassCard {
        /// Its id.
        "cls" => pub cls: String,
        /// In words.
        "words" => pub words: String,
        /// Whether it is paused.
        "paused" => pub paused: bool,
        /// What the phone signs for it.
        "print" => pub print: String = String::new(),
        /// The campaign.
        "campaign" => pub campaign: String = String::new(),
    }
}

kotlinx_class! {
    /// `SwarmFeed`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SwarmFeed {
        /// When.
        "at" => pub at: i64 = 0,
        /// The campaigns.
        "campaigns" => pub campaigns: Vec<CampaignCard> = Vec::new(),
        /// The journal's newest rows.
        "journal" => pub journal: Vec<Row> = Vec::new(),
        /// The drafts waiting, held and refused.
        "drafts" => pub drafts: Vec<DraftStatus> = Vec::new(),
        /// The calibration's classes.
        "classes" => pub classes: Vec<ClassCard> = Vec::new(),
        /// The failover orders saved on the desk, by name.
        "orders" => pub orders: Vec<String> = Vec::new(),
    }
}

/// `SwarmFeed.MOST_ROWS`.
pub const MOST_ROWS: usize = 60;
/// `SwarmFeed.MOST_DRAFTS`.
pub const MOST_DRAFTS: usize = 200;
/// `SwarmFeed.BYTES_MOST`.
pub const BYTES_MOST: usize = 96_000;
/// `SwarmFeed.REASON_CHARS`.
pub const REASON_CHARS: usize = 300;
/// `SwarmFeed.PAGE`: entries on a page of the journal in the desk's mail.
pub const PAGE: usize = 50;
/// `SwarmFeed.PAGES`.
pub const PAGES: usize = 8;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `SwarmFeed.row(e, cls, reversed, standing)`: a journal entry as a row, with its print.
#[must_use]
pub fn row(e: &JournalEntry, cls: &str, reversed: bool, standing: Option<&JournalEntry>) -> Row {
    let mut r = Row {
        campaign: e.campaign.clone(),
        n: e.n,
        title: take(&e.title, 200),
        outcome: e.outcome.word().to_string(),
        by: take(&e.by.words(), 120),
        kind: e.kind.clone(),
        reasons: e.reasons.iter().take(4).map(|r| take(r, REASON_CHARS)).collect(),
        sure: e.sure,
        outside: e.outside_sourced(),
        same_model: e.same_model,
        reversed,
        why: take(&e.why, 300),
        at: e.at,
        cls: cls.to_string(),
        print: String::new(),
        standing: standing.map_or(0, |s| s.n),
        standing_outcome: standing.map_or("", |s| s.outcome.word()).to_string(),
    };
    r.print = print_row(&r);
    r
}

fn printed(parts: &[&str]) -> String {
    sha256::hex_text(&parts.join("\n"))
}

/// `SwarmFeed.print(r)`: what the phone signs for a row, its draft's standing decision with it.
#[must_use]
pub fn print_row(r: &Row) -> String {
    let (n, standing, reasons) = (r.n.to_string(), r.standing.to_string(), r.reasons.join("\n"));
    let (outside, same) = (r.outside.to_string(), r.same_model.to_string());
    let mut parts = vec![r.campaign.as_str(), &n, &r.title, &r.outcome, &r.by, &reasons, &outside, &same];
    if r.standing != 0 {
        parts.extend([standing.as_str(), &r.standing_outcome]);
    }
    printed(&parts)
}

/// `SwarmFeed.batchPrint(rows)`.
#[must_use]
pub fn batch_print(rows: &[Row]) -> String {
    sha256::hex_text(&rows.iter().map(print_row).collect::<Vec<_>>().join("\n"))
}

/// `SwarmFeed.print(c)`: a campaign's.
#[must_use]
pub fn print_campaign(c: &CampaignCard) -> String {
    printed(&[&c.id, &c.name, &c.deck, &c.state])
}

/// `SwarmFeed.print(c)`: a class's.
#[must_use]
pub fn print_class(c: &ClassCard) -> String {
    let paused = c.paused.to_string();
    let mut parts = vec![c.cls.as_str(), &c.words, &paused];
    if !kotlin::is_blank(&c.campaign) {
        parts.push(&c.campaign);
    }
    printed(&parts)
}

/// `SwarmFeed.awaits(r)`: whether it is held for the person still: what the Held tab lists.
#[must_use]
pub fn awaits(r: &Row) -> bool {
    r.outcome == JournalOutcome::Held.word() && !r.reversed && (r.standing == 0 || r.standing == r.n)
}

/// `SwarmFeed.shown(decisions, standing, reversed)`: of a campaign's decisions, those a phone is sent: the newest [`MOST_ROWS`],
/// and the oldest still held for the person, as many as one signature covers, however long ago each was held (B819).
/// `standing` has each draft's latest.
#[must_use]
pub fn shown<'a>(
    decisions: &[&'a JournalEntry],
    standing: &[&JournalEntry],
    reversed: &[i32],
) -> Vec<&'a JournalEntry> {
    let latest: HashMap<&str, i32> = standing.iter().map(|e| (e.draft.as_str(), e.n)).collect();
    let waits = |e: &&&JournalEntry| {
        e.outcome == JournalOutcome::Held
            && !reversed.contains(&e.n)
            && latest.get(e.draft.as_str()).is_some_and(|n| *n == e.n)
    };
    let mut out: Vec<&JournalEntry> = decisions.iter().filter(waits).copied().collect();
    out.sort_by_key(|e| e.n);
    out.truncate(SWARM_BATCH);
    out.extend(&decisions[decisions.len().saturating_sub(MOST_ROWS)..]);
    out.sort_by_key(|e| e.n);
    out.dedup_by_key(|e| e.n);
    out
}

/// The rows in the order they are left out from the end: what waits for the person first, each campaign's oldest in turn, then
/// the newest.
fn wanted(rows: &[Row]) -> Vec<Row> {
    let mut held: Vec<&Row> = rows.iter().filter(|r| awaits(r)).collect();
    held.sort_by_key(|r| r.n);
    // Its place among its campaign's, and the campaign's among the others, as each is first met.
    let places = distinct(rows.iter().filter(|r| awaits(r)).map(|r| r.campaign.as_str()));
    let mut counts = vec![0_usize; places.len()];
    let mut first: Vec<(usize, usize, &Row)> = Vec::new();
    for r in held {
        let Some(campaign) = places.iter().position(|c| *c == r.campaign) else { continue };
        if counts[campaign] < SWARM_BATCH {
            first.push((counts[campaign], campaign, r));
        }
        counts[campaign] += 1;
    }
    first.sort_by_key(|(place, campaign, _)| (*place, *campaign));
    let first: Vec<Row> = first.into_iter().map(|(_, _, r)| r.clone()).collect();
    let mut rest: Vec<Row> = rows.iter().filter(|r| !awaits(r) || !first.contains(r)).cloned().collect();
    rest.sort_by_key(|r| std::cmp::Reverse(r.n));
    first.into_iter().chain(rest).collect()
}

/// `SwarmFeed.encode(f)`: what waits for the person, then the newest, fewer until the whole fits [`BYTES_MOST`].
///
/// # Errors
///
/// Never, for what this class holds.
pub fn encode(f: &SwarmFeed) -> Result<String, Failure> {
    let (rows, mut most) = (wanted(&f.journal), MOST_ROWS);
    loop {
        let mut clipped = f.clone();
        clipped.journal = rows.iter().take(most).cloned().collect();
        clipped.journal.sort_by_key(|r| std::cmp::Reverse(r.n));
        let drafts = MOST_DRAFTS.min(most * 4);
        clipped.drafts.drain(..f.drafts.len().saturating_sub(drafts));
        clipped.campaigns.truncate(10);
        let text = kotlinx::encode(&clipped, &JSON)?;
        if most == 0 || kotlin::length(&text) <= BYTES_MOST {
            return Ok(text);
        }
        most /= 2;
    }
}

/// `SwarmFeed.decode(text)`.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<SwarmFeed> {
    kotlinx::decode(text?, &JSON).ok()
}

/// `SwarmFeed.pagePath(campaign, k)`: a page of the journal in the desk's mail folder.
#[must_use]
pub fn page_path(campaign: &str, k: usize) -> String {
    let safe: Vec<u16> =
        units(campaign).into_iter().filter(|u| kotlin::is_letter_or_digit(*u) || *u == u16::from(b'-')).collect();
    format!("mail/desk/swarm/{}/page-{k}.json", take(&text_of(&safe), 60))
}

/// `SwarmFeed.pages(rows)`: the newest first, a page at a time.
#[must_use]
pub fn pages(rows: &[Row]) -> Vec<Vec<Row>> {
    let mut rows = rows.to_vec();
    rows.sort_by_key(|r| std::cmp::Reverse(r.n));
    rows.truncate(PAGE * PAGES);
    rows.chunks(PAGE).map(<[Row]>::to_vec).collect()
}

/// `SwarmFeed.encodePage(rows)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn encode_page(rows: &[Row]) -> Result<String, Failure> {
    kotlinx::encode(&rows.to_vec(), &JSON)
}

/// `SwarmFeed.decodePage(text)`.
#[must_use]
pub fn decode_page(text: Option<&str>) -> Vec<Row> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}
