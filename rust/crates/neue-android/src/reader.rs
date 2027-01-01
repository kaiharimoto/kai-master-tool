//! `TalkBack`, and whatever else reads the screen through Android's accessibility: AccessKit's adapter on the activity's view
//! while the system says something of the kind is on, and nothing at all while nothing is. What the page says is
//! [`neue_host::reader`]'s; here is only when it is asked for and what is asked back, which Android says on its own thread.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_android::InjectingAdapter;
use android_activity::AndroidApp;

use crate::platform;

/// Whether anything that reads the screen is on (`AccessibilityManager.isEnabled`), as Java last said it.
static ON: AtomicBool = AtomicBool::new(false);

/// Whether the page was asked for since the adapter was made.
static WANTED: AtomicBool = AtomicBool::new(false);

/// How many things the page had that was the first answer; 0 where none stood ready.
static HANDED: AtomicUsize = AtomicUsize::new(0);

/// The page as it was last told, while anything reads the screen: what a reader hears at its very first look.
static STANDS: Mutex<Option<TreeUpdate>> = Mutex::new(None);

/// What was asked of the page since the app's thread last looked.
static ASKED: Mutex<Vec<ActionRequest>> = Mutex::new(Vec::new());

/// Whether one of them speaks or has the finger explore, as `TalkBack` does: a person listens, and does not only look.
static SPEAKS: AtomicBool = AtomicBool::new(false);

/// `Rust.reading(on, speaks)`.
pub fn reading(on: bool, speaks: bool) {
    ON.store(on, Ordering::SeqCst);
    SPEAKS.store(on && speaks, Ordering::SeqCst);
    platform::wake();
}

/// The page asked for, on Android's thread: as it was last told.
struct Wanted;

impl ActivationHandler for Wanted {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let page = STANDS.lock().unwrap_or_else(PoisonError::into_inner).clone();
        // Counted before the app's thread is told: it says how many there were as soon as it hears of it.
        HANDED.store(page.as_ref().map_or(0, |page| page.nodes.len()), Ordering::SeqCst);
        WANTED.store(true, Ordering::SeqCst);
        platform::wake();
        page
    }
}

/// Something asked of the page, kept for the app's own thread.
struct Kept;

impl ActionHandler for Kept {
    fn do_action(&mut self, request: ActionRequest) {
        ASKED.lock().unwrap_or_else(PoisonError::into_inner).push(request);
        platform::wake();
    }
}

/// Whether anything reads the screen.
pub fn on() -> bool {
    ON.load(Ordering::SeqCst)
}

/// Whether a person listens to the page.
pub fn speaks() -> bool {
    SPEAKS.load(Ordering::SeqCst)
}

/// What was asked of the page since this was last asked.
pub fn asked() -> Vec<ActionRequest> {
    std::mem::take(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner))
}

/// The reader as the app's thread has it.
#[derive(Default)]
pub struct Reader {
    adapter: Option<InjectingAdapter>,
    /// Whether the page is being told: from when anything reads the screen, so that it stands ready for the first look, which some
    /// take but once.
    listens: bool,
    /// Whether it was said that the page was asked for.
    asked: bool,
    /// Whether the view could not be reached, which is said once and not tried again.
    failed: bool,
}

impl Reader {
    /// How many things it was handed that asked for the page just now, for the first time since something began to read the screen.
    pub fn first_asked(&mut self) -> Option<usize> {
        let wanted = WANTED.load(Ordering::SeqCst);
        (std::mem::replace(&mut self.asked, wanted) != wanted && wanted).then(|| HANDED.load(Ordering::SeqCst))
    }

    /// The adapter taken off as nothing reads the screen any more, as the system last said. Whether the page is to be told, when that
    /// changed: the adapter is put on with the first one told ([`Reader::tell`]).
    pub fn follow(&mut self) -> Option<bool> {
        let on = ON.load(Ordering::SeqCst);
        if !on {
            // What it asked last is nobody's any more.
            self.adapter = None;
            WANTED.store(false, Ordering::SeqCst);
            *STANDS.lock().unwrap_or_else(PoisonError::into_inner) = None;
            drop(asked());
        }
        let listens = on && !self.failed;
        (std::mem::replace(&mut self.listens, listens) != listens).then_some(listens)
    }

    /// Whether something reads the screen and was told no page yet.
    pub fn waits(&self) -> bool {
        self.listens && self.adapter.is_none() && !self.failed
    }

    /// The page as it is now. The first since something began to read the screen puts the adapter on `app`'s view, and not before: one
    /// put on earlier had nothing for a reader quicker than the page. Why the view could not be reached, where it could not.
    pub fn tell(&mut self, app: &AndroidApp, page: TreeUpdate) -> Result<(), String> {
        if !self.listens || self.failed {
            return Ok(());
        }
        // Let go of before the adapter is asked: Android's thread holds that one as it asks for this.
        *STANDS.lock().unwrap_or_else(PoisonError::into_inner) = Some(page.clone());
        if let Some(adapter) = &mut self.adapter {
            adapter.update_if_active(|| page);
            return Ok(());
        }
        match platform::reads(app, Wanted, Kept) {
            Ok(adapter) => {
                self.adapter = Some(adapter);
                Ok(())
            }
            Err(why) => {
                self.failed = true;
                Err(why)
            }
        }
    }
}
