//! This phone as a remote of the person's desk (`PhoneRemote` as `NeueRoot` makes it), handed to the window's settings: its
//! desk and its keys, the scan of a desk's code asked for, and what the scan came to. Nothing calls out until a code was read.
//! With its page closed the desk is followed while something goes there, and the phone says when it asks or a run ends.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::phone_remote::{self, Keys, PhoneRemote};
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::ai::remote::remote_notices::Notice;
use neue_pages::remote::{self, Letters, Live, Phone};
use neue_pages::shell::{App, Waker};
use neue_profile::DataRoot;

/// The words Kotlin says of a scan with nothing in it (`QrScan.NotFound`).
pub const NOT_FOUND: &str = "No code was found.";
/// And of one with no camera to scan with (`QrScan.NoCamera`).
pub const NO_CAMERA: &str = "No camera here.";

/// How a scan ended that read no code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// The scanner or the picker was put away.
    PutAway,
    /// There was no code in the picture, or no picture to look in.
    NotFound,
    /// No camera could be opened.
    NoCamera,
}

/// A scan asked for and not begun yet: with the camera, or from a picture.
static ASKED: Mutex<Option<bool>> = Mutex::new(None);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The scan asked for since this was last looked at: whether with the camera.
pub fn asked() -> Option<bool> {
    lock(&ASKED).take()
}

/// How often a desk still followed is said to be, well within the half hour its wake lock lasts.
const AGAIN: Duration = Duration::from_mins(5);

/// How the phone follows a desk out of sight.
#[derive(Debug, Clone, Copy)]
pub struct Follows {
    /// The app kept alive while a desk is followed, said by a title and a line; or no longer.
    pub follow: fn(Option<(&str, &str)>),
    /// A notification by its key, its title and its line.
    pub notice: fn(&str, &str, &str),
}

/// Whether the app is kept alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Awake {
    /// Nothing was asked yet, and whoever was here before may have left it held.
    #[default]
    Unasked,
    /// It is not.
    No,
    /// It is, asked for last at this time.
    Since(Instant),
}

/// What the remote asks of the phone it runs on.
struct Here {
    waker: Waker,
    follows: Follows,
    /// What was last asked: letting go is asked at every turn, and done once.
    held: Mutex<Awake>,
    /// How often it is asked for again while it lasts.
    again: Duration,
}

impl phone_remote::Phone for Here {
    /// Only what kind of word it is: a question's title and a run's report name decks and cards, and a lock screen shows a
    /// notification to whoever looks. They are read in the app.
    fn notice(&self, notice: &Notice) {
        let title = if notice.key.starts_with("run:") { "A run finished" } else { "Your desk asks" };
        (self.follows.notice)(&notice.key, title, "Open Your desk in Neue to read it.");
    }

    fn keep_awake(&self, following: Option<(&str, &str)>) {
        // Asked for again while it lasts: its wake lock runs out, and the system may have stopped the service.
        let mut held = lock(&self.held);
        let due = match (following, *held) {
            (Some(_), Awake::Since(last)) => last.elapsed() >= self.again,
            (Some(_), _) => true,
            (None, last) => last != Awake::No,
        };
        if due {
            *held = if following.is_some() { Awake::Since(Instant::now()) } else { Awake::No };
            (self.follows.follow)(following);
        }
    }

    fn changed(&self) {
        self.waker.wake();
    }
}

/// The app's window went, and the line with it: nothing is followed any more.
impl Drop for Here {
    fn drop(&mut self) {
        phone_remote::Phone::keep_awake(self, None);
    }
}

struct Pocket {
    remote: PhoneRemote,
    /// What Ai is called here, for the prompt the owner reads.
    name: Arc<Mutex<String>>,
}

impl Phone for Pocket {
    fn called(&self, ai: &str) {
        *lock(&self.name) = ai.to_string();
    }

    fn desk(&self) -> Option<(String, i64)> {
        self.remote.seen().desk.map(|desk| (desk.address, desk.paired_at))
    }

    fn refusal(&self) -> Option<String> {
        self.remote.refusal().map(str::to_string)
    }

    fn scan(&self, camera: bool) {
        *lock(&ASKED) = Some(camera);
    }

    fn pair(&self, code: &str, name: &str, now: i64) -> Result<(), String> {
        self.remote.pair(code, name, now)
    }

    fn unpair(&self) {
        self.remote.unpair();
    }

    fn live(&self) -> Live {
        let seen = self.remote.seen();
        Live { connected: seen.connected, busy: seen.busy, note: seen.note, feed: seen.feed }
    }

    fn watched(&self) {
        self.remote.watched();
    }

    fn closed(&self) {
        self.remote.closed();
    }

    fn connect(&self) {
        // Why not is the note.
        let _ = self.remote.connect();
    }

    fn send(&self, message: &RemoteMessage, now: i64, asked: &str) {
        self.remote.send(message, now, asked);
    }

    fn send_by_sync(&self, message: &RemoteMessage, now: i64, asked: &str) -> bool {
        self.remote.send_by_sync(message, now, asked)
    }

    fn letters(&self) -> Letters {
        let (feed, problem) = match self.remote.synced() {
            Ok(feed) => (feed, None),
            Err(why) => (None, Some(why.to_string())),
        };
        let said = self.remote.synced_replies().into_iter().map(|r| (r.seq, r.said)).collect();
        Letters { feed, problem, said }
    }
}

/// `app`'s remote from now on: this phone, whose files are `root`'s and whose keys are `keys`; `follows` is how it
/// follows its desk out of sight.
pub fn joined(app: &mut App, root: DataRoot, keys: Box<dyn Keys>, follows: Follows) {
    let name = Arc::<Mutex<String>>::default();
    let said = Arc::clone(&name);
    let here = Here { waker: app.waker.clone(), follows, held: Mutex::default(), again: AGAIN };
    let remote =
        PhoneRemote::new(keys, Box::new(AiFiles::new(root)), Box::new(here), Box::new(move || lock(&said).clone()));
    remote::phone_by(app, Arc::new(Pocket { remote, name }));
}

/// The scan ended with no code read: said under the remote's row, but for one put away.
pub fn ended(app: &mut App, how: Ended) {
    match how {
        Ended::PutAway => {}
        Ended::NotFound => remote::said(app, NOT_FOUND),
        Ended::NoCamera => remote::said(app, NO_CAMERA),
    }
}

#[cfg(test)]
mod tests {
    use neue_core::ai::remote::approval_key_plan::ApprovalKeyPlan;
    use neue_net::identity::Signs;

    use super::*;

    /// A phone whose keys are never made.
    struct NoKeys;

    impl Keys for NoKeys {
        fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>) {
            (ApprovalKeyPlan::Refuse, Some("Set a made-up lock first."))
        }

        fn make(&self) -> Result<(), String> {
            Err("none".into())
        }

        fn approval_public(&self) -> Option<Vec<u8>> {
            None
        }

        fn tls(&self) -> Option<Arc<dyn Signs>> {
            None
        }

        fn sign(&self, _: &str, _: &[u8]) -> Result<Vec<u8>, String> {
            Err("no".into())
        }

        fn forget(&self) {}
    }

    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());

    const SAYS: Follows = Follows {
        follow: |following| lock(&SAID).push(format!("{following:?}")),
        notice: |key, title, line| lock(&SAID).push(format!("{key}: {title}. {line}")),
    };

    /// Says nothing, for a test that listens to nothing: the other's list is its own.
    const SILENT: Follows = Follows { follow: |_| {}, notice: |_, _, _| {} };

    fn here(follows: Follows, again: Duration) -> Here {
        Here { waker: Waker::default(), follows, held: Mutex::default(), again }
    }

    #[test]
    fn a_desk_is_followed_once_and_a_notice_names_nothing() {
        let here = here(SAYS, AGAIN);
        let phone: &dyn phone_remote::Phone = &here;
        phone.keep_awake(None);
        for _ in 0..2 {
            phone.keep_awake(Some(("Following", "a line")));
        }
        phone.keep_awake(None);
        phone.keep_awake(None);
        for key in ["q:1", "run:s1"] {
            let (title, line) = ("A made-up secret".to_string(), "of a made-up deck".to_string());
            phone.notice(&Notice { key: key.into(), title, line });
        }
        let open = "Open Your desk in Neue to read it.";
        assert_eq!(
            *lock(&SAID),
            [
                "None".to_string(),
                r#"Some(("Following", "a line"))"#.to_string(),
                "None".into(),
                format!("q:1: Your desk asks. {open}"),
                format!("run:s1: A run finished. {open}"),
            ]
        );
        // A run that lasts is asked for again, before its wake lock has run out.
        lock(&SAID).clear();
        assert!(AGAIN < Duration::from_mins(30));
        let here = self::here(SAYS, Duration::ZERO);
        for _ in 0..3 {
            phone_remote::Phone::keep_awake(&here, Some(("Following", "a line")));
        }
        assert_eq!(lock(&SAID).len(), 3);
        // The window gone, nothing is followed.
        drop(here);
        assert_eq!(lock(&SAID).last().map(String::as_str), Some("None"));
    }

    #[test]
    fn a_scan_asked_for_is_begun_once() {
        let folder = DataRoot::scratch().expect("a folder");
        let remote = PhoneRemote::new(
            Box::new(NoKeys),
            Box::new(AiFiles::new(folder.root().clone())),
            Box::new(here(SILENT, AGAIN)),
            Box::new(String::new),
        );
        let pocket = Pocket { remote, name: Arc::default() };
        assert_eq!(asked(), None);
        pocket.scan(true);
        assert_eq!((asked(), asked()), (Some(true), None));
        pocket.scan(false);
        assert_eq!(asked(), Some(false));
        assert_eq!((pocket.desk(), pocket.refusal().as_deref()), (None, Some("Set a made-up lock first.")));
        assert!(pocket.pair("NMTR1:made up", "A phone", 1).is_err());
        assert!(folder.root().read("ai/remote/desk.json").is_err(), "a phone that is not paired keeps no desk");
        pocket.called("Made up");
        assert_eq!(*lock(&pocket.name), "Made up");
    }
}
