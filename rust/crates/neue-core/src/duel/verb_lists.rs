//! The lists of verbs that stand beside [`DuelVerb`] and pass a new one by without a word, held to it: every verb is in each of them, or
//! is named here as left out, and why. One was offered by the right-click and the inspector the day it was written, and could neither be
//! typed nor told to Ai; and one that must know what a card is could have been let act on a card nobody was shown.

use std::collections::BTreeSet;

use super::ai::duel_moves;
use super::selection;
use super::text::{command, reader};
use super::verbs::DuelVerb;

/// A verb left out of a list, and why.
type Left = (DuelVerb, &'static str);

/// Every verb is in `list` or in `left`, and in one of them alone.
fn held(name: &str, list: &[DuelVerb], left: &[Left]) {
    let names = |verbs: &mut dyn Iterator<Item = DuelVerb>| verbs.map(DuelVerb::serial_name).collect::<BTreeSet<_>>();
    let (within, without) = (names(&mut list.iter().copied()), names(&mut left.iter().map(|l| l.0)));
    let both: Vec<_> = within.intersection(&without).collect();
    assert!(both.is_empty(), "{name} has {both:?}, which this test says it leaves out: take the reason away");
    let all = names(&mut DuelVerb::ENTRIES.iter().copied());
    let forgotten: Vec<_> = all.iter().filter(|v| !within.contains(*v) && !without.contains(*v)).collect();
    assert!(forgotten.is_empty(), "{name} has no word of {forgotten:?}: put it there, or here with why it is left out");
    assert!(left.iter().all(|(_, why)| !why.is_empty()), "{name}: every one left out says why");
}

/// What cannot be typed by a word of its own.
#[test]
fn every_verb_has_a_word_on_the_line() {
    let words: Vec<DuelVerb> = command::verb_words().into_iter().map(|(_, verb)| verb).collect();
    held(
        "VERBS in text/command.rs, with the letters",
        &words,
        &[(DuelVerb::Attack, "`attack` is a head of its own: it has a target, or none")],
    );
}

/// A card the eyes cannot see. A verb that needs to know what the card is may never stand there: that it is done, or is refused, tells.
#[test]
fn every_verb_is_for_an_unseen_card_or_is_kept_from_one() {
    const KNOWS: &str = "by what the card is: its zone, its position, or whether it can be done at all";
    let kept = [
        (DuelVerb::Default, "what a right-click does is chosen by the card's kind"),
        (DuelVerb::Activate, KNOWS),
        (DuelVerb::Summon, KNOWS),
        (DuelVerb::Special, KNOWS),
        (DuelVerb::Set, KNOWS),
        (DuelVerb::Position, KNOWS),
        (DuelVerb::Place, KNOWS),
        (DuelVerb::Extra, "only a card of the Extra Deck goes there"),
        (DuelVerb::Shortcut, "its written effect is its own"),
    ];
    let line = [&kept[..], &[(DuelVerb::Detach, "typed by the monster it is under, which is seen")]].concat();
    held("BLIND in text/reader.rs", &reader::BLIND, &line);
    let menu = [
        &kept[..],
        &[
            (DuelVerb::Attack, "an attack is declared by the monster that attacks"),
            (DuelVerb::Move, "typed, or the card dragged: no menu has it for a card nobody was shown"),
            (DuelVerb::Reveal, "typed: no menu has it for a card nobody was shown"),
            (DuelVerb::CounterDown, "typed: no menu has it for a card nobody was shown"),
        ],
    ]
    .concat();
    held("blind_verbs in selection.rs", &selection::every_blind_verb(), &menu);
}

/// Several cards at once: on the line, and by a menu over what is chosen.
#[test]
fn every_verb_is_for_several_cards_or_for_one() {
    let one = [
        (DuelVerb::Default, "each card's own is another"),
        (DuelVerb::Place, "each into a zone that is named"),
        (DuelVerb::Move, "each into a zone that is named"),
        (DuelVerb::Attack, "one attack at a time"),
        (DuelVerb::CounterDown, "each has as many as it has"),
        (DuelVerb::Shortcut, "one effect at a time"),
    ];
    let typed = [
        &one[..],
        &[
            (DuelVerb::Activate, "a link each: joined by `;`"),
            (DuelVerb::Summon, "each into a zone: joined by `;`"),
            (DuelVerb::Special, "each into a zone: joined by `;`"),
            (DuelVerb::Set, "each into a zone: joined by `;`"),
            (DuelVerb::Position, "each to a position that may be named"),
            (DuelVerb::Detach, "named by the monster they are under"),
            (DuelVerb::CounterUp, "how many is said of one"),
        ],
    ]
    .concat();
    held("SEVERAL in text/reader.rs", &reader::SEVERAL, &typed);
    let chosen = [&one[..], &[(DuelVerb::Summon, "one Normal Summon a turn")]].concat();
    held("MANY in selection.rs", selection::MANY, &chosen);
}

/// What Ai is told it may do. Of one card it is told all that the card offers; these are the lists for the whole table.
#[test]
fn every_verb_is_told_to_ai_or_is_left_to_the_card_itself() {
    const ASKED: &str = "told where one card is asked about, and it offers it";
    const TYPED: &str = "it needs another card, or a zone: `duel_act` takes it, and no list tells of it";
    let left = [
        (DuelVerb::Default, "always another of these"),
        (DuelVerb::Attack, "told under Attacks, with each target"),
        (DuelVerb::Shortcut, "told an effect at a time"),
        (DuelVerb::BanishDown, ASKED),
        (DuelVerb::DeckTop, ASKED),
        (DuelVerb::DeckBottom, ASKED),
        (DuelVerb::DeckShuffle, ASKED),
        (DuelVerb::Extra, ASKED),
        (DuelVerb::Attach, TYPED),
        (DuelVerb::Detach, TYPED),
        (DuelVerb::CounterUp, ASKED),
        (DuelVerb::CounterDown, ASKED),
        (DuelVerb::Place, ASKED),
        (DuelVerb::Move, TYPED),
    ];
    held("the lists of ai/duel_moves.rs", &duel_moves::LISTS.concat(), &left);
    // One that is told where a card is asked about has a word it is told by.
    let spoken: Vec<DuelVerb> = DuelVerb::ENTRIES.iter().copied().filter(|v| duel_moves::word(*v).is_some()).collect();
    let mute: Vec<Left> = left.iter().copied().filter(|(v, why)| *why != ASKED && *v != DuelVerb::Shortcut).collect();
    held("word() in ai/duel_moves.rs", &spoken, &mute);
}
