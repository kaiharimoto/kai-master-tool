//! Every card's full-size picture, on this device (`art/ArtLibrary.kt`). YGOPRODeck serves two of each card: a small one sized
//! for a grid, and the original, 813 by 1185. A card drawn wider than the small one is an upscale, and loses its small print
//! first; so the originals are fetched while the app is used, and a card is drawn from its own the moment it is here.
//!
//! - **Order.** What is on screen first (the deck, the card being read, what a search found), then the rest of the pool in its
//!   own order. [`Library::want`] goes before the queue.
//! - **Manners.** YGOPRODeck asks that its pictures be kept and not fetched again, and allows twenty requests a second: four at a
//!   time, each begun 90 ms after the last ([`Manners`]).
//! - **Cut off anywhere it goes on.** A picture is put in its place whole; what is there is what a folder's names say.
//! - **Nothing idles.** The threads wait to be told; turned off, they stop at the picture in hand. What is here is still drawn.
//! - **Asked for again.** A picture kept before its card was out in English ([`crate::art_again`]), once all that is waited for is here.
//! - **It says how far it is** ([`Told`]): what is here, what there is no original of (settled, or it would stand at 99% for
//!   ever), and how fast they come. Nobody there, nothing is told: the first look of whoever comes back says all of it.
//! - **On a phone** it waits for a network that costs nothing ([`App::unmetered`]).
//! - **Before an event** the small pictures of its decks are fetched too, whether the originals are or not ([`ahead`]).
//!
//! How a picture is fetched is the app's to hand over ([`Ways`]); it is kept in the app's own folder, under [`FOLDER`].

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_art;
use neue_core::model::deck::DeckSection;
use neue_core::offline::{self, ArtCount};
use neue_core::search::card_index::CardIndex;
use neue_profile::{DataRoot, Refusal};
use skia_safe::Image;

use looks::Looks;

use crate::faces;
use crate::menus::Ask;
use crate::shell::{App, Held, PageId, Waker, Work};
use crate::start;

mod ahead;
mod looks;

pub use looks::again;

/// Where they are kept, in the app's folder (`card-art-hd`).
pub const FOLDER: &str = "card-art-hd";

/// Where the small pictures are kept in the app's folder: under the folder and file name of their address
/// (`pictures/cards_small/<passcode>.jpg`).
pub const PICTURES: &str = "pictures";

/// Where the picture at `url` is kept in the preview's folder, and the folder it is in: [`PICTURES`], then its address's
/// last folder and file (`pictures/cards_small/<passcode>.jpg`), each a plain name; none for an address that has no such
/// names, which is fetched and not kept.
pub fn kept_as(url: &str) -> Option<(String, String)> {
    let path = url.split(['?', '#']).next()?;
    let mut parts = path.rsplit('/');
    let (file, folder) = (parts.next()?, parts.next()?);
    let plain = |name: &str| {
        !name.is_empty()
            && !name.starts_with('.')
            && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.'))
    };
    if !plain(file) || !plain(folder) {
        return None;
    }
    Some((format!("{PICTURES}/{folder}"), format!("{PICTURES}/{folder}/{file}")))
}

/// How many are fetched at once (`WORKERS`).
const WORKERS: usize = 4;
/// The most cards kept waiting before the rest of the pool.
const URGENT: usize = 400;
/// How far back the rate looks (`RATE_WINDOW_MS`), and the least it is measured over.
const RATE: Duration = Duration::from_secs(30);
const RATE_LEAST: Duration = Duration::from_secs(5);
/// How often what came is told, at most.
const TELLS: Duration = Duration::from_millis(400);
/// How many of a search's cards are wanted at once.
const RESULTS: usize = 48;
/// How often a phone's network is looked at again while the library waits for one.
const LOOKS: i64 = 30_000;
/// Fewer bytes than this are no picture.
const LEAST: usize = 1024;

/// What it says of itself when it cannot go on.
const FULL: &str = "The disk is full, so downloading stopped";
const AWAY: &str = "Waiting for the network";

/// How fast it asks.
#[derive(Debug, Clone, Copy)]
pub struct Manners {
    /// Between the starts of two requests, whichever thread makes them (`MIN_INTERVAL_MS`).
    pub pace: Duration,
    /// How long one that failed waits.
    pub again: Duration,
}

impl Default for Manners {
    fn default() -> Self {
        Manners { pace: Duration::from_millis(90), again: Duration::from_secs(30) }
    }
}

/// What the app hands over.
pub trait Ways: Send + Sync + 'static {
    /// Whether the picture at `url` may be asked for at all.
    fn may_ask(&self, url: &str) -> bool;

    /// The picture at `url`; none where the server has no such picture.
    ///
    /// # Errors
    ///
    /// It could not be reached, or would not say.
    fn picture(&self, url: &str) -> Result<Option<Vec<u8>>, String>;

    /// The picture at `url` where the server has changed it after `since`, a word as it says it ([`crate::art_again::http_date`]);
    /// whatever it has, with no such word. One that cannot ask has nothing newer.
    ///
    /// # Errors
    ///
    /// It could not be reached, or would not say.
    fn newer(&self, _url: &str, _since: Option<&str>) -> Result<Newer, String> {
        Ok(Newer::Same)
    }
}

/// What a server has in the place of a picture that is here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Newer {
    /// Nothing newer.
    Same,
    /// No picture at all.
    Nowhere,
    /// This one, and when it says it changed it.
    Is(Vec<u8>, Option<String>),
}

/// How far it is, as the window was last told.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Told {
    /// What is here, and what there is.
    pub count: ArtCount,
    /// Whether it has work left and is doing it.
    pub running: bool,
    /// Why it stopped, when it did not finish.
    pub problem: Option<&'static str>,
}

/// A card's original to be fetched.
type Wanted = (i32, Option<String>);

#[derive(Default)]
#[allow(clippy::struct_excessive_bools)] // Each is a fact of its own, and none follows from another.
struct State {
    enabled: bool,
    /// Whether the folder was read.
    scanned: bool,
    /// Threads that go on, and which run of them it is: one of an older run ends.
    going: usize,
    run: u64,
    present: HashSet<i32>,
    missing: HashSet<i32>,
    in_flight: HashSet<i32>,
    urgent: VecDeque<Wanted>,
    catalogue: Arc<Vec<Wanted>>,
    /// The pool itself, for the picture of an artwork that is not a card's first.
    pool: Arc<CardIndex>,
    cursor: usize,
    /// How often each id stands in the catalogue, and of its cards how many are here and how many are nowhere.
    times: HashMap<i32, i32>,
    have: i32,
    nowhere: i32,
    bytes: i64,
    arrivals: VecDeque<Instant>,
    began: Option<Instant>,
    /// When the last request began.
    asked: Option<Instant>,
    fault: Option<&'static str>,
    /// Those that came to be here since the window last looked.
    came: Vec<i32>,
    /// Something changed since the window was last told, and whether nobody is there to be.
    news: bool,
    resting: bool,
    /// The window was woken and has not looked yet: it is not woken again.
    unheard: bool,
    /// The window let go of it.
    over: bool,
    /// The originals to be decoded, each so many pixels wide, and those that were.
    to_decode: Vec<(i32, i32)>,
    decoded: Vec<Decoded>,
    /// Those asked for again.
    looks: Looks,
    /// The small ones of an event's decks.
    ahead: VecDeque<ahead::One>,
}

/// An original decoded for a face so many pixels wide; no picture where it does not read or cannot be had.
type Decoded = (i32, i32, Option<Image>);

impl State {
    fn settled(&self, id: i32) -> bool {
        self.present.contains(&id) || self.missing.contains(&id)
    }

    fn is_here(&mut self, id: i32) {
        if self.present.insert(id) {
            self.have += self.times.get(&id).copied().unwrap_or(0);
            self.came.push(id);
        }
        self.news = true;
    }

    fn is_nowhere(&mut self, id: i32) {
        if self.missing.insert(id) {
            self.nowhere += self.times.get(&id).copied().unwrap_or(0);
        }
        self.news = true;
    }

    /// `take()`: what is on screen first, then the rest.
    fn next(&mut self) -> Option<Wanted> {
        while let Some(one) = self.urgent.pop_front() {
            if !self.settled(one.0) && self.in_flight.insert(one.0) {
                return Some(one);
            }
        }
        let catalogue = Arc::clone(&self.catalogue);
        while let Some(one) = catalogue.get(self.cursor) {
            self.cursor += 1;
            if !self.settled(one.0) && one.1.is_some() && self.in_flight.insert(one.0) {
                return Some(one.clone());
            }
        }
        None
    }

    fn told(&self) -> Told {
        let total = i32::try_from(self.catalogue.len()).unwrap_or(i32::MAX);
        let running = self.enabled && self.going > 0 && self.have + self.nowhere < total;
        let span = self.began.map_or(RATE_LEAST, |began| began.elapsed().clamp(RATE_LEAST, RATE));
        let lately = self.arrivals.iter().filter(|at| at.elapsed() < RATE).count();
        let lately = f64::from(u32::try_from(lately).unwrap_or(u32::MAX));
        // To a tenth: what is read of it changes when the figure would.
        let per_second = if running { (lately * 10.0 / span.as_secs_f64()).round_ties_even() / 10.0 } else { 0.0 };
        let count = ArtCount { have: self.have, unavailable: self.nowhere, total, bytes: self.bytes, per_second };
        Told { count, running, problem: self.fault }
    }
}

/// The library's own hands, shared with its threads.
pub struct Library {
    ways: Arc<dyn Ways>,
    root: DataRoot,
    keeps: Keeps,
    manners: Manners,
    state: Mutex<State>,
    woken: Condvar,
    waker: Waker,
}

impl std::fmt::Debug for Library {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Library").field("told", &self.told()).finish_non_exhaustive()
    }
}

fn at(id: i32) -> String {
    format!("{FOLDER}/{id}.jpg")
}

/// A JPEG begins `FF D8`: anything else is a page of an error with a 200 on it.
fn is_picture(bytes: &[u8]) -> bool {
    bytes.len() >= LEAST && bytes.starts_with(&[0xff, 0xd8])
}

/// What a picture that could not be kept stands for: by the system's number for it, for its words are in the person's
/// language, and by those words alone, for the path beside them may have any in it.
fn unkept(why: &Refusal) -> &'static str {
    let (Refusal::Io { error, .. } | Refusal::Held { error, .. }) = why else { return AWAY };
    if why.is_full() || kotlin::contains_ignore_case(error, "space") { FULL } else { AWAY }
}

/// Keeps a picture in the data folder.
type Keeps = fn(&DataRoot, &str, &[u8]) -> Result<(), Refusal>;

impl Library {
    /// The library in `root`, its folder read on a thread of its own. It fetches nothing until it is enabled and told of cards.
    pub fn open(root: DataRoot, ways: Arc<dyn Ways>, manners: Manners, waker: Waker) -> Arc<Self> {
        Self::keeping(root, DataRoot::write, ways, manners, waker)
    }

    fn keeping(root: DataRoot, keeps: Keeps, ways: Arc<dyn Ways>, manners: Manners, waker: Waker) -> Arc<Self> {
        let library =
            Arc::new(Library { ways, root, keeps, manners, state: Mutex::default(), woken: Condvar::new(), waker });
        let (reads, tells) = (Arc::clone(&library), Arc::clone(&library));
        begins("the art library's folder", move || reads.scans());
        begins("the art library's news", move || tells_of(&tells));
        let decodes = Arc::clone(&library);
        begins("the art library's decodes", move || decodes_of(&decodes));
        let looks = Arc::clone(&library);
        begins("the art library's second looks", move || looks::looks_of(&looks));
        let ahead = Arc::clone(&library);
        begins("the art library's event", move || ahead::fetches(&ahead));
        library
    }

    fn held(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `scan()`: the folder read once: what was half written let go of, each original counted.
    fn scans(&self) {
        let _ = self.root.create_dir(FOLDER);
        let (mut here, mut bytes) = (Vec::new(), 0_i64);
        for name in self.root.list(FOLDER).unwrap_or_default() {
            let path = format!("{FOLDER}/{name}");
            if name.strip_suffix(".part").is_some() {
                // As the Kotlin app writes one, in a folder that was its own.
                let _ = self.root.remove_file(&path);
            } else if let Some((_, whose)) = name.split_once(".writing-") {
                // One half written by an app before this one; this one's own may be on its way in.
                if !whose.starts_with(&format!("{}-", std::process::id())) {
                    let _ = self.root.remove_file(&path);
                }
            } else if let Some(id) = name.strip_suffix(".jpg").and_then(kotlin::to_int_or_null)
                && let Ok(size) = self.root.size(&path)
            {
                here.push(id);
                bytes = bytes.saturating_add(i64::try_from(size).unwrap_or(0));
            }
        }
        let mut state = self.held();
        for id in here {
            state.is_here(id);
        }
        (state.bytes, state.scanned, state.news) = (state.bytes.saturating_add(bytes), true, true);
        drop(state);
        self.woken.notify_all();
    }

    /// How far it is.
    pub fn told(&self) -> Told {
        self.held().told()
    }

    /// Whether the original of `id` is here (`fileFor`).
    pub fn has(&self, id: i32) -> bool {
        self.held().present.contains(&id)
    }

    /// The original of `id`, when it is here. It reads the disk: not on the window's thread.
    pub fn read(&self, id: i32) -> Option<Vec<u8>> {
        if !self.has(id) {
            return None;
        }
        let read = self.root.read(&at(id)).ok().filter(|bytes| is_picture(bytes));
        if read.is_none() && self.root.size(&at(id)).is_err() {
            // Somebody took it away: it is fetched again in its turn.
            let mut state = self.held();
            if state.present.remove(&id) {
                state.have -= state.times.get(&id).copied().unwrap_or(0);
                (state.cursor, state.news) = (0, true);
            }
        }
        read
    }

    /// Whether the original of `id` is on its way: of a card the pool knows, not here, not known to be nowhere, and the library at work with nothing wrong.
    pub(crate) fn brings(&self, id: i32) -> bool {
        let state = self.held();
        let known = state.pool.by_id(CardId(id)).is_some();
        state.enabled && state.fault.is_none() && known && !state.settled(id)
    }

    /// Turned on or off (`enable`). Off, what is here is still drawn.
    pub fn enable(self: &Arc<Self>, on: bool) {
        let mut state = self.held();
        if state.enabled == on {
            return;
        }
        state.enabled = on;
        if on {
            self.ensures(state);
        } else {
            self.halts(&mut state);
        }
    }

    fn halts(&self, state: &mut State) {
        (state.run, state.going, state.news) = (state.run.wrapping_add(1), 0, true);
        self.woken.notify_all();
    }

    /// `catalogue(cards)`: the whole pool, in the order it is to be taken.
    pub fn catalogue(self: &Arc<Self>, pool: &Arc<CardIndex>) {
        let list: Vec<Wanted> = pool.cards().iter().map(|card| (card.id.0, card.image_url.clone())).collect();
        let mut state = self.held();
        state.pool = Arc::clone(pool);
        let mut times = HashMap::with_capacity(list.len());
        for (id, _) in &list {
            *times.entry(*id).or_insert(0) += 1;
        }
        let of = |all: &HashSet<i32>| {
            i32::try_from(list.iter().filter(|(id, _)| all.contains(id)).count()).unwrap_or(i32::MAX)
        };
        (state.have, state.nowhere) = (of(&state.present), of(&state.missing));
        (state.times, state.catalogue, state.cursor, state.news) = (times, Arc::new(list), 0, true);
        self.ensures(state);
    }

    /// `want(cards)`: these are on screen: they are taken next, the first of them first.
    pub fn want<'a>(self: &Arc<Self>, cards: impl IntoIterator<Item = &'a Card>) {
        let cards: Vec<Wanted> = cards.into_iter().map(|card| (card.id.0, card.image_url.clone())).collect();
        if cards.is_empty() {
            return;
        }
        let mut state = self.held();
        for one in cards.into_iter().rev() {
            // A picture of the person's own is here already.
            if one.0 > 0 && !state.settled(one.0) {
                state.urgent.push_front(one);
            }
        }
        state.urgent.truncate(URGENT);
        self.ensures(state);
    }

    /// `downloadAll()`: now, before a flight: what waits for the network waits no longer.
    pub fn download_all(self: &Arc<Self>) {
        let mut state = self.held();
        if !state.enabled {
            return;
        }
        if state.fault.is_some() {
            self.halts(&mut state);
            state.fault = None;
        }
        state.cursor = 0;
        self.ensures(state);
    }

    /// `ensure(card)`: the original at `url`, now: from the disk, or fetched and kept. For a thread that has time.
    pub fn ensure(&self, id: i32, url: Option<&str>) -> Option<Vec<u8>> {
        if let Some(bytes) = self.read(id) {
            return Some(bytes);
        }
        let _ = self.root.create_dir(FOLDER);
        self.fetches(id, url).ok().flatten()
    }

    /// What is to be decoded from now on, in place of what waited: each passcode, and how wide. One whose original is not here
    /// is fetched for it.
    pub(crate) fn decodes(&self, wanted: Vec<(i32, i32)>) {
        let mut state = self.held();
        if state.to_decode != wanted {
            state.to_decode = wanted;
            drop(state);
            self.woken.notify_all();
        }
    }

    /// An original for a face `width` pixels wide: its own size, or as Coil scales it down.
    pub(crate) fn decode(&self, id: i32, width: i32) -> Option<Image> {
        let pool = Arc::clone(&self.held().pool);
        let url = pool.by_id(CardId(id)).and_then(|card| card_art::show(card, Some(CardId(id))).image_url);
        let whole = faces::decode(id, &self.ensure(id, url.as_deref())?).ok()?;
        faces::scaled_for(&whole, width)
    }

    /// `ensureWorkers()`: its threads begun, unless they go already.
    fn ensures(self: &Arc<Self>, mut state: MutexGuard<'_, State>) {
        if state.enabled && state.going == 0 && !state.over {
            (state.run, state.going, state.fault) = (state.run.wrapping_add(1), WORKERS, None);
            state.arrivals.clear();
            state.began = Some(Instant::now());
            state.news = true;
            let run = state.run;
            for _ in 0..WORKERS {
                let its = Arc::clone(self);
                begins("the art library", move || works(&its, run));
            }
        }
        drop(state);
        self.woken.notify_all();
    }

    /// One picture: fetched, looked at and kept; none where there is none.
    fn fetches(&self, id: i32, url: Option<&str>) -> Result<Option<Vec<u8>>, &'static str> {
        let nowhere = || {
            self.held().is_nowhere(id);
            self.woken.notify_all();
        };
        let Some(url) = url.filter(|url| self.ways.may_ask(url)) else {
            nowhere();
            return Ok(None);
        };
        self.paces();
        let Some(bytes) = self.ways.picture(url).map_err(|_| AWAY)?.filter(|bytes| is_picture(bytes)) else {
            nowhere();
            return Ok(None);
        };
        if let Err(why) = (self.keeps)(&self.root, &at(id), &bytes) {
            return Err(unkept(&why));
        }
        let mut state = self.held();
        state.is_here(id);
        state.bytes = state.bytes.saturating_add(i64::try_from(bytes.len()).unwrap_or(0));
        state.arrivals.push_back(Instant::now());
        drop(state);
        self.woken.notify_all();
        Ok(Some(bytes))
    }

    /// Its turn waited for: each request begins a while after the last did.
    fn paces(&self) {
        let turn = {
            let mut state = self.held();
            let now = Instant::now();
            let turn = state.asked.map_or(now, |last| (last + self.manners.pace).max(now));
            state.asked = Some(turn);
            turn
        };
        thread::sleep(turn.saturating_duration_since(Instant::now()));
    }

    /// Nobody is there to be told, or somebody is again.
    fn rests(&self, resting: bool) {
        let mut state = self.held();
        if std::mem::replace(&mut state.resting, resting) && !resting {
            drop(state);
            self.woken.notify_all();
        }
    }
}

fn begins(name: &str, does: impl FnOnce() + Send + 'static) {
    // One that cannot be started leaves the small pictures, which are drawn all the same.
    let _ = thread::Builder::new().name(name.into()).spawn(does);
}

/// One of its threads: the next picture, for as long as its run goes on.
fn works(library: &Library, run: u64) {
    loop {
        let next = {
            let waits = |state: &mut State| state.run == run && !state.over && (!state.scanned || state.cursor_done());
            let state = library.woken.wait_while(library.held(), waits);
            let mut state = state.unwrap_or_else(PoisonError::into_inner);
            if state.run != run || state.over {
                return;
            }
            state.next()
        };
        let Some((id, url)) = next else {
            // The pool is gone through: whoever waits for that is told.
            library.woken.notify_all();
            continue;
        };
        let came = library.fetches(id, url.as_deref());
        let mut state = library.held();
        if state.run == run {
            let fault = came.as_ref().err().copied();
            state.news |= state.fault != fault;
            state.fault = fault;
        }
        if came == Err(AWAY) {
            // No network, or a server that would not: tried again in a while, not in a tight loop, and by nobody else before.
            let waits = |state: &mut State| state.run == run && !state.over;
            let waited = library.woken.wait_timeout_while(state, library.manners.again, waits);
            state = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
        state.in_flight.remove(&id);
        if came.is_err() {
            state.urgent.push_back((id, url));
        }
        if came == Err(FULL) && state.run == run {
            state.going -= 1;
            return;
        }
        drop(state);
        library.woken.notify_all();
    }
}

impl State {
    /// Whether there is nothing to take.
    fn cursor_done(&self) -> bool {
        self.urgent.is_empty() && self.cursor >= self.catalogue.len()
    }
}

/// The window woken for what came, a few times a second at most, while there is anything to tell and anybody to tell it.
fn tells_of(library: &Library) {
    loop {
        let quiet = |state: &mut State| {
            let lately = state.arrivals.len();
            state.arrivals.retain(|at| at.elapsed() < RATE);
            // The last of them gone by is news too: nothing comes any more.
            state.news |= state.arrivals.len() < lately;
            !state.over && (state.resting || state.unheard || (!state.news && state.arrivals.is_empty()))
        };
        let mut state = library.woken.wait_while(library.held(), quiet).unwrap_or_else(PoisonError::into_inner);
        if state.over {
            return;
        }
        state.unheard = true;
        drop(state);
        library.waker.wake();
        thread::sleep(TELLS);
    }
}

/// The thread that decodes: the first asked for first.
fn decodes_of(library: &Library) {
    loop {
        let (id, width) = {
            let idle = |state: &mut State| !state.over && state.to_decode.is_empty();
            let state = library.woken.wait_while(library.held(), idle);
            let mut state = state.unwrap_or_else(PoisonError::into_inner);
            if state.over {
                return;
            }
            state.to_decode.remove(0)
        };
        let image = library.decode(id, width);
        let mut state = library.held();
        state.to_decode.retain(|one| *one != (id, width));
        state.decoded.push((id, width, image));
        drop(state);
        library.waker.wake();
    }
}

/// The library as the app holds it, and what the window was last told and has asked for.
#[derive(Default)]
pub struct Art {
    library: Option<Arc<Library>>,
    told: Told,
    /// Whether it waits for a network that costs nothing.
    waits: bool,
    /// When the network was last looked at.
    looked: Option<i64>,
    /// The pool, the deck, the search and the card read that it was last told of.
    pool: Option<usize>,
    seen: Vec<i32>,
    /// What an event that lies ahead needs.
    ahead: ahead::Ahead,
}

impl std::fmt::Debug for Art {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Art").field("told", &self.told).finish_non_exhaustive()
    }
}

impl Held for Art {
    fn make(_: &App) -> Self {
        Art::default()
    }
}

impl Drop for Art {
    fn drop(&mut self) {
        if let Some(library) = &self.library {
            library.held().over = true;
            library.woken.notify_all();
        }
    }
}

/// The app's ways handed over, as it opens: the folder is read, and what is here is drawn from now on.
pub fn opened_by(app: &mut App, ways: Arc<dyn Ways>, manners: Manners) -> Option<Arc<Library>> {
    let library = Library::open(app.folder.clone()?, ways, manners, app.waker.clone());
    app.faces.drawn_from(&library);
    let kept = Arc::clone(&library);
    app.with(|art: &mut Art, _| art.library = Some(kept));
    app.builder.asks_again = Some(Vec::new());
    Some(library)
}

/// The library, where there is one.
pub fn library(app: &App) -> Option<&Arc<Library>> {
    app.held::<Art>()?.library.as_ref()
}

/// The originals of `cards` are taken next, the first of them first: each by its passcode and the printing it is to be drawn as. What is
/// drawn large asks for its own; this is for what is about to be.
pub(crate) fn asks(app: &App, cards: &[(i32, i32)]) {
    let Some(library) = library(app) else { return };
    let of = |(id, print): &(i32, i32)| {
        let worn = CardId(app.faces.worn(*print));
        app.builder.cards.by_id(CardId(*id)).map(|card| card_art::show(card, Some(worn)))
    };
    library.want(&cards.iter().filter_map(of).collect::<Vec<Card>>());
}

/// How far it is; nothing where there is no library.
pub fn told(app: &App) -> Option<&Told> {
    app.held::<Art>().filter(|art| art.library.is_some()).map(|art| &art.told)
}

/// Its row in Settings, in words (`describe`, and what a phone waits for).
pub fn described(app: &App) -> String {
    let Some(art) = app.held::<Art>() else { return String::new() };
    let on = app.settings().hd_art;
    let waits = if on && art.waits { "Waiting for Wi-Fi. " } else { "" };
    let enabled = on && !art.waits && !start::art_unanswered(app);
    format!("{waits}{}", offline::art_line(&art.told.count, enabled, art.told.problem, on))
}

/// `Download all`: turned on, and nothing waited for but a phone's Wi-Fi.
pub fn download_all(app: &mut App) {
    app.update_settings(|s| s.hd_art = true);
    app.with(|art: &mut Art, app| {
        art.enables(app, true);
        if let Some(library) = &art.library {
            library.download_all();
        }
    });
}

/// Their folder opened by the system (`Open folder`): a desk's alone.
pub(crate) fn shows_folder(app: &mut App) {
    shows(app, FOLDER);
}

/// The app's own folder at `path`, made where it is not there yet, opened by the system.
pub(crate) fn shows(app: &mut App, path: &str) {
    match app.folder.as_ref().map(|root| root.create_dir(path).and_then(|()| root.file_path(path))) {
        Some(Ok(path)) => app.asked.push(Ask::Show(path)),
        Some(Err(why)) => app.note(format!("The folder could not be opened: {why}")),
        None => {}
    }
}

/// What the bar shows of it, when nothing nearer is fetched (`Offline.readout`).
pub fn work(app: &App) -> Option<Work> {
    let told = told(app)?;
    let running = told.running && app.settings().hd_art;
    let said = offline::readout(None, Some(&told.count), running, told.problem)?;
    Some(Work { label: said.label.into(), figure: said.figure, detail: said.detail })
}

/// The index's line of it (`progressLine`).
pub fn line(app: &App) -> Option<String> {
    let told = told(app).filter(|told| app.settings().hd_art && told.running && !told.count.complete())?;
    Some(format!("HD art {}%", told.count.percent()))
}

impl Art {
    /// The library on or off as the settings and the network have it, and never before the setup's step is answered here
    /// (`followArt`).
    fn enables(&mut self, app: &App, now: bool) {
        let Some(library) = &self.library else { return };
        let on = app.settings().hd_art && !start::art_unanswered(app);
        let due = now || self.looked.is_none_or(|at| app.android && on && app.time - at >= LOOKS);
        if on && due {
            (self.waits, self.looked) = (!(app.unmetered)(), Some(app.time));
        } else if !on {
            (self.waits, self.looked) = (false, None);
        }
        library.enable(on && !self.waits);
    }

    /// The cards before the person, the ones that matter most first: the card read, the deck, what a search found.
    fn looks(&mut self, app: &App) {
        let Some(library) = &self.library else { return };
        let builder = &app.builder;
        let pool = Arc::as_ptr(&builder.cards).addr();
        if self.pool != Some(pool) && builder.cards.size() > 0 {
            self.pool = Some(pool);
            self.seen.clear();
            library.catalogue(&builder.cards);
        }
        let mut ids: Vec<i32> = builder.inspected().map(|card| card.id.0).into_iter().collect();
        ids.extend(DeckSection::ENTRIES.iter().flat_map(|section| builder.deck.section(*section)).map(|card| card.0));
        ids.extend(builder.results().0.iter().take(RESULTS).map(|card| card.id.0));
        if ids != self.seen {
            let mut asked = HashSet::new();
            let cards = ids.iter().filter(|id| asked.insert(**id)).filter_map(|id| {
                let worn = app.faces.worn(*id);
                builder.cards.by_id(CardId(*id)).map(|card| card_art::show(card, Some(CardId(worn))))
            });
            let cards: Vec<Card> = cards.collect();
            library.want(&cards);
            self.seen = ids;
        }
    }
}

/// The window's tick: what is before the person asked for, and how far the library is. Whether anything drawn changed.
pub(crate) fn hear(app: &mut App, time: i64) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if app.held::<Art>().is_none_or(|art| art.library.is_none()) {
        return false;
    }
    let mut drawn = looks::hear(app);
    for (id, width, image) in library(app).map(|its| std::mem::take(&mut its.held().decoded)).unwrap_or_default() {
        drawn |= app.faces.put_sharp(id, width, image);
    }
    drawn
        | app.with(|art: &mut Art, app| {
            // What is before the person is known before the first of them is taken.
            art.looks(app);
            art.enables(app, false);
            let Some(library) = art.library.clone() else { return false };
            let awake = app.ambient.awake(time);
            library.rests(!awake);
            if !awake {
                return false;
            }
            art.ahead.looks(app, &library);
            let (told, came) = {
                let mut state = library.held();
                (state.news, state.unheard) = (false, false);
                (state.told(), std::mem::take(&mut state.came))
            };
            library.woken.notify_all();
            let before = (work_of(&art.told), art.told.clone());
            art.told = told;
            // One that is on screen (`version`), the bar's figure, or everything of it where its row stands.
            app.faces.arrived(&came)
                || before.0 != work_of(&art.told)
                || (app.page() == PageId::Settings && before.1 != art.told)
        })
}

fn work_of(told: &Told) -> (i32, bool, Option<&'static str>) {
    (told.count.percent(), told.running, told.problem)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    use super::*;

    fn refused(path: &str, error: &str) -> Refusal {
        Refusal::Io { path: path.into(), error: error.into() }
    }

    #[test]
    fn a_full_disk_is_told_from_everything_else() {
        let of = |error: &str| unkept(&refused("/home/kim/workspace/data", error));
        assert_eq!(of("No space left on device (os error 28)"), FULL);
        assert_eq!(of("There is not enough Space on the disk. (os error 112)"), FULL);
        assert_eq!(of("Permission denied (os error 13)"), AWAY, "whatever the folder is called");
        assert_eq!(of("it went"), AWAY);
        // In another language, by its number alone.
        let number = if cfg!(windows) { 112 } else { 28 };
        assert_eq!(of(&format!("Auf dem Medium ist kein Platz mehr (os error {number})")), FULL);
        assert_eq!(unkept(&Refusal::Outside { path: "/home/kim/space".into() }), AWAY);
    }

    /// A made-up server that has every picture, and counts how often it is asked.
    #[derive(Default)]
    struct Has(AtomicUsize);

    impl Ways for Has {
        fn may_ask(&self, _: &str) -> bool {
            true
        }

        fn picture(&self, _: &str) -> Result<Option<Vec<u8>>, String> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Some([vec![0xff, 0xd8], vec![0; LEAST]].concat()))
        }
    }

    /// A full disk ends all four threads, each at the picture it could not keep: none asks for it, or for another, again and
    /// again. Once there is room and the person asks, it goes on with every one of them.
    #[test]
    fn a_full_disk_ends_the_four_threads() {
        static FULL_NOW: AtomicBool = AtomicBool::new(true);
        let keeps: Keeps = |root, path, bytes| {
            let full = FULL_NOW.load(Ordering::SeqCst);
            if full { Err(refused(path, "No space left on device (os error 28)")) } else { root.write(path, bytes) }
        };
        let folder = DataRoot::scratch().expect("a folder");
        let has = Arc::new(Has::default());
        // Had one of them waited to try again, it would have within the test.
        let manners = Manners { pace: Duration::ZERO, again: Duration::from_millis(20) };
        let ways = Arc::clone(&has) as Arc<dyn Ways>;
        let library = Library::keeping(folder.root().clone(), keeps, ways, manners, Waker::default());
        let card =
            |i| Card { id: CardId(900_000_001 + i), image_url: Some("https://a.example/a".into()), ..Card::default() };
        library.enable(true);
        library.catalogue(&Arc::new(CardIndex::build((0..12).map(card).collect())));
        let until = |what: &str, is: &dyn Fn(&State) -> bool| {
            let began = Instant::now();
            while !is(&library.held()) {
                assert!(began.elapsed() < Duration::from_secs(20), "never: {what}");
                thread::sleep(Duration::from_millis(5));
            }
        };
        until("none goes on", &|state| state.going == 0);
        thread::sleep(Duration::from_millis(200));
        assert_eq!(has.0.load(Ordering::SeqCst), WORKERS, "each asked once");
        let told = library.told();
        assert_eq!((told.running, told.problem, told.count.have), (false, Some(FULL), 0));
        FULL_NOW.store(false, Ordering::SeqCst);
        library.download_all();
        until("whole", &|state| state.have == 12);
        assert_eq!(library.told().problem, None);
    }

    /// An old talk may hold a card the pool has lost: a video waited ten seconds for its original, at every render.
    #[test]
    fn a_card_the_pool_does_not_know_is_not_waited_for() {
        let folder = DataRoot::scratch().expect("a folder");
        let manners = Manners { pace: Duration::from_mins(1), again: Duration::from_mins(1) };
        let library = Library::open(folder.root().clone(), Arc::new(Has::default()), manners, Waker::default());
        let card = Card { alternate_ids: vec![CardId(900_000_001), CardId(900_000_002)], ..Card::default() };
        let pool = CardIndex::build(vec![Card { id: CardId(900_000_001), ..card }]);
        library.held().pool = Arc::new(pool);
        assert!(!library.brings(900_000_001), "turned off, nothing comes");
        library.held().enabled = true;
        let coming = [900_000_001, 900_000_002, 900_000_003, -5].map(|id| library.brings(id));
        assert_eq!(
            coming,
            [true, true, false, false],
            "a card, its other artwork, one nobody knows, and a picture of one's own"
        );
        library.held().is_nowhere(900_000_001);
        assert!(!library.brings(900_000_001));
    }

    #[test]
    fn the_rate_is_of_the_last_half_minute_and_of_no_less_than_five_seconds() {
        let list = (0..100).map(|id| (id, None)).collect();
        let mut state = State { enabled: true, going: 1, catalogue: Arc::new(list), ..State::default() };
        let now = Instant::now();
        (state.began, state.arrivals) = (Some(now), (0..12).map(|_| now).collect());
        assert_eq!(state.told().count.per_second.to_bits(), 2.4_f64.to_bits());
        state.enabled = false;
        assert_eq!(state.told().count.per_second.to_bits(), 0.0_f64.to_bits());
    }
}
