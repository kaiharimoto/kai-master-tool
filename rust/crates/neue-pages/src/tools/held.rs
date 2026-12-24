//! What breaks down inside a tool ends the tool and nothing else. The app's own panic hook runs before anything unwinds and, on
//! the window's thread, closes the app: so it is told here which panics are a tool's, and lets those by with a line in the log.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
    /// How many tools' work this thread is inside.
    static INSIDE: Cell<u32> = const { Cell::new(0) };
}

/// One deeper for as long as it lives, a panic's unwinding included.
struct Inside;

impl Inside {
    fn begin() -> Self {
        INSIDE.with(|n| n.set(n.get().saturating_add(1)));
        Inside
    }
}

impl Drop for Inside {
    fn drop(&mut self) {
        INSIDE.with(|n| n.set(n.get().saturating_sub(1)));
    }
}

/// Whether this thread is inside a tool's work, whose panic is caught: for the app's panic hook.
#[must_use]
pub fn is_held() -> bool {
    INSIDE.try_with(Cell::get).is_ok_and(|n| n > 0)
}

/// `does`, or what it said as it broke down.
///
/// # Errors
///
/// Its last words.
pub fn held<R>(does: impl FnOnce() -> R) -> Result<R, String> {
    let _inside = Inside::begin();
    catch_unwind(AssertUnwindSafe(does)).map_err(|why| {
        let words = why.downcast_ref::<&str>().map(ToString::to_string);
        words.or_else(|| why.downcast_ref::<String>().cloned()).unwrap_or_else(|| "it ended without a word".into())
    })
}
