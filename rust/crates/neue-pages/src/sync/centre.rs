//! Sync, for the app's lifetime (`SyncCenter.kt`): where this device syncs to, one sync at a time, what the last one did, and
//! when the next is due. It runs by itself as the app opens, a little after anything is saved, and every few minutes to see
//! what the others did.
//!
//! A sync has a thread of its own. What the window holds it asks for down a channel and waits ([`Remote`]); the window answers
//! as it looks ([`follow`]), so nothing the person does waits for a sync, and closing the app in the middle of one ends it as
//! a line cut does: nothing it had not finished is taken for agreed.
#![allow(clippy::case_sensitive_file_extension_comparisons)] // As Kotlin's `endsWith`: case for case.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::crew::crew_clearing;
use neue_core::ai::providers::providers::plain_http_allowed;
use neue_core::ai::remote::remote_mail;
use neue_core::ai::report::book::guide_book;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::prep::dates;
use neue_core::present::present_model::Presentation;
use neue_core::present::profile_plan::picture_names;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::stored::generated::SyncPrefs;
use neue_core::sync::cloud_sign_in::{self as sign_in, Cloud, CloudClient, CloudTokens, DRIVE};
use neue_core::sync::cloud_stores::GoogleDriveStore;
use neue_core::sync::gave_way::SaidOf;
use neue_core::sync::http::Http;
use neue_core::sync::own_place::OwnPlace;
use neue_core::sync::sha256;
use neue_core::sync::sync::{self as rules, DEVICES, GUIDE_RECOVERY, Runs, SyncError, SyncReport, SyncStore};
use neue_core::sync::sync_engine::ManifestCache;
use neue_core::sync::synced_deck::SyncedDeck;
use neue_core::sync::web_dav_store::{WebDavStore, untried};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

use super::art::Art;
use super::called::called;
use super::items::{Changed, Window};
use super::queue::{Checks, FULL_MS, Queue, Request};
use super::refused::{self, Refusal};
use super::stores::{self, HELD};
use super::window::{self, Came, DeckCame, Here, Put};
use super::{Who, left, memory, run_once, twice};
use crate::ai::crews::{self, Arrivals};
use crate::kept_pages;
use crate::library;
use crate::prep::Prep;
use crate::present::holder;
use crate::remote;
use crate::shell::{App, BookLock, Held, LASTS_MS, Note, Waker};
use crate::tools::brains;
use crate::webs::{self, Webs};
use crate::{menus::Ask as PageAsk, own_art};

/// `SyncPrefs`' services.
pub const OFF: &str = "off";
/// A folder another app keeps in sync.
pub const FOLDER: &str = "folder";
/// A `WebDAV` server.
pub const WEB_DAV: &str = "webdav";
/// `SyncCenter.WEBDAV_KEY`.
const PASSWORD: &str = "sync:webdav";

/// A change settles this long before it is sent.
const SETTLES_MS: i64 = 1_500;
/// How often the others are looked at: with a guide or a phone's desk open, on Google Drive, and otherwise.
const READING_MS: i64 = 10_000;
const DRIVE_MS: i64 = 20_000;
const LOOKS_MS: i64 = 180_000;
/// How long the window goes on answering a sync before it draws again, and how long it waits for the next question.
const ANSWERS: Duration = Duration::from_millis(8);
const NEXT: Duration = Duration::from_millis(1);

/// This app's registration with Google, and the way there: a release's build puts it in, and no other has it.
pub struct Drive {
    /// What carries the requests.
    pub http: Box<dyn Http>,
    /// The registration's id.
    pub id: String,
    /// And its secret.
    pub secret: String,
}

/// What a sync needs of the device: the ways to its places, and what only the system knows.
pub trait Ways: Send + Sync {
    /// The place in a folder the person chose, as `device` finds it: what this one is called among the others, nothing before its first sync.
    ///
    /// # Errors
    ///
    /// The device cannot reach it now.
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError>;
    /// That folder as it is said to the person.
    fn folder_label(&self, folder: &str) -> String;
    /// The way to the server at the address the person typed.
    ///
    /// # Errors
    ///
    /// The address will not do: in words.
    fn web_dav(&self, address: &str) -> Result<Box<dyn Http>, String>;
    /// The way to Google Drive; none in a build that is not registered with it.
    fn drive(&self) -> Option<Drive>;
    /// Waits on this device for the browser to come back from the sign-in known by `state`, shows it `page`, and answers its
    /// query.
    ///
    /// # Errors
    ///
    /// Nobody came back, or `stopped` said to stop.
    fn come_back(&self, page: &str, state: &str, stopped: &dyn Fn() -> bool) -> Result<String, SyncError>;
    /// So many characters from the system's secure source.
    ///
    /// # Errors
    ///
    /// It gives none.
    fn random(&self, length: usize) -> Result<String, SyncError>;
    /// Where the browser's last page leads back to the app, on a phone (`SyncCenter.RETURN`); none on a desk.
    fn way_back(&self) -> Option<&'static str> {
        None
    }
    /// The app kept awake while the browser is out for a sign-in, said by a title and a line; or no longer
    /// (`Platform.keepAwake`). A phone would stop listening for the browser's answer; a desk has nothing to do.
    fn wait_awake(&self, _waiting: Option<(&str, &str)>) {}
    /// A line for the app's log (`DiagnosticLog.note`).
    fn log(&self, _line: &str) {}
}

/// What was found out of a place, set on the settings as they are by then: the person may have changed the rest meanwhile.
type Found = Box<dyn FnOnce(&mut SyncPrefs) + Send>;

/// What a sync's thread asks of the window, each with where its answer goes; or what a thread ended with.
enum Told {
    Here(Sender<Result<Here, SyncError>>),
    Put(Came, Option<String>, Sender<Result<Put, SyncError>>),
    PutDecks(Vec<DeckCame>, Sender<Result<Vec<Option<Put>>, SyncError>>),
    /// A deck, which device it is from, and the id of the one it is the other of.
    Copy(Box<SyncedDeck>, [String; 2], Sender<Result<Option<(String, String)>, SyncError>>),
    Open(String, String, Sender<Result<bool, SyncError>>),
    Mark(Sender<Result<String, SyncError>>),
    MarkAgain(String, String, Sender<Result<bool, SyncError>>),
    Synced(Box<Synced>),
    Connected(Found, String, Result<(), String>),
    /// A page for the browser.
    Browse(String),
    SignedIn(Result<(Found, String), SyncError>),
    /// A thread ended without a word.
    Died,
}

/// How a sync ended.
struct Synced {
    request: Request,
    /// The place it was with.
    at: String,
    /// The books as they were when it began, and the presentations.
    books: i32,
    presents: i32,
    /// None when a look found nothing to do.
    done: Option<Result<SyncReport, SyncError>>,
    changed: Changed,
    /// How many edits here wait for an app that reads what came for them.
    waiting: usize,
    art: Art,
    /// The other devices' stamps, where the place has any.
    stamps: Option<std::collections::HashMap<String, String>>,
    /// Which of two sets of files this device is in, where a second lies in its folder ([`SyncStore::beside`]).
    beside: Option<&'static str>,
    /// The guides' originals that are kept.
    originals: Vec<String>,
    /// The broken copies of a device's list that sync goes on without from now on.
    passed: Vec<String>,
    /// The files that stopped it, for they are there and cannot be read.
    held: Vec<String>,
}

/// The window, as a sync's thread reaches it.
struct Remote {
    to: Sender<Told>,
    waker: Waker,
    /// Whoever keeps what this device knows of a conversation, where anybody does.
    arrivals: Option<Arrivals>,
}

impl Remote {
    fn ask<T>(&self, of: impl FnOnce(Sender<Result<T, SyncError>>) -> Told) -> Result<T, SyncError> {
        let (answer, answered) = channel();
        let closed = || SyncError::Fault("the app closed".to_string());
        self.to.send(of(answer)).map_err(|_| closed())?;
        self.waker.wake();
        answered.recv().map_err(|_| closed())?
    }

    fn tell(&self, told: Told) {
        // The app may have closed; then there is no one to tell.
        let _ = self.to.send(told);
        self.waker.wake();
    }
}

impl Window for Remote {
    fn here(&self) -> Result<Here, SyncError> {
        self.ask(Told::Here)
    }
    fn put(&self, came: Came, was: Option<&str>) -> Result<Put, SyncError> {
        self.ask(|done| Told::Put(came, was.map(str::to_string), done))
    }
    fn put_decks(&self, decks: Vec<DeckCame>) -> Result<Vec<Option<Put>>, SyncError> {
        self.ask(|done| Told::PutDecks(decks, done))
    }
    fn copy(&self, deck: SyncedDeck, from: &str, of: &str) -> Result<Option<(String, String)>, SyncError> {
        self.ask(|done| Told::Copy(Box::new(deck), [from, of].map(str::to_string), done))
    }
    fn open_here(&self, path: &str, text: &str) -> Result<bool, SyncError> {
        self.ask(|done| Told::Open(path.to_string(), text.to_string(), done))
    }
    fn arrive(&self, talks: &[String]) -> Result<(), SyncError> {
        self.arrivals.as_ref().map_or(Ok(()), |told| told(talks)).map_err(SyncError::Said)
    }
    fn mark(&self) -> Result<String, SyncError> {
        self.ask(Told::Mark)
    }
    fn mark_again(&self, was: &str, next: &str) -> Result<bool, SyncError> {
        self.ask(|done| Told::MarkAgain(was.to_string(), next.to_string(), done))
    }
}

/// A sign-in the browser is out for.
#[derive(Clone, Default)]
struct Waiting {
    /// The browser's address, pasted while it waits.
    pasted: Arc<Mutex<Option<String>>>,
}

/// `SyncCenter`.
#[allow(clippy::struct_excessive_bools)] // What it is doing and has said, each read alone.
pub struct SyncCenter {
    ways: Option<Arc<dyn Ways>>,
    secrets: Option<Secrets>,
    clock: fn() -> i64,
    queue: Queue,
    checks: Checks,
    /// The others' lists as last read from the place the last sync was with.
    known: Arc<Mutex<ManifestCache>>,
    at: Option<String>,
    told: (Sender<Told>, Receiver<Told>),
    running: bool,
    last: Option<SyncReport>,
    /// The last that did something: one that looks again a moment later says nothing of it.
    did: Option<SyncReport>,
    /// How many edits here wait for an app that reads what came for them.
    waits: usize,
    /// What went and came of the guides' artwork with this place since the app was opened, and what of it waits.
    art: Art,
    /// The server's address the person was told that sync stopped for.
    told_address: Option<String>,
    problem: Option<String>,
    /// Since when its sign-in is refused.
    refusal: Option<Refusal>,
    /// Whether the password or the sign-in the settings speak of is kept here.
    signed: bool,
    connecting: bool,
    refused: Option<String>,
    waiting: Option<Waiting>,
    /// What travels, as it was last looked at: how often the library was written, and what is in it in a word.
    watched: Option<(u64, String)>,
    /// When a change here is sent, and when the others are next looked at.
    send_at: Option<i64>,
    look_at: Option<i64>,
    /// A phone's window without the keys: the other devices are not asked about until it has them again.
    rests: bool,
    /// When what long deleted decks left was last looked for.
    cleared: Option<i64>,
    /// Whether it went by itself as this was last looked at.
    auto: bool,
    /// The guide open in the reader.
    guide: Option<String>,
    /// How often a book changed here, how often it had when the last sync began, and which place that was with.
    books: i32,
    checked: Option<(i32, String)>,
    /// The same of the presentations.
    presents: i32,
    checked_presents: Option<i32>,
    /// Which of two sets this device was in at the last sync, where there are two.
    beside: Option<&'static str>,
    originals: Vec<String>,
    /// What the app before this one agreed could not be read as this one opened, and is asked for again before anything syncs.
    untaken: bool,
    /// The journal of a sync that did not end could not be read as the app opened, and is looked at as soon as it can be.
    unread: Option<memory::Unread>,
}

impl Held for SyncCenter {
    fn make(_: &App) -> Self {
        SyncCenter {
            ways: None,
            secrets: None,
            clock: library::now,
            queue: Queue::default(),
            checks: Checks::default(),
            known: Arc::default(),
            at: None,
            told: channel(),
            running: false,
            last: None,
            did: None,
            waits: 0,
            art: Art::default(),
            told_address: None,
            problem: None,
            refusal: None,
            signed: false,
            connecting: false,
            refused: None,
            waiting: None,
            watched: None,
            send_at: None,
            look_at: None,
            rests: false,
            cleared: None,
            auto: true,
            guide: None,
            books: 0,
            checked: None,
            presents: 0,
            checked_presents: None,
            beside: None,
            originals: Vec::new(),
            untaken: false,
            unread: None,
        }
    }
}

/// `place(p)`: where a device syncs, as one line. A different line is a different place.
fn place(p: &SyncPrefs) -> String {
    match p.service.as_str() {
        FOLDER => format!("folder:{}", p.folder.as_deref().unwrap_or("null")),
        WEB_DAV => format!("webdav:{}|{}", p.webdav_url, p.webdav_user),
        service => format!("{service}:{}", p.account),
    }
}

fn key(cloud: &Cloud) -> String {
    format!("sync:{}", cloud.id)
}

/// `host(url)`.
fn host(url: &str) -> &str {
    let after = url.split_once("://").map_or(url, |(_, rest)| rest);
    after.split('/').next().unwrap_or(after)
}

fn tokens(secrets: &Secrets) -> Option<CloudTokens> {
    secrets.get(&key(&DRIVE)).and_then(|text| rules::decode::<CloudTokens>(&text).ok())
}

/// Everything a sync's thread goes by.
struct Job {
    request: Request,
    prefs: SyncPrefs,
    name: String,
    at: String,
    books: i32,
    presents: i32,
    root: DataRoot,
    version: String,
    /// The time as the sync began.
    now: i64,
    ways: Arc<dyn Ways>,
    secrets: Secrets,
    known: Arc<Mutex<ManifestCache>>,
    stamps: Option<std::collections::HashMap<String, String>>,
    writer: BookLock,
    /// This window's door, whose phones are told of the desk by what a sync carries.
    desk: Option<Arc<dyn remote::Desk>>,
}

/// `mailWaits()`: whether what the phones are shown is other than what the last sync left at the place.
pub(super) fn mail_waits(root: &DataRoot) -> bool {
    let agreed = memory::on_disk(root).map(|state| state.items).unwrap_or_default();
    root.files("ai/mail/desk").unwrap_or_default().iter().any(|file| {
        let there = root.read(file).ok().map(|bytes| sha256::hex(&bytes));
        let left = agreed.0.iter().find(|(path, _)| path == file).and_then(|(_, v)| v.content());
        there.is_some() && there.as_deref() != left
    })
}

impl Job {
    /// The window's clock, as it goes on from when the sync began.
    fn clock(&self) -> Rc<dyn Fn() -> i64> {
        let (now, began) = (self.now, Instant::now());
        Rc::new(move || now + i64::try_from(began.elapsed().as_millis()).unwrap_or(0))
    }

    /// `tellPhones(whole)`: one that could not be written is written after the next sync, or before the one after.
    fn tell_phones(&self, whole: bool) {
        if let Some(desk) = &self.desk {
            let _ = desk.tells(whole);
        }
    }

    /// `phoneTook()`: whether another device took what the phones were last shown, so that one is open: how far a crew has come is then
    /// sent as it goes.
    fn phone_took(&self) -> bool {
        let Some(state) = memory::on_disk(&self.root) else { return false };
        let path = format!("ai/{}", remote_mail::FEED);
        let left = state.items.0.iter().find(|(at, _)| *at == path).and_then(|(_, v)| v.content());
        let known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        left.is_some_and(|left| known.took_elsewhere(&state.device, &path, left))
    }

    fn run(&self, window: &Remote) -> Synced {
        let mut out = Synced {
            request: self.request,
            at: self.at.clone(),
            books: self.books,
            presents: self.presents,
            done: None,
            changed: Changed::new(),
            waiting: 0,
            art: Art::default(),
            stamps: None,
            beside: None,
            originals: Vec::new(),
            passed: Vec::new(),
            held: Vec::new(),
        };
        self.tell_phones(self.stamps.is_none() || self.phone_took());
        out.done = match self.prefs.service.as_str() {
            FOLDER => {
                let device = memory::on_disk(&self.root).map(|state| state.device).unwrap_or_default();
                let folder = self.ways.folder(self.prefs.folder.as_deref().unwrap_or_default(), &device);
                Some(folder.and_then(|place| {
                    let done = self.with(&*place, window, &mut out);
                    out.beside = place.beside();
                    done
                }))
            }
            WEB_DAV => {
                let http = self.ways.web_dav(&self.prefs.webdav_url).map_err(SyncError::Said);
                Some(http.and_then(|http| {
                    let (url, user) = (&self.prefs.webdav_url, &self.prefs.webdav_user);
                    let word = self.secrets.get(PASSWORD).unwrap_or_default();
                    let label = format!("WebDAV \u{b7} {}", host(url));
                    self.with(&WebDavStore::new(&*http, url, user, &word, &label), window, &mut out)
                }))
            }
            _ => self.drive(window, &mut out).transpose(),
        };
        if matches!(&out.done, Some(Err(SyncError::Said(why))) if why == HELD) {
            out.held = stores::unreadable(&self.root);
        }
        out
    }

    fn with(&self, place: &dyn SyncStore, window: &Remote, out: &mut Synced) -> Result<SyncReport, SyncError> {
        let who = Who {
            switched: self.root.taken(),
            name: &self.name,
            root: &self.root,
            version: &self.version,
            clock: self.clock(),
            books: &self.writer,
        };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        if self.request == Request::Manual {
            // "Sync that device again", another device says of a file the place lost.
            known.look_again();
        }
        let (done, changed, waiting, art, passed) = run_once(place, &self.at, &who, window, Some(&mut known));
        (out.changed, out.waiting, out.art, out.passed) = (changed, waiting, art, passed);
        if let (Ok(report), Some(state)) = (&done, memory::on_disk(&self.root)) {
            let within = format!("{GUIDE_RECOVERY}/");
            let kept = state.items.0.iter().filter(|(path, v)| path.starts_with(&within) && v.content().is_some());
            out.originals = kept.map(|(path, _)| path.clone()).chain(report.recoveries.iter().cloned()).collect();
            out.originals.sort();
            out.originals.dedup();
        }
        done
    }

    /// Google Drive's, which can tell cheaply whether any other device changed something: none when a look found that none did.
    fn drive(&self, window: &Remote, out: &mut Synced) -> Result<Option<SyncReport>, SyncError> {
        let drive = self.ways.drive().ok_or_else(|| SyncError::said("Google Drive comes with the full app."))?;
        let client = CloudClient { id: &drive.id, secret: &drive.secret };
        let held: RefCell<Option<CloudTokens>> = RefCell::new(tokens(&self.secrets));
        let clock = self.clock();
        let access = |refused: Option<&str>| {
            let now = clock();
            let asked = || {
                SyncError::Said(format!(
                    "Sign in to {} in Settings \u{203a} Data & offline \u{203a} Device sync.",
                    DRIVE.label
                ))
            };
            let mut held = held.borrow_mut();
            // One account's token never opens another's place.
            let current = held.as_ref().filter(|t| t.account == self.prefs.account).ok_or_else(asked)?;
            if !kotlin::is_blank(&current.access) && current.expires_at > now && Some(&*current.access) != refused {
                return Ok(current.access.clone());
            }
            let fresh = sign_in::refresh(&*drive.http, &DRIVE, &client, current, now)?;
            // Signed out, or in to another account, while this one synced: that is what is kept.
            let same = |kept: Option<&str>| {
                kept.and_then(|text| rules::decode::<CloudTokens>(text).ok())
                    .is_some_and(|t| t.refresh == current.refresh)
            };
            let put = self.secrets.put_if(&key(&DRIVE), &rules::encode(&fresh)?, same).map_err(SyncError::Said)?;
            if !put {
                return Err(SyncError::said("The sync account changed. Sync again."));
            }
            let access = fresh.access.clone();
            *held = Some(fresh);
            Ok(access)
        };
        let mine = memory::on_disk(&self.root).map(|state| state.device);
        let others = |all: std::collections::HashMap<String, String>| -> std::collections::HashMap<String, String> {
            let own = mine.as_ref().map(|device| format!("{device}.json"));
            all.into_iter().filter(|(name, _)| name.ends_with(".json") && Some(name) != own.as_ref()).collect()
        };
        let place = GoogleDriveStore::new(&*drive.http, &access, &self.prefs.account);
        if let Some(known) = &self.stamps
            && !mail_waits(&self.root)
            && place.device_stamps()?.map(others).as_ref() == Some(known)
        {
            return Ok(None);
        }
        if self.stamps.is_some() {
            // It goes whole after all.
            self.tell_phones(true);
        }
        let report = self.with(&place, window, out)?;
        out.stamps = place.stamps(DEVICES)?.map(others);
        Ok(Some(report))
    }
}

impl SyncCenter {
    fn prefs(app: &App) -> &SyncPrefs {
        &app.settings().sync
    }

    /// `configured(p)`: whether enough is said to sync.
    fn configured(&self, p: &SyncPrefs) -> bool {
        match p.service.as_str() {
            OFF => false,
            FOLDER => p.folder.as_deref().is_some_and(|folder| !kotlin::is_blank(folder)),
            WEB_DAV => !kotlin::is_blank(&p.webdav_url) && self.signed,
            _ => self.signed,
        }
    }

    /// Whether what the service in the settings needs is in the secret store.
    fn look_for_the_key(&mut self, p: &SyncPrefs) {
        let secrets = self.secrets.as_ref();
        self.signed = match p.service.as_str() {
            WEB_DAV => secrets.is_some_and(|secrets| secrets.get(PASSWORD).is_some()),
            FOLDER | OFF => false,
            _ => secrets.and_then(tokens).is_some(),
        };
    }

    fn remote(&self, app: &App) -> Remote {
        Remote { to: self.told.0.clone(), waker: app.waker.clone(), arrivals: crews::arrivals(app) }
    }

    fn request(&mut self, app: &mut App, request: Request) {
        if Self::prefs(app).service != OFF && self.ways.is_some() && self.queue.offer(request) {
            self.next(app);
        }
    }

    /// The next sync begun, or the queue at rest.
    fn next(&mut self, app: &mut App) {
        self.running = false;
        while let Some(request) = self.queue.next() {
            let p = Self::prefs(app).clone();
            let quiet = request != Request::Manual;
            if !self.configured(&p) || (quiet && !p.auto) {
                continue;
            }
            let at = place(&p);
            if self.at.as_ref() != Some(&at) {
                // Each place is met afresh.
                (self.known, self.checks, self.art) = (Arc::default(), Checks::default(), Art::default());
                (self.last, self.did, self.problem, self.at) = (None, None, None, Some(at.clone()));
                refused::over(app, &mut self.refusal, false);
            }
            let now = (self.clock)();
            if request == Request::Check && !self.checks.ready(now) {
                continue;
            }
            let (Some(ways), Some(secrets), Some(root)) = (self.ways.clone(), self.secrets.clone(), app.folder.clone())
            else {
                continue;
            };
            settle_open_deck(app);
            let (moved, unsaved) = holder::settled(app);
            self.presents += i32::from(moved);
            if let Some(why) = unsaved {
                // Another device would take what is on the disk for the newest there is.
                self.failed(app, SyncError::said(why), request);
                continue;
            }
            // Artwork that waits is tried again, though no device wrote anything.
            let cheap = request == Request::Check && self.art.failed == 0;
            let stamps = self.checks.known(now).filter(|_| cheap).cloned();
            let job = Job {
                request,
                name: device_name(app),
                at,
                books: self.books,
                presents: self.presents,
                root,
                version: app.version.clone(),
                now,
                ways,
                secrets,
                known: Arc::clone(&self.known),
                stamps,
                writer: app.books.clone(),
                desk: remote::desk(app),
                prefs: p,
            };
            let remote = self.remote(app);
            self.running = true;
            self.begin(app, "sync", move || Told::Synced(Box::new(job.run(&remote))));
            return;
        }
    }

    /// `does` on a thread of its own, its end told whatever it is.
    fn begin(&self, app: &App, name: &str, does: impl FnOnce() -> Told + Send + 'static) {
        let remote = self.remote(app);
        let end = Ends { remote: self.remote(app), ended: false };
        let run = move || {
            let mut end = end;
            let told = does();
            end.ended = true;
            remote.tell(told);
        };
        // Where no thread can be started, what was to run is let go of, and that is told.
        let _ = thread::Builder::new().name(name.to_string()).spawn(run);
    }

    fn synced(&mut self, app: &mut App, ended: Synced) {
        reload(app, &ended.changed);
        twice::say(app, &device_name(app));
        if let Some(name) = ended.passed.first() {
            app.note_lasting(format!(
                "A damaged copy of a device's list is in your sync folder, and sync goes on without it. You can delete it: {name}, \
                 in NeueMasterTool/devices."
            ), 30_000);
        }
        let still = self.at.as_ref() == Some(&ended.at) && place(Self::prefs(app)) == ended.at;
        match ended.done {
            None => {}
            Some(_) if !still => {}
            Some(Ok(report)) => {
                self.checks.complete(report.at, ended.stamps);
                self.checked = Some((ended.books, ended.at));
                self.checked_presents = Some(ended.presents);
                self.beside = ended.beside;
                self.originals = ended.originals;
                self.art = self.art.and(ended.art);
                if ended.changed.contains("guides") && ended.books == self.books {
                    // What came is what was checked.
                    self.books += 1;
                    self.checked = Some((self.books, place(Self::prefs(app))));
                }
                // A copy kept beside a deck goes out with the next.
                if report.copies > 0 {
                    self.queue.offer(Request::Save);
                }
                // Said in the log as one begins to wait, not at every look.
                let known = self.last.as_ref().map_or(&[][..], |last| &last.unread);
                for path in report.unread.iter().filter(|path| !known.contains(path)) {
                    if let Some(ways) = &self.ways {
                        ways.log(&format!("sync: {path} cannot be read on one of its sides: it waits as it is"));
                    }
                }
                if !counted(&report).is_empty() {
                    self.did = Some(report.clone());
                }
                if let Some(note) = put_by(app, &report) {
                    app.notes.beside(note);
                }
                (self.last, self.waits, self.problem) = (Some(report), ended.waiting, None);
                refused::over(app, &mut self.refusal, true);
                remote::synced(app);
                let now = (self.clock)();
                if self.cleared.is_none_or(|at| now < at || now - at >= crew_clearing::DAY_MS) {
                    self.cleared = Some(now);
                    left::clear(app, now);
                }
            }
            Some(Err(why)) => {
                // As it begins, not at every look.
                if let Some(ways) = self.ways.as_ref().filter(|_| self.problem.as_deref() != Some(HELD)) {
                    for path in &ended.held {
                        ways.log(&format!("sync waits: {path} is there and cannot be read"));
                    }
                }
                self.failed(app, why, ended.request);
            }
        }
        self.next(app);
    }

    /// A sync that could not be, or came to nothing.
    fn failed(&mut self, app: &mut App, why: SyncError, request: Request) {
        let asked = if let SyncError::Busy(_, asked) = &why { *asked } else { None };
        let signed_out = matches!(why, SyncError::SignIn(_));
        self.checks.failed((self.clock)(), asked);
        let words = match why {
            SyncError::Said(words) | SyncError::Busy(words, _) | SyncError::SignIn(words) => words,
            SyncError::Fault(why) => format!("Sync could not finish: {why}"),
        };
        // An address saved by an older app, which the password no longer goes to: sync stops until it is changed, so it is said
        // once, whoever asked.
        let p = Self::prefs(app);
        let refused = p.service == WEB_DAV && !plain_http_allowed(&p.webdav_url);
        let stopped = refused && self.told_address.as_ref() != Some(&p.webdav_url);
        if stopped {
            self.told_address = Some(p.webdav_url.clone());
        }
        let tells = signed_out && refused::tells(app, &mut self.refusal, &place(Self::prefs(app)), (self.clock)());
        if (request == Request::Manual && !tells && !refused::stands(app, self.refusal.as_ref())) || stopped {
            app.note_lasting(words.clone(), if stopped { 30_000 } else { LASTS_MS });
        }
        self.problem = Some(words);
    }

    /// What travels of what the window holds, in a word: it moves when any of it does, and not when a pane is made wider.
    fn watch(&mut self, app: &mut App) {
        // What is being written is looked at once it is: the window waits for no disk.
        let Some(library) = app.library.as_ref().filter(|library| library.idle()) else { return };
        let changes = neue_store::changes(library);
        if self.watched.as_ref().is_some_and(|(seen, _)| *seen == changes) {
            return;
        }
        let word = watched(app);
        let moved = self.watched.as_ref().is_some_and(|(_, was)| *was != word);
        self.watched = Some((changes, word));
        if moved {
            self.send_at = Some((self.clock)() + SETTLES_MS);
        }
    }

    fn looks_every(&self, app: &App) -> i64 {
        if self.guide.is_some() || remote::is_open(app) {
            READING_MS
        } else if Self::prefs(app).service == DRIVE.id {
            DRIVE_MS
        } else {
            LOOKS_MS
        }
    }

    fn on(&self, app: &App) -> bool {
        self.ways.is_some() && self.configured(Self::prefs(app))
    }
}

/// Tells the window of a thread that ended without a word.
struct Ends {
    remote: Remote,
    ended: bool,
}

impl Drop for Ends {
    fn drop(&mut self) {
        if !self.ended {
            self.remote.tell(Told::Died);
        }
    }
}

fn watched(app: &mut App) -> String {
    let decks = app.library.as_deref().and_then(|library| {
        let of = "SELECT COUNT(*) || ' ' || IFNULL(MAX(updatedAtEpochMs), 0) FROM deckEntity";
        library.query_row(of, [], |row| row.get::<_, String>(0)).ok()
    });
    let settings = neue_core::sync::synced_prefs::extract(app.settings()).unwrap_or_default();
    let format = format!("{:?} {}", app.builder.format, app.builder.prefs.search_effects);
    let webs = app.with(|webs: &mut Webs, _| rules::encode(webs.library()).unwrap_or_default());
    let prep = app.with(|prep: &mut Prep, _| neue_core::stored::documents::prep_text(prep.doc()).unwrap_or_default());
    let all = [decks.unwrap_or_default(), settings, format, webs, prep].join("\u{0}");
    sha256::hex(all.as_bytes())
}

/// `settleOpenDeck()`: the open deck's edits saved first, when the person saves automatically, so they travel too.
fn settle_open_deck(app: &mut App) {
    let builder = &app.builder;
    if builder.dirty && builder.deck_id.is_some() && builder.prefs.auto_save {
        // One that cannot be saved is said by the window's own save; what came is then kept beside it.
        let _ = library::save_builder(app);
    }
}

/// `reload(changed)`: the pages that show what came in, told once.
fn reload(app: &mut App, changed: &Changed) {
    if changed.contains("decks") {
        library::reread(app);
        webs::reread(app);
    }
    if changed.contains("art") {
        own_art::reread(app);
    }
    kept_pages::read_again(app, |folder| changed.contains(folder), kept_pages::From::Sync);
    if !changed.is_empty() {
        // The practice a duel or a hand judged somewhere else counts for.
        app.with(|prep: &mut Prep, _| prep.look_again());
    }
    if ["ai", "guides", window::PREP].iter().any(|of| changed.contains(*of)) {
        brains::measured_again(app);
    }
}

// ---- what the app asks of it -----------------------------------------------------------------------------------------

/// The ways to the places are `ways` from now on, and the passwords are in `secrets`; and the first look, as the app opens. Nothing
/// syncs before this, so what the Kotlin app agreed is taken over first ([`super::take_over`]): a word of it for the app's log, where it
/// was taken or could not be.
pub fn reached_by(app: &mut App, ways: Arc<dyn Ways>, secrets: Secrets) -> Option<String> {
    let both = app.folder.as_ref().zip(app.library.as_deref());
    let (took, unread) = both.map(|(root, library)| super::takes_over(root, library)).unzip();
    app.with(|centre: &mut SyncCenter, app| {
        centre.unread = unread.flatten();
        centre.untaken = took.as_ref().is_some_and(Result::is_err);
        (centre.ways, centre.secrets) = (Some(ways), Some(secrets));
        centre.look_for_the_key(&SyncCenter::prefs(app).clone());
        centre.watch(app);
        centre.look_at = Some((centre.clock)() + centre.looks_every(app));
        centre.auto = SyncCenter::prefs(app).auto;
        if centre.auto {
            centre.request(app, Request::Save);
        }
    });
    match took? {
        Ok(false) => None,
        Ok(true) => Some("sync goes on where the app before this one left off".to_string()),
        Err(why) => Some(format!("sync waits, as what was agreed before could not be taken over yet: {why}")),
    }
}

/// [`super::take_over`] of the app's own data; none where a window keeps nothing.
fn taken_over(app: &App) -> Option<Result<bool, String>> {
    app.folder.as_ref().zip(app.library.as_deref()).map(|(root, library)| super::take_over(root, library))
}

/// What the threads asked, answered; what they ended with, done and said; and a sync begun that is due. Whether anything the
/// person sees changed.
pub fn follow(app: &mut App) -> bool {
    if app.held::<SyncCenter>().is_none_or(|centre| centre.ways.is_none()) {
        return false;
    }
    app.with(|centre: &mut SyncCenter, app| {
        if let Some((root, library)) = app.folder.as_ref().zip(app.library.as_deref())
            && centre.unread.as_ref().is_some_and(|unread| unread.again(root, library))
        {
            centre.unread = None;
        }
        let mut any = centre.answer(app);
        centre.watch(app);
        let now = (centre.clock)();
        let auto = SyncCenter::prefs(app).auto;
        if auto && !std::mem::replace(&mut centre.auto, auto) {
            // Turned on: what changed here while it was off goes now, and what the others wrote comes (B360).
            centre.request(app, Request::Save);
            any = true;
        }
        centre.auto = auto;
        if centre.send_at.is_some_and(|at| now >= at || at - now > SETTLES_MS) {
            centre.send_at = None;
            if auto {
                centre.request(app, Request::Save);
                any = true;
            }
        }
        // A letter to or from a phone: asked for whatever the settings say, and carried by the next sync there is.
        if remote::owes_a_sync(app) && auto {
            centre.request(app, Request::Save);
            any = true;
        }
        if remote::is_open(app) {
            // Opened a moment ago, its page does not wait for what was due before it.
            centre.look_at = centre.look_at.map(|at| at.min(now + READING_MS));
        }
        if !centre.rests && centre.look_at.is_none_or(|at| now >= at || at - now > FULL_MS) {
            // Further off than a look is ever put, the clock was set back since (B1329).
            centre.look_at = Some(now + centre.looks_every(app));
            if auto {
                centre.request(app, Request::Check);
            }
        }
        any
    })
}

impl SyncCenter {
    /// The threads answered, one after another for a moment: a sync asks a question for each thing that came.
    fn answer(&mut self, app: &mut App) -> bool {
        let began = Instant::now();
        let mut any = false;
        let mut told = self.told.1.try_recv().ok();
        while let Some(one) = told {
            any |= self.hear(app, one);
            let busy = self.running && began.elapsed() < ANSWERS;
            told = if busy { self.told.1.recv_timeout(NEXT).ok() } else { self.told.1.try_recv().ok() };
            if began.elapsed() >= ANSWERS
                && let Some(last) = told.take()
            {
                any |= self.hear(app, last);
                // The rest waits for the next look, which is now.
                app.waker.wake();
            }
        }
        any
    }

    /// One thing a thread said. Whether the person sees anything of it.
    fn hear(&mut self, app: &mut App, told: Told) -> bool {
        let now = (self.clock)();
        // A thread that no longer waits has ended.
        match told {
            Told::Here(to) => drop(to.send(window::here(app))),
            Told::Put(came, was, to) => {
                let shown = matches!(came, Came::Deck(..));
                drop(to.send(window::put(app, came, was.as_deref(), now)));
                return shown;
            }
            Told::PutDecks(decks, to) => {
                drop(to.send(Ok(window::put_decks(app, &decks, now))));
                return true;
            }
            Told::Copy(deck, [from, of], to) => drop(to.send(window::copy(app, &deck, (&from, &of), now))),
            Told::Open(path, text, to) => {
                drop(to.send(Ok(window::open_here(app, &path, &text))));
                return true;
            }
            Told::Mark(to) => {
                let took = if self.untaken { taken_over(app).unwrap_or(Ok(false)) } else { Ok(false) };
                self.untaken &= took.is_err();
                drop(to.send(took.map_err(SyncError::Said).and_then(|_| window::mark(app))));
            }
            Told::MarkAgain(was, next, to) => drop(to.send(window::mark_again(app, &was, &next))),
            Told::Synced(ended) => {
                self.synced(app, *ended);
                return true;
            }
            Told::Connected(found, word, done) => {
                self.connected(app, found, &word, done);
                return true;
            }
            Told::Browse(url) => app.asked.push(PageAsk::Browse(url)),
            Told::SignedIn(done) => {
                self.signed_in(app, done);
                return true;
            }
            Told::Died => {
                self.checks.failed(now, None);
                (self.connecting, self.waiting) = (false, None);
                self.problem = Some("Sync could not finish. Try again.".to_string());
                if self.running {
                    self.next(app);
                }
                return true;
            }
        }
        false
    }

    /// A place chosen: it is the settings' from now on, and synced with.
    fn choose(&mut self, app: &mut App, found: impl FnOnce(&mut SyncPrefs)) {
        app.update_settings(|settings| found(&mut settings.sync));
        self.look_for_the_key(&SyncCenter::prefs(app).clone());
        self.problem = None;
        refused::over(app, &mut self.refusal, false);
        // Its own pace from now on: Kotlin's stays the last place's until the reader or the app is opened again.
        self.look_at = Some((self.clock)() + self.looks_every(app));
        self.request(app, Request::Manual);
    }

    fn connected(&mut self, app: &mut App, found: Found, word: &str, done: Result<(), String>) {
        self.connecting = false;
        let kept = done.and_then(|()| match &self.secrets {
            Some(secrets) => secrets.put(PASSWORD, word),
            None => Err("The password could not be kept on this device.".into()),
        });
        self.refused = kept.err();
        if self.refused.is_none() {
            self.choose(app, found);
        }
    }

    fn signed_in(&mut self, app: &mut App, done: Result<(Found, String), SyncError>) {
        self.waiting = None;
        let kept = done.and_then(|(found, tokens)| {
            let secrets = self.secrets.as_ref().ok_or_else(|| SyncError::said("The sign-in could not be kept."))?;
            secrets.put(&key(&DRIVE), &tokens).map_err(SyncError::Said)?;
            Ok(found)
        });
        match kept {
            Ok(found) => self.choose(app, found),
            Err(SyncError::Said(words) | SyncError::Busy(words, _) | SyncError::SignIn(words)) => {
                self.problem = Some(words);
            }
            Err(SyncError::Fault(why)) => {
                self.problem = Some(format!("Signing in to {} did not finish: {why}", DRIVE.label));
            }
        }
    }
}

/// How long until the window has to look at this again; none where nothing syncs.
pub fn wait(app: &App) -> Option<Duration> {
    let centre = app.held::<SyncCenter>().filter(|centre| centre.on(app))?;
    let looks = centre.look_at.filter(|_| !centre.rests);
    let due = centre.send_at.into_iter().chain(looks).min()?;
    Some(Duration::from_millis(u64::try_from((due - (centre.clock)()).min(FULL_MS)).unwrap_or(0)))
}

/// A phone's window has the keys, or no longer (`NeueEffects`' `active`): nothing is asked of the place out of sight, over a network
/// that may cost and on a battery, and it is asked at once when somebody is back. A desk goes on listening for the phone.
pub fn looked_at(app: &mut App, looked: bool) {
    if !app.android || app.held::<SyncCenter>().is_none_or(|centre| centre.ways.is_none() || centre.rests != looked) {
        return;
    }
    app.with(|centre: &mut SyncCenter, app| {
        centre.rests = !looked;
        if looked && centre.on(app) && SyncCenter::prefs(app).auto {
            centre.look_at = Some((centre.clock)() + centre.looks_every(app));
            centre.request(app, Request::Save);
        }
    });
}

/// `syncNow()`: the person's own.
pub fn sync_now(app: &mut App) {
    app.with(|centre: &mut SyncCenter, app| centre.request(app, Request::Manual));
}

/// Something that travels and is not in the library was written here (a picture of the person's own, a file of a page's): it
/// is sent once it settles.
pub fn changed(app: &mut App) {
    app.with(|centre: &mut SyncCenter, _| centre.send_at = Some((centre.clock)() + SETTLES_MS));
}

/// `turnOff()`; what was wrong with the place goes with it.
pub fn turn_off(app: &mut App) {
    app.with(|centre: &mut SyncCenter, app| {
        centre.problem = None;
        refused::over(app, &mut centre.refusal, false);
    });
    app.update_settings(|settings| settings.sync.service = OFF.to_string());
}

/// A folder the system's chooser answered: synced with from now on.
pub fn folder_chosen(app: &mut App, folder: &str) {
    let folder = Some(folder.to_string());
    app.with(|centre: &mut SyncCenter, app| {
        centre.choose(app, |sync| (sync.service, sync.folder) = (FOLDER.to_string(), folder));
    });
}

/// `connectWebDav(url, user, password)`: a server signed in to and read before it is kept.
pub fn connect(app: &mut App, url: &str, user: &str, word: &str) {
    let (url, user) = (kotlin::trim(url).to_string(), kotlin::trim(user).to_string());
    let word = word.to_string();
    app.with(|centre: &mut SyncCenter, app| {
        let Some(ways) = centre.ways.clone().filter(|_| !centre.connecting) else { return };
        (centre.connecting, centre.refused) = (true, None);
        let switched = app.folder.as_ref().is_some_and(DataRoot::taken);
        centre.begin(app, "sync's connection", move || {
            let tried = || -> Result<(), String> {
                let http = ways.web_dav(&url)?;
                let store = WebDavStore::new(&*http, &url, &user, &word, "WebDAV");
                // The preview looks before anything is made there: the app itself joins the devices that sync there already.
                let met = if switched { Ok(()) } else { OwnPlace::met(&store).map(drop) };
                met.and_then(|()| store.test()).map_err(|why| untried(why).to_string())
            };
            let done = tried();
            let found = move |sync: &mut SyncPrefs| {
                (sync.service, sync.webdav_url, sync.webdav_user) = (WEB_DAV.to_string(), url, user);
            };
            Told::Connected(Box::new(found), word, done)
        });
    });
}

/// The app kept awake for a sign-in, until this goes: however it ends.
struct Awake(Arc<dyn Ways>);

impl Awake {
    fn of(ways: Arc<dyn Ways>) -> Self {
        ways.wait_awake(Some((&format!("Signing in to {}", DRIVE.label), "Waiting for the browser")));
        Awake(ways)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        self.0.wait_awake(None);
    }
}

/// `signIn(cloud)`: the browser opens on Google's own page, and the app waits on this device for it to come back.
pub fn sign_in(app: &mut App) {
    app.with(|centre: &mut SyncCenter, app| {
        let Some(ways) = centre.ways.clone().filter(|_| centre.waiting.is_none()) else { return };
        if ways.drive().is_none() {
            return;
        }
        let page = come_back_page(DRIVE.label, ways.way_back());
        let waiting = Waiting::default();
        // Begun while the app is still in front, which a phone asks of it.
        let awake = Awake::of(Arc::clone(&ways));
        centre.waiting = Some(waiting.clone());
        let (remote, now) = (centre.remote(app), (centre.clock)());
        centre.begin(app, "the sign-in", move || {
            let _awake = awake;
            let done = || -> Result<(Found, String), SyncError> {
                let drive = ways.drive().ok_or_else(|| SyncError::said("Google Drive comes with the full app."))?;
                let client = CloudClient { id: &drive.id, secret: &drive.secret };
                let (verifier, state) = (ways.random(64)?, ways.random(24)?);
                let pasted = || waiting.pasted.lock().unwrap_or_else(PoisonError::into_inner).clone();
                remote.tell(Told::Browse(sign_in::authorize_url(&DRIVE, &client, &verifier, &state)));
                // Whichever comes first: the browser, or its address pasted into the app.
                let query = ways.come_back(&page, &state, &|| pasted().is_some());
                let query = pasted().map_or(query, Ok)?;
                let code = sign_in::code_from(&query, &state)?;
                let mut tokens = sign_in::exchange(&*drive.http, &DRIVE, &client, &code, &verifier, now)?;
                tokens.account = sign_in::account(&*drive.http, &tokens.access);
                // Two accounts with no name would be one place, and what one had deleted from the other (Kotlin takes it).
                if kotlin::is_blank(&tokens.account) {
                    return Err(SyncError::said("Google did not say whose account this is. Sign in again."));
                }
                let (account, text) = (tokens.account.clone(), rules::encode(&tokens)?);
                Ok((
                    Box::new(|sync: &mut SyncPrefs| (sync.service, sync.account) = (DRIVE.id.to_string(), account)),
                    text,
                ))
            };
            Told::SignedIn(done())
        });
    });
}

/// `paste(address)`: the address the browser shows, where it cannot reach the app. False when nothing waits for it, or it holds
/// no answer of the service's.
pub fn paste(app: &mut App, address: &str) -> bool {
    let query = kotlin::trim(address).split_once('?').map(|(_, query)| query.to_string());
    let answers = |q: &String| q.contains("state=") && (q.contains("code=") || q.contains("error="));
    let (Some(query), Some(waiting)) =
        (query.filter(answers), app.held::<SyncCenter>().and_then(|centre| centre.waiting.clone()))
    else {
        return false;
    };
    *waiting.pasted.lock().unwrap_or_else(PoisonError::into_inner) = Some(query);
    true
}

/// `signOut(cloud)`: its token forgotten here. What is in the cloud stays.
pub fn sign_out(app: &mut App) {
    app.with(|centre: &mut SyncCenter, app| {
        let gone = centre.secrets.as_ref().map(|secrets| secrets.remove(&key(&DRIVE)));
        if let Some(Err(why)) = gone {
            app.note(why);
            return;
        }
        // What was wrong with the place is no longer anything to the person (Kotlin goes on saying it).
        (centre.signed, centre.problem) = (false, None);
        refused::over(app, &mut centre.refusal, false);
        app.update_settings(|settings| {
            if settings.sync.service == DRIVE.id {
                (settings.sync.service, settings.sync.account) = (OFF.to_string(), String::new());
            }
        });
    });
}

/// `Loopback.page(service, back)`: what the browser shows once it is back.
fn come_back_page(service: &str, back: Option<&str>) -> String {
    let back = back.map(|to| format!("<a href=\"{to}\">Back to Neue Master Tool</a>")).unwrap_or_default();
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n\
         <title>Signed in</title><style>body{{font:16px/1.5 Inter,system-ui,sans-serif;margin:0;padding:48px 24px;background:#fff;color:#000}}h1{{font-size:28px;margin:0 0 8px}}a{{display:inline-block;margin-top:24px;padding:10px 16px;background:#000;color:#fff;text-decoration:none}}</style></head>\n\
         <body><h1>Signed in to {service}</h1><p>You can close this tab and go back to Neue Master Tool. It syncs now.</p>{back}</body></html>"
    )
}

// ---- what it says ----------------------------------------------------------------------------------------------------

/// Whether this device syncs.
pub fn on(app: &App) -> bool {
    app.held::<SyncCenter>().is_some_and(|centre| centre.on(app))
}

/// When the last sync that went well ended: what is shown of the files may be other since.
pub fn last_at(app: &App) -> Option<i64> {
    app.held::<SyncCenter>()?.last.as_ref().map(|report| report.at)
}

/// Whether a sync is under way.
pub fn running(app: &App) -> bool {
    app.held::<SyncCenter>().is_some_and(|centre| centre.running)
}

/// Whether a server is being signed in to, and why the last was not.
pub fn connecting(app: &App) -> (bool, Option<&str>) {
    app.held::<SyncCenter>().map_or((false, None), |centre| (centre.connecting, centre.refused.as_deref()))
}

/// Whether the browser is out for a sign-in.
pub fn signing_in(app: &App) -> bool {
    app.held::<SyncCenter>().is_some_and(|centre| centre.waiting.is_some())
}

/// Whether this build can sign in to Google Drive.
pub fn has_drive(app: &App) -> bool {
    app.held::<SyncCenter>().and_then(|centre| centre.ways.as_ref()).is_some_and(|ways| ways.drive().is_some())
}

/// A folder as it is said to the person.
pub fn folder_label(app: &App, folder: &str) -> String {
    let ways = app.held::<SyncCenter>().and_then(|centre| centre.ways.as_ref());
    ways.map_or_else(|| folder.to_string(), |ways| ways.folder_label(folder))
}

/// What the other devices call this one.
pub fn device_name(app: &App) -> String {
    let named = &SyncCenter::prefs(app).device_name;
    let own = if kotlin::is_blank(&app.device) { "This computer" } else { &app.device };
    if kotlin::is_blank(named) { own.to_string() } else { named.clone() }
}

/// Whether the place refuses the sign-in it is kept with, so that nobody is connected.
pub fn refuses(app: &App) -> bool {
    app.held::<SyncCenter>().is_some_and(|centre| centre.refusal.is_some())
}

/// `status(sync)`: what the last sync did, or why there was none, in a line.
pub fn status(app: &App) -> String {
    let p = SyncCenter::prefs(app);
    let Some(centre) = app.held::<SyncCenter>() else { return "Off.".to_string() };
    if let Some(problem) = &centre.problem {
        return problem.clone();
    }
    if !centre.on(app) {
        return if p.service == OFF { "Off." } else { "Not set up yet." }.to_string();
    }
    if centre.running {
        return "Syncing\u{2026}".to_string();
    }
    match &centre.last {
        Some(report) => {
            let waits = match centre.waits {
                0 => String::new(),
                1 => " One edit here waits until this app is updated: a newer one changed the same thing.".to_string(),
                n => format!(" {n} edits here wait until this app is updated: a newer one changed the same things."),
            };
            describe(app, report, centre.did.as_ref()) + &two_sets(centre.beside) + &waits + &art(centre.art)
        }
        None if p.auto => "Checks on opening, after saves and while you work.".to_string(),
        None => "Tap Sync now to check both devices.".to_string(),
    }
}

/// What is said where a second set of the app's files lies in the synced folder: an older app makes one inside the first where that is chosen
/// itself, and the devices of the one never meet those of the other (LATER 66). Nothing is moved: which to keep is the person's to say.
fn two_sets(beside: Option<&str>) -> String {
    let Some(this) = beside else { return String::new() };
    let other = if this == "inner" { "outer" } else { "inner" };
    format!(
        " There are two NeueMasterTool folders there, one inside the other. This device uses the {this} one and doesn't meet devices that use \
         the {other} one. To bring them together, choose the folder around both on every device."
    )
}

/// What is said of the guides' artwork after the rest.
fn art(art: Art) -> String {
    match art {
        Art { failed: 1.., .. } => {
            " Guide artwork pending. Sync the device with the original, then try again.".to_string()
        }
        Art { sent: 0, received: 0, .. } => String::new(),
        Art { sent, received, .. } => {
            format!(" Guide artwork this session \u{b7} {sent} sent \u{b7} {received} received.")
        }
    }
}

/// All that a sync put aside, in one note: a second would take the place of the first. Where there is more than one thing to say it stands until
/// it is put away, and where what was put aside is a file to be looked at, a desk shows its folder.
pub(super) fn put_by(app: &App, report: &SyncReport) -> Option<Note> {
    let all = [
        report.aside.first().map(|first| aside(app, first, report.aside.len())),
        report.replaced.first().map(|first| replaced(app, first, report.replaced.len(), &report.replaced_fields)),
        gave_way(app, &report.gave_way),
    ];
    let all: Vec<String> = all.into_iter().flatten().collect();
    if all.is_empty() {
        return None;
    }
    let note = Note::new(all.join(" ")).lasting(if all.len() == 1 { 20_000 } else { UNTIL_PUT_AWAY });
    let folder = !PHONE && note.words().contains(super::items::ASIDE);
    Some(if folder {
        note.with("Show the folder", |app| crate::art_library::shows(app, super::items::ASIDE))
    } else {
        note
    })
}

/// A day: nobody leaves a note standing longer.
const UNTIL_PUT_AWAY: i64 = 24 * 3_600_000;

/// What is said of the files changed on two devices, whose older version was put aside.
pub(super) fn aside(app: &App, first: &str, count: usize) -> String {
    let (rest, many) = if count == 1 { ("The other is", false) } else { ("The others are", true) };
    let what = and_others(&called(app, first), count);
    format!("{what} changed on two devices. The newer is in use. {}", kept(rest, many, PHONE))
}

/// What is said of the files that were here before this device met the others at their place, whose stand: of the settings and of Prep, `fields`
/// gave way.
pub(super) fn replaced(app: &App, first: &str, count: usize, fields: &[String]) -> String {
    let had = |all: &[&str]| fields.iter().any(|field| all.contains(&field.as_str()));
    let settings = first == window::SETTINGS;
    let first = match first {
        window::SETTINGS => "Some of your settings".to_string(),
        window::PREP if fields.iter().all(|field| field == "profile") => "Your profile in Prep".to_string(),
        _ => called(app, first),
    };
    let many = settings || count > 1;
    let what = if settings && count == 1 { format!("{first} were") } else { and_others(&first, count) };
    let (theirs, yours) = if many { ("Theirs are", "Yours are") } else { ("Theirs is", "Yours is") };
    let look = if had(&["material"]) {
        ", the look Material among them"
    } else if had(&["look", "theme"]) {
        ", the look among them"
    } else {
        ""
    };
    let look = if many { look } else { "" };
    format!("{what} not the same here as on your other devices. {theirs} in use{look}. {}", kept(yours, many, PHONE))
}

/// What is said of what gave way in a document: the one thing both devices changed, whose is newer, and where the other is (B1751), or of a list of
/// cards, which were on it.
pub(super) fn gave_way(app: &App, all: &[SaidOf]) -> Option<String> {
    let first = all.first()?;
    let (name, from) = (library::named(&first.name), one_line::flat(&first.device, NAME_MOST));
    let what = match first.field.as_str() {
        "cardLists" => format!("Your list \u{201c}{name}\u{201d}"),
        "events" => format!("The event \u{201c}{name}\u{201d}"),
        "games" if kotlin::is_blank(&first.name) => "A game in Prep".to_string(),
        "games" => format!("The game against \u{201c}{name}\u{201d}"),
        "material" => "The look Material".to_string(),
        _ => "Your profile in Prep".to_string(),
    };
    let (stands, other) = match (all.len(), first.mine) {
        (1, true) => (format!("The one from {from} is newer, and in use."), "Yours".to_string()),
        (1, false) => ("Yours is newer, and in use.".to_string(), format!("The one from {from}")),
        _ => ("The newer of each is in use.".to_string(), "The others".to_string()),
    };
    let what = and_others(&what, all.len());
    let rest = match all {
        [one] if !(one.also.is_empty() && one.without.is_empty()) => had(app, &other, one),
        _ => kept(&format!("{other} {}", if all.len() > 1 { "are" } else { "is" }), all.len() > 1, PHONE),
    };
    Some(format!("{what} changed on two devices. {stands} {rest}"))
}

/// What the list of `whose` had, beside the one in use: the app knows it, so nobody has to open a file for it.
fn had(app: &App, whose: &str, of: &SaidOf) -> String {
    let cards = |ids: &[i32]| {
        let names = ids.iter().filter_map(|id| app.builder.cards.by_id(CardId(*id)).map(|card| card.name.as_str()));
        let mut said: Vec<String> = names.take(3).map(String::from).collect();
        match (ids.len() - said.len(), said.len()) {
            (0, _) => {}
            (1, 0) => said.push("one card".to_string()),
            (n, 0) => said.push(format!("{n} cards")),
            (n, _) => said.push(format!("{n} more")),
        }
        let last = said.pop().unwrap_or_default();
        if said.is_empty() { last } else { format!("{} and {last}", said.join(", ")) }
    };
    match (of.also.is_empty(), of.without.is_empty()) {
        (false, true) => format!("{whose} also had {}.", cards(&of.also)),
        (true, _) => format!("{whose} no longer had {}.", cards(&of.without)),
        (false, false) => format!("{whose} also had {}, and no longer {}.", cards(&of.also), cards(&of.without)),
    }
}

/// `first` of `count` things, and how many more there are, up to what is said of them.
fn and_others(first: &str, count: usize) -> String {
    match count {
        1 => format!("{first} was"),
        2 => format!("{first} and one other thing were"),
        n => format!("{first} and {} other things were", n - 1),
    }
}

const PHONE: bool = cfg!(target_os = "android");

/// Where what was put aside is, and on a phone, which has no folder to open, what can be done instead.
pub(super) fn kept(what: &str, many: bool, phone: bool) -> String {
    if phone {
        let one = if many { "one" } else { "it" };
        format!("{what} kept on this device. To have {one} back, change it here again.")
    } else {
        format!("{what} kept in the data folder, under {}.", super::items::ASIDE)
    }
}

/// The longest version another device's list is taken at its word for: what it says is shown as it came.
const VERSION_MOST: usize = 24;
/// And the longest name of one: its list may give any (rel-security).
const NAME_MOST: usize = 40;

/// Another device and what it runs: "Tablet (2.0.0)", or "Phone (the older app, last changed 3 Dec)" for one that does not say, which
/// takes what only this app stores off every other device at its next sync (`docs/rust/R8.md`).
fn runs(app: &App, one: &Runs, now: i64) -> String {
    let name = one_line::flat(&one.name, NAME_MOST);
    let plain = |v: &&str| {
        v.len() <= VERSION_MOST
            && v.starts_with(|c: char| c.is_ascii_digit())
            && v.bytes().all(|b| b.is_ascii_graphic())
    };
    if let Some(version) = one.app.as_deref().filter(plain) {
        return format!("{name} ({version})");
    }
    let zone = i32::try_from((app.zone)(one.at) / 60_000).unwrap_or(0);
    let at = dates::short(one.at, zone, Some(now));
    format!("{name} (the older app, last changed {})", at.split(',').next().unwrap_or_default())
}

/// `describe(r)`.
///
/// Where it did nothing, what the last that `did` something did stands after it.
pub(super) fn describe(app: &App, r: &SyncReport, did: Option<&SyncReport>) -> String {
    let mut parts = counted(r);
    if !r.recoveries.is_empty() {
        parts.push("guide originals kept in ai/guide-recovery".to_string());
    }
    if let Some(first) = r.unread.first() {
        parts.push(format!("{} waiting, as they cannot be read ({})", r.unread.len(), called(app, first)));
    }
    let with = if r.runs.is_empty() {
        " No other device has synced here yet.".to_string()
    } else {
        let runs: Vec<String> = r.runs.iter().map(|one| runs(app, one, r.at)).collect();
        format!(" With {}.", runs.join(", "))
    };
    let now = if parts.is_empty() { ", nothing changed.".to_string() } else { format!(": {}.", parts.join(", ")) };
    let before = did.filter(|_| parts.is_empty());
    let before = before.map(|did| format!(" At {}: {}.", app.clock(did.at), counted(did).join(", ")));
    format!("Synced at {}{now}{}{with}", app.clock(r.at), before.unwrap_or_default())
}

/// What one did, counted: nothing of what it did nothing of.
fn counted(r: &SyncReport) -> Vec<String> {
    let all = [(r.sent, "sent"), (r.received, "received"), (r.merged, "merged"), (r.copies, "kept as copies")];
    all.iter().filter(|(n, _)| *n > 0).map(|(n, word)| format!("{n} {word}")).collect()
}

// ---- a guide open in the reader --------------------------------------------------------------------------------------

/// `openGuide(deckId)`: looked at at once, and often while it is read.
pub fn open_guide(app: &mut App, deck: &str) {
    app.with(|centre: &mut SyncCenter, app| {
        if centre.guide.as_deref() == Some(deck) {
            return;
        }
        centre.guide = Some(deck.to_string());
        centre.look_at = Some((centre.clock)() + READING_MS);
        if SyncCenter::prefs(app).auto {
            centre.request(app, Request::Save);
        }
    });
}

/// `closeGuide()`: what was written in it goes out.
pub fn close_guide(app: &mut App) {
    app.with(|centre: &mut SyncCenter, app| {
        if centre.guide.take().is_some()
            && SyncCenter::prefs(app).auto
            && centre.checked.as_ref().map(|(books, _)| *books) != Some(centre.books)
        {
            centre.request(app, Request::Save);
        }
    });
}

/// `bookChanged()`: a guide was written here.
pub fn book_changed(app: &mut App) {
    app.with(|centre: &mut SyncCenter, _| centre.books += 1);
    changed(app);
}

/// `presentChanges`: a presentation or a picture of one was written here.
pub fn present_changed(app: &mut App) {
    app.with(|centre: &mut SyncCenter, _| centre.presents += 1);
    changed(app);
}

/// `presentationStatus(p)`: whether another device has all of `p` as it is here, its pictures too, or what stands in
/// the way of that on this one.
pub fn presentation_status(app: &App, p: &Presentation) -> String {
    if let Some(here) = holder::unsaved(app) {
        return here.to_string();
    }
    let prefs = SyncCenter::prefs(app);
    let Some(centre) = app.held::<SyncCenter>().filter(|centre| centre.on(app)) else {
        let sync = crate::places::to(SettingsTopic::Sync, None, "Sync");
        return format!(
            "Kept on this device. To show it from another one, export a travel copy, or connect both in {sync}."
        );
    };
    if centre.running {
        return "Checking presentations\u{2026}".to_string();
    }
    if let Some(problem) = &centre.problem {
        return problem.clone();
    }
    let checked = centre.checked.as_ref().is_some_and(|(_, at)| *at == place(prefs));
    let report = centre.last.as_ref().filter(|_| checked && centre.checked_presents == Some(centre.presents));
    let Some(report) = report else {
        return if prefs.auto { "Waiting for sync." } else { "Saved here. Tap Sync now." }.to_string();
    };
    let files = picture_names(p).into_iter().map(|name| format!("present/media/{name}"));
    let files = files.chain([format!("present/{}.json", p.id)]);
    let holding = |file: String| report.presentation_peers.iter().find(|(path, _)| *path == file).map(|(_, who)| who);
    // Each file of it, by the devices that hold it: one nobody was told of has not been agreed here either.
    let Some(held) = files.map(holding).collect::<Option<Vec<_>>>() else {
        return "Some files have not synced. Check pictures and sync again.".to_string();
    };
    let first = held.first().into_iter().flat_map(|who| who.iter());
    let peers: Vec<&String> = first.filter(|peer| held.iter().all(|who| who.contains(peer))).collect();
    let at = app.clock(report.at);
    if peers.is_empty() {
        return format!("Synced at {at}. No other device has said that it has it.");
    }
    let called = |id: &&String| report.peer_names.iter().find(|(of, _)| of == *id).map(|(_, name)| name.as_str());
    let names: Vec<&str> = peers.iter().filter_map(called).collect();
    format!("The same as on {}, checked at {at}.", names.join(", "))
}

/// `guideStatus(deckId)`: whether another device has this guide as it is here. Sent and seen are not the same.
pub fn guide_status(app: &App, deck: &str) -> String {
    let p = SyncCenter::prefs(app);
    let Some(centre) = app.held::<SyncCenter>().filter(|centre| centre.on(app)) else {
        let sync = crate::places::to(SettingsTopic::Sync, None, "Sync");
        return format!("Kept on this device. To read it on another one too, connect both in {sync}.");
    };
    if centre.running {
        return "Checking this guide\u{2026}".to_string();
    }
    if let Some(problem) = &centre.problem {
        return format!("Saved here. {problem}");
    }
    let checked = centre.checked.as_ref().filter(|(_, at)| *at == place(p));
    let (Some(report), Some((books, _))) = (&centre.last, checked) else {
        return if p.auto { "Waiting for the first sync." } else { "Automatic sync is off. Tap Sync now." }.to_string();
    };
    if *books != centre.books {
        let waits = if p.auto { "Waiting to sync\u{2026}" } else { "Tap Sync now." };
        return format!("Saved here. {waits}");
    }
    let at = app.clock(report.at);
    let path = format!("ai/{}", guide_book::path(deck));
    match report.guide_peers.iter().find(|(p, _)| *p == path) {
        None => format!("Checked at {at}. No guide for this deck on the connected devices."),
        Some((_, peers)) => {
            let so = if peers.is_empty() {
                format!("Synced at {at}. Waiting for another device.")
            } else {
                format!("The same as on {}, checked at {at}.", peers.join(", "))
            };
            if centre.art.failed > 0 { so + " Artwork pending." } else { so }
        }
    }
}

/// `guideRecoveries(deckId)`: the originals kept of a deck's guide where two edits met.
pub fn guide_recoveries(app: &App, deck: &str) -> Vec<String> {
    let book = guide_book::path(deck);
    let leaf = book.rsplit('/').next().unwrap_or(&book);
    let prefix = leaf.strip_suffix("book.json").unwrap_or(leaf);
    let hash = |name: &str| {
        name.strip_suffix(".json")
            .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
    };
    let of = |path: &&String| {
        let rest = path.strip_prefix(GUIDE_RECOVERY).and_then(|rest| rest.strip_prefix('/'));
        rest.and_then(|rest| rest.split_once('/')).is_some_and(|(leaf, name)| {
            (leaf == format!("{prefix}book.json") || leaf == format!("{prefix}notes.json")) && hash(name)
        })
    };
    app.held::<SyncCenter>().map(|centre| centre.originals.iter().filter(of).cloned().collect()).unwrap_or_default()
}

/// For a test: `clock` is the time to it.
pub fn timed(app: &mut App, clock: fn() -> i64) {
    app.with(|centre: &mut SyncCenter, _| centre.clock = clock);
}
