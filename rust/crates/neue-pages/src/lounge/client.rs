//! One member's side of the Lounge (`LoungeClient.kt`): who they are, the Lounge as the host last sent it, where they sit,
//! their decks, and what was said. A friend's browser has one over its socket, and the app's own window one beside the host.
//! What is asked waits in [`Client::asks`] for whoever carries it. Sitting or watching at a room makes the duel page's table
//! that room's; leaving puts back what was there.

use std::collections::HashMap;

use neue_core::duel::lounge::lounge_match;
use neue_core::duel::lounge::lounge_wire::{
    Checked, Deck, DeckInfo, LoungeWire, Marked, Said, Seated, Siding, TalkEntry,
};
use neue_core::duel::lounge::rooms::{Lounge, Member, Room};
use neue_core::duel::record::duel_results;
use neue_core::model::card::Card;

use crate::faces::Corner;
use crate::pages::duel::duels::Duels;
use crate::pages::duel::room::Talk;
use crate::shell::App;

/// `SAID`: the lobby's and a room's words kept on screen.
const SAID: usize = 200;
/// `afterDuel`: what comes after a room's duel has ended.
pub(crate) const AFTER: &str = "End it in the room's page (Lobby) to play again.";
/// The same between two games of a match, for who plays it.
const SIDE: &str = "Side your deck in the lobby for the next game.";

/// `LoungeClient`.
#[derive(Debug, Default)]
#[allow(clippy::struct_excessive_bools)] // Facts of the page's side, each read alone.
pub struct Client {
    /// Who this member is, once let in.
    pub me: Option<String>,
    /// What they come back with; none for the host.
    pub token: Option<String>,
    /// The Lounge as it was last sent.
    pub lounge: Lounge,
    /// Where they sit.
    pub seated: Option<Seated>,
    /// Their decks.
    pub decks: Vec<DeckInfo>,
    /// A deck sent whole, to be edited.
    pub open_deck: Option<Deck>,
    /// The rules decks are checked by, in words.
    pub rules: String,
    /// What cards wear by those rules, by their own passcodes.
    marked: HashMap<i32, Corner>,
    /// The last check of a deck being edited.
    pub checked: Option<Checked>,
    /// Between a match's games: the deck to side from, until it is sided or the match is over.
    pub siding: Option<Siding>,
    /// What was said where this member is, the oldest first.
    pub said: Vec<Said>,
    /// The room's conversation with Ai, as this member may read it.
    pub talk: Vec<TalkEntry>,
    /// Whether Ai is answering in it.
    pub ai_thinking: bool,
    /// Its answer as far as it is written.
    pub ai_streaming: String,
    /// What was refused, until it is put away.
    pub problem: Option<String>,
    /// What became of a deck that was brought again, until something else is done.
    pub notice: Option<String>,
    /// Turned away for good, and why.
    pub rejected: Option<String>,
    /// The connection is gone, and being tried again: nothing said now would come to anyone.
    pub(super) away: bool,
    /// Whether the lobby has asked if the duel is left, and is not answered.
    pub leaving: bool,
    /// The duel at the room's table is over, and no game of a match is to follow: nothing is lost by leaving it.
    over: bool,
    asks: Vec<LoungeWire>,
}

/// Said of what cannot be done while the page has no connection.
pub(super) const AWAY: &str = "Not connected to the host's computer just now";
/// Said once something of the lobby's or a room's was pressed meanwhile.
const UNSENT: &str = ": nothing was sent. Press it again once it is back.";

fn corner(m: &Marked) -> Option<Corner> {
    let copies = m.copies.and_then(|copies| usize::try_from(copies).ok());
    m.points.map(Corner::Points).or(copies.map(Corner::Limit))
}

impl Client {
    /// Whether nothing can be sent just now, which whoever pressed is told.
    pub(super) fn waits(&mut self) -> bool {
        if self.away {
            self.problem = Some(format!("{AWAY}{UNSENT}"));
        }
        self.away
    }

    /// The connection is back, and what was said of its being gone is put away.
    pub(super) fn is_back(&mut self) {
        self.away = false;
        self.problem.take_if(|why| why.starts_with(AWAY));
    }

    /// What `card` wears in its corner by the rules the host plays by.
    pub fn wears(&self, card: &Card) -> Option<Corner> {
        self.marked.get(&card.id.0).copied()
    }

    /// This member, as the Lounge has them.
    pub fn member(&self) -> Option<&Member> {
        self.lounge.member(self.me.as_deref()?)
    }

    /// The room they are in.
    pub fn room(&self) -> Option<&Room> {
        self.lounge.room(self.member()?.room.as_deref())
    }

    /// What this member is asked before they leave the duel they are in.
    pub fn asks_first(&self) -> Option<&'static str> {
        self.room()?.leaving(self.me.as_deref()?).filter(|_| !self.over)
    }

    /// The room where this member sits in a duel, or between a match's games: a seat that waits for them.
    pub(crate) fn dueling(&self) -> Option<String> {
        let room = self.room().filter(|room| room.playing || room.siding())?;
        room.seated(self.me.as_deref()?).map(|_| room.id.clone())
    }

    /// Something asked of the Lounge.
    pub fn ask(&mut self, wire: LoungeWire) {
        self.asks.push(wire);
    }

    /// What is asked, to be carried there, the table's own moves among it.
    pub(crate) fn asks(&mut self, app: &App, duels: &mut Duels) -> Vec<LoungeWire> {
        let mut asks = std::mem::take(&mut self.asks);
        asks.extend(duels.asks_of_room(app));
        asks
    }

    /// `hear(w)`: what the Lounge sent.
    pub(crate) fn hear(&mut self, app: &App, duels: &mut Duels, wire: LoungeWire) {
        match wire {
            LoungeWire::Welcome(w) => {
                self.me = Some(w.you);
                self.token = Some(w.token).filter(|token| !token.is_empty());
                self.rejected = None;
            }
            LoungeWire::State(w) => {
                self.lounge = w.lounge;
                // A question about a duel that is over is not asked of the next one.
                self.leaving &= self.asks_first().is_some();
                // Sided, or the match over or given up: nothing is left to side.
                let sides = self.siding.as_ref().zip(self.room()).is_some_and(|(siding, room)| {
                    let seat = self.me.as_deref().and_then(|me| room.seated(me));
                    let sided = |seat: usize| room.score.as_ref().and_then(|m| m.sided.get(seat).copied());
                    siding.room == room.id && room.siding() && seat.and_then(sided) == Some(false)
                });
                if !sides {
                    self.siding = None;
                }
                self.room_is(duels);
            }
            LoungeWire::Siding(w) => {
                self.siding = Some(w);
                self.room_is(duels);
            }
            LoungeWire::Checked(w) => {
                self.rules.clone_from(&w.rules);
                self.checked = Some(w);
            }
            LoungeWire::Seated(w) => self.sits(duels, &w),
            LoungeWire::Table(w) => {
                duels.hears_room(app, w.wire);
                self.room_is(duels);
            }
            LoungeWire::Refused(w) => (self.problem, self.notice) = (Some(w.reason), None),
            LoungeWire::Rejected(w) => self.rejected = Some(w.reason),
            // What is said where this member is: a room's lines, or the lobby's.
            LoungeWire::Said(w) if self.member().is_some_and(|m| m.room == w.room) => {
                self.said.push(w);
                let over = self.said.len().saturating_sub(SAID);
                self.said.drain(..over);
                self.room_is(duels);
            }
            LoungeWire::Chat(w) => {
                self.said = w.lines;
                self.room_is(duels);
            }
            LoungeWire::DeckList(w) => {
                (self.decks, self.rules) = (w.decks, w.rules);
                if let Some(marked) = w.marked {
                    self.marked = marked.iter().filter_map(|m| Some((m.card, corner(m)?))).collect();
                }
            }
            LoungeWire::Deck(mut w) => {
                self.notice = w.said.take();
                self.open_deck = Some(w);
            }
            LoungeWire::Talk(w) if self.member().is_some_and(|m| m.room.as_ref() == Some(&w.room)) => {
                (self.talk, self.ai_thinking) = (w.entries, w.thinking);
                self.ai_streaming = w.streaming.unwrap_or_default();
                self.room_is(duels);
            }
            _ => {}
        }
    }

    /// `sitAt(w)`: the duel page's table is the room's from now on, or no room's any more.
    fn sits(&mut self, duels: &mut Duels, w: &Seated) {
        let was = self.seated.replace(w.clone());
        // Another room, another conversation.
        if was.as_ref().is_none_or(|was| was.room != w.room) {
            (self.talk, self.ai_thinking, self.ai_streaming) = (Vec::new(), false, String::new());
        }
        if w.room.is_none() {
            return duels.leaves_room();
        }
        let same = was.is_some_and(|was| was.room == w.room && was.seat == w.seat);
        if same && duels.in_room() {
            // The host has forgotten this page's side of the table: a connection that came back.
            duels.looks_again();
        } else {
            let name = self.room().map(|room| room.name.clone()).unwrap_or_default();
            duels.enters_room(w.seat, &name);
        }
        self.room_is(duels);
    }

    /// The room's name, its words and what follows its duel, for the table's bar and log.
    fn room_is(&mut self, duels: &mut Duels) {
        let in_match = self.room().and_then(|r| r.score.as_ref()).is_some_and(|m| m.best_of > 1 && !m.over());
        self.over = !in_match && duels.in_room() && duels.state().is_some_and(|s| duel_results::ending(s).is_some());
        let Some(room) = self.room() else { return };
        duels.room_talks(room.ai.then(|| Talk::of(&self.talk, self.ai_thinking, &self.ai_streaming)));
        let absent = self.me.as_deref().and_then(|me| room.absent(me)).filter(|_| !self.over);
        // By the name of whoever holds the seat now: seats are swapped, and taken, in a duel dealt to others.
        let nobody =
            if self.me.as_deref().and_then(|me| room.seated(me)).is_some() { "The other player" } else { "A player" };
        let absent = absent.map(|(seat, why)| {
            let held = room.seats.get(seat).and_then(|s| self.lounge.member(s.member.as_deref()?));
            format!("{} {why}", held.map_or(nobody, |m| m.nick.as_str()))
        });
        let said = self.said.iter().map(|s| (s.at, format!("{}: {}", s.nick, s.text))).collect();
        // Its End is the players' to press, not who watches'.
        let after = if in_match { self.siding.is_some().then_some(SIDE) } else { Some(AFTER) };
        let after = after.filter(|_| !duels.watching());
        let score = room.score.as_ref().filter(|m| m.best_of > 1 && m.over() && duels.state().is_some());
        let names = room.seats.iter().map(|seat| self.lounge.member(seat.member.as_deref()?).map(|m| m.nick.clone()));
        let names: Vec<String> = names.map(|name| name.unwrap_or_else(|| "Ai".to_string())).collect();
        let won = score.map(|m| format!("{}.", lounge_match::words(m, &names)));
        duels.room_is(&room.name, said, (after, won), self.asks_first(), absent);
    }

    /// `lost()`: the connection went: the table is let go of, and nobody is seated until welcomed again.
    pub(crate) fn lost(&mut self, duels: &mut Duels) {
        duels.leaves_room();
        self.seated = None;
        self.asks = Vec::new();
    }
}
