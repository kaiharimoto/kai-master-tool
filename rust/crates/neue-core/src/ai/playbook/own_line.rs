//! A line as the app itself writes it, from what the engine is asked to follow and nothing else (IMPROVEMENTS 126, kai's second answer). Rust's own.
//!
//! A run proves a line's needs, its steps' cards and what is done with them, and its board. The rest of an entry is somebody's words: its title, its
//! body, whom it is against, where it is from. So a line that read outside the app goes in with nobody's Keep only where it is this one, field for
//! field; and [`proven`] follows it here again, whatever check came with it.

use crate::ai::distinct;
use crate::ai::playbook::line_check::{self, Reading, Verdict};
use crate::ai::playbook::line_read::{BoardCard, Verb};
use crate::ai::playbook::playbook::{Check, Confidence, Going, Kind, Play, Step};
use crate::ai::playbook::playbook_edits;
use crate::duel::effects::goldfish::deck::GoldfishDeck;
use crate::duel::effects::goldfish::kit::GoldfishKit;

/// A card's passcode by its printed name.
type ByName<'a> = &'a dyn Fn(&str) -> Option<i32>;

/// What is done with a step's card, as the app says it.
fn does(verb: Verb) -> &'static str {
    if verb == Verb::Activate { "Activate" } else { verb.words() }
}

/// The board, as the app says it.
fn stands(board: &[BoardCard], kit: &GoldfishKit) -> String {
    let one = |b: &BoardCard| {
        let many = if b.n == 1 { String::new() } else { format!("{} ", b.n) };
        format!("{many}{} {}", kit.name(b.card), b.place.words())
    };
    board.iter().map(one).collect::<Vec<_>>().join("; ")
}

/// `play` as the app writes it for `deck`: the same needs, steps and board in its own words, its title made of them, and nothing beside. None where the
/// engine would not be asked all of it: a word it cannot read, a step that names no one thing to do, a card the deck does not hold, or no turn.
#[must_use]
pub fn own(play: &Play, deck: &GoldfishDeck, kit: &GoldfishKit, by_name: ByName<'_>) -> Option<Play> {
    let read = |play: &Play| {
        let line = Reading::of("own-line", play, deck, kit, by_name);
        (line.outside().is_none() && line.unread(play).is_empty()).then_some(line.read)
    };
    if play.kind != Kind::Line || play.going == Going::Either {
        return None;
    }
    let line = read(play)?;
    let step = |card: i32, verb: Option<Verb>| {
        Some(Step { card: kit.name(card), action: does(verb?).to_string(), result: String::new() })
    };
    let steps = line.steps.iter().map(|s| step(s.card, s.verb)).collect::<Option<Vec<_>>>()?;
    let needs: Vec<String> = line.needs.iter().map(|c| kit.name(*c)).collect();
    let end_board = stands(&line.board, kit);
    let own = Play {
        going: play.going,
        cards: distinct(needs.iter().chain(steps.iter().map(|s| &s.card)).cloned()),
        steps,
        end_board: end_board.clone(),
        ..Play::new(&play.id, Kind::Line, &format!("{}, going {}: {end_board}", needs.join(" + "), play.going.word()))
    };
    let own = Play { needs, ..own };
    // Read back, it asks the same; and it is as much as any line has to be.
    let again = read(&own)?;
    let same = again.needs == line.needs && again.steps == line.steps && again.board == line.board;
    (same && playbook_edits::refusal(&own, false).is_none()).then_some(own)
}

/// Whether `play` says what `own` does and no more. Its id, its times, its check and how sure it says it is are the app's to write.
#[must_use]
pub fn is_own(play: &Play, own: &Play) -> bool {
    let bare = |p: &Play| Play {
        id: String::new(),
        updated_at: 0,
        check: None,
        confidence: Confidence::Stated,
        cards: Vec::new(),
        ..p.clone()
    };
    bare(play) == bare(own) && play.cards.iter().all(|c| own.cards.contains(c))
}

/// `play` as it goes in with nobody's Keep: the app's own line, followed here and now on the deck as it is (`print`), with the check of that run. None
/// for anything else, whatever check `play` came with, and for a run that used what the line does not say. The effects are those the app trusts anywhere
/// (a warned or broken one is no run), and its check names the ones no test has looked at.
#[must_use]
pub fn proven(
    play: &Play,
    (deck, print, at): (&GoldfishDeck, &str, i64),
    (kit, by_name): (&GoldfishKit, ByName<'_>),
    cancelled: &dyn Fn() -> bool,
) -> Option<Play> {
    let own = own(play, deck, kit, by_name).filter(|own| is_own(play, own))?;
    let run = line_check::run(&own, deck, kit, by_name, 1, line_check::BUDGET, cancelled);
    let Verdict::Verified(v) = run else { return None };
    if v.spare > 0 || !v.extra.is_empty() {
        return None;
    }
    let check: Check = line_check::check(&own, &v, print, at, &|c| kit.name(c));
    Some(Play { check: Some(check), confidence: Confidence::Verified, updated_at: at, ..own })
}
