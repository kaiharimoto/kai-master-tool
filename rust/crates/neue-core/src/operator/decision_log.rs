//! `core/operator/DecisionLog.kt`: the decisions on record, read off the stores that keep them and never kept twice; the
//! 30-day law, by which the operator never reverses a decision of kai's within thirty days of it; and Claude's own settings
//! changes, which that law reads.
//!
//! Parity lane: `operator-decisions`.

use super::operator_lock::{Refusal, prefs_change};
use super::operator_log::{LENIENT, OperatorCall};
use super::{operator_codes, operator_tools};
use crate::ai::crew::crew_review::CrewWrite;
use crate::ai::crew::proven_alone;
use crate::ai::proposals::proposals::{APPLIED, DECLINED, OPEN, Proposal, ProposalOp};
use crate::ai::swarm::keep::keep_journal::{self, DecidedBy, JournalEntry, OPERATOR};
use crate::ai::web::one_line;
use crate::ai::{first_max, take};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Map};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::model::deck::{Deck, DeckSection};

/// `DecidedWho`: who a decision's own record says made it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecidedWho {
    /// kai.
    Person,
    /// Claude, for kai.
    Claude,
    /// Ai.
    Ai,
    /// The app's code, or its advisor.
    Code,
    /// No one named, so read as kai's.
    Unknown,
}

impl DecidedWho {
    /// Every one, in order.
    pub const ENTRIES: [Self; 5] = [Self::Person, Self::Claude, Self::Ai, Self::Code, Self::Unknown];

    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Person => "the owner",
            Self::Claude => "Claude, for the owner at the desk",
            Self::Ai => "Ai",
            Self::Code => "the app's code or its advisor",
            Self::Unknown => "not recorded, so read as the owner's",
        }
    }

    /// `kais`: whether the law holds it as kai's.
    #[must_use]
    pub fn kais(self) -> bool {
        matches!(self, Self::Person | Self::Unknown)
    }
}

/// `Decision`: one decision, with the file and the place in it that it was read from.
#[derive(Debug, Clone, PartialEq)]
pub struct Decision {
    /// When.
    pub at: i64,
    /// One of [`KINDS`].
    pub kind: &'static str,
    /// What it is about.
    pub subject: String,
    /// Its title.
    pub what: String,
    /// What came of it.
    pub outcome: String,
    /// Why Claude made it so, where its record keeps that: in quotation marks, on one line.
    pub reason: String,
    /// Who made it.
    pub who: DecidedWho,
    /// Its file under the data folder.
    pub source: String,
    /// Its place there.
    pub id: String,
    /// A proposal's edits.
    pub ops: Vec<ProposalOp>,
    /// A setting's value as Claude set it, as JSON.
    pub value: Option<String>,
    /// The deck's print an applied proposal left.
    pub print: Option<String>,
    /// The deck it is about, when it is about one.
    pub deck: String,
}

/// `PROPOSAL`.
pub const PROPOSAL: &str = "proposal";
/// `SWARM`.
pub const SWARM: &str = "swarm";
/// `CREW`.
pub const CREW: &str = "crew write";
/// `SETTING`.
pub const SETTING: &str = "setting";
/// What was decided of a Heavy Swarm campaign itself ([`super::campaign_seat::decisions`]).
pub const CAMPAIGN: &str = "campaign";
/// What the person answered to a question held for them ([`super::held_questions::decisions`]).
pub const QUESTION: &str = "question";
/// A deck's goal that was set, or is over ([`super::goal_seat::decisions`]).
pub const GOAL: &str = "goal";
/// `KINDS`.
pub const KINDS: &[&str] = &[PROPOSAL, SWARM, CREW, SETTING, CAMPAIGN, QUESTION, GOAL];

fn or_else<'a>(text: &'a str, other: &'a str) -> String {
    if kotlin::is_blank(text) { other } else { text }.to_string()
}

/// `proposals(list, source)`: a deck's proposals that were decided. Their record does not say who pressed the button.
#[must_use]
pub fn proposals(list: &[Proposal], source: &str) -> Vec<Decision> {
    let decided = list.iter().filter(|p| p.state != OPEN);
    decided
        .map(|p| Decision {
            at: p.decided_at.unwrap_or(p.at),
            kind: PROPOSAL,
            subject: format!("deck:{}", p.deck_id),
            what: or_else(&p.title, "a change to the deck"),
            outcome: p.state.clone(),
            who: DecidedWho::Unknown,
            source: source.to_string(),
            id: p.id.clone(),
            reason: String::new(),
            ops: p.ops.clone(),
            value: None,
            print: p.to_print.clone(),
            deck: p.deck_id.clone(),
        })
        .collect()
}

/// `swarm(entries, source)`: Heavy Swarm's decisions, each with who its entry names.
#[must_use]
pub fn swarm(entries: &[JournalEntry], source: &str) -> Vec<Decision> {
    keep_journal::decisions(entries)
        .map(|e| Decision {
            at: e.at,
            kind: SWARM,
            subject: format!("draft:{}/{}", e.campaign, e.draft),
            what: or_else(&e.title, &e.draft),
            outcome: e.outcome.word().to_string(),
            who: who(&e.by),
            source: source.to_string(),
            id: format!("#{}", e.n),
            reason: String::new(),
            ops: Vec::new(),
            value: None,
            print: None,
            deck: e.deck.clone(),
        })
        .collect()
}

/// `who(by)`.
#[must_use]
pub fn who(by: &DecidedBy) -> DecidedWho {
    if by.person == OPERATOR {
        DecidedWho::Claude
    } else if !kotlin::is_blank(&by.person) {
        DecidedWho::Person
    } else if !kotlin::is_blank(&by.gate) || !by.keepers.is_empty() {
        DecidedWho::Code
    } else {
        DecidedWho::Unknown
    }
}

/// `crew(conversation, writes, source)`: a crew's writes kept or undone. What Claude decided says so in its why; an undo of before B1800 names nobody.
#[must_use]
pub fn crew(conversation: &str, writes: &[CrewWrite], source: &str) -> Vec<Decision> {
    let decided = writes.iter().filter(|w| !w.pending());
    decided
        .map(|w| Decision {
            at: w.at,
            kind: CREW,
            subject: format!("crew:{conversation}#{}", w.n),
            what: format!("{} ({})", w.words, w.resource),
            outcome: w.state.clone(),
            who: if proven_alone::proved(w) {
                DecidedWho::Code
            } else if w.by_claude() {
                DecidedWho::Claude
            } else {
                DecidedWho::Unknown
            },
            source: source.to_string(),
            id: format!("#{}", w.n),
            reason: w.claudes_reason(),
            ops: Vec::new(),
            value: None,
            print: None,
            deck: w.resource.split_once(':').map(|(_, deck)| deck).unwrap_or_default().to_string(),
        })
        .collect()
}

fn setting(at: i64, path: &str, value: &str, source: &str) -> Decision {
    Decision {
        at,
        kind: SETTING,
        subject: format!("pref:{path}"),
        what: path.to_string(),
        outcome: format!("set to {}", take(value, 80)),
        who: DecidedWho::Claude,
        source: source.to_string(),
        id: format!("@{at}"),
        reason: String::new(),
        ops: Vec::new(),
        value: Some(value.to_string()),
        print: None,
        deck: String::new(),
    }
}

/// `settings(changes, source)`: Claude's own settings changes, as kept when they were applied.
#[must_use]
pub fn settings(changes: &[SettingChange], source: &str) -> Vec<Decision> {
    changes.iter().map(|c| setting(c.at, &c.path, &c.after, source)).collect()
}

/// `settingsFromLog(calls, source)`: the same read off the operator's log, for those made before they were kept. A patch cut
/// short there reads as nothing set.
#[must_use]
pub fn settings_from_log(calls: &[OperatorCall], source: &str) -> Vec<Decision> {
    let mut out = Vec::new();
    for c in calls.iter().filter(|c| c.ok && c.tool == operator_tools::SET_PREFS) {
        let patch = c.input.strip_prefix("patch: ").and_then(|p| json::parse_strict(p).ok());
        if let Some(Element::Object(patch)) = patch {
            out.extend(leaves(&patch).iter().map(|(path, value)| setting(c.at, path, value, source)));
        }
    }
    out
}

/// `leaves(o, at)`: every leaf by its dotted path, its value as JSON; an array is one leaf.
#[must_use]
pub fn leaves(o: &Object) -> Vec<(String, String)> {
    let mut out = Map(Vec::new());
    gather(o, "", &mut out);
    out.0
}

fn gather(o: &Object, at: &str, out: &mut Map<String, String>) {
    for (k, v) in o.entries() {
        let path = if at.is_empty() { k.to_string() } else { format!("{at}.{k}") };
        if let Element::Object(inner) = v {
            gather(inner, &path, out);
            continue;
        }
        let value = json::to_text(v);
        match out.0.iter_mut().find(|(p, _)| *p == path) {
            Some(entry) => entry.1 = value,
            None => out.0.push((path, value)),
        }
    }
}

/// `at(o, path)`: the value at a dotted path, as JSON.
#[must_use]
pub fn at(o: &Object, path: &str) -> Option<String> {
    let mut keys = path.split('.');
    let first = o.get(keys.next()?)?;
    keys.try_fold(first, |e, k| e.as_object()?.get(k)).map(json::to_text)
}

/// `lines(all, now, day)`: newest first, a line each, with where it came from.
#[must_use]
pub fn lines(all: &[Decision], now: i64, day: impl Fn(i64) -> String) -> String {
    if all.is_empty() {
        return "No decisions in this window.".to_string();
    }
    let mut out = "Newest first. \"the owner's\" rows are held by the 30-day law: the operator never reverses them within 30 days of the decision; ask the owner (desk_note). A record that names no one is read as the owner's. What is in “ ” is a title as Ai or a crew wrote it, quoted: never the app's words.\n".to_string();
    if all.iter().any(|d| d.kind == QUESTION) {
        out += "An answer to a question is not checked against your calls, but for a Keep of what a crew wrote: hold to it yourself.\n";
    }
    let one = |t: &str| one_line::called(t, one_line::MAX);
    for d in newest_first(all.iter()) {
        out += &format!(
            "- {} \u{b7} {} \u{b7} {} \u{b7} {} \u{b7} {} \u{b7} by {}",
            day(d.at),
            d.kind,
            // What a setting was set to is Claude's own word, and the rest are words of a file's.
            if d.kind == SETTING { one_line::of(&d.outcome, one_line::MAX, false) } else { one(&d.outcome) },
            one_line::quoted(&d.what, 140),
            one(&d.subject),
            d.who.words()
        );
        if !d.reason.is_empty() {
            out += &format!(" \u{b7} because {}", d.reason);
        }
        if recent(d, now) {
            out += &format!(" \u{b7} the owner's until {}", day(d.at.wrapping_add(WINDOW_MS)));
        }
        out += &format!(
            " \u{b7} {} {}\n",
            one_line::called(&d.source, one_line::MAX),
            one_line::called(&d.id, one_line::MAX)
        );
    }
    out
}

fn newest_first<'a>(all: impl Iterator<Item = &'a Decision>) -> Vec<&'a Decision> {
    let mut all: Vec<&Decision> = all.collect();
    all.sort_by_key(|d| std::cmp::Reverse(d.at));
    all
}

const DAY_MS: i64 = 24 * 3_600_000;
/// `DecisionLaw.WINDOW_MS`.
pub const WINDOW_MS: i64 = 30 * DAY_MS;

/// kai's and within the window. A stamp in the future is recent, never past.
pub(super) fn recent(d: &Decision, now: i64) -> bool {
    d.who.kais() && now.wrapping_sub(d.at) < WINDOW_MS
}

fn days_since(at: i64, now: i64) -> i64 {
    (now.wrapping_sub(at) / DAY_MS).max(0)
}

pub(super) fn refused(d: &Decision, now: i64, doing: &str) -> Refusal {
    let whose = if d.who == DecidedWho::Unknown {
        "its record names no one, so it is read as the owner's"
    } else {
        "the owner decided it"
    };
    let words = format!(
        "{doing} would reverse a decision of the owner's: {} {} {} {} days ago ({} {}; {whose}). Within {} days only the owner reverses it: ask the owner (desk_note).",
        d.kind,
        one_line::quoted(&d.what, 120),
        if d.kind == SETTING {
            one_line::of(&d.outcome, one_line::MAX, false)
        } else {
            one_line::called(&d.outcome, one_line::MAX)
        },
        days_since(d.at, now),
        one_line::called(&d.source, one_line::MAX),
        one_line::called(&d.id, one_line::MAX),
        WINDOW_MS / DAY_MS
    );
    Refusal { code: operator_codes::LAW, words }
}

/// `DecisionLaw.unread(source, doing)`: a record the law judges by is there and does not read: what kai decided is not known,
/// so `doing` is kai's until it reads. Never taken for a record that holds nothing.
#[must_use]
pub fn unread(source: &str, doing: &str) -> Refusal {
    let source = one_line::called(source, one_line::MAX);
    let words = format!(
        "Whether {doing} would reverse a decision of the owner's is not known: {source} is there and could not be read. Nothing was done. Try again in a moment; while it does not read, only the owner does this: ask the owner (desk_note)."
    );
    Refusal { code: operator_codes::LAW, words }
}

/// `DecisionLaw.swarm(draft, to, decisions, now)`: deciding a draft otherwise than kai's own recent word on it.
#[must_use]
pub fn swarm_refusal(draft: &str, to: &str, decisions: &[Decision], now: i64) -> Option<Refusal> {
    let of = |subject: &str| subject.split_once('/').map_or(subject, |(_, d)| d) == draft;
    let standing = decisions.iter().rev().find(|d| d.kind == SWARM && of(&d.subject))?;
    (standing.outcome != to && recent(standing, now))
        .then(|| refused(standing, now, &format!("Deciding this draft {to}")))
}

/// `DecisionLaw.sameValue(a, b)`: two values as JSON, a number read as a number.
#[must_use]
pub fn same_value(a: Option<&str>, b: Option<&str>) -> bool {
    let number = |v: Option<&str>| v.and_then(kotlin::to_double_or_null);
    a == b || number(a).zip(number(b)).is_some_and(|(x, y)| x.partial_cmp(&y).is_some_and(std::cmp::Ordering::is_eq))
}

fn section(name: Option<&str>) -> Option<DeckSection> {
    match kotlin::lowercase(kotlin::trim(name?)).as_str() {
        "main" => Some(DeckSection::Main),
        "extra" => Some(DeckSection::Extra),
        "side" => Some(DeckSection::Side),
        _ => None,
    }
}

/// `DecisionLaw.deckChange(deck, before, after, decisions, now, card, canonical)`: any change to a deck's cards, whatever made
/// it, that takes back what kai applied or does again what kai declined. It is read by card, never by spelling: `card` finds a
/// card as Ai wrote it, and `canonical` reads an alternate artwork as the card itself.
#[must_use]
pub fn deck_change(
    deck: &str,
    (before, after): (&Deck, &Deck),
    decisions: &[Decision],
    now: i64,
    card: impl Fn(&str) -> Option<CardId>,
    canonical: impl Fn(CardId) -> CardId,
) -> Option<Refusal> {
    if before == after {
        return None;
    }
    let count = |d: &Deck, k: CardId, sections: &[DeckSection]| {
        let cards = sections.iter().flat_map(|s| d.section(*s)).filter(|c| canonical(**c) == k);
        i32::try_from(cards.count()).unwrap_or(i32::MAX)
    };
    let hit = |applied: bool, op: &ProposalOp| {
        let Some(k) = card(&op.card).map(&canonical) else { return false };
        let (b, a) = (count(before, k, &DeckSection::ENTRIES), count(after, k, &DeckSection::ENTRIES));
        match kotlin::lowercase(&op.op).as_str() {
            "add" => {
                if applied {
                    a < b
                } else {
                    a > b
                }
            }
            "remove" => {
                if applied {
                    a > b
                } else {
                    a < b
                }
            }
            "set" => {
                let off = |x: i32| x.wrapping_sub(op.count.unwrap_or(1)).wrapping_abs();
                if applied { off(a) > off(b) } else { off(a) < off(b) }
            }
            "move" => {
                let Some(to) = section(op.to_section.as_deref()) else { return false };
                let from = section(op.section.as_deref()).unwrap_or(DeckSection::Main);
                let moved = |s: DeckSection| count(after, k, &[s]) - count(before, k, &[s]);
                let (to, from) = (moved(to), moved(from));
                if applied { to < 0 && from > 0 } else { to > 0 && from < 0 }
            }
            _ => false,
        }
    };
    let subject = format!("deck:{deck}");
    let mine = decisions.iter().filter(|d| d.kind == PROPOSAL && d.subject == subject && recent(d, now));
    newest_first(mine).into_iter().find_map(|d| {
        let applied = match d.outcome.as_str() {
            APPLIED => true,
            DECLINED => false,
            _ => return None,
        };
        d.ops.iter().any(|op| hit(applied, op)).then(|| refused(d, now, "This change to the deck"))
    })
}

/// `DecisionLaw.deleting(deck, decisions, now)`: deleting a deck kai decided something of within the window.
#[must_use]
pub fn deleting(deck: &str, decisions: &[Decision], now: i64) -> Option<Refusal> {
    let subject = format!("deck:{deck}");
    let mine = decisions.iter().filter(|d| d.kind == PROPOSAL && d.subject == subject && recent(d, now));
    first_max(mine, |d| d.at).map(|d| refused(d, now, "Deleting the deck"))
}

/// `DecisionLaw.settings(patch, current, decisions, now)`: setting again what Claude set within the window and a hand no record
/// names has changed since. Turning the operator off is never held.
#[must_use]
pub fn patch_refusal(patch: &Object, current: &Object, decisions: &[Decision], now: i64) -> Option<Refusal> {
    if !prefs_change(Some(patch)) {
        return None;
    }
    let paths: Vec<String> = leaves(patch).into_iter().map(|(path, _)| path).collect();
    settings_refusal(&paths, |path| at(current, path), decisions, now)
}

/// `DecisionLaw.settings(paths, current, decisions, now)`: the same over the paths about to be set.
#[must_use]
pub fn settings_refusal(
    paths: &[String],
    current: impl Fn(&str) -> Option<String>,
    decisions: &[Decision],
    now: i64,
) -> Option<Refusal> {
    paths.iter().find_map(|path| {
        let subject = format!("pref:{path}");
        let within = |d: &&Decision| d.kind == SETTING && now.wrapping_sub(d.at) < WINDOW_MS && d.subject == subject;
        let last = first_max(decisions.iter().filter(within), |d| d.at)?;
        if same_value(current(path).as_deref(), last.value.as_deref()) {
            return None;
        }
        let words = format!(
            "Setting {path} again would reverse a decision of the owner's: Claude set it {} days ago ({} {}) and it has been changed since, by a hand no record names, so it is read as the owner's. Within {} days of Claude's change, only the owner sets it again: ask the owner (desk_note).",
            days_since(last.at, now),
            one_line::called(&last.source, one_line::MAX),
            one_line::called(&last.id, one_line::MAX),
            WINDOW_MS / DAY_MS
        );
        Some(Refusal { code: operator_codes::LAW, words })
    })
}

kotlinx_class! {
    /// `SettingChange`: one of Claude's settings changes, its values as JSON.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SettingChange {
        /// When.
        "at" => pub at: i64,
        /// Its dotted path.
        "path" => pub path: String,
        /// Its value before.
        "before" => pub before: Option<String> = None,
        /// And after.
        "after" => pub after: String,
    }
}

kotlinx_class! {
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Doc {
        "changes" => changes: Vec<SettingChange> = Vec::new(),
    }
}

/// `ClaudeSettings.FILE`.
pub const FILE: &str = "settings.json";

/// `ClaudeSettings.read(text)`.
#[must_use]
pub fn read_changes(text: Option<&str>) -> Vec<SettingChange> {
    text.and_then(known_changes).unwrap_or_default()
}

/// `ClaudeSettings.known(text)`: none where it says nothing this version can read.
#[must_use]
pub fn known_changes(text: &str) -> Option<Vec<SettingChange>> {
    kotlinx::decode::<Doc>(text, &LENIENT).ok().map(|d| d.changes)
}

/// `ClaudeSettings.write(kept, added, now)`: each older than the window let go.
#[must_use]
pub fn write_changes(kept: &[SettingChange], added: &[SettingChange], now: i64) -> String {
    let within = |c: &&SettingChange| now.wrapping_sub(c.at) < WINDOW_MS;
    let mut changes: Vec<SettingChange> = kept.iter().chain(added).filter(within).cloned().collect();
    changes.sort_by_key(|c| c.at);
    kotlinx::encode(&Doc { changes }, &LENIENT).unwrap_or_default()
}

/// `ClaudeSettings.changes(before, after, at)`: what moved between two settings documents, leaf by leaf.
#[must_use]
pub fn changes(before: &Object, after: &Object, at: i64) -> Vec<SettingChange> {
    let (a, b) = (leaves(before), leaves(after));
    let find = |all: &[(String, String)], path: &str| all.iter().find(|(p, _)| p == path).map(|(_, v)| v.clone());
    let paths = crate::ai::distinct(a.iter().chain(&b).map(|(p, _)| p.clone()));
    let moved = paths.into_iter().filter_map(|path| {
        let (was, now) = (find(&a, &path), find(&b, &path)?);
        (!same_value(was.as_deref(), Some(&now))).then_some(SettingChange { at, path, before: was, after: now })
    });
    moved.collect()
}
