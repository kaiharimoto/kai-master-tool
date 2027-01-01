//! The card pool and its pictures from the network on Android (R5.2), as the desktop preview fetches them (the twins of
//! `neue-app`'s `pool.rs` and `pictures.rs`, which are a binary's and cannot be shared yet): the pool brought up to date
//! at launch on a thread of its own, as the Kotlin app's `CardRepository.sync` does (a week old, or stored without its
//! release data), and each picture on screen read from the preview's own folder or fetched through the preview's one way
//! out, politely (`ArtLibrary`'s four workers 90 ms apart), and kept there. What the threads find waits here, and the
//! app's thread is woken to take it.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::web;
use neue_core::data::pool_sync::{self, PoolCheck, PoolProgress, PoolVersion};
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;
use neue_host::kept::{keep, kept_as};
use neue_host::pool::{Ended, Steps};
use neue_net::live::{Place, Stop};
use neue_pages::art_library::Library;
use neue_pages::brought;
use neue_pages::faces;
use neue_pages::offline::Job;
use neue_profile::DataRoot;
use neue_store::pool::PoolSource;
use skia_safe::Image;

use crate::log::{NET, say};
use crate::platform;

/// How many pictures are asked for at once (`ArtLibrary.WORKERS`).
const WORKERS: usize = 4;

/// The least time between two requests' starts, across every worker (`ArtLibrary.MIN_INTERVAL_MS`).
const PACE: Duration = Duration::from_millis(90);

/// What the threads found, for the app's thread.
pub enum Found {
    /// A card's picture, decoded, or (`None`) none to be had.
    Picture(i32, Option<Image>),
    /// A card's picture could not be asked for: nobody answered.
    Missed(i32),
    /// How far the pool's update has got.
    Step(PoolProgress),
    /// The pool's update in the preview's folder is over, and how, with the pool where it is another one now, read and ready.
    Pool(Ended, Option<Arc<CardIndex>>),
    /// What asking after the pool said; none where the pool here could not be read.
    Checked(Option<PoolCheck>),
    /// The person asked for this in Settings.
    Asked(Job),
}

static FOUND: Mutex<Vec<Found>> = Mutex::new(Vec::new());

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The app's thread told of `found`, and woken.
pub fn tell(found: Found) {
    lock(&FOUND).push(found);
    platform::wake();
}

/// What the threads found since the last look.
pub fn take() -> Vec<Found> {
    std::mem::take(&mut *lock(&FOUND))
}

/// What is at the address of a picture a browser let go of here, which may hold the picture itself. The log says how it went, and
/// neither the address nor its host.
pub fn dropped(address: &str) -> Option<Vec<u8>> {
    let stop = Stop::new();
    let mut asks = |at: &str| web::read_picture(web::picture_request(Place::Page, at), &stop);
    let bytes = match brought::within(address) {
        Some(bytes) => Some(bytes),
        None => web::picture(&mut asks, address).ok(),
    }
    .filter(|bytes| !bytes.is_empty());
    let how = bytes.as_ref().map_or_else(|| "nothing came".to_string(), |bytes| format!("{} bytes", bytes.len()));
    say(NET, &format!("a dropped picture's address: {how}"));
    bytes
}

/// Now, in epoch milliseconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// YGOPRODeck, through the preview's one way out.
struct Ygoprodeck;

impl PoolSource for Ygoprodeck {
    fn version(&self) -> Result<PoolVersion, String> {
        neue_net::pool_version().map_err(|why| why.to_string())
    }

    fn cards(&self, on_bytes: &mut dyn FnMut(i64)) -> Result<Vec<Card>, String> {
        neue_net::card_pool(on_bytes).map_err(|why| why.to_string())
    }
}

/// The pool brought up to date in `root` on a thread of its own, each step said as it changes and how it ended told; asked
/// for by a person (`force`), it is fetched however fresh it is.
pub fn start_pool(root: Arc<DataRoot>, force: bool) {
    let spawned = thread::Builder::new().name("pool".to_string()).spawn(move || {
        let mut connection = match neue_store::open(&root) {
            Ok(connection) => connection,
            Err(why) => {
                return tell(Found::Pool(Ended::failed(format!("the database cannot be used: {why}")), None));
            }
        };
        let mut last = String::new();
        let mut steps = Steps::default();
        let mut on_progress = |step: PoolProgress| {
            if steps.moves(&step) {
                tell(Found::Step(step));
            }
            let words = step.words();
            if words != last {
                say(NET, &format!("the card pool: {words}"));
                last = words;
            }
        };
        let result = neue_store::pool::sync(
            &mut connection,
            &Ygoprodeck,
            now(),
            force,
            pool_sync::DEFAULT_MAX_AGE_MS,
            &mut on_progress,
        );
        let ended = Ended::of(result, force, now());
        let read = || match neue_host::builder::pool_in(&root) {
            Ok(fresh) => {
                say(NET, &format!("the pool read again: {} cards", fresh.size()));
                Some(fresh)
            }
            Err(why) => {
                say(NET, &format!("the pool was not read again: {why}"));
                None
            }
        };
        let fresh = ended.changed.then(read).flatten();
        tell(Found::Pool(ended, fresh));
    });
    if let Err(why) = spawned {
        tell(Found::Pool(Ended::failed(format!("the pool's thread did not start: {why}")), None));
    }
}

/// Whether the pool in `root` is current, asked on a thread of its own.
pub fn check_pool(root: Arc<DataRoot>) {
    let ask = move || {
        let connection = neue_store::open(&root).ok()?;
        neue_store::pool::check(&connection, &Ygoprodeck, now()).ok()
    };
    let spawned = thread::Builder::new().name("pool check".to_string()).spawn(move || tell(Found::Checked(ask())));
    if let Err(why) = spawned {
        say(NET, &format!("the check's thread did not start: {why}"));
        tell(Found::Checked(None));
    }
}

/// One request to the pool's host, its status said: what the walk asks for (`neue.net=check`).
pub fn check() {
    let spawned = thread::Builder::new().name("net check".to_string()).spawn(|| {
        let url = format!("{}/checkDBVer.php", neue_net::BASE_URL);
        match neue_net::answered(&url, &mut |_| {}) {
            Ok(answer) => match neue_net::version_of(&answer.bytes) {
                Ok(version) => say(
                    NET,
                    &format!(
                        "GET {url}: HTTP {} through the platform verifier, version {}",
                        answer.status, version.database
                    ),
                ),
                Err(why) => say(NET, &format!("GET {url}: HTTP {}, but {why}", answer.status)),
            },
            Err(missed) => say(NET, &format!("GET {url} failed: {}", missed.why)),
        }
    });
    if let Err(why) = spawned {
        say(NET, &format!("the check's thread did not start: {why}"));
    }
}

/// The pictures' threads and what they are to fetch.
pub struct Pictures {
    shared: Arc<Shared>,
}

struct Shared {
    queue: Mutex<Queue>,
    ready: Condvar,
    pace: Mutex<Option<Instant>>,
    root: Arc<DataRoot>,
    /// Where the originals are kept, once it is open.
    library: OnceLock<Arc<Library>>,
}

#[derive(Default)]
struct Queue {
    waiting: VecDeque<(i32, String)>,
    busy: HashSet<i32>,
    /// The window they were for is gone: each thread ends once it has what it is fetching.
    over: bool,
}

/// An activity made again in the same process starts threads of its own, and these would wait for ever beside them.
impl Drop for Pictures {
    fn drop(&mut self) {
        let mut queue = lock(&self.shared.queue);
        queue.over = true;
        queue.waiting = VecDeque::new();
        drop(queue);
        self.shared.ready.notify_all();
    }
}

impl Pictures {
    /// The threads started, keeping what they fetch in `root`.
    pub fn start(root: Arc<DataRoot>) -> Self {
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            ready: Condvar::new(),
            pace: Mutex::new(None),
            root,
            library: OnceLock::new(),
        });
        for i in 0..WORKERS {
            let shared = Arc::clone(&shared);
            if let Err(why) = thread::Builder::new().name(format!("pictures-{i}")).spawn(move || work(&shared)) {
                say(NET, &format!("a pictures thread did not start: {why}"));
            }
        }
        Pictures { shared }
    }
}

impl neue_host::Pictures for Pictures {
    /// What the preview's one way out may ask, and what its folder may hold already: a picture kept there is shown
    /// whatever address it came from, as Coil shows Kotlin's from its disk cache, and only the network is refused one.
    fn may_ask(&self, url: &str) -> bool {
        neue_net::allowed(url) || kept_as(url).is_some()
    }

    fn want(&mut self, cards: Vec<(i32, String)>) {
        let mut queue = lock(&self.shared.queue);
        let busy = queue.busy.clone();
        queue.waiting = cards.into_iter().filter(|(passcode, _)| !busy.contains(passcode)).collect();
        drop(queue);
        self.shared.ready.notify_all();
    }

    fn originals(&mut self, library: Arc<Library>) {
        // Opened once in a window's life.
        let _ = self.shared.library.set(library);
    }
}

fn work(shared: &Shared) {
    loop {
        let (passcode, url) = {
            let mut queue = lock(&shared.queue);
            loop {
                if queue.over {
                    return;
                }
                if let Some(next) = queue.waiting.pop_front() {
                    queue.busy.insert(next.0);
                    break next;
                }
                queue = shared.ready.wait(queue).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let image = fetch(shared, passcode, &url);
        lock(&shared.queue).busy.remove(&passcode);
        tell(match image {
            Ok(image) => Found::Picture(passcode, image),
            Err(Away) => Found::Missed(passcode),
        });
    }
}

/// Nobody answered: there is no network, or not this far.
struct Away;

/// One card's picture, its small render or its whole original (`faces::whole`): kept from before, else asked for in its
/// turn and kept; none where there is none to be had.
fn fetch(shared: &Shared, passcode: i32, url: &str) -> Result<Option<Image>, Away> {
    if passcode < 0
        && let Some(library) = shared.library.get()
    {
        let bytes = library.ensure(faces::whole(passcode), Some(url));
        return Ok(bytes.and_then(|bytes| faces::decode(passcode, &bytes).ok()));
    }
    let kept = kept_as(url);
    if let Some((_, file)) = &kept
        && let Ok(bytes) = shared.root.read(file)
        && let Ok(image) = faces::decode(passcode, &bytes)
    {
        return Ok(Some(image));
    }
    // An address that is not the network's to ask waits for no turn: it was kept, or there is no picture.
    if !neue_net::allowed(url) {
        return Ok(None);
    }
    pace(shared);
    let bytes = match neue_net::get(url) {
        Ok(bytes) => bytes,
        Err(why) => return if why.on_the_way() { Err(Away) } else { Ok(None) },
    };
    let Ok(image) = faces::decode(passcode, &bytes) else { return Ok(None) };
    if let Some(kept) = &kept
        && let Err(why) = keep(&shared.root, kept, &bytes)
    {
        say(NET, &format!("the picture of {passcode} was not kept: {why}"));
    }
    Ok(Some(image))
}

fn pace(shared: &Shared) {
    let mut last = lock(&shared.pace);
    if let Some(at) = *last {
        let next = at + PACE;
        let now = Instant::now();
        if now < next {
            thread::sleep(next - now);
        }
    }
    *last = Some(Instant::now());
}
