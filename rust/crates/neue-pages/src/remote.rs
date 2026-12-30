//! The remote as the window has it (`SettingsPage.kt`'s `RemoteRows`, `RemoteDoor.kt`): on a desk its door for paired phones,
//! and on a phone the desk it is paired with. What listens and what calls is the window's to hand over ([`desk_by`],
//! [`phone_by`]); a scene and a test have neither, and nothing here opens anything by itself.
//!
//! Ai turned off shuts the door at once, however it was turned off ([`follow`]).

mod panel;
mod swarm;

pub use crate::tray::decided;

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use neue_core::ai::remote::remote_devices;
use neue_core::ai::remote::remote_feed::RemoteFeed;
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::ai::swarm::campaign;
use neue_core::kotlin;

use crate::library::now;
use crate::pages::duel::ai_name;
use crate::qr::QrMatrix;
use crate::shell::{App, Held, Note, Waker};
use crate::webs::Webs;
use crate::work::{Came, Work};

/// How often a code on show looks at how long it has left, in milliseconds.
const SECOND: i64 = 1_000;

/// What the desk's phones are told of the window, and what their messages are held to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Now {
    /// Whether Ai is on.
    pub ai_on: bool,
    /// The saved deck open in the builder: its id, its name, and the web it is in.
    pub deck: Option<(String, String, Option<String>)>,
    /// The Lounge's address.
    pub address: String,
}

/// A phone paired with this desk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paired {
    /// What it calls itself.
    pub name: String,
    /// What it is known by.
    pub fingerprint: String,
    /// When it was paired; 0 where that is not known.
    pub paired_at: i64,
    /// When it was last here; 0 for never.
    pub last_seen: i64,
}

/// The desk's door (`RemoteDoor`). Asked on the window's own thread, so none of it waits for anybody.
pub trait Desk: Send + Sync {
    /// The window is as `now` says from here on.
    fn told(&self, now: &Now);
    /// `addresses()`: each network's words, and its address.
    fn addresses(&self) -> Vec<(String, String)>;
    /// `chosen(ai)`.
    fn chosen(&self) -> Option<String>;
    /// `choose(ai, address)`.
    ///
    /// # Errors
    ///
    /// It was not kept.
    fn choose(&self, address: &str) -> Result<(), String>;
    /// `open`.
    fn is_open(&self) -> bool;
    /// `open(ai)`.
    ///
    /// # Errors
    ///
    /// Why it is not open, in words.
    fn open(&self) -> Result<(), String>;
    /// `close()`.
    fn close(&self);
    /// `pairingCode()`.
    ///
    /// # Errors
    ///
    /// Why there is none, in words.
    fn pairing_code(&self) -> Result<String, String>;
    /// `windowLeft()`: the seconds a pairing code has left.
    fn window_left(&self) -> i64;
    /// `devices(ai)`.
    fn devices(&self) -> Vec<Paired>;
    /// The phones paired since this was last asked; `waker` is woken as one is.
    fn newly(&self, _waker: &Waker) -> Vec<Paired> {
        Vec::new()
    }
    /// `revoke(ai, fingerprint)`.
    ///
    /// # Errors
    ///
    /// It could not be forgotten, in words.
    fn revoke(&self, fingerprint: &str) -> Result<(), String>;
    /// `remoteMailDesk()`: the letters its phones sent through sync taken in, and what they are shown written for them. Whether
    /// anything was answered. It waits for the disk, and is not asked on the window's thread.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    fn take_letters(&self) -> Result<bool, String>;
    /// `remoteTells(whole)`: what its phones are shown written where the desk is another than it was, for the sync that is about to be. It
    /// waits for the disk, and is not asked on the window's thread. Unless `whole`, how far the work has come is no news.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    fn tells(&self, whole: bool) -> Result<(), String>;
    /// `throughDoor(ai)`.
    fn through_door(&self) -> bool;
    /// `setThroughDoor(ai, on)`.
    ///
    /// # Errors
    ///
    /// Why it is not so, in words.
    fn set_through_door(&self, on: bool) -> Result<(), String>;
}

/// How the phone stands with its desk just now (`PhoneRemote`'s own state).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Live {
    /// There is a line to it.
    pub connected: bool,
    /// A message is on its way: the prompt, the desk's answer.
    pub busy: bool,
    /// What went wrong last, or what the desk said it did.
    pub note: Option<String>,
    /// What it last showed.
    pub feed: Option<RemoteFeed>,
}

/// What sync brought of the desk, for a phone with no line to it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Letters {
    /// The desk as it last wrote.
    pub feed: Option<RemoteFeed>,
    /// Why what is there is not shown.
    pub problem: Option<String>,
    /// What it did with this phone's letters, by their numbers, the latest last.
    pub said: Vec<(i64, String)>,
}

/// The phone's side (`PhoneRemote`), as Settings and its own page show it. [`Phone::pair`], [`Phone::connect`], both sends and
/// [`Phone::letters`] wait for the network, the owner or the disk, and are never asked on the window's thread.
pub trait Phone: Send + Sync {
    /// What Ai is called here from now on: the owner's prompt says it.
    fn called(&self, ai: &str);
    /// `desk`: where the paired desk is, and since when.
    fn desk(&self) -> Option<(String, i64)>;
    /// `refusal()`: why this phone cannot be a remote.
    fn refusal(&self) -> Option<String>;
    /// A desk's code asked for, with the camera or from a picture: what is read comes to [`code_read`].
    fn scan(&self, camera: bool);
    /// `pair(text, phoneName, now)`: waits for the desk, so it is asked off the window's thread.
    ///
    /// # Errors
    ///
    /// Why it is not paired, in words.
    fn pair(&self, code: &str, name: &str, now: i64) -> Result<(), String>;
    /// `unpair()`.
    fn unpair(&self);
    /// How it stands with its desk.
    fn live(&self) -> Live;
    /// `watched()`: its page is on the screen.
    fn watched(&self);
    /// `closed()`: it left it. The line stays only while the desk has something going.
    fn closed(&self);
    /// `connect()`: why it could not is in [`Live::note`].
    fn connect(&self);
    /// `send(m, now, asked)`: signed after the owner's yes to words that say `asked`. What came of it is in [`Live::note`].
    fn send(&self, message: &RemoteMessage, now: i64, asked: &str);
    /// `sendBySync(m, now, asked)`: whether the letter was written.
    fn send_by_sync(&self, message: &RemoteMessage, now: i64, asked: &str) -> bool;
    /// `synced()` and `syncedReplies()`.
    fn letters(&self) -> Letters;
}

/// What the desk's door last said of itself.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct View {
    pub open: bool,
    pub addresses: Vec<(String, String)>,
    pub chosen: Option<String>,
    pub through: bool,
    pub devices: Vec<Paired>,
}

/// A code on show.
pub(crate) struct Code {
    pub picture: Rc<QrMatrix>,
    /// What it says, which no picture of the window and no words of it may.
    pub words: String,
    /// The seconds it has left.
    pub left: i64,
    /// When that is looked at again, on the window's clock; none until it was told the time.
    at: Option<i64>,
}

/// What the window holds of the remote.
#[derive(Default)]
pub struct Remote {
    desk: Option<Arc<dyn Desk>>,
    phone: Option<Arc<dyn Phone>>,
    now: Option<Now>,
    pub(crate) view: View,
    pub(crate) code: Option<Code>,
    pub(crate) problem: Option<String>,
    /// What the phone's side was last told.
    pub(crate) said: Option<String>,
    pairing: Option<Work<Result<(), String>>>,
    /// What sync last brought of the desk, read away from the window for [`desk_writes`].
    brought: Option<RemoteFeed>,
    bringing: Option<Work<Letters>>,
    /// Another sync ended while that was read.
    more: bool,
    /// The phones' letters being taken in.
    letters: Option<Work<Result<bool, String>>>,
    /// There is something for a sync to carry: a phone's letter, or a desk's answers.
    owes: bool,
    /// How many syncs there were: an open page reads what the last one brought.
    pub(crate) syncs: u64,
    /// The phone's page is open; the page itself says when it is not.
    pub(crate) open: Rc<Cell<bool>>,
}

impl Held for Remote {
    fn make(_: &App) -> Self {
        Self::default()
    }
}

/// `desk` is this window's door from now on.
pub fn desk_by(app: &mut App, desk: Arc<dyn Desk>) {
    app.with(|remote: &mut Remote, _| (remote.desk, remote.now) = (Some(desk), None));
    follow(app);
    reread(app);
}

/// `phone` is this device's side of a remote from now on.
pub fn phone_by(app: &mut App, phone: Arc<dyn Phone>) {
    app.with(|remote: &mut Remote, _| remote.phone = Some(phone));
    follow(app);
    bring(app);
}

/// `SWARM_FEED_FRESH_MS`: how long what sync brought is believed. The desk stops writing it when Ai is off or the app is closed,
/// and a campaign left running in an old one must not hold its deck's book for ever.
const FRESH_MS: i64 = 30 * 60_000;

/// `swarmWritesOnDesk(ai, deckId)`: whether the desk writes the guide book of `deck` now. On a phone or a tablet, the desk's feed,
/// as it is shown now or as sync last brought it, says that a campaign on the deck runs. On the desk itself its chapters take the
/// book's lock instead.
pub fn desk_writes(app: &App, deck: &str) -> bool {
    let Some(phone) = phone(app) else { return false };
    let live = phone.live().feed;
    let brought = held(app).and_then(|remote| remote.brought.as_ref());
    let Some(swarm) = live.as_ref().or(brought).and_then(|feed| feed.swarm.as_ref()) else { return false };
    let fresh = live.is_some() || now().saturating_sub(swarm.at) <= FRESH_MS;
    fresh && swarm.campaigns.iter().any(|card| card.deck == deck && card.state == campaign::RUNNING)
}

/// What sync brought of the desk read, on a phone, on a thread of its own.
fn bring(app: &mut App) {
    let Some(phone) = phone(app) else { return };
    let waker = app.waker.clone();
    app.with(|remote: &mut Remote, _| {
        remote.more = remote.bringing.is_some();
        if !remote.more {
            // One that cannot be begun is made good after the next sync.
            remote.bringing =
                Work::begin("what sync brought of the desk", waker, move |_, tell| tell.say(phone.letters())).ok();
        }
    });
}

/// What was read of the desk, once it is.
fn brought(app: &mut App) {
    let more = app.with(|remote: &mut Remote, _| {
        while let Some(came) = remote.bringing.as_ref().and_then(Work::next) {
            match came {
                Came::Found(letters) => remote.brought = letters.feed,
                Came::Died(_) => {}
                Came::Over => remote.bringing = None,
            }
        }
        remote.bringing.is_none() && std::mem::take(&mut remote.more)
    });
    if more {
        bring(app);
    }
}

pub use panel::open as open_desk;

pub(crate) fn held(app: &App) -> Option<&Remote> {
    app.held::<Remote>()
}

/// This window's door, where it has one.
pub(crate) fn desk(app: &App) -> Option<Arc<dyn Desk>> {
    held(app)?.desk.clone()
}

/// This device's side of a remote, where it is one.
pub(crate) fn phone(app: &App) -> Option<Arc<dyn Phone>> {
    held(app)?.phone.clone()
}

/// The window told to its door when it is another than it was: first of all whether Ai is on, without which nothing listens.
/// Whether the door said something that is on show now.
pub(crate) fn follow(app: &mut App) -> bool {
    if let Some(phone) = phone(app) {
        phone.called(ai_name(app));
    }
    let Some(door) = desk(app) else { return false };
    let newly = door.newly(&app.waker);
    let said = !newly.is_empty();
    for phone in newly {
        says_paired(app, phone);
    }
    let builder = &app.builder;
    let deck = builder.deck_id.as_ref().map(|id| {
        let web = app.held::<Webs>().and_then(|webs| webs.library().web_of(Some(id))).map(|web| web.id.clone());
        (id.clone(), builder.name.clone(), web)
    });
    let settings = app.settings();
    let now = Now { ai_on: settings.ai.enabled, deck, address: settings.lounge.address.clone() };
    if held(app).is_some_and(|remote| remote.now.as_ref() == Some(&now)) {
        return said;
    }
    door.told(&now);
    if !now.ai_on {
        shut(app);
    }
    app.with(|remote: &mut Remote, _| remote.now = Some(now));
    said
}

/// Says that a phone was paired, wherever the person is in the app by then: whoever saw the code may have been first with it.
fn says_paired(app: &mut App, phone: Paired) {
    let note = Note::new(remote_devices::paired(&phone.name));
    app.notes.say(note.with("Unpair", move |app| asked(app, |desk| desk.revoke(&phone.fingerprint))).lasting(60_000));
    reread(app);
}

/// `RemoteDoor.close()`: nothing listens, and no code is on show.
pub fn shut(app: &mut App) {
    let Some(door) = desk(app) else { return };
    door.close();
    app.with(|remote: &mut Remote, _| remote.code = None);
    reread(app);
}

/// What the door says of itself, read again.
pub(crate) fn reread(app: &mut App) {
    let Some(desk) = desk(app) else { return };
    let view = View {
        open: desk.is_open(),
        addresses: desk.addresses(),
        chosen: desk.chosen(),
        through: desk.through_door(),
        devices: desk.devices(),
    };
    app.with(|remote: &mut Remote, _| remote.view = view);
}

/// A sync has ended, called by whoever syncs: a desk takes in its phones' letters, on a thread of its own, and a phone's open
/// page reads what came.
pub fn synced(app: &mut App) {
    let (desk, waker) = (desk(app), app.waker.clone());
    app.with(|remote: &mut Remote, _| {
        remote.syncs += 1;
        if let Some(desk) = desk.filter(|_| remote.letters.is_none()) {
            // One that cannot be begun, or that failed, is made good after the next sync.
            remote.letters =
                Work::begin("the phones' letters", waker, move |_, tell| tell.say(desk.take_letters())).ok();
        }
    });
    bring(app);
}

/// Whether the phone's page is open, for which whoever syncs looks oftener.
pub fn is_open(app: &App) -> bool {
    held(app).is_some_and(|remote| remote.open.get())
}

/// Whether something is written for the next sync to carry, once for each: whoever syncs asks as the window ticks, and syncs
/// where the person lets it by itself.
pub fn owes_a_sync(app: &mut App) -> bool {
    if held(app).is_none() {
        return false;
    }
    brought(app);
    app.with(|remote: &mut Remote, _| {
        while let Some(came) = remote.letters.as_ref().and_then(Work::next) {
            match came {
                Came::Found(answered) => remote.owes |= answered.unwrap_or_default(),
                Came::Died(_) => {}
                Came::Over => remote.letters = None,
            }
        }
        std::mem::take(&mut remote.owes)
    })
}

/// A letter was written.
pub(crate) fn written(app: &mut App) {
    app.with(|remote: &mut Remote, _| remote.owes = true);
    app.waker.wake();
}

/// The settings turned from: what was said there is put down, and a code is not shown again.
pub(crate) fn left(app: &mut App) {
    if held(app).is_some() {
        app.with(|remote: &mut Remote, _| (remote.code, remote.problem, remote.said) = (None, None, None));
    }
}

/// Something asked of the door, and what came of it said until something else is.
pub(crate) fn asked(app: &mut App, ask: impl FnOnce(&dyn Desk) -> Result<(), String>) {
    let Some(desk) = desk(app) else { return };
    let problem = ask(&*desk).err();
    app.with(|remote: &mut Remote, _| remote.problem = problem);
    reread(app);
}

/// `Pair a phone`: a code shown for one, until it is used or its time is up.
pub(crate) fn pair(app: &mut App) {
    let Some(desk) = desk(app) else { return };
    let code = desk.pairing_code().and_then(|words| {
        QrMatrix::of(&words).map(|picture| (picture, words)).ok_or("The code could not be drawn.".to_string())
    });
    app.with(|remote: &mut Remote, _| match code {
        Ok((picture, words)) => {
            remote.code = Some(Code { picture: Rc::new(picture), words, left: desk.window_left(), at: None });
            remote.problem = None;
        }
        Err(why) => (remote.code, remote.problem) = (None, Some(why)),
    });
    reread(app);
}

/// When a code on show is next looked at; at once for one just shown, which was not told the time yet.
pub(crate) fn next(app: &App) -> Option<i64> {
    let code = held(app)?.code.as_ref()?;
    Some(code.at.unwrap_or(i64::MIN))
}

/// Time passed, or a thread had something to say. Whether anything on show is another.
pub(crate) fn tick(app: &mut App, time: i64) -> bool {
    let told = paired(app);
    if next(app).is_none_or(|at| time < at) {
        return told;
    }
    let left = desk(app).map_or(0, |desk| desk.window_left());
    let shows = app.with(|remote: &mut Remote, _| {
        if left <= 0 {
            remote.code = None;
        } else if let Some(code) = &mut remote.code {
            let was = std::mem::replace(&mut code.left, left);
            code.at = Some(time + SECOND);
            return was != left;
        }
        true
    });
    // Whoever paired meanwhile.
    let had = held(app).map(|remote| remote.view.clone());
    reread(app);
    told || shows || held(app).map(|remote| &remote.view) != had.as_ref()
}

/// What a scan of a desk's code read: the phone is paired with it, off the window's thread.
pub fn code_read(app: &mut App, texts: &[String]) {
    let Some(phone) = phone(app) else { return };
    let Some(code) = texts.iter().find(|text| text.starts_with("NMTR1:")).cloned() else {
        return said(app, "That is not a code from Neue's Remote on a computer.");
    };
    let (name, waker) = (app.device.clone(), app.waker.clone());
    app.with(|remote: &mut Remote, _| {
        // One at a time: a pairing makes the phone's keys anew.
        if remote.pairing.is_some() {
            return;
        }
        remote.said = None;
        match Work::begin("pairing", waker, move |_, tell| tell.say(phone.pair(&code, &name, now()))) {
            Ok(work) => remote.pairing = Some(work),
            Err(why) => remote.said = Some(why),
        }
    });
}

/// What the scan came to otherwise (`QrScan.NotFound`, `NoCamera`), said where it was asked for.
pub fn said(app: &mut App, words: &str) {
    app.with(|remote: &mut Remote, _| remote.said = Some(words.to_string()));
}

/// Whether the phone waits for a desk's answer.
pub(crate) fn pairing(app: &App) -> bool {
    held(app).is_some_and(|remote| remote.pairing.is_some())
}

/// What the desk answered a phone that would pair, once it has. Whether it did.
fn paired(app: &mut App) -> bool {
    if !pairing(app) {
        return false;
    }
    app.with(|remote: &mut Remote, _| {
        let Some(came) = remote.pairing.as_ref().and_then(Work::next) else { return false };
        remote.said = match came {
            Came::Found(Ok(())) => Some("Paired.".to_string()),
            Came::Found(Err(why)) | Came::Died(why) => Some(why),
            Came::Over => remote.said.take(),
        };
        remote.pairing = None;
        true
    })
}

/// `Unpair`, on the phone.
pub(crate) fn unpair(app: &mut App) {
    if let Some(phone) = phone(app) {
        phone.unpair();
        said(app, "Unpaired. Unpair it on the computer too, under Remote.");
    }
}

/// `m:ss` of `left` seconds.
pub(crate) fn clock(left: i64) -> String {
    format!("{}:{:02}", left / 60, left % 60)
}

/// Whether the Lounge has an address.
pub(crate) fn addressed(app: &App) -> bool {
    !kotlin::is_blank(&app.settings().lounge.address)
}
