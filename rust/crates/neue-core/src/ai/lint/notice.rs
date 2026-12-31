//! Mistakes the app notices by itself, each made into the narrowest rule there is of it, and none where there is no narrow one. And
//! the tool by which Ai fills in the form for one the person told it of.
//!
//! Neither decides anything: both kinds of rule only watch until the person says yes ([`super::standing`]). What a check refused as it
//! was written made no mistake, so only what stood is read here, and never what the sealed exam found: that would be studied for.

use crate::ai::check::fact_check::{self, Verdict};
use crate::ai::evidence::numbers;
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::tool_spec::{ToolGroup, ToolSpec, schema};
use crate::ai::{distinct, take};
use crate::kotlin;
use crate::search::card_index::CardIndex;

use super::claim;
use super::forms::{self, CARDS, ENGINE};
use super::rule::{self, FORMS, Mistake, PROOF, Reminder, Rules, Says, UNTRUE};

/// The tool by which Ai drafts a rule.
pub const DRAFT: &str = "rule_draft";
/// What it calls a mistake that fits no form.
pub const REMINDER: &str = "reminder";
/// What it calls a siding plan it saved.
pub const SIDING: &str = "siding";
/// The most rules of a deck that wait for the person's first look, whoever drafted them: more would bury each other.
pub const WAITING: usize = 20;
/// The most reminders of Ai's own that stand together, since every one is told to whoever writes.
pub const REMINDERS: usize = 10;
/// The longest one.
pub const LONGEST: usize = 200;
/// How long an entry has to have stood: one that is written, checked and mended in one sitting got past nobody.
const STOOD: i64 = 24 * 60 * 60 * 1000;

/// How many rules of `rules` have not had the person's first look.
#[must_use]
pub fn waiting(rules: &Rules) -> usize {
    rules.rules.iter().filter(|(_, r)| rule::first_look(r) && r.hand.is_empty()).count()
}

/// Whether one more reminder of Ai's own is too many.
#[must_use]
pub fn reminded(rules: &Rules) -> bool {
    let own = |r: &Reminder| !r.person && r.gone == 0;
    rules.reminders.iter().filter(|(_, r)| own(r)).count() >= REMINDERS
}

/// The engine searched every way of a line of the playbook that had stood, and none made step `at`, the steps' count being its board:
/// what is said of exactly its cards together needs a run from now on. `found` is what the run said.
#[must_use]
pub fn of_run(p: &Play, at: i32, found: &str, now: i64, index: &CardIndex) -> Option<(Says, Mistake)> {
    // Short of the first step it is the hand that cannot be dealt, which says something of the deck and nothing of the line.
    if p.kind != Kind::Line || at < 0 || now.saturating_sub(p.updated_at) < STOOD {
        return None;
    }
    let names = p.all_cards().iter().map(|c| index.by_name(c).map(|c| c.name.clone())).collect::<Option<Vec<_>>>()?;
    let cards = distinct(names);
    // Of one card alone it would be a rule on everything ever said of it.
    if !(2..=CARDS).contains(&cards.len()) {
        return None;
    }
    let says = Says { form: PROOF.into(), cards, proof: ENGINE.into(), ..Says::default() };
    let claim = claim::of_run(p, false, false);
    let why = take(kotlin::trim(found), 400);
    Some((says, Mistake { claim, place: format!("playbook:{}", p.id), why, when: now }))
}

/// The check of an answer found a claim of it wrong, with the card's own text before it: what it said of that one card is not true.
/// Only of a claim that begins with the card and says one thing; a number is never a rule.
#[must_use]
pub fn of_fact(c: &fact_check::Claim, now: i64, index: &CardIndex) -> Option<(Says, Mistake)> {
    let wrong = c.verdict == Verdict::Wrong && c.checked && !c.opinion();
    if !wrong || [&c.correction, &c.source].iter().any(|w| kotlin::is_blank(w)) {
        return None;
    }
    let claim = c.claim.replace("[[", "").replace("]]", "");
    let claim = kotlin::trim(&claim);
    let named = forms::named(claim, index);
    let [card] = named.as_slice() else { return None };
    let words = kotlin::trim(claim.strip_prefix(card.as_str())?);
    let words = kotlin::trim(words.trim_end_matches(['.', '!']));
    if words.contains(['.', ';', '!', '?', '\n']) || !numbers::claimed(words).is_empty() || !forms::is_phrase(words) {
        return None;
    }
    let says = Says { form: UNTRUE.into(), cards: named.clone(), words: words.into(), ..Says::default() };
    let wrong = claim::of_words(vec![claim.into()], named);
    let why = take(kotlin::trim(&format!("{} ({})", kotlin::trim(&c.correction), kotlin::trim(&c.source))), 400);
    Some((says, Mistake { claim: wrong, place: "chat".into(), why, when: now }))
}

/// The tool.
#[must_use]
pub fn tool() -> ToolSpec {
    let kinds: Vec<&str> = FORMS.iter().copied().chain([REMINDER]).collect();
    let mut spec = ToolSpec::new(
        DRAFT,
        &[
            "Drafts a rule from a mistake of yours on the deck in view, so that code refuses the same mistake next time. Use it ",
            "when the person tells you something you wrote or said is wrong and it could happen again. The draft only watches: ",
            "it refuses nothing until the person says yes to it in your brain, under Rules, so tell them it is there. You cannot ",
            "turn a rule on, off or away. Make it as narrow as the mistake: one card and one matchup where that is what was ",
            "wrong. Forms: never_move (cards never sided out or in), not_true (a phrase that is false of one card), needs_proof ",
            "(claims about these cards need a ruling or an engine run), not_source (no good enough source), never_words (a ",
            "phrase never written); a mistake that fits none is a reminder, which refuses nothing.",
        ]
        .concat(),
        schema(|b| {
            b.enumeration("form", "What kind of rule", &kinds, true);
            b.string(
                "mistake",
                "What was wrong, as it stands: a playbook entry's id (line-3), \"siding\" for a plan you saved (give against and going), or your own words copied from this conversation letter for letter. For a reminder, what to keep in mind, in one sentence",
                true,
            );
            b.string("said", "What the person said of it, copied from their message letter for letter", false);
            b.strings("cards", "not_true: the one card; needs_proof: the cards the claim is about (printed names)", false, None);
            b.strings("out", "never_move: the cards that never go out", false, None);
            b.strings("in", "never_move: the cards that never come in", false, None);
            b.string("words", "not_true, never_words, not_source: the wrong part alone, as it was written", false);
            b.string("quote", "not_true: what the card's text says instead, letter for letter", false);
            b.enumeration("proof", "needs_proof: which proof (default either)", &["ruling", "engine", "either"], false);
            b.boolean("theirs", "not_source: only for what an opponent plays", false);
            b.string("against", "Only against this deck (its id or name)", false);
            b.enumeration("going", "Only on this turn (default both)", &["first", "second"], false);
            b.string("sort", "reminder: what sort of mistake, in a word or two", false);
        }),
        ToolGroup::Memory,
    );
    spec.phase = 3;
    spec
}
