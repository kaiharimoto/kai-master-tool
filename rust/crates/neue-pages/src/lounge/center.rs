//! The Lounge as the app holds it (`LoungeCenter.kt`): open or closed, its passcode, whose hash alone is kept with the app's
//! keys, Cloudflare's tunnel, and the person's own place in it. They join as the host, beside it, and sit or watch at a room's
//! table on the duel page like any friend in a browser.
//!
//! The door is not the pages' to open: the app hands the ways to it ([`opened_by`]). What the door's threads and the tunnel tell
//! comes down one channel, each with the number of the opening it is of, and is answered on the window's thread, so many at a
//! time; while it is full, the door reads nothing more. A clock of its own ticks while the Lounge is open, and nothing runs
//! while it is closed.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::deck::deck_validator::IssueSeverity;
use neue_core::duel::lounge::lounge_auth;
use neue_core::duel::lounge::lounge_probe::{self, Probe, Verdict};
use neue_core::duel::lounge::lounge_wire::{self, LoungeWire};
use neue_core::duel::lounge::room_kept::{self, KEY};
use neue_core::duel::lounge::tunnel_token;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::sync::sha256::hex_text;
use neue_store::secrets::Secrets;

use super::cards;
use super::client::Client;
use super::host::guests::{self, Guest};
use super::host::kept::Keeps;
use super::host::{Around, Cards, LoungeHost};
use super::speaker::Players;
use crate::library::now;
use crate::pages::duel::duels::Duels;
use crate::shell::{App, Held, Waker};
use crate::tools::Host;
use crate::work::{Came, Work};

/// `UNKEPT`: how the problem begins when a passcode could not be kept.
const UNKEPT_PASSCODE: &str = "The passcode could not be kept";
/// `PASSCODE`: what the passcode's hash is kept as among the app's keys.
pub const PASSCODE: &str = "lounge:passcode";
/// `TUNNEL`: and the tunnel's token.
pub const TUNNEL: &str = "lounge:tunnel";
/// What the rooms are sealed with where they are kept through a crash.
pub const ROOMS: &str = "lounge:rooms";
/// How many keys of before are kept, where one app after another ended before it had written the rooms anew.
const OLDER: usize = 4;
/// The app's own window, among the connections: the door's own begin after it.
const HERE: u64 = 0;
/// What is told and not heard yet: past this the door waits, and reads nothing more.
const WAITING: usize = 64;
/// How much is heard at a time, before the window is drawn again.
const AT_ONCE: usize = 32;
/// And for how long, whatever is asked: what is over it waits for the next frame.
const HEARS_FOR: Duration = Duration::from_millis(8);
/// How often the Lounge looks at the clock: for seats held too long, and for a game's end to stand.
const TICK: Duration = Duration::from_secs(5);
/// How long what this computer was seen to have is taken as it was.
const LOOKS: Duration = Duration::from_secs(5);
/// How long the first cards are waited for.
const WRITING: Duration = Duration::from_secs(10);

/// How long the app has run, by a clock that is never set.
fn running() -> Duration {
    static BEGAN: LazyLock<Instant> = LazyLock::new(Instant::now);
    BEGAN.elapsed()
}

/// What a browser is told with, a message by its text; none lets it go.
pub type Says = Box<dyn Fn(Option<String>) + Send>;
/// A line of the tunnel's.
pub type Line = Arc<dyn Fn(&str) + Send + Sync>;
/// And its end, with its code.
pub type Ended = Arc<dyn Fn(i32) + Send + Sync>;

/// The door open: what holds it so, and its own word for itself, which *Test the address* knows it by.
pub struct Opened {
    /// Let go of, it shuts.
    pub holds: Box<dyn Holds>,
    /// Its id.
    pub id: String,
}

/// What holds a door open until it is let go of.
pub trait Holds {
    /// It answers on this computer's network too from now on, and nobody in it is disturbed.
    ///
    /// # Errors
    ///
    /// Why it cannot, in words.
    fn network(&self) -> Result<(), String>;
}

/// The ways to a door, as the app has them (`neue_net`'s `door` and `tunnel`).
pub trait Ways {
    /// The door opened for `house`, on a port of this computer, and on its network when `lan`; why it could not be.
    ///
    /// # Errors
    ///
    /// In words: most often the port is in use.
    fn open(&self, house: Arc<House>, port: u16, lan: bool) -> Result<Opened, String>;
    /// The tunnel wanted by the Lounge, or started afresh when it is wanted already.
    ///
    /// # Errors
    ///
    /// Why it does not run, in words.
    fn tunnel(&self, line: Line, ended: Ended) -> Result<(), String>;
    /// The tunnel wanted no longer.
    fn release(&self);
    /// Whether `cloudflared` is on this computer.
    fn installed(&self) -> bool;
    /// This computer's address on its own network.
    fn lan(&self) -> Option<String>;
    /// What the person's own address answers from outside: its status and the beginning of its words, or why none came.
    fn knock(&self) -> fn(&str) -> Result<(u16, String), String>;
    /// Numbers nobody can tell beforehand.
    fn chance(&self) -> fn() -> u64;
}

/// Something told by a thread of the door's.
enum Told {
    /// Whom a browser's cookie names, before it opened.
    Came(u64, String),
    Opened(u64, Says),
    /// What a browser said, read where it arrived and not on the window's thread.
    Heard(u64, Box<LoungeWire>),
    Gone(u64),
    Line(String),
    Ended(i32),
    Tick,
}

/// The cards the door hands out.
#[derive(Default)]
struct Pool {
    /// Which of the pools it was given this is; 0 before the first.
    of: u64,
    written: Arc<Vec<u8>>,
    /// Every passcode of theirs.
    known: HashSet<i32>,
}

/// What the door's threads ask while it is open: they never touch the app itself.
pub struct House {
    secrets: Secrets,
    pool: Mutex<Pool>,
    /// The first of them are here.
    there: Condvar,
    tells: SyncSender<(u64, Told)>,
    number: u64,
    waker: Mutex<Waker>,
    shut: AtomicBool,
    /// Everybody the Lounge knows again, by their tokens' hashes.
    friends: Mutex<HashSet<String>>,
    /// The connections there are, for the settings' count.
    pub guests: AtomicU64,
}

impl House {
    fn tell(&self, told: Told) {
        if !self.shut.load(Ordering::SeqCst) && self.tells.send((self.number, told)).is_ok() {
            self.waker.lock().unwrap_or_else(PoisonError::into_inner).wake();
        }
    }

    /// The passcode's hash, as it is kept now.
    pub fn passcode(&self) -> Option<String> {
        self.secrets.get(PASSCODE)
    }

    /// Every card, and which text of them this is.
    pub fn cards(&self) -> (u64, Arc<Vec<u8>>) {
        // The first are written as the door opens: whoever is there sooner waits for them, on a thread of their own.
        let kept = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        let waits = self.there.wait_timeout_while(kept, WRITING, |kept| kept.of == 0);
        let (kept, _) = waits.unwrap_or_else(PoisonError::into_inner);
        (kept.of, Arc::clone(&kept.written))
    }

    /// The cards written for the door, unless later ones already are.
    fn given(&self, of: u64, cards: &[Card]) {
        let written = Arc::new(cards::written(cards));
        let known = cards.iter().flat_map(Card::passcodes).map(|id| id.0).collect();
        let mut kept = self.pool.lock().unwrap_or_else(PoisonError::into_inner);
        if of > kept.of {
            *kept = Pool { of, written, known };
            self.there.notify_all();
        }
    }

    /// Whether a passcode is a card's of the app's.
    pub fn knows(&self, passcode: i32) -> bool {
        self.pool.lock().unwrap_or_else(PoisonError::into_inner).known.contains(&passcode)
    }

    /// Whether whoever goes by this token has been at the Lounge, and was not let go of.
    pub fn knows_friend(&self, token: &str) -> bool {
        self.friends.lock().unwrap_or_else(PoisonError::into_inner).contains(&hex_text(token))
    }

    /// Whom the cookie of a browser that opens now names.
    pub fn came(&self, guest: u64, token: &str) {
        self.tell(Told::Came(guest, token.to_string()));
    }

    /// A browser was let in.
    pub fn opened(&self, guest: u64, says: Says) {
        self.guests.fetch_add(1, Ordering::SeqCst);
        self.tell(Told::Opened(guest, says));
    }

    /// It said something.
    pub fn heard(&self, guest: u64, message: &str) {
        // What is no message says nothing.
        if let Some(wire) = lounge_wire::decode(message) {
            self.tell(Told::Heard(guest, Box::new(wire)));
        }
    }

    /// It is gone.
    pub fn gone(&self, guest: u64) {
        self.guests.fetch_sub(1, Ordering::SeqCst);
        self.tell(Told::Gone(guest));
    }
}

/// The Lounge while it is open.
struct Open {
    number: u64,
    host: LoungeHost,
    house: Arc<House>,
    opened: Opened,
    /// It answers on this computer's network, and not this computer alone: as Local network was when it was opened, or since.
    wide: bool,
    /// That by the person's press in the Lounge's window: it answers at one address, which is asked after as the computer goes from one network
    /// to another.
    follows: bool,
    /// The address it is known by there, as it was last looked at.
    at: Option<String>,
    says: HashMap<u64, Says>,
    /// The cards the door was given, and how many times it was.
    pool: Option<Arc<CardIndex>>,
    pools: u64,
}

/// `LoungeCenter`.
pub struct Center {
    ways: Option<Box<dyn Ways>>,
    secrets: Option<Secrets>,
    open: Option<Open>,
    tells: SyncSender<(u64, Told)>,
    told: Receiver<(u64, Told)>,
    openings: u64,
    /// What this computer was last seen to have, and when: the settings ask as often as they are laid.
    looked: Cell<Option<(Instant, bool)>>,
    lan: RefCell<Option<(Instant, Option<String>)>>,
    /// What went wrong, until it is opened again.
    pub problem: Option<String>,
    /// What the tunnel said last: connecting, connected, or why it stopped.
    pub tunnel: Option<String>,
    /// Whether a passcode is kept.
    pub has_passcode: bool,
    /// Whether a tunnel's token is.
    pub has_token: bool,
    hashing: Option<Work<Result<(), String>>>,
    checking: Option<Work<Probe>>,
    /// What the last check of the address came to.
    pub check: Option<Probe>,
    /// The clock a frame's hearing is held to.
    pub clock: fn() -> Duration,
}

impl Held for Center {
    fn make(_: &App) -> Self {
        let (tells, told) = sync_channel(WAITING);
        Center {
            ways: None,
            secrets: None,
            open: None,
            tells,
            told,
            openings: 0,
            looked: Cell::default(),
            lan: RefCell::default(),
            problem: None,
            tunnel: None,
            has_passcode: false,
            has_token: false,
            hashing: None,
            checking: None,
            check: None,
            clock: running,
        }
    }
}

impl Held for Client {
    fn make(_: &App) -> Self {
        Client::default()
    }
}

/// From now on the Lounge may be opened through `ways`, its passcode and token kept in `secrets`.
pub fn opened_by(app: &mut App, ways: Box<dyn Ways>, secrets: Secrets) {
    app.with(|center: &mut Center, _| {
        center.has_passcode = secrets.get(PASSCODE).is_some();
        center.has_token = secrets.get(TUNNEL).is_some();
        (center.ways, center.secrets) = (Some(ways), Some(secrets));
    });
}

/// Whether a token for the tunnel is kept.
pub fn has_token(app: &App) -> bool {
    app.held::<Center>().is_some_and(|center| center.has_token)
}

/// Whether a passcode is kept.
pub fn has_passcode(app: &App) -> bool {
    app.held::<Center>().is_some_and(|center| center.has_passcode)
}

/// Whether there is a way to a door at all: a computer's alone.
pub fn available(app: &App) -> bool {
    app.held::<Center>().is_some_and(|center| center.ways.is_some())
}

/// Whether the Lounge is open.
pub fn is_open(app: &App) -> bool {
    app.held::<Center>().is_some_and(|center| center.open.is_some())
}

/// What the tunnel's line says to the person; none when it is nothing for them (`tunnelSaid`).
fn tunnel_said(line: &str, address: &str, now: Option<&str>) -> Option<String> {
    if line.contains("Registered tunnel connection") {
        let at = if kotlin::is_blank(address) { "your address" } else { address };
        Some(format!("Connected: friends can come in at {at}"))
    } else if line.contains("Unauthorized") || line.contains("Invalid tunnel secret") {
        Some("Cloudflare refused the token: paste it again".into())
    } else if line.contains(" ERR ") && !now.is_some_and(|now| now.starts_with("Connected")) {
        let why: String = line.split_once(" ERR ").map_or("", |(_, why)| why).chars().take(80).collect();
        Some(format!("Connecting\u{2026} ({why})"))
    } else {
        None
    }
}

impl Center {
    /// Whether it is open.
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    /// How many browsers are at the door.
    pub fn guests(&self) -> u64 {
        self.open.as_ref().map_or(0, |open| open.house.guests.load(Ordering::SeqCst))
    }

    /// The host itself, for a test to look at.
    pub fn host(&self) -> Option<&LoungeHost> {
        self.open.as_ref().map(|open| &open.host)
    }

    /// Who has been at the Lounge, whoever was there last first.
    ///
    /// # Errors
    ///
    /// Their list does not read, in words.
    pub fn known(&self, app: &App) -> Result<Vec<Guest>, String> {
        self.open.as_ref().map_or_else(|| guests::of(app.folder.clone()), |open| Ok(open.host.guests()))
    }

    /// One of them let go of, and their decks at it with them.
    ///
    /// # Errors
    ///
    /// Why they are still there, in words.
    pub fn lets_go(&mut self, app: &mut App, id: &str) -> Result<(), String> {
        let Some(open) = &mut self.open else { return guests::let_go(app.folder.clone(), id) };
        let mut done = Ok(());
        around(app, |around| done = open.host.lets_go(id, around));
        self.settle(app);
        done
    }

    /// Whether `cloudflared` is on this computer.
    pub fn installed(&self) -> bool {
        let seen = self.looked.get().filter(|(at, _)| at.elapsed() < LOOKS);
        seen.map_or_else(
            || {
                let is = self.ways.as_ref().is_some_and(|ways| ways.installed());
                self.looked.set(Some((Instant::now(), is)));
                is
            },
            |(_, is)| is,
        )
    }

    /// The address to give a friend (`LoungePrefs.toShare`): the person's own, else this computer's on its network while
    /// friends may come in over it. `None` while none works from another device: `localhost` is the friend's own (B1037).
    pub(crate) fn to_share(&self, app: &App) -> Option<String> {
        let prefs = &app.settings().lounge;
        if !neue_core::kotlin::is_blank(&prefs.address) {
            return Some(prefs.address.clone());
        }
        // Turned on since the door was opened, it is so from the next time.
        let wide = self.open.as_ref().map_or(prefs.lan, |open| open.wide);
        let ip = self.lan().filter(|_| wide)?;
        Some(format!("http://{ip}:{}", prefs.port))
    }

    /// Whether friends have no way in as it stands: the door answers this computer alone, and no tunnel can lead to it.
    pub(crate) fn nobody_can_come(&self) -> bool {
        self.open.as_ref().is_some_and(|open| !open.wide) && !self.has_token
    }

    /// Local network turned on by the person, for the door that is open too: whoever is there stays.
    pub(crate) fn lets_the_network_in(&mut self, app: &mut App) {
        let at = self.lan();
        app.update_settings(|s| s.lounge.lan = true);
        let Some(open) = self.open.as_mut().filter(|open| !open.wide) else { return };
        match open.opened.holds.network() {
            Ok(()) => {
                (open.wide, open.follows, open.at, self.problem) = (true, true, at, None);
                if !self.has_token {
                    self.tunnel = Some(self.no_token());
                }
            }
            Err(why) => self.problem = Some(format!("The door does not answer on this network: {why}")),
        }
    }

    /// The door opened to the network by a press goes with the computer to another one: with no network, or where another program answers, it is
    /// this computer's alone until it can be more again. Whether that is another thing than before.
    fn follows_the_network(&mut self) -> bool {
        if self.open.as_ref().is_none_or(|open| !open.follows) {
            return false;
        }
        let lan = self.lan();
        let Some(open) = self.open.as_mut() else { return false };
        let wide = open.opened.holds.network().is_ok();
        let another = std::mem::replace(&mut open.wide, wide) != wide;
        // Another network may give it another address at which the door answers as well as before.
        let another = (std::mem::replace(&mut open.at, lan.clone()) != lan) | another;
        if another && !self.has_token {
            self.tunnel = Some(self.no_token());
        }
        another
    }

    /// What is said where the tunnel has no token.
    fn no_token(&self) -> String {
        if self.nobody_can_come() {
            "No tunnel token yet, and Local network is off: nobody but this computer can come in".into()
        } else {
            "No tunnel token yet: friends can only come in on this network".into()
        }
    }

    /// This computer's address on its own network.
    pub fn lan(&self) -> Option<String> {
        if let Some((_, lan)) = self.lan.borrow().as_ref().filter(|(at, _)| at.elapsed() < LOOKS) {
            return lan.clone();
        }
        let lan = self.ways.as_ref()?.lan();
        *self.lan.borrow_mut() = Some((Instant::now(), lan.clone()));
        lan
    }

    /// Whether the address is being asked after now.
    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    /// `setPasscode(passcode)`: kept as its hash, made off the window's thread; why it is none.
    ///
    /// # Errors
    ///
    /// What is wrong with it, in words.
    pub fn set_passcode(&mut self, app: &App, passcode: &str) -> Result<(), String> {
        let least = lounge_auth::MIN_LENGTH;
        if kotlin::length(passcode) < least {
            return Err(format!("At least {least} characters: it stands between the internet and this computer"));
        }
        let (Some(secrets), Some(ways)) = (self.secrets.clone(), &self.ways) else {
            return Err("There is no Lounge on this device".into());
        };
        let chance = ways.chance();
        let mut salt = [0; 16];
        for eight in salt.chunks_exact_mut(8) {
            eight.copy_from_slice(&chance().to_be_bytes());
        }
        let passcode = passcode.to_string();
        let begun = Work::begin("the Lounge's passcode", app.waker.clone(), move |_, tell| {
            tell.say(secrets.put(PASSCODE, &lounge_auth::hash(&passcode, &salt, lounge_auth::ITERATIONS)));
        });
        self.hashing = Some(begun?);
        Ok(())
    }

    /// The last passcode could not be kept, and the problem says so (`passcodeUnkept`).
    pub(crate) fn passcode_unkept(&self) -> bool {
        self.problem.as_deref().is_some_and(|why| why.starts_with(UNKEPT_PASSCODE))
    }

    /// `setTunnelToken(token)`: whatever was pasted, the token alone is kept; nothing pasted changes nothing.
    ///
    /// # Errors
    ///
    /// Why it could not be kept, in words.
    pub fn set_token(&mut self, pasted: &str) -> Result<(), String> {
        let Some(secrets) = &self.secrets else { return Err("There is no Lounge on this device".into()) };
        let token = tunnel_token::extract(pasted);
        // Nothing pasted is nothing to keep, and no reason to lose the one there is.
        if !token.is_empty() {
            secrets.put(TUNNEL, &token)?;
            self.has_token = true;
        }
        Ok(())
    }

    /// The tunnel's token kept no longer, on the person's own press; the Lounge's hold on a tunnel that runs with it is let go of.
    ///
    /// # Errors
    ///
    /// Why it is kept still, in words.
    pub fn forget_token(&mut self) -> Result<(), String> {
        let Some(secrets) = &self.secrets else { return Err("There is no Lounge on this device".into()) };
        secrets.remove(TUNNEL)?;
        self.has_token = false;
        if let Some(ways) = self.ways.as_ref().filter(|_| self.open.is_some()) {
            ways.release();
        }
        self.tunnel = None;
        Ok(())
    }

    /// `openLounge()`.
    pub fn open(&mut self, app: &mut App) {
        if self.open.is_some() {
            return;
        }
        self.problem = None;
        if !self.has_passcode {
            self.problem = Some("Set a passcode first: it is what friends type to come in".into());
            return;
        }
        if let Err(why) = self.begin(app) {
            self.problem = Some(why);
            return;
        }
        if app.settings().lounge.tunnel {
            self.start_tunnel(app);
        }
        self.settle(app);
    }

    fn begin(&mut self, app: &mut App) -> Result<(), String> {
        let (Some(ways), Some(secrets)) = (&self.ways, &self.secrets) else {
            return Err("There is no Lounge on this device".into());
        };
        let prefs = app.settings().lounge.clone();
        let port = u16::try_from(prefs.port).map_err(|_| format!("There is no port {}", prefs.port))?;
        self.openings += 1;
        let number = self.openings;
        let house = Arc::new(House {
            secrets: secrets.clone(),
            pool: Mutex::default(),
            there: Condvar::new(),
            tells: self.tells.clone(),
            number,
            waker: Mutex::new(app.waker.clone()),
            shut: AtomicBool::new(false),
            friends: Mutex::default(),
            guests: AtomicU64::new(0),
        });
        let opened = ways
            .open(Arc::clone(&house), port, prefs.lan)
            .map_err(|why| format!("The door could not open on port {}: {why}. Choose another port.", prefs.port))?;
        let clock = Arc::downgrade(&house);
        let ticks = move || {
            loop {
                thread::sleep(TICK);
                match clock.upgrade().filter(|house| !house.shut.load(Ordering::SeqCst)) {
                    Some(house) => house.tell(Told::Tick),
                    None => return,
                }
            }
        };
        let ticking = thread::Builder::new().name("the Lounge's clock".into()).spawn(ticks);
        ticking.map_err(|why| format!("The Lounge's clock could not be started: {why}"))?;
        // What a seat of Ai's studied is asked of the tools, so they are there.
        app.with(|_: &mut Host, _| ());
        let mut host = LoungeHost::new(app.folder.clone(), ways.chance());
        match rooms_keys(secrets, ways.chance()) {
            Ok((key, older)) => {
                host.keeps_rooms(Keeps { key, older, away: app.builder.away.clone(), zone: app.zone });
            }
            Err(why) => host.unsaid.push(format!(
                "The Lounge's duels are not kept on this computer as they go, so an app that crashed would lose them: {why}"
            )),
        }
        let mut open = Open {
            number,
            host,
            house,
            opened,
            wide: prefs.lan,
            at: None,
            follows: false,
            says: HashMap::new(),
            pool: None,
            pools: 0,
        };
        app.with(|client: &mut Client, _| {
            *client = Client::default();
            // Kotlin's window never asks, and shows its person none of their decks until they bring one.
            client.ask(LoungeWire::Decks);
        });
        around(app, |around| {
            open.host.resume(around);
            open.host.host_joins(HERE, &prefs.nick, around);
        });
        self.open = Some(open);
        Ok(())
    }

    /// `closeLounge()`: everyone told, every room's duel kept, and the door shut.
    pub fn close(&mut self, app: &mut App) {
        let Some(mut open) = self.open.take() else { return };
        app.with(|client: &mut Client, app| {
            app.with(|duels: &mut Duels, _| client.lost(duels));
            *client = Client::default();
        });
        around(app, |around| open.host.close(around));
        deliver(app, &mut open);
        open.house.shut.store(true, Ordering::SeqCst);
        // Nothing is sealed with it any more.
        if let Some(Err(why)) = self.secrets.as_ref().map(|secrets| secrets.remove(ROOMS)) {
            app.note(format!("The closed Lounge's key could not be taken off this computer: {why}"));
        }
        // The tunnel is shared: letting go of it stops it only when no other door wants it.
        if let Some(ways) = &self.ways {
            ways.release();
        }
        self.tunnel = None;
    }

    /// `startTunnel()`: wanted, or started afresh when it is.
    pub fn start_tunnel(&mut self, app: &App) {
        let (Some(ways), Some(open)) = (&self.ways, &self.open) else { return };
        if !self.has_token {
            self.tunnel = Some(self.no_token());
            return;
        }
        self.tunnel = Some("Connecting\u{2026}".into());
        let (lines, ends) = (Arc::downgrade(&open.house), Arc::downgrade(&open.house));
        let line = move |said: &str| {
            // Only what the person is told of it: its every line is not the window's to hear.
            if let Some(house) = lines.upgrade().filter(|_| tunnel_said(said, "", None).is_some()) {
                house.tell(Told::Line(said.to_string()));
            }
        };
        let ended = move |code| {
            if let Some(house) = ends.upgrade() {
                house.tell(Told::Ended(code));
            }
        };
        let _ = app;
        if let Err(why) = ways.tunnel(Arc::new(line), Arc::new(ended)) {
            self.tunnel = Some(why);
        }
    }

    /// `testAddress()`: the address asked from this computer, out through the internet and back in through the tunnel.
    pub fn test_address(&mut self, app: &App) {
        let Some(ways) = self.ways.as_ref().filter(|_| self.checking.is_none()) else { return };
        let prefs = &app.settings().lounge;
        let chance = ways.chance();
        let nonce = format!("{:016x}{:08x}", chance(), chance() >> 32);
        let failed = |words: &str| Some(Probe { verdict: Verdict::Fail, words: words.into() });
        let Some(url) = lounge_probe::url(&prefs.address, &nonce) else {
            self.check = failed("Type the address friends open first, such as duel.example.com.");
            return;
        };
        let Some(open) = &self.open else {
            self.check = failed("Open the Lounge first: the check knocks on its door.");
            return;
        };
        self.check = None;
        let (knock, door) = (ways.knock(), open.opened.id.clone());
        let (address, port) = (kotlin::trim(&prefs.address).to_string(), prefs.port);
        let begun = Work::begin("testing the Lounge's address", app.waker.clone(), move |_, tell| {
            let answer = knock(&url);
            let came = match &answer {
                Ok((status, body)) => {
                    lounge_probe::Came { status: Some(i32::from(*status)), body: Some(body), error: None }
                }
                Err(why) => lounge_probe::Came { status: None, body: None, error: Some(why) },
            };
            let asked = lounge_probe::Asked { nonce: &nonce, door: Some(&door), port, address: &address };
            tell.say(lounge_probe::read(&came, &asked));
        });
        match begun {
            Ok(work) => self.checking = Some(work),
            Err(why) => self.check = failed(&why),
        }
    }

    /// What was told since, answered. Whether anything is another thing to look at.
    fn hear(&mut self, app: &mut App) -> bool {
        let mut heard = self.hear_the_work(app);
        let begun = (self.clock)();
        for k in 1..=AT_ONCE {
            let Ok((number, told)) = self.told.try_recv() else { break };
            let Some(open) = self.open.as_mut().filter(|open| open.number == number) else { continue };
            match told {
                Told::Came(guest, token) => open.host.came(guest, token),
                Told::Opened(guest, says) => drop(open.says.insert(guest, says)),
                Told::Heard(guest, wire) => around(app, |around| open.host.hear(guest, *wire, around)),
                Told::Gone(guest) => {
                    open.says.remove(&guest);
                    around(app, |around| open.host.gone(guest, around));
                }
                Told::Tick => {
                    around(app, |around| open.host.tick(around));
                    heard |= self.follows_the_network();
                }
                Told::Line(line) => {
                    let address = &app.settings().lounge.address;
                    if let Some(said) = tunnel_said(&line, address, self.tunnel.as_deref()) {
                        self.tunnel = Some(said);
                        heard = true;
                    }
                }
                Told::Ended(code) => {
                    self.tunnel =
                        Some(format!("The tunnel stopped ({code}). Close and open the Lounge to start it again."));
                    heard = true;
                }
            }
            if k == AT_ONCE || (self.clock)().saturating_sub(begun) >= HEARS_FOR {
                app.waker.wake();
                break;
            }
        }
        if let Some(open) = self.open.as_mut().filter(|open| open.host.has_ai()) {
            around(app, |around| heard |= open.host.hear_ai(around));
        }
        self.settle(app) || heard
    }

    fn hear_the_work(&mut self, app: &mut App) -> bool {
        let mut heard = false;
        if let Some(came) = self.hashing.as_ref().and_then(Work::next) {
            heard = true;
            self.hashing = None;
            match came {
                Came::Found(Ok(())) => {
                    self.has_passcode = true;
                    if self.passcode_unkept() {
                        self.problem = None;
                    }
                }
                Came::Found(Err(why)) | Came::Died(why) => {
                    // The setup has gone on by now, so it is said in a note too; the passcode before it, if any, works still.
                    let words = format!("{UNKEPT_PASSCODE}: {why}");
                    app.note_lasting(words.clone(), 10_000);
                    self.problem = Some(words);
                }
                Came::Over => {}
            }
        }
        if let Some(came) = self.checking.as_ref().and_then(Work::next) {
            heard = true;
            self.checking = None;
            self.check = match came {
                Came::Found(probe) => Some(probe),
                Came::Died(why) => Some(Probe { verdict: Verdict::Fail, words: why }),
                Came::Over => None,
            };
        }
        heard
    }

    /// What this window asks taken to the host, what the host says given out, and what is to be kept kept, until there is no
    /// more of it. Whether there was any.
    fn settle(&mut self, app: &mut App) -> bool {
        let Some(open) = &mut self.open else { return false };
        open.follow_the_pool(app);
        let mut did = false;
        // An answer may ask for more; one that asks for itself stops here.
        for _ in 0..8 {
            let asks = app.with(|client: &mut Client, app| app.with(|duels: &mut Duels, app| client.asks(app, duels)));
            did |= !asks.is_empty();
            for ask in asks {
                around(app, |around| open.host.hear(HERE, ask, around));
            }
            if !deliver(app, open) {
                break;
            }
            did = true;
        }
        did
    }
}

/// A new key for the rooms of this opening, and those that rooms found from before may be sealed with; all are kept until nothing is.
fn rooms_keys(secrets: &Secrets, chance: fn() -> u64) -> Result<([u8; KEY], Vec<[u8; KEY]>), String> {
    // One that is only not to be read just now is never lost for it.
    let mut keys = room_kept::keys(&secrets.look(ROOMS)?.unwrap_or_default());
    keys.truncate(OLDER);
    let mut key = [0; KEY];
    for eight in key.chunks_exact_mut(8) {
        eight.copy_from_slice(&chance().to_be_bytes());
    }
    keys.insert(0, key);
    secrets.put(ROOMS, &room_kept::keys_text(&keys))?;
    Ok((key, keys.split_off(1)))
}

impl Open {
    /// The keys of before are forgotten. Where that fails they are as the Lounge closes, or opens again.
    fn newest_key_alone(&self) {
        let secrets = &self.house.secrets;
        if let Some(newest) = secrets.get(ROOMS).and_then(|kept| room_kept::keys(&kept).first().copied()) {
            drop(secrets.put(ROOMS, &room_kept::keys_text(&[newest])));
        }
    }

    /// The door hands out the cards the app has now, written away from the window: there may be thirteen thousand.
    fn follow_the_pool(&mut self, app: &App) {
        let cards = &app.builder.cards;
        if self.pool.as_ref().is_some_and(|given| Arc::ptr_eq(given, cards)) {
            return;
        }
        self.pool = Some(Arc::clone(cards));
        self.pools += 1;
        let (house, cards, of) = (Arc::clone(&self.house), Arc::clone(cards), self.pools);
        let writes = move || house.given(of, cards.cards());
        if thread::Builder::new().name("the Lounge's cards".into()).spawn(writes).is_err() {
            self.house.given(of, app.builder.cards.cards());
        }
    }
}

/// `does` with the time, the cards and the builder's rules in force. Before the cards are here every one would read as unknown,
/// and nothing is checked.
fn around(app: &mut App, does: impl FnOnce(&Around<'_>)) {
    app.with(|duels: &mut Duels, app| {
        let builder = &app.builder;
        let rules = builder.rules();
        let find = |id: CardId| builder.cards.by_id(id);
        let check = |deck: &Deck| -> Vec<String> {
            let found = rules.validate(deck, find, &builder.today).issues.into_iter();
            found.filter(|issue| issue.severity == IssueSeverity::Error).map(|issue| issue.message).collect()
        };
        let (words, mark) = (rules.words(), builder.rules_mark());
        let checked = (builder.cards.size() > 0).then_some((words.as_str(), &check as &dyn Fn(&Deck) -> Vec<String>));
        let ai = app.settings().ai.enabled.then(|| Players::of(app, duels));
        let marked = || builder.marked();
        let (catalog, cards) = (&duels.pool(app), Some(&find as Cards<'_>));
        does(&Around { now: now(), catalog, cards, rules: checked, mark, marked: &marked, ai });
    });
}

/// What the host has to say, to whom it is said; and its duels kept with this window's own. Whether there was anything.
fn deliver(app: &mut App, open: &mut Open) -> bool {
    let told = open.host.told();
    let (kept, results) = (std::mem::take(&mut open.host.kept), std::mem::take(&mut open.host.results));
    let did = !told.is_empty() || !kept.is_empty() || !results.is_empty();
    // A new board begins at its top, wherever the last one was left.
    if told.iter().any(|(to, wire)| *to == HERE && matches!(wire, Some(LoungeWire::Siding(_)))) {
        app.scrolls.remove(super::desk::LOBBY_LIST);
    }
    app.with(|client: &mut Client, app| {
        app.with(|duels: &mut Duels, app| {
            for (to, wire) in told {
                match (to, wire) {
                    (HERE, Some(wire)) => client.hear(app, duels, wire),
                    (HERE, None) => {}
                    (guest, wire) => {
                        let text = wire.as_ref().map(lounge_wire::encode).transpose();
                        if let (Some(says), Ok(text)) = (open.says.get(&guest), text) {
                            says(text);
                        }
                    }
                }
            }
            for result in results {
                duels.keep_result(result);
            }
            for (name, game) in kept {
                duels.keep_replay(&name, &game);
            }
            open.host.keep_rooms(now());
            if let Some(friends) = open.host.friends() {
                *open.house.friends.lock().unwrap_or_else(PoisonError::into_inner) = friends;
            }
            if open.host.older_keys_are_done() {
                open.newest_key_alone();
            }
            for words in duels.unsaid.drain(..).chain(open.host.unsaid.drain(..)) {
                app.note(words);
            }
        });
    });
    did
}

/// What the door, the tunnel and this window asked, whatever page is on show. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    match app.held::<Center>() {
        Some(center) if center.ways.is_some() => app.with(|center: &mut Center, app| center.hear(app)),
        _ => false,
    }
}

/// The app is closing: whatever was open is closed as a press would close it, so no room's duel is lost.
pub fn shut(app: &mut App) {
    if is_open(app) {
        app.with(|center: &mut Center, app| center.close(app));
    }
}

/// What was just done in this window taken to the Lounge, while it is open.
pub(crate) fn follow(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    is_open(app) && (app.with(|center: &mut Center, app| center.settle(app)) | super::desk::follow(app))
}
