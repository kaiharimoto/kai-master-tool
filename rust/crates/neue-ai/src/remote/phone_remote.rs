//! `PhoneRemote.kt`: the phone's side of the remote: the desk it is paired with, kept on this phone (an address, a port and
//! the desk's fingerprint, never the pairing secret), the line while the remote is open, and what the desk shows as it
//! comes. What grants something is signed only after the phone's owner said yes to the message's own words; a Stop, a no or
//! an assume grants nothing and goes as it is.
//!
//! What is asked of it here waits for the network and for the owner: it is asked off the frame's thread. What the page reads
//! ([`PhoneRemote::seen`]) waits for nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use neue_core::ai::remote::approval_key_plan::{self, ApprovalKeyPlan};
use neue_core::ai::remote::remote_feed::{self, RemoteFeed};
use neue_core::ai::remote::remote_mail::{self, Letter, Reply};
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_notices::{self, Notice};
use neue_core::ai::remote::remote_pairing;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::kotlinx_class;
use neue_net::identity::{self, Signs};
use neue_net::phone_link::{self, Closes, PhoneLink, Shown, unreachable};

use super::{Files, synced};

/// `RemoteKeys`: the phone's two keys: on Android the Keystore's, with the owner's own prompt before every signature.
pub trait Keys: Send + Sync {
    /// `plan()`: what guards the approval key here, and why there can be none.
    fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>);

    /// `make()`: both keys made afresh for a pairing.
    ///
    /// # Errors
    ///
    /// Why not, in words.
    fn make(&self) -> Result<(), String>;

    /// `approvalPublic()`: the approval key's public half, an X.509 key's bytes.
    fn approval_public(&self) -> Option<Vec<u8>>;

    /// `tls(…)`: who the phone is to its desk; none before a pairing.
    fn tls(&self) -> Option<Arc<dyn Signs>>;

    /// `sign(words, data)`: `data` signed after the owner's yes to `words`, which the prompt shows exactly.
    ///
    /// # Errors
    ///
    /// Why it was not.
    fn sign(&self, words: &str, data: &[u8]) -> Result<Vec<u8>, String>;

    /// `forget()`: both keys gone.
    fn forget(&self);
}

/// What the remote asks of the phone it runs on.
pub trait Phone: Send + Sync {
    /// `Platform.notice(…)`: a notification; a later one of the same key takes its place.
    fn notice(&self, notice: &Notice);

    /// `Platform.keepAwake(…)`: held awake while a closed remote follows a run, with what is said meanwhile, asked again as each
    /// feed comes; or let go.
    fn keep_awake(&self, following: Option<(&str, &str)>);

    /// What is shown changed: the page is to be drawn again.
    fn changed(&self);
}

kotlinx_class! {
    /// `PhoneRemote.Desk`: a desk this phone is paired with.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Desk {
        /// Its address on the home network.
        "address" => pub address: String,
        /// Its port.
        "port" => pub port: i32,
        /// Its certificate's fingerprint.
        "fingerprint" => pub fingerprint: String,
        /// When they were paired.
        "pairedAt" => pub paired_at: i64 = 0,
        /// The way to it through the Lounge's door, as its feed last named it; empty for the home network alone.
        "door" => pub door: String = String::new(),
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `PhoneRemote.PATH`: where the desk is kept, on this device alone.
pub const PATH: &str = "remote/desk.json";
/// `PhoneRemote.NOT_SEALED`: said in place of a synced feed its desk did not seal.
pub const NOT_SEALED: &str = "This feed isn't signed by your desk, so nothing in it is shown. Open the desk's Remote on your \
                              computer and sync again.";
const NOT_PAIRED: &str = "This phone is not paired with a desk.";
/// Why a line that was there is not.
const ENDED: &str = "The line to your desk ended. Try again to reach it.";
const NO_KEYS: &str = "This phone could not make its keys.";

/// What the page shows of the remote.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Seen {
    /// The desk it is paired with.
    pub desk: Option<Desk>,
    /// What the desk last showed.
    pub feed: Option<RemoteFeed>,
    /// Connected now.
    pub connected: bool,
    /// What went wrong last, in words, or what the desk said it did.
    pub note: Option<String>,
    /// A message is on its way: the prompt, the desk's answer.
    pub busy: bool,
    /// The remote is on the screen.
    pub watching: bool,
}

#[derive(Default)]
struct State {
    seen: Seen,
    /// The line, but while a message is on it.
    link: Option<PhoneLink>,
    closes: Option<Closes>,
    /// Which line it is: one that was let go of never comes back.
    turn: u64,
    /// The line was kept by a remote closed while the desk had something going.
    following: bool,
    /// The line ended by itself, and none was opened or let go of since.
    lost: bool,
}

struct Its {
    keys: Box<dyn Keys>,
    files: Box<dyn Files>,
    phone: Box<dyn Phone>,
    /// `name()`: what Ai is called here, for the prompt.
    name: Box<dyn Fn() -> String + Send + Sync>,
    state: Mutex<State>,
    /// Held while a line is opened: the desk lets go of the oldest of more than two that have not shown who they are.
    opening: Mutex<()>,
    /// Held while the phone is asked to stay awake, or no longer.
    awake: Mutex<()>,
}

/// `PhoneRemote`. Every copy is the same one.
#[derive(Clone)]
pub struct PhoneRemote(Arc<Its>);

/// A line's end, however it came: one that ended by itself (the network lost, the desk gone) is no longer said to be there, and
/// nothing is followed over it. Kotlin finds out at its next message.
struct Ends {
    own: Weak<Its>,
    turn: u64,
    over: Arc<AtomicBool>,
}

impl Drop for Ends {
    fn drop(&mut self) {
        self.over.store(true, Ordering::SeqCst);
        if let Some(its) = self.own.upgrade() {
            let remote = PhoneRemote(its);
            let stands = |s: &State| s.turn == self.turn && s.seen.connected;
            if stands(&remote.state()) {
                remote.let_go(Some(self.turn));
            }
        }
    }
}

impl std::fmt::Debug for PhoneRemote {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PhoneRemote")
    }
}

impl PhoneRemote {
    /// The remote of this phone, with the desk it was paired with before.
    #[must_use]
    pub fn new(
        keys: Box<dyn Keys>,
        files: Box<dyn Files>,
        phone: Box<dyn Phone>,
        name: Box<dyn Fn() -> String + Send + Sync>,
    ) -> Self {
        let desk = files.read(PATH).and_then(|text| kotlinx::decode(&text, &JSON).ok());
        let state = State { seen: Seen { desk, ..Seen::default() }, ..State::default() };
        Self(Arc::new(Its {
            keys,
            files,
            phone,
            name,
            state: Mutex::new(state),
            opening: Mutex::default(),
            awake: Mutex::default(),
        }))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What the page shows.
    #[must_use]
    pub fn seen(&self) -> Seen {
        self.state().seen.clone()
    }

    fn change<T>(&self, how: impl FnOnce(&mut State) -> T) -> T {
        let out = how(&mut self.state());
        self.0.phone.changed();
        out
    }

    /// `note = …`.
    pub fn note(&self, note: Option<String>) {
        self.change(|s| s.seen.note = note);
    }

    /// `refusal()`: why this phone cannot be a remote; none when it can.
    #[must_use]
    pub fn refusal(&self) -> Option<&'static str> {
        let (plan, why) = self.0.keys.plan();
        (plan == ApprovalKeyPlan::Refuse).then(|| why.unwrap_or(approval_key_plan::NO_LOCK))
    }

    fn keep(&self, desk: &Desk) -> Result<(), String> {
        let words = kotlinx::encode(desk, &JSON).map_err(|why| why.what)?;
        self.0.files.write(PATH, Some(&words))
    }

    /// `heard(f)`: a feed of the line whose turn was `turn`: told of while nobody watches, and the line kept only while something goes.
    fn heard(&self, turn: u64, feed: RemoteFeed) {
        let (told, moved) = {
            let mut state = self.state();
            if state.turn != turn {
                return;
            }
            let told =
                if state.following { remote_notices::between(state.seen.feed.as_ref(), &feed) } else { Vec::new() };
            // The way through the door kept as the desk names it, or let go of when it allows the home network alone.
            let moved = state.seen.desk.as_mut().filter(|d| d.door != feed.door).map(|d| {
                d.door.clone_from(&feed.door);
                d.clone()
            });
            state.seen.feed = Some(feed);
            (told, moved)
        };
        if let Some(desk) = moved {
            // The desk says where its door is again at the next line.
            let _ = self.keep(&desk);
        }
        for notice in &told {
            self.0.phone.notice(notice);
        }
        self.0.phone.changed();
        self.follow();
    }

    /// `follow()`: held awake while a closed remote follows a run; the line let go of once nothing goes.
    fn follow(&self) {
        if self.state().following && !self.stay() {
            self.disconnect();
        }
    }

    /// The phone held awake while a closed remote follows a run, or let go: decided and asked for one at a time, so what is
    /// asked last is what is so, whichever thread came first. Whether it is held.
    fn stay(&self) -> bool {
        let _one = self.0.awake.lock().unwrap_or_else(PoisonError::into_inner);
        let goes = {
            let state = self.state();
            state.following && state.seen.connected && remote_notices::going(state.seen.feed.as_ref())
        };
        self.0.phone.keep_awake(goes.then_some((
            "Following your desk",
            "A run is going on your computer: you are told when it asks or finishes.",
        )));
        goes
    }

    /// `watched()`: the remote is on the screen: what comes is seen there, and nothing is notified.
    pub fn watched(&self) {
        self.change(|s| (s.seen.watching, s.following) = (true, false));
        self.stay();
    }

    /// `closed()`: the remote left the screen: its line stays, followed, only while the desk has something going.
    pub fn closed(&self) {
        self.change(|s| (s.seen.watching, s.following) = (false, true));
        self.follow();
    }

    /// `pair(text, phoneName, now)`: pairs with the desk whose code read `text`: new keys, a proof over this phone's own
    /// certificate, and the desk kept.
    ///
    /// # Errors
    ///
    /// Why it is not paired, in words; the new keys are gone again.
    pub fn pair(&self, text: &str, name: &str, now: i64) -> Result<(), String> {
        let code = remote_pairing::read(text).ok_or("That is not a code from Neue's Remote on a computer.")?;
        self.0.keys.make()?;
        let paired = (|| {
            let who = self.0.keys.tls().ok_or(NO_KEYS)?;
            let public = self.0.keys.approval_public().ok_or(NO_KEYS)?;
            let print = identity::fingerprint(who.certificate());
            let tls = identity::phone_end(who, &code.desk_fingerprint).map_err(|_| NO_KEYS.to_string())?;
            phone_link::pair(&code, &Arc::new(tls), name, &print, &public)?;
            let (address, port, fingerprint) = (code.address.clone(), code.port, code.desk_fingerprint.clone());
            let desk = Desk { address, port, fingerprint, paired_at: now, door: String::new() };
            self.keep(&desk).map(|()| desk)
        })();
        let desk = match paired {
            Ok(desk) => desk,
            Err(why) => {
                self.0.keys.forget();
                return Err(why);
            }
        };
        self.change(|s| s.seen.desk = Some(desk));
        Ok(())
    }

    /// `connect()`: the line to the paired desk opened: at home, else through the Lounge's door when the desk allows it, by the
    /// same pins and rules.
    ///
    /// # Errors
    ///
    /// Why it is not, in words, which are the page's note too.
    pub fn connect(&self) -> Result<(), String> {
        let desk = self.seen().desk.ok_or(NOT_PAIRED)?;
        // The turn is this call's own: of two at once, only the later keeps its line, and how the earlier's ended is
        // nobody's news.
        let turn = self.let_go(None);
        let _one = self.0.opening.lock().unwrap_or_else(PoisonError::into_inner);
        if self.state().turn != turn {
            return Ok(());
        }
        let over = Arc::new(AtomicBool::new(false));
        let shown = || -> Shown {
            let own = Arc::downgrade(&self.0);
            // Let go of with the line it listens to, or as it does not open.
            over.store(false, Ordering::SeqCst);
            let ends = Ends { own: own.clone(), turn, over: Arc::clone(&over) };
            Box::new(move |feed| {
                let _ = &ends;
                if let Some(its) = own.upgrade() {
                    PhoneRemote(its).heard(turn, feed);
                }
            })
        };
        let opened = (|| {
            let who = self.0.keys.tls().ok_or("This phone has no remote identity yet.")?;
            let tls = Arc::new(identity::phone_end(who, &desk.fingerprint).map_err(|why| why.to_string())?);
            let port = u16::try_from(desk.port).map_err(|_| "its port is none".to_string())?;
            PhoneLink::open(&desk.address, port, &tls, shown()).or_else(|home| {
                if kotlin::is_blank(&desk.door) {
                    return Err(home);
                }
                PhoneLink::open_through_door(&desk.door, &tls, shown()).map_err(|_| home)
            })
        })();
        match opened {
            Ok(link) => {
                let mut ended = false;
                let late = self.change(|s| {
                    // Let go of while it was being opened.
                    if s.turn != turn {
                        return Some(link);
                    }
                    // Ended already. It says so before it looks here, so one of the two always sees the other.
                    if over.load(Ordering::SeqCst) {
                        (ended, s.lost, s.seen.note) = (true, true, Some(ENDED.to_string()));
                        return Some(link);
                    }
                    s.closes = Some(link.closes());
                    s.link = Some(link);
                    (s.seen.connected, s.seen.note) = (true, None);
                    None
                });
                drop(late);
                if ended { Err(ENDED.to_string()) } else { Ok(()) }
            }
            Err(why) => {
                let why = unreachable(&why);
                let mine = self.change(|s| {
                    let mine = s.turn == turn;
                    if mine {
                        s.seen.note = Some(why.clone());
                    }
                    mine
                });
                if mine { Err(why) } else { Ok(()) }
            }
        }
    }

    /// `disconnect()`: at once, though a message is on the line.
    pub fn disconnect(&self) {
        self.let_go(None);
    }

    /// The line let go of, and the turn that begins with it; `ended` is the turn of one that ended by itself. It is closed outside the state's lock, which the page waits for.
    fn let_go(&self, ended: Option<u64>) -> u64 {
        let (turn, link, closes) = self.change(|s| {
            // Another stands by now: that one ended long since.
            if ended.is_some_and(|turn| s.turn != turn) {
                return (s.turn, None, None);
            }
            s.turn += 1;
            (s.seen.connected, s.following, s.lost) = (false, false, ended.is_some());
            if s.lost {
                s.seen.note = Some(ENDED.to_string());
            }
            (s.turn, s.link.take(), s.closes.take())
        });
        if let Some(closes) = closes {
            closes.close();
        }
        drop(link);
        self.stay();
        turn
    }

    /// `send(m, now, asked)`: `message` sent, and whether the desk did it. When it grants something the owner's prompt shows
    /// its words, a question's own (`asked`) with them, and the approval key signs on their yes alone. What the desk
    /// answers is the page's note. One at a time: another is not sent while one is on its way.
    pub fn send(&self, message: &RemoteMessage, now: i64, asked: &str) -> bool {
        let (turn, link) = self.change(|s| {
            let link = s.link.take();
            if link.is_none() && !s.seen.busy {
                let why = if s.lost { ENDED.to_string() } else { "Not connected to the desk.".to_string() };
                s.seen.note = Some(why);
            }
            s.seen.busy |= link.is_some();
            (s.turn, link)
        });
        let Some(mut link) = link else { return false };
        let words = remote_messages::words(message, &(self.0.name)(), asked);
        let mut declined = false;
        let sent = link.send(message, now, &mut |data| {
            let signed = match &words {
                Some(words) => self.0.keys.sign(words, data),
                None => Err("nothing to approve".to_string()),
            };
            declined = signed.is_err();
            signed
        });
        let broken = sent.is_err() && !declined;
        let unanswered = link.unanswered();
        // The line this went over, and never one opened since, as Kotlin's might.
        if broken && self.state().turn == turn {
            self.disconnect();
        }
        self.change(|s| {
            // Let go of meanwhile, it is not taken back.
            if !broken && s.turn == turn {
                s.link = Some(link);
            }
            s.seen.busy = false;
            let done = matches!(&sent, Ok(reply) if reply.refused.is_none());
            s.seen.note = match sent {
                Ok(reply) => reply.refused.map(|why| format!("The desk refused: {why}")).or(reply.ok),
                Err(why) if declined => Some(why),
                Err(_) if unanswered => Some(remote_messages::NOT_KNOWN.to_string()),
                Err(why) => Some(unreachable(&why)),
            };
            done
        })
    }

    /// `synced()`: the desk's feed as the last sync brought it, for a phone with no line to it: none when it wrote none.
    ///
    /// # Errors
    ///
    /// There is one, and this phone's desk did not seal it: nothing of it is shown.
    pub fn synced(&self) -> Result<Option<RemoteFeed>, &'static str> {
        let Some(desk) = self.seen().desk else { return Ok(None) };
        let Some(text) = synced(&*self.0.files, remote_mail::FEED).map_err(|()| NOT_SEALED)? else { return Ok(None) };
        let words = identity::open_seal(Some(&text), remote_mail::FEED, &desk.fingerprint).ok_or(NOT_SEALED)?;
        Ok(remote_feed::decode(&words))
    }

    fn print(&self) -> Option<String> {
        self.0.keys.tls().map(|who| identity::fingerprint(who.certificate()))
    }

    /// `syncedReplies()`: what the desk did with this phone's letters, the latest last: only what the desk sealed is believed.
    #[must_use]
    pub fn synced_replies(&self) -> Vec<Reply> {
        let (Some(desk), Some(print)) = (self.seen().desk, self.print()) else { return Vec::new() };
        let path = remote_mail::replies(&print);
        let text = synced(&*self.0.files, &path).unwrap_or_default();
        remote_mail::read_replies(identity::open_seal(text.as_deref(), &path, &desk.fingerprint).as_deref())
    }

    /// `sendBySync(m, now, asked)`: `message` as a letter through sync, signed on the owner's yes, a Stop's too, since no line
    /// vouches for a synced file; numbered after this phone's last. Whether it was written.
    pub fn send_by_sync(&self, message: &RemoteMessage, now: i64, asked: &str) -> bool {
        let Some(print) = self.print() else {
            self.note(Some(NOT_PAIRED.to_string()));
            return false;
        };
        self.change(|s| s.seen.busy = true);
        let written = self.letter(&print, message, now, asked);
        self.change(|s| {
            s.seen.busy = false;
            let done = written.is_ok();
            s.seen.note = Some(match written {
                Ok(()) => "Sent through sync: your desk takes it at its next sync.".to_string(),
                Err(why) => why,
            });
            done
        })
    }

    fn letter(&self, print: &str, message: &RemoteMessage, now: i64, asked: &str) -> Result<(), String> {
        let files = &self.0.files;
        let last = super::kept(&**files, remote_mail::SEQ)?;
        let last = last.and_then(|n| kotlin::to_long_or_null(kotlin::trim(&n))).unwrap_or(0);
        let seq = last.wrapping_add(1);
        let text = remote_messages::encode(message).map_err(|why| format!("{why:?}"))?;
        let words = remote_messages::words(message, &(self.0.name)(), asked);
        let words = words.unwrap_or_else(|| "Send this to your desk through sync?".to_string());
        let signed = self.0.keys.sign(&words, &remote_mail::signed(print, seq, now, &text))?;
        let letter = Letter {
            v: 1,
            phone: print.to_string(),
            seq,
            at: now,
            message: text,
            signature: identity::base64(&signed),
        };
        let letter = remote_mail::write(&letter).map_err(|why| format!("{why:?}"))?;
        // Its number first: one spent on a letter that was never written is only a number.
        files.write(remote_mail::SEQ, Some(&seq.to_string()))?;
        files.write(&remote_mail::path(print, seq), Some(&letter))?;
        // What the desk answered is done with: its letters go.
        for reply in self.synced_replies().iter().filter(|r| r.seq < seq) {
            let _ = files.write(&remote_mail::path(print, reply.seq), None);
        }
        Ok(())
    }

    /// `unpair()`: the keys and the desk forgotten on this phone; the desk forgets it from its own settings.
    pub fn unpair(&self) {
        self.disconnect();
        self.0.keys.forget();
        // Without its keys a desk that stayed in its file opens nothing.
        let _ = self.0.files.write(PATH, None);
        self.change(|s| (s.seen.desk, s.seen.feed) = (None, None));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicUsize;

    use neue_core::ai::remote::remote_feed::Crew;

    use super::*;

    struct NoKeys;

    impl Keys for NoKeys {
        fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>) {
            (ApprovalKeyPlan::Refuse, None)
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
            Err("none".into())
        }

        fn forget(&self) {}
    }

    /// Every write counted, and nothing read.
    #[derive(Clone, Default)]
    struct Counts(Arc<AtomicUsize>);

    impl Files for Counts {
        fn read(&self, _: &str) -> Option<String> {
            None
        }

        fn write(&self, path: &str, _: Option<&str>) -> Result<(), String> {
            assert_eq!(path, PATH);
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        fn size(&self, _: &str) -> Option<u64> {
            None
        }

        fn list(&self, _: &str) -> Vec<String> {
            Vec::new()
        }
    }

    #[derive(Clone, Default)]
    struct Notices(Arc<AtomicUsize>);

    impl Phone for Notices {
        fn notice(&self, _: &Notice) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }

        fn keep_awake(&self, _: Option<(&str, &str)>) {}

        fn changed(&self) {}
    }

    fn feed(over: bool, door: &str) -> RemoteFeed {
        let crew =
            Crew { conversation: "c1".into(), title: "Made up".into(), tasks: Vec::new(), over, limit: String::new() };
        RemoteFeed { crews: vec![crew], door: door.into(), ..RemoteFeed::default() }
    }

    /// A line that was let go of may say one thing more, and end after another stands: neither is this one's.
    #[test]
    fn a_line_let_go_of_says_nothing_of_the_one_that_stands() {
        let (files, notices) = (Counts::default(), Notices::default());
        let phone = PhoneRemote::new(
            Box::new(NoKeys),
            Box::new(files.clone()),
            Box::new(notices.clone()),
            Box::new(|| "Ai".to_string()),
        );
        let desk =
            Desk { address: "10.0.0.2".into(), port: 1, fingerprint: "ab".into(), paired_at: 0, door: String::new() };
        let going = feed(false, "");
        phone.change(|s| {
            (s.turn, s.following) = (2, true);
            s.seen = Seen { desk: Some(desk), feed: Some(going.clone()), connected: true, ..Seen::default() };
        });
        phone.heard(1, feed(true, "wss://made-up.example/remote"));
        let seen = phone.seen();
        assert_eq!((seen.feed.as_ref(), seen.connected), (Some(&going), true));
        assert_eq!((files.0.load(Ordering::SeqCst), notices.0.load(Ordering::SeqCst)), (0, 0));
        assert_eq!(phone.let_go(Some(1)), 2);
        assert!(phone.seen().connected && phone.seen().note.is_none());

        // The one that stands is heard. Its door is written as it is another, and not at every feed.
        for _ in 0..3 {
            phone.heard(2, feed(false, "wss://made-up.example/remote"));
        }
        assert_eq!(files.0.load(Ordering::SeqCst), 1);
        assert_eq!(phone.seen().desk.map(|d| d.door).as_deref(), Some("wss://made-up.example/remote"));
        phone.heard(2, feed(true, "wss://made-up.example/remote"));
        assert_eq!(notices.0.load(Ordering::SeqCst), 1, "its run is over");
        // And its own end is said.
        phone.change(|s| s.seen.connected = true);
        let turn = phone.state().turn;
        assert_eq!(phone.let_go(Some(turn)), turn + 1);
        assert_eq!((phone.seen().connected, phone.seen().note.as_deref()), (false, Some(ENDED)));
    }
}
