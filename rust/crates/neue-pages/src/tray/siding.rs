//! **Ai asks before it changes a siding plan that stands** (IMPROVEMENTS 132, kai's third answer): the question held in its place, and what
//! the person's yes does, by the way a plan is saved. `docs/improve/asking-before-a-siding-plan.md`.

use neue_core::ai::lint::claim;
use neue_core::ai::questions::asking::{Ask, Held};
use neue_core::ai::questions::siding::{self, KIND, Planned};
use neue_core::ai::questions::telling;
use neue_core::ai::questions::tray::{Asker, Deed, Question};
use neue_core::ai::siding_judge;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::model::card_identity;
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{DeckSiding, Matchup, SidePlan, Turn};
use neue_store::decks::StoredDeck;

use super::deeds::Kind;
use crate::ai::again::Again;
use crate::library::now;
use crate::lint;
use crate::shell::App;
use crate::tools;
use crate::webs::{self, Webs};

/// What a yes to it does.
pub(super) const ROW: Kind = Kind { name: KIND, says, does, undoes, refuses: None, elsewhere: |_, _| None, lasting: false };

/// A change Ai wants of a plan that stands.
pub(crate) struct Wanted<'a> {
    /// The deck.
    pub deck: &'a str,
    /// Its print now.
    pub print: String,
    /// The matchup the plan stands in.
    pub matchup: &'a Matchup,
    /// Its turn.
    pub turn: Turn,
    /// The plan in its place.
    pub next: &'a SidePlan,
    /// Who asks, and what they read outside the app.
    pub by: Asker,
    pub outside: Vec<String>,
}

/// `wanted` held for the person, and nothing of the plan changed: what Ai is told, or why it is not held.
///
/// # Errors
///
/// They said no to it, there is no room, or the tray does not read: in words.
pub(crate) fn asks(app: &mut App, wanted: &Wanted<'_>) -> Result<String, String> {
    let Wanted { deck, matchup, turn, next, .. } = wanted;
    let of = lint::plan_at(&matchup.id, *turn);
    let was = matchup.plan(*turn);
    // What is asked over a plan that is gone would only take up room.
    settle(app, deck, &of, was, None)?;
    let tray = super::of(app, deck)?;
    let cards = app.builder.cards.clone();
    let canonical = |id: CardId| card_identity::canonical(id, |id| cards.by_id(id));
    if let Some(no) = siding::no_to(&tray, &of, &siding::wants(next, was, &canonical)) {
        return Err(format!(
            "Not changed, and not asked: {}. The plan that stands stays: go by it.",
            telling::line(&tray, no)
        ));
    }
    let ais = lint::of(app, deck)?.is_ais(&of, &lint::moves_of(&cards, *turn, was));
    let write = |plan: &SidePlan, ais: bool| siding::encode(&Planned::of(plan, ais)).map_err(|why| why.what);
    let (data, stood) = (write(next, true)?, write(was, ais)?);
    let key = siding::key(&tray, &of, (was, next, &wanted.print), &canonical);
    // A matchup may have been named by Ai, and stands in the question's own sentence.
    let across = one_line::quoted(&matchup.name, kotlin::length(&matchup.name));
    let against = format!("{across}, {}", turn.words());
    let why = Some(next.note.clone()).filter(|w| !kotlin::is_blank(w)).unwrap_or_else(|| "It gave no reason.".into());
    let ask = Ask {
        claim: format!("Change the siding plan against {against}?"),
        why,
        pro: Vec::new(),
        con: Vec::new(),
        changes: format!(
            "The plan against {against}. The one that stands is kept, and comes back when you take your yes back."
        ),
        does: Some(Deed { kind: KIND.into(), of: of.clone(), data, key, was: stood, deck: wanted.print.clone() }),
        by: wanted.by.clone(),
        outside: wanted.outside.clone(),
        unlike: String::new(),
    };
    let (was, held) = super::hold(app, deck, &ask)?;
    let words = telling::held(&was, &held);
    match held {
        Held::New(_, id) | Held::Waits(_, id, _) => {
            let tray = super::of(app, deck)?;
            super::keep(app, deck, &tray, &siding::thought_again(&tray, &of, (&id, &wanted.by), now()))?;
            Ok(format!(
                "Nothing is changed yet: a plan against {against} stands already, so the person is asked and shown both. {words}"
            ))
        }
        Held::Answered(..) | Held::Alike(_) | Held::Refused(_) => Err(words),
    }
}

/// The plan of `of` is `stands` now: what was asked over another is dropped.
fn settle(app: &mut App, deck: &str, of: &str, stands: &SidePlan, but: Option<&str>) -> Result<(), String> {
    let tray = super::of(app, deck)?;
    let stored = tools::stored(app, deck)?.ok_or("That deck is not in the library any more.")?;
    let print = tools::print(&app.builder.cards, webs::deck_of(app, &stored));
    super::keep(app, deck, &tray, &siding::moved(&tray, of, (stands, &print), but, now()))
}

/// The person sided `matchup` on `turn` themselves, and `stands` is what they made of it.
pub(crate) fn by_hand(app: &mut App, deck: &str, (matchup, turn): (&str, Turn), stands: &SidePlan) {
    // A tray that does not read holds nothing back: a yes looks at the plan again.
    let _ = settle(app, deck, &lint::plan_at(matchup, turn), stands, None);
}

/// The first question that waits on the plan of `matchup` for `turn`.
pub(crate) fn waits(app: &App, deck: &str, matchup: &str, turn: Turn) -> Option<String> {
    let place = lint::plan_at(matchup, turn);
    let here = |q: &&Question| q.does.as_ref().is_some_and(|d| d.kind == KIND && d.of == place);
    let trays = app.held::<super::Trays>().map_or(&[][..], |trays| &trays.all);
    trays.iter().filter(|of| of.deck == deck).find_map(|of| of.tray.open().into_iter().find(here)).map(|q| q.id.clone())
}

/// *Never again* on the plan a question wanted.
pub(super) fn again(app: &App, deck: &str, q: &Question) -> Option<Again> {
    let read = Read::of(q)?;
    let stored = tools::stored(app, deck).ok()??;
    let siding = webs::siding_of(app, &stored);
    let m = siding.by_id(Some(&read.matchup))?;
    let across = (m.deck_id.as_deref().unwrap_or_default(), m.name.as_str());
    let plan = read.next.plan();
    let claim = claim::of_plan(across, lint::moves_of(&app.builder.cards, read.turn, &plan), &plan.note);
    Some(Again::new(app, deck, claim, "siding"))
}

/// A question's change, read.
struct Read {
    matchup: String,
    turn: Turn,
    was: Planned,
    next: Planned,
}

impl Read {
    fn of(q: &Question) -> Option<Self> {
        let deed = q.does.as_ref()?;
        let (matchup, turn) = deed.of.rsplit_once(':')?;
        let turn = [Turn::First, Turn::Second].into_iter().find(|t| claim::turn(Some(*t)) == turn)?;
        Some(Self { matchup: matchup.into(), turn, was: siding::read(&deed.was)?, next: siding::read(&deed.data)? })
    }
}

/// A plan in words: each card with its copies, and why. This is the app's own reading of the change, so a reason is one line inside
/// quotation marks: whoever wrote it cannot go on in the app's voice.
fn words(cards: &CardIndex, plan: &SidePlan) -> String {
    let why = Some(kotlin::trim(&plan.note))
        .filter(|w| !w.is_empty())
        .map(|w| format!(", because {}", one_line::quoted(w, kotlin::length(w))))
        .unwrap_or_default();
    format!("out {}; in {}{why}", tools::card_names(cards, &plan.out), tools::card_names(cards, &plan.into))
}

fn says(app: &App, q: &Question) -> String {
    let Some(read) = Read::of(q) else { return super::deeds::UNKNOWN.to_string() };
    let cards = &app.builder.cards;
    let (was, next) = (words(cards, &read.was.plan()), words(cards, &read.next.plan()));
    format!("The plan now: {was}.\nThe plan {} wants: {next}.", app.assistant())
}

const MOVED: &str = "The plan was changed since you were asked, so it stands as it is.";

/// The deck as it is kept, its plans, and the matchup `read` is of.
fn found(app: &mut App, deck: &str, read: &Read) -> Result<(StoredDeck, DeckSiding, Matchup), String> {
    let _ = app.with(|webs: &mut Webs, app| webs.as_kept(app, deck));
    let stored = tools::stored(app, deck)?.ok_or("That deck is not in the library any more.")?;
    let siding = webs::siding_of(app, &stored);
    let matchup = siding.by_id(Some(&read.matchup)).cloned().ok_or("That matchup is not there any more.")?;
    Ok((stored, siding, matchup))
}

fn put(app: &mut App, deck: &str, siding: DeckSiding, matchup: Matchup) -> Result<(), String> {
    let next = siding.with_matchup(matchup);
    app.with(|webs: &mut Webs, app| webs.save_siding(app, deck, &next))
}

/// That Ai saved `plan` at the place of `read`, so that it is known for its own again.
fn is_ais(app: &App, deck: &str, read: &Read, plan: &SidePlan) {
    if let Ok(mut rules) = lint::of(app, deck) {
        rules.saved(
            app,
            &lint::plan_at(&read.matchup, read.turn),
            &lint::moves_of(&app.builder.cards, read.turn, plan),
        );
    }
}

fn does(app: &mut App, deck: &str, q: &Question) -> Result<Vec<String>, String> {
    let (Some(read), Some(deed)) = (Read::of(q), q.does.as_ref()) else {
        return Err(super::deeds::UNKNOWN.into());
    };
    let (stored, siding, matchup) = found(app, deck, &read)?;
    let (stands, next) = (matchup.plan(read.turn).clone(), read.next.plan());
    let cards = app.builder.cards.clone();
    let canonical = |id: CardId| card_identity::canonical(id, |id| cards.by_id(id));
    // The app closed between the change and its record: it is named, so that it can be taken back.
    if siding::same(&stands, &next, &canonical) {
        return Ok(vec![deed.of.clone()]);
    }
    let was = read.was.plan();
    if stands != was {
        return Err(MOVED.into());
    }
    let list = webs::deck_of(app, &stored).clone();
    if tools::print(&cards, &list) != deed.deck {
        return Err("The deck was changed since you were asked, so the plan stands as it is.".into());
    }
    if deed.key.split('/').next() != Some(siding::wants(&next, &was, &canonical).as_str()) {
        return Err("What was asked does not hold together, so nothing was changed.".into());
    }
    let moves = lint::moves_of(&cards, read.turn, &next);
    siding_judge::judge(&list, &moves.out, &moves.into, &cards).map_err(|problems| siding_judge::refusal(&problems))?;
    let across = (matchup.deck_id.as_deref().unwrap_or_default(), matchup.name.as_str());
    let refused = lint::of(app, deck)?.asks(app, &claim::of_plan(across, moves, &next.note));
    if !refused.is_empty() {
        return Err(format!("{} Turn the rule off first, if you want the plan.", refused.join(" ")));
    }
    put(app, deck, siding, matchup.with_plan(read.turn, next.clone()))?;
    is_ais(app, deck, &read, &next);
    // The others over the plan that is gone can only fail now. The plan is changed, whatever comes of that.
    let _ = settle(app, deck, &deed.of, &next, Some(&q.id));
    Ok(vec![deed.of.clone()])
}

fn undoes(app: &mut App, deck: &str, q: &Question, _: &[String]) -> Result<(), String> {
    let read = Read::of(q).ok_or(super::deeds::UNKNOWN)?;
    let (_, siding, matchup) = found(app, deck, &read)?;
    let (stands, was) = (matchup.plan(read.turn).clone(), read.was.plan());
    if stands == was {
        return Ok(());
    }
    let cards = app.builder.cards.clone();
    if !siding::same(&stands, &read.next.plan(), &|id| card_identity::canonical(id, |id| cards.by_id(id))) {
        return Err("You changed the plan since, so yours stands.".into());
    }
    put(app, deck, siding, matchup.with_plan(read.turn, was.clone()))?;
    if read.was.ais {
        is_ais(app, deck, &read, &was);
    }
    let of = lint::plan_at(&read.matchup, read.turn);
    let _ = settle(app, deck, &of, &was, Some(&q.id));
    Ok(())
}
