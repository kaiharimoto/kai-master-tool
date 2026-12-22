//! What a thread wakes the window with. The window sleeps until something happens to it; a thread that has something for its
//! page keeps a clone of [`App::waker`](super::App::waker) and calls it, and the page on show is given
//! [`Input::Tick`](crate::desk::Input::Tick). What the thread found goes down a channel of the page's own, whose receiving end
//! is in its [`Held`](super::Held) state: read on that tick, and as the page opens, since another page may have been on show.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

/// Wakes the window, from any thread. Until a window is bound it does nothing: a studio and a test draw when they are told.
#[derive(Clone, Default)]
pub struct Waker(Arc<Inner>);

#[derive(Default)]
struct Inner {
    window: OnceLock<Box<dyn Fn() + Send + Sync>>,
    /// Woken, and the tick it is owed not given yet: whatever else is sent until then is read on the same one.
    owed: AtomicBool,
}

impl Waker {
    /// The window's own way of being woken, for this and every clone of it. The first bound stays.
    pub fn bind(&self, window: impl Fn() + Send + Sync + 'static) {
        let _ = self.0.window.set(Box::new(window));
    }

    /// The window woken, once what was found has been sent.
    pub fn wake(&self) {
        if !self.0.owed.swap(true, Ordering::SeqCst)
            && let Some(window) = self.0.window.get()
        {
            window();
        }
    }

    /// Whether a tick is owed for it, which is given now: before the page reads, so what is sent while it reads wakes the
    /// window again.
    pub fn take(&self) -> bool {
        self.0.owed.swap(false, Ordering::SeqCst)
    }
}

impl fmt::Debug for Waker {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Waker(bound {}, owed {})", self.0.window.get().is_some(), self.0.owed.load(Ordering::SeqCst))
    }
}
