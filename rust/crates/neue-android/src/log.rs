//! Lines in the device's log under fixed tags, numbered, so the walk (`walk.sh`) can find each step and tell the order
//! they came in. Each line is `#<sequence> +<ms since start> <words>`.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Instant;

use neue_core::files::key_scrub;

use crate::platform;

/// The library loaded and `android_main` began, the data folder and the seed.
pub const START: &str = "NeueStart";
/// The activity's life: started, resumed, paused, stopped, destroyed, focus.
pub const LIFE: &str = "NeueLife";
/// A GPU surface made, resized or let go.
pub const SURFACE: &str = "NeueSurface";
/// A frame drawn, with the deck's counts, the pool and what is chosen; on a surface's first frame what was read back.
pub const FRAME: &str = "NeueFrame";
/// The page laid out anew: its form, its insets and where its cards and controls stand, in pixels of the screen.
pub const LAYOUT: &str = "NeueLayout";
/// A finger, a mouse or a pen, and what it did.
pub const TOUCH: &str = "NeueTouch";
/// A key of a hardware keyboard.
pub const KEY: &str = "NeueKey";
/// The soft keyboard asked for or put away, and the input method's states.
pub const IME: &str = "NeueIme";
/// Back, and what it closed.
pub const BACK: &str = "NeueBack";
/// The deck saved.
pub const SAVE: &str = "NeueSave";
/// A panic, said before the process ends.
pub const PANIC: &str = "NeuePanic";
/// The crash journal: a crash kept, a native end adopted, a crash the walk provoked.
pub const CRASH: &str = "NeueCrash";
/// What the builder asked of the platform (a picker, the camera, a document to write, the share sheet) and how it ended.
pub const ASK: &str = "NeueAsk";
/// The Duel Companion: opened, a press on it, what it is asked for, and what Android handed over.
pub const COMPANION: &str = "NeueCompanion";
/// Ai: what a run could not do, by its reason and never by its words.
pub const AI: &str = "NeueAi";
/// The screen: how it may turn, its bars' ink and whether it stays on.
pub const SCREEN: &str = "NeueScreen";
/// The network: the platform verifier, the card pool, its pictures, a request and its status.
pub const NET: &str = "NeueNet";

static SEQUENCE: AtomicU64 = AtomicU64::new(0);
/// Whether the walk is watching: a debug build, as Java says once the activity is made.
static WATCHED: AtomicBool = AtomicBool::new(false);
static BEGAN: OnceLock<Instant> = OnceLock::new();

/// Starts the clock and says every panic under [`PANIC`], and keeps it as a crash ([`crate::crashes::panicked`]), before
/// the default handler runs. Once a process.
pub fn start() {
    static HOOKED: OnceLock<()> = OnceLock::new();
    BEGAN.get_or_init(Instant::now);
    HOOKED.get_or_init(|| {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            say(PANIC, &info.to_string());
            crate::crashes::panicked(info);
            default(info);
        }));
    });
}

/// Whether this is a debug build, whose log the walk reads.
pub fn watched(debuggable: bool) {
    WATCHED.store(debuggable, Ordering::SeqCst);
}

/// One line under `tag` for the walk alone: what a person typed, their match, where their cards stand. A release build says
/// none of it, for the device's log goes into every bug report.
pub fn say_walk(tag: &str, words: impl FnOnce() -> String) {
    if is_watched() {
        say(tag, &words());
    }
}

/// Whether [`say_walk`] says anything.
pub fn is_watched() -> bool {
    WATCHED.load(Ordering::SeqCst)
}

/// `name`, which a person gave, for a line of the log: as it is while the walk watches, and else as `kind`. The device's log
/// goes into every bug report.
pub fn given<'a>(name: &'a str, kind: &'a str) -> &'a str {
    if is_watched() { name } else { kind }
}

/// One line under `tag`, less what reads as a key: the device's log goes into every bug report.
pub fn say(tag: &str, words: &str) {
    let sequence = SEQUENCE.fetch_add(1, Ordering::SeqCst) + 1;
    let ms = BEGAN.get_or_init(Instant::now).elapsed().as_millis();
    let line = format!("#{sequence} +{ms}ms {}", key_scrub::scrub(words)).replace('\0', "\u{2400}");
    platform::log(tag, &line);
}
