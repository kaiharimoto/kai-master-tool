//! A line as the app itself writes it, from what the engine is asked to follow and nothing else (IMPROVEMENTS 126, kai's second answer). Rust's own.
//!
//! A run proves a line's needs, its steps' cards and what is done with them, and its board. The rest of an entry is somebody's words: its title, its
//! body, whom it is against, where it is from. So a line that read outside the app goes in with nobody's Keep only where it is this one, field for
//! field; and [`judge`] follows it here again, whatever check came with it.

use crate::ai::distinct;
use crate::ai::playbook::line_check::{self, Reading, Verdict, Verified};
use crate::ai::playbook::line_read::{BoardCard, Verb};
use crate::ai::playbook::playbook::{Confidence, Going, Kind, Play, Step, line_print};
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

/// What is to be done with a line that read outside the app.
#[derive(Debug, Clone, PartialEq)]
pub enum Judged {
    /// It goes in with nobody's Keep, as the app wrote and followed it, with the check of that run.
    Proven(Box<Play>),
    /// It is the person's to say, with what the app knows of it, in words.
    Asks(String),
    /// The same line stands there already: there is nothing to do.
    Stands,
}

/// Whether two lines are one: the same needs, steps, board and turn, whatever they are called and under whatever id.
#[must_use]
pub(crate) fn same_line(a: &Play, b: &Play) -> bool {
    line_print(a) == line_print(b)
}

/// Where a line is judged: its deck as it is now with its print, what the app trusts, and what is known of the place.
pub struct Here<'a> {
    /// The deck the entry is for.
    pub deck: &'a GoldfishDeck,
    /// Its print now.
    pub print: &'a str,
    /// The effects.
    pub kit: &'a GoldfishKit,
    /// A card's passcode by its printed name.
    pub by_name: &'a dyn Fn(&str) -> Option<i32>,
    /// The lines the person has said no to, as they were written.
    pub refused: &'a [Play],
    /// The entries that stood there before the write.
    pub stood: &'a [Play],
    /// When.
    pub at: i64,
}

impl std::fmt::Debug for Here<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Here")
    }
}

/// `play` judged by the app alone: it goes in with nobody's Keep only as the app writes it, followed here and now, whatever check it came with. **An
/// effect no test has looked at makes it a question**: Ai wrote that reading of the card, and the run proves no more than that the line follows from it.
#[must_use]
pub fn judge(play: &Play, here: &Here<'_>, cancelled: &dyn Fn() -> bool) -> Judged {
    let written = |p: &Play| own(p, here.deck, here.kit, here.by_name);
    let own = written(play);
    // As the app writes both, where it can: a no to somebody's words for a line is a no to the line.
    let refused =
        |no: &Play| same_line(no, play) || own.as_ref().zip(written(no)).is_some_and(|(own, no)| same_line(&no, own));
    if here.refused.iter().any(refused) {
        return Judged::Asks("You have said no to this line before.".to_string());
    }
    if here.stood.iter().any(|p| own.as_ref().is_some_and(|own| is_own(p, own) && is_own(play, own))) {
        return Judged::Stands;
    }
    if here.stood.iter().any(|p| p.id == play.id) {
        return Judged::Asks("It would change an entry that stands.".to_string());
    }
    let Some(own) = own.filter(|own| is_own(play, own)) else {
        return Judged::Asks("It says more than the engine can follow.".to_string());
    };
    match line_check::run(&own, here.deck, here.kit, here.by_name, 1, line_check::BUDGET, cancelled) {
        Verdict::Verified(run) => by_run(own, &run, here),
        // Cut short, it is proven neither way.
        Verdict::Undecided { .. } => Judged::Asks("The engine did not come to the end of it.".to_string()),
        Verdict::Warned { cards } => Judged::Asks(format!(
            "The engine follows it only by effects that are written with a warning: {}.",
            names(&cards, here.kit)
        )),
        _ => Judged::Asks("The engine does not follow it to its board.".to_string()),
    }
}

/// `own` by the run that followed it.
#[must_use]
pub fn by_run(own: Play, run: &Verified, here: &Here<'_>) -> Judged {
    let follows = "The engine follows it to its board";
    if !run.untested.is_empty() {
        let of = names(&run.untested, here.kit);
        return Judged::Asks(format!("{follows}. It goes by the effects of {of}, which no test has looked at."));
    }
    if !run.extra.is_empty() {
        return Judged::Asks(format!("{follows}, by {} too, which it does not name.", names(&run.extra, here.kit)));
    }
    if run.spare > 0 {
        return Judged::Asks(format!("{follows}, and spends a card of the hand that it does not name."));
    }
    let check = line_check::check(&own, run, here.print, here.at, &|c| here.kit.name(c));
    let own = Play { check: Some(check), confidence: Confidence::Verified, updated_at: here.at, ..own };
    Judged::Proven(Box::new(own))
}

fn names(cards: &[i32], kit: &GoldfishKit) -> String {
    cards.iter().map(|c| kit.name(*c)).collect::<Vec<_>>().join(", ")
}
