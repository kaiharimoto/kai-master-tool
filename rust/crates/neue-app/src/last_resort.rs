//! The app's end where the close cannot come to its own (`LastResort.kt`, B1181): a data folder whose drive no longer answers holds
//! whoever touches it, the window's thread among them, and the window stood there for good. Begun with the close, by whichever way
//! out, before anything of it touches a file, on a thread that touches none ([`neue_host::last`]), which ends the process where a step
//! of the close stands for too long. One that is only slow gets on.

#[cfg(target_os = "linux")]
use std::sync::Weak;
use std::sync::{Arc, LazyLock};
#[cfg(target_os = "linux")]
use std::sync::{Mutex, PoisonError};
#[cfg(not(target_os = "macos"))]
use std::time::Duration;

use neue_host::last::Last;
use winit::window::Window;

/// How long Windows is given to end the process from outside.
#[cfg(not(unix))]
const ENDS: Duration = Duration::from_secs(3);

/// How far the close has come: this process has one, whoever begins it.
static LAST: LazyLock<Last> = LazyLock::new(Last::default);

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

/// How far the close has come, for whoever closes.
pub fn last() -> Last {
    LAST.clone()
}

/// The app is closing, by whichever way out. Where one step of it stands for longer than it may, a deck that is still nowhere is
/// copied beside the library, the log's last line says what was not kept, and the process ends, whether the folder took either or not.
pub fn begin() {
    LAST.looks_on(crate::crashes::left, end);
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
        std::thread::sleep(ENDS);
        std::process::exit(0);
    }
}
