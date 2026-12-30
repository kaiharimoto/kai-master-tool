//! `core/ai/swarm/Rests.kt`: what keeps a campaign from going round in circles while nobody looks (kai, 28 December 2026;
//! `X.md` §7.5): a part that had [`MOST`] writing units, the last [`ROUND`] of which brought nothing new, rests, and its lanes go to the
//! others. It is
//! counted from the campaign's log, its drafts and its journal, never from a model's words, and it stops nothing: the campaign
//! runs on, the engine's own checks go on, and the part is taken up again when something of it has changed. New work held for
//! the person is new work.
//!
//! Parity lane: `swarm-campaign`.

use super::campaign::RUNNING;
use super::campaign_log::{self, CampaignEntry, kinds};
use super::failover::for_review;
use super::keep::chapter;
use super::keep::conflicts::jaccard;
use super::keep::draft::{AWAITING_KEEPER, Draft, HELD, KEPT, OPEN, SETTLED, WAITING};
use super::keep::keep_journal::JournalEntry;
use super::rate::allocation;
use super::rate::parts::{GUIDE, KINDS, Part};
use crate::ai::distinct;
use crate::ai::operator_words;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::web::{one_line, untrusted};
use crate::kotlin;
use crate::sync::sha256;

/// `Rests.MOST`: how many units a part has before it may rest.
pub const MOST: usize = 3;
/// `Rests.ROUND`: how many of them, the last in a row, brought nothing new.
pub const ROUND: usize = 2;
/// `Rests.ALIKE`: the share of their cards two entries have in common when one repeats the other.
pub const ALIKE: f64 = 0.8;
/// `Rests.WORDS`: and of their titles' words, for any but a line.
pub const WORDS: f64 = 0.5;
/// `Rests.FAILED_MS`: how long a part rests whose last units failed: a network gone for minutes never stands a night.
pub const FAILED_MS: i64 = 60 * 60_000;
/// `Rests.SHOWN`: how many of a part's drafts a unit is shown.
pub const SHOWN: usize = 40;
/// `Rests.SO`: what follows a part's own words in the line that says it rests.
pub const SO: &str = ": its last units brought nothing new";
/// `Rests.DAY_MS`: how often a part is looked at again where every part rests, once the first look brought nothing.
pub const DAY_MS: i64 = 24 * 60 * 60_000;
/// `Rests.DECK`.
pub const DECK: &str = "the deck or its field changed";
/// `Rests.TOUCHED`.
pub const TOUCHED: &str = "something of it is new, or was taken back or marked";

/// `Rests.print(deck, parts)`: the deck, by its own print, and its field, as one word: another when either changed. The guide's
/// chapters are left out, since the campaign writes them itself. Empty where the deck could not be read.
#[must_use]
pub fn print(deck: &str, parts: &[Part]) -> String {
    if deck.is_empty() {
        return String::new();
    }
    let part = |p: &Part| format!("{} {}", p.id, crate::ai::double_to_int(p.weight * 100.0));
    let own = parts.iter().filter(|p| p.kind != GUIDE).map(part);
    let all: Vec<String> = std::iter::once(deck.to_string()).chain(own).collect();
    sha256::hex_text(&all.join("\n"))[..16].to_string()
}

/// `Rests.Look`: the campaign's records, as one look reads them.
#[derive(Debug)]
pub struct Look<'a> {
    log: &'a [CampaignEntry],
    drafts: &'a [Draft],
    journal: &'a [JournalEntry],
    /// The deck and its field as they are now; empty where they could not be read.
    print: &'a str,
    now: i64,
    /// What each draft holds, read once a look.
    after: Vec<Vec<Play>>,
}

impl<'a> Look<'a> {
    /// `Look(log, drafts, journal, print, now)`.
    #[must_use]
    pub fn new(
        log: &'a [CampaignEntry],
        drafts: &'a [Draft],
        journal: &'a [JournalEntry],
        print: &'a str,
        now: i64,
    ) -> Self {
        Self { log, drafts, journal, print, now, after: drafts.iter().map(Draft::after).collect() }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Came {
    New,
    Nothing,
    Failed,
    Open,
}

fn writes(unit_kind: &str) -> bool {
    KINDS.iter().any(|kind| allocation::writing(kind) == Some(unit_kind))
}

fn cards(p: &Play) -> Vec<String> {
    distinct(p.all_cards().iter().map(|c| kotlin::lowercase(c)))
}

fn title(p: &Play) -> Vec<String> {
    distinct(kotlin::lowercase(&p.title).split(' ').filter(|w| !w.is_empty()).map(str::to_string))
}

/// `Rests.repeats(a, b)`: whether one says what the other says: of its kind, against the same deck, with the same cards.
#[must_use]
pub fn repeats(a: &Play, b: &Play) -> bool {
    if a.kind != b.kind || a.against_id != b.against_id {
        return false;
    }
    let (x, y) = (cards(a), cards(b));
    if !(x.is_empty() && y.is_empty()) && jaccard(&x, &y) < ALIKE {
        return false;
    }
    (a.kind == Kind::Line && !x.is_empty()) || jaccard(&title(a), &title(b)) >= WORDS
}

fn ended<'a>(part: &'a str, log: &'a [CampaignEntry]) -> impl DoubleEndedIterator<Item = &'a CampaignEntry> {
    log.iter().filter(move |e| e.kind == kinds::UNIT_ENDED && e.part == part && writes(&e.unit_kind))
}

/// The drafts of a unit that hold something, by their place.
fn of(e: &CampaignEntry, drafts: &[Draft]) -> Vec<usize> {
    let its = |d: &Draft| (e.drafts.contains(&d.id) || d.id == e.unit) && !d.ops.is_empty();
    drafts.iter().enumerate().filter(|(_, d)| its(d)).map(|(at, _)| at).collect()
}

fn came(e: &CampaignEntry, l: &Look<'_>) -> Came {
    let its = of(e, l.drafts);
    let new = |at: usize| {
        let Some((d, after)) = l.drafts.get(at).zip(l.after.get(at)) else { return false };
        // Of two begun in one moment one is the first all the same.
        let earlier = |b: &Draft| b.at < d.at || (b.at == d.at && kotlin::compare(&b.id, &d.id).is_lt());
        // A chapter written again while the last of it still waits is nothing new.
        if chapter::is(d) {
            let same = |b: &&Draft| {
                b.state == HELD && chapter::is(b) && b.ops.first().map(|o| &o.id) == d.ops.first().map(|o| &o.id)
            };
            return !l.drafts.iter().filter(|b| earlier(b)).any(|b| same(&b));
        }
        let before = || l.drafts.iter().zip(&l.after).filter(|(b, _)| earlier(b)).flat_map(|(_, plays)| plays);
        after.iter().any(|p| !before().any(|b| repeats(p, b)))
    };
    let state = |at: &usize| l.drafts.get(*at).map_or("", |d| d.state.as_str());
    if its.iter().any(|at| state(at) == KEPT || (state(at) == HELD && new(*at))) {
        Came::New
    } else if its.iter().any(|at| state(at) != HELD && !SETTLED.contains(&state(at))) {
        Came::Open
    } else if its.is_empty() && e.why.starts_with("failed") {
        Came::Failed
    } else {
        Came::Nothing
    }
}

/// `last(part, l, but)`: what its last units came to since something of it last changed, the newest first; those `but` left out.
fn last<'a>(part: &'a str, l: &Look<'a>, but: &[Came]) -> Vec<(&'a CampaignEntry, Came)> {
    // A mark or a Go on of Claude's at the desk is not the person's: a part it could wake would go round for as long as it likes.
    let claudes = |e: &CampaignEntry| operator_words::is_led(&e.why);
    let marks = |e: &&CampaignEntry| {
        (e.kind == kinds::STEER && e.target == part && !claudes(e))
            || (e.kind == kinds::WAKES && e.part == part)
            || (e.kind == kinds::RESUMED && !claudes(e))
    };
    let since = l.log.iter().rev().find(marks).map_or(0, |e| e.n);
    let its: Vec<&str> =
        ended(part, l.log).flat_map(|e| of(e, l.drafts)).filter_map(|at| l.drafts.get(at)).map(|d| &*d.id).collect();
    let by_hand = l.journal.iter().filter(|e| e.reverses.is_some() && its.contains(&&*e.draft));
    let touched = by_hand.map(|e| e.at).max().unwrap_or(0);
    let units = ended(part, l.log).rev().filter(|e| e.n > since && e.at > touched);
    units.map(|e| (e, came(e, l))).filter(|(_, c)| !but.contains(c)).take(MOST).collect()
}

fn circles(part: &str, l: &Look<'_>) -> bool {
    let last = last(part, l, &[Came::Open, Came::Failed]);
    last.len() == MOST && last.iter().take(ROUND).all(|(_, c)| *c != Came::New)
}

fn failing(part: &str, l: &Look<'_>) -> bool {
    let last = last(part, l, &[Came::Open]);
    let lately = last.first().is_some_and(|(e, _)| l.now.wrapping_sub(e.at) < FAILED_MS);
    last.len() == MOST && last.iter().all(|(_, c)| *c == Came::Failed) && lately
}

fn said<'a>(part: &str, log: &'a [CampaignEntry]) -> Option<&'a CampaignEntry> {
    let its = |e: &&CampaignEntry| e.part == part && (e.kind == kinds::RESTS || e.kind == kinds::WAKES);
    log.iter().rev().find(its).filter(|e| e.kind == kinds::RESTS)
}

/// `Rests.turns(parts, l)`: the lines the log takes now: each part that begins to rest, or is taken up again. None that is said
/// already.
#[must_use]
pub fn turns(parts: &[Part], l: &Look<'_>) -> Vec<CampaignEntry> {
    let line = |p: &Part, kind: &str, why: String| CampaignEntry {
        part: p.id.clone(),
        why,
        ..campaign_log::entry(0, l.now, kind, "")
    };
    let turn = |p: &Part| {
        let (rests, round) = (said(&p.id, l.log), circles(&p.id, l));
        match rests {
            None => round.then(|| CampaignEntry {
                target: l.print.to_string(),
                ..line(p, kinds::RESTS, format!("{}{SO}", p.words))
            }),
            Some(e) if !l.print.is_empty() && e.target != l.print => Some(line(p, kinds::WAKES, DECK.to_string())),
            Some(_) => (!round).then(|| line(p, kinds::WAKES, TOUCHED.to_string())),
        }
    };
    parts.iter().filter_map(turn).collect()
}

/// `Rests.now(parts, l)`: the parts no unit writes for now: those the log says rest, and those whose last units all failed within
/// the hour.
#[must_use]
pub fn now(parts: &[Part], l: &Look<'_>) -> Vec<String> {
    let rests = |p: &&Part| said(&p.id, l.log).is_some() || failing(&p.id, l);
    parts.iter().filter(rests).map(|p| p.id.clone()).collect()
}

/// `Rests.all(parts, resting, runnable)`: whether every part a unit could write for rests.
#[must_use]
pub fn all(parts: &[Part], resting: &[String], runnable: &[&str]) -> bool {
    let mut of =
        parts.iter().filter(|p| allocation::writing(&p.kind).is_some_and(|k| runnable.contains(&k))).peekable();
    of.peek().is_some() && of.all(|p| resting.contains(&p.id))
}

/// `Rests.again(resting, log, now)`: where every part rests, each is looked at again by one unit: as the next cycle begins, then
/// once a day.
#[must_use]
pub fn again(resting: &[String], log: &[CampaignEntry], now: i64) -> Vec<String> {
    let Some(cycle) = log.iter().rev().find(|e| e.kind == kinds::CYCLE_BEGAN).map(|e| e.n) else { return Vec::new() };
    let due = |p: &&String| {
        let Some(rests) = said(p, log).map(|e| e.n) else { return false };
        let last = log.iter().rev().find(|e| e.kind == kinds::UNIT_QUEUED && e.part == **p && e.n > rests);
        last.map_or(cycle > rests, |e| now.wrapping_sub(e.at) >= DAY_MS)
    };
    resting.iter().filter(due).cloned().collect()
}

/// `Rests.waiting(parts, log, drafts)`: the drafts of each part that are written and in no playbook: they wait for the advisor or
/// the person.
#[must_use]
pub fn waiting(parts: &[Part], log: &[CampaignEntry], drafts: &[Draft]) -> Vec<(String, i32)> {
    let queued: Vec<&CampaignEntry> = log.iter().filter(|e| e.kind == kinds::UNIT_QUEUED).collect();
    let part = |d: &&Draft| queued.iter().rev().find(|e| e.unit == d.unit).map_or("", |e| e.part.as_str());
    let of: Vec<&str> = drafts
        .iter()
        .filter(|d| [HELD, WAITING, AWAITING_KEEPER].contains(&d.state.as_str()))
        .map(|d| part(&d))
        .collect();
    let count = |p: &Part| i32::try_from(of.iter().filter(|part| **part == p.id).count()).unwrap_or(i32::MAX);
    parts.iter().map(|p| (p.id.clone(), count(p))).filter(|(_, n)| *n > 0).collect()
}

/// `Rests.words(waiting, resting)`: what the planner is told of them: numbers, and which parts rest.
#[must_use]
pub fn words(waiting: &[(String, i32)], resting: &[String]) -> String {
    let mut parts = distinct(waiting.iter().map(|(p, _)| p).chain(resting).cloned());
    parts.sort_by(|a, b| kotlin::compare(a, b));
    let one = |p: &String| {
        let waits = waiting.iter().find(|(of, _)| of == p);
        let waits = waits.map(|(_, n)| format!("{n} draft{} wait", if *n == 1 { "" } else { "s" }));
        let rests = resting.contains(p).then(|| "it rests, and takes no writing unit now".to_string());
        format!("- {p}: {}", waits.into_iter().chain(rests).collect::<Vec<_>>().join("; "))
    };
    parts.iter().map(one).collect::<Vec<_>>().join("\n")
}

/// `Rests.shown(part, log, drafts, known)`: what a unit on `part` is shown of the campaign's drafts for it, none of them in the
/// playbook, so that it never writes one again. One that read from outside the app is named by its cards alone, as `known` spells
/// them: no word that was read there goes on to a unit that read nothing. Empty when there is none.
#[must_use]
pub fn shown(part: &str, log: &[CampaignEntry], drafts: &[Draft], known: &dyn Fn(&str) -> Option<String>) -> String {
    let unit = |d: &Draft| log.iter().any(|e| e.kind == kinds::UNIT_QUEUED && e.part == part && e.unit == d.unit);
    let shows = |d: &&Draft| d.state != KEPT && d.state != OPEN && !d.ops.is_empty() && unit(d);
    let mut its: Vec<&Draft> = drafts.iter().filter(shows).collect();
    its.sort_by_key(|d| std::cmp::Reverse(d.at));
    let line = |d: &Draft, p: &Play| {
        let what = if d.outside_sourced() {
            let mut named = distinct(p.all_cards().iter().filter_map(|c| known(c)));
            named.truncate(12);
            format!("with {}", if named.is_empty() { "no card named".to_string() } else { named.join(", ") })
        } else {
            one_line::of(&p.title, 120, false)
        };
        format!("- {}: {}, {what}", d.state, p.kind.word())
    };
    let lines = its.into_iter().flat_map(|d| d.after().iter().map(|p| line(d, p)).collect::<Vec<_>>());
    let lines: Vec<String> = lines.take(SHOWN).collect();
    if lines.is_empty() {
        return String::new();
    }
    format!(
        "\n\n## Written for this part already, and not in the playbook\nThey wait for the owner or the advisor, or were refused. Never write one of them again: write what they lack, or nothing.\n{}",
        untrusted::wrap("this campaign's own drafts", &lines.join("\n"))
    )
}

/// `Rests.WAKE`: what takes a part up again, as the person is told it.
const WAKE: &str = "A mark, a Keep, another version of the deck or Go on takes it up again";

/// `Rests.page(state, held, log)`: what a campaign in `state` says beside it: the drafts that wait ([`for_review`]), and the parts
/// that rest and what wakes one.
#[must_use]
pub fn page(state: &str, held: usize, log: &[CampaignEntry]) -> String {
    let parts = distinct(log.iter().filter(|_| state == RUNNING).map(|e| e.part.clone()));
    let words = |e: &CampaignEntry| e.why.strip_suffix(SO).unwrap_or(&e.why).to_string();
    let rests: Vec<String> = parts.iter().filter_map(|p| said(p, log)).map(words).collect();
    let rests = (!rests.is_empty()).then(|| format!("At rest: {}. {WAKE}", rests.join(", ")));
    let review = Some(for_review::words(state, held)).filter(|words| !words.is_empty());
    review.into_iter().chain(rests).collect::<Vec<_>>().join(". ")
}

/// `Rests.note(campaign, rests, every)`: what the person is told as parts begin to rest, once; `every` when none is left.
#[must_use]
pub fn note(campaign: &str, rests: &[String], every: bool) -> String {
    let rest = if rests.len() == 1 { "rests" } else { "rest" };
    let then =
        if every { "Every part rests now, and is looked at once a day." } else { "The rest of the campaign goes on." };
    format!(
        "{campaign}. The study of {} {rest}: its last units brought nothing new. {then} {WAKE}.",
        rests.join(" and of ")
    )
}
