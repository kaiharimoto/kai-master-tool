//! Two players over the local network (`DuelNetTable.kt`): the duel is the host's, who alone holds its log, and the guest is
//! sent the table as its own seat sees it and asks for its moves. The guest's table is drawn from that view and nothing else.
//!
//! The socket is not the pages' to open: the app hands the ways to in ([`table_over`]), and what they tell comes down one
//! channel, each word with the number of the link it came by, so a link let go of is heard no more. It is heard whatever page
//! is on show ([`hear`]), since the other player's moves do not wait for this one to look.

use std::any::Any;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::battle_sent::BattleSent;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::net::asked::{self, Asked};
use neue_core::duel::net::duel_host::{self, How, LOOKS};
use neue_core::duel::net::duel_mirror;
use neue_core::duel::net::duel_wire::{
    self, Hello, Intent, Line, Refused, Rejected, SetWindows, TakeBack, Update, Welcome, Wire,
};
use neue_core::duel::net::hello_gate::HelloGate;
use neue_core::duel::net::net_match::{self, Brought};
use neue_core::duel::net::net_replay;
use neue_core::duel::net::pair_code::{self, Table};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::record::duel_results;
use neue_core::duel::state::{Attack, PileKind};
use neue_core::kotlin;

use super::duels::Duels;
use super::look;
use super::net_again::Again;
use super::net_games::{self, Games};
use super::open_deck::OpenDeck;
use super::replays::InItsPlace;
use super::room::{ROOMS_OWN, Room};
use super::setup;
use super::store::Kept;
use crate::shell::App;
use crate::work::{Came, Work};

/// What holds a table open: let go of, it closes.
type Holds = Box<dyn Any>;
/// A connection not yet spoken on: what it is, only the network knows.
type Socket = Box<dyn Any + Send>;
/// What a table's guests are handed to: each one's connection and address, or why no more will come.
type Guests = Box<dyn FnMut(Result<(Socket, String), String>) + Send>;
/// What a link is heard by: a message, or its end and why.
type Hears = Box<dyn FnMut(Result<String, String>) + Send>;
/// What a link is told: a message, or none, which closes it.
type Says = Box<dyn Fn(Option<String>)>;

/// A table open: this device's address, the port, and what holds it open.
type Open = (String, u16, Holds);

/// The ways to the network, as the app has them (`neue_net::table`).
#[derive(Clone, Copy)]
pub struct Network {
    /// This device opened to its network: its address, its port and what holds it open; none where there is no network.
    /// On the port given where there is one and it is free.
    pub open: fn(Guests, Option<u16>) -> Result<Option<Open>, String>,
    /// A connection to an address and a port.
    pub dial: fn(&str, u16) -> Result<Socket, String>,
    /// A connection heard and spoken to as a link.
    pub talk: fn(Socket, Hears) -> Result<Says, String>,
}

/// From now on tables may be opened and joined over `network`.
pub fn table_over(app: &mut App, network: Network) {
    app.with(|duels: &mut Duels, _| duels.net.network = Some(network));
}

/// What of the network is told and not heard yet: past this a link waits, and reads nothing more.
const WAITING: usize = 16;
/// How much is heard at a time, before the window is drawn again.
const AT_ONCE: usize = 32;
/// `DuelNet.HELLO_MS`: how long a device that found the table has to give its code.
const HELLO: Duration = Duration::from_secs(10);
/// How long something asked waits before it is said to be on its way.
const SLOW_MS: i64 = 2_000;
/// Why whoever is at the seat, or at the door, is turned away.
const SILENT: &str = "The table heard nothing. Join again with its code.";
const TAKEN: &str = "A duel is in play at this table.";
const NOT_READY: &str = "The table is not ready for a duel yet. Ask whose it is, and join again.";
const NO_CODE: &str = "The code is not this table's.";
const ELSEWHERE: &str = "This seat was taken up again from elsewhere.";
/// What whoever only watches a room is told, as they press what is a player's.
pub(super) const WATCHING: &str = "You are watching: sit down to play";
/// `TableNet.OTHERS`: said as a duel of one's own is dealt, or played on from a replay, at a table of others.
pub const OTHERS: &str =
    "You are at a table with other people. Leave it first, in the Table menu, and then deal your own.";
/// `TableNet.THEIRS_TO_KEEP`: why a guest keeps no replay.
pub const THEIRS_TO_KEEP: &str = "This duel's log is with whoever hosts the table: it is kept there, not here.";
/// The header of a guest's table, which has no log of its own.
const REMOTE: &str = "remote";

/// `NetRole`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// The table is this device's, at seat 0.
    Host,
    /// It is the other player's, this one at seat 1.
    Guest,
}

/// Something told by a thread of the network's.
enum Told {
    /// A guest at the door, or why no more will come.
    Guest(Result<(Socket, String), String>),
    /// A message, read where it arrived: one of eight megabytes would hold the window. None for what is no message; or a
    /// link's end.
    Message(Result<Option<Box<Wire>>, String>),
    /// Whoever is on the link has had its time to say who it is.
    Late,
}

/// A table being looked for: the code's, and who sits down at it.
struct Joining {
    work: Work<Result<Socket, String>>,
    table: Table,
}

/// `DuelNet`: a table over the network, as this player has it.
#[allow(clippy::struct_excessive_bools)] // Kotlin's own flags, each read alone.
pub struct Net {
    /// Which side of it this one is; none at a table of this screen's alone.
    pub role: Option<Role>,
    /// How it stands, in words.
    pub status: Option<String>,
    /// The code the host shares.
    pub code: Option<String>,
    /// The other player's name.
    pub peer: Option<String>,
    /// The guest's table: the host's duel as its seat sees it, made again from every update.
    pub remote: Option<DuelGame>,
    /// This guest's own Deck, when it lies open here.
    pub(super) deck: OpenDeck,
    /// The attack whose arrow stands on the host's table (`OpenDeck.attack`).
    pub(super) attack: Option<Attack>,
    /// At a room's table, what the last attack comes to until it is done.
    pub(super) battle: Option<BattleSent>,
    /// The guest has theirs open on their screen, and is told what is in it.
    guest_looks: bool,
    /// The log as the guest was sent it.
    pub lines: Vec<Line>,
    /// Who a response window waits on, as the guest was told.
    pub remote_waiting: Option<i32>,
    /// A seat asking to take back its last move, for the other player to answer.
    pub asked: Option<i32>,
    /// The next move goes ahead though a response window waits.
    pub force_next: bool,
    /// The other player's device was there, and is not now.
    pub gone: bool,
    network: Option<Network>,
    /// Numbers nobody can tell beforehand, which a duel and its code are made from.
    pub chance: fn() -> u64,
    tells: SyncSender<(u64, Told)>,
    told: Receiver<(u64, Told)>,
    /// The last number given to a table or a link.
    number: u64,
    /// The table open on this device: its number, its secret and what holds it open.
    table: Option<(u64, i32, Holds)>,
    link: Option<(u64, Says)>,
    /// Somebody at the door while the link is taken, and its address: heard no further than what it says first
    /// ([`Duels::at_the_door`]).
    door: Option<(u64, Says, String)>,
    /// Whoever is on the link gave the table's code: until then nothing is sent there, and nothing it asks is done.
    greeted: bool,
    /// The address of the device on the link, which its wrong codes are counted under.
    from: String,
    /// Wrong codes by address, for as long as the app is open: another table forgives none.
    gate: HelloGate,
    joining: Option<Joining>,
    pub(super) host_seat: Option<SeatSetup>,
    pub(super) guest_windows: String,
    /// What the host was last told of this guest's own.
    told_windows: String,
    pub(super) guest_token: Option<String>,
    /// How the guest came, until anything is heard from it: its welcome, with its token, may have gone with the line.
    unheard: Option<Hello>,
    /// The duel the guest's token sits in: it is never a seat at another.
    pub(super) guest_duel: Option<String>,
    /// This guest's own, and the secret of the table it joined.
    token: Option<String>,
    joined: Option<i32>,
    sent_to: usize,
    /// What this guest asked and was not answered.
    pub(super) asks: Asked,
    /// The guest's last move that was answered, made or refused, on this link.
    heard: i32,
    host_asked: bool,
    /// How many moves were taken back: what the host has counted, or what the guest has heard with the table it shows.
    taken: Option<i32>,
    /// The guest's own duel is being dealt: not another one put in its place.
    dealing: bool,
    /// The two sat down: New duel has done its work.
    sat: bool,
    /// The guest has just taken its seat, and has not seen the table yet.
    arrived: bool,
    /// Since when the table waits on this player, as long as its bar is on the page.
    /// Which window it is, and since when; no time yet for one that nobody has seen.
    waits_since: Option<(i32, Option<i64>)>,
    /// Since when something asked of the host has not been answered, and whether that is said by now.
    unanswered: Option<(i64, bool)>,
    /// `window`: another number for another window that a guest is told of: its time to be answered is its own.
    window: i32,
    /// The table that was open as this app ended, where there was one.
    pub(super) again: Again,
    /// The games of this table, one after another.
    pub(super) games: Games,
    /// The Lounge's room it is, when it is one: what is said to the host goes to the Lounge.
    pub(super) room: Option<Box<Room>>,
}

impl Default for Net {
    fn default() -> Self {
        let (tells, told) = sync_channel(WAITING);
        Net {
            role: None,
            status: None,
            code: None,
            peer: None,
            remote: None,
            deck: OpenDeck::default(),
            attack: None,
            battle: None,
            guest_looks: false,
            lines: Vec::new(),
            remote_waiting: None,
            asked: None,
            force_next: false,
            gone: false,
            network: None,
            chance,
            tells,
            told,
            number: 0,
            table: None,
            link: None,
            door: None,
            greeted: false,
            from: String::new(),
            gate: HelloGate::default(),
            joining: None,
            host_seat: None,
            guest_windows: duel_wire::ACTIVATIONS.to_string(),
            told_windows: String::new(),
            guest_token: None,
            unheard: None,
            guest_duel: None,
            token: None,
            joined: None,
            sent_to: 0,
            asks: Asked::default(),
            heard: 0,
            host_asked: false,
            taken: None,
            dealing: false,
            sat: false,
            arrived: false,
            waits_since: None,
            unanswered: None,
            window: 0,
            again: Again::Nothing,
            games: Games::default(),
            room: None,
        }
    }
}

impl Net {
    /// Whether it is the guest's side.
    pub fn guest(&self) -> bool {
        self.role == Some(Role::Guest)
    }

    /// Whether the other player is at the table and on the line.
    pub(super) fn there(&self) -> bool {
        self.link.is_some() && self.greeted && !self.gone
    }

    /// Whether this guest has just taken its seat, and sees the table for the first time.
    pub(super) fn arriving(&self) -> bool {
        self.arrived
    }

    /// The other player, as words name them.
    pub fn them(&self) -> &str {
        self.peer.as_deref().unwrap_or("The other player")
    }

    pub(super) fn say(&mut self, wire: &Wire) {
        if let Some(room) = &mut self.room {
            return room.asks(wire.clone());
        }
        if let Some((_, says)) = &self.link {
            tell(says, wire);
        }
    }

    /// The link let go of, with a last word on it.
    fn hang_up(&mut self, last: Option<&Wire>) {
        if let Some(wire) = last {
            self.say(wire);
        }
        if let Some((_, says)) = self.link.take() {
            says(None);
        }
    }

    fn next_number(&mut self) -> u64 {
        self.number += 1;
        self.number
    }

    /// This device opened to its network for one guest, and its code; `as_before` on the port and with the secret it had.
    pub(super) fn opens(&mut self, app: &App, as_before: Option<(i32, i32)>) -> Option<String> {
        let network = self.network?;
        let (number, mut tell) = self.teller(app);
        let drawn = i32::try_from((self.chance)() % 65_535).unwrap_or(0) + 1;
        let secret = as_before.map_or(drawn, |(_, secret)| secret);
        let port = as_before.and_then(|(port, _)| u16::try_from(port).ok());
        let (host, port, holds) = (network.open)(Box::new(move |came| tell(Told::Guest(came))), port).ok().flatten()?;
        let code = pair_code::encode(&Table { host, port: i32::from(port), secret })?;
        self.table = Some((number, secret, holds));
        Some(code)
    }

    /// What a thread tells with: the number it goes under, and the window woken for it.
    fn teller(&mut self, app: &App) -> (u64, impl FnMut(Told) + Send + 'static) {
        let number = self.next_number();
        let (tells, waker) = (self.tells.clone(), app.waker.clone());
        let tell = move |told| {
            if tells.send((number, told)).is_ok() {
                waker.wake();
            }
        };
        (number, tell)
    }

    /// A socket made a link, heard from now on.
    fn heard_from(&mut self, app: &App, socket: Socket) -> Result<(u64, Says), String> {
        let network = self.network.ok_or("There is no network here")?;
        let (number, mut tell) = self.teller(app);
        let says = (network.talk)(
            socket,
            Box::new(move |message| {
                tell(Told::Message(message.map(|text| duel_wire::decode(&text).map(Box::new))));
            }),
        )?;
        Ok((number, says))
    }

    /// The link the table has from now on: whoever is on it has not given its code.
    fn sits(&mut self, link: (u64, Says)) {
        self.link = Some(link);
        self.greeted = false;
        self.gone = false;
    }
}

/// `wire` said on a link.
fn tell(says: &Says, wire: &Wire) {
    if let Ok(text) = duel_wire::encode(wire) {
        says(Some(text));
    }
}

/// A seat as its deck was brought to the table, whatever was sided since.
pub(super) fn brings(seat: &SeatSetup, brought: &Brought) -> SeatSetup {
    SeatSetup { main: brought.main.clone(), extra: brought.extra.clone(), ..seat.clone() }
}

fn rejected(reason: impl Into<String>) -> Wire {
    Wire::Rejected(Rejected { reason: reason.into() })
}

impl Net {
    /// The one seat, and the place at its door, are not held by a device that never says who it is: told of [`HELLO`] after
    /// it came.
    fn lets_go(&self, app: &App, number: u64) -> Result<(), String> {
        let (tells, waker) = (self.tells.clone(), app.waker.clone());
        let wait = move || {
            thread::sleep(HELLO);
            if tells.send((number, Told::Late)).is_ok() {
                waker.wake();
            }
        };
        thread::Builder::new().name("a guest's hello".into()).spawn(wait).map(drop).map_err(|why| why.to_string())
    }
}

/// Numbers nobody can tell beforehand: the standard library's hasher, which the system's own chance keys.
fn chance() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_i64(crate::library::now());
    hasher.finish()
}

/// `tokenPath`: a guest's token, kept by the table's secret, so an app that starts again comes back by it.
fn token_path(secret: i32) -> String {
    format!("net/seat-{secret}.txt")
}

/// What the network told, whatever page is on show. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if app.held::<Duels>().is_none() {
        return false;
    }
    let (heard, sat) = app.with(|duels: &mut Duels, app| {
        let heard = duels.hear_the_network(app);
        if heard {
            for words in duels.unsaid.drain(..).chain(duels.problem.take()) {
                app.note(words);
            }
            // The other's move may be the one that ended it.
            duels.look_at_the_end(app);
        }
        (heard, std::mem::take(&mut duels.net.sat))
    });
    if sat {
        setup::put_away(app);
    }
    heard
}

impl Duels {
    /// Whether the table is one of two devices'.
    pub fn networked(&self) -> bool {
        self.net.role.is_some()
    }

    /// `networked`: what is shown is two people's. A replay read while a table that was left lies under it is this screen's.
    pub fn between_two(&self) -> bool {
        self.networked() && !(self.left() && self.replay.is_some())
    }

    /// `playedOver()`: the duel on the table, when it was played over a network and is no what-if of one.
    fn played_over(&self) -> Option<&DuelGame> {
        self.game.as_ref().filter(|g| self.origin.is_none() && net_replay::networked(g))
    }

    /// `left`: the duel on the table was played over a network and that table was left: it stays as this seat saw it, and no
    /// move is made.
    pub fn left(&self) -> bool {
        self.net.role == Some(Role::Host)
            && self.played_over().is_some_and(|g| self.net.guest_duel.as_ref() != Some(&g.header.id))
    }

    /// `canLeave`: whether there is a table to leave: not one that was left, unless another is open and waits for someone.
    pub fn can_leave(&self) -> bool {
        !self.left() || self.net.table.is_some()
    }

    /// `holdsTheScreen`: whether a table with another device needs this screen on (B1340): a phone put to sleep by its own
    /// timeout, while the other player thinks or has yet to come, lets go of the table for both. Not once the game has ended, or
    /// the table was left.
    pub fn holds_the_screen(&self) -> bool {
        let (open, duel) = match self.net.role {
            Some(Role::Host) => (self.can_leave(), self.game.as_ref()),
            Some(Role::Guest) => (!self.net.gone, self.net.remote.as_ref()),
            None => (false, None),
        };
        // A table still waited at has the duel before it lying under it.
        let waits = self.net.peer.is_none() || self.left();
        open && (waits || self.waits_with_somebody() || duel.is_none_or(|g| duel_results::ending(&g.state).is_none()))
    }

    /// `readBack()`: a duel played over a network stays at the host's seat when its table is left, and when it is read back from
    /// its file: it holds the other player's hidden cards, and this screen alone would turn them face-up.
    pub(super) fn read_back(&mut self) {
        if self.net.role.is_some() {
            return;
        }
        let Some(g) = self.played_over() else { return };
        let peer = g.header.seats.get(1).map(|s| s.name.clone());
        self.net.role = Some(Role::Host);
        self.net.peer = peer;
        self.net.status = Some("You left this table".into());
        self.net.gone = true;
        self.bottom = 0;
        self.turned();
    }

    /// `dealt()`: another duel on the table: the one a guest sat in is left, and they are told. One still waited for goes on
    /// waiting.
    pub(super) fn dealt(&mut self) {
        let hosts = self.net.role == Some(Role::Host);
        if hosts && !self.net.dealing && (self.net.guest_duel.is_some() || self.net.table.is_none()) {
            self.leave_table();
        }
    }

    /// `netWords`: who the table is with, and whether they are there.
    pub(super) fn who_is_there(&self) -> String {
        match self.net.peer.as_deref() {
            None => "Online \u{b7} waiting".to_string(),
            Some(peer) if self.left() => format!("You left \u{b7} {peer}"),
            Some(peer) if self.net.gone => format!("{peer} left"),
            Some(peer) => {
                let stands = self.match_words().map(|words| format!(" \u{b7} {words}")).unwrap_or_default();
                format!("Online \u{b7} {peer}{stands}")
            }
        }
    }

    /// The other player is gone: said over the page too, since the table's own row is not on a desk's.
    fn says(&mut self, words: String) {
        self.net.gone = true;
        self.net.status = Some(words.clone());
        self.problem = Some(words);
    }

    /// `mySeat`: this player's seat at it: the host sits at 0, the guest at 1.
    pub fn my_seat(&self) -> i32 {
        self.net.room.as_ref().map_or(i32::from(self.net.guest()), |room| room.seat().unwrap_or(0))
    }

    /// `waitingFor`: whose answer the table waits on.
    pub fn waiting_for(&self) -> Option<i32> {
        match self.net.role? {
            // Nothing waits on a watcher.
            Role::Guest if self.watching() => None,
            Role::Guest => self.net.remote_waiting,
            Role::Host if self.left() => None,
            Role::Host => self.game.as_ref()?.state.window.as_ref().map(|w| w.responder),
        }
    }

    /// `dragActor()`: the seat a drag acts as, where it is another than the card's: a guest's.
    pub fn drag_actor(&self) -> Option<i32> {
        (self.net.guest() && !self.watching()).then(|| self.my_seat())
    }

    /// The duel two devices are playing: the guest's mirror of it, else the one in play.
    fn live(&self) -> Option<&DuelGame> {
        if self.net.guest() { self.net.remote.as_ref() } else { self.game.as_ref() }
    }

    /// `keepRefusal`: why the duel in play may not be kept as a replay now. A guest has no log of it to keep: the duel in play
    /// here is another, left under that table.
    pub fn keep_refusal(&self) -> Option<&'static str> {
        let hidden = self.hides_its_games().then_some(net_games::TWO_PEOPLES);
        hidden
            .or_else(|| net_replay::keep_refusal(self.networked(), self.live().map(|g| &*g.state)))
            .or_else(|| self.net.guest().then_some(THEIRS_TO_KEEP))
    }

    /// `reviewRefusal(record)`.
    pub(super) fn review_refusal(&self, header: &DuelHeader) -> Option<&'static str> {
        net_replay::review_refusal(self.networked(), self.live(), header)
    }

    // ---- the host's side

    /// `host(mine)`: a table opened on the local network, its code to share.
    pub(super) fn host(&mut self, app: &App, mine: SeatSetup, side: Vec<i32>) {
        if self.in_room() {
            self.problem = Some(ROOMS_OWN.into());
            return;
        }
        self.leave_table();
        self.net.role = Some(Role::Host);
        self.net.peer = None;
        self.net.gone = false;
        self.net.host_seat = Some(mine.clone());
        self.net.games.sits(mine, side);
        self.bottom = 0;
        if self.net.network.is_none() {
            self.problem = Some("There is no network here to open a table on".into());
            return self.leave_table();
        }
        if let Some(code) = self.net.opens(app, None) {
            self.net.code = Some(code);
            self.net.status = Some("Waiting for someone to join".into());
        } else {
            self.problem = Some("No local network to open a table on. Join the same Wi-Fi as the other player.".into());
            self.leave_table();
        }
    }

    fn guest_arrived(&mut self, app: &App, came: Result<(Socket, String), String>) {
        match came {
            // There is one seat across the table, and one place at its door: whoever else comes is let go of.
            Ok(_) if self.net.link.is_some() && self.net.door.is_some() => {}
            Ok((socket, from)) => {
                let let_in = self.net.heard_from(app, socket).and_then(|(number, says)| {
                    if self.net.link.is_none() {
                        self.net.from = from;
                        self.net.sits((number, says));
                    } else {
                        self.net.door = Some((number, says, from));
                    }
                    self.net.lets_go(app, number)
                });
                if let Err(why) = let_in {
                    self.unsaid.push(format!("A player could not be let in: {why}"));
                }
            }
            Err(why) => self.unsaid.push(format!("Nobody else can join this table: {why}")),
        }
    }

    /// What the device at the door says first. The guest itself comes back this way while its old link still stands: it joined
    /// again before its goodbye was heard, or its network ended with none. The seat is its token's, so the old link is let go
    /// of. A link that has not given the code holds no seat, and gives way to one that has. Nobody else is let in.
    fn at_the_door(&mut self, app: &App, wire: &Wire) {
        let Some((number, says, from)) = self.net.door.take() else { return };
        let Some((_, secret, _)) = &self.net.table else { return says(None) };
        let secret = *secret;
        let why = if let Wire::Hello(hello) = wire {
            let sits = self.net.link.is_none() || !self.net.greeted || self.is_the_guest(hello);
            let at = self.now();
            self.net.gate.judge(hello, secret, &from, at).or_else(|| (!sits).then(|| TAKEN.to_string()))
        } else {
            Some(NO_CODE.to_string())
        };
        if let Some(why) = why {
            tell(&says, &rejected(why));
            return says(None);
        }
        self.net.hang_up(Some(&rejected(ELSEWHERE)));
        self.net.from = from;
        self.net.sits((number, says));
        self.host_hears(app, wire);
    }

    /// Whether a device holds the token of the seat at the duel in play here.
    fn is_the_guest(&self, hello: &Hello) -> bool {
        let duel = self.game.as_ref().map(|g| &g.header.id);
        let seated = self.net.guest_token.is_some() && duel.is_some() && duel == self.net.guest_duel.as_ref();
        seated && hello.token == self.net.guest_token
    }

    /// Whether it is the guest of the duel in play here come back with no token, since the line went as its welcome was on the way: the
    /// very same name and deck, and nothing heard from the seat yet. Only once the link it came on has ended.
    fn never_had_its_token(&self, hello: &Hello) -> bool {
        let same = |was: &Hello| *was == Hello { windows: was.windows.clone(), ..hello.clone() };
        hello.token.is_none() && self.net.unheard.as_ref().is_some_and(same)
    }

    fn host_hears(&mut self, app: &App, wire: &Wire) {
        if self.net.greeted && !matches!(wire, Wire::Hello(_)) {
            self.net.unheard = None;
        }
        match wire {
            Wire::Hello(hello) => self.greet(app, hello),
            _ if !self.net.greeted => {
                self.net.hang_up(Some(&rejected(NO_CODE)));
            }
            Wire::Intent(intent) => {
                if let Err(reason) = self.guest_moves(app, intent) {
                    self.net.say(&Wire::Refused(Refused { seq: intent.seq, reason }));
                }
            }
            // What is about the game before is not about this one.
            Wire::TakeBack(said) if !self.net.games.is_on(said.game) => {
                if said.ask {
                    self.net.say(&Wire::Refused(Refused { seq: 0, reason: duel_host::MOVED_ON.into() }));
                }
            }
            Wire::TakeBack(asked) if asked.ask => {
                let Some(g) = self.game.as_ref().filter(|g| self.is_theirs(g)) else { return };
                if look::behind(g) {
                    self.net.say(&Wire::Refused(Refused { seq: 0, reason: look::BEHIND.into() }));
                } else if asked.taken.is_some_and(|heard| heard < self.net.taken.unwrap_or(0)) {
                    // Asked again on another link while the first was being answered: that move is back already.
                } else {
                    self.net.asked = Some(1);
                }
            }
            // Honoured only as the answer to the host's own ask.
            Wire::TakeBack(answer) if answer.yes => {
                if std::mem::take(&mut self.net.host_asked) {
                    self.take_back(app, 0);
                }
            }
            Wire::TakeBack(_) => {
                self.net.host_asked = false;
                let them = self.net.peer.as_deref().unwrap_or("They");
                self.problem = Some(format!("{them} would rather you did not take it back"));
            }
            Wire::Next(next) => self.guest_ready(app, next),
            Wire::Played(played) => self.hears_played(played),
            // Said again, it is nothing.
            Wire::SetWindows(set) if set.windows == self.net.guest_windows => {}
            Wire::SetWindows(set) => {
                self.net.guest_windows.clone_from(&set.windows);
                self.keeps_the_table();
            }
            Wire::Look(look) if look.open == self.net.guest_looks => {}
            Wire::Look(look) => {
                self.net.guest_looks = look.open;
                self.send_update(app, self.net.host_asked.then_some(0));
            }
            Wire::Bye => {
                self.says(format!("{} left the table.", self.net.them()));
                self.net.hang_up(None);
            }
            _ => {}
        }
    }

    /// A guest at the table: turned away, sat down, or back at the seat it had, by its token.
    fn greet(&mut self, app: &App, hello: &Hello) {
        let Some((_, secret, _)) = &self.net.table else { return };
        if let Some(reason) = self.net.gate.judge(hello, *secret, &self.net.from, self.now()) {
            return self.net.hang_up(Some(&rejected(reason)));
        }
        // Never a new deal over a duel a guest is in.
        let duel = self.game.as_ref().map(|g| g.header.id.clone());
        let seated = self.net.guest_token.is_some() && duel.is_some() && duel == self.net.guest_duel;
        let by_token = self.is_the_guest(hello);
        let back = by_token || seated && self.never_had_its_token(hello);
        if seated && !back {
            return self.net.hang_up(Some(&rejected(TAKEN)));
        }
        if !back && !self.makes_way(app, InItsPlace::Later) {
            return self.net.hang_up(Some(&rejected(NOT_READY)));
        }
        self.net.greeted = true;
        self.net.guest_windows.clone_from(&hello.windows);
        if by_token {
            self.net.unheard = None;
        }
        // Back at a seat it had, it is called as it was: the host's name there is the duel's.
        let dealt = self.game.as_ref().filter(|_| back).and_then(|g| g.header.seats.first());
        let host = dealt.or(self.net.host_seat.as_ref()).map(|seat| seat.name.clone()).unwrap_or_default();
        let guest = duel_host::guest_seat(&Hello {
            name: net_match::guest_name(&host, &net_match::plain(&hello.name)),
            deck_name: net_match::plain(&hello.deck_name),
            ..hello.clone()
        });
        let peer = guest.name.clone();
        if !back {
            let Some(mine) = self.net.host_seat.clone() else { return };
            let at = self.now();
            self.net.guest_token = Some(crate::library::new_id());
            self.net.unheard = Some(hello.clone());
            self.net.games.meets(&guest, hello.side.as_deref());
            let header = DuelHeader {
                id: net_replay::id(at),
                seed: (self.net.chance)().cast_signed(),
                seats: vec![mine, guest],
                created: at,
                opening_roll: app.settings().duel.opening_roll,
                ..DuelHeader::default()
            };
            self.net.dealing = true;
            self.start(app, &header);
            self.net.dealing = false;
            self.net.guest_duel = self.game.as_ref().map(|g| g.header.id.clone());
        }
        self.net.status = Some(format!("Playing {peer} over the network"));
        self.net.peer = Some(peer);
        self.net.sat = true;
        self.net.again = Again::Nothing;
        self.keeps_the_table();
        self.net.sent_to = 0;
        self.net.heard = 0;
        self.net.guest_looks = false;
        let host_name = self.net.host_seat.as_ref().map(|s| s.name.clone()).unwrap_or_default();
        let token = self.net.guest_token.clone().unwrap_or_default();
        self.net.say(&Wire::Welcome(Welcome { seat: 1, token, host_name, proto: duel_wire::PROTO, looks: true }));
        // Both were ready, and only the line was down.
        if !self.next_game(app) {
            self.send_update(app, None);
        }
    }

    /// The guest's moves made, or why not.
    fn guest_moves(&mut self, app: &App, intent: &Intent) -> Result<(), String> {
        self.net.heard = intent.seq;
        let Some(g) = &self.game else { return Ok(()) };
        if !self.is_theirs(g) {
            return Err("The host has put another duel on the table".into());
        }
        if !self.net.games.is_on(intent.game) {
            return Err(duel_host::MOVED_ON.into());
        }
        let actions = duel_host::resolve(&g.state, 1, g.header.seed, &intent.actions(), intent.deck.as_deref())?;
        let late = duel_host::late(g, 1, &actions, intent.seen).map_err(|thrown| thrown.what.to_string())?;
        if let Some(why) = late {
            return Err(why.into());
        }
        let actions =
            duel_host::settle(&g.state, 1, actions, &self.pool(app)).map_err(|thrown| thrown.what.to_string())?;
        self.before(app, &actions);
        let Some(g) = &self.game else { return Ok(()) };
        // The guest's own move, written as the guest's: the log keeps whose seat was whose.
        let by = Provenance { by: Provenance::GUEST.to_string(), ..self.provenance(app) };
        let next = self.host_act_on(app, g, &actions, 1, intent.force, &by)?;
        let not = duel_host::one_after_the_other(g, &next, 1).map_err(|thrown| thrown.what.to_string())?;
        if let Some(why) = not {
            return Err(why.into());
        }
        self.changed(next);
        self.save();
        self.send_update(app, None);
        Ok(())
    }

    /// The table as it is now sent to the guest.
    pub(super) fn send_the_table(&mut self, app: &App) {
        self.send_update(app, self.net.host_asked.then_some(0));
    }

    /// Another game with the same guest, in the place of the one that ended.
    pub(super) fn deals_to_the_guest(&mut self, app: &App, header: &DuelHeader) {
        self.net.dealing = true;
        self.start(app, header);
        self.net.dealing = false;
        self.net.guest_duel = self.game.as_ref().map(|g| g.header.id.clone());
        self.net.sent_to = 0;
        (self.net.guest_looks, self.net.host_asked, self.net.asked) = (false, false, None);
        self.keeps_the_table();
        self.send_update(app, None);
    }

    /// Whether another game of the same match is being put on the table: what lay there waits for the match's end.
    pub(super) fn deals_the_next(&self) -> bool {
        self.net.dealing && self.net.peer.is_some()
    }

    /// The duel two devices are playing here.
    pub(super) fn playing(&self) -> Option<&DuelGame> {
        self.networked().then(|| self.live()).flatten()
    }

    /// A guest's hands off the game before: its cards are no longer there.
    fn lets_go_of_the_last(&mut self) {
        self.clear_selection();
        (self.strip, self.lp_pad, self.inspected) = (None, None, None);
        (self.attacking, self.attaching, self.link_target) = (None, None, None);
        self.net.attack = None;
    }

    /// Whether the duel on this table is the one its guest sat down to, at a table that is not left.
    pub(super) fn a_guest_sits_in_it(&self) -> bool {
        let duel = self.game.as_ref().map(|g| &g.header.id);
        self.networked() && !self.left() && duel.is_some() && duel == self.net.guest_duel.as_ref()
    }

    /// Whether a duel is the one the guest sits in: no other of the host's is the guest's to see or to move in.
    fn is_theirs(&self, g: &DuelGame) -> bool {
        self.net.greeted && self.net.guest_duel.as_ref() == Some(&g.header.id)
    }

    fn host_act_on(
        &self,
        app: &App,
        game: &DuelGame,
        actions: &[DuelAction],
        seat: i32,
        force: bool,
        by: &Provenance,
    ) -> Result<DuelGame, String> {
        let mine = &app.settings().duel.windows;
        let windows = [Some(mine.as_str()), Some(self.net.guest_windows.as_str())];
        let how = How { windows, force, at: self.now(), by: Some(by), ..How::default() };
        let acted = duel_host::act(game, seat, actions, &how).map_err(|thrown| thrown.what.to_string())?;
        acted.problem.map_or(Ok(acted.game), Err)
    }

    /// `hostAct(actions, seat)`: the host's own moves.
    pub(super) fn host_acts(&mut self, app: &App, actions: &[DuelAction], seat: i32) -> bool {
        if self.left() {
            self.problem = Some(net_replay::LEFT.into());
            return false;
        }
        self.before(app, actions);
        let Some(g) = &self.game else { return false };
        let force = std::mem::take(&mut self.net.force_next);
        let made = self.host_act_on(app, g, actions, seat, force, &self.provenance(app));
        // A move made after asking to take back the last one: the ask is over.
        if actions.iter().any(|a| !a.social()) {
            self.net.host_asked = false;
        }
        match made {
            Err(why) => {
                self.problem = Some(why);
                false
            }
            Ok(game) => {
                self.changed(game);
                self.problem = None;
                self.save();
                self.send_update(app, None);
                true
            }
        }
    }

    /// The table as the guest's seat sees it now, with the lines it has not had.
    fn send_update(&mut self, app: &App, take_back_from: Option<i32>) {
        self.follow_the_games();
        let score = self.net.games.score().cloned();
        let Some(g) = self.game.as_ref().filter(|g| self.net.link.is_some() && self.is_theirs(g)) else { return };
        let from = self.net.sent_to.min(g.cursor);
        let pool = self.pool(app);
        let sent = duel_host::update(g, Some(1), from, g.header.seed, &pool, take_back_from);
        let deck = self.net.guest_looks.then(|| duel_host::deck(&g.state, 1, &pool));
        let cursor = g.cursor;
        match sent {
            Ok(update) => {
                self.net.say(&Wire::Update(Update {
                    heard: Some(self.net.heard),
                    deck,
                    score,
                    game: self.net.games.game(),
                    taken: Some(self.net.taken.unwrap_or(0)),
                    ..update
                }));
                self.net.sent_to = cursor;
            }
            Err(thrown) => self.unsaid.push(format!("The other player was not sent the table: {}", thrown.what)),
        }
    }

    /// Whether the host has their own Deck laid open at the table a guest sits at, whose screen shows only its backs.
    pub(super) fn looking(&self) -> bool {
        self.strip == Some((look::HOST, PileKind::Deck))
            && self.replay.is_none()
            && self.game.as_ref().is_some_and(|g| self.sits_in(g))
    }

    /// Whether this is the host's side of the duel that a guest sits in, on the line this moment or not.
    fn sits_in(&self, g: &DuelGame) -> bool {
        self.net.role == Some(Role::Host) && self.net.guest_duel.as_ref() == Some(&g.header.id)
    }

    /// The log kept true to what the host sees of their own Deck: a look is said in it, and once the Deck is shut, whatever
    /// shut it, what was seen is shuffled. Neither is a move that anybody waits on or answers. Whether the table changed.
    pub(super) fn keep_look(&mut self, app: &App) -> bool {
        let Some(g) = self.game.as_ref().filter(|g| self.sits_in(g)) else { return false };
        let own = match (self.looking(), look::owes(g)) {
            (true, false) => DuelAction::Note(action::Note { text: LOOKS.into(), seat: Some(look::HOST) }),
            (false, true) => DuelAction::Shuffle(action::Shuffle { seat: look::HOST, pile: PileKind::Deck, salt: 0 }),
            _ => return false,
        };
        let by = self.provenance(app);
        let made = g.act(&[own], Some(look::HOST), self.now(), false, Some(&by), &[]);
        match made.map_err(|thrown| thrown.what.to_string()).map(|acted| (acted.game, acted.problem)) {
            Ok((game, None)) => {
                self.offer_shuffle = None;
                self.changed(game);
                self.save();
                self.send_update(app, None);
            }
            Ok((_, Some(why))) | Err(why) => {
                // What cannot be said is not shown.
                self.strip = None;
                self.problem = Some(why);
            }
        }
        true
    }

    /// Before a move is made: a Deck that was shut is shuffled first, and one still open is shut when its top card is taken.
    fn before(&mut self, app: &App, actions: &[DuelAction]) {
        if self.looking() && actions.iter().any(look::takes_the_top) {
            self.strip = None;
        }
        if !self.looking() {
            self.keep_look(app);
        }
    }

    /// `takeBack(seat)`: a seat's last move undone, when it is that seat's.
    fn take_back(&mut self, app: &App, seat: i32) {
        let Some(g) = self.game.as_ref().filter(|g| self.is_theirs(g)) else { return };
        if look::behind(g) {
            self.net.say(&Wire::Refused(Refused { seq: 0, reason: look::BEHIND.into() }));
            self.problem = Some(look::BEHIND.into());
            return;
        }
        let back = match g.taken_back(seat) {
            Ok(back) => back,
            Err(thrown) => return self.problem = Some(thrown.what.to_string()),
        };
        let Some(game) = back else {
            // Whoever asked hears why, as a guest of the Lounge does.
            let reason = "The last move is not theirs to take back".to_string();
            if seat == 0 {
                self.problem = Some(reason);
            } else {
                self.net.say(&Wire::Refused(Refused { seq: 0, reason }));
            }
            return;
        };
        // Words said since the move stay, before it now: the guest is sent the log from there again.
        self.net.sent_to = self.net.sent_to.min(game.shared_with(g));
        self.net.taken = Some(self.net.taken.unwrap_or(0).saturating_add(1));
        self.changed(game);
        self.games_taken_back();
        self.save();
        self.send_update(app, None);
    }

    // ---- the guest's side

    /// `join(code, mine)`: the table a code names, looked for off the window's thread.
    pub(super) fn join(&mut self, app: &App, code: &str, mine: SeatSetup, side: Vec<i32>) {
        if self.in_room() {
            self.problem = Some(ROOMS_OWN.into());
            return;
        }
        let Some(table) = pair_code::decode(code) else {
            self.problem = Some("That is not a table's code".into());
            return;
        };
        self.leave_table();
        let Some(network) = self.net.network else {
            self.problem = Some("There is no network here to join a table on".into());
            return;
        };
        self.net.role = Some(Role::Guest);
        self.net.games.sits(mine, side);
        self.net.peer = None;
        self.net.gone = false;
        self.bottom = 1;
        self.turned();
        self.net.status = Some("Joining\u{2026}".into());
        let (host, port) = (table.host.clone(), u16::try_from(table.port));
        let dials = move |_: &_, tell: &crate::work::Tell<_>| {
            tell.say(port.map_err(|_| "no such port".to_string()).and_then(|port| (network.dial)(&host, port)));
        };
        match Work::begin("joining a table", app.waker.clone(), dials) {
            Ok(work) => self.net.joining = Some(Joining { work, table }),
            Err(why) => {
                self.leave_table();
                self.problem = Some(format!("The table could not be looked for: {why}"));
            }
        }
    }

    /// What came of looking for the table.
    fn hear_the_dial(&mut self, app: &App) -> bool {
        let Some(came) = self.net.joining.as_ref().and_then(|j| j.work.next()) else { return false };
        let Some(Joining { table, .. }) = self.net.joining.take() else { return false };
        let Some(mine) = self.net.games.seat().cloned() else { return false };
        let socket = match came {
            Came::Found(found) => found,
            Came::Died(why) => Err(why),
            Came::Over => Err(String::new()),
        };
        if let Err(_why) = socket.and_then(|socket| self.net.heard_from(app, socket)).map(|link| self.net.sits(link)) {
            self.leave_table();
            let host = &table.host;
            self.problem =
                Some(format!("Could not reach the table at {host}. Both of you need to be on the same network."));
            return true;
        }
        // The seat given at one table is offered at no other (B173).
        if self.net.joined != Some(table.secret) {
            self.net.token = None;
        }
        self.net.joined = Some(table.secret);
        self.net.asks.again();
        if self.net.token.is_none() {
            let kept = self.store.read(&token_path(table.secret), |text| Some(kotlin::trim(text).to_string()));
            self.net.token = if let Kept::Read(token) = kept { Some(token) } else { None };
        }
        self.net.told_windows.clone_from(&app.settings().duel.windows);
        let hello = Hello {
            proto: duel_wire::PROTO,
            name: mine.name,
            main: mine.main,
            extra: mine.extra,
            deck_name: mine.deck_name,
            secret: table.secret,
            token: self.net.token.clone(),
            windows: app.settings().duel.windows.clone(),
            side: self.net.games.side(),
        };
        self.net.say(&Wire::Hello(hello));
        true
    }

    fn guest_hears(&mut self, wire: Wire) {
        self.net.asks.hears(&wire);
        match wire {
            Wire::Welcome(welcome) => {
                if let Some(secret) = self.net.joined
                    && let Err(why) = self.store.write(&token_path(secret), &welcome.token)
                {
                    self.unsaid.push(format!("Your seat could not be kept, should the app close: {why}"));
                }
                self.net.token = Some(welcome.token);
                let named = Some(net_match::plain(&welcome.host_name)).filter(|n| !kotlin::is_blank(n));
                let peer = named.unwrap_or_else(|| "Host".to_string());
                self.net.status = Some(format!("Playing {peer} over the network"));
                self.net.peer = Some(peer);
                self.net.sat = true;
                self.net.arrived = true;
                self.net.deck.tells = welcome.looks;
                self.looks_again();
            }
            Wire::Update(update) => self.shown_by_the_host(update),
            // The host left, or put another duel there: this seat's table stays as it was last sent.
            Wire::Bye => {
                self.says(format!("{} left the table.", self.net.peer.as_deref().unwrap_or("The host")));
                self.net.hang_up(None);
            }
            Wire::Played(played) => self.hears_played(&played),
            Wire::Refused(refused) => self.problem = Some(refused.reason),
            Wire::Rejected(rejected) => {
                self.leave_table();
                self.problem = Some(rejected.reason);
            }
            _ => {}
        }
    }

    /// The table as the host sent it.
    pub(super) fn shown_by_the_host(&mut self, w: Update) {
        let header = DuelHeader { id: REMOTE.into(), ..DuelHeader::default() };
        match duel_mirror::game(&w.view, &header) {
            Ok(game) => {
                let before = self.net.remote.as_ref().map(|g| &*g.state);
                self.net.attack = DuelBattle::arrow_sent(before, &game.state, self.net.attack.as_ref());
                self.net.remote = Some(game);
            }
            Err(thrown) => {
                self.problem = Some(format!("The host sent a table that cannot be drawn: {}", thrown.what));
                return;
            }
        }
        if !self.in_room() && self.net.games.told(w.score.as_ref(), w.game) {
            self.lets_go_of_the_last();
        }
        self.told_of_the_deck(&w, &header);
        let first = w.lines.first().map_or(w.cursor, |l| l.i);
        self.net.lines.retain(|l| l.i < first && l.i < w.cursor);
        let me = self.my_seat();
        if w.waiting_for != self.net.remote_waiting || w.lines.iter().any(|l| !l.chat && l.seat != Some(me)) {
            self.net.window = self.net.window.wrapping_add(1);
        }
        self.net.lines.extend(w.lines);
        self.net.remote_waiting = w.waiting_for;
        self.net.asked = w.take_back_from;
        self.net.taken = w.taken;
        self.follow_the_games();
        self.turned();
        // The code of a game that has ended still leads to it, and looks as if nothing had been done.
        let over = std::mem::take(&mut self.net.arrived) && self.state().is_some_and(|s| super::chrome::is_over(s));
        if over && self.waits_to_deal().is_none() {
            self.unsaid.push(
                "You are back at the same table, and this game is over. For another, the host leaves it and opens a new one."
                    .to_string(),
            );
        }
    }

    /// The host is told when this guest changes what waits for it: once it has its seat, since nothing is heard before (B173).
    fn tells_what_waits(&mut self, app: &App) {
        let mine = &app.settings().duel.windows;
        if self.net.guest() && self.net.link.is_some() && self.net.peer.is_some() && self.net.told_windows != *mine {
            self.net.told_windows.clone_from(mine);
            self.net.say(&Wire::SetWindows(SetWindows { windows: mine.clone() }));
        }
    }

    /// `ask(actions)`: a guest's moves, asked of the host.
    pub(super) fn ask_the_host(&mut self, actions: &[DuelAction]) -> bool {
        if self.watching() {
            self.problem = Some(WATCHING.into());
            return false;
        }
        if self.net.link.is_none() && !self.in_room() {
            self.problem = Some("Not connected to the table".into());
            return false;
        }
        let Some(mut intent) = self.net.asks.intent(actions, self.net.force_next, self.net.deck.names()) else {
            self.problem = Some(asked::ON_ITS_WAY.into());
            return false;
        };
        self.net.force_next = false;
        intent.game = self.net.games.game();
        self.net.say(&Wire::Intent(intent));
        true
    }

    // ---- either side

    /// `askTakeBack()`: the other player asked to let this one take back its last move.
    pub(super) fn ask_to_take_back(&mut self, app: &App) {
        if self.left() {
            self.problem = Some(net_replay::LEFT.into());
            return;
        }
        if self.watching() {
            return;
        }
        match self.net.role {
            Some(Role::Guest) => {
                if self.net.asks.takes_back() {
                    let (game, taken) = (self.net.games.game(), self.net.taken);
                    let asks = TakeBack { game, taken, ..TakeBack::new(true, false) };
                    self.net.say(&Wire::TakeBack(asks));
                }
            }
            Some(Role::Host) if self.game.as_ref().is_some_and(look::behind) => {
                self.problem = Some(look::BEHIND.into());
                return;
            }
            Some(Role::Host) => {
                self.net.host_asked = true;
                self.send_update(app, Some(0));
            }
            None => return,
        }
        let peer = self.net.peer.as_deref().filter(|_| !self.in_room());
        let them = peer.unwrap_or("the other player");
        self.problem = Some(format!("Asked {them} to let you take it back"));
    }

    /// `answerTakeBack(yes)`.
    pub fn answer_take_back(&mut self, app: &App, yes: bool) {
        let Some(asker) = self.net.asked.take() else { return };
        match self.net.role {
            Some(Role::Host) if yes => self.take_back(app, asker),
            Some(Role::Host) => {
                let host = self.net.host_seat.as_ref().map_or("The host", |s| &s.name);
                let reason = format!("{host} would rather you did not take it back");
                self.net.say(&Wire::Refused(Refused { seq: 0, reason }));
            }
            Some(Role::Guest) => {
                let says = TakeBack { game: self.net.games.game(), ..TakeBack::new(false, yes) };
                self.net.say(&Wire::TakeBack(says));
            }
            None => {}
        }
    }

    /// "Go on anyway": the next move goes ahead though a response window waits.
    pub(super) fn go_on_anyway(&mut self) {
        self.net.force_next = true;
        self.problem = Some("Your next move goes ahead".into());
    }

    /// `leave()`: the networked table left; the duel stays on this device, as this seat saw it ([`Self::read_back`]).
    pub fn leave_table(&mut self) {
        if let Some(room) = &mut self.net.room {
            return room.leaves();
        }
        self.net.hang_up(Some(&Wire::Bye));
        if let Some((_, says, _)) = self.net.door.take() {
            says(None);
        }
        self.net.table = None;
        self.net.joining = None;
        if self.net.guest() {
            self.net.remote = None;
            self.net.attack = None;
            self.net.battle = None;
            self.net.deck = OpenDeck::default();
            self.net.lines = Vec::new();
            self.bottom = 0;
            self.turned();
        }
        self.net.role = None;
        self.net.code = None;
        self.net.status = None;
        self.net.peer = None;
        self.net.remote_waiting = None;
        self.net.asked = None;
        // The guest's seat and its token are that table's only.
        self.net.guest_token = None;
        self.net.unheard = None;
        self.net.guest_duel = None;
        self.net.host_asked = false;
        self.net.waits_since = None;
        self.net.gone = false;
        self.net.games.leaves();
        self.forgets_the_table();
        self.attacking = None;
        self.read_back();
    }

    /// The link's end, which the other side made or the network did.
    fn link_ended(&mut self) {
        self.net.link = None;
        // Whoever never gave the code was not at the table, and did not leave it.
        if self.net.role == Some(Role::Host) && !std::mem::take(&mut self.net.greeted) {
            return;
        }
        self.says(if self.net.role == Some(Role::Host) {
            format!("{} left. They can join again with the same code.", self.net.them())
        } else {
            let lost = if self.net.asks.waiting() { asked::MAY_BE_LOST } else { "" };
            format!("The table closed. Join again with the same code to sit back down.{lost}")
        });
    }

    /// What the network has told since it was last asked. Whether it told anything.
    fn hear_the_network(&mut self, app: &App) -> bool {
        self.tells_what_waits(app);
        let mut heard = self.hear_the_dial(app);
        for k in 0..=AT_ONCE {
            let Ok((number, told)) = self.net.told.try_recv() else { break };
            heard = true;
            let of_link = self.net.link.as_ref().is_some_and(|(n, _)| *n == number);
            let of_door = self.net.door.as_ref().is_some_and(|(n, ..)| *n == number);
            match told {
                Told::Guest(came) => {
                    if self.net.table.as_ref().is_some_and(|(n, ..)| *n == number) {
                        self.guest_arrived(app, came);
                    }
                }
                Told::Message(Ok(wire)) if of_link => match wire {
                    Some(wire) if self.net.guest() => self.guest_hears(*wire),
                    Some(wire) => self.host_hears(app, &wire),
                    // What is no message says nothing.
                    None => {}
                },
                Told::Message(Ok(wire)) if of_door => {
                    if let Some(wire) = wire {
                        self.at_the_door(app, &wire);
                    }
                }
                Told::Message(Err(_)) if of_link => self.link_ended(),
                Told::Message(Err(_)) if of_door => self.net.door = None,
                Told::Late if of_link && !self.net.greeted && !self.net.guest() => {
                    self.net.hang_up(Some(&rejected(SILENT)));
                }
                Told::Late if of_door => {
                    if let Some((_, says, _)) = self.net.door.take() {
                        tell(&says, &rejected(SILENT));
                        says(None);
                    }
                }
                Told::Message(_) | Told::Late => {}
            }
            if k == AT_ONCE {
                app.waker.wake();
            }
        }
        heard | self.looks_in_the_deck(app)
    }

    /// `autoPass`: a window that waits on this player answers itself after so many seconds, when they asked for that.
    pub(super) fn pass_by_itself(&mut self, app: &App) -> bool {
        let after = i64::from(app.settings().duel.auto_pass) * 1000;
        if after <= 0 || self.waiting_for() != Some(self.my_seat()) || !self.networked() {
            self.net.waits_since = None;
            return false;
        }
        let now = self.now();
        let window = match self.net.role {
            Some(Role::Guest) => self.net.window,
            _ => self.game.as_ref().and_then(|g| g.state.window.as_ref()).map_or(0, |w| w.entry),
        };
        // One that came while the app was out of sight on a phone has its time from when it can be seen (B1501); one that was seen goes on,
        // as Kotlin's does, whose row begins it as it is first drawn.
        let begins = app.notes.is_seen().then_some(now);
        let (_, since) = *self.net.waits_since.insert(match self.net.waits_since {
            Some((was, since)) if was == window => (was, since.or(begins)),
            _ => (window, begins),
        });
        // An answer of their own on its way over a slow line is the answer.
        if since.is_none_or(|since| now - since < after) || self.asking() {
            return false;
        }
        self.net.waits_since = None;
        self.respond(app, false);
        true
    }

    /// What was asked over a slow line is said to be on its way once it has waited for [`SLOW_MS`] (LATER 44). Whether that is another
    /// thing to draw.
    pub(super) fn says_it_is_on_its_way(&mut self) -> bool {
        let was = self.on_its_way();
        self.net.unanswered = self.asking().then(|| {
            let now = self.now();
            let (since, said) = self.net.unanswered.unwrap_or((now, false));
            (since, said || now - since >= SLOW_MS)
        });
        was != self.on_its_way()
    }

    /// Whether that is said now.
    pub(super) fn on_its_way(&self) -> bool {
        self.net.unanswered.is_some_and(|(_, said)| said)
    }

    /// When it is looked at again, on the wall's clock.
    pub(super) fn slow_at(&self) -> Option<i64> {
        match self.net.unanswered {
            Some((since, said)) => (!said).then_some(since + SLOW_MS),
            None => self.asking().then(|| self.now()),
        }
    }

    /// `asking`: something a guest asked of the host has not been answered.
    #[must_use]
    pub fn asking(&self) -> bool {
        self.net.guest() && self.net.asks.waiting()
    }

    /// When it does, on the wall's clock.
    pub(super) fn passes_at(&self, app: &App) -> Option<i64> {
        let (_, since) = self.net.waits_since.filter(|_| !self.asking())?;
        match since {
            Some(since) => Some(since + i64::from(app.settings().duel.auto_pass) * 1000),
            None => app.notes.is_seen().then(|| self.now()),
        }
    }

    /// The page is left: what waits on this player waits for the page.
    pub(super) fn waits_no_more(&mut self) {
        self.net.waits_since = None;
    }

    /// `answerWindow(respond)`: Respond, or Pass, to a window that waits on this player: to that table, whatever is on show
    /// over it (a replay).
    pub(super) fn respond(&mut self, app: &App, respond: bool) {
        let seat = self.my_seat();
        let answer = [DuelAction::Answer(action::Answer { seat, respond })];
        match self.net.role {
            Some(Role::Guest) => self.ask_the_host(&answer),
            Some(Role::Host) => self.host_acts(app, &answer, seat),
            None => self.act(app, &answer, Some(seat)),
        };
    }
}
