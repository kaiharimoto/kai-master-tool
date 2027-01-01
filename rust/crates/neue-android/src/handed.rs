//! What Android hands the activity from outside (R5.3): the companion's shortcut, a deck file another app opens, and what
//! the screen is asked for. Java keeps what it was handed here until the app's thread takes it.

use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, PoisonError};

use neue_core::layout::form_factor::{FormFactor, ScreenOrientation};
use neue_core::motion::lean_pose::LeanPose;

use crate::lean::Lean;
use crate::platform;
use crate::short::Short;
use crate::turns::Size;

/// The companion's shortcut was pressed, or the walk asked as it does: open it once.
static COMPANION: AtomicBool = AtomicBool::new(false);

/// Whether the launcher can pin a shortcut (`isRequestPinShortcutSupported`), as Java last asked it.
pub static PINNABLE: AtomicBool = AtomicBool::new(false);

/// How the phone is held: how the companion's face leans by it, and how far it is tipped for the light on the cards, none
/// once nothing listens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Held {
    /// The lean.
    pub pose: LeanPose,
    /// The tilt, -1 to 1 each way.
    pub tilt: Option<(f32, f32)>,
}

/// The sensors' readings, and how the phone is held since the app's thread last looked.
static LEAN: Mutex<(Option<Lean>, Option<Held>)> = Mutex::new((None, None));

/// The system's text size and the device's name, since the app's thread last looked.
static DEVICE: Mutex<Option<(f32, String)>> = Mutex::new(None);

/// `Rust.device(fontScale, name)`.
pub fn device(font_scale: f32, name: String) {
    *DEVICE.lock().unwrap_or_else(PoisonError::into_inner) = Some((font_scale, name));
    platform::wake();
}

/// The system's text size and the device's name, when Java said them since this was last asked.
pub fn take_device() -> Option<(f32, String)> {
    DEVICE.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// How short of memory Android said it is, since the app's thread last looked: the worst of it, 0 for not.
static SHORT: AtomicI32 = AtomicI32::new(0);

/// `Rust.trim(level)`: `ComponentCallbacks2`'s level.
pub fn trim(level: i32) {
    SHORT.fetch_max(level, Ordering::SeqCst);
    platform::wake();
}

/// How short of memory Android said it is since this was last asked, where it did.
pub fn take_short() -> Option<Short> {
    Short::of(SHORT.swap(0, Ordering::SeqCst))
}

/// `Rust.companion()`.
pub fn companion() {
    COMPANION.store(true, Ordering::SeqCst);
    platform::wake();
}

/// Whether the companion was asked for since this was last asked.
pub fn take_companion() -> bool {
    COMPANION.swap(false, Ordering::SeqCst)
}

/// `Rust.tiltBegins()`: the sensors listen anew.
pub fn tilt_begins() {
    let mut lean = LEAN.lock().unwrap_or_else(PoisonError::into_inner);
    *lean = (Some(Lean::default()), None);
}

/// A reading, made into a lean by `read`: the app's thread is woken only when the face moved.
pub fn tilted(read: impl FnOnce(&mut Lean) -> Option<LeanPose>) {
    let mut lean = LEAN.lock().unwrap_or_else(PoisonError::into_inner);
    let moved = lean.0.as_mut().and_then(|lean| Some(Held { pose: read(lean)?, tilt: lean.shown() }));
    if moved.is_some() {
        lean.1 = moved;
        drop(lean);
        platform::wake();
    }
}

/// `Rust.tiltEnds()`: the sensors let go of; the face is level again.
pub fn tilt_ends() {
    let mut lean = LEAN.lock().unwrap_or_else(PoisonError::into_inner);
    *lean = (None, Some(Held { pose: LeanPose::REST, tilt: None }));
    drop(lean);
    platform::wake();
}

/// How the phone is held now, when that changed since this was last asked.
pub fn take_lean() -> Option<Held> {
    LEAN.lock().unwrap_or_else(PoisonError::into_inner).1.take()
}

/// Whether the system's animations were removed, and whether that was said since the app's thread last looked.
static STILL: Mutex<Option<bool>> = Mutex::new(None);

/// `Rust.still(still)`.
pub fn still(still: bool) {
    *STILL.lock().unwrap_or_else(PoisonError::into_inner) = Some(still);
    platform::wake();
}

/// Whether nothing is to move, when Java said so since this was last asked.
pub fn take_still() -> Option<bool> {
    STILL.lock().unwrap_or_else(PoisonError::into_inner).take()
}

/// What the device is by its own size, where Java said it.
static FORM: Mutex<Option<FormFactor>> = Mutex::new(None);

/// `Rust.size(…)`: how large the display is. The app's thread is woken where that makes the device another.
pub fn sized(size: Size) {
    let form = size.form();
    if form.is_some() && std::mem::replace(&mut *FORM.lock().unwrap_or_else(PoisonError::into_inner), form) != form {
        platform::wake();
    }
}

/// What the device is, where it is known.
pub fn form() -> Option<FormFactor> {
    *FORM.lock().unwrap_or_else(PoisonError::into_inner)
}

/// How the screen may turn before the settings are read (`MainActivity.applyOrientation(null)`): upright on a phone, lying down
/// on a tablet, and upright where nothing is known of it.
pub fn first_way() -> &'static str {
    ScreenOrientation::resolve(None, form().unwrap_or(FormFactor::Phone), false).key()
}

/// The device came on to a network, since the app's thread last looked; and whether that thread waits for one, with cards on the
/// screen whose pictures failed and somebody there.
static ON_NETWORK: AtomicBool = AtomicBool::new(false);
pub static MISSES: AtomicBool = AtomicBool::new(false);

/// `Rust.network()`: the device is on a network. The app's thread sleeps on unless it waits for one.
pub fn network() {
    ON_NETWORK.store(true, Ordering::SeqCst);
    if MISSES.load(Ordering::SeqCst) {
        platform::wake();
    }
}

/// Whether the device came on to a network since this was last asked.
pub fn take_network() -> bool {
    ON_NETWORK.swap(false, Ordering::SeqCst)
}

/// What the screen is asked for (`MainActivity`'s `applyOrientation`, `keepsScreenOn` and the bars' ink), as the Java
/// layer last heard it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Screen {
    /// How it may turn.
    pub way: ScreenOrientation,
    /// Dark ink in the system's bars, over paper; else light, over ink.
    pub paper: bool,
    /// Whether 60 frames a second are enough of a screen that can do more (`MainActivity`'s `calm`).
    pub calm: bool,
    /// Whether it stays on past the system's timeout.
    pub on: bool,
}

impl Screen {
    /// The four as `NeueActivity.ask(SCREEN, …)` reads them: `portrait paper quick sleeps`.
    pub fn words(self) -> String {
        let bars = if self.paper { "paper" } else { "ink" };
        let pace = if self.calm { "calm" } else { "quick" };
        let on = if self.on { "stays on" } else { "sleeps" };
        format!("{} {bars} {pace} {on}", self.way.key())
    }
}
