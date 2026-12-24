//! `RemoteMailDesk.kt`: the desk's side of the remote through sync: after each sync, every paired phone's letters judged,
//! signed, in order and never twice, and each done by the desk's own means as a message at the door is; what became of it
//! written back for the phone, and the feed for a phone with no line to the desk. The numbers seen are written before
//! anything is done, so that a crash in the middle never does a letter twice.

use std::sync::Arc;

use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_mail::{self, Letter, Reply};
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_net::identity::{self, Signs};

use super::{Files, synced};

/// The desk, as its mail needs it.
pub trait Desk {
    /// The profiles a phone may start by name.
    fn profiles(&self) -> Vec<String>;

    /// `RemoteDesk.apply(device, message)`: a message already judged, done: what was done, in words.
    ///
    /// # Errors
    ///
    /// Why it was not.
    fn apply(&mut self, device: &RemoteDevice, message: &RemoteMessage) -> Result<String, String>;

    /// What a phone is shown, each with its path: the feed, and Heavy Swarm's pages. None while Ai is off.
    fn shown(&mut self) -> Vec<(String, String)>;
}

/// `remoteMailDesk(now)`: whether anything was answered, for which the desk syncs again. `who` is the desk's own identity,
/// the one its phones pinned: it is asked for only when a phone is paired.
///
/// # Errors
///
/// The desk has no identity or could not sign with it, or could not write: nothing is done that was not first written down as
/// seen.
pub fn take(
    files: &dyn Files,
    desk: &mut dyn Desk,
    who: impl FnOnce() -> Result<Arc<dyn Signs>, String>,
    now: i64,
) -> Result<bool, String> {
    let devices = remote_devices::read(files.read(remote_devices::PATH).as_deref());
    if devices.is_empty() {
        return Ok(false);
    }
    let who = who()?;
    let own = identity::fingerprint(who.certificate());
    let seen = remote_mail::read_seen(super::kept(files, remote_mail::SEEN)?.as_deref());
    let letters: Vec<Letter> = devices.iter().flat_map(|d| letters(files, d, &seen)).collect();
    let check = |key: &[u8], data: &[u8], signature: &[u8]| identity::signed_by(key, data, signature);
    let (judged, next) = remote_mail::judge(&letters, &devices, &seen, &desk.profiles(), now, &check);
    let not = |why| format!("{why:?}");
    files.write(remote_mail::SEEN, Some(&remote_mail::write_seen(&next).map_err(not)?))?;
    let mut answered = false;
    for device in &devices {
        let mine: Vec<_> = judged.iter().filter(|j| j.letter.phone == device.fingerprint).collect();
        if mine.is_empty() {
            continue;
        }
        let path = remote_mail::replies(&device.fingerprint);
        // Only what this desk sealed is believed to be its own.
        let before = synced(files, &path).unwrap_or_default();
        let before = identity::open_seal(before.as_deref(), &path, &own);
        let mut replies = remote_mail::read_replies(before.as_deref());
        let had = replies.len();
        for one in mine {
            // A letter seen again at a later sync is answered once.
            if replies[..had].iter().any(|r| r.seq == one.letter.seq) {
                continue;
            }
            let (done, said) = match &one.came {
                Err(why) => (false, format!("Refused: {why}")),
                Ok(message) => match desk.apply(device, message) {
                    Ok(said) => (!said.starts_with("Not done"), said),
                    Err(why) => (false, format!("Not done: {why}")),
                },
            };
            replies.push(Reply { seq: one.letter.seq, at: now, done, said });
        }
        if replies.len() > had {
            let words = remote_mail::write_replies(&replies).map_err(not)?;
            files.write(&path, Some(&identity::seal(&*who, &path, &words)?))?;
            answered = true;
        }
    }
    for (path, words) in desk.shown() {
        files.write(&path, Some(&identity::seal(&*who, &path, &words)?))?;
    }
    Ok(answered)
}

/// A phone's next letters by their number, each looked at for its size before it is read, and only those that speak for the
/// phone whose folder they are in.
fn letters(files: &dyn Files, device: &RemoteDevice, seen: &remote_mail::Seen) -> Vec<Letter> {
    let folder = format!("mail/{}", remote_mail::folder(&device.fingerprint));
    let last = seen.0.iter().find(|(phone, _)| *phone == device.fingerprint).map_or(0, |(_, n)| *n);
    let names = files.list(&folder);
    let read = |name: &str| {
        let path = format!("{folder}/{name}");
        let long = files.size(&path)?;
        if long > remote_mail::LETTER_BYTES as u64 {
            return None;
        }
        remote_mail::read(files.read(&path).as_deref()).filter(|l| l.phone == device.fingerprint)
    };
    remote_mail::to_read(&names, last).into_iter().filter_map(read).collect()
}
