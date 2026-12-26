//! The app's end where the close cannot come to its own (`LastResort.kt`, B1181): a data folder whose drive no longer answers holds
//! whoever touches it, the window's thread among them, and the window stood there for good. Begun with the close, by whichever way
//! out, before anything of it touches a file, on a thread that touches none. Three seconds past what the close is given the process
//! ends, whatever is stuck. A close that is only slow is over by then.

#[cfg(target_os = "linux")]
use std::sync::Weak;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use winit::window::Window;

/// How long what is owed is given to be written, as Kotlin's close gives it (`CLOSING_MS`).
const CLOSING: Duration = Duration::from_secs(5);
/// How long past what the close is given.
const PAST: Duration = Duration::from_secs(3);
/// How long the trainer's runs are waited for once everything is kept: `neue_prior`'s own limit.
pub const TRAINER: Duration = Duration::from_secs(5);

/// The window it puts away first, on Linux: a thread the system itself cannot end, as on a drive that is frozen, keeps the process's
/// hold on the screen, and its last picture stood there after it. Elsewhere a window is its own thread's to put away, and that one
/// may be what is stuck.
#[cfg(target_os = "linux")]
static WINDOW: Mutex<Weak<Window>> = Mutex::new(Weak::new());

/// The app's window is `window` now.
pub fn puts_away(window: &Arc<Window>) {
    #[cfg(target_os = "linux")]
    {
        *WINDOW.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(window);
    }
    #[cfg(not(target_os = "linux"))]
    let _ = window;
}

/// When the process ends; none while nobody closes.
static ENDS: Mutex<Option<Instant>> = Mutex::new(None);

/// The app is closing. What this does is written down now, by a thread of its own, since the log may be what hangs.
pub fn begin() {
    let mut ends = ENDS.lock().unwrap_or_else(PoisonError::into_inner);
    if ends.is_some() {
        return;
    }
    *ends = Some(Instant::now() + CLOSING + PAST);
    drop(ends);
    // Where a thread cannot be started the close is as it was before.
    let _ = std::thread::Builder::new().name("the last resort".into()).spawn(|| waits(&ENDS, end));
    let _ = std::thread::Builder::new().name("the last resort's word".into()).spawn(|| {
        let most = (CLOSING + PAST).as_secs();
        crate::crashes::event(&format!("closing: whatever still hangs in {most} seconds is left, and the app ends"));
    });
}

/// What was owed is kept, and what comes next may take `more` of its own.
pub fn goes_on(more: Duration) {
    let mut ends = ENDS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(ends) = ends.as_mut() {
        *ends = (*ends).max(Instant::now() + more + PAST);
    }
}

/// `then` once the time `ends` holds has come, wherever it is put meanwhile.
fn waits(ends: &Mutex<Option<Instant>>, then: impl FnOnce()) {
    loop {
        let at = *ends.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(left) = at.map(|at| at.saturating_duration_since(Instant::now())) else { return };
        if left.is_zero() {
            return then();
        }
        std::thread::sleep(left);
    }
}

/// The process ended with nothing of its own run first: what a program does as it exits could be what hangs.
fn end() {
    #[cfg(target_os = "linux")]
    {
        // On a thread of its own: whoever is stuck may hold what the screen's own system asks for.
        let _ = std::thread::Builder::new().name("the window, put away".into()).spawn(|| {
            if let Some(window) = WINDOW.lock().unwrap_or_else(PoisonError::into_inner).upgrade() {
                window.set_visible(false);
            }
        });
        std::thread::sleep(Duration::from_millis(500));
    }
    #[cfg(unix)]
    signal_hook::low_level::exit(0);
    #[cfg(not(unix))]
    {
        // Windows asks every library in the program as it exits, and one may be stuck: another program ends it instead.
        let me = std::process::id().to_string();
        let taskkill = std::env::var_os("SystemRoot").map_or_else(
            || "taskkill".into(),
            |root| std::path::Path::new(&root).join("System32").join("taskkill.exe"),
        );
        let _ = std::process::Command::new(taskkill).args(["/F", "/PID", &me]).spawn();
        std::thread::sleep(PAST);
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_as_long_as_it_is_given_and_no_less() {
        let ends = Mutex::new(Some(Instant::now() + Duration::from_millis(80)));
        let begun = Instant::now();
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(20));
                *ends.lock().expect("held by nobody who broke down") = Some(begun + Duration::from_millis(250));
            });
            waits(&ends, || assert!(begun.elapsed() >= Duration::from_millis(250), "{:?}", begun.elapsed()));
        });
        waits(&Mutex::new(None), || panic!("nobody closes"));
    }
}
