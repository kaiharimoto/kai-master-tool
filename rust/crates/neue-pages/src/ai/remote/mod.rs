//! The phone's view of the desk (`remote/RemotePanel.kt`): the crews there, what waits for the person's word, and Heavy Swarm.
//! What the desk said last is held here, and what the person presses goes to the [`Line`] as the message core signs. The line
//! itself, the pairing and the phone's own unlock are not here yet: with none, a press says so and nothing is sent.

pub mod panel;
mod swarm;

use neue_core::ai::remote::remote_feed::RemoteFeed;
use neue_core::ai::remote::remote_mail::Reply;
use neue_core::ai::remote::remote_messages::RemoteMessage;

use crate::shell::{App, Held};

/// How a message reaches the desk: signed after the phone's own unlock where it grants something, `asked` the words shown there.
pub trait Line {
    /// `message` on its way.
    fn send(&mut self, message: RemoteMessage, asked: &str);
}

/// The desk, as this phone knows it (`PhoneRemote`).
#[derive(Default)]
pub struct Remote {
    /// The desk's latest word over the line.
    pub feed: Option<RemoteFeed>,
    /// Whether the line is open.
    pub connected: bool,
    /// What went wrong last, or what the desk said it did.
    pub note: Option<String>,
    /// Whether a message is on its way.
    pub busy: bool,
    /// The desk as the last sync brought it, for a phone with no line to it.
    pub synced: Option<RemoteFeed>,
    /// Why what sync brought is not shown.
    pub problem: Option<String>,
    /// What the desk did with this phone's letters, the latest last.
    pub replies: Vec<Reply>,
    /// The profile and the campaign chosen from the menus on screen, by the profile's name and the campaign's id.
    profile: Option<String>,
    campaign: Option<String>,
    /// The way there.
    pub line: Option<Box<dyn Line>>,
}

impl Held for Remote {
    fn make(_: &App) -> Self {
        Remote::default()
    }
}

impl Remote {
    /// What there is to show of the desk: the line's word, else what sync brought while there is no line.
    fn shown(&self) -> Option<&RemoteFeed> {
        self.feed.as_ref().or_else(|| self.by_sync())
    }

    fn by_sync(&self) -> Option<&RemoteFeed> {
        self.synced.as_ref().filter(|_| !self.connected)
    }
}

/// `message` sent, `asked` what the phone's unlock shows of it. One at a time.
fn send(app: &mut App, message: RemoteMessage, asked: &str) {
    let sent = app.with(|remote: &mut Remote, _| {
        if remote.busy {
            return true;
        }
        let Some(line) = &mut remote.line else { return false };
        line.send(message, asked);
        true
    });
    if !sent {
        app.missing("Reaching your desk from a phone");
    }
}
