//! `PhoneRemoteTest`, transcribed by name, against the desk's real door on this device; and the mail between a desk and a
//! phone with no line, which Kotlin tests in part (`RemoteMailTest`, `MailSealTest`). Every name and key is made up.

#![allow(clippy::disallowed_types)] // Whether a closed door still listens is asked by knocking.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::remote::phone_remote::{self, Keys, Phone, PhoneRemote};
use neue_ai::remote::{Files, SYNCED_MOST, mail_desk};
use neue_core::ai::remote::approval_key_plan::{self, ApprovalKeyPlan};
use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed::{self, Crew, Profile, Question, RemoteFeed, Task};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, Answer, RemoteMessage, Schedule, Start, Stop};
use neue_core::ai::remote::remote_notices::Notice;
use neue_core::ai::remote::remote_pairing;
use neue_core::ai::swarm::swarm_feed::{CampaignCard, SwarmFeed};
use neue_core::sync::sha256;
use neue_core::sync::sync::{DEVICES, LocalItem, SyncError, SyncLocal, SyncState, SyncStore};
use neue_core::sync::sync_engine::{ManifestCache, SyncEngine};
use neue_net::identity::{self, Identity, Signs};
use neue_net::remote_server::{self, RemoteServer};
use quick::quick;

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as i64
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().expect("mine")
}

fn eventually(what: &str, so: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_mins(1);
    while !so() {
        assert!(Instant::now() < until, "not in time: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

fn made() -> Arc<Identity> {
    Arc::new(Identity::make("made up", now()).expect("made"))
}

/// The phone's own files, or the desk's, or one synced folder both see.
#[derive(Clone, Default)]
struct Kept(
    Arc<Mutex<BTreeMap<String, String>>>,
    Arc<AtomicBool>,
    Arc<Mutex<&'static str>>,
    /// What begins the names of the files that are not written, though the others are.
    Arc<Mutex<String>>,
);

impl Kept {
    fn get(&self, path: &str) -> Option<String> {
        held(&self.0).get(path).cloned()
    }

    fn put(&self, path: &str, text: &str) {
        held(&self.0).insert(path.to_string(), text.to_string());
    }

    fn names(&self) -> Vec<String> {
        held(&self.0).keys().cloned().collect()
    }
}

impl Files for Kept {
    fn read(&self, path: &str) -> Option<String> {
        assert!(self.size(path).is_none_or(|n| n <= SYNCED_MOST), "{path} is read though it is too long");
        let letter = path.starts_with("mail/") && !path.starts_with("mail/desk/");
        let long = self.size(path).is_some_and(|n| n > remote_mail::LETTER_BYTES as u64);
        assert!(!(letter && long), "{path} is read though no phone writes one so long");
        // One held by another program is there, and is not read.
        if *held(&self.2) == path { None } else { self.get(path) }
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        if self.1.load(Ordering::SeqCst) {
            return Err("The disk is full.".into());
        }
        let stuck = held(&self.3).clone();
        if !stuck.is_empty() && path.starts_with(&stuck) {
            return Err(format!("{stuck} is held."));
        }
        match text {
            Some(text) => self.put(path, text),
            None => drop(held(&self.0).remove(path)),
        }
        Ok(())
    }

    fn size(&self, path: &str) -> Option<u64> {
        held(&self.0).get(path).map(|t| t.len() as u64)
    }

    fn list(&self, folder: &str) -> Vec<String> {
        let under = format!("{folder}/");
        self.names()
            .iter()
            .filter_map(|n| n.strip_prefix(&under))
            .filter(|n| !n.contains('/'))
            .map(String::from)
            .collect()
    }
}

/// `Keys`: software keys, and a prompt that keeps what it showed and answers as it is told.
#[derive(Clone)]
struct Prompt(Arc<Prompted>);

struct Prompted {
    yes: AtomicBool,
    locked: AtomicBool,
    shown: Mutex<Vec<String>>,
    keys: Mutex<Option<(Arc<Identity>, Arc<Identity>)>>,
    /// While there is one, the owner takes their time.
    waits: Mutex<Option<Receiver<()>>>,
    /// What the next line is held at as it opens, and then fails.
    fails: Mutex<Option<Receiver<()>>>,
    /// Lines being opened now, and the most there were at once.
    opening: AtomicUsize,
    most: AtomicUsize,
}

impl Keys for Prompt {
    fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>) {
        if self.0.locked.load(Ordering::SeqCst) {
            (ApprovalKeyPlan::PerUseAny, None)
        } else {
            (ApprovalKeyPlan::Refuse, Some(approval_key_plan::NO_LOCK))
        }
    }

    fn make(&self) -> Result<(), String> {
        *held(&self.0.keys) = Some((made(), made()));
        Ok(())
    }

    fn approval_public(&self) -> Option<Vec<u8>> {
        held(&self.0.keys).as_ref().and_then(|k| k.1.public().ok())
    }

    fn tls(&self) -> Option<Arc<dyn Signs>> {
        self.0.most.fetch_max(self.0.opening.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        let held_up = held(&self.0.fails).take();
        let failed = held_up.map(|until| until.recv_timeout(Duration::from_secs(20)));
        self.0.opening.fetch_sub(1, Ordering::SeqCst);
        if failed.is_some() {
            return None;
        }
        held(&self.0.keys).as_ref().map(|k| k.0.clone() as Arc<dyn Signs>)
    }

    fn sign(&self, words: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        held(&self.0.shown).push(words.to_string());
        if let Some(waits) = held(&self.0.waits).take() {
            let _ = waits.recv_timeout(Duration::from_secs(20));
        }
        if !self.0.yes.load(Ordering::SeqCst) {
            return Err("Not approved.".into());
        }
        let key = held(&self.0.keys).as_ref().map(|k| k.1.clone()).expect("paired");
        key.sign(data)
    }

    fn forget(&self) {
        *held(&self.0.keys) = None;
    }
}

/// What the phone was told to show and to stay awake for.
#[derive(Clone, Default)]
struct Pocket {
    noticed: Arc<Mutex<Vec<Notice>>>,
    awake: Arc<AtomicBool>,
    /// How long it takes to be held awake, and how often it began to.
    slow: Arc<Mutex<Duration>>,
    asked: Arc<AtomicUsize>,
    changes: Arc<AtomicUsize>,
}

impl Phone for Pocket {
    fn notice(&self, notice: &Notice) {
        held(&self.noticed).push(notice.clone());
    }

    fn keep_awake(&self, following: Option<(&str, &str)>) {
        if following.is_some() {
            self.asked.fetch_add(1, Ordering::SeqCst);
            thread::sleep(*held(&self.slow));
        }
        self.awake.store(following.is_some(), Ordering::SeqCst);
    }

    fn changed(&self) {
        self.changes.fetch_add(1, Ordering::SeqCst);
    }
}

#[derive(Default)]
struct Told {
    devices: Mutex<Vec<RemoteDevice>>,
    applied: Mutex<Vec<RemoteMessage>>,
    feed: Mutex<RemoteFeed>,
    /// The phones it was told were paired, by name.
    paired: Mutex<Vec<String>>,
    /// While there is one, the desk does not come back from what it does.
    hangs: Mutex<Option<Receiver<()>>>,
}

struct TheDesk(Arc<Told>);

impl remote_server::Desk for TheDesk {
    fn devices(&self) -> Vec<RemoteDevice> {
        held(&self.0.devices).clone()
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        *held(&self.0.devices) = devices.to_vec();
        Ok(())
    }

    fn profiles(&self) -> Vec<String> {
        vec!["study".into()]
    }

    fn apply(&self, _: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        held(&self.0.applied).push(message.clone());
        if let Some(hangs) = held(&self.0.hangs).take() {
            let _ = hangs.recv_timeout(Duration::from_secs(20));
        }
        Ok("done".into())
    }

    fn paired(&self, device: &RemoteDevice) {
        held(&self.0.paired).push(device.name.clone());
    }

    fn log(&self, _: &str) {}

    fn feed(&self) -> String {
        remote_feed::encode(&held(&self.0.feed)).expect("a feed")
    }

    fn now(&self) -> i64 {
        now()
    }
}

struct One {
    who: Arc<Identity>,
    told: Arc<Told>,
    server: RemoteServer,
    keys: Prompt,
    files: Kept,
    pocket: Pocket,
    phone: PhoneRemote,
}

fn a_phone(files: &Kept) -> (Prompt, Pocket, PhoneRemote) {
    let keys = Prompt(Arc::new(Prompted {
        yes: AtomicBool::new(true),
        locked: AtomicBool::new(true),
        shown: Mutex::default(),
        keys: Mutex::default(),
        waits: Mutex::default(),
        fails: Mutex::default(),
        opening: AtomicUsize::new(0),
        most: AtomicUsize::new(0),
    }));
    let pocket = Pocket::default();
    let name = Box::new(|| "Ai".to_string());
    let phone = PhoneRemote::new(Box::new(keys.clone()), Box::new(files.clone()), Box::new(pocket.clone()), name);
    (keys, pocket, phone)
}

impl One {
    fn new() -> Self {
        let (who, told, files) = (made(), Arc::<Told>::default(), Kept::default());
        held(&told.feed).profiles = vec![Profile { name: "study".into(), minutes: 45 }];
        let server = RemoteServer::new(who.clone(), Box::new(TheDesk(told.clone())));
        server.start(HERE, 0).expect("open");
        let (keys, pocket, phone) = a_phone(&files);
        Self { who, told, server, keys, files, pocket, phone }
    }

    fn code(&self) -> String {
        self.server.open_window(HERE).expect("a window")
    }

    fn paired() -> Self {
        let one = Self::new();
        one.phone.pair(&one.code(), "A made-up phone", 1).expect("paired");
        one
    }

    fn shown(&self) -> Vec<String> {
        held(&self.keys.0.shown).clone()
    }

    fn applied(&self) -> usize {
        held(&self.told.applied).len()
    }

    fn note(&self) -> String {
        self.phone.seen().note.unwrap_or_default()
    }
}

fn stop() -> RemoteMessage {
    RemoteMessage::Stop(Stop { conversation: "s1".into(), task: String::new() })
}

fn start() -> RemoteMessage {
    RemoteMessage::Start(Start {
        profile: "study".into(),
        brief: "read the field".into(),
        minutes: 45,
        approval: None,
        deck: String::new(),
        deck_name: String::new(),
        inside_only: false,
    })
}

/// `aPhonePairsKeepsTheDeskAndApprovesWhatItWasShown`.
#[test]
fn a_phone_pairs_keeps_the_desk_and_approves_what_it_was_shown() {
    let one = One::new();
    let code = one.code();
    assert_eq!(one.phone.pair(&code, "A made-up phone", 1), Ok(()));
    let kept = one.files.get(phone_remote::PATH).expect("kept");
    let read = remote_pairing::read(&code).expect("a code");
    assert!(kept.contains(&read.desk_fingerprint) && !kept.contains(code.split(':').nth(3).expect("its secret")));
    assert!(!kept.contains("door"), "nothing said of what it does not have: {kept}");
    assert_eq!(one.phone.seen().desk.expect("a desk").fingerprint, identity::fingerprint(one.who.certificate()));

    assert_eq!(one.phone.connect(), Ok(()));
    assert!(one.phone.seen().connected);
    // Stop grants nothing: no prompt, sent as it is.
    assert!(one.phone.send(&stop(), now(), ""));
    assert!(one.shown().is_empty());
    // A start asks the owner with its own words, then is signed and done.
    assert!(one.phone.send(&start(), now(), ""), "{}", one.note());
    assert_eq!(one.shown(), [remote_messages::words(&start(), "Ai", "").expect("words")]);
    // A yes to a question shows the question.
    let yes = RemoteMessage::Answer(Answer {
        conversation: "s1".into(),
        question: "q1".into(),
        reply: remote_messages::YES.into(),
        approval: None,
        print: "pq1".into(),
    });
    assert!(one.phone.send(&yes, now(), "Allow Ai to write to a made-up deck"));
    assert_eq!(one.shown().last().map(String::as_str), Some("Allow Ai to write to a made-up deck?"));
    assert_eq!((one.applied(), one.note().as_str(), one.phone.seen().busy), (3, "done", false));
    // The page is told of each change, and clears what it was told.
    let changes = one.pocket.changes.load(Ordering::SeqCst);
    one.phone.note(None);
    assert!(one.phone.seen().note.is_none() && one.pocket.changes.load(Ordering::SeqCst) > changes);
    eventually("the feed", || one.phone.seen().feed.is_some_and(|f| f.profiles[0].name == "study"));
    // Another start of the app finds the same desk.
    let (.., again) = a_phone(&one.files);
    assert_eq!(again.seen().desk, one.phone.seen().desk);
    one.phone.disconnect();
    assert!(!one.phone.send(&stop(), now(), "") && one.note() == "Not connected to the desk.");
}

/// `aNoAtThePromptSendsNothing`.
#[test]
fn a_no_at_the_prompt_sends_nothing() {
    let one = One::paired();
    one.phone.connect().expect("a line");
    one.keys.0.yes.store(false, Ordering::SeqCst);
    assert!(!one.phone.send(&start(), now(), ""));
    assert_eq!((one.note().as_str(), one.applied(), one.phone.seen().connected), ("Not approved.", 0, true));
    // The line is still good for the next.
    one.keys.0.yes.store(true, Ordering::SeqCst);
    let pause = Schedule { id: "w1".into(), op: "pause".into(), print: "p".into(), approval: None };
    assert!(one.phone.send(&RemoteMessage::Schedule(pause), now(), ""), "{}", one.note());
    // Refused by the desk: said so, and not done.
    let mut other = start();
    if let RemoteMessage::Start(m) = &mut other {
        m.profile = "everything".into();
    }
    assert!(!one.phone.send(&other, now(), "") && one.note().starts_with("The desk refused: "));
    // The desk gone: said so, and the line is no more.
    one.server.close();
    // What the message came to and that the line ended are both said, by a thread each: either may be last, as in Kotlin.
    // Sent into a line that had just ended, what came of it is not known.
    let said =
        |note: String| [remote_messages::NOT_KNOWN, ENDED].contains(&&*note) || note.starts_with("The desk did not");
    assert!(!one.phone.send(&stop(), now(), "") && said(one.note()), "{}", one.note());
    assert!(!one.phone.seen().connected);
    // Nor can it be called again, which the page says too.
    let why = one.phone.connect().expect_err("nobody there");
    assert!(why.starts_with("The desk did not answer (") && one.note() == why, "{why}");
}

/// `aWrongCodeOrAnUnpairedPhoneKeepsNothing`.
#[test]
fn a_wrong_code_or_an_unpaired_phone_keeps_nothing() {
    let one = One::new();
    assert!(one.phone.pair("NMT1:not ours", "x", 1).is_err());
    let code = one.code();
    let forged = code.replace(code.split(':').nth(3).expect("its secret"), &"00".repeat(16));
    assert!(one.phone.pair(&forged, "x", 1).expect_err("refused").contains("proof"));
    assert!(held(&one.keys.0.keys).is_none() && one.files.names().is_empty(), "the new keys are forgotten");
    one.phone.pair(&one.code(), "x", 1).expect("paired");
    one.phone.connect().expect("a line");
    one.phone.unpair();
    let seen = one.phone.seen();
    assert!(one.files.names().is_empty() && seen.desk.is_none() && !seen.connected && held(&one.keys.0.keys).is_none());
    assert_eq!(one.phone.connect(), Err("This phone is not paired with a desk.".into()));
    // A phone with no lock is no remote.
    assert_eq!(one.phone.refusal(), None);
    one.keys.0.locked.store(false, Ordering::SeqCst);
    assert_eq!(one.phone.refusal(), Some(approval_key_plan::NO_LOCK));
}

/// `aCodeAnotherPhoneUsedIsSaidToBeUsed`.
#[test]
fn a_code_another_phone_used_is_said_to_be_used() {
    let one = One::new();
    let code = one.code();
    let (_, _, other) = a_phone(&Kept::default());
    other.pair(&code, "Somebody's\nphone", 1).expect("paired");
    assert_eq!(*held(&one.told.paired), ["Somebody's\nphone"]);
    let said = "A phone was paired just now: \u{201c}Somebodys phone\u{201d}. If it is not yours, unpair it.";
    assert_eq!(remote_devices::paired("Somebody's\nphone"), said);
    let shown = ["My\nlantern\u{202e} (old), 2", "\u{200b}"].map(remote_devices::shown);
    assert_eq!(shown, ["My lantern (old), 2", "A phone"]);
    assert_eq!(one.phone.pair(&code, "x", 1), Err(remote_pairing::NOT_TAKEN.into()));
    assert!(one.files.names().is_empty() && one.phone.seen().desk.is_none());
    one.phone.pair(&one.code(), "x", 1).expect("paired");
    assert_eq!(held(&one.told.paired).len(), 2);
    // Nobody there at all is another thing, once the closing desk has let go of its door.
    let gone = one.code();
    let at = remote_pairing::read(&gone).expect("a code").port;
    let at = (HERE, u16::try_from(at).expect("a port"));
    one.server.close();
    // Its end goes with the thread that listens, a moment after the word; one knocked on before that is one hung up on.
    let until = Instant::now() + Duration::from_mins(1);
    while TcpStream::connect(at).is_ok() {
        assert!(Instant::now() < until, "still listening");
        thread::sleep(Duration::from_millis(5));
    }
    assert!(one.phone.pair(&gone, "x", 1).expect_err("nobody").starts_with("The desk did not answer ("));
}

/// `aMessageSentAndNotAnsweredIsNotKnown`.
#[test]
fn a_message_sent_and_not_answered_is_not_known() {
    let one = One::paired();
    one.phone.connect().expect("a line");
    let (to, hangs) = channel();
    *held(&one.told.hangs) = Some(hangs);
    let sent = thread::scope(|all| {
        let sent = all.spawn(|| one.phone.send(&start(), now(), ""));
        eventually("done at the desk", || one.applied() == 1);
        one.server.close();
        sent.join().expect("over")
    });
    drop(to);
    assert!(!sent && !one.phone.seen().connected);
    assert_eq!(one.note(), remote_messages::NOT_KNOWN);
}

/// `aClosedRemoteFollowsARunAndSaysItsQuestionAndItsEnd`.
#[test]
fn a_closed_remote_follows_a_run_and_says_its_question_and_its_end() {
    let one = One::paired();
    let task = |state: &str, report: &str| Task {
        id: "t1".into(),
        role: "scout".into(),
        state: state.into(),
        report: report.into(),
        progress: String::new(),
    };
    let crew = |over: bool, task: Task| Crew {
        conversation: "c1".into(),
        title: "Study the deck".into(),
        tasks: vec![task],
        over,
        limit: String::new(),
    };
    let question = |id: &str, title: &str| Question {
        conversation: "c1".into(),
        id: id.into(),
        who: "scout".into(),
        title: title.into(),
        detail: String::new(),
        too_long: false,
        print: String::new(),
    };
    held(&one.told.feed).crews = vec![crew(false, task("working", ""))];
    one.phone.watched();
    one.phone.connect().expect("a line");
    eventually("the first feed", || one.phone.seen().feed.is_some_and(|f| !f.crews.is_empty()));
    // Watched: a question is shown on the screen, never notified.
    held(&one.told.feed).questions.push(question("q1", "May I write the guide?"));
    eventually("the question on the screen", || one.phone.seen().feed.is_some_and(|f| !f.questions.is_empty()));
    assert!(held(&one.pocket.noticed).is_empty() && !one.pocket.awake.load(Ordering::SeqCst));
    // Closed while it goes: the line stays, and each new word is a notification.
    one.phone.closed();
    assert!(one.phone.seen().connected && one.pocket.awake.load(Ordering::SeqCst), "a run going keeps the line");
    held(&one.told.feed).questions.push(question("q2", "Assume the side deck?"));
    let noticed = |key: &str| held(&one.pocket.noticed).iter().filter(|n| n.key == key).count();
    eventually("the new question told", || noticed("q:q2") == 1);
    assert_eq!(noticed("q:q1"), 0, "what was already there is not news");
    let over = RemoteFeed { crews: vec![crew(true, task("done", "Three lines checked."))], ..RemoteFeed::default() };
    *held(&one.told.feed) = over;
    eventually("the run's end told", || noticed("run:c1") == 1);
    eventually("the line closed once nothing goes", || !one.phone.seen().connected);
    assert!(!one.pocket.awake.load(Ordering::SeqCst) && noticed("run:c1") == 1);
}

/// A feed that comes just as the page is opened again does not leave the phone held awake with nothing followed.
#[test]
fn the_page_opened_as_a_feed_comes_lets_the_phone_sleep() {
    let one = One::paired();
    let crew = |title: &str| Crew {
        conversation: "c1".into(),
        title: title.into(),
        tasks: Vec::new(),
        over: false,
        limit: String::new(),
    };
    held(&one.told.feed).crews = vec![crew("Study the deck")];
    one.phone.connect().expect("a line");
    eventually("the first feed", || one.phone.seen().feed.is_some_and(|f| !f.crews.is_empty()));
    one.phone.closed();
    let asked = || one.pocket.asked.load(Ordering::SeqCst);
    let before = asked();
    *held(&one.pocket.slow) = Duration::from_millis(150);
    held(&one.told.feed).crews = vec![crew("Study it again")];
    eventually("asked again as a feed comes", || asked() > before);
    one.phone.watched();
    thread::sleep(Duration::from_millis(300));
    assert!(!one.pocket.awake.load(Ordering::SeqCst) && one.phone.seen().connected);
}

/// What the phone says of a line that ended by itself (`PhoneRemote.ENDED`).
const ENDED: &str = "The line to your desk ended. Try again to reach it.";

/// The desk gone, its line is not said to be there, and the phone is not held awake for it.
#[test]
fn a_line_that_ends_by_itself_is_let_go_of() {
    let one = One::paired();
    let crew = Crew {
        conversation: "c1".into(),
        title: "Study the deck".into(),
        tasks: Vec::new(),
        over: false,
        limit: String::new(),
    };
    held(&one.told.feed).crews = vec![crew];
    one.phone.connect().expect("a line");
    eventually("the first feed", || one.phone.seen().feed.is_some_and(|f| !f.crews.is_empty()));
    one.phone.closed();
    assert!(one.pocket.awake.load(Ordering::SeqCst));
    one.server.close();
    eventually("the line's end", || !one.phone.seen().connected);
    eventually("and nothing held for it", || !one.pocket.awake.load(Ordering::SeqCst));
    assert_eq!(one.note(), ENDED);
}

/// Asked for twice at once, one line stands, and it is the one that is used.
#[test]
fn two_lines_opened_at_once_leave_one_that_works() {
    // A desk of its own each time: it answers no more than two of one address that it has not yet read who they are, and one let
    // go of as fast as here is among them until it has.
    for _ in 0..10 {
        let one = One::paired();
        one.phone.connect().expect("a line");
        assert!(one.phone.send(&stop(), now(), ""), "{}", one.note());
        let opening = [one.phone.clone(), one.phone.clone()].map(|phone| thread::spawn(move || phone.connect()));
        for opened in opening {
            assert_eq!(opened.join().expect("answered"), Ok(()));
        }
        assert!(one.phone.seen().connected && one.phone.send(&stop(), now(), ""), "{}", one.note());
        assert_eq!(one.applied(), 2, "the one that stood, and the one that took its place");
    }
}

/// The desk lets go of the oldest of more than two that have not shown who they are, so lines are opened one at a time; and how
/// one ended that another has taken the place of is nobody's news.
#[test]
fn a_line_another_took_the_place_of_says_nothing_went_wrong() {
    let one = One::paired();
    let (go, until) = channel();
    *held(&one.keys.0.fails) = Some(until);
    let connects = || {
        let phone = one.phone.clone();
        thread::spawn(move || phone.connect())
    };
    let first = connects();
    eventually("the first being opened", || one.keys.0.opening.load(Ordering::SeqCst) == 1);
    let changes = one.pocket.changes.load(Ordering::SeqCst);
    let second = connects();
    eventually("the second asked for", || one.pocket.changes.load(Ordering::SeqCst) > changes);
    thread::sleep(Duration::from_millis(100));
    go.send(()).expect("held up");
    assert_eq!([first, second].map(|o| o.join().expect("answered")), [Ok(()), Ok(())]);
    assert_eq!(one.keys.0.most.load(Ordering::SeqCst), 1);
    let seen = one.phone.seen();
    assert!(seen.connected && seen.note.is_none(), "{seen:?}");
}

/// Opened again while a run goes, it is on the screen: nothing more is notified, and the line stays when the run is over.
#[test]
fn a_remote_opened_again_is_watched_and_not_notified() {
    let one = One::paired();
    let crew = |over: bool| Crew {
        conversation: "c1".into(),
        title: "Study the deck".into(),
        tasks: Vec::new(),
        over,
        limit: String::new(),
    };
    held(&one.told.feed).crews = vec![crew(false)];
    one.phone.watched();
    one.phone.connect().expect("a line");
    eventually("the first feed", || one.phone.seen().feed.is_some_and(|f| !f.crews.is_empty()));
    one.phone.closed();
    assert!(one.pocket.awake.load(Ordering::SeqCst) && !one.phone.seen().watching);
    one.phone.watched();
    assert!(!one.pocket.awake.load(Ordering::SeqCst) && one.phone.seen().watching);
    held(&one.told.feed).crews = vec![crew(true)];
    eventually("its end on the screen", || one.phone.seen().feed.is_some_and(|f| f.crews[0].over));
    thread::sleep(Duration::from_millis(100));
    assert!(one.phone.seen().connected && held(&one.pocket.noticed).is_empty());
}

/// Closed while nothing goes, the line is let go of; and while the owner thinks, at once, with nothing sent.
#[test]
fn a_line_let_go_of_while_the_owner_thinks_sends_nothing() {
    quick(Duration::from_secs(1), let_go_of_as_they_think);
}

/// How long the letting go took.
fn let_go_of_as_they_think() -> Duration {
    let one = One::paired();
    one.phone.connect().expect("a line");
    one.phone.closed();
    assert!(!one.phone.seen().connected);
    one.phone.connect().expect("a line");
    let (go, waits): (Sender<()>, _) = channel();
    *held(&one.keys.0.waits) = Some(waits);
    let sends = one.phone.clone();
    let sending = thread::spawn(move || sends.send(&start(), now(), ""));
    eventually("the prompt", || !one.shown().is_empty());
    // Another is not sent meanwhile, and says nothing over the first.
    assert!(one.phone.seen().busy && !one.phone.send(&stop(), now(), "") && one.phone.seen().note.is_none());
    let began = Instant::now();
    one.phone.disconnect();
    let took = began.elapsed();
    go.send(()).expect("a yes, too late");
    assert!(!sending.join().expect("answered"));
    let seen = one.phone.seen();
    assert!(!seen.connected && !seen.busy && one.applied() == 0);
    assert!(!one.phone.send(&stop(), now(), "") && one.note() == "Not connected to the desk.", "it is not taken back");
    // Opened anew while they think: the old line's end is not the new one's.
    one.phone.connect().expect("a line again");
    let (go, waits): (Sender<()>, _) = channel();
    *held(&one.keys.0.waits) = Some(waits);
    let sends = one.phone.clone();
    let asked = one.shown().len();
    let sending = thread::spawn(move || sends.send(&start(), now(), ""));
    eventually("the prompt", || one.shown().len() > asked);
    one.phone.connect().expect("a new line");
    go.send(()).expect("a yes, too late");
    assert!(!sending.join().expect("answered") && one.applied() == 0);
    assert!(one.phone.seen().connected && one.phone.send(&stop(), now(), ""), "{}", one.note());
    assert_eq!(held(&one.told.applied).drain(..).len(), 1);
    // And their no, when it was let go of before they said it.
    let (go, waits): (Sender<()>, _) = channel();
    *held(&one.keys.0.waits) = Some(waits);
    let sends = one.phone.clone();
    let asked = one.shown().len();
    let sending = thread::spawn(move || sends.send(&start(), now(), ""));
    eventually("the prompt", || one.shown().len() > asked);
    one.phone.disconnect();
    one.keys.0.yes.store(false, Ordering::SeqCst);
    go.send(()).expect("a no, too late");
    assert!(!sending.join().expect("answered"));
    one.keys.0.yes.store(true, Ordering::SeqCst);
    assert!(!one.phone.send(&stop(), now(), "") && one.note() == "Not connected to the desk.", "it is not taken back");
    one.phone.connect().expect("a line again");
    assert!(one.phone.send(&stop(), now(), ""));
    took
}

/// `aDeskPairedBeforeTheDoorReads`; and one that names its door is kept with it, and without it when it names none.
#[test]
fn a_desk_paired_before_the_door_reads() {
    let files = Kept::default();
    files.put(
        phone_remote::PATH,
        r#"{"address":"192.168.1.20","port":41000,"fingerprint":"ab","pairedAt":1760000000000}"#,
    );
    let desk = a_phone(&files).2.seen().desk.expect("it reads");
    assert_eq!((desk.door.as_str(), desk.port, desk.paired_at), ("", 41000, 1_760_000_000_000));
    // And one a later version wrote more of.
    files.put(phone_remote::PATH, r#"{"address":"192.168.1.20","port":41000,"fingerprint":"ab","later":[1]}"#);
    assert_eq!(a_phone(&files).2.seen().desk.map(|d| (d.port, d.paired_at)), Some((41000, 0)));
    files.put(phone_remote::PATH, "{");
    assert!(a_phone(&files).2.seen().desk.is_none());

    let one = One::paired();
    held(&one.told.feed).door = "wss://made-up.example/remote".into();
    one.phone.connect().expect("a line");
    let kept = || one.files.get(phone_remote::PATH).expect("kept");
    eventually("its door kept", || kept().contains(r#""door":"wss://made-up.example/remote""#));
    held(&one.told.feed).door = String::new();
    eventually("and let go of", || !kept().contains("door"));
}

// ---- The mail ----

#[derive(Default)]
struct Mailed {
    /// The files, for a desk that looks whether what it saw is written before it does anything.
    files: Option<Kept>,
    applied: Vec<(String, RemoteMessage)>,
    shown: Vec<(String, String)>,
    fails: bool,
}

impl mail_desk::Desk for Mailed {
    fn profiles(&self) -> Vec<String> {
        vec!["study".into()]
    }

    fn apply(&mut self, device: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        if let Some(files) = &self.files {
            let seen = files.get(remote_mail::SEEN).expect("written first");
            assert!(seen.contains(&device.fingerprint), "{seen}");
        }
        self.applied.push((device.name.clone(), message.clone()));
        if self.fails { Err("That question is no longer waiting.".into()) } else { Ok("Started.".into()) }
    }

    fn shown(&mut self) -> Vec<(String, String)> {
        self.shown.clone()
    }
}

/// A desk and a phone that share a folder and nothing else.
struct Mail {
    one: One,
    /// What both see. The desk's own, and the phone's own, are in it too, under names of theirs alone.
    folder: Kept,
}

impl Mail {
    fn new() -> Self {
        let one = One::paired();
        let folder = one.files.clone();
        folder.put(remote_devices::PATH, &remote_devices::write(&held(&one.told.devices)).expect("written"));
        Self { one, folder }
    }

    fn take(&self, desk: &mut Mailed, now: i64) -> Result<bool, String> {
        let who = self.one.who.clone();
        mail_desk::take(&self.folder, desk, move || Ok(Arc::new(Own(who))), now)
    }

    fn letters(&self) -> Vec<String> {
        self.folder.names().into_iter().filter(|n| n.starts_with("mail/") && !n.starts_with("mail/desk/")).collect()
    }
}

#[derive(Debug)]
struct Own(Arc<Identity>);

impl Signs for Own {
    fn certificate(&self) -> &[u8] {
        self.0.certificate()
    }

    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        self.0.sign(data)
    }
}

#[test]
fn a_letter_goes_through_sync_and_its_answer_comes_back() {
    let mail = Mail::new();
    let phone = &mail.one.phone;
    let mut desk = Mailed::default();
    let feed = RemoteFeed { profiles: vec![Profile { name: "study".into(), minutes: 30 }], ..RemoteFeed::default() };
    desk.shown = vec![(remote_mail::FEED.into(), remote_feed::encode(&feed).expect("a feed"))];
    assert_eq!(phone.synced(), Ok(None), "none was written yet");

    assert!(phone.send_by_sync(&start(), now(), ""), "{}", mail.one.note());
    // A stop too is signed: no line vouches for a file.
    assert!(phone.send_by_sync(&stop(), now(), ""));
    assert_eq!(mail.one.shown().len(), 2);
    assert_eq!(mail.one.shown()[1], "Send this to your desk through sync?");
    assert_eq!(mail.letters().len(), 2);

    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    let who: Vec<&str> = desk.applied.iter().map(|(who, _)| who.as_str()).collect();
    assert_eq!(
        (who, desk.applied[0].1.clone(), desk.applied[1].1.clone()),
        (vec!["A made-up phone"; 2], start(), stop())
    );
    let replies = phone.synced_replies();
    let said: Vec<_> = replies.iter().map(|r| (r.seq, r.done, r.said.as_str())).collect();
    assert_eq!(said, [(1, true, "Started."), (2, true, "Started.")]);
    assert_eq!(phone.synced().map(|f| f.map(|f| f.profiles[0].minutes)), Ok(Some(30)));

    // Seen again at the next sync: done once.
    assert_eq!(mail.take(&mut desk, now()), Ok(false));
    assert_eq!(desk.applied.len(), 2);
    // Even when what was seen is lost: what was answered is not done again to be answered twice.
    let answered = mail.folder.get(&remote_mail::replies(&print(&mail))).expect("answered");
    mail.folder.write(remote_mail::SEEN, None).expect("written");
    assert_eq!(mail.take(&mut desk, now()), Ok(false));
    assert_eq!((desk.applied.len(), mail.folder.get(&remote_mail::replies(&print(&mail)))), (2, Some(answered)));

    // The next letter clears those that were answered.
    desk.fails = true;
    assert!(phone.send_by_sync(&stop(), now(), ""));
    assert_eq!(mail.letters().len(), 1);
    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    let last = phone.synced_replies().pop().expect("a reply");
    assert_eq!((last.seq, last.done, last.said.as_str()), (3, false, "Not done: That question is no longer waiting."));

    // Busy while the owner thinks, as on a line.
    let (go, waits): (Sender<()>, _) = channel();
    *held(&mail.one.keys.0.waits) = Some(waits);
    let (sends, asked) = (phone.clone(), mail.one.shown().len());
    let sending = thread::spawn(move || sends.send_by_sync(&stop(), now(), ""));
    eventually("the prompt", || mail.one.shown().len() > asked);
    assert!(phone.seen().busy);
    go.send(()).expect("a yes");
    assert!(sending.join().expect("sent") && !phone.seen().busy);

    // A phone with no desk writes none.
    let (.., nobody) = a_phone(&Kept::default());
    assert!(!nobody.send_by_sync(&stop(), now(), ""));
    assert_eq!(nobody.seen().note.as_deref(), Some("This phone is not paired with a desk."));

    // A no at the prompt writes nothing.
    mail.one.keys.0.yes.store(false, Ordering::SeqCst);
    assert!(!phone.send_by_sync(&start(), now(), "") && mail.one.note() == "Not approved.");
    assert_eq!(mail.letters().len(), 1);
}

/// A Start that comes more than a day after it was signed begins nothing, and its phone is told why; whatever else it signed is held to
/// what stands on the desk by then (LATER 42).
#[test]
fn a_start_is_good_for_a_day() {
    const HOUR: i64 = 3_600_000;
    let mail = Mail::new();
    let phone = &mail.one.phone;
    let mut desk = Mailed::default();
    for (hours, message) in [(23, start()), (25, start()), (25, stop())] {
        assert!(phone.send_by_sync(&message, now() - hours * HOUR, ""));
    }
    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    let done: Vec<_> = desk.applied.into_iter().map(|(_, message)| message).collect();
    assert_eq!(done, [start(), stop()]);
    let late = "Refused: this Start was signed more than a day ago. Send it again if you still want it";
    assert_eq!(answers(&mail), [(1, true, "Started.".into()), (2, false, late.into()), (3, true, "Started.".into())]);
}

fn print(mail: &Mail) -> String {
    identity::fingerprint(mail.one.keys.tls().expect("paired").certificate())
}

/// The desk stopped between doing a letter and answering it: it is not done again.
#[test]
fn a_letter_is_seen_before_it_is_done() {
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    let mut desk = Mailed { files: Some(mail.folder.clone()), ..Mailed::default() };
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 1));
    mail.folder.write(&remote_mail::replies(&print(&mail)), None).expect("written");
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(false), 1));
}

/// A phone unpaired while the desk does its letters: the one under way is done, and none after it.
#[test]
fn a_phone_unpaired_meanwhile_has_no_more_of_its_letters_done() {
    struct Unpairs(Kept, usize);
    impl mail_desk::Desk for Unpairs {
        fn profiles(&self) -> Vec<String> {
            vec!["study".into()]
        }

        fn apply(&mut self, _: &RemoteDevice, _: &RemoteMessage) -> Result<String, String> {
            self.1 += 1;
            self.0.put(remote_devices::PATH, &remote_devices::write(&[]).expect("written"));
            Ok("Started.".into())
        }

        fn shown(&mut self) -> Vec<(String, String)> {
            Vec::new()
        }
    }
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), "") && mail.one.phone.send_by_sync(&stop(), now(), ""));
    let who = mail.one.who.clone();
    let mut desk = Unpairs(mail.folder.clone(), 0);
    let took = mail_desk::take(&mail.folder, &mut desk, move || Ok(Arc::new(Own(who))), now());
    assert_eq!((took, desk.1), (Ok(true), 1));
    let refused = "Refused: this phone is not paired with the desk".to_string();
    assert_eq!(answers(&mail), [(1, true, "Started.".into()), (2, false, refused)]);
}

/// The same phone paired anew meanwhile: its letters were signed with the key it had, and none more is done.
#[test]
fn a_phone_paired_anew_meanwhile_has_no_more_of_its_old_letters_done() {
    struct PairsAnew(Kept, usize);
    impl mail_desk::Desk for PairsAnew {
        fn profiles(&self) -> Vec<String> {
            vec!["study".into()]
        }

        fn apply(&mut self, device: &RemoteDevice, _: &RemoteMessage) -> Result<String, String> {
            self.1 += 1;
            let anew = RemoteDevice { approval_key: "another".into(), ..device.clone() };
            self.0.put(remote_devices::PATH, &remote_devices::write(&[anew]).expect("written"));
            // Said by the desk itself, it is no less not done.
            Ok("Not done: made up.".into())
        }

        fn shown(&mut self) -> Vec<(String, String)> {
            Vec::new()
        }
    }
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), "") && mail.one.phone.send_by_sync(&stop(), now(), ""));
    let who = mail.one.who.clone();
    let mut desk = PairsAnew(mail.folder.clone(), 0);
    let took = mail_desk::take(&mail.folder, &mut desk, move || Ok(Arc::new(Own(who))), now());
    assert_eq!((took, desk.1), (Ok(true), 1));
    let refused = "Refused: this phone is not paired with the desk".to_string();
    assert_eq!(answers(&mail), [(1, false, "Not done: made up.".into()), (2, false, refused)]);
}

/// Each answer of `mail`'s phone: its letter, whether it was done, and the words.
fn answers(mail: &Mail) -> Vec<(i64, bool, String)> {
    mail.one.phone.synced_replies().into_iter().map(|r| (r.seq, r.done, r.said)).collect()
}

/// A letter done whose answer could not be written: the answer is owed, said at the next sync, and nothing is done again.
#[test]
fn an_answer_that_could_not_be_written_is_said_at_the_next_sync() {
    let mail = Mail::new();
    let mut desk = Mailed {
        files: Some(mail.folder.clone()),
        shown: vec![("mail/desk/feed.json".into(), "{}".into())],
        ..Mailed::default()
    };
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    *held(&mail.folder.3) = "mail/desk/replies".into();
    assert_eq!(mail.take(&mut desk, now()), Err("mail/desk/replies is held.".into()));
    assert_eq!((desk.applied.len(), answers(&mail).len()), (1, 0));
    // Again with nothing new, and again with another letter: owed still.
    assert!(mail.take(&mut desk, now()).is_err());
    assert!(mail.one.phone.send_by_sync(&stop(), now(), ""));
    assert!(mail.take(&mut desk, now()).is_err());
    assert_eq!(desk.applied.len(), 2);
    held(&mail.folder.3).clear();
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 2));
    assert_eq!(answers(&mail), [(1, true, "Started.".into()), (2, true, "Started.".into())]);
    assert!(mail.folder.get("remote/mail-owed.json").is_none(), "nothing is owed any more");
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(false), 2));
}

/// The desk ended in the middle of a letter, or could write nothing more: the phone is told that it is not known.
#[test]
fn a_letter_cut_off_in_the_middle_is_said_to_be_not_known() {
    struct Ends(Kept);
    impl mail_desk::Desk for Ends {
        fn profiles(&self) -> Vec<String> {
            vec!["study".into()]
        }

        fn apply(&mut self, _: &RemoteDevice, _: &RemoteMessage) -> Result<String, String> {
            self.0.1.store(true, Ordering::SeqCst);
            Ok("Started.".into())
        }

        fn shown(&mut self) -> Vec<(String, String)> {
            Vec::new()
        }
    }
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    let who = mail.one.who.clone();
    let took = mail_desk::take(&mail.folder, &mut Ends(mail.folder.clone()), move || Ok(Arc::new(Own(who))), now());
    assert_eq!(took, Err("The disk is full.".into()));
    mail.folder.1.store(false, Ordering::SeqCst);
    let mut desk = Mailed::default();
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 0));
    let said = answers(&mail);
    assert!(matches!(&said[..], [(1, false, why)] if why.starts_with("Not known: ")), "{said:?}");
}

/// What is owed is written before a letter's number is: one whose number was not is done at the next sync, once.
#[test]
fn a_letter_whose_number_was_not_written_is_owed_nothing_and_is_done_later() {
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    *held(&mail.folder.3) = remote_mail::SEEN.into();
    let mut desk = Mailed::default();
    assert!(mail.take(&mut desk, now()).is_err() && desk.applied.is_empty());
    held(&mail.folder.3).clear();
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 1));
    assert_eq!(answers(&mail), [(1, true, "Started.".into())]);
    // Nor is anything done where what would be owed cannot be written.
    assert!(mail.one.phone.send_by_sync(&stop(), now(), ""));
    *held(&mail.folder.3) = "remote/mail-owed".into();
    assert!(mail.take(&mut desk, now()).is_err() && desk.applied.len() == 1);
}

/// One phone's answers that cannot be written hold up nobody else's letters.
#[test]
fn an_answer_owed_to_one_phone_holds_up_no_other() {
    let mail = Mail::new();
    let theirs = Kept::default();
    let (keys, _pocket, second) = a_phone(&theirs);
    second.pair(&mail.one.code(), "Another made-up phone", 1).expect("paired");
    mail.folder.put(remote_devices::PATH, &remote_devices::write(&held(&mail.one.told.devices)).expect("written"));
    assert!(mail.one.phone.send_by_sync(&stop(), now(), "") && second.send_by_sync(&start(), now(), ""));
    let own = identity::fingerprint(keys.tls().expect("paired").certificate());
    let at = remote_mail::path(&own, 1);
    mail.folder.put(&at, &theirs.get(&at).expect("written"));
    *held(&mail.folder.3) = remote_mail::replies(&print(&mail));
    let feed = "remote/feed.json".to_string();
    let mut desk = Mailed { shown: vec![(feed.clone(), "{}".into())], ..Mailed::default() };
    assert!(mail.take(&mut desk, now()).is_err());
    assert_eq!(desk.applied.len(), 2);
    assert!(mail.folder.get(&remote_mail::replies(&own)).is_some(), "the other's is written");
    assert!(mail.folder.get(&feed).is_some(), "and so is what both are shown");
    held(&mail.folder.3).clear();
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 2));
    assert_eq!(answers(&mail), [(1, true, "Started.".into())]);
}

/// Two phones of one desk: each has numbers, letters and answers of its own.
#[test]
fn each_phone_has_its_own_letters_and_its_own_answers() {
    let mail = Mail::new();
    let theirs = Kept::default();
    let (keys, _pocket, second) = a_phone(&theirs);
    second.pair(&mail.one.code(), "Another made-up phone", 1).expect("paired");
    mail.folder.put(remote_devices::PATH, &remote_devices::write(&held(&mail.one.told.devices)).expect("written"));
    let mut desk = Mailed::default();
    for _ in 0..3 {
        assert!(mail.one.phone.send_by_sync(&stop(), now(), ""));
        assert_eq!(mail.take(&mut desk, now()), Ok(true));
    }
    // The second's first, after the first's third.
    assert!(second.send_by_sync(&start(), now(), ""));
    let own = identity::fingerprint(keys.tls().expect("paired").certificate());
    let at = remote_mail::path(&own, 1);
    let letter = theirs.get(&at).expect("written");
    // In the first's folder it speaks for nobody, though it is well signed.
    let stray = remote_mail::path(&print(&mail), 4);
    mail.folder.put(&stray, &letter);
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(false), 3));
    mail.folder.write(&stray, None).expect("written");
    mail.folder.put(&at, &letter);
    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    let by: Vec<_> = desk.applied.iter().map(|(who, _)| who.as_str()).collect();
    assert_eq!(by, ["A made-up phone", "A made-up phone", "A made-up phone", "Another made-up phone"]);
    let replies = remote_mail::replies(&own);
    theirs.put(&replies, &mail.folder.get(&replies).expect("answered"));
    assert_eq!(second.synced_replies().iter().map(|r| r.seq).collect::<Vec<_>>(), [1]);
    assert_eq!(mail.one.phone.synced_replies().iter().map(|r| r.seq).collect::<Vec<_>>(), [1, 2, 3]);
}

/// A disk that takes nothing: no letter is done that was not first written down as seen, none is said to be sent, and no
/// desk is said to be paired.
#[test]
fn nothing_is_done_that_could_not_be_written_down() {
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    mail.folder.1.store(true, Ordering::SeqCst);
    let mut desk = Mailed::default();
    assert_eq!(mail.take(&mut desk, now()), Err("The disk is full.".into()));
    assert!(desk.applied.is_empty());
    assert!(!mail.one.phone.send_by_sync(&stop(), now(), "") && mail.one.note() == "The disk is full.");
    mail.folder.1.store(false, Ordering::SeqCst);
    // Nor by one that cannot read which were done already, nor from a phone that cannot read its last number.
    let unread = "What this app kept could not be read. Try again.";
    mail.folder.put(remote_mail::SEEN, "{}");
    *held(&mail.folder.2) = remote_mail::SEEN;
    assert_eq!(mail.take(&mut desk, now()), Err(unread.into()));
    assert_eq!(mail.folder.get(remote_mail::SEEN).as_deref(), Some("{}"));
    mail.one.files.put(remote_mail::SEQ, "7");
    *held(&mail.one.files.2) = remote_mail::SEQ;
    assert!(!mail.one.phone.send_by_sync(&stop(), now(), "") && mail.one.note() == unread);
    assert_eq!(mail.one.files.get(remote_mail::SEQ).as_deref(), Some("7"));
    *held(&mail.folder.2) = "";
    *held(&mail.one.files.2) = "";
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 1));

    let one = One::new();
    one.files.1.store(true, Ordering::SeqCst);
    assert_eq!(one.phone.pair(&one.code(), "x", 1), Err("The disk is full.".into()));
    assert!(one.phone.seen().desk.is_none() && held(&one.keys.0.keys).is_none());
}

/// Letters nobody should do: changed, another's, old, in another phone's folder, too long; and a phone that is let go.
#[test]
fn a_letter_that_is_not_the_phones_is_not_done() {
    let mail = Mail::new();
    let phone = &mail.one.phone;
    assert!(phone.send_by_sync(&start(), now(), ""));
    let at = mail.letters().pop().expect("a letter");
    let letter = mail.folder.get(&at).expect("written");
    let mut desk = Mailed::default();

    mail.folder.put(&at, &letter.replace("read the field", "read the feild"));
    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    assert!(desk.applied.is_empty());
    assert_eq!(
        phone.synced_replies().pop().map(|r| (r.done, r.said)),
        Some((false, "Refused: its signature is not this phone's".into()))
    );

    // Past any the phone writes: not read at all.
    let long = "x".repeat(remote_mail::LETTER_BYTES + 1);
    mail.folder.put(&at.replace("/1.json", "/2.json"), &long);
    // Nor one that is well signed, and made long after.
    let own = Mail::new();
    assert!(own.one.phone.send_by_sync(&start(), now(), ""));
    let its = own.letters().pop().expect("a letter");
    let short = own.folder.get(&its).expect("written");
    own.folder.put(&its, &format!("{short}{}", " ".repeat(remote_mail::LETTER_BYTES)));
    assert_eq!((own.take(&mut desk, now()), desk.applied.len()), (Ok(false), 0));
    own.folder.put(&its, &short);
    assert_eq!((own.take(&mut desk, now()), desk.applied.drain(..).len()), (Ok(true), 1));
    // Another's name on it.
    mail.folder.put(&at.replace("/1.json", "/3.json"), &letter.replace(&print(&mail), &"0".repeat(64)));
    assert_eq!(mail.take(&mut desk, now()), Ok(false));
    assert!(desk.applied.is_empty());

    // Old when it comes.
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now() - remote_mail::MAX_AGE_MS - 1000, ""));
    assert_eq!(mail.take(&mut desk, now()), Ok(true));
    assert!(desk.applied.is_empty());

    // Its phone let go of: nothing is even read, and nothing is written.
    let mail = Mail::new();
    assert!(mail.one.phone.send_by_sync(&start(), now(), ""));
    mail.folder.write(remote_devices::PATH, None).expect("written");
    let before = mail.folder.names();
    let asked = mail_desk::take(&mail.folder, &mut desk, || panic!("nobody is paired"), now());
    assert_eq!((asked, mail.folder.names()), (Ok(false), before));
}

/// What stands in the synced folder in the desk's name and is not the desk's.
#[test]
fn what_the_desk_did_not_seal_is_not_shown() {
    let mail = Mail::new();
    let (phone, folder) = (&mail.one.phone, &mail.folder);
    let feed = remote_feed::encode(&RemoteFeed::default()).expect("a feed");
    let path = remote_mail::FEED;
    let other = made();
    for planted in [
        feed.clone(),
        "{".into(),
        identity::seal(&*other, path, &feed).expect("sealed"),
        "x".repeat(SYNCED_MOST as usize + 1),
    ] {
        folder.put(path, &planted);
        assert_eq!(phone.synced(), Err(phone_remote::NOT_SEALED));
    }
    folder.put(path, &identity::seal(&*mail.one.who, path, &feed).expect("sealed"));
    assert_eq!(phone.synced(), Ok(Some(RemoteFeed::default())));

    // Replies planted for the desk to take for its own, so that a letter would never be done.
    let replies = remote_mail::replies(&print(&mail));
    let planted = remote_mail::write_replies(&[remote_mail::Reply { seq: 1, at: 1, done: true, said: "Kept.".into() }])
        .expect("words");
    for planted in [
        planted.clone(),
        identity::seal(&*other, &replies, &planted).expect("sealed"),
        "x".repeat(SYNCED_MOST as usize + 1),
    ] {
        folder.put(&replies, &planted);
        assert!(phone.synced_replies().is_empty());
    }
    assert!(phone.send_by_sync(&start(), now(), ""));
    let mut desk = Mailed::default();
    assert_eq!((mail.take(&mut desk, now()), desk.applied.len()), (Ok(true), 1));
    assert_eq!(phone.synced_replies().len(), 1);
}

/// What the owner's yes signs is always said to them: a message that wants one has words, and one that has none wants none.
#[test]
fn nothing_is_signed_that_the_owner_was_not_shown() {
    let all: Vec<RemoteMessage> = include_str!("../../../../fixtures/remote/messages.txt")
        .lines()
        .map(|text| remote_messages::decode(text).expect("a message"))
        .collect();
    assert!(all.iter().any(|m| remote_messages::approves(m).is_some()));
    for m in &all {
        let words = remote_messages::words(m, "A made-up phone", "");
        assert_eq!(remote_messages::approves(m).is_some(), words.is_some_and(|w| !w.is_empty()), "{m:?}");
    }
}

// ---- At rest ----

/// A place as Google Drive is one: it says of each file what is in it, by a mark.
#[derive(Default)]
struct Place(RefCell<BTreeMap<String, Vec<u8>>>);

impl SyncStore for Place {
    fn label(&self) -> String {
        "made up".into()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        let under = format!("{folder}/");
        Ok(self.0.borrow().keys().filter_map(|name| name.strip_prefix(&under)).map(String::from).collect())
    }
    fn stamps(&self, folder: &str) -> Result<Option<HashMap<String, String>>, SyncError> {
        let mark = |name: String| {
            let mark = sha256::hex(&self.0.borrow()[&format!("{folder}/{name}")]);
            (name, mark)
        };
        Ok(Some(self.list(folder)?.into_iter().map(mark).collect()))
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(self.0.borrow().get(name).cloned())
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        self.0.borrow_mut().insert(name.into(), bytes.to_vec());
        Ok(())
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.0.borrow_mut().remove(name);
        Ok(())
    }
}

/// A device that looks every twenty seconds, and syncs whole where another's list is another, or after three minutes.
struct Looks<'a> {
    id: &'static str,
    folder: Kept,
    place: &'a Place,
    known: ManifestCache,
    state: SyncState,
    others: Option<HashMap<String, String>>,
    full: i64,
    syncs: usize,
}

impl SyncLocal for Kept {
    fn snapshot(&self) -> Result<HashMap<String, LocalItem>, SyncError> {
        let mail = held(&self.0).clone().into_iter().filter(|(name, _)| name.starts_with("mail/"));
        Ok(mail.map(|(name, text)| (format!("ai/{name}"), LocalItem::of(text.into_bytes(), 0))).collect())
    }
    fn apply(&self, path: &str, bytes: Option<&[u8]>) -> Result<(), SyncError> {
        let text = bytes.map(|bytes| std::str::from_utf8(bytes).expect("words"));
        self.write(path.strip_prefix("ai/").expect("mail"), text).map_err(SyncError::Said)
    }
}

impl<'a> Looks<'a> {
    fn new(id: &'static str, folder: Kept, place: &'a Place) -> Self {
        let (known, state) = (ManifestCache::default(), SyncState::new(id));
        Self { id, folder, place, known, state, others: None, full: 0, syncs: 0 }
    }

    /// Whether it synced whole.
    fn looks(&mut self, now: i64) -> bool {
        self.looks_as(now, |_| ())
    }

    /// As [`Looks::looks`], for a desk that `tells` its phones before a look, and before a sync all it has to say.
    fn looks_as(&mut self, now: i64, mut tells: impl FnMut(bool)) -> bool {
        let others = || {
            let mut all = self.place.stamps(DEVICES).expect("asked").expect("marks");
            all.remove(&format!("{}.json", self.id));
            Some(all)
        };
        let left = |path: &str| self.state.items.0.iter().find(|(p, _)| p == path).and_then(|(_, v)| v.content());
        if now < self.full {
            let feed = format!("ai/{}", remote_mail::FEED);
            tells(left(&feed).is_some_and(|left| self.known.took_elsewhere(self.id, &feed, left)));
            let waits =
                self.folder.snapshot().expect("read").iter().any(|(path, item)| left(path) != Some(&*item.hash));
            if !waits && self.others == others() {
                return false;
            }
        }
        tells(true);
        let clock = || now;
        let engine =
            SyncEngine { store: self.place, local: &self.folder, device: self.id, device_name: self.id, clock: &clock };
        self.state = engine.run(&self.state, Some(&mut self.known)).expect("synced").0;
        (self.others, self.full) = (others(), now + 180_000);
        self.syncs += 1;
        true
    }
}

/// B1190: the desk writes what its phones are shown only where that says something else, so that sync comes to rest.
#[test]
fn an_hour_with_a_phone_paired_and_nothing_changed_is_quiet() {
    for state in ["", "paused", "running"] {
        let mail = Mail::new();
        let place = Place::default();
        let mut desk = Looks::new("d1desk", mail.folder.clone(), &place);
        let mut phone = Looks::new("d2phone", Kept::default(), &place);
        let mut seen = Mailed::default();
        let began = now();
        let mut oldest = 0;
        for tick in 0..180 {
            let now = began + tick * 20_000;
            if desk.looks(now) {
                // Its hour is another at each sync, as Heavy Swarm says it.
                let card = CampaignCard {
                    state: state.into(),
                    ..neue_core::kotlinx::constant(r#"{"id":"c1","name":"Study","deck":"d1","state":""}"#)
                };
                let swarm = SwarmFeed { at: now, campaigns: vec![card], ..SwarmFeed::default() };
                let feed = RemoteFeed { swarm: (!state.is_empty()).then_some(swarm), ..RemoteFeed::default() };
                let page = ("mail/desk/swarm/c1/page-0.json".to_string(), "[]".to_string());
                seen.shown = vec![(remote_mail::FEED.into(), remote_feed::encode(&feed).expect("a feed")), page];
                mail.take(&mut seen, now).expect("written");
            }
            phone.looks(now + 10_000);
            let Some(text) = phone.folder.get(remote_mail::FEED) else { continue };
            let words =
                identity::open_seal(Some(&text), remote_mail::FEED, &identity::fingerprint(mail.one.who.certificate()));
            let feed = remote_feed::decode(&words.expect("the desk's")).expect("a feed");
            oldest = oldest.max(now + 10_000 - feed.swarm.map_or(now, |swarm| swarm.at));
        }
        // A campaign that runs is told of again every quarter of an hour, and each time is two or three syncs more.
        let (most, files) = if state == "running" { (36, 9) } else { (25, 5) };
        assert!(
            (20..=most).contains(&desk.syncs) && (20..=most).contains(&phone.syncs),
            "{state}: {} {}",
            desk.syncs,
            phone.syncs
        );
        assert!(place.0.borrow().len() <= files, "{state}: {} files", place.0.borrow().len());
        assert!(
            state != "running" || oldest < 25 * 60_000,
            "a phone believes one that runs for half an hour: {oldest}"
        );
    }
}

/// What changed is written, and what stands there in the desk's name and is not the desk's is put right.
#[test]
fn a_feed_that_says_something_else_is_written() {
    let mail = Mail::new();
    let mut desk = Mailed::default();
    let mut says = |deck: &str| {
        let feed = RemoteFeed { deck_name: deck.into(), ..RemoteFeed::default() };
        desk.shown = vec![(remote_mail::FEED.into(), remote_feed::encode(&feed).expect("a feed"))];
        mail.take(&mut desk, now()).expect("taken");
        mail.folder.get(remote_mail::FEED).expect("written")
    };
    let first = says("Fern");
    assert_eq!(says("Fern"), first);
    let second = says("Moss");
    let shown = || mail.one.phone.synced().expect("the desk's").expect("one").deck_name;
    assert!(second != first && shown() == "Moss");
    for other in ["{}", &second[..second.len() / 2], &second.replace("Moss", "Reed")] {
        mail.folder.put(remote_mail::FEED, other);
        says("Moss");
        assert_eq!(shown(), "Moss");
    }
    // The very words the desk would write, sealed by another's key, and under the desk's own certificate: its phones refuse both.
    let print = identity::fingerprint(mail.one.who.certificate());
    let words = identity::open_seal(Some(&second), remote_mail::FEED, &print).expect("the desk's");
    let another = Identity::make("Another", now()).expect("made");
    let forged = identity::seal(&another, remote_mail::FEED, &words).expect("sealed");
    let own = remote_mail::read_sealed(Some(&second)).expect("sealed");
    let under = remote_mail::Sealed { cert: own.cert, ..remote_mail::read_sealed(Some(&forged)).expect("sealed") };
    for other in [forged, remote_mail::write_sealed(&under).expect("written")] {
        mail.folder.put(remote_mail::FEED, &other);
        assert_ne!(says("Moss"), other, "written over");
        assert_eq!(shown(), "Moss");
    }
}

/// An hour of a crew that says something else at every look: with its phone shut that calls no sync, though an end does at once; with
/// the phone open it is shown as it goes. It was 180 whole syncs with the phone shut.
#[test]
fn a_crew_at_work_calls_no_sync_unless_a_phone_looks() {
    let mail = Mail::new();
    let place = Place::default();
    let mut desk = Looks::new("d1desk", mail.folder.clone(), &place);
    let mut phone = Looks::new("d2phone", Kept::default(), &place);
    let mut shows = Mailed::default();
    let print = identity::fingerprint(mail.one.who.certificate());
    let began = now();
    let state = |tick: i64| if tick % 100 < 50 { "running" } else { "done" };
    let task = |text: &str| {
        let words = identity::open_seal(Some(text), remote_mail::FEED, &print).expect("the desk's");
        remote_feed::decode(&words).expect("a feed").crews[0].tasks[0].clone()
    };
    let mut syncs = [0, 0];
    for tick in 0..360 {
        let now = began + tick * 20_000;
        // Open once, shut for an hour, and open for one.
        let open = tick == 0 || tick >= 180;
        let feed = format!(
            r#"{{"crews":[{{"conversation":"s1","title":"","tasks":[{{"id":"t1","role":"worker","state":"{}","progress":"Step {tick}"}}]}}]}}"#,
            state(tick)
        );
        shows.shown = vec![(remote_mail::FEED.into(), feed)];
        let tells = |whole| mail_desk::show(&mail.folder, &mut shows, &*mail.one.who, now, whole).expect("written");
        if desk.looks_as(now, tells) {
            mail.take(&mut shows, now).expect("written");
            syncs[usize::from(tick >= 180)] += 1;
        }
        if open {
            phone.looks(now + 10_000);
            let there = task(&phone.folder.get(remote_mail::FEED).expect("there")).progress;
            assert!((180..185).contains(&tick) || there == format!("Step {tick}"), "{tick}: {there}");
        } else if tick % 50 == 0 {
            // An end, and a beginning, are at the place at once.
            let there = place.0.borrow().values().filter_map(|b| std::str::from_utf8(b).ok()).any(|text| {
                remote_mail::read_sealed(Some(text)).is_some() && task(text).progress == format!("Step {tick}")
            });
            assert!(there, "{tick}");
        }
    }
    assert!((18..=28).contains(&syncs[0]), "{syncs:?}");
    println!("whole syncs in an hour of a crew: {} with the phone shut, {} with it open", syncs[0], syncs[1]);
}

/// At rest nothing but the desk itself says that a question waits: its phone has it at its next look all the same.
#[test]
fn what_is_new_at_a_quiet_moment_is_on_the_phone_within_a_minute() {
    let mail = Mail::new();
    let place = Place::default();
    let mut desk = Looks::new("d1desk", mail.folder.clone(), &place);
    let mut phone = Looks::new("d2phone", Kept::default(), &place);
    let mut shows = Mailed::default();
    let began = now();
    for tick in 0..90 {
        let now = began + tick * 20_000;
        let named = format!("Deck {}", (tick + 2) / 9);
        let feed = RemoteFeed { deck_name: named.clone(), ..RemoteFeed::default() };
        shows.shown = vec![(remote_mail::FEED.into(), remote_feed::encode(&feed).expect("a feed"))];
        // As the door does before each look (`RemoteDoor::tells`).
        let tells = |whole| mail_desk::show(&mail.folder, &mut shows, &*mail.one.who, now, whole).expect("written");
        if desk.looks_as(now, tells) {
            mail.take(&mut shows, now).expect("written");
        }
        phone.looks(now + 10_000);
        let text = phone.folder.get(remote_mail::FEED).expect("there");
        let print = identity::fingerprint(mail.one.who.certificate());
        let words = identity::open_seal(Some(&text), remote_mail::FEED, &print).expect("the desk's");
        assert_eq!(remote_feed::decode(&words).expect("a feed").deck_name, named, "{tick}");
    }
}
