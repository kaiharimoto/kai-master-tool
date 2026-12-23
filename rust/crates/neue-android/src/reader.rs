//! TalkBack, and whatever else reads the screen through Android's accessibility: AccessKit's adapter on the activity's view
//! while the system says something of the kind is on, and nothing at all while nothing is. What the page says is
//! [`neue_host::reader`]'s; here is only when it is asked for and what is asked back, which Android says on its own thread.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use accesskit_android::InjectingAdapter;
use android_activity::AndroidApp;

use crate::platform;

/// Whether anything that reads the screen is on (`AccessibilityManager.isEnabled`), as Java last said it.
static ON: AtomicBool = AtomicBool::new(false);

/// Whether the page was asked for since the adapter was made.
static WANTED: AtomicBool = AtomicBool::new(false);

/// What was asked of the page since the app's thread last looked.
static ASKED: Mutex<Vec<ActionRequest>> = Mutex::new(Vec::new());

/// `Rust.reading(on)`.
pub fn reading(on: bool) {
    ON.store(on, Ordering::SeqCst);
    platform::wake();
}

/// The page asked for: it is told on the app's own thread, which has it.
struct Wanted;

impl ActivationHandler for Wanted {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        WANTED.store(true, Ordering::SeqCst);
        platform::wake();
        None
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

/// The reader as the app's thread has it.
#[derive(Default)]
pub struct Reader {
    adapter: Option<InjectingAdapter>,
    /// Whether the page is being told.
    listens: bool,
    /// Whether the view could not be reached, which is said once and not tried again.
    failed: bool,
}

impl Reader {
    /// The adapter put on `app`'s view, or taken off it, as the system last said. Whether a reader listens, when that changed;
    /// else why the view could not be reached.
    pub fn follow(&mut self, app: &AndroidApp) -> Result<Option<bool>, String> {
        let on = ON.load(Ordering::SeqCst);
        if !on {
            // What it asked last is nobody's any more.
            self.adapter = None;
            WANTED.store(false, Ordering::SeqCst);
            drop(self.asked());
        } else if self.adapter.is_none() && !self.failed {
            match platform::reads(app, Wanted, Kept) {
                Ok(adapter) => self.adapter = Some(adapter),
                Err(why) => {
                    self.failed = true;
                    return Err(why);
                }
            }
        }
        let listens = on && WANTED.load(Ordering::SeqCst);
        Ok((std::mem::replace(&mut self.listens, listens) != listens).then_some(listens))
    }

    /// What was asked of the page since this was last asked.
    pub fn asked(&self) -> Vec<ActionRequest> {
        std::mem::take(&mut *ASKED.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The page as it is now.
    pub fn tell(&mut self, page: TreeUpdate) {
        if let Some(adapter) = &mut self.adapter {
            adapter.update_if_active(|| page);
        }
    }
}
