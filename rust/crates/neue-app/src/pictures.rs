//! The cards' pictures for the preview's own pool (`docs/rust/R3.md`): YGOPRODeck's small render of each card on
//! screen, the address `NeueCard` hands Coil (`card.imageUrlSmall ?: card.imageUrl`, `NeueCard.kt:399`), fetched off
//! the window's thread through the preview's one way out ([`neue_net::get`]), decoded there, and kept in the preview's
//! own folder so a picture is asked for once (Coil keeps Kotlin's in its disk cache, `ImageLoading.kt:35-42`, and
//! YGOPRODeck asks that its pictures be kept rather than fetched again, `ArtLibrary.kt:50-52`).
//!
//! - **Only what is on screen.** The window hands over the cards drawn at each layout ([`Pictures::want`]); a card
//!   waiting that is no longer drawn is not asked for, as Compose cancels the request of a box that has gone.
//! - **Politely.** At most [`WORKERS`] at once, and a request started at most every [`PACE`]: the art library's manners
//!   for the same host (`ArtLibrary.kt:465-467`, four workers 90 ms apart, "under YGOPRODeck's twenty a second"), which
//!   are stricter than what Kotlin's small renders get from Coil (`OkHttp`'s `Dispatcher.maxRequestsPerHost`, five, and
//!   no pace). A picture read from the folder is not a request, and waits for neither.
//! - **What failed** is told as failed, and nothing of it is kept: the window draws the card's name, as Kotlin does
//!   for a picture Coil could not load, and asks again when the card is drawn again after it was not.

use neue_core::edition::NAME;
use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_host::kept::{keep, kept_as};
use neue_pages::art_library::Library;
use neue_pages::faces;
use neue_profile::DataRoot;
use skia_safe::Image;

use crate::folder;

/// How many pictures are asked for at once (`ArtLibrary.WORKERS`).
pub const WORKERS: usize = 4;

/// The least time between two requests' starts, across every worker (`ArtLibrary.MIN_INTERVAL_MS`).
pub const PACE: Duration = Duration::from_millis(90);

/// What the pictures' threads tell the window.
pub enum PictureEvent {
    /// A card's picture, decoded.
    Arrived(i32, Image),
    /// A card's picture could not be had: the network, the server, or a file that does not decode.
    Failed(i32),
    /// Nobody answered: there is no network, or not this far.
    Missed(i32),
}

/// The pictures' threads and what they are to fetch.
pub struct Pictures {
    shared: Arc<Shared>,
}

/// What the window and the threads share.
struct Shared {
    queue: Mutex<Queue>,
    ready: Condvar,
    /// When the last request started.
    pace: Mutex<Option<Instant>>,
    /// The preview's folder, where pictures are kept; none when it cannot be used, and then nothing is kept.
    root: Option<DataRoot>,
    /// Where the originals are kept, once it is open.
    library: OnceLock<Arc<Library>>,
}

/// The cards waiting, in the order they were drawn, and the ones being fetched now.
#[derive(Default)]
struct Queue {
    waiting: VecDeque<(i32, String)>,
    busy: HashSet<i32>,
}

/// A lock that a thread which panicked while holding it does not poison for the rest.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Pictures {
    /// The threads started, each telling its own copy of `tell` what it fetched, from its own thread.
    pub fn start(tell: impl Fn(PictureEvent) + Send + Clone + 'static) -> Self {
        let root = folder::own().map_err(|why| eprintln!("{NAME}: pictures are fetched and not kept: {why}")).ok();
        let shared = Arc::new(Shared {
            queue: Mutex::new(Queue::default()),
            ready: Condvar::new(),
            pace: Mutex::new(None),
            root,
            library: OnceLock::new(),
        });
        for i in 0..WORKERS {
            let (shared, tell) = (Arc::clone(&shared), tell.clone());
            let spawned = thread::Builder::new().name(format!("pictures-{i}")).spawn(move || work(&shared, &tell));
            if let Err(why) = spawned {
                eprintln!("{NAME}: a pictures thread did not start: {why}");
            }
        }
        Pictures { shared }
    }
}

impl neue_host::Pictures for Pictures {
    /// Only what the preview's one way out may ask: YGOPRODeck's pictures, over HTTPS.
    fn may_ask(&self, url: &str) -> bool {
        neue_net::allowed(url)
    }

    /// The cards on screen without a picture, by passcode and address, in the order they are drawn: what waits to be
    /// fetched from now on, in place of what waited before. A card being fetched is not asked for twice.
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

/// A thread's life: the next card waiting, fetched, told, for as long as the program runs.
fn work(shared: &Shared, tell: &dyn Fn(PictureEvent)) {
    loop {
        let (passcode, url) = {
            let mut queue = lock(&shared.queue);
            loop {
                if let Some(next) = queue.waiting.pop_front() {
                    queue.busy.insert(next.0);
                    break next;
                }
                queue = shared.ready.wait(queue).unwrap_or_else(PoisonError::into_inner);
            }
        };
        let event = fetch(shared, passcode, &url);
        lock(&shared.queue).busy.remove(&passcode);
        tell(event);
    }
}

/// One card's picture: kept from before, else asked for in its turn and kept.
fn fetch(shared: &Shared, passcode: i32, url: &str) -> PictureEvent {
    if passcode < 0
        && let Some(library) = shared.library.get()
    {
        let bytes = library.ensure(faces::whole(passcode), Some(url));
        let image = bytes.and_then(|bytes| faces::decode(passcode, &bytes).ok());
        return image.map_or(PictureEvent::Failed(passcode), |image| PictureEvent::Arrived(passcode, image));
    }
    let kept = kept_as(url);
    if let (Some(root), Some((_, file))) = (&shared.root, &kept)
        && let Ok(bytes) = root.read(file)
        && let Ok(image) = faces::decode(passcode, &bytes)
    {
        return PictureEvent::Arrived(passcode, image);
    }
    pace(shared);
    let bytes = match neue_net::get(url) {
        Ok(bytes) => bytes,
        Err(why) if why.on_the_way() => return PictureEvent::Missed(passcode),
        Err(_) => return PictureEvent::Failed(passcode),
    };
    // Only a picture is kept: an answer that does not decode is a failure, never a file read again next time.
    let Ok(image) = faces::decode(passcode, &bytes) else { return PictureEvent::Failed(passcode) };
    if let (Some(root), Some(kept)) = (&shared.root, &kept)
        && let Err(why) = keep(root, kept, &bytes)
    {
        eprintln!("{NAME}: the picture of {passcode} was not kept: {why}");
    }
    PictureEvent::Arrived(passcode, image)
}

/// Waits its turn: a request starts at least [`PACE`] after the last one did, whichever thread made it.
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
