//! `core/ai/evidence/Ledger.kt`: where what Ai wrote into a deck's guide came from. Each entry with a number keeps the
//! check that computed it, so the number can be checked again when the deck changes. Kept beside the guide in
//! `ai/evidence/<deck>.json` as a bare array: kai's stored data, read by every shape an older build wrote.
//!
//! `Evidence.SCRIPT_TOOLS`, which [`mark`] reads, is [`super::evidence::SCRIPT_TOOLS`].
//!
//! Parity lane: `ai-evidence`.

use crate::ai::memory::ai_memory;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::model::card::{Card, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;
use crate::{kotlinx_class, kotlinx_enum};

use super::evidence::SCRIPT_TOOLS;

kotlinx_class! {
    /// `Proof`: the check a number came from.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Proof {
        /// The tool that computed it.
        "tool" => pub tool: String,
        /// What it was asked, as JSON.
        "input" => pub input: String,
        /// The part of its answer the number was read from.
        "excerpt" => pub excerpt: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
        /// The deck it was computed on; empty when the number does not depend on the deck.
        "deck" => pub deck: String = String::new(),
        /// The written effects a goldfish number was computed with.
        "library" => pub library: String = String::new(),
        /// The package of Ai's code that computed it, "name@v#hash".
        "code" => pub code: String = String::new(),
    }
}

kotlinx_enum! {
    /// `Proven.Status`.
    pub enum Status {
        /// `CHECKED`: a check computed every number in it, on the deck as it is.
        Checked = "CHECKED",
        /// `STALE`: computed on a deck that has changed since.
        Stale = "STALE",
        /// `CONTRADICTED`: checked again, and no longer what it says.
        Contradicted = "CONTRADICTED",
        /// `ESTIMATE`: Ai's own, written as one.
        Estimate = "ESTIMATE",
        /// `QUOTED`: someone else's number, written as theirs.
        Quoted = "QUOTED",
    }
}

kotlinx_class! {
    /// `Proven`: a guide entry, word for word, with its proofs.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Proven {
        /// The guide entry.
        "entry" => pub entry: String,
        /// Its proofs.
        "proofs" => pub proofs: Vec<Proof> = Vec::new(),
        /// What it is.
        "status" => pub status: Status = Status::Checked,
        /// When it was last checked.
        "checkedAt" => pub checked_at: i64 = 0,
        /// What the check said when it no longer agrees.
        "note" => pub note: String = String::new(),
    }
}

/// `Ledger.json`: unknown keys skipped, defaults written, lenient, and a value it does not know (a newer status) read
/// as the default.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    is_lenient: true,
    coerce_input_values: true,
    ..Config::DEFAULT
};

/// `Ledger.path(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("evidence/{}.json", ai_memory::safe_id(deck_id))
}

/// `Ledger.read(text)`: the ledger, empty for nothing, blank or a file that does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<Proven> {
    read_or_none(text).unwrap_or_default()
}

/// `Ledger.readOrNull(text)`: the same, none for a file that does not read: for whoever goes on to write it from what it says.
#[must_use]
pub fn read_or_none(text: Option<&str>) -> Option<Vec<Proven>> {
    match text {
        Some(t) if !kotlin::is_blank(t) => kotlinx::decode::<Vec<Proven>>(t, &JSON).ok(),
        _ => Some(Vec::new()),
    }
}

/// `Ledger.write(list)`.
///
/// # Errors
///
/// None that a ledger can hold: it has no floats.
pub fn write(list: &[Proven]) -> Result<String, Failure> {
    kotlinx::encode(&list.to_vec(), &JSON)
}

/// `Ledger.fingerprint(deck, cards)`: the deck as a check saw it, its Main and Extra Deck by card, counted.
#[must_use]
pub fn fingerprint<'a>(deck: &Deck, cards: Option<&dyn Fn(CardId) -> Option<&'a Card>>) -> String {
    let id = |c: CardId| cards.map_or(c, |f| card_identity::canonical(c, f));
    let main: Vec<i32> = deck.main.iter().map(|c| id(*c).0).collect();
    let extra: Vec<i32> = deck.extra.iter().map(|c| id(*c).0).collect();
    hash(&format!("v2|m:{}|e:{}", part(&main), part(&extra)))
}

/// `Ledger.fingerprintV1(deck)`: the print before 1.1.62, every passcode as written, the Side Deck in it.
#[must_use]
pub fn fingerprint_v1(deck: &Deck) -> String {
    let ids = |xs: &[CardId]| xs.iter().map(|c| c.0).collect::<Vec<_>>();
    hash(&format!("m:{}|e:{}|s:{}", part(&ids(&deck.main)), part(&ids(&deck.extra)), part(&ids(&deck.side))))
}

/// `Ledger.prints(deck, cards)`: both prints that stand for the deck as it is.
#[must_use]
pub fn prints<'a>(deck: &Deck, cards: Option<&dyn Fn(CardId) -> Option<&'a Card>>) -> Vec<String> {
    let mut out = vec![fingerprint(deck, cards)];
    let v1 = fingerprint_v1(deck);
    if !out.contains(&v1) {
        out.push(v1);
    }
    out
}

/// Each passcode with its count, sorted by its text.
fn part(ids: &[i32]) -> String {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for id in ids {
        let key = id.to_string();
        match counts.iter_mut().find(|(k, _)| *k == key) {
            Some((_, n)) => *n += 1,
            None => counts.push((key, 1)),
        }
    }
    counts.sort_by(|(a, _), (b, _)| kotlin::compare(a, b));
    counts.iter().map(|(k, n)| format!("{k}x{n}")).collect::<Vec<_>>().join(",")
}

/// A short, stable hash: FNV-1a over the text's UTF-16 units, in hexadecimal.
fn hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for unit in s.encode_utf16() {
        h ^= u64::from(unit);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:x}")
}

/// `Ledger.put(list, proven, replaced)`: `list` with `proven` in place of whatever stood for the same entry, or for
/// `replaced`.
#[must_use]
pub fn put(list: &[Proven], proven: Proven, replaced: Option<&str>) -> Vec<Proven> {
    let mut out: Vec<Proven> =
        list.iter().filter(|p| p.entry != proven.entry && Some(p.entry.as_str()) != replaced).cloned().collect();
    out.push(proven);
    out
}

/// `Ledger.prune(list, entries)`: `list` kept to the entries the guide still holds.
#[must_use]
pub fn prune(list: &[Proven], entries: &[String]) -> Vec<Proven> {
    list.iter().filter(|p| entries.contains(&p.entry)).cloned().collect()
}

/// `Ledger.LIBRARY_MOVED`: why a number went stale though the deck did not change.
pub const LIBRARY_MOVED: &str = "a written effect it used has changed since";
/// Why a number an older version kept is stale: its proof holds it only as what was asked, never as an answer.
pub const PUT_INTO_A_SUM: &str = "the number was only put into a sum, which does not work it out";

/// `Ledger.staleAgainst(list, now, library, also)`: every entry computed on another deck than `now` (or one of `also`)
/// or with other written effects than `library` marked stale; estimates stay what they are.
#[must_use]
pub fn stale_against(list: &[Proven], now: &str, library: Option<&str>, also: &[String]) -> Vec<Proven> {
    list.iter()
        .map(|p| {
            let deck_moved = p.proofs.iter().any(|x| !x.deck.is_empty() && x.deck != now && !also.contains(&x.deck));
            let library_moved =
                library.is_some_and(|l| p.proofs.iter().any(|x| !x.library.is_empty() && x.library != l));
            if p.status == Status::Estimate || (!deck_moved && !library_moved) {
                p.clone()
            } else if p.status == Status::Checked {
                Proven {
                    status: Status::Stale,
                    note: if library_moved && !deck_moved { LIBRARY_MOVED.to_string() } else { p.note.clone() },
                    ..p.clone()
                }
            } else {
                p.clone()
            }
        })
        .collect()
}

/// The tools of `p`'s proofs, each once, joined as `joinToString` joins them.
fn tools(proofs: &[&Proof]) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for p in proofs {
        if !seen.contains(&p.tool.as_str()) {
            seen.push(&p.tool);
        }
    }
    seen.join(", ")
}

fn scripted(p: &Proof) -> bool {
    SCRIPT_TOOLS.contains(&p.tool.as_str())
}

/// `Ledger.mark(p)`: the mark an entry wears where the guide is read; none for no record.
#[must_use]
pub fn mark(p: Option<&Proven>) -> Option<String> {
    let p = p?;
    let all: Vec<&Proof> = p.proofs.iter().collect();
    Some(match p.status {
        Status::Checked => {
            let code: Vec<&Proof> = all.iter().copied().filter(|x| !x.code.is_empty()).collect();
            if !code.is_empty() {
                let names: Vec<&str> = code.iter().map(|x| x.code.split('#').next().unwrap_or("")).collect();
                format!("computed by Ai's code ({}), not checked by the app", names.join(", "))
            } else if !all.is_empty() && all.iter().all(|x| scripted(x)) {
                "computed by a World script, not checked by the app".to_string()
            } else if all.iter().any(|x| scripted(x)) {
                let ours: Vec<&Proof> = all.iter().copied().filter(|x| !scripted(x)).collect();
                format!("checked by {}; a World script's numbers not checked by the app", tools(&ours))
            } else {
                format!("checked by {}", tools(&all))
            }
        }
        Status::Stale => {
            if p.note == LIBRARY_MOVED {
                format!("stale: {LIBRARY_MOVED} \u{2014} run the goldfish again before relying on it")
            } else if p.note == PUT_INTO_A_SUM {
                format!("stale: {PUT_INTO_A_SUM} \u{2014} compute it before relying on it")
            } else {
                "stale: the deck changed since this was computed \u{2014} check it again before relying on it"
                    .to_string()
            }
        }
        Status::Contradicted => {
            let note = if kotlin::is_blank(&p.note) { String::new() } else { format!(" ({})", p.note) };
            format!("contradicted: checked again, it no longer holds{note}")
        }
        Status::Estimate => "estimate, not computed".to_string(),
        Status::Quoted => {
            if !all.is_empty() && all.iter().all(|x| scripted(x)) {
                "per a World script, not checked by the app".to_string()
            } else {
                format!("quoted from {}, not computed", tools(&all))
            }
        }
    })
}

/// `Ledger.annotate(entries, list)`: the guide's entries with their marks, for the prompt.
#[must_use]
pub fn annotate(entries: &[String], list: &[Proven]) -> Vec<String> {
    entries
        .iter()
        .map(|e| {
            // `associateBy`: the last record of an entry wins.
            let record = list.iter().rev().find(|p| p.entry == *e);
            mark(record).map_or_else(|| e.clone(), |m| format!("{e} [{m}]"))
        })
        .collect()
}
