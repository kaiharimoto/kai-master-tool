//! The rules the builder checks a deck against (`builder/LegalityRules.kt`): the person's choice of day and of Genesys, and
//! the list in force that day from the banlists kept here. A day whose lists cannot be read is checked on its release dates
//! with the pool's own list, and says so; never silently today's.

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::cards::banlist_words;
use neue_core::cards::banlists::{BanlistHistory, BanlistMatch, Reached};
use neue_core::deck::ban_source::BanSource;
use neue_core::deck::card_marks::{CardFailures, CardMarks, CornerMark};
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::genesys_rules;
use neue_core::deck::legality::{self, Release};
use neue_core::deck::play_choice::{self, PlayChoice};
use neue_core::duel::lounge::lounge_wire::Marked;
use neue_core::kotlin;
use neue_core::model::card::{BanStatus, Card, Format};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_index::CardIndex;

use crate::banlists::{self, Banlists};
use crate::builder::BuilderState;
use crate::faces::Corner;
use crate::shell::App;

/// A history's names resolved, with the lists and the pool they were resolved for.
type Resolved = (Rc<BanlistHistory>, Arc<CardIndex>, Reached);

/// What the builder checks a deck against besides its format (`DeckBuilderState.rules`).
#[derive(Default)]
pub struct Checks {
    as_of: Option<String>,
    list: Option<Arc<BanlistMatch>>,
    genesys_cap: Option<i32>,
    note: Option<String>,
    /// The lists kept of the region played, for a card's own history on them (`CardWorth`).
    history: Option<Rc<BanlistHistory>>,
    /// Those lists' names as the pool resolves them.
    reached: RefCell<Option<Resolved>>,
    /// Whether Limited and Semi-Limited cards wear their number too (`limitMarks`).
    limit_marks: bool,
    /// Counts up each time they are worked out again.
    turn: u64,
    /// What it was worked out from; none before it was.
    from: Option<From>,
}

/// The same rules, whatever they were worked out from.
impl PartialEq for Checks {
    fn eq(&self, other: &Self) -> bool {
        let list = |checks: &Checks| checks.list.as_ref().map(|list| list.list.title.clone());
        (&self.as_of, self.genesys_cap, &self.note, list(self))
            == (&other.as_of, other.genesys_cap, &other.note, list(other))
    }
}

/// What the rules are worked out from: when all of it stands, so do they.
#[derive(PartialEq, Eq)]
struct From {
    day: String,
    genesys: bool,
    cap: i32,
    format: Format,
    /// The pool, by where its cards are and how many.
    pool: (usize, usize),
    /// The lists kept of the region, by where they are; none before they were read.
    lists: Option<usize>,
}

/// A day's list, shared with whoever reads the rules.
struct Listed(Arc<BanlistMatch>);

impl BanSource for Listed {
    fn status_of(&self, card: &Card) -> BanStatus {
        self.0.status_of(card)
    }

    fn label(&self) -> Option<&str> {
        self.0.label()
    }
}

impl BuilderState {
    /// The rules the deck is checked against (`rulesInForce`).
    pub fn rules(&self) -> DeckRules {
        let checks = &self.checks;
        DeckRules {
            format: self.format,
            as_of: checks.as_of.clone(),
            limits: checks.list.as_ref().map(|list| Box::new(Listed(Arc::clone(list))) as Box<dyn BanSource>),
            list_name: checks.list.as_ref().map(|list| list.list.title.clone()),
            genesys_cap: checks.genesys_cap,
            note: checks.note.clone(),
        }
    }

    /// Another number whenever a deck may check another way: whatever was worked out by [`Self::rules`] under this one stands.
    pub(crate) fn rules_mark(&self) -> u64 {
        let pool = (self.cards.cards().as_ptr().addr(), self.cards.size());
        let mut hasher = DefaultHasher::new();
        (self.checks.turn, self.format.name(), pool, &self.today).hash(&mut hasher);
        hasher.finish()
    }

    /// What a card wears in its corner under them, and which of the deck's fail (`marks`).
    pub fn marks(&self) -> CardMarks {
        let rules = self.rules();
        let validation = rules.validate(&self.deck, |id| self.cards.by_id(id), &self.today);
        CardMarks { rules, failures: CardFailures::of_validation(&validation, |id| self.cards.by_id(id)) }
    }

    /// Every card that wears a mark by them in no deck at all, for a friend who builds one at the Lounge: whatever this person chose to
    /// see of it on their own cards.
    pub(crate) fn marked(&self) -> Vec<Marked> {
        let marks = CardMarks { rules: self.rules(), failures: CardFailures::default() };
        let one = |card: &Card| {
            let (copies, points) = match marks.of(card, None, true)? {
                CornerMark::Limit(copies) => (i32::try_from(copies).ok(), None),
                CornerMark::Points(points) => (None, Some(points)),
                CornerMark::Fails(_) => return None,
            };
            Some(Marked { card: card.id.0, copies, points })
        };
        self.cards.cards().iter().filter_map(one).collect()
    }

    /// When a card was on the Forbidden & Limited lists kept here, in years only; none for one that never was.
    pub(crate) fn on_the_lists(&self, card: &Card) -> Option<String> {
        let history = self.checks.history.as_ref()?;
        let mut kept = self.checks.reached.borrow_mut();
        kept.take_if(|(lists, pool, _)| !(Rc::ptr_eq(lists, history) && Arc::ptr_eq(pool, &self.cards)));
        let new = || (Rc::clone(history), Arc::clone(&self.cards), Reached::default());
        let (.., reached) = kept.get_or_insert_with(new);
        banlist_words::line(&history.history_of_card(card, Some((&|name| self.cards.by_name(name), reached))))
    }

    /// What `card` wears by the pool's own list of the format played, and nothing else in force (`NeueCard(format = …)`).
    pub(crate) fn listed(&self, card: &Card) -> Option<Corner> {
        self.list_worn().corner(card)
    }

    /// That list, for what is drawn away from the builder.
    pub(crate) fn list_worn(&self) -> ListWorn {
        ListWorn { format: self.format, limit_marks: self.checks.limit_marks }
    }

    /// What `card` wears where nothing is said of the rules (`NeueCard` with neither a format nor a list): the TCG's list.
    pub(crate) fn plainly(&self, card: &Card) -> Option<Corner> {
        self.corner(&CardMarks::default(), card, None)
    }

    /// What `card` wears by the list in force alone, with no Genesys points (`NeueCard(format = …, limits = …)`).
    pub(crate) fn limited(&self, card: &Card) -> Option<Corner> {
        let rules = DeckRules { genesys_cap: None, ..self.rules() };
        if self.checks.genesys_cap.is_some() {
            return None;
        }
        self.corner(&CardMarks { rules, failures: CardFailures::default() }, card, None)
    }

    /// What `card` wears by `marks`, in `section` of the deck or anywhere else.
    pub(crate) fn corner(&self, marks: &CardMarks, card: &Card, section: Option<DeckSection>) -> Option<Corner> {
        Corner::of(marks.of(card, section, self.checks.limit_marks))
    }

    /// What `card` wears among the cards one may add: as [`Self::corner`], and the deck's own cross on one that is not legal
    /// at all where it would go, so that nobody finds it out from the deck. A Forbidden card has its `0`.
    pub(crate) fn offered(&self, marks: &CardMarks, card: &Card) -> Option<Corner> {
        let corner = self.corner(marks, card, None);
        if corner == Some(Corner::Limit(0)) || barred(&marks.rules, card, &self.today).is_none() {
            return corner;
        }
        Some(Corner::Fails)
    }

    /// Said as the first copy of a card that is not legal goes into the deck; the next ones are the person's own choice.
    pub(crate) fn tell_barred(&mut self, card: &Card) {
        if self.copies_in_deck(card) == 1
            && let Some(why) = barred(&self.rules(), card, &self.today)
        {
            self.say(format!("Added. {why}"));
        }
    }
}

/// Why no copy of `card` is legal by `rules`, whatever its list says: it is not out there, or Genesys has none of its kind. None
/// where it is, or where its release is not known.
pub(crate) fn barred(rules: &DeckRules, card: &Card, today: &str) -> Option<String> {
    let genesys = rules.genesys_cap.is_some();
    let region = if genesys { Format::Tcg } else { rules.format };
    let place = legality::word(region);
    match legality::release(card, region, Some(rules.as_of.as_deref().unwrap_or(today))) {
        Release::NotReleased(_) => return Some(format!("Not released in the {place}: it is not legal there.")),
        Release::NotYet(_, date) => {
            let day = legality::readable(&date);
            return Some(format!("Not out in the {place} until {day}: it is not legal before then."));
        }
        _ => {}
    }
    let kind = genesys_rules::barred_kind(card).filter(|_| genesys)?;
    Some(format!("A {kind} monster: Genesys has none of them."))
}

/// The pool's own list of a format as a card wears it, with nothing else in force.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ListWorn {
    format: Format,
    /// Whether Limited and Semi-Limited cards wear their number too.
    limit_marks: bool,
}

impl ListWorn {
    /// What `card` wears by it.
    pub(crate) fn corner(self, card: &Card) -> Option<Corner> {
        let rules = DeckRules { format: self.format, ..DeckRules::default() };
        Corner::of(CardMarks { rules, failures: CardFailures::default() }.of(card, None, self.limit_marks))
    }
}

/// What the person plays (`NeueHolders.play`).
pub(crate) fn played(app: &App) -> PlayChoice {
    PlayChoice::of(app.builder.format, app.settings().genesys)
}

/// `NeueHolders.setPlay`: Genesys turns its switch on and keeps the region TCG; TCG or OCG turns it off.
pub(crate) fn play(app: &mut App, choice: PlayChoice) {
    app.builder.format = choice.format();
    if app.settings().genesys != choice.genesys() {
        app.update_settings(|s| s.genesys = choice.genesys());
    }
    follow(app);
}

/// `region`'s list in force on `day`, from the lists kept here; else what is said of copies held to the pool's own.
fn in_force(app: &App, region: Format, lists: &banlists::Lists, day: &str) -> Result<BanlistMatch, String> {
    let name = region.name();
    let held_to = "so copies are held to the pool's current list.";
    match lists.history.as_ref().map(|history| history.as_of(day)) {
        None => {
            let why = lists.problem.as_deref().unwrap_or_default();
            Err(kotlin::trim(&format!("The {name} lists could not be read, {held_to} {why}")).to_string())
        }
        Some(None) => Err(format!("No {name} list was in force on {}, {held_to}", legality::readable(day))),
        Some(Some(list)) => {
            let cards = &app.builder.cards;
            Ok(list.matched(&|name: &str| cards.by_name(name)))
        }
    }
}

/// The lists of `day` asked for, for [`on_day`]: Genesys goes by none.
pub(crate) fn ask_day(app: &mut App, day: &str) {
    if legality::is_date(day) && !app.settings().genesys {
        let region = app.builder.format;
        if app.held::<Banlists>().is_none_or(|held| held.of(region).is_none()) {
            banlists::ask(app, region);
        }
    }
}

/// The rules a deck is checked by on `day`, a date: the builder's own choice, Genesys or not, with that day's list
/// (`legalityRules` over a copy of the settings, as Prep asks it). None while the lists are being read.
pub(crate) fn on_day(app: &App, day: &str) -> Option<DeckRules> {
    of_day(app, day, app.builder.format, app.settings().genesys)
}

/// [`on_day`] in a format of one's own.
pub(crate) fn of_day(app: &App, day: &str, format: Format, genesys: bool) -> Option<DeckRules> {
    let rules = DeckRules { format, as_of: Some(day.to_string()), ..DeckRules::default() };
    if genesys {
        return Some(DeckRules { genesys_cap: Some(app.settings().genesys_cap), ..rules });
    }
    let lists = app.held::<Banlists>()?.of(format)?;
    Some(match in_force(app, format, lists, day) {
        Ok(list) => {
            let title = list.list.title.clone();
            DeckRules { limits: Some(Box::new(Listed(Arc::new(list)))), list_name: Some(title), ..rules }
        }
        Err(note) => DeckRules { note: Some(note), ..rules },
    })
}

/// The rules made what the settings, the format, the pool and the banlists say now (`legalityRules`, `NeueEffects`). Whether
/// they changed. While a day's lists are being read the rules stay as they were.
pub(crate) fn follow(app: &mut App) -> bool {
    let read = banlists::follow(app);
    let (genesys, cap) = (app.settings().genesys, app.settings().genesys_cap);
    // Genesys is TCG cards: however it came on, the region settles to TCG.
    if let Some(format) = play_choice::settled_format(app.builder.format, genesys) {
        app.builder.format = format;
    }
    let state = &mut app.builder;
    let (format, pool) = (state.format, (state.cards.cards().as_ptr().addr(), state.cards.size()));
    let settings = app.settings();
    let limit_marks = settings.limit_marks;
    let marked = app.builder.checks.limit_marks != limit_marks;
    app.builder.checks.limit_marks = limit_marks;
    // The lists behind a card's own history are here before a card is read, where there is a way out for them.
    if app.held::<Banlists>().is_some_and(Banlists::fetches) {
        banlists::ask(app, format);
    }
    let history = app.held::<Banlists>().and_then(|held| held.of(format)).and_then(|lists| lists.history.clone());
    app.builder.checks.history.clone_from(&history);
    let settings = app.settings();
    let lists = history.as_ref().map(|history| Rc::as_ptr(history).addr());
    let same = |f: &From| {
        (f.day.as_str(), f.genesys, f.cap, f.format, f.pool, f.lists)
            == (settings.legal_as_of.as_str(), genesys, cap, format, pool, lists)
    };
    if app.builder.checks.from.as_ref().is_some_and(same) {
        return marked || read;
    }
    let from = From { day: settings.legal_as_of.clone(), genesys, cap, format, pool, lists };
    let as_of = Some(from.day.clone()).filter(|day| legality::is_date(day));
    let turn = app.builder.checks.turn + 1;
    let mut checks = Checks { as_of: as_of.clone(), limit_marks, history, turn, from: Some(from), ..Checks::default() };
    if genesys {
        checks.genesys_cap = Some(cap);
    } else if let Some(day) = as_of {
        banlists::ask(app, format);
        let Some(lists) = app.held::<Banlists>().and_then(|held| held.of(format)).cloned() else {
            return marked || read;
        };
        match in_force(app, format, &lists, &day) {
            Ok(list) => checks.list = Some(Arc::new(list)),
            Err(note) => checks.note = Some(note),
        }
    }
    let was = std::mem::replace(&mut app.builder.checks, checks);
    was != app.builder.checks || marked || read
}

#[cfg(test)]
mod tests {
    use neue_core::cards::banlists::LimitationList;
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;

    use super::*;

    #[test]
    fn a_card_s_history_resolves_the_lists_names_once_for_a_pool_and_again_for_another() {
        let names = vec![("Made-up Card".to_string(), BanStatus::Forbidden)];
        let list = LimitationList::new(Format::Tcg, "June 2025 Lists (TCG)", "2025-06-01", None, names);
        // The list's card has another print, whose own name the list does not write.
        let print = Card { id: CardId(900_000_002), name: "Another print".into(), ..Card::default() };
        let (name, alternate_ids) = ("Made-up Card".into(), vec![print.id]);
        let first = Card { id: CardId(900_000_001), name, alternate_ids, ..Card::default() };
        let mut state = BuilderState::new(Vec::new(), Deck::default(), "deck", StoredGroups::default(), "2026-12-21");
        state.checks.history = Some(Rc::new(BanlistHistory::new(Format::Tcg, &[list])));
        let kept = |state: &BuilderState| {
            let kept = state.checks.reached.borrow();
            kept.as_ref().map(|(lists, pool, _)| (Rc::as_ptr(lists).addr(), Arc::as_ptr(pool).addr()))
        };
        assert_eq!(state.on_the_lists(&print), None);
        state.renew_pool(CardIndex::build(vec![first]));
        assert_eq!(state.on_the_lists(&print).as_deref(), Some("Forbidden 2025\u{2013}now"), "the pool is another");
        let held = kept(&state);
        assert!(state.on_the_lists(&print).is_some() && kept(&state) == held);
        state.renew_pool(CardIndex::build(vec![print.clone()]));
        assert_eq!(state.on_the_lists(&print), None, "and another again");
    }

    #[test]
    fn a_small_picture_goes_by_the_tcg_s_list_and_the_board_by_the_one_in_force_unless_points_are_played() {
        let mut state = BuilderState::new(Vec::new(), Deck::default(), "deck", StoredGroups::default(), "2026-12-21");
        let here = Card { id: CardId(900_000_001), tcg_ban_status: BanStatus::Forbidden, ..Card::default() };
        let there = Card { id: CardId(900_000_002), ocg_ban_status: BanStatus::Forbidden, ..Card::default() };
        let worn = |state: &BuilderState| {
            let of = |card: &Card| (state.plainly(card).is_some(), state.limited(card).is_some());
            (of(&here), of(&there))
        };
        assert_eq!(worn(&state), ((true, true), (false, false)));
        state.format = Format::Ocg;
        assert_eq!(worn(&state), ((true, false), (false, true)));
        (state.format, state.checks.genesys_cap) = (Format::Tcg, Some(100));
        assert_eq!(worn(&state), ((true, false), (false, false)));
    }
}
