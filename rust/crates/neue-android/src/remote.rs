//! This phone as a remote of the person's desk (`PhoneRemote` as `NeueRoot` makes it), handed to the window's settings: its
//! desk and its keys, the scan of a desk's code asked for, and what the scan came to. Nothing calls out until a code was read.
//! No notice is shown yet, nor is the phone held awake, so a line followed with the page closed goes with the app.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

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

/// What the remote asks of the phone it runs on.
struct Here {
    waker: Waker,
    log: fn(&str),
}

impl phone_remote::Phone for Here {
    fn notice(&self, _: &Notice) {
        (self.log)("remote: a notice, which this version does not show");
    }

    fn keep_awake(&self, _: Option<(&str, &str)>) {}

    fn changed(&self) {
        self.waker.wake();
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

    fn send_by_sync(&self, message: &RemoteMessage, now: i64, asked: &str) {
        self.remote.send_by_sync(message, now, asked);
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

/// `app`'s remote from now on: this phone, whose files are `root`'s and whose keys are `keys`; `log` is the device's.
pub fn joined(app: &mut App, root: DataRoot, keys: Box<dyn Keys>, log: fn(&str)) {
    let name = Arc::<Mutex<String>>::default();
    let said = Arc::clone(&name);
    let here = Here { waker: app.waker.clone(), log };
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

    #[test]
    fn a_scan_asked_for_is_begun_once() {
        let folder = DataRoot::scratch().expect("a folder");
        let remote = PhoneRemote::new(
            Box::new(NoKeys),
            Box::new(AiFiles::new(folder.root().clone())),
            Box::new(Here { waker: Waker::default(), log: |_| {} }),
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
