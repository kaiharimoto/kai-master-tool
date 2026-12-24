//! A desk far from this phone, on which a Heavy Swarm campaign studies a deck: what its feed says of it, shown by the line to it or
//! brought by sync.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::remote::remote_feed::RemoteFeed;
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::kotlinx;
use neue_pages::library::now;
use neue_pages::remote::{self, Letters, Live, Phone};
use neue_pages::shell::App;

/// This phone's side of it.
#[derive(Default)]
pub struct FarDesk {
    live: Mutex<Option<RemoteFeed>>,
    brought: Mutex<Option<RemoteFeed>>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the desk says of one campaign on `deck`, `state`, written `ago` milliseconds since.
pub fn says(deck: &str, state: &str, ago: i64) -> RemoteFeed {
    let at = now() - ago;
    let text = format!(
        r#"{{"swarm":{{"at":{at},"campaigns":[{{"id":"c1","name":"Lamps","deck":"{deck}","state":"{state}"}}]}}}}"#
    );
    kotlinx::constant::<RemoteFeed>(&text)
}

impl FarDesk {
    /// `app` is paired with one, that is silent until it is told what to say.
    pub fn of(app: &mut App) -> Arc<Self> {
        let desk = Arc::new(Self::default());
        remote::phone_by(app, desk.clone());
        desk
    }

    /// What it shows by the line to it; none with no line.
    pub fn shows(&self, feed: Option<RemoteFeed>) {
        *held(&self.live) = feed;
    }

    /// What the next sync brings of it.
    pub fn writes(&self, feed: Option<RemoteFeed>) {
        *held(&self.brought) = feed;
    }
}

impl Phone for FarDesk {
    fn called(&self, _: &str) {}

    fn desk(&self) -> Option<(String, i64)> {
        None
    }

    fn refusal(&self) -> Option<String> {
        None
    }

    fn scan(&self, _: bool) {}

    fn pair(&self, _: &str, _: &str, _: i64) -> Result<(), String> {
        Err("paired already".into())
    }

    fn unpair(&self) {}

    fn live(&self) -> Live {
        Live { feed: held(&self.live).clone(), ..Live::default() }
    }

    fn watched(&self) {}

    fn closed(&self) {}

    fn connect(&self) {}

    fn send(&self, _: &RemoteMessage, _: i64, _: &str) {}

    fn send_by_sync(&self, _: &RemoteMessage, _: i64, _: &str) -> bool {
        false
    }

    fn letters(&self) -> Letters {
        Letters { feed: held(&self.brought).clone(), ..Letters::default() }
    }
}
