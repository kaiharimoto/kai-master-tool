//! Who sits where, with which deck (`SetupDialog`, `testHand`, `seatNames`): the builder's, any in the library or, for the
//! second seat, no one; or a table over the network ([`super::online`]). The Lounge's own dialog is
//! opened from here, and so is a match of Ai against Ai ([`super::match_dialog`]).

use neue_core::ai::web::one_line;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::iter;
use std::ops::RangeInclusive;
use std::rc::Rc;

use neue_core::duel::ai::brief;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::text::words::seat_name;
use neue_core::kotlin;
use neue_core::model::card::{BanStatus, Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::DuelPrefs;
use neue_kit::kit::{ActionStyle, Kit, Role as Letters};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::duels::Duels;
use super::match_stays;
use super::net::{OTHERS, Role};
use super::online;
use super::search_seat::SEARCH;
use crate::desk::Input;
use crate::effects::Effects;
use crate::library::now;
use crate::lounge;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Note, Row};
use neue_store::decks;
use skia_safe::textlayout::TextAlign;

/// What no one across the table is kept as.
const NOBODY: &str = "-";
/// Who the person plays, asked first (`docs/usability/test-hand.md`).
const WHO: [&str; 4] = ["Test hand", "Both sides", THE_APP, "A friend"];
/// What the app's own player is called, wherever it sits: it needs no account, and is not Ai.
pub(super) const THE_APP: &str = "The app";
const TEST_HAND: usize = 0;
const BOTH: usize = 1;
/// Said in place of a test hand where a match of Ai's is being played.
const WATCHED_NOW: &str = "Ai is playing a match here. Stop it first, and then deal your own.";
const APP: usize = 2;
const FRIEND: usize = 3;
/// Where a friend is, from [`HOST`] on; nought is this screen.
const WHERE: [&str; 4] = ["", "Open a table here", "Join their table", "The Lounge"];
const HOST: usize = 1;
const JOIN: usize = 2;
const MINE: &str = "duel:setup:mine";
const THEIRS: &str = "duel:setup:theirs";
const PLAYS: &str = "duel:setup:who:";
const PLACE: &str = "duel:setup:where:";
const NAMES: [&str; 2] = ["duel:setup:me", "duel:setup:them"];
const CANCEL: &str = "duel:setup:cancel";
const DEAL: &str = "duel:setup:deal";
const WATCH: &str = "duel:setup:watch";
/// The seed's own whitening: the clock's milliseconds alone would deal two duels of one moment alike.
const STIR: i64 = 1_000_003;

/// `DeckChoice`: a deck a seat can sit down with.
#[derive(Clone, PartialEq)]
pub(super) struct DeckChoice {
    pub(super) id: Option<String>,
    pub(super) name: String,
    pub(super) deck: Deck,
}

/// The builder's own first, then the library's others.
pub(super) fn choices(app: &App) -> Vec<DeckChoice> {
    let b = &app.builder;
    let first = DeckChoice { id: b.deck_id.clone(), name: b.name.clone() + BUILDERS, deck: b.deck.clone() };
    let saved = app.library.as_deref().and_then(|library| decks::all(library).ok()).unwrap_or_default();
    let rest = saved.into_iter().filter(|d| Some(&d.entry.id) != b.deck_id.as_ref()).map(|d| DeckChoice {
        id: Some(d.entry.id),
        name: d.entry.name,
        deck: d.entry.deck,
    });
    std::iter::once(first).chain(rest).collect()
}

/// Said after the builder's deck where one is chosen.
pub(super) const BUILDERS: &str = " (the builder)";

/// `seatNames`: the names last typed, never the old "You" and "Opponent", which read as "You's turn".
pub(crate) fn seat_names(app: &App) -> [String; 2] {
    let typed = app.settings().duel.names.clone();
    let legacy = |n: &str| kotlin::is_blank(n) || ["you", "opponent"].contains(&kotlin::lowercase(n).as_str());
    [0, 1].map(|i| typed.get(i).filter(|n| !legacy(n)).cloned().unwrap_or_else(|| format!("Player {}", i + 1)))
}

/// A seat with its deck under the deck's own name, as the duel is logged (B180).
pub(crate) fn seat(name: &str, deck: &Deck, id: Option<String>, called: &str) -> SeatSetup {
    let codes = |cards: &[neue_core::model::card::CardId]| cards.iter().map(|c| c.0).collect();
    SeatSetup {
        name: name.to_string(),
        main: codes(&deck.main),
        extra: codes(&deck.extra),
        deck_id: id,
        deck_name: one_line::joined(called.strip_suffix(BUILDERS).unwrap_or(called)),
    }
}

pub(crate) fn header(seats: Vec<SeatSetup>, solo: bool, opening_roll: bool) -> DuelHeader {
    let at = now();
    let stirred = i64::from_str_radix(&crate::library::new_id().replace('-', "")[..12], 16).unwrap_or(at);
    DuelHeader {
        id: format!("d{at}"),
        seed: at.wrapping_mul(STIR).wrapping_add(stirred),
        seats,
        solo,
        created: at,
        opening_roll,
        ..DuelHeader::default()
    }
}

/// `testHand`: a hand at once, the builder's deck at one player's table.
pub(super) fn test_hand(app: &mut App, duels: &mut Duels) {
    // Asked for from the builder, where nothing shows what is on the table: nobody else's duel ends by it.
    if duels.between_two() && !duels.left() && duels.game.is_some() {
        return duels.refuse(OTHERS);
    }
    if duels.matches.running() {
        return duels.refuse(WATCHED_NOW);
    }
    if app.builder.deck.main.is_empty() {
        app.note("The builder's deck is empty. Build one, or set up a duel with a deck from the library.");
        return;
    }
    // It is asked of first where it is a game of a match.
    if duels.match_at_stake().is_none() && !duels.net.guest() && duels.keep_left(app) {
        duels.unsaid.push("The duel before it is kept under Replays.".into());
    }
    let [me, them] = seat_names(app);
    let b = &app.builder;
    let mine = seat(&me, &b.deck, b.deck_id.clone(), &b.name);
    let across = SeatSetup { name: them, ..SeatSetup::default() };
    duels.start(app, &header(vec![mine, across], true, false));
}

/// Another hand from the deck on a table for one, shuffled afresh: as the builder has the deck now, where it is the one
/// open there, so a card changed is a card drawn. The hands before it are kept.
pub(super) fn new_hand(app: &mut App, duels: &mut Duels) {
    let Some(mut dealt) = duels.game.as_ref().map(|g| g.header.clone()).filter(|h| h.solo) else { return };
    let b = &app.builder;
    if let Some(mine) = dealt.seats.first_mut()
        && mine.deck_id == b.deck_id
        && !b.deck.main.is_empty()
    {
        *mine = seat(&mine.name, &b.deck, b.deck_id.clone(), &b.name);
    }
    duels.next_hand(app, &header(dealt.seats, true, false));
}

/// `saySeated`: a duel for two dealt while Ai still takes its seat's turns, as it was once set to, is said to be one, with a
/// way to sit at both seats. That it plays is kept from duel to duel, so nothing else here says it (B181).
fn say_seated(app: &mut App) {
    let search = app.settings().duel.ai_player == SEARCH;
    let said = app.held::<Duels>().and_then(|duels| {
        let (seat, game) = (duels.ais_turns(app)?, duels.game.as_ref()?);
        Some(seat_name(&game.state, seat))
    });
    let Some(whose) = said else { return };
    let who = if search { "Search" } else { app.assistant() };
    let note = Note::new(format!("{who} plays {whose} in this duel.")).lasting(12_000);
    app.notes.say(note.with("Play both seats", |app| app.update_settings(|s| s.duel.ai_plays = false)));
}

/// How long each of the app's moves is left to be seen, ms: *Slow* in Ai and combos.
const WATCHED: i32 = 900;
/// What a deck of Normal Monsters made for the app is kept as where the deck across the table is.
const PLAIN: &str = "app:plain";

/// A deck the app can play whole, from the pool the person has: the strongest Normal Monsters that need no Tribute, three of
/// each, and a few that need one. None where the pool has too few of them.
fn plain(cards: &CardIndex) -> Option<DeckChoice> {
    let mut normal: Vec<&Card> = cards
        .cards()
        .iter()
        .filter(|c| c.frame_type == "normal" && c.tcg_ban_status == BanStatus::Unlimited)
        .filter(|c| c.formats.is_empty() || c.formats.iter().any(|f| f == "TCG"))
        .collect();
    normal.sort_by_key(|c| (Reverse(c.atk), c.id));
    let of = |levels: RangeInclusive<i32>, most: usize| {
        let each = normal.iter().filter(move |c| c.level.is_some_and(|level| levels.contains(&level))).take(most);
        each.flat_map(|c| [c.id; 3])
    };
    let main: Vec<CardId> = of(1..=4, 12).chain(of(5..=6, 2)).take(40).collect();
    let deck = Deck { main, ..Deck::default() };
    (deck.main.len() == 40).then(|| DeckChoice { id: Some(PLAIN.into()), name: "Plain monsters".into(), deck })
}

/// How many cards of a deck the app can play, and how many it has: the rest stay where they are drawn
/// ([`GoldfishKit::inert`]). None until the library of effects has been read: till then nothing is known of any card.
fn played(app: &App, deck: &Deck) -> Option<(usize, usize)> {
    let kit = app.held::<Effects>().filter(|e| e.loaded)?.kit(app);
    let all = || deck.main.iter().chain(&deck.extra);
    Some((all().filter(|id| kit.known(kit.canonical(id.0))).count(), all().count()))
}

/// Something done to the table from the dialog, and what it has to say said over it.
pub(super) fn told(app: &mut App, does: impl FnOnce(&mut Duels, &App)) {
    app.with(|duels: &mut Duels, app| {
        does(duels, app);
        match_stays::asks(app, duels);
        for words in duels.unsaid.drain(..).chain(duels.problem.take()) {
            app.note(words);
        }
    });
}

/// Which deck each seat has: a place among [`choices`], or no one across the table.
struct Seated {
    mine: usize,
    theirs: Option<usize>,
    /// The deck across the table when both sides were last chosen, for the way back from a test hand.
    last: usize,
    /// The app sits across the table.
    app: bool,
}

/// "New duel".
pub(super) struct Setup {
    choices: Rc<Vec<DeckChoice>>,
    seated: Rc<RefCell<Seated>>,
    names: [String; 2],
    /// Where the duel is: a place in [`WHERE`].
    place: usize,
    /// Where the deck made for the app is, among the choices.
    plain: Option<usize>,
    /// The code of a table to join, as it is typed.
    code: String,
    writing: Option<Writing>,
}

/// Opens it, once.
pub(super) fn open(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    let titled = |d: &dyn Dialog| d.title(app) == TITLE;
    if app.top_dialog().is_some_and(titled) {
        return;
    }
    let mut choices = choices(app);
    let plain = plain(&app.builder.cards).map(|made| {
        choices.push(made);
        choices.len() - 1
    });
    let find = |id: Option<&String>| id.and_then(|id| choices.iter().position(|c| c.id.as_ref() == Some(id)));
    let prefs = &app.settings().duel;
    // The deck in the builder, which is the one being worked on, never the one last played. Someone who has set up no
    // duel yet is offered a test hand.
    let mine = 0;
    let across = prefs.opponent_deck_id.as_ref();
    let theirs = across.filter(|id| *id != NOBODY).map(|id| find(Some(id)).unwrap_or(mine));
    let sits = prefs.ai_player == SEARCH && prefs.ai_plays && theirs.is_some() && app.settings().ai.enabled;
    // The deck made for the app is the app's alone.
    let theirs = theirs.map(|i| if Some(i) == plain && !sits { mine } else { i });
    let names = seat_names(app);
    let place = match app.held::<Duels>().filter(|d| !d.left()).and_then(|d| d.net.role) {
        None => 0,
        Some(Role::Host) => HOST,
        Some(Role::Guest) => JOIN,
    };
    app.open_dialog(Setup {
        choices: Rc::new(choices),
        seated: Rc::new(RefCell::new(Seated { mine, theirs, last: theirs.unwrap_or(mine), app: sits })),
        names,
        place,
        plain,
        code: String::new(),
        writing: None,
    });
}

const TITLE: &str = "New duel";

/// Two players sat down at a table: New duel, where it is open, has done its work.
pub(super) fn put_away(app: &mut App) {
    if app.top_dialog().is_some_and(|d| d.title(app) == TITLE) {
        app.close_dialog();
    }
}

impl Setup {
    fn wrote(&mut self, wrote: Wrote) -> bool {
        let Some(writing) = &self.writing else { return false };
        match wrote {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed if writing.name == online::CODE => self.code = writing.field.text().to_string(),
            Wrote::Changed => {
                let at = usize::from(writing.name == NAMES[1]);
                self.names[at] = writing.field.text().to_string();
            }
        }
        true
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let wrote = self.writing.as_mut().map_or(Wrote::Nothing, |w| w.takes(input));
        self.wrote(wrote)
    }

    /// The deck here that the app can play most of, by its name; none where it can play no card of any.
    fn plays_best(&self, app: &App) -> Option<&str> {
        let share =
            |c: &DeckChoice| played(app, &c.deck).filter(|(some, _)| *some > 0).map(|(some, all)| some * 1_000 / all);
        let each = self.choices.iter().filter_map(|c| Some((share(c)?, c)));
        // The first of several that are as good.
        each.rev().max_by_key(|(share, _)| *share).map(|(_, c)| c.name.as_str())
    }

    /// The decks a seat may have, each a row; for the app's, with how much of each it can play.
    fn menu(&self, app: &App, theirs: bool, at: (f32, f32)) -> Menu {
        let seated = self.seated.borrow();
        let now = if theirs { seated.theirs } else { Some(seated.mine) };
        let row = |i: usize, words: &str| {
            let to = Rc::clone(&self.seated);
            Row::new(i.to_string(), words, move |_: &mut App| {
                let mut seated = to.borrow_mut();
                if theirs {
                    seated.theirs = Some(i);
                    seated.last = i;
                } else {
                    seated.mine = i;
                }
            })
            .chosen(now == Some(i))
        };
        let its = theirs && seated.app;
        let rows = self.choices.iter().enumerate().filter(|(i, _)| its || Some(*i) != self.plain);
        let rows = rows.map(|(i, c)| {
            let plays = its.then(|| played(app, &c.deck)).flatten();
            let row = row(i, &c.name);
            match plays {
                Some((some, all)) => row.hint(format!("plays {some} of {all}")),
                None => row,
            }
        });
        let rows: Vec<Row> = rows.collect();
        Menu::new(if theirs { "dueltheirs" } else { "duelmine" }, at, rows)
    }

    fn deal(&self, app: &mut App) -> After {
        let (mine, theirs) = {
            let seated = self.seated.borrow();
            (self.choices[seated.mine].clone(), seated.theirs.map(|i| self.choices[i].clone()))
        };
        if mine.deck.main.is_empty() {
            app.note("That deck has no Main Deck to draw from.");
            return After::Stays;
        }
        let (its, names) = (self.who() == APP, self.names.clone());
        // Who plays is written with the duel that is dealt: a match that is kept is played by whoever played it.
        let (of, by) = ((mine.clone(), theirs.clone()), names.clone());
        let deals = move |app: &mut App| {
            Self::deals(app, of.clone(), its, by.clone());
        };
        if app.with(|duels: &mut Duels, app| match_stays::asks_before(app, duels, deals)) {
            return After::Closes;
        }
        Self::deals(app, (mine, theirs), its, names)
    }

    /// The duel dealt: the first deck against the other, or nobody; `its` where the app plays that one.
    fn deals(
        app: &mut App,
        (mine, theirs): (DeckChoice, Option<DeckChoice>),
        its: bool,
        [me, them]: [String; 2],
    ) -> After {
        app.with(match_stays::remembers_who_plays);
        let (paced, knew) = (app.settings().duel.ai_pace, app.settings().duel.ai_knowledge.clone());
        app.update_settings(|s| {
            s.duel.deck_id.clone_from(&mine.id);
            s.duel.opponent_deck_id = Some(theirs.as_ref().map_or(NOBODY.to_string(), |t| {
                // The builder's, before it is saved, has no id: said as such, so that both sides are both sides again.
                t.id.clone().unwrap_or_default()
            }));
            s.duel.names = vec![me.clone(), them.clone()];
            if its {
                // Across the table, on its own turns. That each sees their own hand is this duel's (`Duels::hands`), no setting's.
                (s.duel.ai_player, s.duel.ai_plays, s.duel.ai_seat) = (SEARCH.into(), true, 1);
                // Slow enough for its turn to be watched: at Quick it is over before it is seen.
                s.duel.ai_pace = s.duel.ai_pace.max(WATCHED);
            } else if s.duel.ai_player == SEARCH && s.duel.ai_plays && theirs.is_some() {
                s.duel.ai_plays = false;
            }
        });
        // Said to whoever had chosen otherwise, and to nobody who never did.
        let usual: DuelPrefs = neue_core::kotlinx::constant("{}");
        if its && (paced < WATCHED && paced != usual.ai_pace || knew != brief::SELF && knew != usual.ai_knowledge) {
            app.note(
                "The app plays slowly enough to follow, and sees its own hand alone. Both are under Table\u{2026}",
            );
        }
        let them = if its { THE_APP.to_string() } else { them };
        let solo = theirs.is_none();
        let opening_roll = !solo && app.settings().duel.opening_roll;
        let across = theirs.map_or_else(
            || SeatSetup { name: them.clone(), ..SeatSetup::default() },
            |t| seat(&them, &t.deck, t.id.clone().filter(|id| id != PLAIN), &t.name),
        );
        let near = seat(&me, &mine.deck, mine.id.clone(), &mine.name);
        told(app, |duels, app| {
            duels.start(app, &header(vec![near, across], solo, opening_roll));
            duels.played_by = None;
        });
        if !its {
            say_seated(app);
        }
        After::Closes
    }

    /// Who is across the table: a place in [`WHO`].
    fn who(&self) -> usize {
        let seated = self.seated.borrow();
        match (self.place, seated.theirs) {
            (0, None) => TEST_HAND,
            (0, Some(_)) if seated.app => APP,
            (0, Some(_)) => BOTH,
            _ => FRIEND,
        }
    }

    fn plays(&mut self, app: &App, who: usize) {
        let mut seated = self.seated.borrow_mut();
        match who {
            FRIEND => self.place = self.place.max(HOST),
            who => {
                self.place = 0;
                seated.app = who == APP;
                // The app is given a deck it can play, unless it can play most of the one last chosen.
                let most = played(app, &self.choices[seated.last].deck).is_some_and(|(played, all)| played * 2 >= all);
                let last = match self.plain {
                    Some(plain) if seated.app && !most => plain,
                    Some(plain) if !seated.app && seated.last == plain => seated.mine,
                    _ => seated.last,
                };
                seated.theirs = matches!(who, BOTH | APP).then_some(last);
            }
        }
    }

    /// The person's own seat at a table over the network, and the Side Deck they bring.
    fn mine(&self) -> (SeatSetup, Vec<i32>) {
        let mine = &self.choices[self.seated.borrow().mine];
        let side = mine.deck.side.iter().map(|c| c.0).collect();
        (seat(&self.names[0], &mine.deck, mine.id.clone(), &mine.name), side)
    }

    /// The table a code names, joined; what stops it is said over the dialog.
    fn join(&self, app: &mut App) {
        let (code, (mine, side)) = (self.code.clone(), self.mine());
        told(app, |duels, app| duels.join(app, &code, mine, side));
    }

    /// A seat's deck, under what it is called.
    fn deck_choice(kit: &Kit, label: &str, name: &str, deck: &str) -> Node {
        let value = kit.choice_menu(deck).outside(vec![
            Modifier::Describes(label.to_string()),
            Modifier::Press(Press::new(name).caption(format!("Choose the {}", kotlin::lowercase(label)))),
        ]);
        Node::column(0, Bias::START, vec![kit.label(label, false), value])
    }

    /// A seat's line: its deck and its name, side by side on a gutter.
    fn seat_line(&self, kit: &Kit, label: &str, name: &str, deck: &str, i: usize) -> Node {
        let gap = kit.px(tokens().grid.gutter as f32);
        let held = Self::deck_choice(kit, label, name, deck);
        let (said, caret) = parts::written(self.writing.as_ref(), NAMES[i], &self.names[i]);
        let words = if i == 0 { "Your name" } else { "Their name" };
        let field = kit
            .field_typed(said, Some(words), "", caret, None)
            .outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAMES[i]))])
            .named(NAMES[i]);
        Node::row(gap, Bias::START, vec![held.weighted(1.0, true), field.weighted(0.6, true)])
            .with(Modifier::FillMaxWidth)
    }
}

impl Dialog for Setup {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    /// The choice of who plays stands right under the title, and what each says and asks for under that: a second press lands on a
    /// choice too, and not on what came in its place (B1875).
    fn grows(&self, kit: &Kit, app: &App, room: i32) -> i32 {
        let high = |who| measure(&self.holds(kit, app, room, who), Constraints::up_to(room, INFINITY)).bounds.height;
        let most = (0..WHO.len()).filter(|i| *i != APP || app.settings().ai.enabled).map(high).max();
        most.unwrap_or(0) - high(self.who())
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        Some(self.holds(kit, app, room, self.who()))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        if self.place != 0 {
            return vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CANCEL))];
        }
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        vec![
            kit.action("Cancel", ActionStyle::default()).pressing(Press::new(CANCEL)),
            kit.action("Shuffle and draw", primary).pressing(Press::new(DEAL)),
        ]
    }

    fn chose_at(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> After {
        match name {
            MINE | THEIRS => {
                self.writing = None;
                app.menu = Some(self.menu(app, name == THEIRS, drawn.under_choice(name)));
                After::Stays
            }
            name => self.chose(app, name),
        }
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if let Some(i) = NAMES.iter().position(|n| *n == name) {
            self.writing = Some(Writing::new(NAMES[i], &self.names[i], false));
        } else if let Some(who) = name.strip_prefix(PLAYS).and_then(|i| i.parse::<usize>().ok()) {
            self.plays(app, who);
        } else if let Some(i) = name.strip_prefix(PLACE).and_then(|i| i.parse::<usize>().ok()) {
            if i <= JOIN {
                self.place = i;
            } else {
                lounge::desk::open(app);
                return After::Closes;
            }
        } else if name == online::CODE {
            self.writing = Some(Writing::new(online::CODE, &self.code, false));
        } else if name == online::OPEN {
            let (mine, side) = self.mine();
            told(app, |duels, app| duels.host(app, mine, side));
        } else if name == online::JOIN {
            self.join(app);
        } else if name == DEAL {
            return self.deal(app);
        } else if name == CANCEL {
            return After::Closes;
        } else if name == WATCH {
            super::match_dialog::open(app);
            return After::Closes;
        } else {
            online::chose_setup(app, name);
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, app: &mut App, key: &str) -> bool {
        if key == "enter" && self.writing.as_ref().is_some_and(|w| w.name == online::CODE) {
            self.join(app);
            return true;
        }
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

impl Setup {
    /// What is said of a duel against `who`.
    fn says(who: usize, app: &App) -> &'static str {
        match (who, app.builder.form.touch() && !app.keyboard) {
            (TEST_HAND, _) => "Your deck, shuffled, and five cards drawn. No one is across the table.",
            (BOTH, false) => {
                "You play both seats on this screen. Both decks are shuffled and five cards drawn each. Tab sits you at \
                 the other seat."
            }
            (BOTH, true) => {
                "You play both seats on this screen. Both decks are shuffled and five cards drawn each. Sit at the other \
                 seat from Table."
            }
            (APP, _) => "The app sits across from you and plays its own turns. It needs no account and no network.",
            _ => "A duel on two devices. One of you opens a table and gives the other its code.",
        }
    }

    /// What it holds where `who` is chosen.
    fn holds(&self, kit: &Kit, app: &App, room: i32, who: usize) -> Node {
        let row = |label: &str, words: &[(usize, &str)], name: &str, now: usize| {
            let each = words.iter().map(|(i, words)| {
                kit.chosen_word(words, *i == now, *i == now).pressing(Press::new(format!("{name}{i}")))
            });
            let each = Node::flow_across(0, Bias::CENTER, 0, each.collect()).outside(vec![kit.flush_start()]);
            Node::column(0, Bias::START, vec![kit.label(label, false), each])
        };
        // With Ai turned off, nothing of the app's plays.
        let whom = WHO.iter().enumerate().filter(|(i, _)| *i != APP || app.settings().ai.enabled);
        let who_row = row("Who you play", &whom.map(|(i, words)| (i, *words)).collect::<Vec<_>>(), PLAYS, who);
        let places = WHERE.iter().enumerate().skip(HOST).filter(|(i, _)| *i <= JOIN || lounge::center::available(app));
        let places: Vec<(usize, &str)> = places.map(|(i, words)| (i, *words)).collect();
        let seated = self.seated.borrow();
        let mine = &self.choices[seated.mine].name;
        let says = kit.nu_text(Self::says(who, app), Letters::Text, kit.colors.ink, Some(6), TextAlign::Left);
        let mut parts = vec![who_row, says];
        let theirs = seated.theirs.unwrap_or(seated.last);
        match who {
            TEST_HAND => parts.push(Self::deck_choice(kit, "Your deck", MINE, mine)),
            BOTH => {
                parts.push(self.seat_line(kit, "Your deck", MINE, mine, 0));
                parts.push(self.seat_line(kit, "Across the table", THEIRS, &self.choices[theirs].name, 1));
                // The quiet way to a match of two of Ai's instead.
                if app.settings().ai.enabled && app.held::<Duels>().is_none_or(|d| !d.matches.running()) {
                    let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                    let watch = kit.action("Or watch Ai play Ai", goes).pressing(Press::new(WATCH));
                    parts.push(watch.outside(vec![kit.flush_start()]));
                }
            }
            APP => {
                parts.push(Self::deck_choice(kit, "Your deck", MINE, mine));
                let across = &self.choices[theirs];
                let plays = played(app, &across.deck).map(|plays| match plays {
                    (0, _) => match self.plays_best(app) {
                        Some(name) => format!(
                            "The app can play no card of this deck, so it would draw and pass. Of the decks here it plays \u{201c}{name}\u{201d} best."
                        ),
                        None => "The app can play no card of any deck here, so it would draw and pass.".to_string(),
                    },
                    (some, all) if some == all => "The app can play every card of this deck.".to_string(),
                    (some, all) => {
                        format!("The app can play {some} of this deck's {all} cards. The others stay in its hand.")
                    }
                });
                let held = Self::deck_choice(kit, "Its deck", THEIRS, &across.name);
                let plays = plays.map(|words| kit.words(&words, false, true));
                parts.push(Node::column(0, Bias::START, iter::once(held).chain(plays).collect()));
            }
            _ => {
                parts.push(row("Where", &places, PLACE, self.place.max(HOST)));
                parts.push(self.seat_line(kit, "Your deck", MINE, mine, 0));
                let hosting = self.place.max(HOST) == HOST;
                let with = online::Setup { hosting, code: &self.code, writing: self.writing.as_ref() };
                parts.extend(online::setup(kit, app, &with));
            }
        }
        let gap = kit.px(tokens().grid.line as f32);
        Node::column(gap, Bias::START, parts).with(Modifier::WidthIn(room, INFINITY))
    }
}
