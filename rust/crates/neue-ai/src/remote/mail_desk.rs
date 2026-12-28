//! `RemoteMailDesk.kt`: the desk's side of the remote through sync: after each sync, every paired phone's letters judged,
//! signed, in order and never twice, and each done by the desk's own means as a message at the door is; what became of it
//! written back for the phone, and the feed for a phone with no line to the desk. The numbers seen are written before
//! anything is done, so that a crash in the middle never does a letter twice. What a letter is owed is written before it too: an
//! answer that could not be written, or that a crash cut off, is said at the next sync. Kotlin says nothing then.

use std::sync::Arc;

use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_mail::{self, Letter, Reply};
use neue_core::ai::remote::remote_messages::RemoteMessage;
use neue_core::kotlinx::{self, Config, Map};
use neue_net::identity::{self, Signs};

use super::{Files, synced};

/// The answers this desk owes its phones, by phone: this desk's alone. One counts only where its letter's number was seen.
const OWED: &str = "remote/mail-owed.json";

/// What is owed for a letter from before it is done until it is known what came of it.
const UNKNOWN: &str =
    "Not known: the desk stopped before it could say what came of this. Look at your desk before you send it again.";

type Owed = Map<String, Vec<Reply>>;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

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
/// seen, and an answer that could not be written is owed. Every phone's letters are gone through all the same.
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
    let number = |of: &remote_mail::Seen, phone: &str| of.0.iter().find(|(p, _)| p == phone).map_or(0, |(_, n)| *n);
    // Written down before the numbers were: one whose letter was not seen after all is judged again, and owed nothing.
    let mut owed = read_owed(super::kept(files, OWED)?.as_deref());
    owed.0.retain_mut(|(phone, replies)| {
        replies.retain(|r| r.seq <= number(&seen, phone));
        !replies.is_empty() && devices.iter().any(|d| d.fingerprint == *phone)
    });
    let before = owed.clone();
    let (judged, next) = remote_mail::judge(&letters, &devices, &seen, &desk.profiles(), now, &check);
    for one in judged.iter().filter(|j| j.letter.seq <= number(&next, &j.letter.phone)) {
        owe(
            &mut owed,
            &one.letter.phone,
            Reply { seq: one.letter.seq, at: now, done: false, said: UNKNOWN.to_string() },
        );
    }
    let not = |why| format!("{why:?}");
    if owed != before {
        write_owed(files, &owed)?;
    }
    files.write(remote_mail::SEEN, Some(&remote_mail::write_seen(&next).map_err(not)?))?;
    let mut answered = false;
    let mut failed = None;
    for device in &devices {
        let phone = &device.fingerprint;
        let mine: Vec<_> = judged.iter().filter(|j| j.letter.phone == *phone).collect();
        let waiting = before.0.iter().find(|(p, _)| p == phone).map_or(&[][..], |(_, replies)| replies);
        if mine.is_empty() && waiting.is_empty() {
            continue;
        }
        let path = remote_mail::replies(phone);
        // Only what this desk sealed is believed to be its own.
        let sealed = synced(files, &path).unwrap_or_default();
        let sealed = identity::open_seal(sealed.as_deref(), &path, &own);
        let mut replies = remote_mail::read_replies(sealed.as_deref());
        let had = replies.len();
        // One that was written after all, and was owed since only that was not known.
        let late: Vec<Reply> =
            waiting.iter().filter(|r| !replies.iter().any(|was| was.seq == r.seq)).cloned().collect();
        replies.extend(late);
        for one in mine {
            // A letter seen again at a later sync is answered once.
            if replies.iter().any(|r| r.seq == one.letter.seq) {
                continue;
            }
            // One unpaired while the desk went through the letters: asked again before each, as the line asks before each
            // message.
            let paired = remote_devices::read(files.read(remote_devices::PATH).as_deref())
                .iter()
                .any(|d| d.fingerprint == *phone && d.approval_key == device.approval_key);
            let (done, said) = match &one.came {
                Ok(_) if !paired => (false, "Refused: this phone is not paired with the desk".to_string()),
                Err(why) => (false, format!("Refused: {why}")),
                Ok(message) => match desk.apply(device, message) {
                    Ok(said) => (!said.starts_with("Not done"), said),
                    Err(why) => (false, format!("Not done: {why}")),
                },
            };
            replies.push(Reply { seq: one.letter.seq, at: now, done, said });
        }
        let mut written = Ok(());
        if replies.len() > had {
            written = remote_mail::write_replies(&replies)
                .map_err(not)
                .and_then(|words| identity::seal(&*who, &path, &words))
                .and_then(|sealed| files.write(&path, Some(&sealed)));
        }
        match written {
            Ok(()) => {
                answered |= replies.len() > had;
                owed.0.retain(|(p, _)| p != phone);
            }
            Err(why) => {
                for reply in replies.split_off(had) {
                    // A letter refused before its number was spent is judged again.
                    if reply.seq <= number(&next, phone) {
                        owe(&mut owed, phone, reply);
                    }
                }
                failed = failed.or(Some(why));
            }
        }
    }
    // Where this is not written, what stands there says less, and is as true.
    let kept = if owed != before || !judged.is_empty() { write_owed(files, &owed) } else { Ok(()) };
    // What every phone is shown waits for no one phone's answers. How far the work has come goes with the next sync, and calls none.
    let shown = show(files, desk, &*who, now, false);
    failed.map_or(Ok(()), Err).and(kept).and(shown)?;
    Ok(answered)
}

/// `showPhones(now, whole)`: what every phone is shown written, only where it says something else than what stands there sealed (B1190).
/// Unless `whole`, how far the work has come is nothing else ([`remote_mail::feed_rests`]).
///
/// # Errors
///
/// The desk could not sign with its identity, or could not write. The others are written all the same.
pub fn show(files: &dyn Files, desk: &mut dyn Desk, who: &dyn Signs, now: i64, whole: bool) -> Result<(), String> {
    let own = identity::fingerprint(who.certificate());
    let mut shown = Ok(());
    for (path, words) in desk.shown() {
        let there = synced(files, &path).unwrap_or_default();
        let there = identity::open_seal(there.as_deref(), &path, &own);
        let stands = if path == remote_mail::FEED {
            let stands = if whole { remote_mail::feed_stands } else { remote_mail::feed_rests };
            stands(there.as_deref(), &words, now)
        } else {
            there.as_deref() == Some(&*words)
        };
        if stands {
            continue;
        }
        let one = identity::seal(who, &path, &words).and_then(|sealed| files.write(&path, Some(&sealed)));
        shown = shown.and(one);
    }
    shown
}

/// `reply` owed to `phone`, in the place of what was owed for that letter.
fn owe(owed: &mut Owed, phone: &str, reply: Reply) {
    let at = owed.0.iter().position(|(p, _)| p == phone).unwrap_or_else(|| {
        owed.0.push((phone.to_string(), Vec::new()));
        owed.0.len() - 1
    });
    let replies = &mut owed.0[at].1;
    match replies.iter_mut().find(|r| r.seq == reply.seq) {
        Some(was) => *was = reply,
        None => replies.push(reply),
    }
}

fn read_owed(text: Option<&str>) -> Owed {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

fn write_owed(files: &dyn Files, owed: &Owed) -> Result<(), String> {
    if owed.0.is_empty() {
        return if files.size(OWED).is_some() { files.write(OWED, None) } else { Ok(()) };
    }
    files.write(OWED, Some(&kotlinx::encode(owed, &JSON).map_err(|why| why.what)?))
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
