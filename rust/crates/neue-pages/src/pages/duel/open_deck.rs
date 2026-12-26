//! A guest's own Deck laid open on their screen (`OpenDeck.kt`): backs, until the host has told what is in it, by name and never
//! in its order. One for a Lounge room's table and for the two-device one. A line that names a card in it opens it too, while
//! the line stands.

use neue_core::duel::log::{DuelGame, DuelHeader};
use neue_core::duel::net::duel_mirror;
use neue_core::duel::net::duel_wire::{Look, Update, Wire};
use neue_core::duel::state::PileKind;
use neue_core::duel::text::command::{self, Parsed};
use neue_core::duel::text::spotlight::Mode;
use neue_core::kotlin;

use super::duels::Duels;
use crate::shell::App;

/// Why an open Deck shows backs: the host's app is of before it told.
const NOT_TOLD: &str =
    "The other player's app is older and does not tell what is in your Deck. It will once it is updated.";

/// What the host was told of it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Laid {
    #[default]
    Shut,
    Open,
    /// Open, and refused where no duel was on: the next table sent is one that is.
    Refused,
}

/// `OpenDeck`.
#[derive(Default)]
pub struct OpenDeck {
    /// Whether the host was told that it lies open.
    laid: Laid,
    /// What is in it, once the host has said; none in it where it tells nothing now.
    told: Option<Vec<i32>>,
    /// The table with what is in it.
    game: Option<DuelGame>,
    /// The host of a two-device table says that it tells: an older app does not.
    pub(super) tells: bool,
    /// That it does not was said, of the Deck as it lies open now.
    said: bool,
    /// A line that waits to be told what is in it.
    waits: Option<String>,
    /// Whether the line being typed asks for it: the line, the table it was read at, and the answer.
    asks: Option<(String, u64, bool)>,
    /// How often the table was sent.
    sent: u64,
}

impl OpenDeck {
    fn open(&self) -> bool {
        self.laid != Laid::Shut
    }

    /// The table as it is drawn while it lies open and was told; none otherwise.
    pub(super) fn game(&self) -> Option<&DuelGame> {
        self.game.as_ref()
    }

    /// `names`: what is in it, as moves made now are read by.
    pub(super) fn names(&self) -> Option<Vec<i32>> {
        self.told.clone()
    }
}

impl Duels {
    /// The table as the host sent it, and what is in the Deck when that lies open here.
    pub(super) fn told_of_the_deck(&mut self, w: &Update, header: &DuelHeader) {
        let deck = &mut self.net.deck;
        deck.sent = deck.sent.wrapping_add(1);
        // Told no more, though it lies open here: another duel, or a host that has forgotten it.
        let again = w.deck.is_none() && deck.open() && (deck.laid == Laid::Refused || deck.told.is_some());
        deck.told = w.deck.clone().filter(|_| deck.open());
        if again {
            deck.laid = Laid::Open;
        }
        let opened = |told: &Vec<i32>| duel_mirror::opened(&w.view, header, Some(told)).ok();
        deck.game = deck.told.as_ref().and_then(opened);
        if again {
            self.net.say(&Wire::Look(Look { open: true }));
        }
    }

    /// The host refused what was no move: where it was to tell what is in the Deck, that is asked again of the next duel, and a line
    /// that waited for it is let go, or it would be made there (B1291).
    pub(super) fn not_told(&mut self) {
        let deck = &mut self.net.deck;
        if deck.open() && deck.told.is_none() {
            (deck.laid, deck.waits) = (Laid::Refused, None);
        }
    }

    /// Another link: the host knows nothing of what lies open here, and is told again.
    pub(crate) fn looks_again(&mut self) {
        self.net.asks.back();
        if let Some(room) = &mut self.net.room {
            room.says_again();
        }
        if self.net.deck.open() {
            self.net.say(&Wire::Look(Look { open: true }));
        }
    }

    /// Whether a line typed by a guest names a card their own Deck may hold: it is read at the table with that Deck shut.
    fn asks_of_deck(&self, app: &App, line: &str) -> bool {
        let Some(g) = self.net.remote.as_ref().filter(|_| self.net.guest() && !self.watching()) else { return false };
        let parsed = command::parse(line, &g.state, self.bottom, &self.pool(app), g.header.seed, false);
        parsed.is_ok_and(|parsed: Parsed| duel_mirror::asks_of_deck(&parsed, self.my_seat()))
    }

    /// A line made that names a card in a Deck nobody has told of yet waits until that is told. Whether it does.
    pub(super) fn waits_for_the_deck(&mut self, app: &App, line: &str) -> bool {
        let deck = &self.net.deck;
        let waits = deck.told.is_none() && (deck.tells || self.in_room()) && self.asks_of_deck(app, line);
        if waits {
            self.net.deck.waits = Some(line.to_string());
        }
        waits
    }

    /// The host told whether this guest's own Deck lies open, by its pile or for a line that names a card in it; and a line that
    /// waited to be told what is there made. Whether the table changed.
    pub(crate) fn looks_in_the_deck(&mut self, app: &App) -> bool {
        if !self.net.guest() || self.watching() {
            return false;
        }
        let mut changed = false;
        if self.net.deck.told.is_some()
            && let Some(line) = self.net.deck.waits.take()
        {
            if self.run_line(app, &line).ok() {
                self.remember_line(&line);
            }
            changed = true;
        }
        let pile = self.strip == Some((self.my_seat(), PileKind::Deck));
        let open = pile || self.net.deck.waits.is_some() || self.line_asks(app);
        if !self.in_room() && !self.net.deck.tells {
            // Said once each time it is opened.
            if pile && !self.net.deck.said && self.net.remote.is_some() {
                self.problem = Some(NOT_TOLD.into());
                changed = true;
            }
            self.net.deck.said = pile;
            return changed;
        }
        if open == self.net.deck.open() {
            return changed;
        }
        let deck = &mut self.net.deck;
        (deck.told, deck.game) = (None, None);
        deck.laid = if open { Laid::Open } else { Laid::Shut };
        self.net.say(&Wire::Look(Look { open }));
        self.turned();
        true
    }

    /// Whether the line in the Spotlight asks for it.
    fn line_asks(&mut self, app: &App) -> bool {
        let typed = self.spot.open.as_ref().filter(|st| st.mode != Mode::Listening && st.mode != Mode::Answer);
        let Some(line) = typed.map(|st| st.text.clone()).filter(|line| !kotlin::is_blank(line)) else {
            self.net.deck.asks = None;
            return false;
        };
        let at = self.net.deck.sent;
        if let Some((was, then, asks)) = &self.net.deck.asks
            && (was, *then) == (&line, at)
        {
            return *asks;
        }
        let asks = self.asks_of_deck(app, &line);
        self.net.deck.asks = Some((line, at, asks));
        asks
    }
}
