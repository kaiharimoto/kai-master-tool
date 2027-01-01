//! The Lounge's page as a friend's browser shows it (`GuestApp.kt`, `GuestHost.kt`): the passcode once, a nickname once, then
//! the lobby, the friend's decks ([`super::guest_decks`]) and the table, which is the app's own, held on the host's computer and
//! sent here as this member may see it.
//!
//! Nothing here touches the browser. What it wants of it waits as [`Asks`] ([`asks`]), and what came of each is told with
//! [`answered`]; so the whole page runs under a test, against the real host. A dropped connection is tried again by itself
//! for as long as a seat is held for its player.

use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_wire::{self, Hi, LoungeWire};
use neue_core::input::back_chain::{BackFlags, Unwind};
use neue_core::input::desk_shortcuts::{DeskAction, DeskContext};
use neue_core::kotlin;
use neue_core::kotlinx;
use neue_core::stored::generated::DuelPrefs;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};
use neue_kit::press::Press;
use serde_json::json;

use super::aloud::{Came, Told};
use super::cards;
use super::client::{AWAY, Client};
use super::guest_decks::Decks;
use super::lobby::{Lobby, Went};
use crate::builder::BuilderState;
use crate::desk::{Ask, Input, Outcome};
use crate::faces::Faces;
use crate::pages::duel::Duel;
use crate::pages::duel::duels::{Drawer, Duels};
use crate::pages::duel::online::waits_for;
use crate::pages::duel::room::{SIGHTS, chose_who_hears, who_hears};
use crate::parts::{self, Writing, Wrote, written};
use crate::shell::{App, Drawn, Field, Held, Note, Page, PageId, Room, Shell};

/// What is kept in the browser: who this friend is, their name, whose hands they watch, and the duel's own settings.
pub const TOKEN: &str = "lounge.token";
/// The nickname.
pub const NICK: &str = "lounge.nick";
/// Whose hands a watcher looks at.
pub const SIGHT: &str = "lounge.sight";
/// The duel's settings.
pub const PREFS: &str = "lounge.duelPrefs";

/// `RECONNECT_FOR_MS`: how long a dropped page keeps trying, which is how long a seat is held.
const TRIES_FOR: i64 = 3 * 60_000;
/// How often a page that gave up still knocks, by the longest of the pauses: for an hour. The host may only sleep, where no seat is
/// lost.
const KNOCKS: usize = 240;
const KNOCKING: &str = ". This page keeps trying.";
/// `RECONNECT_STEPS_MS`: its pauses.
const PAUSES: [i64; 5] = [1_000, 2_000, 4_000, 8_000, 15_000];
/// Said to whoever comes back later than that.
const SEAT_GONE: &str = "You were away longer than a seat is kept, which is three minutes. If it is still free, sit down again in the Lobby.";
const FETCHING: &str = "Fetching the cards";
/// Said when they did not come: the page goes on without them.
const NO_CARDS: &str = "The cards did not come from the host's computer, so their names and pictures are missing. Open Lobby or Decks to ask again.";
/// The page's own row, in dp, and a phone's second.
const ROW: f32 = 48.0;
const SECOND: f32 = 40.0;
/// How wide the passcode and the name stand.
const NARROW: f32 = 360.0;
/// The longest passcode and name.
const CODE_MOST: usize = 128;
const NICK_MOST: usize = 20;

const CODE: &str = "guest:code";
const COME_IN: &str = "guest:enter";
const NAME: &str = "guest:nick";
const JOIN: &str = "guest:join";
const AGAIN: &str = "guest:again";
const SCREEN: &str = "guest:screen:";
const SEES: &str = "guest:sight:";
const CONCEDE: &str = "guest:concede";
const LOG: &str = "guest:log";

/// Said while a dropped connection is tried again.
const RECONNECTING: &str = "Reconnecting to the host's computer";
/// What the host says to the older of two tabs.
pub(super) const ELSEWHERE: &str = "You joined from another window, so this one was closed";
/// What the door says where the host has set none.
const NO_PASSCODE: &str = "The Lounge has no passcode set";

/// Whether an answer's words are a page of the web's, as what stands before the door answers for a computer that is off.
fn is_a_page(words: &str) -> bool {
    kotlin::trim(words).starts_with('<')
}

/// The passcode's field: drawn as dots, and never copied out.
fn secret(said: &str) -> Writing {
    let mut writing = Writing::new(CODE, said, false);
    writing.field = writing.field.hidden();
    writing
}

/// What the page wants of the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asks {
    /// Whether this browser is let in already (`/api/me`): answered with [`Answer::Me`].
    Me,
    /// The passcode given, as the body of `/api/enter`: answered with [`Answer::Entered`].
    Enter(String),
    /// The token this browser is known by, for the door to keep in it too (`/api/keep`).
    Remember(String),
    /// The cards (`/cards.json`): answered with [`Answer::Cards`].
    Cards,
    /// The socket opened, in place of any there is.
    Open,
    /// A message on it.
    Send(String),
    /// It is let go of.
    Shut,
    /// The page fetched and opened anew.
    Reload,
    /// Kept in this browser under a name, or forgotten.
    Keep(&'static str, Option<String>),
    /// A deck's file chosen: answered with [`Answer::File`].
    Choose,
    /// Text saved as a file.
    Save {
        /// Its name.
        name: String,
        /// What it says.
        text: String,
    },
    /// Told [`Answer::Time`] after so many milliseconds.
    Wait(i64),
    /// Whether the duel's keys are the page's and not the browser's, and leaving asks first.
    HoldKeys(bool),
}

/// What came of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Whether the host knows whoever this browser's cookie names; said before the status of who this is.
    Known(bool),
    /// The status of who this is.
    Me(u16),
    /// The status of a passcode given, and what the door said.
    Entered(u16, String),
    /// The cards, or none that came.
    Cards(Option<Vec<u8>>),
    /// The socket is open.
    Opened,
    /// It said something.
    Heard(String),
    /// It closed, as far as the browser knows so many milliseconds ago: a phone that slept finds out when it wakes.
    Closed(i64),
    /// It closed with [`NOT_LET_IN`](lounge_auth::NOT_LET_IN): the door does not know this browser.
    NotLetIn,
    /// A file was chosen: its name and its text.
    File(String, String),
    /// Another tab of this browser came in, as the same friend.
    Elsewhere,
    /// The time asked for went by.
    Time,
}

/// `LineAlive`: whether a friend's line still carries anything. One whose phone goes from the Wi-Fi to its own line may be left with
/// one that is dead and not known to be: the browser tells its page nothing for minutes, and the host, which lets go of the line
/// after 40 seconds, frees the seat three minutes later. So a page that has heard nothing for a while asks, and one that is not
/// answered opens another. A browser never tells a page of the door's own pings.
#[derive(Debug, Clone, Copy)]
struct Line {
    heard: i64,
    looked: i64,
    /// Asked since, and nothing heard after it.
    asked: Option<i64>,
    /// The host has answered one: only then does silence say anything.
    answers: bool,
    first: bool,
}

/// `Does`: what a look at it comes to.
enum Looked {
    Fine,
    Ask,
    Dead,
}

/// `LOOK_MS`: how often it is looked at, in milliseconds. The page's script does (`page.js`).
pub const LOOK: i64 = 5_000;
/// `QUIET_MS`: how long nothing is heard before the page asks.
const QUIET: i64 = 10_000;
/// `SILENT_MS`: how long an asking may go unanswered: a bad line's worst waits are shorter.
const SILENT: i64 = 15_000;

/// How long a socket may take to open, and the host to say its first word on it, each: over a line that carries nothing a browser waits
/// for minutes, and the seat is freed meanwhile. The slowest line opens one in four times there and back.
const OPENS: i64 = 20_000;

/// A socket that is asked for and has not brought a word yet.
#[derive(Debug, Clone, Copy)]
enum Opening {
    No,
    Asked,
    /// Looked at first at this time.
    Since(i64),
}

impl Opening {
    /// Whether it has waited for too long.
    fn looks(&mut self, now: i64) -> bool {
        match *self {
            Opening::No => false,
            Opening::Asked => {
                *self = Opening::Since(now);
                false
            }
            Opening::Since(at) => now.saturating_sub(at) >= OPENS,
        }
    }
}

impl Line {
    fn opened(now: i64) -> Self {
        Self { heard: now, looked: now, asked: None, answers: false, first: true }
    }

    fn hears(&mut self, now: i64, beat: bool) {
        (self.heard, self.asked) = (now, None);
        self.answers |= beat;
    }

    /// A page that slept, or whose timers hardly run, asks again before it says that nobody answers.
    fn looks(&mut self, now: i64) -> Looked {
        let late = now.saturating_sub(std::mem::replace(&mut self.looked, now)) >= 3 * LOOK;
        match self.asked {
            Some(at) if !late => {
                return if self.answers && now - at >= SILENT { Looked::Dead } else { Looked::Fine };
            }
            None if !self.first && now - self.heard < QUIET => return Looked::Fine,
            _ => {}
        }
        (self.first, self.asked) = (false, Some(now));
        Looked::Ask
    }
}

/// How far in (`Stage`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    Checking,
    Passcode,
    Name,
    Loading(&'static str),
    In,
    Away(String),
}

/// Where in the Lounge (`Screen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    /// The rooms.
    Lobby,
    /// The friend's decks.
    Decks,
    /// The room's table.
    Table,
}

/// A seat in a duel whose player lost the connection: the room, and when, on the wall's clock.
struct Left {
    room: String,
    at: i64,
}

/// The page's state, beside the friend's own side of the Lounge ([`Client`]).
#[allow(clippy::struct_excessive_bools)] // Facts of the page, each read alone.
pub struct Guest {
    stage: Stage,
    /// Where they are.
    pub screen: Screen,
    asks: Vec<Asks>,
    token: Option<String>,
    /// The host knows them all the same, by the cookie its door set; and whether that was asked since the passcode was given.
    known: bool,
    asked_who: bool,
    /// The name last tried or kept.
    nick: String,
    code: String,
    problem: Option<String>,
    /// The passcode was given, and the door has not answered.
    entering: bool,
    /// The socket is open.
    open: bool,
    opening: Opening,
    line: Line,
    /// The door said this page is another version's: joining again fetches it anew. Never else, for a door that is closed has no
    /// page to give, and this one would be lost.
    outdated: bool,
    /// The door closed on this page as one it does not know, and is being asked whether that is so.
    refused: bool,
    /// The seat they had in a duel as the connection went, until they are told where they are now.
    left: Option<Left>,
    /// A dropped connection is being tried again: how often it was, and since when on the wall's clock.
    tries: Option<(usize, i64)>,
    /// How often it knocked since it gave up; none while it does not.
    knocks: Option<usize>,
    lobby: Lobby,
    pub(super) decks: Decks,
    writing: Option<Writing>,
    /// Whether a duel was on at the room when this was last looked at.
    playing: bool,
    sight: usize,
    prefs: Option<DuelPrefs>,
    held: bool,
    conceding: bool,
    /// What a screen reader was last told of how far in this is.
    told: Told,
    came: Came,
}

impl Held for Guest {
    fn make(_: &App) -> Self {
        Guest {
            stage: Stage::Checking,
            screen: Screen::Lobby,
            asks: vec![Asks::Me],
            token: None,
            known: false,
            asked_who: false,
            nick: String::new(),
            code: String::new(),
            problem: None,
            entering: false,
            left: None,
            outdated: false,
            refused: false,
            open: false,
            opening: Opening::No,
            line: Line::opened(0),
            tries: None,
            knocks: None,
            lobby: Lobby::default(),
            decks: Decks::default(),
            writing: None,
            playing: false,
            sight: 0,
            prefs: None,
            held: false,
            conceding: false,
            told: Told::default(),
            came: Came::default(),
        }
    }
}

/// The page opened: an app with nothing of its own but what this browser kept, by its names above, and `today` as `yyyy-MM-dd`.
pub fn page(kept: impl Fn(&str) -> Option<String>, today: &str) -> (App, Shell) {
    let none = neue_core::deck::deck_groups_codec::StoredGroups::default();
    let builder = BuilderState::new(Vec::new(), neue_core::model::deck::Deck::default(), "", none, today);
    let mut app = App::new(builder, Faces::new());
    app.guest = true;
    let prefs = kept(PREFS).and_then(|text| kotlinx::decode::<DuelPrefs>(&text, &duel_json()).ok());
    if let Some(prefs) = prefs {
        app.update_settings(|s| s.duel = prefs);
    }
    let sight = kept(SIGHT).and_then(|kept| SIGHTS.iter().position(|(words, _)| *words == kept));
    let duel = app.settings().duel.clone();
    app.with(|guest: &mut Guest, _| {
        guest.token = kept(TOKEN).filter(|token| !token.is_empty());
        guest.nick = kept(NICK).unwrap_or_default();
        guest.sight = sight.unwrap_or(0);
        guest.prefs = Some(duel);
    });
    let mut shell = Shell::of(vec![Box::new(GuestPage::default())], PageId::Duel);
    shell.go(&mut app, PageId::Duel, Some(""));
    (app, shell)
}

fn duel_json() -> kotlinx::Config {
    neue_core::duel::net::duel_wire::JSON
}

/// What the page wants of the browser since this was last asked.
pub fn asks(app: &mut App) -> Vec<Asks> {
    app.with(|guest: &mut Guest, _| std::mem::take(&mut guest.asks))
}

/// Its line looked at, as the script asks every [`LOOK`]: whether something of the page changed, which is as it is found dead.
pub fn looks(app: &mut App) -> bool {
    app.with(|guest: &mut Guest, app| {
        let now = app.with(|duels: &mut Duels, _| duels.now());
        if !matches!(guest.opening, Opening::No) {
            let dead = guest.opening.looks(now);
            if dead {
                guest.asks.push(Asks::Shut);
                guest.closed(app, 0);
                guest.says(app);
            }
            return dead;
        }
        if guest.stage != Stage::In || !guest.open {
            return false;
        }
        match guest.line.looks(now) {
            Looked::Fine => false,
            Looked::Ask => {
                guest.send(&LoungeWire::Beat);
                false
            }
            Looked::Dead => {
                guest.asks.push(Asks::Shut);
                guest.closed(app, 0);
                guest.says(app);
                true
            }
        }
    })
}

/// A message that says only that the line lives: taken here, and nothing is drawn for it.
pub fn beats(app: &mut App, text: &str) -> bool {
    // A table is long, and is read once.
    let beat = text.len() < 32 && matches!(lounge_wire::decode(text), Some(LoungeWire::Beat));
    if beat {
        app.with(|guest: &mut Guest, app| guest.line.hears(app.with(|duels: &mut Duels, _| duels.now()), true));
    }
    beat
}

/// What came of something it wanted. The page is drawn again after it.
pub fn answered(app: &mut App, answer: Answer) {
    app.with(|guest: &mut Guest, app| guest.answered(app, answer));
    follow(app);
}

impl Guest {
    /// The socket opened, as `nick`, or again as whoever this browser is.
    fn connect(&mut self) {
        (self.open, self.opening) = (false, Opening::Asked);
        self.asks.push(Asks::Open);
    }

    fn joins(&mut self) {
        if !kotlin::is_blank(&self.nick) {
            self.stage = Stage::Loading("Joining the Lounge");
            self.connect();
        }
    }

    /// Nobody was here in this browser, as far as its page knows: the host is asked, who may (B1474).
    fn asks_who(&mut self) -> bool {
        let asks = self.token.is_none() && !std::mem::replace(&mut self.asked_who, true);
        if asks {
            self.stage = Stage::Loading("Joining the Lounge");
            self.asks.push(Asks::Me);
        }
        asks
    }

    fn answered(&mut self, app: &mut App, answer: Answer) {
        if matches!(answer, Answer::Entered(..) | Answer::Me(_)) {
            self.entering = false;
        }
        match answer {
            Answer::Me(status) if std::mem::take(&mut self.refused) => {
                if lounge_auth::asks_again(lounge_auth::NOT_LET_IN, status) {
                    self.tries = None;
                    app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, _| client.lost(duels)));
                    self.no_passcode(lounge_auth::ASKED_AGAIN.into());
                } else {
                    self.closed(app, 0);
                }
            }
            Answer::Known(known) => self.known = known,
            Answer::Me(204) => self.wants_cards(app),
            // The passcode was right a moment ago: this browser did not keep that it was.
            Answer::Me(401) if self.asked_who => self.no_passcode(lounge_auth::ASKED_AGAIN.into()),
            Answer::Me(401) => {
                self.knocks = None;
                self.stage = Stage::Passcode;
                self.writing = Some(secret(""));
            }
            Answer::Me(_) => self.gives_up("The host's computer did not answer"),
            Answer::Entered(204, _) => {
                (self.code, self.problem) = (String::new(), None);
                if !self.asks_who() {
                    self.wants_cards(app);
                }
            }
            Answer::Entered(403, words) if !is_a_page(&words) => {
                // Dots nobody can read, which the next try was added to. Any other answer said no to nothing, and they stay.
                self.code.clear();
                let none = kotlin::is_blank(&words);
                self.no_passcode(if none { "That is not the passcode".into() } else { words });
            }
            // The door itself gives one reason of this kind; the rest are of whatever stands before it, and no words for a friend.
            Answer::Entered(status, words)
                if (status == 0 || status >= 500 || kotlin::is_blank(&words) || is_a_page(&words))
                    && words != NO_PASSCODE =>
            {
                self.no_passcode("The host's computer did not answer".into());
            }
            Answer::Entered(_, words) => self.no_passcode(words),
            Answer::Cards(text) => {
                match text.as_deref().and_then(cards::read) {
                    Some(cards) => app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards)),
                    None => app.notes.say(Note::new(NO_CARDS).lasting(12_000)),
                }
                // Asked for again from inside, they change nothing of where one is.
                if self.stage == Stage::Loading(FETCHING) {
                    self.comes_in();
                }
            }
            Answer::Opened => {
                (self.open, self.opening) = (true, Opening::Asked);
                let hi = Hi { nick: self.nick.clone(), token: self.token.clone(), proto: lounge_wire::PROTO };
                self.send(&LoungeWire::Hi(hi));
            }
            Answer::Heard(text) => {
                self.opening = Opening::No;
                let wire = lounge_wire::decode(&text);
                let beat = matches!(wire, Some(LoungeWire::Beat));
                self.line.hears(app.with(|duels: &mut Duels, _| duels.now()), beat);
                if let Some(wire) = wire {
                    self.heard(app, wire);
                }
            }
            Answer::Closed(ago) => self.closed(app, ago),
            Answer::NotLetIn => {
                (self.open, self.opening, self.refused) = (false, Opening::No, true);
                self.asks.push(Asks::Me);
            }
            Answer::File(name, text) => {
                let name = name.rsplit_once('.').map_or(name.as_str(), |(name, _)| name).to_string();
                app.with(|client: &mut Client, _| self.decks.brought(client, "file", name, text));
            }
            // Tabs of one browser are one friend, and the host keeps the last that came. One that still tried when the line was back
            // took the Lounge from the one that is looked at.
            Answer::Elsewhere => {
                if !self.open && (self.tries.is_some() || self.knocks.is_some()) {
                    self.turned_away(app, ELSEWHERE.into());
                }
            }
            Answer::Time => {
                let knocks = self.knocks.is_some() && matches!(self.stage, Stage::Away(_));
                if knocks && app.builder.cards.size() == 0 {
                    // It was never in: who this is comes first, and the cards.
                    self.asks.push(Asks::Me);
                } else if self.tries.is_some() || knocks {
                    self.connect();
                }
            }
        }
    }

    /// The cards, unless they are here.
    fn wants_cards(&mut self, app: &App) {
        self.writing = None;
        self.stage = Stage::Loading(FETCHING);
        if app.builder.cards.size() == 0 {
            self.asks.push(Asks::Cards);
        } else {
            self.comes_in();
        }
    }

    /// Whoever has been here before comes back under their token, with no name to type.
    fn comes_in(&mut self) {
        if self.token.is_some() || self.known {
            self.stage = Stage::Loading("Joining the Lounge");
            self.connect();
        } else {
            self.asks_a_name();
        }
    }

    fn no_passcode(&mut self, why: String) {
        self.stage = Stage::Passcode;
        self.problem = Some(why);
        self.writing = Some(secret(&self.code));
    }

    fn asks_a_name(&mut self) {
        self.stage = Stage::Name;
        self.writing = Some(Writing::new(NAME, &self.nick, false));
    }

    fn send(&mut self, wire: &LoungeWire) {
        if self.open
            && let Ok(text) = lounge_wire::encode(wire)
        {
            self.asks.push(Asks::Send(text));
        }
    }

    fn heard(&mut self, app: &mut App, wire: LoungeWire) {
        match &wire {
            LoungeWire::Welcome(w) => {
                self.token = Some(w.token.clone());
                self.asks.push(Asks::Keep(TOKEN, self.token.clone()));
                self.asks.push(Asks::Remember(w.token.clone()));
                if !kotlin::is_blank(&self.nick) {
                    self.asks.push(Asks::Keep(NICK, Some(self.nick.clone())));
                }
                (self.stage, self.tries, self.problem, self.writing) = (Stage::In, None, None, None);
                self.knocks = None;
                self.line = Line::opened(app.with(|duels: &mut Duels, _| duels.now()));
                self.decks.away = false;
                app.with(|client: &mut Client, _| {
                    client.is_back();
                    client.ask(LoungeWire::Decks);
                });
            }
            LoungeWire::DeckList(_) => self.came.decks = true,
            // A new board begins at its top, wherever the last one was left.
            LoungeWire::Siding(_) => drop(app.scrolls.remove("scroll:lobby")),
            LoungeWire::Said(w) if app.held::<Client>().is_some_and(|client| client.me.as_ref() != Some(&w.from)) => {
                self.came.lines += 1;
            }
            LoungeWire::Rejected(w) => {
                // The one mark there is of it, in both apps' words.
                self.outdated = w.reason.contains("another version of the Lounge");
                self.turned_away(app, w.reason.clone());
            }
            // A name refused, taken or none: asked for again.
            LoungeWire::Refused(w) if self.stage != Stage::In || self.tries.is_some() => {
                self.problem = Some(w.reason.clone());
                // The token is kept: it is the only way back to the decks kept under it, and whoever lets this browser in
                // hands it another when it is nobody's.
                if self.stage == Stage::In {
                    self.tries = None;
                    app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, _| client.lost(duels)));
                }
                self.asks_a_name();
                return;
            }
            // Kotlin's page says nothing of it. Only a duel's seat is kept, and only of a room that is still there; one that was
            // free at once, or went with its room, is no matter of how long they were away.
            LoungeWire::Seated(w) => {
                if let Some(left) = self.left.take().filter(|_| w.seat.is_none()) {
                    let now = app.with(|duels: &mut Duels, _| duels.now());
                    let room = app.held::<Client>().and_then(|c| c.lounge.room(Some(&left.room)));
                    if now.saturating_sub(left.at) >= TRIES_FOR
                        && room.is_some_and(|room| room.playing || room.siding())
                    {
                        app.notes.say(Note::new(SEAT_GONE).lasting(12_000));
                    }
                }
            }
            _ => {}
        }
        app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, app| client.hear(app, duels, wire)));
    }

    /// It says why it is no longer in, with the way back beside it, and tries no more by itself.
    fn turned_away(&mut self, app: &mut App, why: String) {
        (self.tries, self.knocks) = (None, None);
        self.stage = Stage::Away(why);
        self.asks.push(Asks::Shut);
        (self.open, self.opening) = (false, Opening::No);
        app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, _| client.lost(duels)));
    }

    /// What came by itself since this was last asked, for whoever only hears the page: nobody has the keys on it.
    fn says(&mut self, app: &App) {
        if !app.listened {
            return;
        }
        let stage = match &self.stage {
            _ if self.tries.is_some() => RECONNECTING.to_string(),
            Stage::Checking => String::new(),
            Stage::Passcode | Stage::Name => self.problem.clone().unwrap_or_default(),
            Stage::Loading(what) => (*what).to_string(),
            Stage::Away(why) => why.clone(),
            Stage::In => "You are in the Lounge".to_string(),
        };
        let (inside, none) = (self.stage == Stage::In && self.tries.is_none(), Client::default());
        let client = app.held::<Client>().unwrap_or(&none);
        let now = Told::of(stage, (inside, self.screen == Screen::Table), self.came, client);
        app.says(&now.news(&self.told));
        self.told = now;
    }

    /// It says why it stopped, with the way back beside it, and knocks on by itself for as long as it may.
    fn gives_up(&mut self, why: &str) {
        let knocks = self.knocks.unwrap_or(0);
        let on = knocks < KNOCKS;
        self.knocks = on.then_some(knocks + 1);
        self.stage = Stage::Away(format!("{why}{}", if on { KNOCKING } else { "" }));
        if on {
            self.asks.push(Asks::Wait(PAUSES[PAUSES.len() - 1]));
        }
    }

    /// The connection went: tried again after a while, each longer than the last, until no seat would be held any more.
    fn closed(&mut self, app: &mut App, ago: i64) {
        (self.open, self.opening) = (false, Opening::No);
        self.decks.lost();
        app.with(|client: &mut Client, _| client.away = true);
        let now = app.with(|duels: &mut Duels, _| duels.now());
        if let Some(room) = app.held::<Client>().and_then(Client::dueling).filter(|_| self.left.is_none()) {
            self.left = Some(Left { room, at: now.saturating_sub(ago) });
        }
        if self.knocks.is_none() && matches!(self.stage, Stage::Away(_))
            || matches!(self.stage, Stage::Name | Stage::Passcode)
        {
            return;
        }
        // Counted from when it was known, and anew after a sleep: a phone that slept for longer tries as long as any.
        let (tries, since) = self.tries.filter(|_| ago == 0).unwrap_or((0, now));
        if self.stage == Stage::In && now.saturating_sub(since) < TRIES_FOR {
            let pause = PAUSES[tries.min(PAUSES.len() - 1)];
            self.tries = Some((tries + 1, since));
            self.asks.push(Asks::Wait(pause));
        } else {
            self.tries = None;
            self.gives_up("The connection to the host's computer closed");
            app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, _| client.lost(duels)));
        }
    }

    /// Into the table when a duel is on at the room, and back to the lobby when it is not.
    fn turns(&mut self, app: &App) {
        let playing = app.held::<Client>().and_then(Client::room).is_some_and(|room| room.playing);
        if playing != self.playing {
            self.playing = playing;
            self.screen = match (playing, self.screen) {
                (true, Screen::Lobby) => Screen::Table,
                (false, Screen::Table) => Screen::Lobby,
                (_, screen) => screen,
            };
        }
        let holds = self.stage == Stage::In && self.screen == Screen::Table;
        if std::mem::replace(&mut self.held, holds) != holds {
            self.asks.push(Asks::HoldKeys(holds));
        }
        if !holds {
            self.conceding = false;
        }
    }
}

/// What was just done carried on: the table's moves sent, the settings kept, and the screen turned to what is on.
pub(crate) fn follow(app: &mut App) -> bool {
    if !app.guest {
        return false;
    }
    app.with(|guest: &mut Guest, app| {
        let asked = app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, app| client.asks(app, duels)));
        for wire in &asked {
            if let Some(lost) = unsent(wire).filter(|_| !guest.open) {
                app.notes.say(Note::new(format!("{AWAY}: {lost}")).lasting(8_000));
            }
            guest.send(wire);
        }
        app.with(|duels: &mut Duels, _| {
            if duels.watching() && duels.watch_sight() != guest.sight {
                duels.sees_as(guest.sight);
            }
        });
        if guest.prefs.as_ref() != Some(&app.settings().duel) {
            guest.prefs = Some(app.settings().duel.clone());
            let text = kotlinx::encode(&app.settings().duel, &duel_json());
            guest.asks.extend(text.ok().map(|text| Asks::Keep(PREFS, Some(text))));
        }
        let was = (guest.screen, guest.playing);
        guest.turns(app);
        app.with(|client: &mut Client, _| guest.decks.follows(client, &mut guest.asks));
        guest.says(app);
        !asked.is_empty() || was != (guest.screen, guest.playing)
    })
}

/// What did not come to pass where `wire` could not be sent from the table; a move that was lost is told by the table itself.
fn unsent(wire: &LoungeWire) -> Option<String> {
    match wire {
        LoungeWire::Say(said) => Some(format!("\u{201c}{}\u{201d} was not said", said.text)),
        LoungeWire::AskAi(asked) => Some(format!("\u{201c}{}\u{201d} was not asked", asked.text)),
        LoungeWire::Enter(_) => Some("you are still in the room".into()),
        _ => None,
    }
}

/// The one page there is, over the duel's own.
#[derive(Default)]
struct GuestPage {
    duel: Duel,
}

fn act(kit: &Kit, name: impl Into<String>, words: &str, style: ActionStyle, off: Option<&str>) -> Node {
    let style = ActionStyle { disabled: off.is_some(), ..style };
    kit.action(words, style).pressing(Press::new(name).unless(off.is_some(), off))
}

fn middle(held: Node) -> Node {
    Node::stack((Bias::CENTER, Bias::CENTER), vec![held]).with(Modifier::FillMaxSize)
}

fn choice(kit: &Kit, prefix: &str, words: &[&str], chosen: usize) -> Node {
    let one = |(i, word): (usize, &&str)| {
        kit.chosen_word(word, i == chosen, i == chosen).pressing(Press::new(format!("{prefix}{i}")))
    };
    kit.across(0, words.iter().enumerate().map(one).collect())
}

/// Whether what is written now is the passcode, which no keyboard is to learn.
pub fn hides(app: &App) -> bool {
    app.held::<Guest>().is_some_and(|guest| guest.stage == Stage::Passcode && guest.writing.is_some())
}

impl Guest {
    /// The passcode, or the name: a title, what it is, a field, and what went wrong.
    fn asking(&self, kit: &Kit, room: Room) -> Node {
        let whole = self.asked(kit, false);
        let fits = measure(&whole, Constraints::up_to(room.width, INFINITY)).bounds.height <= room.height;
        middle(if fits { whole } else { self.asked(kit, true) })
    }

    /// The same, `short` where a keyboard over a phone on its side leaves room for a line or two: what is typed, and what it is
    /// given with.
    fn asked(&self, kit: &Kit, short: bool) -> Node {
        let code = self.stage == Stage::Passcode;
        let (title, words) = if code {
            ("The Lounge", "A friend's duel tables. Type the passcode they gave you.")
        } else {
            ("Your name here", "What the others see at the table. Letters, digits and spaces, up to twenty.")
        };
        let (name, kept, empty) = if code { (CODE, &self.code, "Passcode") } else { (NAME, &self.nick, "Nickname") };
        let (said, caret) = written(self.writing.as_ref(), name, kept);
        let field = if code {
            let caret = caret.map(|caret| caret.over(|at| 3 * said.get(..at).unwrap_or_default().chars().count()));
            let field = kit.field_typed(&"\u{2022}".repeat(said.chars().count()), None, empty, caret, None);
            field.outside(vec![Modifier::HoldsKey(said.to_string())])
        } else {
            kit.field_typed(said, None, empty, caret, None)
        };
        let field = field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))]).named(name);
        let head = [kit.title(title, false), kit.words(words, false, true)];
        let problem = self.problem.as_deref().map(|why| kit.words(why, true, false));
        let none = kotlin::is_blank(kept);
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let (name, words, why) =
            if code { (COME_IN, "Come in", "Type the passcode first") } else { (JOIN, "Join", "Type a name first") };
        // Kotlin's page says nothing until the answer is here, which through a tunnel can be seconds.
        let (words, off) = if self.entering {
            ("Coming in\u{2026}", Some("The host's computer is asked"))
        } else {
            (words, none.then_some(why))
        };
        let gives = act(kit, name, words, primary, off);
        let in_a_column = |gap: f32, pad: f32, parts: Vec<Node>| {
            let pad = kit.px(pad);
            Node::column(kit.px(gap), Bias::START, parts).outside(vec![
                Modifier::WidthIn(0, kit.px(NARROW)),
                Modifier::FillMaxWidth,
                Modifier::Padding(pad, pad, pad, pad),
            ])
        };
        if short {
            let line = Node::row(kit.px(8.0), Bias::CENTER, vec![field.weighted(1.0, true), gives]);
            return in_a_column(4.0, 8.0, problem.into_iter().chain([line.with(Modifier::FillMaxWidth)]).collect());
        }
        let parts = head.into_iter().chain([field]).chain(problem);
        in_a_column(16.0, 24.0, parts.chain([gives.outside(vec![kit.flush_start()])]).collect())
    }

    /// What stands in the row at the table: the room, whose hands a watcher sees, and Concede.
    fn at_the_table(&self, kit: &Kit, app: &App, phone: bool) -> Vec<Node> {
        let mut parts = Vec::new();
        let Some(duels) = app.held::<Duels>().filter(|_| self.screen == Screen::Table) else { return parts };
        let client = app.held::<Client>();
        if !phone {
            parts.extend(client.and_then(Client::room).map(|room| kit.words(&room.name, false, true)));
        }
        let whole = client.and_then(|c| c.seated.as_ref()).is_some_and(|seated| !seated.public_only);
        if duels.watching() && whole {
            // A phone's row has the log beside them, whose word had no room after "hands".
            let named = SIGHTS.map(|(words, _)| if phone { words.trim_end_matches(" hands") } else { words });
            parts.push(choice(kit, SEES, &named, self.sight));
        }
        parts.extend(who_hears(kit, duels));
        if crate::pages::duel::can_concede(duels) {
            let (words, style) = if self.conceding {
                ("Concede the duel?", ActionStyle { primary: true, ..ActionStyle::default() })
            } else {
                ("Concede", ActionStyle { opens: true, ..ActionStyle::default() })
            };
            parts.push(act(kit, CONCEDE, words, style, None));
        }
        // On its side the log is a tab beside the table, and there is no drawer for this to open.
        if phone && duels.layout.borrow().as_ref().is_none_or(|l| l.drawers) {
            let on = duels.drawer == Some(Drawer::Log);
            parts.push(act(kit, LOG, "Log", ActionStyle { toggled: Some(on), ..ActionStyle::default() }, None));
        }
        parts
    }

    /// The page's own row, and a phone's second at the table: how tall they stand, in dp, and they.
    fn rows(&self, kit: &Kit, app: &App, width: i32) -> (f32, Vec<Node>) {
        let phone = app.builder.form.phone();
        let client = app.held::<Client>();
        let pad = kit.px(16.0);
        let row = |tall: f32, parts: Vec<Node>| {
            Node::row(kit.px(12.0), Bias::CENTER, parts).outside(vec![
                Modifier::FillMaxWidth,
                Modifier::Height(kit.px(tall)),
                Modifier::Padding(pad, 0, pad, 0),
            ])
        };
        let mut parts = Vec::new();
        parts.extend((!phone).then(|| kit.label("The Lounge", false)));
        let nick = client.and_then(Client::member).map(|m| m.nick.clone()).unwrap_or_default();
        parts.push(kit.words(&nick, false, true));
        let table = self.at_the_table(kit, app, phone);
        let screens = if self.playing { &["Lobby", "Decks", "Table"][..] } else { &["Lobby", "Decks"] };
        let on = match self.screen {
            Screen::Lobby => 0,
            Screen::Decks => 1,
            Screen::Table => 2,
        };
        let screens = choice(kit, SCREEN, screens, on);
        // A phone on its side has no height for a second row, and the width for one.
        let across = |node: &Node| measure(node, Constraints::up_to(INFINITY, INFINITY)).bounds.width + kit.px(12.0);
        let long: i32 = parts.iter().chain(&table).chain([&screens]).map(across).sum();
        let second = phone && !table.is_empty() && long > width - 2 * pad;
        parts.push(Node::space().weighted(1.0, true));
        let mut below = Vec::new();
        if second {
            below = table;
        } else {
            parts.extend(table);
        }
        parts.push(screens);
        let mut rows = vec![row(ROW, parts)];
        if second {
            rows.push(row(SECOND, below));
        }
        (if second { ROW + SECOND } else { ROW }, rows)
    }

    /// Whether `screen` is the one on show: a field of another has none of the keys, or the table's would go to a line nobody sees.
    fn shows(&self, screen: Screen) -> bool {
        self.screen == screen
    }

    /// An input to the passcode's or the name's field. Whether it was its.
    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        let code = writing.name == CODE;
        let (kept, most) = if code { (&mut self.code, CODE_MOST) } else { (&mut self.nick, NICK_MOST) };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Changed => {
                *kept = writing.field.text().chars().take(most).collect();
                writing.kept(kept.clone());
            }
            Wrote::Done => self.goes_in(),
        }
        true
    }

    /// The passcode given, or the name.
    fn goes_in(&mut self) {
        match self.stage {
            Stage::Passcode if !kotlin::is_blank(&self.code) && !self.entering => {
                (self.entering, self.problem) = (true, None);
                self.asks.push(Asks::Enter(json!({ "passcode": self.code }).to_string()));
            }
            Stage::Name => {
                self.problem = None;
                self.joins();
            }
            _ => {}
        }
    }

    fn chose(&mut self, app: &mut App, name: &str) -> bool {
        let at = |prefix: &str| name.strip_prefix(prefix).and_then(|i| i.parse::<usize>().ok());
        if name != CONCEDE {
            self.conceding = false;
        }
        match name {
            CODE => self.writing = Some(secret(&self.code)),
            NAME => self.writing = Some(Writing::new(NAME, &self.nick, false)),
            COME_IN | JOIN => self.goes_in(),
            AGAIN if self.outdated => self.asks.push(Asks::Reload),
            // Asked who it is first: the passcode may be another since.
            AGAIN => {
                self.stage = Stage::Loading("Joining the Lounge");
                self.asks.push(Asks::Me);
            }
            LOG => app.with(|duels: &mut Duels, _| {
                duels.drawer = if duels.drawer == Some(Drawer::Log) { None } else { Some(Drawer::Log) };
            }),
            CONCEDE => {
                let sure = self.conceding;
                self.conceding = !sure;
                if sure {
                    app.with(|duels: &mut Duels, app| duels.run_line(app, "concede"));
                }
            }
            _ => {
                if let Some(screen) = at(SCREEN) {
                    self.screen = [Screen::Lobby, Screen::Decks, Screen::Table][screen.min(2)];
                    self.decks.deleting = None;
                    if app.builder.cards.size() == 0 {
                        self.asks.push(Asks::Cards);
                    }
                } else if let Some(sight) = at(SEES).filter(|at| *at < SIGHTS.len()) {
                    self.sight = sight;
                    self.asks.push(Asks::Keep(SIGHT, Some(SIGHTS[sight].0.to_string())));
                } else {
                    return app.with(|duels: &mut Duels, _| chose_who_hears(duels, name));
                }
            }
        }
        true
    }
}

/// `held` scrolled down the page, called `name`, with a margin round it.
pub(super) fn scrolled(kit: &Kit, app: &App, name: &str, held: Node) -> Node {
    let pad = kit.px(24.0);
    held.outside(vec![
        Modifier::Named(name.into()),
        Modifier::FillMaxSize,
        Modifier::VerticalScrolled(0, app.scrolled(name)),
        Modifier::Padding(pad, pad, pad, pad),
    ])
}

impl GuestPage {
    fn at_table(app: &App) -> bool {
        app.held::<Guest>().is_some_and(|guest| guest.stage == Stage::In && guest.screen == Screen::Table)
    }

    /// Something done with the page's own hands, with the friend's side of the Lounge beside it.
    fn with<R>(app: &mut App, does: impl FnOnce(&mut Guest, &mut App, &mut Client) -> R) -> R {
        app.with(|guest: &mut Guest, app| app.with(|client: &mut Client, app| does(guest, app, client)))
    }
}

impl Page for GuestPage {
    fn id(&self) -> PageId {
        PageId::Duel
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        let (Some(guest), none) = (app.held::<Guest>(), Client::default()) else { return Node::space() };
        let client = app.held::<Client>().unwrap_or(&none);
        // What a soft keyboard leaves of the page; the table keeps its place under it, and its log's box stands over it.
        let covered = if Self::at_table(app) { 0 } else { app.ime.clamp(0, room.height) };
        let room = Room { height: room.height - covered, ..room };
        let short = covered > 0 && guest.stage == Stage::In && guest.screen == Screen::Decks;
        let looked_for = if short { guest.decks.looked_for(kit, app, client, room) } else { None };
        let held = match &guest.stage {
            _ if looked_for.is_some() => looked_for.unwrap_or_else(Node::space),
            Stage::Checking => Node::space(),
            Stage::Loading(what) => middle(kit.working(what, None)),
            Stage::Passcode | Stage::Name => guest.asking(kit, room),
            Stage::Away(why) => {
                let primary = ActionStyle { primary: true, ..ActionStyle::default() };
                let parts = vec![kit.words(why, false, false), act(kit, AGAIN, "Join again", primary, None)];
                middle(Node::column(kit.px(12.0), Bias::CENTER, parts))
            }
            Stage::In => {
                let (tall, mut rows) = guest.rows(kit, app, room.width);
                let used = kit.px(tall);
                let left = Room { top: room.top + used, height: (room.height - used).max(0), ..room };
                let shown = match guest.screen {
                    Screen::Lobby => scrolled(kit, app, "scroll:lobby", guest.lobby.body(kit, app, client, true)),
                    Screen::Decks => guest.decks.body(kit, app, client, left),
                    Screen::Table => {
                        self.duel.area(kit, app, left, || middle(kit.working("Waiting for the table", None)))
                    }
                };
                rows.push(shown.weighted(1.0, true));
                Node::column(0, Bias::START, rows).with(Modifier::FillMaxSize)
            }
        };
        let held = if covered > 0 {
            held.outside(vec![Modifier::FillMaxSize, Modifier::Padding(0, 0, 0, covered)])
        } else {
            held
        };
        if guest.tries.is_none() {
            return held;
        }
        // Over the page, on paper of its own: nothing of it is lost meanwhile.
        // Of a seat only while one of theirs is kept: a phone that slept longer had none, nor had whoever watched.
        let now = app.held::<Duels>().map_or(0, Duels::now);
        let kept = guest.left.as_ref().is_some_and(|left| now.saturating_sub(left.at) < TRIES_FOR);
        let words = format!("{RECONNECTING}\u{2026}{}", if kept { " your seat is kept for you." } else { "" });
        let (x, y) = (kit.px(16.0), kit.px(4.0));
        let banner = kit.words(&words, true, false).outside(vec![
            Modifier::HeightIn(0, INFINITY),
            crate::pages::duel::over(kit),
            Modifier::Padding(x, y, x, y),
        ]);
        // Right under the page's own row: what stands below keeps its words whole.
        let banner = banner.outside(vec![Modifier::Padding(0, kit.px(ROW), 0, 0)]);
        Node::stack((Bias::CENTER, Bias::START), vec![held, banner]).with(Modifier::FillMaxSize)
    }

    fn over(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Vec<Node> {
        if Self::at_table(app) { self.duel.over(kit, app, window) } else { Vec::new() }
    }

    fn chose(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str) -> Outcome {
        let known = Self::with(app, |guest, app, client| {
            if guest.chose(app, name) || guest.decks.chose(app, client, name, &mut guest.asks) {
                return true;
            }
            match guest.lobby.chose(app, client, name) {
                Went::Elsewhere => return false,
                Went::Done => {}
                Went::Waits(at) => drop(waits_for(app, at)),
                Went::Table => guest.screen = Screen::Table,
                Went::Decks => guest.screen = Screen::Decks,
            }
            true
        });
        if known { Outcome::done() } else { self.duel.chose(app, drawn, name) }
    }

    fn menu(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, at: (f32, f32)) -> Outcome {
        let moved = Self::with(app, |guest, app, _| guest.decks.moves(app, name));
        if moved { Outcome::done() } else { self.duel.menu(app, drawn, name, at) }
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        let took = Self::with(app, |guest, app, client| {
            guest.takes(&input)
                || guest.shows(Screen::Decks) && guest.decks.finds(app, client, &input)
                || guest.shows(Screen::Lobby) && guest.lobby.takes(client, &input)
        });
        if took {
            return Outcome::done();
        }
        let checks = Self::with(app, |guest, _, client| guest.decks.ticks(client, time));
        if Self::at_table(app) {
            return self.duel.input(app, drawn, input, time);
        }
        Outcome { redraw: checks, ..Outcome::default() }
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        Self::at_table(app) && self.duel.settle(app, drawn)
    }

    fn wakes(&self, app: &App) -> Option<i64> {
        let table = Self::at_table(app).then(|| self.duel.wakes(app)).flatten();
        table.into_iter().chain(app.held::<Guest>().and_then(|guest| guest.decks.due())).min()
    }

    fn edits(&mut self, app: &mut App, change: &mut dyn FnMut(&mut Field)) -> bool {
        let own = app.with(|guest: &mut Guest, _| {
            parts::edits(&mut guest.writing, change)
                || guest.shows(Screen::Decks) && guest.decks.edits(change)
                || guest.shows(Screen::Lobby) && guest.lobby.edits(change)
        });
        own || Self::at_table(app) && self.duel.edits(app, change)
    }

    fn field<'a>(&'a self, app: &'a App) -> Option<&'a str> {
        let guest = app.held::<Guest>()?;
        let own = guest.writing.as_ref().map(|w| w.field.text());
        let table = || Self::at_table(app).then(|| self.duel.field(app)).flatten();
        let decks = || guest.shows(Screen::Decks).then(|| guest.decks.field_says()).flatten();
        let lobby = || guest.shows(Screen::Lobby).then(|| guest.lobby.field_says()).flatten();
        own.or_else(decks).or_else(lobby).or_else(table)
    }

    fn stands(&self, app: &App) -> Option<String> {
        Self::at_table(app).then(|| self.duel.stands(app)).flatten()
    }

    fn among(&self, app: &App) -> Option<String> {
        Self::at_table(app).then(|| self.duel.among(app)).flatten()
    }

    fn asked(&mut self, app: &mut App, drawn: &Drawn<'_>, name: &str, ask: Ask) -> Option<Outcome> {
        Self::at_table(app).then(|| self.duel.asked(app, drawn, name, ask)).flatten()
    }

    fn scope(&self, app: &App, context: &mut DeskContext) {
        if Self::at_table(app) {
            self.duel.scope(app, context);
        }
    }

    fn unwinds(&self, app: &App, flags: &mut BackFlags) {
        if Self::at_table(app) {
            self.duel.unwinds(app, flags);
        }
    }

    fn unwind(&mut self, app: &mut App, what: Unwind) {
        self.duel.unwind(app, what);
    }

    fn run(&mut self, app: &mut App, drawn: &Drawn<'_>, action: DeskAction) -> Outcome {
        if Self::at_table(app) { self.duel.run(app, drawn, action) } else { Outcome::taken() }
    }

    fn open(&mut self, app: &mut App, _: Option<&str>) {
        self.duel.open(app, None);
    }

    fn close(&mut self, app: &mut App) {
        self.duel.close(app);
    }
}
