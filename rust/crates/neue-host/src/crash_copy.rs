//! The deck nobody saved, copied as the app ends in a crash (`copyAtCrash`, B996).
//!
//! A panic's hook runs before anything is unwound, on the thread that broke, with the builder perhaps half changed. So the builder is
//! not asked. After each input and at each tick the window leaves here, whole, the deck that is not saved ([`Standing`]), and the hook
//! copies that: what was changed by the very input that broke is not in it, and all before is.
//!
//! Nothing here waits without an end. The place is asked with `try_lock`, and the file is written on a thread of its own that is given
//! two seconds. The library is not asked whether it has the deck, so one changed and changed back leaves a copy too.

use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

use neue_profile::DataRoot;

use crate::{guard, log};

/// How long the copy is waited for.
const LIMIT: Duration = Duration::from_secs(2);

/// The builder's deck as it last stood whole.
pub(crate) struct Whole {
    /// Where it is copied.
    pub root: DataRoot,
    /// What it is called.
    pub called: String,
    /// The `.ydkx` it is.
    pub text: String,
    /// How far ahead of UTC the person is, in milliseconds, asked beforehand: on Android it is Java that knows.
    pub ahead: i64,
}

/// Where the window leaves the deck that is not saved, for a crash's hook. Each window has its own.
#[derive(Clone, Default)]
pub struct Standing(Arc<Mutex<Option<Arc<Whole>>>>);

impl Standing {
    /// `whole` is what stands there now, or nothing is unsaved.
    pub(crate) fn is(&self, whole: Option<Whole>) {
        if let Ok(mut held) = self.0.lock() {
            *held = whole.map(Arc::new);
        }
    }

    /// Copies it beside the library, for the next start to name and offer. Called once the crash is written down, from its hook.
    pub fn copy(&self) {
        let Some(whole) = self.0.try_lock().ok().and_then(|held| held.clone()) else { return };
        let (tells, told) = mpsc::channel();
        let copies = move || {
            let (stamp, _) = guard::stamps(log::now(), whole.ahead);
            if let Some(name) = guard::write_copy(&whole.root, &whole.called, &whole.text, &stamp) {
                guard::leave_word(&whole.root, &guard::kept_as(&name));
            }
            let _ = tells.send(());
        };
        if thread::Builder::new().name("the unsaved deck, copied at a crash".into()).spawn(copies).is_ok() {
            let _ = told.recv_timeout(LIMIT);
        }
    }
}
