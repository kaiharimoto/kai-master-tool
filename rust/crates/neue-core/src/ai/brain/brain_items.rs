//! `core/ai/brain/BrainItems.kt`: how Ai knows an item of what it learned about a deck, read from the stores as they
//! stand, never a word the model typed and never stored beside them. Only a run raises an item: a playbook entry's
//! check, a guide entry's proof in the evidence ledger.
//!
//! Parity lane: `ai-brain`.

use std::sync::LazyLock;

use crate::ai::evidence::evidence;
use crate::ai::evidence::ledger::{Proven, Status};
use crate::ai::playbook::playbook::{Confidence, Kind, Play, Playbook, line_print};
use crate::ai::report::session_report;
use crate::ai::web::one_line;
use crate::ai::{distinct, fnv, take};
use crate::kotlin::{self, regex::Regex};

use super::brain_checks::{self, BrainCheck};

/// `BrainState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrainState {
    /// `SAID`: someone said it.
    Said,
    /// `SHOWN`: a replay or the author shows it happening.
    Shown,
    /// `CHECKED`: a run of the app's proved it on the deck as it is.
    Checked,
    /// `MEASURED`: a run measured how often it holds, short of every time.
    Measured,
    /// `STALE`: a run proved it once, on a deck or words that have changed since.
    Stale,
    /// `CONTRADICTED`: checked again, and it no longer holds.
    Contradicted,
    /// `UNCHECKABLE`: no run can check it yet.
    Uncheckable,
}

impl BrainState {
    /// `BrainState.entries`.
    pub const ENTRIES: [Self; 7] =
        [Self::Said, Self::Shown, Self::Checked, Self::Measured, Self::Stale, Self::Contradicted, Self::Uncheckable];

    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Said => "said",
            Self::Shown => "shown",
            Self::Checked => "checked",
            Self::Measured => "measured",
            Self::Stale => "stale",
            Self::Contradicted => "contradicted",
            Self::Uncheckable => "uncheckable",
        }
    }

    /// `means`.
    #[must_use]
    pub fn means(self) -> &'static str {
        match self {
            Self::Said => "said, not checked",
            Self::Shown => "shown by a source, not checked",
            Self::Checked => "checked by a run",
            Self::Measured => "measured by a run, short of always",
            Self::Stale => "checked once; changed since",
            Self::Contradicted => "a check says otherwise",
            Self::Uncheckable => "needs cards not written yet",
        }
    }
}

/// `BrainItem`: a playbook entry or a guide entry, with its state and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrainItem {
    /// `p:<id>` for a playbook entry, `g:<hash>` for a guide entry.
    pub id: String,
    /// [`PLAYBOOK`] or [`GUIDE`].
    pub layer: &'static str,
    /// The playbook's kind, or the guide's label.
    pub kind: String,
    /// Its title.
    pub title: String,
    /// The cards it touches.
    pub cards: Vec<String>,
    /// How it is known.
    pub state: BrainState,
    /// Why it stands so, in a few words.
    pub why: String,
    /// Whose word it is: [`PERSON`], [`AUTHOR`] or [`AI`].
    pub source: &'static str,
}

/// `BrainCounts`: a deck's brain counted, by layer and state, each in the order first met.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrainCounts {
    /// `byLayer`.
    pub by_layer: Vec<(&'static str, Vec<(BrainState, i32)>)>,
}

impl BrainCounts {
    /// `total`.
    #[must_use]
    pub fn total(&self) -> i32 {
        self.by_layer.iter().flat_map(|(_, states)| states).map(|(_, n)| n).sum()
    }

    /// `of(state)`.
    #[must_use]
    pub fn of(&self, state: BrainState) -> i32 {
        self.by_layer.iter().flat_map(|(_, states)| states).filter(|(s, _)| *s == state).map(|(_, n)| n).sum()
    }
}

/// `BrainItems.PLAYBOOK`.
pub const PLAYBOOK: &str = "playbook";
/// `BrainItems.GUIDE`.
pub const GUIDE: &str = "guide";
/// `BrainItems.PERSON`.
pub const PERSON: &str = "person";
/// `BrainItems.AUTHOR`: a course's, a video's.
pub const AUTHOR: &str = "author";
/// `BrainItems.AI`: worked out.
pub const AI: &str = "ai";
/// `BrainItems.HERE`: the brain's own checks are this device's.
pub const HERE: &str = "checked on this device";

/// What a playbook is read against (`BrainItems.of`'s other arguments).
pub struct Known<'a> {
    /// The deck's prints as it stands, or empty when that cannot be said.
    pub prints: &'a [String],
    /// The brain's own check records.
    pub checks: &'a [BrainCheck],
    /// The names of cards among a check's cards whose scripts a crew asked for and the person has not played.
    pub ai_scripts: &'a dyn Fn(&[i32]) -> Vec<String>,
    /// Whether a card's effects are not written.
    pub inert: &'a dyn Fn(&str) -> bool,
}

/// `BrainItems.of(book, prints, checks, aiScripts, inert)`: every playbook entry as an item.
#[must_use]
pub fn of(book: &Playbook, known: &Known<'_>) -> Vec<BrainItem> {
    let item = |p: &Play| {
        let id = format!("p:{}", p.id);
        let (state, why) = state_of(p, &id, known);
        BrainItem {
            id,
            layer: PLAYBOOK,
            kind: p.kind.word().to_string(),
            title: one_line::joined(&p.title),
            cards: p.all_cards(),
            state,
            why,
            source: source_of(p),
        }
    };
    book.entries.iter().map(item).collect()
}

/// The first few of some names.
fn few(names: &[String]) -> String {
    names.iter().take(3).cloned().collect::<Vec<_>>().join(", ")
}

/// Why an entry stands as it does. The order is the rule: a run that contradicts it outranks one that verified it on
/// blanks, since the real hands are what a game deals; and a run that could not play it since its check leaves it
/// uncheckable, never still checked.
fn state_of(p: &Play, id: &str, known: &Known<'_>) -> (BrainState, String) {
    let record = brain_checks::standing(known.checks, id, &line_print(p), known.prints);
    let is = |state: BrainState| record.filter(|r| r.state == state.word());
    let all = p.all_cards();
    let stuck: Vec<String> =
        if p.kind == Kind::Line { all.into_iter().filter(|c| (known.inert)(c)).collect() } else { Vec::new() };
    let through_ais = |cards: &[i32]| {
        let through = (known.ai_scripts)(cards);
        (!through.is_empty()).then(|| (BrainState::Shown, format!("checked on Ai's script for {}", few(&through))))
    };
    if let Some(r) = is(BrainState::Contradicted) {
        return (BrainState::Contradicted, here(&r.why));
    }
    if let Some(check) = &p.check {
        let checked = p.checked();
        if let Some(r) = is(BrainState::Uncheckable).filter(|r| checked && r.at >= check.at) {
            return (BrainState::Uncheckable, here(&r.why));
        }
        if checked && !stuck.is_empty() {
            let end = if stuck.len() == 1 { "'s effect isn't written now" } else { "'s effects aren't written now" };
            return (BrainState::Uncheckable, format!("checked once; {}{end}", few(&stuck)));
        }
        if !checked {
            return (BrainState::Stale, "its words changed since its check".to_string());
        }
        if !kotlin::is_blank(&check.deck) && !known.prints.is_empty() && !known.prints.contains(&check.deck) {
            return (BrainState::Stale, "checked on another version of the deck".to_string());
        }
        let measured = is(BrainState::Measured).map(|r| format!("; {}", here(&r.why))).unwrap_or_default();
        return through_ais(&check.cards).unwrap_or_else(|| {
            (BrainState::Checked, {
                let what = if p.kind == Kind::Line { ": its steps and end board checked" } else { ", checked" };
                format!("{}{what}{measured}", check.tool)
            })
        });
    }
    if let Some(r) = is(BrainState::Checked) {
        return through_ais(&r.cards).unwrap_or_else(|| (BrainState::Checked, here(&r.why)));
    }
    for state in [BrainState::Stale, BrainState::Uncheckable, BrainState::Measured, BrainState::Said, BrainState::Shown]
    {
        if let Some(r) = is(state) {
            return (state, here(&r.why));
        }
    }
    if !stuck.is_empty() {
        let more = if stuck.len() > 3 { format!(" and {} more", stuck.len() - 3) } else { String::new() };
        return (BrainState::Uncheckable, format!("needs {}{more}", few(&stuck)));
    }
    if p.trust() == Confidence::Shown {
        return (BrainState::Shown, p.sources.first().map_or_else(|| "shown".to_string(), |s| s.ref_.clone()));
    }
    let said = if p.unchecked() { "said verified; no run behind it" } else { p.trust().word() };
    (BrainState::Said, said.to_string())
}

/// `BrainItems.saidByPerson(ref)`: whether a source says the person said it: "the person, 2026-11-01", never "The Personal
/// Guide".
#[must_use]
pub fn said_by_person(reference: &str) -> bool {
    let r = crate::ai::units(kotlin::trim(reference));
    let n = evidence::PERSON.len();
    r.len() >= n
        && kotlin::equals_ignore_case(&crate::ai::text_of(&r[..n]), evidence::PERSON)
        && !r.get(n).is_some_and(|c| kotlin::is_letter_or_digit(*c))
}

/// `BrainItems.sourceOf(p)`: whose word an entry is.
#[must_use]
pub fn source_of(p: &Play) -> &'static str {
    if p.confidence == Confidence::Inferred || p.unchecked() {
        AI
    } else if p.sources.iter().any(|s| said_by_person(&s.ref_)) {
        PERSON
    } else if p.sources.is_empty() {
        AI
    } else {
        AUTHOR
    }
}

/// `BrainItems.guide(entries, ledger)`: every guide entry as an item, its state from the evidence ledger.
#[must_use]
pub fn guide(entries: &[String], ledger: &[Proven]) -> Vec<BrainItem> {
    let item = |e: &String| {
        let (label, body) = session_report::split(e);
        let (state, why) = match ledger.iter().rev().find(|p| p.entry == *e) {
            None => (BrainState::Said, "no number checked".to_string()),
            Some(p) => proved(p),
        };
        BrainItem {
            id: guide_id(e),
            layer: GUIDE,
            kind: label,
            title: take(&body, 120),
            cards: cards_in(&body),
            state,
            why,
            source: "",
        }
    };
    entries.iter().map(item).collect()
}

/// A guide entry's state from its record.
fn proved(p: &Proven) -> (BrainState, String) {
    match p.status {
        // Ai's own code never raises an entry to checked: shown, said as its code's.
        Status::Checked => {
            if let Some(proof) = p.proofs.iter().find(|x| !x.code.is_empty()).filter(|_| evidence::by_code(p)) {
                return (BrainState::Shown, evidence::proof_words(proof));
            }
            let by = p.proofs.first().map_or_else(|| "checked".to_string(), |x| format!("by {}", x.tool));
            (BrainState::Checked, by)
        }
        Status::Stale => (BrainState::Stale, "the deck changed since its check".to_string()),
        Status::Contradicted => {
            let note = if kotlin::is_blank(&p.note) { "a check says otherwise" } else { &p.note };
            (BrainState::Contradicted, note.to_string())
        }
        Status::Quoted => (BrainState::Shown, "someone else's number, quoted".to_string()),
        Status::Estimate => (BrainState::Said, "an estimate, said as one".to_string()),
    }
}

/// `BrainItems.guideId(entry)`: `g:` and a hash of its words with the label taken off, lowercased and its spaces
/// collapsed, so an entry moved between sections keeps its id.
#[must_use]
pub fn guide_id(entry: &str) -> String {
    static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+", false));
    let body = kotlin::lowercase(&session_report::split(entry).1);
    let words: Vec<String> = SPACES.split(&body).into_iter().filter(|w| !w.is_empty()).collect();
    format!("g:{}", base36(fnv(&words.join(" ")).cast_unsigned() >> 1))
}

/// `Long.toString(36)`.
fn base36(mut n: u64) -> String {
    let mut digits = Vec::new();
    loop {
        digits.push(u32::try_from(n % 36).ok().and_then(|d| char::from_digit(d, 36)).unwrap_or('0'));
        n /= 36;
        if n == 0 {
            return digits.iter().rev().collect();
        }
    }
}

/// The `[[Card]]` names in a guide entry's words.
fn cards_in(text: &str) -> Vec<String> {
    static CARDS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)\]\]", false));
    distinct(CARDS.find_all(text).iter().map(|f| kotlin::trim(f.group(1)).to_string()))
}

/// `BrainItems.count(items)`.
#[must_use]
pub fn count(items: &[BrainItem]) -> BrainCounts {
    let mut by_layer: Vec<(&'static str, Vec<(BrainState, i32)>)> = Vec::new();
    for item in items {
        let at = by_layer.iter().position(|(layer, _)| *layer == item.layer).unwrap_or_else(|| {
            by_layer.push((item.layer, Vec::new()));
            by_layer.len() - 1
        });
        let states = &mut by_layer[at].1;
        match states.iter_mut().find(|(s, _)| *s == item.state) {
            Some((_, n)) => *n += 1,
            None => states.push((item.state, 1)),
        }
    }
    BrainCounts { by_layer }
}

/// What a search of the brain asks for beside its words.
#[derive(Debug, Clone, Copy, Default)]
pub struct Of<'a> {
    /// Only this layer.
    pub layer: Option<&'a str>,
    /// Only this state.
    pub state: Option<BrainState>,
    /// Only items that touch this card.
    pub card: Option<&'a str>,
}

/// `BrainItems.search(items, query, layer, state, card)`: best first: every word found counts, a card named counts
/// double, a checked item breaks ties.
#[must_use]
pub fn search(items: &[BrainItem], query: &str, of: Of<'_>) -> Vec<BrainItem> {
    static APART: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\W+", false));
    let query = kotlin::lowercase(query);
    let words: Vec<String> = APART.split(&query).into_iter().filter(|w| w.len() > 1).collect();
    let mut found: Vec<(usize, &BrainItem)> = items
        .iter()
        .filter(|i| of.layer.is_none_or(|l| i.layer == l))
        .filter(|i| of.state.is_none_or(|s| i.state == s))
        .filter(|i| of.card.is_none_or(|c| i.cards.iter().any(|x| kotlin::equals_ignore_case(x, c))))
        .map(|i| {
            let hay = kotlin::lowercase(&format!("{} {}", i.title, i.kind));
            let cards = kotlin::lowercase(&i.cards.join(" "));
            let score =
                |w: &String| usize::from(hay.contains(w.as_str())) + 2 * usize::from(cards.contains(w.as_str()));
            (words.iter().map(score).sum(), i)
        })
        .filter(|(score, _)| words.is_empty() || *score > 0)
        .collect();
    found.sort_by_key(|(score, i)| (std::cmp::Reverse(*score), i.state != BrainState::Checked));
    found.into_iter().map(|(_, i)| i.clone()).collect()
}

/// `BrainItems.here(why)`: a run's words as the brain shows them, said to be this device's.
#[must_use]
pub fn here(why: &str) -> String {
    if kotlin::is_blank(why) { HERE.to_string() } else { format!("{why} ({HERE})") }
}
