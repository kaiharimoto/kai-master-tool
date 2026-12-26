//! Who sits where, with which deck (`SetupDialog`, `testHand`, `seatNames`): the builder's, any in the library or, for the
//! second seat, no one; or a table over the network ([`super::online`]). The Lounge's own dialog is
//! opened from here, and Ai against Ai has its own ([`super::match_dialog`]).

use neue_core::ai::web::one_line;
use std::cell::RefCell;
use std::rc::Rc;

use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::text::words::seat_name;
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::duels::Duels;
use super::net::Role;
use super::online;
use super::search_seat::SEARCH;
use crate::desk::Input;
use crate::library::now;
use crate::lounge;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Drawn, Field, Menu, Note, Row};
use neue_store::decks;

/// What no one across the table is kept as.
const NOBODY: &str = "-";
const WHERE: [&str; 4] = ["On this screen", "Host on the network", "Join a table", "The Lounge"];
const HOST: usize = 1;
const JOIN: usize = 2;
const MINE: &str = "duel:setup:mine";
const THEIRS: &str = "duel:setup:theirs";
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
    if app.builder.deck.main.is_empty() {
        app.note("The builder's deck is empty. Build one, or set up a duel with a deck from the library.");
        return;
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

/// Something done to the table from the dialog, and what it has to say said over it.
fn said(app: &mut App, does: impl FnOnce(&mut Duels, &App)) {
    app.with(|duels: &mut Duels, app| {
        does(duels, app);
        for words in duels.unsaid.drain(..).chain(duels.problem.take()) {
            app.note(words);
        }
    });
}

/// Which deck each seat has: a place among [`choices`], or no one across the table.
struct Seated {
    mine: usize,
    theirs: Option<usize>,
}

/// "New duel".
pub(super) struct Setup {
    choices: Rc<Vec<DeckChoice>>,
    seated: Rc<RefCell<Seated>>,
    names: [String; 2],
    /// Where the duel is: a place in [`WHERE`].
    place: usize,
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
    let choices = choices(app);
    let find = |id: Option<&String>| id.and_then(|id| choices.iter().position(|c| c.id.as_ref() == Some(id)));
    let prefs = &app.settings().duel;
    let mine = find(prefs.deck_id.as_ref()).unwrap_or(0);
    let theirs = if prefs.opponent_deck_id.as_deref() == Some(NOBODY) {
        None
    } else {
        Some(find(prefs.opponent_deck_id.as_ref()).unwrap_or(mine))
    };
    let names = seat_names(app);
    let place = match app.held::<Duels>().filter(|d| !d.left()).and_then(|d| d.net.role) {
        None => 0,
        Some(Role::Host) => HOST,
        Some(Role::Guest) => JOIN,
    };
    app.open_dialog(Setup {
        choices: Rc::new(choices),
        seated: Rc::new(RefCell::new(Seated { mine, theirs })),
        names,
        place,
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

    /// The decks a seat may have, each a row.
    fn menu(&self, theirs: bool, at: (f32, f32)) -> Menu {
        let seated = self.seated.borrow();
        let now = if theirs { seated.theirs } else { Some(seated.mine) };
        let row = |i: Option<usize>, words: &str| {
            let to = Rc::clone(&self.seated);
            let key = i.map_or(NOBODY.to_string(), |i| i.to_string());
            Row::new(key, words, move |_: &mut App| {
                let mut seated = to.borrow_mut();
                match i {
                    Some(i) if !theirs => seated.mine = i,
                    i => seated.theirs = i,
                }
            })
            .chosen(now == i)
        };
        let mut rows: Vec<Row> = self.choices.iter().enumerate().map(|(i, c)| row(Some(i), &c.name)).collect();
        if theirs {
            rows.push(row(None, NO_ONE));
        }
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
        let [me, them] = self.names.clone();
        app.update_settings(|s| {
            s.duel.deck_id.clone_from(&mine.id);
            s.duel.opponent_deck_id = theirs.as_ref().map_or(Some(NOBODY.to_string()), |t| t.id.clone());
            s.duel.names = vec![me.clone(), them.clone()];
        });
        let solo = theirs.is_none();
        let opening_roll = !solo && app.settings().duel.opening_roll;
        let across = theirs.map_or_else(
            || SeatSetup { name: them.clone(), ..SeatSetup::default() },
            |t| seat(&them, &t.deck, t.id.clone(), &t.name),
        );
        let near = seat(&me, &mine.deck, mine.id.clone(), &mine.name);
        app.with(|duels: &mut Duels, app| duels.start(app, &header(vec![near, across], solo, opening_roll)));
        say_seated(app);
        After::Closes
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
        said(app, |duels, app| duels.join(app, &code, mine, side));
    }

    /// A seat's line: its deck and its name, side by side on a gutter.
    fn seat_line(&self, kit: &Kit, label: &str, name: &str, deck: &str, i: usize) -> Node {
        let gap = kit.px(tokens().grid.gutter as f32);
        let value = kit.choice_menu(deck).outside(vec![
            Modifier::Describes(label.to_string()),
            Modifier::Press(Press::new(name).caption(format!("Choose the {}", kotlin::lowercase(label)))),
        ]);
        let held = Node::column(0, Bias::START, vec![kit.label(label, false), value]);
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

const NO_ONE: &str = "No one: one player's table";

impl Dialog for Setup {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "Both decks are shuffled and five cards drawn each. The duel is kept as you play, so closing the \
                     window loses nothing. The one on the table now goes to Replays.";
        Some(words.into())
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let places =
            WHERE.iter().enumerate().filter(|(i, _)| *i <= JOIN || lounge::center::available(app)).map(|(i, words)| {
                kit.chosen_word(words, i == self.place, i == self.place).pressing(Press::new(format!("{PLACE}{i}")))
            });
        let places = Node::flow_across(0, Bias::CENTER, 0, places.collect()).outside(vec![kit.flush_start()]);
        let place = Node::column(0, Bias::START, vec![kit.label("Where", false), places]);
        let seated = self.seated.borrow();
        let across = seated.theirs.map_or(NO_ONE, |i| self.choices[i].name.as_str());
        let mine = self.seat_line(kit, "Your deck", MINE, &self.choices[seated.mine].name, 0);
        let mut parts = vec![place, mine];
        if self.place == 0 {
            parts.push(Node::column(
                0,
                Bias::START,
                vec![
                    self.seat_line(kit, "Across the table", THEIRS, across, 1),
                    kit.words(
                        if kit.has_keys() {
                            "Two seats on one screen is a hot-seat: Tab sits you at the other."
                        } else {
                            "Two seats on one screen is a hot-seat: Table\u{2026} \u{203a} Sit at the other seat changes over."
                        },
                        false,
                        true,
                    ),
                ],
            ));
            // The quiet way to a match of two of Ai's instead.
            if app.settings().ai.enabled && app.held::<Duels>().is_none_or(|d| !d.matches.running()) {
                let goes = ActionStyle { goes: true, ..ActionStyle::default() };
                let watch = kit.action("Or watch Ai play Ai", goes).pressing(Press::new(WATCH));
                parts.push(watch.outside(vec![kit.flush_start()]));
            }
        } else {
            let with = online::Setup { hosting: self.place == HOST, code: &self.code, writing: self.writing.as_ref() };
            parts.extend(online::setup(kit, app, &with));
        }
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::WidthIn(room, INFINITY)))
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
                app.menu = Some(self.menu(name == THEIRS, drawn.under_choice(name)));
                After::Stays
            }
            name => self.chose(app, name),
        }
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        if let Some(i) = NAMES.iter().position(|n| *n == name) {
            self.writing = Some(Writing::new(NAMES[i], &self.names[i], false));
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
            said(app, |duels, app| duels.host(app, mine, side));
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
