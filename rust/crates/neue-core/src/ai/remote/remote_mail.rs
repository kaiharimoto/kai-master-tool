//! `core/ai/remote/RemoteMail.kt`: the remote with no line to the desk: a phone's messages as signed letters in Ai's synced
//! folder, applied under the door's own rules. A number a phone only rises, and only a letter whose signature checks moves
//! it, so one seen again is refused and a forged one blocks nothing.
//!
//! Parity lane: `remote-mail`.

use super::remote_approval::{SKEW_MS, SignatureCheck};
use super::remote_devices::RemoteDevice;
use super::remote_feed;
use super::remote_messages::{self, RemoteMessage};
use crate::ai::distinct;
use crate::ai::swarm::campaign;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::ydk::deck_exports::unbase64;

/// `RemoteMail.FEED`: the desk's feed for its phones, under Ai's folder.
pub const FEED: &str = "mail/desk/feed.json";
/// `RemoteMail.SEEN`: the last letter applied from each phone, this desk's alone.
pub const SEEN: &str = "remote/mail-seen.json";
/// `RemoteMail.SEQ`: the last number this phone gave a letter.
pub const SEQ: &str = "remote/mail-seq.txt";
/// `RemoteMail.MAX_AGE_MS`.
pub const MAX_AGE_MS: i64 = 3 * 24 * 3_600_000;
/// How long a swarm's Start is good for after it was signed (LATER 42): one that comes later may be one the person has forgotten. The other
/// messages are each held to what stands on the desk by then.
const START_MS: i64 = 24 * 3_600_000;
/// `RemoteMail.MOST`: letters read a phone, and replies kept.
pub const MOST: usize = 30;
/// `RemoteMail.LETTER_BYTES`: the largest letter file read at all.
pub const LETTER_BYTES: usize = remote_messages::MOST * 2 * 4;

/// `RemoteMail.HOUR_MS`: how old the hour in a feed that stands may be while a campaign runs. A phone believes one that runs for half
/// an hour from it, and leaves its deck's guide alone meanwhile. No phone reads the hour otherwise.
pub const HOUR_MS: i64 = 15 * 60_000;

/// `RemoteMail.feedStands(stands, next, now)`: whether the feed that stands sealed in sync says what `next` does, its hour aside, so
/// that nothing is to be written. Sealed anew at every sync, though nothing in it changed, it was something to send each time, and two
/// open devices woke each other without end (B1190).
#[must_use]
pub fn feed_stands(stands: Option<&str>, next: &str, now: i64) -> bool {
    let Some(mut feed) = remote_feed::decode(next) else { return false };
    let Some(was) = stands.and_then(remote_feed::decode) else { return false };
    let at = was.swarm.map_or(0, |swarm| swarm.at);
    let mut runs = false;
    if let Some(swarm) = &mut feed.swarm {
        swarm.at = at;
        runs = swarm.campaigns.iter().any(|card| card.state == campaign::RUNNING);
    }
    remote_feed::encode(&feed).ok().as_deref() == stands && (!runs || (0..HOUR_MS).contains(&now.wrapping_sub(at)))
}

/// `RemoteMail.feedRests(stands, next, now)`: [`feed_stands`] with how far the work has come aside: what a crew's tasks say as they go,
/// and a campaign's lanes and spend. A crew that works all night with no phone looking is no news every twenty seconds; its end, a
/// question or a change that waits is.
#[must_use]
pub fn feed_rests(stands: Option<&str>, next: &str, now: i64) -> bool {
    feed_stands(stands.map(aside).as_deref(), &aside(next), now)
}

fn aside(text: &str) -> String {
    let Some(mut feed) = remote_feed::decode(text) else { return text.to_string() };
    for task in feed.crews.iter_mut().flat_map(|crew| &mut crew.tasks) {
        task.progress.clear();
    }
    for card in feed.swarm.iter_mut().flat_map(|swarm| &mut swarm.campaigns) {
        (card.running, card.queued) = (0, 0);
        card.spend.clear();
        card.providers.clear();
    }
    remote_feed::encode(&feed).unwrap_or_else(|_| text.to_string())
}

/// `RemoteMail.folder(phone)`: the first sixteen hex of its fingerprint, safe as a path.
#[must_use]
pub fn folder(phone: &str) -> String {
    let hex = kotlin::lowercase(phone);
    let hex: String = hex.chars().filter(|c| matches!(c, '0'..='9' | 'a'..='f')).take(16).collect();
    if hex.is_empty() { "unknown".to_string() } else { hex }
}

/// `RemoteMail.path(phone, seq)`.
#[must_use]
pub fn path(phone: &str, seq: i64) -> String {
    format!("mail/{}/{seq}.json", folder(phone))
}

/// `RemoteMail.replies(phone)`: what the desk did with its letters.
#[must_use]
pub fn replies(phone: &str) -> String {
    format!("mail/desk/replies-{}.json", folder(phone))
}

kotlinx_class! {
    /// `RemoteMail.Sealed`: what the desk writes to sync, signed with its own key: a phone shows nothing that is not.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Sealed {
        /// The shape's version.
        "v" => pub v: i32 = 1,
        /// The feed, or a phone's replies.
        "payload" => pub payload: String,
        /// The desk's certificate, checked against the phone's pin.
        "cert" => pub cert: String,
        /// The signature over [`sealed_bytes`].
        "sig" => pub sig: String,
    }
}

kotlinx_class! {
    /// `RemoteMail.Letter`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Letter {
        /// The shape's version.
        "v" => pub v: i32 = 1,
        /// The phone's certificate's fingerprint.
        "phone" => pub phone: String,
        /// Its number.
        "seq" => pub seq: i64,
        /// When.
        "at" => pub at: i64,
        /// The message.
        "message" => pub message: String,
        /// The approval key's signature over [`signed`], base64.
        "signature" => pub signature: String,
    }
}

kotlinx_class! {
    /// `RemoteMail.Reply`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Reply {
        /// The letter's number.
        "seq" => pub seq: i64,
        /// When.
        "at" => pub at: i64,
        /// Whether it was done.
        "done" => pub done: bool,
        /// In words.
        "said" => pub said: String,
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `RemoteMail.sealedBytes(path, payload)`: its place too, so a phone's replies moved to another's file do not check.
#[must_use]
pub fn sealed_bytes(path: &str, payload: &str) -> Vec<u8> {
    format!("neue-remote-mail/v1\n{path}\n{payload}").into_bytes()
}

/// `RemoteMail.writeSealed(s)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write_sealed(s: &Sealed) -> Result<String, Failure> {
    kotlinx::encode(s, &JSON)
}

/// `RemoteMail.readSealed(text)`.
#[must_use]
pub fn read_sealed(text: Option<&str>) -> Option<Sealed> {
    let s: Sealed = kotlinx::decode(text?, &JSON).ok()?;
    (!s.payload.is_empty() && !kotlin::is_blank(&s.cert) && !kotlin::is_blank(&s.sig)).then_some(s)
}

/// `RemoteMail.signed(phone, seq, at, message)`: what the approval key signs for a letter, a Stop's too.
#[must_use]
pub fn signed(phone: &str, seq: i64, at: i64, message: &str) -> Vec<u8> {
    format!("neue-remote-mail/1\n{phone}\n{seq}\n{at}\n{message}").into_bytes()
}

/// `RemoteMail.write(l)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(l: &Letter) -> Result<String, Failure> {
    kotlinx::encode(l, &JSON)
}

/// `RemoteMail.toRead(names, after)`: which of a folder's files are read: its letters past the last applied, the lowest
/// [`MOST`], each only as a phone names it.
#[must_use]
pub fn to_read(names: &[String], after: i64) -> Vec<&str> {
    let numbered = names.iter().filter_map(|n| {
        let seq = n.strip_suffix(".json").and_then(kotlin::to_long_or_null)?;
        (seq > after.max(0) && *n == format!("{seq}.json")).then_some((seq, n.as_str()))
    });
    let mut out: Vec<(i64, &str)> = numbered.collect();
    out.sort_by_key(|(seq, _)| *seq);
    out.into_iter().take(MOST).map(|(_, n)| n).collect()
}

/// `RemoteMail.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Letter> {
    let text = text.filter(|t| kotlin::length(t) <= remote_messages::MOST * 2)?;
    kotlinx::decode(text, &JSON).ok()
}

/// `RemoteMail.writeReplies(r)`: the last [`MOST`].
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write_replies(r: &[Reply]) -> Result<String, Failure> {
    kotlinx::encode(&r[r.len().saturating_sub(MOST)..].to_vec(), &JSON)
}

/// `RemoteMail.readReplies(text)`.
#[must_use]
pub fn read_replies(text: Option<&str>) -> Vec<Reply> {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// The last number applied from each phone.
pub type Seen = Map<String, i64>;

/// `RemoteMail.writeSeen(seen)`.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write_seen(seen: &Seen) -> Result<String, Failure> {
    kotlinx::encode(seen, &JSON)
}

/// `RemoteMail.readSeen(text)`.
#[must_use]
pub fn read_seen(text: Option<&str>) -> Seen {
    text.and_then(|t| kotlinx::decode(t, &JSON).ok()).unwrap_or_default()
}

/// `RemoteMail.Judged`: a letter's message when the desk applies it, else why not.
#[derive(Debug, Clone, PartialEq)]
pub struct Judged<'a> {
    /// The letter.
    pub letter: &'a Letter,
    /// Its message, or why it is refused.
    pub came: Result<RemoteMessage, String>,
}

/// `RemoteMail.judge(letters, devices, seen, profiles, now, check)`: each phone's letters in the order of their numbers, and
/// the numbers seen after them.
#[must_use]
pub fn judge<'a>(
    letters: &'a [Letter],
    devices: &[RemoteDevice],
    seen: &Seen,
    profiles: &[String],
    now: i64,
    check: SignatureCheck<'_>,
) -> (Vec<Judged<'a>>, Seen) {
    let mut next = Map(seen.0.clone());
    let mut out = Vec::new();
    for phone in distinct(letters.iter().map(|l| l.phone.as_str())) {
        let device = devices.iter().find(|d| d.fingerprint == phone);
        let mut mine: Vec<&Letter> = letters.iter().filter(|l| l.phone == phone).collect();
        mine.sort_by_key(|l| l.seq);
        for letter in mine.into_iter().take(MOST) {
            let last = next.0.iter().find(|(p, _)| p == phone).map_or(0, |(_, n)| *n);
            let came = signed_message(letter, device, last, now, check).and_then(|m| {
                // Signed by the phone: its number is spent whatever becomes of the message.
                match next.0.iter_mut().find(|(p, _)| p == phone) {
                    Some((_, n)) => *n = letter.seq,
                    None => next.0.push((phone.to_string(), letter.seq)),
                }
                if matches!(m, RemoteMessage::Start(_)) && now.wrapping_sub(letter.at) > START_MS {
                    return Err(
                        "this Start was signed more than a day ago. Send it again if you still want it".to_string()
                    );
                }
                remote_messages::shape(&m, profiles).map_or(Ok(m), Err)
            });
            out.push(Judged { letter, came });
        }
    }
    (out, next)
}

/// A letter's message, when it is new, in time and signed by its phone.
fn signed_message(
    l: &Letter,
    device: Option<&RemoteDevice>,
    last: i64,
    now: i64,
    check: SignatureCheck<'_>,
) -> Result<RemoteMessage, String> {
    let no = |why: &str| Err(why.to_string());
    let Some(device) = device else { return no("this phone is not paired with the desk") };
    if l.v != 1 {
        return no("a letter of a kind this desk does not read");
    }
    if l.seq <= last {
        return no("already applied, or older than one that was");
    }
    if now.wrapping_sub(l.at) > MAX_AGE_MS {
        return no("more than three days old");
    }
    if l.at.wrapping_sub(now) > SKEW_MS {
        return no("dated ahead of the desk's clock");
    }
    let Some(message) = remote_messages::decode(&l.message) else { return no("its message cannot be read") };
    let checked = match (unbase64(&l.signature), unbase64(&device.approval_key)) {
        (Some(signature), Some(key)) => check(&key, &signed(&l.phone, l.seq, l.at, &l.message), &signature),
        _ => false,
    };
    if checked { Ok(message) } else { no("its signature is not this phone's") }
}
