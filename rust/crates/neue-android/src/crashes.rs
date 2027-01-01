//! The crash reporter's Rust half (R5.2, `docs/rust/R5.md`), as the Kotlin APK keeps a crash (`MasterToolApplication`'s
//! handler, `CrashJournalWriter`): a panic anywhere is written to `last-crash.txt`, which the Java layer's theme-free
//! screen shows on the next launch (`StartActivity`), and kept in the crash journal ([`neue_host::crash`]); an exception
//! Java did not catch is journalled here as Java hands it over; and a native crash Android reported (`ApplicationExitInfo`,
//! API 30 and up), which Java leaves in `native-exit.txt`, is adopted into the journal at the next launch.
//!
//! A panic on the app's own thread ends the process once it is kept (`android_main`), as Java's handler does. One on any other
//! thread ends that thread alone and is no crash, as Kotlin's `Background` jobs fail: it is in the app's log and said in a note
//! ([`neue_host::background`]), and the next launch has nothing of it to show.
//!
//! **Safe from a crash's handler.** Nothing here waits without a bound: the journal's folder and what the app is are
//! read with `try_lock` or from a cell set once, the scene through its bounded thread, and a panic on that thread is the
//! scene's, never kept.

use std::cell::Cell;
use std::panic::PanicHookInfo;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_entry::{self, crash_fingerprint};
use neue_host::background;
use neue_host::crash::{self, Caught, CrashScene, Here, SCENE_THREAD};
use neue_host::crash_copy::Standing;
use neue_host::frames::Native;
use neue_host::health::{HERE, Health, Memory};
use neue_host::log::Log;
use neue_host::panics;
use neue_profile::DataRoot;

use crate::log::{CRASH, say};

/// The file a crash is kept in for the next launch to show (`MasterToolApplication.CRASH_FILE`).
pub const CRASH_FILE: &str = "last-crash.txt";

/// The file the Java layer leaves a native crash in, from `ApplicationExitInfo`, for the journal to adopt.
pub const NATIVE_EXIT: &str = "native-exit.txt";

/// What a debug build's walk asked for (`Rust.provoke`), taken by the app's thread: one of
/// [`crate::panics::Provoked`]'s numbers.
pub static PROVOKED: AtomicI32 = AtomicI32::new(0);

/// A crash waits to be shown: `android_main` starts nothing (`Rust.hold`).
pub static HOLD: AtomicBool = AtomicBool::new(false);

/// When the run before this one began and ended, where Android ended it with nobody looking (`StartActivity.takenOut`).
static TAKEN_OUT: Mutex<Option<(i64, i64)>> = Mutex::new(None);

/// See [`TAKEN_OUT`].
pub fn take_out(began: i64, ended: i64) {
    *TAKEN_OUT.lock().unwrap_or_else(PoisonError::into_inner) = Some((began, ended));
}

/// See [`TAKEN_OUT`]: for as long as this process is there, whose activities are made anew.
pub fn taken_out() -> Option<(i64, i64)> {
    *TAKEN_OUT.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The preview's own folder, once `android_main` has opened it.
static ROOT: OnceLock<Arc<DataRoot>> = OnceLock::new();

/// What the app knows of its own health, once the folder is open.
static HEALTH: OnceLock<Arc<Health>> = OnceLock::new();

/// The deck nobody saved, of the window that is open: each activity has a window of its own.
static STANDING: Mutex<Option<Standing>> = Mutex::new(None);

/// A crash copies what is left there from now on.
pub fn copies(standing: Standing) {
    if let Ok(mut held) = STANDING.lock() {
        *held = Some(standing);
    }
}

/// The deck nobody saved copied, once the crash is written down.
fn copy_deck() {
    if let Some(standing) = STANDING.try_lock().ok().and_then(|held| held.clone()) {
        standing.copy();
    }
}

/// The app's version and the device in a line (`systemLine()`), as the Application said them.
static ABOUT: Mutex<Option<(String, String)>> = Mutex::new(None);

thread_local! {
    /// Whether this is the app's own thread, whose panic ends the process.
    static APP: Cell<bool> = const { Cell::new(false) };
}

/// This thread is the app's own: `android_main`, on a thread of its own for each activity made.
pub fn app_thread() {
    APP.with(|app| app.set(true));
}

fn here<'a>(version: &'a str, system: &'a str) -> Here<'a> {
    Here { version, system, zone: known }
}

/// How far the person was ahead of UTC a moment ago, for a crash, where Java is asked nothing: each line of the log asks it.
static AHEAD: AtomicI64 = AtomicI64::new(0);

/// The same without a word to Java, in the middle of a crash of its own as well.
fn known(_: i64) -> i64 {
    AHEAD.load(Ordering::Relaxed)
}

/// How far the person's clock is ahead of UTC at `at`.
fn zone(at: i64) -> i64 {
    if std::thread::panicking() {
        return known(at);
    }
    let ahead = crate::platform::zone_ahead(at);
    AHEAD.store(ahead, Ordering::Relaxed);
    ahead
}

/// `Rust.started`: what the app is, for every crash after.
pub fn started(version: &str, system: &str) {
    if let Ok(mut about) = ABOUT.lock() {
        *about = Some((version.to_string(), system.to_string()));
    }
}

/// The preview's folder opened: crashes are kept there from now on, a native end Java left is adopted, and the app's own log
/// begun, with its line a minute.
///
/// Android ends an app as it likes and says nothing to it first, so a run whose log says no "closed" is no crash here, and
/// nothing is read from it (`DiagnosticSystem.android.kt`).
pub fn opened(root: &Arc<DataRoot>) {
    let _ = ROOT.set(Arc::clone(root));
    adopt_native_exit(root);
    HEALTH.get_or_init(|| {
        let (version, system) = about();
        let log = Log::started(
            Arc::clone(root),
            &format!("{system} \u{b7} memory {}", Memory::read_proc().words(HERE)),
            zone,
        );
        let health = Health::new(log, &version, Memory::read_proc);
        health.watch(|_| {});
        health
    });
}

/// The memory and the frames now, as the minute line says them.
pub fn health() -> String {
    HEALTH.get().map_or_else(|| Memory::read_proc().words(HERE), |health| health.now())
}

/// The window drew a frame.
pub fn drew() {
    if let Some(health) = HEALTH.get() {
        health.drew("OpenGL");
    }
}

/// The page in view is `title` now.
pub fn at(title: &str) {
    if let Some(health) = HEALTH.get() {
        health.note("page", Some(title));
    }
}

/// The version and the system line, without waiting: `0.0.0-dev` and Android's words when they cannot be had.
fn about() -> (String, String) {
    ABOUT
        .try_lock()
        .ok()
        .and_then(|about| about.clone())
        .unwrap_or_else(|| ("0.0.0-dev".to_string(), format!("{} \u{b7} Android", neue_core::edition::NAME)))
}

/// What the app was doing: the builder, the preview's one page.
fn scene() -> CrashScene {
    CrashScene { page: Arc::new(|| "Builder".to_string()), ..CrashScene::default() }
}

/// The panic hook's part: a panic of the app's own thread kept for the next launch and in the journal, and any other's said while
/// the app carries on. A panic on the scene's own thread is the
/// scene's, and is not.
pub fn panicked(info: &PanicHookInfo<'_>) {
    let current = std::thread::current();
    let thread = current.name().unwrap_or("a thread with no name").to_string();
    // A tool of Ai's that breaks down is caught, and its last words are the tool's answer: the app has not crashed.
    if thread == SCENE_THREAD || neue_pages::tools::held::is_held() {
        return;
    }
    if !APP.try_with(Cell::get).unwrap_or_default() {
        let line = background::HERE.failed(info);
        if let Some(health) = HEALTH.get() {
            health.event(&line);
        }
        say(CRASH, "a thread broke down: it is in the log, and the app carries on");
        return;
    }
    let Some(root) = ROOT.get() else { return };
    let message = &panics::said(info);
    let place = info.location().map(|l| (l.file(), l.line()));
    let trace = panics::trace(message, place);
    let (version, system) = about();
    let _ = root.write(CRASH_FILE, crash::kept(&system, &trace).as_bytes());
    let headline = format!("panic: {message}");
    crash::caught(root, &Caught { trace, headline, thread }, here(&version, &system), "", &[], &scene());
    copy_deck();
    say(CRASH, "a panic kept: last-crash.txt and the journal");
}

/// `Rust.crashCaught`: an exception Java did not catch, kept in the journal; and `last-crash.txt`, which Java wrote itself,
/// written again without what reads as a key.
pub fn java(trace: &str, thread: &str, headline: &str) {
    let Some(root) = ROOT.get() else { return };
    let (version, system) = about();
    let _ = root.write(CRASH_FILE, crash::kept(&system, trace).as_bytes());
    let caught = Caught { trace: trace.to_string(), headline: headline.to_string(), thread: thread.to_string() };
    crash::caught(root, &caught, here(&version, &system), "", &[], &scene());
    copy_deck();
    say(CRASH, &format!("a Java exception kept in the journal: {headline}"));
}

/// A native end Android reported, which Java left in [`NATIVE_EXIT`] (its time on the first line, its description on
/// the second, then what else Android said), adopted into the journal as a [`crash_entry::NATIVE`] entry and taken away.
/// The Kotlin APK reads no `ApplicationExitInfo`: the entry is shaped as the desk's native entry is. Its fingerprint is the
/// signal and the first frame of the app's own, read from the trace Android keeps on API 31 and up ([`Native`]); with no
/// trace it is Android's description, which is one word for every native crash.
fn adopt_native_exit(root: &DataRoot) {
    let Ok(bytes) = root.read(NATIVE_EXIT) else { return };
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let mut lines = text.lines();
    let at = lines.next().and_then(|l| l.parse::<i64>().ok()).unwrap_or(0);
    let description = lines.next().unwrap_or_default().to_string();
    let (said, print) = if let Some(native) = Native::read(&text) {
        (format!("{} in {}", native.signal, native.frame), native.fingerprint())
    } else {
        let frame = if description.is_empty() { "unknown frame".to_string() } else { description };
        let print = crash_fingerprint::of(&format!("native crash @ {frame}"));
        (frame, print)
    };
    let (version, system) = about();
    crash::write(
        root,
        &CrashEntry {
            kind: crash_entry::NATIVE.to_string(),
            at,
            version,
            system,
            headline: format!("The app ended in native code: {said}"),
            trace: text.clone(),
            fingerprint: print.key,
            id: print.id,
            ..CrashEntry::default()
        },
        zone,
    );
    let _ = root.remove_file(NATIVE_EXIT);
    say(CRASH, &format!("a native end adopted into the journal: {said}"));
}

/// The journal as it stands, for the log: how many entries, and the newest's kind and fingerprint.
pub fn journal_said() -> String {
    let Some(root) = ROOT.get() else { return "the journal: no folder".to_string() };
    let mut all = crash::entries(root);
    all.sort_by_key(|e| e.at);
    match all.last() {
        Some(e) => format!("the journal: {} entries; the newest {} {} ({})", all.len(), e.kind, e.id, e.fingerprint),
        None => "the journal: no entries".to_string(),
    }
}
