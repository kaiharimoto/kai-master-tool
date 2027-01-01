//! What of a write that read from outside the app goes in with nobody's Keep: kai's word of 28 December 2026, *when the claim check proves it, with
//! undo; the rest is a question*. Rust's own (IMPROVEMENTS 126). `neue-pages/src/tray/writes.rs` puts it in.
//!
//! `operator_keep` finds an entry verified when its number is, and Claude has read the rest of it. Here nobody has. So **the app writes the entry
//! itself**, from what was asked and what it works out now, and Ai's goes in where it is that one letter for letter. There is no list of words that
//! are allowed: words that are each allowed can still say something false together.
//!
//! Nothing is taken from a file on its word. The evidence ledger comes by sync, so it only says what was asked; the answer is worked out here again.

use crate::ai::crew::crew_review::{self, CrewWrite, EntryChange, KEPT, UNDONE};
use crate::ai::distinct;
use crate::ai::evidence::ledger::Proof;
use crate::ai::questions::tray::{self, Question, Tray};
use crate::ai::tool_spec;
use crate::json::{self, Element, Object};

/// How many entries go in by themselves for one deck in one run: true lines without end crowd out what matters.
pub const MOST: usize = 20;
/// The most cards one sentence counts.
const CARDS: usize = 12;
/// The tool whose sentences the app can write.
const ODDS: &str = "hand_odds";
/// What of its questions the app has a sentence for; one that asks anything else has none.
const ASKED: [&str; 4] = ["cards", "at_least", "turn", "deck_id"];

/// The chances going first and second of at least so many of some cards.
pub type Odds<'a> = dyn Fn(&[String], i32) -> Option<(f64, f64)> + 'a;

/// What is worked out where the write goes in, on the deck **the write is for**, as it is now: whoever makes it passes over the deck that a proof was
/// asked of, which may be another.
pub struct Here<'a> {
    /// The chances going first and second of at least so many of these cards, by their printed names, in the opening hand.
    pub odds: &'a Odds<'a>,
    /// A card's text by its exact printed name.
    pub text: &'a dyn Fn(&str) -> Option<String>,
    /// Whether the Main Deck holds a card, by its printed name. The odds of one it does not hold are true, and worth nothing.
    pub held: &'a dyn Fn(&str) -> bool,
    /// The entries the person has said no to in this place, as they were written then.
    pub refused: &'a [String],
    /// The entries that stood there before the write.
    pub stood: &'a [String],
}

impl std::fmt::Debug for Here<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Here")
    }
}

/// What an entry is about, by which a no to one is a no to another.
#[derive(PartialEq, Eq)]
enum About {
    /// Odds: what was asked and never what came out, which a change to the deck makes another number.
    Odds(String, Vec<String>),
    /// A card's text: the card, and the words.
    Quote(String, String),
    /// Anything else, by its words.
    Words(Vec<String>),
}

fn about(entry: &str) -> About {
    let asked = entry.strip_suffix("% of the time.").and_then(|e| e.rsplit_once("\u{201d}, "));
    if let Some((asked, number)) = asked
        && number.chars().all(|c| c.is_ascii_digit() || c == '.')
        && let Some((says, cards)) = asked.split_once(" of \u{201c}")
        && says.starts_with(OPENING)
    {
        let mut cards: Vec<String> = cards.split("\u{201d}, \u{201c}").map(str::to_string).collect();
        cards.sort_unstable();
        return About::Odds(says.to_string(), cards);
    }
    quoted(entry).map_or_else(
        || About::Words(tray::words(entry)),
        |(name, words)| About::Quote(name.to_string(), words.to_string()),
    )
}

/// Whether a no to `one` holds for `other`: the same question, however its cards are ordered and whatever came out; a quote of the same card that holds
/// the other or is held by it; or the same words.
fn same_matter(one: &str, other: &str) -> bool {
    match (about(one), about(other)) {
        (About::Quote(a, one), About::Quote(b, other)) => a == b && (one.contains(&other) || other.contains(&one)),
        (one, other) => one == other,
    }
}

/// How the app's sentence of odds begins.
const OPENING: &str = "Opening hand, going ";

/// The sentences the app would write from a question to `hand_odds`, its numbers worked out now: one for each turn it asked about. None where it
/// asked for more than the sentence would say.
#[must_use]
pub fn odds_sentences(input: &Object, here: &Here<'_>) -> Vec<String> {
    let known = input.keys().all(|key| ASKED.contains(&key));
    let cards = tool_spec::strings(input, "cards");
    let at_least = tool_spec::int(input, "at_least").unwrap_or(1);
    let whole = !cards.is_empty()
        && cards.len() <= CARDS
        && distinct(cards.iter().cloned()).len() == cards.len()
        && (1..=5).contains(&at_least)
        && cards.iter().all(|name| (here.text)(name).is_some() && (here.held)(name));
    if !known || !whole {
        return Vec::new();
    }
    let Some((first, second)) = (here.odds)(&cards, at_least) else { return Vec::new() };
    let of = cards.iter().map(|name| format!("\u{201c}{name}\u{201d}")).collect::<Vec<_>>().join(", ");
    let says = |turn: &str, odds: f64| {
        format!("{OPENING}{turn}: at least {at_least} of {of}, {:.1}% of the time.", odds * 100.0)
    };
    let turn = tool_spec::string(input, "turn").unwrap_or("both");
    let first = (turn != "second").then(|| says("first", first));
    first.into_iter().chain((turn != "first").then(|| says("second", second))).collect()
}

/// A card's name and what is quoted of it, where an entry is no more than that.
fn quoted(entry: &str) -> Option<(&str, &str)> {
    let (name, quoted) = entry.split_once(": \u{201c}")?;
    Some((name, quoted.strip_suffix('\u{201d}').filter(|q| !q.is_empty())?))
}

/// Whether `entry` is a card's exact printed name and whole sentences of its text, as they are printed.
fn quotes(entry: &str, here: &Here<'_>) -> bool {
    let Some((name, quoted)) = quoted(entry) else { return false };
    let Some(text) = (here.text)(name) else { return false };
    let begins = |at: usize| at == 0 || text[..at].ends_with(['\n', '\r']) || text[..at].ends_with(". ");
    let ends = |at: usize| {
        let after = &text[at..];
        after.is_empty() || after.starts_with(['\n', '\r']) || text[..at].ends_with('.') && after.starts_with(' ')
    };
    text.match_indices(quoted).any(|(at, _)| begins(at) && ends(at + quoted.len()))
}

/// Whether `entry` is the app's sentence of what `proof` was asked.
#[must_use]
pub fn stands_on(entry: &str, proof: &Proof, here: &Here<'_>) -> bool {
    if proof.tool != ODDS || !proof.code.is_empty() {
        return false;
    }
    let Ok(Element::Object(input)) = json::parse_strict(&proof.input) else { return false };
    odds_sentences(&input, here).iter().any(|own| own == entry)
}

/// Whether `entry` is one the app would have written, by what was asked for it (`proofs`).
fn guide_entry(entry: &str, proofs: &[Proof], here: &Here<'_>) -> bool {
    quotes(entry, here) || proofs.iter().any(|p| stands_on(entry, p, here))
}

/// What of a write goes in by itself, and what is the person's to say.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parted {
    /// Proven whole.
    pub proven: Vec<String>,
    /// The rest of it: one question.
    pub rest: Vec<String>,
    /// How many of the rest were proven too, and wait for want of room alone.
    pub over: usize,
}

/// `w`'s entries judged one by one, so that none waits for another. `proofs` says what was asked for an entry; `room` is how many more may go in by
/// themselves in this run; `unknown` whether this desk does not know all that the write's conversation read.
///
/// A write that takes anything out, or that is to anything but a guide, is the person's whole.
#[must_use]
pub fn guide(
    w: &CrewWrite,
    proofs: &dyn Fn(&str) -> Vec<Proof>,
    (room, unknown): (usize, bool),
    here: &Here<'_>,
) -> Parted {
    let guide = w.kind == crew_review::MEMORY && w.resource.starts_with("guide:");
    let whole = !guide || unknown || !w.removed.is_empty() || !w.pending();
    let mut out = Parted::default();
    // Each once; and of what stands there already there is nothing to say.
    for entry in distinct(w.added.iter().cloned()).iter().filter(|entry| !here.stood.contains(entry)) {
        let refused = here.refused.iter().any(|no| same_matter(no, entry));
        let proven = !whole && !refused && guide_entry(entry, &proofs(entry), here);
        if proven && out.proven.len() < room.min(MOST) {
            out.proven.push(entry.clone());
        } else {
            out.over += usize::from(proven);
            out.rest.push(entry.clone());
        }
    }
    out
}

/// Why a write that read outside the app is kept with nobody's Keep: the app proved it. It begins with this and no other
/// kept one does, and it can be taken back as one that waits can.
pub const PROVED: &str = "The app proved it: ";

/// Whether the app kept `w` by itself.
#[must_use]
pub fn proved(w: &CrewWrite) -> bool {
    w.state == KEPT && w.why.starts_with(PROVED)
}

/// Why a write that the app had kept by itself is out again: the person took it back.
pub const TAKEN: &str = "The app had proved it, and it was taken back.";

/// Whether the app kept `w` by itself and the person took it back. Nothing more of its run and deck goes in by itself then: they have said what they
/// think of that.
#[must_use]
pub fn taken_back(w: &CrewWrite) -> bool {
    w.state == UNDONE && w.why == TAKEN
}

/// Whether the person can still take `w` back: it waits, or the app kept it by itself.
#[must_use]
pub fn undoable(w: &CrewWrite) -> bool {
    w.pending() || proved(w)
}

/// The kind of change the tray's question about a write makes.
pub const KIND: &str = tray::WROTE;

/// Which write that question is about: the one numbered `n` of `conversation`.
#[must_use]
pub fn asked_of(conversation: &str, n: i32) -> String {
    format!("{conversation}/{n}")
}

/// The person's no to the write numbered `n` of `conversation`, where `tray` holds one. It stands until they take it back, also while it could not be
/// carried out, and the write still waits or is asked about again.
#[must_use]
pub fn no_to<'a>(tray: &'a Tray, conversation: &str, n: i32) -> Option<&'a Question> {
    let of = asked_of(conversation, n);
    noes(tray).find(|q| q.does.as_ref().is_some_and(|deed| deed.of == of))
}

/// The person's no to what `w` adds, in the same place, said of another write.
#[must_use]
pub fn no_to_the_same<'a>(tray: &'a Tray, w: &CrewWrite) -> Option<&'a Question> {
    let same = |q: &&Question| {
        let change = q.does.as_ref().and_then(|deed| json::parse_strict(&deed.data).ok());
        let Some(Element::Object(change)) = change else { return false };
        let refused = tool_spec::strings(&change, "added");
        tool_spec::string(&change, "resource") == Some(w.resource.as_str())
            && refused.iter().any(|no| w.added.iter().any(|entry| same_matter(no, entry)))
    };
    noes(tray).find(same)
}

/// The questions about a write that the person said no to.
fn noes(tray: &Tray) -> impl Iterator<Item = &Question> {
    let of = |q: &&Question| q.does.as_ref().is_some_and(|deed| deed.kind == KIND) && tray.refused(q);
    tray.all().filter(of)
}

/// Of the write `n`, what is `proven` (its entries, or a playbook's by their ids) kept by the app as a write of its own, with `why`; the rest waits on
/// under its number, and with nothing left of it the whole is kept. The same list where nothing of it is, or it does not wait.
#[must_use]
pub fn part(all: &[CrewWrite], n: i32, proven: &[String], why: &str) -> Vec<CrewWrite> {
    let mut out = all.to_vec();
    let next = all.iter().map(|w| w.n).max().unwrap_or(0).saturating_add(1);
    let Some(w) = out.iter_mut().find(|w| w.n == n && w.pending()) else { return out };
    let (added, left): (Vec<String>, Vec<String>) = w.added.iter().cloned().partition(|e| proven.contains(e));
    let (entries, rest): (Vec<EntryChange>, Vec<EntryChange>) =
        w.entries.iter().cloned().partition(|e| proven.contains(&e.id));
    if added.is_empty() && entries.is_empty() {
        return out;
    }
    let whole = left.is_empty() && rest.is_empty() && w.removed.is_empty();
    let kept = CrewWrite {
        n: if whole { n } else { next },
        added,
        entries,
        removed: Vec::new(),
        state: KEPT.to_string(),
        why: format!("{PROVED}{why}"),
        ..w.clone()
    };
    if whole {
        *w = kept;
    } else {
        (w.added, w.entries) = (left, rest);
        out.push(kept);
    }
    out
}
