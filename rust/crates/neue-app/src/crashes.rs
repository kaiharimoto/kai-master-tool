//! What the desk keeps of a crash (`Main.kt`, `Platform.writeCrash`): the run's log, a panic on the window's own thread
//! written down before the process ends, and what the run before this one left. A panic on another thread ends that thread
//! alone, as Kotlin's `Background` work fails without closing the app, and is a line in the log.
//!
//! **Safe from a crash's handler.** The hook takes no lock it could wait on for ever: the page in view is asked for with
//! `try_lock`, and the journal reads it on a thread of its own with a bound ([`CrashScene`]).

use std::panic::PanicHookInfo;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, ThreadId};

use neue_core::operator::{operator_log, unattended};
use neue_host::background;
use neue_host::crash::{self, Caught, CrashScene, Here, SCENE_THREAD};
use neue_host::crash_copy::Standing;
use neue_host::guard::Guard;
use neue_host::health::{HERE, Health, Memory};
use neue_host::last::{self, Last};
use neue_host::log::Log;
use neue_host::panics;
use neue_host::session_end;
use neue_profile::DataRoot;

use crate::{ends, last_resort, memory, versions, zone};

/// What the hook writes a crash with.
struct Keeper {
    root: Arc<DataRoot>,
    log: Log,
    health: Arc<Health>,
    version: String,
    system: String,
    /// The window's own thread: a crash there is the app's.
    main: ThreadId,
}

static KEEPER: OnceLock<Keeper> = OnceLock::new();

/// The page in view, for a crash's entry.
static PAGE: Mutex<String> = Mutex::new(String::new());

/// The window's deck that nobody saved, copied at a crash.
static STANDING: OnceLock<Standing> = OnceLock::new();

/// A crash copies what is left there.
pub fn copies(standing: Standing) {
    let _ = STANDING.set(standing);
}

/// What the run before this one left.
#[derive(Default)]
pub struct Before {
    /// Its crash's trace, when it crashed.
    pub trace: Option<String>,
    /// The trace to show in place of the app, when the last two runs each crashed as they started.
    pub closes: Option<String>,
    /// It was closed, and not all of it could be kept in time.
    pub cut_short: bool,
}

/// The run begun: its log, what the last one left, and every crash kept from here on. Called on the window's own thread
/// before anything of the app is read. `system` is the app and the machine in a line.
pub fn begun(root: &DataRoot, version: &str, system: &str) -> Before {
    // On a share the log goes on whoever was there: its last line says that this run was closed. It alone.
    let own = Arc::new(root.clone());
    let root = Arc::new(root.for_what_only_adds());
    // A person's quit is over once the app is opened again (`DeskLaunch.started`).
    if let Ok(here) = root.of_this_computer() {
        let _ = here.remove_file(&quit_file());
    }
    let about = format!("{system} \u{b7} process {} \u{b7} memory {}", std::process::id(), memory::read().words(HERE));
    let log = Log::started(Arc::clone(&root), &about, zone::ahead);
    let health = Health::with_its_hours(log.clone(), own, version, memory::read);
    // One whose folder took no last line said elsewhere that it was closed: it did not crash.
    let unsaid = log.previous.as_ref().filter(|last| !last.closed);
    let stood = unsaid.is_some_and(|run| last::left_word(&std::env::temp_dir(), &run.session));
    let cut_short = stood || log.previous.as_ref().is_some_and(last::was_cut_short);
    // The loop is read before the journal gains this launch's own entry for a run that never closed.
    let closes = crash::loop_trace(&root, log.previous.as_ref(), zone::ahead);
    let trace = crash::previous(&root);
    {
        let (root, last, log) = (Arc::clone(&root), log.previous.clone(), log.clone());
        let (version, system) = (version.to_string(), system.to_string());
        let (keeps, own) = (Arc::clone(&root), version.clone());
        // A Rust program leaves no report of a native crash of its own to adopt.
        let journal = move || {
            // A computer turned off is no crash, though Windows never said so to the app.
            let ended = last.as_ref().is_some_and(|last| session_end::ended(last, zone::ahead));
            if ended {
                log.event("the last run never closed, and a Windows session ended then: not counted as a crash");
            }
            if stood {
                log.event("the last run was closed while its folder did not answer: not counted as a crash");
            }
            let here = Here { version: &version, system: &system, zone: zone::ahead };
            crash::at_launch(&root, last.as_ref().filter(|_| !ended && !stood), here, &[]);
            if let Some(said) = last.as_ref().and_then(|last| crash::again(&root, last, zone::ahead)) {
                log.event(&said);
                background::HERE.says(said);
            }
        };
        // Where it cannot be started, the journal waits for the next launch.
        if versions::new_here(&keeps, &own) {
            // What puts this version out again counts its crashes, the last one's among them.
            journal();
        } else {
            let _ = thread::Builder::new().name("the crash journal".into()).spawn(journal);
        }
    }
    let keeper = Keeper {
        root,
        log,
        health,
        version: version.to_string(),
        system: system.to_string(),
        main: thread::current().id(),
    };
    if KEEPER.set(keeper).is_ok() {
        let default = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            default(info);
            panicked(info);
        }));
    }
    Before { closes: closes.map(|newest| trace.clone().unwrap_or(newest)), trace, cut_short }
}

/// The file that says the person quit, which keeps whatever would start the app again from it (`Unattended.QUIT`).
fn quit_file() -> String {
    format!("{}/{}", operator_log::FOLDER, unattended::QUIT)
}

/// `DeskLaunch.quitting`: the person quit. Whoever keeps the app running starts nothing until it is opened again.
pub fn quitting() {
    if let Some(keeper) = KEEPER.get() {
        quit(&keeper.root);
    }
}

/// The same of a person who was told why the app does not open: kept running, it would tell them again for ever.
pub fn was_told() {
    quitting();
}

/// The same of a run that ended before it had a log, on the folder `root`.
pub fn quit(root: &DataRoot) {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_millis());
    // On this computer's own side: another's is its own. And as Kotlin's: a quit that cannot be written down is a quit all the same.
    let Ok(root) = root.of_this_computer() else { return };
    let _ = root.create_dir(operator_log::FOLDER).and_then(|()| root.write(&quit_file(), now.to_string().as_bytes()));
}

/// One thing that happened, in the log.
pub fn event(words: &str) {
    if let Some(keeper) = KEEPER.get() {
        keeper.log.event(words);
    }
}

/// The memory and the frames now, as the minute line says them.
pub fn health() -> String {
    KEEPER.get().map_or_else(|| memory::read().words(HERE), |keeper| keeper.health.now())
}

/// What the computer has to run this on: its processor's threads, and on Windows what every program may ask for together. The window is
/// drawn by the processor, so there is no graphics card to name.
pub fn machine() -> String {
    let threads = thread::available_parallelism().map_or_else(|_| "?".to_string(), |n| n.to_string());
    let commit = memory::read().commit.map(|(all, left)| {
        let left = left.map(|left| format!(", {left} left")).unwrap_or_default();
        format!(" \u{b7} commit limit {all} MB{left}")
    });
    format!("{threads} threads{} \u{b7} drawn by the processor", commit.unwrap_or_default())
}

/// A line a minute from now on, `told` handed the memory read for each.
pub fn watch(told: impl Fn(Memory) + Send + 'static) {
    if let Some(keeper) = KEEPER.get() {
        keeper.health.watch(told);
    }
}

/// The memory guard of this run; none for a scene's, which writes nothing anywhere.
pub fn guard() -> Option<Guard> {
    KEEPER.get().map(|keeper| Guard::new(keeper.log.clone(), &keeper.version, &keeper.system))
}

/// The app closed as a program should, but for what `last` could not keep.
pub fn closed(last: &Last) {
    last.at("the log's last line");
    if let Some(keeper) = KEEPER.get() {
        keeper.health.closed(&last.words());
    }
    last.at("the program's end");
}

/// The close came to no end of its own, and `words` say what it leaves: a deck still nowhere copied as a crash's is, and the log's last
/// line.
pub fn left(words: &str) {
    // For whoever started it from a terminal: the log lies in the folder that does not answer.
    eprintln!("closed{words}");
    if let Some(keeper) = KEEPER.get() {
        // Not waited for either.
        let session = keeper.log.session.clone();
        let leaves = move || last::leaves_word(&std::env::temp_dir(), &session);
        let _ = thread::Builder::new().name("the word elsewhere".into()).spawn(leaves);
    }
    if last_resort::last().owes_a_deck()
        && let Some(standing) = STANDING.get()
    {
        standing.copy();
    }
    if let Some(keeper) = KEEPER.get() {
        keeper.health.closed(words);
    }
}

/// The page in view is `title` now.
pub fn at(title: &str) {
    if let Ok(mut page) = PAGE.lock()
        && *page != title
    {
        title.clone_into(&mut page);
        if let Some(keeper) = KEEPER.get() {
            keeper.health.note("page", Some(title));
        }
    }
}

/// The window drew a frame.
pub fn drew() {
    if let Some(keeper) = KEEPER.get() {
        keeper.health.drew("software");
    }
}

/// The hook's part.
fn panicked(info: &PanicHookInfo<'_>) {
    let Some(keeper) = KEEPER.get() else { return };
    let current = thread::current();
    let thread = current.name().unwrap_or("a thread with no name").to_string();
    if thread == SCENE_THREAD {
        return;
    }
    if current.id() != keeper.main {
        keeper.log.event(&background::HERE.failed(info));
        return;
    }
    let message = &panics::said(info);
    let place = info.location().map(|l| (l.file(), l.line()));
    if neue_pages::tools::held::is_held() {
        // A tool of Ai's broke down: it is caught, and its last words are the tool's answer.
        let place = place.map_or_else(String::new, |(file, line)| format!(" \u{b7} at {}", panics::frame(file, line)));
        keeper.log.event(&format!("a tool of Ai's broke down \u{b7} {message}{place}"));
        return;
    }
    let trace = panics::trace(message, place);
    let headline = format!("panic: {message}");
    keeper.log.event(&format!("crashed, {} written: {headline}", crash::CRASH_FILE));
    crash::leave(&keeper.root, &keeper.system, &trace);
    let scene = CrashScene {
        page: Arc::new(|| PAGE.try_lock().map(|page| page.clone()).unwrap_or_default()),
        ..CrashScene::default()
    };
    let caught = Caught { trace, headline, thread };
    let log = keeper.log.last_lines();
    let here = Here { version: &keeper.version, system: &keeper.system, zone: zone::ahead };
    crash::caught(&keeper.root, &caught, here, &keeper.log.session, &log, &scene);
    // Last, once the crash is written down: this may take two seconds.
    if let Some(standing) = STANDING.get() {
        standing.copy();
    }
    // As Kotlin's handler ends the process: nothing unwinds through the window system's own frames.
    ends::now(1);
}

#[cfg(test)]
mod tests {
    use std::process::Command;

    use super::*;

    #[test]
    fn a_quit_is_written_down_and_let_go_of_as_the_app_is_opened() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        quit(&root);
        let said = String::from_utf8(root.read("operator/quit").expect("written")).expect("text");
        assert!(said.parse::<u64>().is_ok_and(|at| at > 1_700_000_000_000) && said != unattended::HOLD, "{said}");
        begun(&root, "1.2.3", "Neue (Rust preview) 1.2.3");
        assert!(root.read("operator/quit").is_err());
        quitting();
        assert!(root.read("operator/quit").is_ok(), "and written again by the run that was begun");
    }

    /// Which child this process is, and the folder it writes in.
    const CHILD: &str = "NEUE_CRASH_CHILD";
    const FOLDER: &str = "NEUE_CRASH_FOLDER";

    /// The app's hook in place on this thread, then a break-down inside a tool's work, or outside any.
    fn child(kind: &str) {
        let folder = std::env::var(FOLDER).expect("a folder");
        super::begun(&DataRoot::open_at(folder.as_ref()).expect("the folder"), "0.0.0", "a test");
        if kind == "tool" {
            let came = neue_pages::tools::held::held(|| -> i32 { panic!("the tool fell in") });
            assert_eq!(came, Err("the tool fell in".to_string()));
            // Out of the tool, the thread's break-downs are the app's again.
            assert!(!neue_pages::tools::held::is_held());
            std::process::exit(7);
        }
        if kind == "deck" {
            let root = DataRoot::open_at(folder.as_ref()).expect("the folder");
            let fonts = neue_kit::fonts::Fonts::new().expect("the fonts");
            let loaded = neue_host::builder::own(Ok(&root));
            let mut host = neue_host::Host::new(fonts, loaded, None, Box::new(|_| {}));
            host.set_window(1600, 900, 1.0);
            copies(host.standing());
            host.app.builder.name = "Lantern Parade".into();
            host.app.builder.dirty = true;
            host.tick();
        }
        panic!("the app fell in");
    }

    /// A tool that breaks down on the window's thread leaves the app running and no crash; anything else there still ends it.
    #[test]
    fn a_tools_break_down_is_not_the_apps() {
        if let Ok(kind) = std::env::var(CHILD) {
            return child(&kind);
        }
        for (kind, code, crashed) in [("tool", 7, false), ("app", 1, true), ("deck", 1, true)] {
            let dir = tempfile::tempdir().expect("a folder");
            let ended = Command::new(std::env::current_exe().expect("this test"))
                .args(["--exact", "crashes::tests::a_tools_break_down_is_not_the_apps", "--test-threads=1"])
                .env(CHILD, kind)
                .env(FOLDER, dir.path())
                .output()
                .expect("a child");
            assert_eq!(ended.status.code(), Some(code), "{kind}: {}", String::from_utf8_lossy(&ended.stderr));
            assert_eq!(dir.path().join(neue_host::crash::CRASH_FILE).exists(), crashed, "{kind}");
            // What nobody had saved is beside the library, and the next start is told.
            let copies = DataRoot::open_at(dir.path()).expect("the folder").files("recovered").expect("listed");
            assert_eq!(copies.len(), usize::from(kind == "deck"), "{kind}: {copies:?}");
            assert_eq!(dir.path().join("operator/guard-restart.txt").exists(), kind == "deck", "{kind}");
        }
    }
}
