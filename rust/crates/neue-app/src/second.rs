//! The app opened while it is open already (`SecondStart.kt`, B24, B1125): the second start asks the running one to bring its window to
//! the front, and leaves. The running app listens on this computer alone, and `neue.open` in the data folder says where: its port, a word
//! only who can read the folder knows, and its version. All that can be asked is its window.
//!
//! **An update's new build must never take that answer for its own**: started while the build it replaces is closing, it would leave and
//! there would be no app. So the listening ends as the closing begins ([`Listens::stop`]), a build of another version is not asked, and
//! [`take`] still watches the folder's lock for a moment after an answer.

use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

use neue_net::second_start::{self, Ear, Shows};
use neue_profile::{DataRoot, Refusal, lock::Hold};
use winit::window::{UserAttentionType, Window, WindowLevel};

/// Where the running app says how it is asked.
pub const FILE: &str = "neue.open";

/// How long the running app has to bring its window up: less than a start waits to be told.
const RAISE: Duration = Duration::from_secs(3);
/// Between two looks at the lock, and how often the running app is asked, or watched once it has answered.
const STEP: Duration = Duration::from_millis(200);
const ASK: Duration = Duration::from_secs(2);
/// How long a window that was asked to the front is given to have the keys.
const FOCUS: Duration = Duration::from_millis(500);

/// What the window's own thread is asked.
#[derive(Debug)]
pub enum Asks {
    /// The window up and to the front, and how far that came.
    Front(Sender<Came>),
    /// Asked to the front a moment ago: once more, where it has not the keys.
    Again,
    /// And where it still has not, the system lets no program take the front: its place on the taskbar says that it is wanted.
    Flash,
}

/// How far the window came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// It is up, and was asked to the front.
    Front,
    /// It is on its way up from the taskbar.
    Rising,
    /// There is none yet: the start under way shows it by itself.
    None,
}

/// What `asks` is of `window`, on the window's own thread.
pub fn does(window: Option<&Window>, asks: &Asks) {
    match (asks, window) {
        (Asks::Front(to), window) => {
            let _ = to.send(window.map_or(Came::None, front));
        }
        (Asks::Again, Some(window)) if !window.has_focus() => window.focus_window(),
        (Asks::Flash, Some(window)) if !window.has_focus() => {
            window.request_user_attention(Some(UserAttentionType::Critical));
        }
        _ => {}
    }
}

fn front(window: &Window) -> Came {
    if window.is_minimized() == Some(true) {
        // Asked to the front before it is up, winit does nothing.
        window.set_minimized(false);
        if window.is_minimized() == Some(true) {
            return Came::Rising;
        }
    }
    // Windows lets no program take the front by asking; a window that is on top of all for a moment is left there.
    window.set_window_level(WindowLevel::AlwaysOnTop);
    window.set_window_level(WindowLevel::Normal);
    window.focus_window();
    Came::Front
}

/// The window brought up by whoever runs its thread, which `send` reaches: false where that thread did not answer in time. It is called
/// off the window's thread.
fn raised(send: &impl Fn(Asks) -> bool) -> bool {
    let until = Instant::now() + RAISE;
    loop {
        let (to, came) = mpsc::channel();
        if !send(Asks::Front(to)) {
            return false;
        }
        match came.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(Came::Front | Came::None) => return true,
            Ok(Came::Rising) if Instant::now() < until => thread::sleep(STEP / 4),
            Ok(Came::Rising) | Err(_) => return false,
        }
    }
}

/// The window, as the listening thread asks for it: `.0` reaches the window's own thread, and says whether it is there.
struct Asked<S>(S);

impl<S: Fn(Asks) -> bool + Send + 'static> Shows for Asked<S> {
    fn show(&self) -> bool {
        raised(&self.0)
    }

    fn told(&self) {
        for asks in [Asks::Again, Asks::Flash] {
            thread::sleep(FOCUS);
            (self.0)(asks);
        }
    }
}

/// The running app listening for a second start, until it is stopped.
#[derive(Debug)]
pub struct Listens {
    root: DataRoot,
    ear: Ear,
}

impl Listens {
    /// Listens for a second start on `root`'s folder; `send` reaches the window's own thread, and says whether it is there.
    ///
    /// # Errors
    ///
    /// It cannot listen, or the folder does not take where it is.
    pub fn begin(root: &DataRoot, version: &str, send: impl Fn(Asks) -> bool + Send + 'static) -> Result<Self, String> {
        let listens = Listens { root: root.clone(), ear: Ear::open(version, Asked(send))? };
        if let Err(why) = root.write_private(FILE, listens.ear.says().as_bytes()) {
            listens.stop().tidy();
            return Err(why.to_string());
        }
        Ok(listens)
    }

    /// The app is closing, and answers no start from here on. It touches no disk: one that no longer answers would hold the close up
    /// before anything is kept.
    pub fn stop(self) -> Stopped {
        self.ear.shut();
        Stopped(self.root)
    }
}

/// The app no longer listens, and its folder still says where it did: a start that reads it finds nobody, and waits for the folder.
#[must_use]
#[derive(Debug)]
pub struct Stopped(DataRoot);

impl Stopped {
    /// The file taken away, once all there is to keep is kept.
    pub fn tidy(self) {
        let _ = self.0.remove_file(FILE);
    }
}

/// Asks the app that is open on `root`'s folder to show its window: whether it did.
pub fn ask(root: &DataRoot, version: &str) -> bool {
    let said = root.read(FILE).ok().and_then(|said| String::from_utf8(said).ok());
    said.is_some_and(|said| second_start::ask(&said, version))
}

/// How a start found the folder.
#[derive(Debug)]
pub enum Taken {
    /// It is this app's.
    #[allow(dead_code)] // Held for as long as it is kept, and never read.
    Held(Hold),
    /// Another app has it, and whether that one showed its window.
    Open { shown: bool },
}

/// The folder held for this app alone (`InstanceLock.take`), waited for up to `wait` while another app has it. That one is asked for its
/// window by `ask`; once it is shown the start waits no longer than [`ASK`].
///
/// # Errors
///
/// The folder cannot be locked at all.
pub fn take(root: &DataRoot, wait: Duration, ask: impl FnMut() -> bool) -> Result<Taken, Refusal> {
    let held = waited(|| root.hold(Duration::ZERO), wait, ask)?;
    Ok(held.map_or_else(|shown| Taken::Open { shown }, Taken::Held))
}

/// Whether the app that is open on `root`'s folder showed its window, asked before the library is waited for, which that app may have in
/// one long write (LATER 54); none where nobody answered, or whoever did has let the folder go since.
pub fn open_already(root: &DataRoot, version: &str, wait: Duration) -> bool {
    ask(root, version) && matches!(take(root, wait, || ask(root, version)), Ok(Taken::Open { shown: true }))
}

/// Whether another app has `root`'s folder. It is asked by one that has not taken it itself.
pub fn is_open(root: &DataRoot) -> bool {
    matches!(root.hold(Duration::ZERO), Ok(None))
}

/// What `hold` gives, tried for up to `wait`; else whether the app that has it showed its window.
fn waited<T, E>(
    mut hold: impl FnMut() -> Result<Option<T>, E>,
    wait: Duration,
    mut ask: impl FnMut() -> bool,
) -> Result<Result<T, bool>, E> {
    let mut next = Instant::now();
    let (mut until, mut shown) = (next + wait, false);
    loop {
        if let Some(held) = hold()? {
            return Ok(Ok(held));
        }
        if Instant::now() >= until {
            return Ok(Err(shown));
        }
        if !shown && Instant::now() >= next {
            shown = ask();
            next = Instant::now() + ASK;
            if shown {
                until = until.min(next);
            }
        }
        thread::sleep(STEP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read as _;
    use std::process::{Command, Stdio};
    use std::sync::{Arc, Mutex};

    type Heard = Arc<Mutex<Vec<&'static str>>>;

    fn folder() -> (tempfile::TempDir, DataRoot) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        (dir, root)
    }

    /// A window that comes up as `came` says, one answer after another and the last for good; and what it was asked.
    fn window(mut came: Vec<Came>) -> (Heard, impl Fn(Asks) -> bool + Send + 'static) {
        came.reverse();
        let (heard, came) = (Heard::default(), Mutex::new(came));
        let of = heard.clone();
        let send = move |asks| {
            let word = match &asks {
                Asks::Front(_) => "front",
                Asks::Again => "again",
                Asks::Flash => "flash",
            };
            of.lock().expect("the record").push(word);
            if let Asks::Front(to) = asks {
                let mut came = came.lock().expect("the window");
                let now = if came.len() > 1 { came.pop() } else { came.last().copied() };
                now.is_none_or(|now| to.send(now).is_ok())
            } else {
                true
            }
        };
        (heard, send)
    }

    #[test]
    fn a_second_start_has_the_window_brought_up_and_no_more() {
        let (_dir, root) = folder();
        assert!(!ask(&root, "1.2.3"), "nobody listens");
        let (heard, send) = window(vec![Came::Rising, Came::Rising, Came::Front]);
        let listens = Listens::begin(&root, "1.2.3", send).expect("an ear");
        assert!(ask(&root, "1.2.3"), "up from the taskbar first");
        assert_eq!(*heard.lock().expect("the record"), ["front", "front", "front"]);
        let end = Instant::now() + Duration::from_secs(20);
        while heard.lock().expect("the record").len() < 5 && Instant::now() < end {
            thread::sleep(STEP / 4);
        }
        assert_eq!(heard.lock().expect("the record")[3..], ["again", "flash"], "and looked at once more");
        // Another version is a build on its way in, and takes no such answer for its own.
        assert!(!ask(&root, "1.2.4"));
        let was = String::from_utf8(root.read(FILE).expect("said")).expect("words");
        let stopped = listens.stop();
        assert_eq!(root.read(FILE).expect("still there"), was.as_bytes(), "the disk is not touched yet");
        assert!(!ask(&root, "1.2.3"), "an app that is closing answers nobody");
        stopped.tidy();
        assert!(root.read(FILE).is_err(), "nothing says where to ask once it has closed");
        assert_eq!(heard.lock().expect("the record").len(), 5);
    }

    /// The folder another test holds from outside its own process.
    const HOLDS: &str = "NEUE_TEST_HOLDS";

    /// That process: it holds the folder until its input ends. Without one it does nothing.
    #[test]
    fn holds_the_folder_it_is_given() {
        let Some(folder) = std::env::var_os(HOLDS) else { return };
        let root = DataRoot::open_at(std::path::Path::new(&folder)).expect("the folder");
        let _hold = root.hold(Duration::from_secs(30)).expect("a lock").expect("free");
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
    }

    /// LATER 54: the running app is found by its ear and its lock alone, whatever has the library; and one that answered and is gone, as
    /// one does that an update replaces, is none.
    #[test]
    fn the_app_that_is_open_is_asked_before_the_library() {
        let (dir, root) = folder();
        let long = Duration::from_mins(1);
        assert!(!open_already(&root, "1.2.3", long) && !is_open(&root), "nobody runs");
        // The lock is a process's: another one has it.
        let mut other = Command::new(std::env::current_exe().expect("this program"));
        other.args(["--exact", "second::tests::holds_the_folder_it_is_given"]).env(HOLDS, dir.path().join("data"));
        let mut other = other.stdin(Stdio::piped()).stdout(Stdio::null()).spawn().expect("another process");
        let end = Instant::now() + long;
        while !is_open(&root) {
            assert!(Instant::now() < end, "it takes the folder");
            thread::sleep(STEP / 4);
        }
        assert!(!open_already(&root, "1.2.3", long), "one that does not answer is waited for as ever");
        let (heard, send) = window(vec![Came::Front]);
        let listens = Listens::begin(&root, "1.2.3", send).expect("an ear");
        assert!(open_already(&root, "1.2.3", long) && !open_already(&root, "1.2.4", long));
        assert!(heard.lock().expect("the record").contains(&"front"));
        drop(other.stdin.take());
        other.wait().expect("ended");
        assert!(!open_already(&root, "1.2.3", long) && !is_open(&root), "it has let the folder go");
        listens.stop().tidy();
    }

    #[test]
    fn whoever_does_not_know_the_word_is_told_nothing() {
        let (_dir, root) = folder();
        let (heard, send) = window(vec![Came::Front]);
        let listens = Listens::begin(&root, "1.2.3", send).expect("an ear");
        let was = String::from_utf8(root.read(FILE).expect("said")).expect("words");
        let word = was.lines().nth(1).expect("its word");
        assert!(word.len() >= 32, "{word}");
        for other in ["guessed", "", &word[1..]] {
            root.write(FILE, was.replace(word, other).as_bytes()).expect("written");
            assert!(!ask(&root, "1.2.3"), "{other:?}");
        }
        for torn in ["", "1", "x\ny\n1.2.3", "70000\ny\n1.2.3\n"] {
            root.write(FILE, torn.as_bytes()).expect("written");
            assert!(!ask(&root, "1.2.3"), "{torn:?}");
        }
        assert!(heard.lock().expect("the record").is_empty(), "and the window is asked nothing");
        root.write(FILE, was.as_bytes()).expect("written");
        assert!(ask(&root, "1.2.3"), "who comes after them is answered");
        listens.stop().tidy();
    }

    #[test]
    fn a_window_that_does_not_come_is_not_said_to_be_shown() {
        // Its thread is gone; it hears and never answers; it never comes up.
        assert!(!raised(&|_| false));
        for never in [None, Some(Came::Rising)] {
            let (kept, began) = (Mutex::new(Vec::new()), Instant::now());
            let send = |asks| {
                if let Asks::Front(to) = asks {
                    match never {
                        Some(came) => drop(to.send(came)),
                        None => kept.lock().expect("kept").push(to),
                    }
                }
                true
            };
            assert!(!raised(&send) && began.elapsed() < RAISE + FOCUS, "{never:?}");
        }
    }

    #[test]
    fn a_start_waits_for_a_folder_that_is_let_go_and_leaves_one_that_is_not() {
        let long = Duration::from_mins(1);
        let (mut looks, mut asks) = (0, 0);
        let mut later = || {
            looks += 1;
            Ok::<_, ()>((looks > 3).then_some("held"))
        };
        // It answered and ended all the same, as one does that an update replaces: the start goes on.
        assert_eq!(waited(&mut later, long, || true), Ok(Ok("held")));
        let began = Instant::now();
        let shown = waited(
            || Ok::<Option<()>, ()>(None),
            long,
            || {
                asks += 1;
                asks == 2
            },
        );
        assert_eq!((shown, asks), (Ok(Err(true)), 2), "asked again until it has");
        assert!(began.elapsed() < Duration::from_secs(10));
        assert_eq!(waited(|| Ok::<Option<()>, ()>(None), STEP, || false), Ok(Err(false)));
        assert_eq!(waited(|| Err::<Option<()>, _>("no lock"), long, || true), Err("no lock"));
    }

    /// B1181: on a drive that does not answer, the close stands at what it still has to keep, and says so.
    #[test]
    fn it_stops_listening_first_and_touches_the_disk_last() {
        let main = include_str!("main.rs");
        let ends = main.split("    fn exiting(").nth(1).expect("it ends");
        let steps = [
            "last_resort::begin();",
            "second::Listens::stop",
            "app.keeps_first();",
            "app.closing();",
            "stopped.tidy();",
            "crashes::closed(&last);",
        ];
        let at = steps.map(|step| ends.find(step).unwrap_or_else(|| panic!("{step}")));
        assert!(at.is_sorted(), "{at:?}");
    }
}
