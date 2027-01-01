//! The phone remote attacked: a desk and a phone, each a process of its own and each the app's own code, and between them a
//! third on the same Wi-Fi that has everything but the keys. It reads, keeps, holds, cuts, alters and plays again what
//! passes ([`Between`]), sees a pairing code over a shoulder, and once has the phone's connection without its owner's
//! approval key. Each test says what it may not do. Every name, word and key is made up.
#![allow(clippy::disallowed_types)] // The third's own sockets, and the two processes it stands between.

use std::collections::BTreeMap;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::remote::Files;
use neue_ai::remote::desk::{App, Live, OpenDeck, Swarm, Waiting};
use neue_ai::remote::phone_remote::{Keys, Phone, PhoneRemote};
use neue_ai::remote::remote_door::{Around, RemoteDoor};
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::crew::schedules::Schedule;
use neue_core::ai::remote::approval_key_plan::ApprovalKeyPlan;
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_notices::Notice;
use neue_core::ai::remote::remote_pairing::{self, Code};
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
/// By which this file's own program knows that it is the desk or the phone, and not the tests.
const ROLE: &str = "NEUE_REMOTE_ATTACKED";
const LONGEST: Duration = Duration::from_secs(20);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as i64
}

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().expect("mine")
}

fn eventually(what: &str, so: impl Fn() -> bool) {
    let until = Instant::now() + LONGEST;
    while !so() {
        assert!(Instant::now() < until, "not in time: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

/// `of`, tried again up to five times where it did not come `so`: the desk keeps few places for one address's strangers, and on a
/// busy computer it has not let go yet of those before, who are all of this one.
fn again<T>(of: impl Fn() -> T, so: impl Fn(&T) -> bool) -> T {
    for _ in 0..4 {
        let came = of();
        if so(&came) {
            return came;
        }
        thread::sleep(Duration::from_millis(200));
    }
    of()
}

fn made() -> Arc<Identity> {
    Arc::new(Identity::make("made up", now()).expect("made"))
}

fn print(who: &Identity) -> String {
    identity::fingerprint(who.certificate())
}

// ---- The two processes ----

/// What is asked of a process, a line each; it answers each with one.
fn asked(mut does: impl FnMut(&str, &str) -> String) {
    for line in io::stdin().lines() {
        let line = line.expect("words");
        let (what, rest) = line.split_once(' ').unwrap_or((&line, ""));
        // The test's own harness writes lines too: these are known by their mark.
        println!("\n=> {}", does(what, rest).replace('\n', "\u{b6}"));
    }
}

#[derive(Default)]
struct Kept(Mutex<BTreeMap<String, String>>);

impl Files for Kept {
    fn read(&self, path: &str) -> Option<String> {
        held(&self.0).get(path).cloned()
    }

    fn write(&self, path: &str, text: Option<&str>) -> Result<(), String> {
        match text {
            Some(text) => drop(held(&self.0).insert(path.to_string(), text.to_string())),
            None => drop(held(&self.0).remove(path)),
        }
        Ok(())
    }

    fn size(&self, path: &str) -> Option<u64> {
        held(&self.0).get(path).map(|t| t.len() as u64)
    }

    fn list(&self, folder: &str) -> Vec<String> {
        let under = format!("{folder}/");
        held(&self.0).keys().filter_map(|n| n.strip_prefix(&under)).map(String::from).collect()
    }
}

/// The app at the desk: a question and two changes wait, and what is done is kept in words.
#[derive(Default)]
struct Desk {
    did: Mutex<Vec<String>>,
    asks: Mutex<String>,
    log: Mutex<Vec<String>>,
    later: AtomicI64,
}

impl Desk {
    fn does(&self, what: String) {
        held(&self.did).push(what);
    }
}

impl App for Desk {
    fn ai_on(&self) -> bool {
        true
    }

    fn crews(&self) -> Vec<Live> {
        vec![Live { conversation: "s1".into(), title: None, crew: neue_core::ai::crew::crew_fold::fold(&[], true) }]
    }

    fn waiting(&self) -> Vec<Waiting> {
        let title = held(&self.asks).clone();
        vec![Waiting {
            conversation: "s1".into(),
            id: "q1".into(),
            who: "a scout".into(),
            title,
            detail: String::new(),
            cut: 0,
        }]
    }

    fn reply(&self, question: &str, yes: bool) {
        self.does(format!("reply {question} {yes}"));
    }

    fn schedules(&self) -> Vec<(Schedule, bool)> {
        Vec::new()
    }

    fn pause(&self, _: &str, _: bool) -> Result<(), String> {
        Err("none".into())
    }

    fn confirm(&self, _: &str, _: &str) -> Result<(), String> {
        Err("none".into())
    }

    fn deck(&self) -> Option<OpenDeck> {
        Some(OpenDeck { id: "d1".into(), name: "A made-up deck".into(), web: None })
    }

    fn address(&self) -> String {
        String::new()
    }

    fn stop(&self, conversation: &str) {
        self.does(format!("stop {conversation}"));
    }

    fn cancel(&self, conversation: &str, task: &str) {
        self.does(format!("cancel {conversation} {task}"));
    }

    fn start(&self, brief: &str, _: &RunProfile) -> Result<(), String> {
        self.does(format!("start {brief}"));
        Ok(())
    }

    fn reviews(&self, conversation: &str) -> Vec<CrewWrite> {
        let draft = |n: i32, words: &str| {
            let words = format!(
                r#"{{"n":{n},"at":1,"task":"t1","role":"worker","tool":"a","resource":"b","path":"p","kind":"file","words":"{words}"}}"#
            );
            neue_core::kotlinx::decode(&words, &neue_core::kotlinx::Config::DEFAULT).expect("a change")
        };
        if conversation == "s1" { vec![draft(1, "A small draft"), draft(2, "Another draft")] } else { Vec::new() }
    }

    fn keep(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.does(format!("keep {conversation} {n}"));
        Ok(())
    }

    fn undo(&self, conversation: &str, n: i32) -> Result<(), String> {
        self.does(format!("undo {conversation} {n}"));
        Ok(())
    }

    fn tap(&self, _: &str, _: &str, _: &str) -> bool {
        false
    }

    fn asks(&self) -> Vec<neue_core::ai::remote::remote_feed::Ask> {
        Vec::new()
    }

    fn decide(&self, _: &neue_core::ai::remote::remote_messages::Decide, _: &str) -> Result<String, String> {
        Err("none".to_string())
    }

    fn swarm(&self) -> Option<&dyn Swarm> {
        None
    }
}

struct Room(Arc<Desk>, Arc<Identity>);

impl Around for Room {
    fn addresses(&self) -> Vec<(String, IpAddr)> {
        vec![("this computer".into(), HERE)]
    }

    fn identity(&self) -> Result<Arc<dyn Signs>, String> {
        Ok(self.1.clone())
    }

    fn log(&self, line: &str) {
        held(&self.0.log).push(line.to_string());
    }

    fn now(&self) -> i64 {
        now() + self.0.later.load(Ordering::SeqCst)
    }
}

fn as_the_desk() {
    let desk = Arc::<Desk>::default();
    *held(&desk.asks) = "Read one made-up page?".into();
    let door = RemoteDoor::new(desk.clone(), Arc::<Kept>::default(), Arc::new(Room(desk.clone(), made())));
    door.open().expect("open");
    asked(|what, rest| match what {
        "code" => door.pairing_code().unwrap_or_else(|why| why),
        "left" => door.window_left().to_string(),
        "phones" => door.devices().iter().map(|d| d.name.clone()).collect::<Vec<_>>().join(","),
        "unpair" => door
            .devices()
            .iter()
            .find(|d| d.name == rest)
            .map_or("none".into(), |d| door.revoke(&d.fingerprint).err().unwrap_or_default()),
        "did" => held(&desk.did).join(";"),
        "asks" => std::mem::replace(&mut *held(&desk.asks), rest.to_string()),
        "later" => {
            desk.later.store(rest.parse().expect("a time"), Ordering::SeqCst);
            String::new()
        }
        "log" => held(&desk.log).join(";"),
        other => panic!("{other}?"),
    });
}

/// Who a phone is to its desk, and the key its owner approves with.
type Pair = (Arc<Identity>, Arc<Identity>);
/// What passed each way, a connection each.
type Passed = Vec<(Vec<u8>, Vec<u8>)>;

/// The phone's keys, and its owner, who says yes to whatever its prompt shows and keeps the words.
#[derive(Clone, Default)]
struct Owner(Arc<Mutex<Option<Pair>>>, Arc<Mutex<Vec<String>>>);

impl Keys for Owner {
    fn plan(&self) -> (ApprovalKeyPlan, Option<&'static str>) {
        (ApprovalKeyPlan::PerUseAny, None)
    }

    fn make(&self) -> Result<(), String> {
        *held(&self.0) = Some((made(), made()));
        Ok(())
    }

    fn approval_public(&self) -> Option<Vec<u8>> {
        held(&self.0).as_ref().and_then(|k| k.1.public().ok())
    }

    fn tls(&self) -> Option<Arc<dyn Signs>> {
        held(&self.0).as_ref().map(|k| k.0.clone() as Arc<dyn Signs>)
    }

    fn sign(&self, words: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        held(&self.1).push(words.to_string());
        held(&self.0).as_ref().expect("paired").1.sign(data)
    }

    fn forget(&self) {
        *held(&self.0) = None;
    }
}

struct Pocket;

impl Phone for Pocket {
    fn notice(&self, _: &Notice) {}

    fn keep_awake(&self, _: Option<(&str, &str)>) {}

    fn changed(&self) {}
}

fn as_the_phone() {
    let owner = Owner::default();
    let files = Box::<Kept>::default();
    let phone = PhoneRemote::new(Box::new(owner.clone()), files, Box::new(Pocket), Box::new(|| "Ai".to_string()));
    let said = |r: Result<(), String>| r.map_or_else(|why| format!("no: {why}"), |()| "yes".to_string());
    asked(|what, rest| match what {
        "pair" => said(phone.pair(rest, "The person's phone", now())),
        "connect" => said(phone.connect()),
        "feed" => {
            eventually("a feed", || phone.seen().feed.is_some());
            let feed = phone.seen().feed.expect("there");
            format!(
                "{} {}",
                feed.questions[0].print,
                feed.reviews.iter().map(|r| &*r.print).collect::<Vec<_>>().join(" ")
            )
        }
        "send" => {
            let done = phone.send(&remote_messages::decode(rest).expect("a message"), now(), "what was shown");
            format!("{done}: {}", phone.seen().note.unwrap_or_default())
        }
        "shown" => held(&owner.1).join(";"),
        other => panic!("{other}?"),
    });
}

/// Not a test of its own: the desk, or the phone, when this program is started as one.
#[test]
fn one_of_the_two() {
    match std::env::var(ROLE).as_deref() {
        Ok("desk") => as_the_desk(),
        Ok("phone") => as_the_phone(),
        _ => {}
    }
}

/// One of the two processes. It ends with the test.
struct Process(Child, Mutex<(ChildStdin, Receiver<String>)>);

impl Process {
    fn begin(role: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().expect("this program"))
            .args(["--exact", "one_of_the_two", "--nocapture", "--test-threads=1"])
            .env(ROLE, role)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("started");
        let (to, answers) = channel();
        let said = BufReader::new(child.stdout.take().expect("its words"));
        thread::spawn(move || {
            for line in said.lines().map_while(Result::ok) {
                if let Some(answer) = line.strip_prefix("=> ") {
                    let _ = to.send(answer.replace('\u{b6}', "\n"));
                }
            }
        });
        let asks = child.stdin.take().expect("its ear");
        Self(child, Mutex::new((asks, answers)))
    }

    fn ask(&self, what: &str) -> String {
        self.begins(what);
        self.answer()
    }

    /// Asked, and not waited for.
    fn begins(&self, what: &str) {
        writeln!(held(&self.1).0, "{what}").expect("asked");
    }

    fn answer(&self) -> String {
        held(&self.1).1.recv_timeout(LONGEST * 2).expect("an answer")
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

// ---- The third ----

/// What the third does with what the phone says, from when it is told to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    /// Passes it on.
    Passes,
    /// Keeps it back until it is told to pass it on.
    Holds,
    /// Changes one bit of it.
    Alters,
    /// Says it twice.
    Twice,
    /// Passes half of it on, and ends.
    Halves,
    /// Drops what comes first, and passes on what comes after.
    Skips,
}

/// The third, between the phone and the desk: a phone that calls `port` reaches the desk through it.
struct Between {
    port: u16,
    does: Arc<Mutex<Does>>,
    /// What passed, each way, connection by connection.
    heard: Arc<Mutex<Passed>>,
}

impl Between {
    fn stands(desk: u16) -> Self {
        let door = TcpListener::bind((HERE, 0)).expect("a port");
        let port = door.local_addr().expect("its address").port();
        let (does, heard) = (Arc::new(Mutex::new(Does::Passes)), Arc::<Mutex<Passed>>::default());
        let (its, all) = (Arc::clone(&does), Arc::clone(&heard));
        thread::spawn(move || {
            for phone in door.incoming().map_while(Result::ok) {
                let Ok(desk) = TcpStream::connect((HERE, desk)) else { return };
                let at = {
                    let mut all = held(&all);
                    all.push((Vec::new(), Vec::new()));
                    all.len() - 1
                };
                let (phones, desks) = (phone.try_clone().expect("one"), desk.try_clone().expect("one"));
                let (its, own, theirs) = (Arc::clone(&its), Arc::clone(&all), Arc::clone(&all));
                thread::spawn(move || goes(phone, desk, &its, &|b| held(&own)[at].0.extend(b)));
                let passes = Mutex::new(Does::Passes);
                thread::spawn(move || goes(desks, phones, &passes, &|b| held(&theirs)[at].1.extend(b)));
            }
        });
        Self { port, does, heard }
    }

    fn told(&self, does: Does) {
        *held(&self.does) = does;
    }

    /// How much the phones said by now.
    fn length(&self) -> usize {
        held(&self.heard).iter().map(|(said, _)| said.len()).sum()
    }
}

/// One way of a connection, as the third passes it on.
fn goes(mut from: TcpStream, mut to: TcpStream, does: &Mutex<Does>, heard: &dyn Fn(&[u8])) {
    let mut chunk = [0; 16 * 1024];
    while let Ok(n @ 1..) = from.read(&mut chunk) {
        heard(&chunk[..n]);
        let now = *held(does);
        let said = match now {
            Does::Passes => to.write_all(&chunk[..n]),
            Does::Holds => {
                while *held(does) == Does::Holds {
                    thread::sleep(Duration::from_millis(5));
                }
                to.write_all(&chunk[..n])
            }
            Does::Alters => {
                chunk[n / 2] ^= 1;
                to.write_all(&chunk[..n])
            }
            Does::Twice => to.write_all(&chunk[..n]).and_then(|()| to.write_all(&chunk[..n])),
            Does::Halves => {
                let _ = to.write_all(&chunk[..n / 2]);
                break;
            }
            Does::Skips => {
                *held(does) = Does::Passes;
                Ok(())
            }
        };
        if said.is_err() {
            break;
        }
    }
    let _ = (from.shutdown(Shutdown::Both), to.shutdown(Shutdown::Both));
}

/// A desk, the person's phone, and the third between them.
struct All {
    desk: Process,
    phone: Process,
    third: Between,
}

impl All {
    /// None paired yet.
    fn met() -> (Self, Code) {
        let desk = Process::begin("desk");
        let code = remote_pairing::read(&desk.ask("code")).expect("a code");
        let third = Between::stands(u16::try_from(code.port).expect("a port"));
        (Self { desk, phone: Process::begin("phone"), third }, code)
    }

    fn new() -> (Self, Code) {
        let (all, code) = Self::met();
        assert_eq!(all.pairs(&code), "yes");
        all.connects();
        (all, code)
    }

    /// The person's phone on its line, and answered there: its handshake is all behind it, and nothing of it is still to pass.
    fn connects(&self) {
        assert_eq!(self.phone.ask("connect"), "yes");
        let none = r#"send {"type":"review","conversation":"s1","change":"9","keep":true,"print":"p"}"#;
        let said = self.phone.ask(none);
        assert!(said.contains("not in this swarm's review"), "{said}");
    }

    /// The person's phone reads `code`, and is led to the third.
    fn pairs(&self, code: &Code) -> String {
        let code = remote_pairing::qr("127.0.0.1", i32::from(self.third.port), &code.secret, &code.desk_fingerprint);
        self.phone.ask(&format!("pair {code}"))
    }

    fn did(&self) -> String {
        self.desk.ask("did")
    }
}

fn start(brief: &str) -> String {
    format!(r#"send {{"type":"start","profile":"study","brief":"{brief}","minutes":30,"deck":"d1"}}"#)
}

/// A phone of the third's own, that has seen a code.
struct Thief {
    who: Arc<Identity>,
    approval: Arc<Identity>,
}

impl Thief {
    fn new() -> Self {
        Self { who: made(), approval: made() }
    }

    fn pairs(&self, code: &Code, name: &str) -> Result<(), String> {
        let tls = identity::phone_end(self.who.clone(), &code.desk_fingerprint).expect("a phone");
        let public = self.approval.public().expect("a key");
        phone_link::pair(code, &Arc::new(tls), name, &print(&self.who), &public)
    }

    fn line(&self, code: &Code) -> Result<PhoneLink, String> {
        let tls = identity::phone_end(self.who.clone(), &code.desk_fingerprint).expect("a phone");
        PhoneLink::open(&code.address, u16::try_from(code.port).expect("a port"), &Arc::new(tls), Box::new(|_| {}))
    }

    /// `message` said on `line`, signed by the thief's own key.
    fn says(&self, line: &mut PhoneLink, message: &str) -> Result<String, String> {
        let message: RemoteMessage = remote_messages::decode(message).expect("a message");
        let reply = line.send(&message, now(), &mut |data| self.approval.sign(data))?;
        Ok(reply.refused.or(reply.ok).unwrap_or_default())
    }
}

/// What passes between them is read by nobody, and played again it opens nothing: neither the pairing nor a grant.
#[test]
fn what_passed_tells_nothing_and_opens_nothing_again() {
    let (all, code) = All::new();
    assert_eq!(all.phone.ask(&start("a made-up brief")), "true: Started under 'study', for 30 minutes.");
    assert_eq!(all.did(), "start a made-up brief");
    let heard = held(&all.third.heard).clone();
    let whole: Vec<u8> = heard.iter().flat_map(|(said, answered)| [&said[..], answered].concat()).collect();
    assert!(whole.len() > 2_000);
    let finds = |words: &str| whole.windows(words.len()).any(|w| w == words.as_bytes());
    for words in ["made-up", "The person's phone", "study", "nonce", "approval", "paired"] {
        assert!(!finds(words), "{words} was read on the way");
    }
    all.desk.ask("code");
    for (said, _) in &heard {
        let mut again = TcpStream::connect((HERE, u16::try_from(code.port).expect("a port"))).expect("there");
        again.set_read_timeout(Some(LONGEST)).expect("a time");
        again.write_all(said).expect("said");
        // Hung up on, in the handshake: what it could show for itself was for the first one's random numbers alone.
        let _ = again.read_to_end(&mut Vec::new());
    }
    assert_eq!((&*all.did(), &*all.desk.ask("phones")), ("start a made-up brief", "The person's phone"));
}

/// Altered, said twice, cut short or with a piece left out, a grant is not done at all, and the phone never says that it was.
#[test]
fn what_is_changed_on_its_way_is_never_done() {
    let (all, _) = All::new();
    for does in [Does::Alters, Does::Halves, Does::Skips] {
        all.third.told(does);
        let said = all.phone.ask(&start("never"));
        assert!(said.starts_with("false: "), "{does:?}: {said}");
        all.third.told(Does::Passes);
        all.connects();
    }
    assert_eq!(all.did(), "");
    // Said twice on the way, it is done once at most: the second is no words of this line's, and ends it.
    all.third.told(Does::Twice);
    all.phone.ask(&start("once"));
    all.third.told(Does::Passes);
    let did = all.did();
    assert!(did.is_empty() || did == "start once", "{did}");
}

/// A grant held back on its way: past two minutes it is not done, and its owner is never told it was. A phone let go of
/// meanwhile does nothing by what it said before.
#[test]
fn a_grant_that_comes_late_is_not_done() {
    let (all, _) = All::new();
    let held_back = |then: &dyn Fn()| {
        all.third.told(Does::Holds);
        let before = all.third.length();
        all.phone.begins(&start("late"));
        eventually("said", || all.third.length() > before);
        then();
        all.third.told(Does::Passes);
        all.phone.answer()
    };
    let said = held_back(&|| drop(all.desk.ask("later 121000")));
    assert!(said.contains("refused") && said.contains("two minutes"), "{said}");
    all.desk.ask("later 0");
    let said = held_back(&|| assert_eq!(all.desk.ask("unpair The person's phone"), ""));
    assert_eq!(said, format!("false: {}", remote_messages::NOT_KNOWN));
    assert_eq!((&*all.did(), &*all.desk.ask("phones")), ("", ""));
    // Let go of, it does not come back: it hears so at its first word, if not before.
    all.phone.ask("connect");
    assert!(all.phone.ask(&start("after")).starts_with("false: "));
    assert_eq!(all.did(), "");
}

/// The question changed at the desk while the phone's yes to the one before it was on its way.
#[test]
fn a_yes_that_comes_after_its_question_changed_is_to_neither() {
    let (all, _) = All::new();
    let feed = all.phone.ask("feed");
    let print = feed.split(' ').next().expect("a print").to_string();
    let yes =
        format!(r#"send {{"type":"answer","conversation":"s1","question":"q1","reply":"yes","print":"{print}"}}"#);
    all.third.told(Does::Holds);
    let before = all.third.length();
    all.phone.begins(&yes);
    eventually("said", || all.third.length() > before);
    all.desk.ask("asks Read every made-up page?");
    all.third.told(Does::Passes);
    assert!(all.phone.answer().contains("not the one your phone showed"));
    all.desk.ask("asks Read one made-up page?");
    assert_eq!((&*all.phone.ask(&yes), &*all.did()), ("true: Allowed.", "reply q1 true"));
}

/// A code seen over a shoulder is good for whoever is first, and for one: the person's own phone then hears that it is not
/// paired, and the desk shows the other's name to be let go of. After that nothing of its is good.
#[test]
fn a_code_seen_over_a_shoulder_pairs_one_phone_and_the_person_sees_it() {
    let (all, code) = All::met();
    let thief = Thief::new();
    assert_eq!(thief.pairs(&code, "Somebody's phone"), Ok(()));
    assert_eq!(
        all.pairs(&code),
        format!("no: {}", remote_pairing::NOT_TAKEN),
        "the person's phone is told where to look"
    );
    assert!(all.phone.ask("connect").starts_with("no: "));
    assert!(Thief::new().pairs(&code, "A third").is_err(), "nor is it good again");
    assert_eq!((&*all.desk.ask("phones"), &*all.desk.ask("left")), ("Somebody's phone", "0"));
    assert!(all.desk.ask("log").contains("a phone was paired"));
    let mut line = again(|| thief.line(&code), Result::is_ok).expect("its line");
    // A new code is another secret: the one that was seen says nothing to it.
    let fresh = remote_pairing::read(&all.desk.ask("code")).expect("a code");
    assert_ne!(fresh.secret, code.secret);
    let proof = |said: &Result<(), String>| said.as_ref().is_err_and(|why| why.contains("proof"));
    assert!(proof(&again(|| Thief::new().pairs(&code, "A third"), proof)));
    assert_eq!(again(|| all.pairs(&fresh), |said| said == "yes"), "yes");
    assert_eq!(all.desk.ask("phones"), "Somebody's phone,The person's phone");
    assert_eq!(all.desk.ask("unpair Somebody's phone"), "");
    let stop = r#"{"type":"stop","conversation":"s1"}"#;
    assert!(thief.says(&mut line, stop).is_err(), "its line is cut");
    assert!(thief.line(&code).and_then(|mut line| thief.says(&mut line, stop)).is_err(), "and no other is had");
    assert_eq!((&*all.did(), &*all.desk.ask("phones")), ("", "The person's phone"));
}

/// Many phones with one code in the same moment: one of them is paired.
#[test]
fn of_many_phones_at_once_one_is_paired() {
    let desk = Process::begin("desk");
    for round in 0..4 {
        let code = Arc::new(remote_pairing::read(&desk.ask("code")).expect("a code"));
        let all: Vec<_> = (0..2)
            .map(|i| {
                let (code, thief) = (Arc::clone(&code), Thief::new());
                thread::spawn(move || thief.pairs(&code, &format!("{round}{i}")).is_ok())
            })
            .collect();
        let paired = all.into_iter().map(|t| t.join().expect("over")).filter(|paired| *paired).count();
        assert_eq!(paired, 1);
        assert_eq!(desk.ask("phones").split(',').count(), round + 1);
    }
}

/// A code is good for ten minutes by the desk's clock.
#[test]
fn a_code_read_late_pairs_nobody() {
    let (all, code) = All::met();
    all.desk.ask("later 600001");
    assert!(all.pairs(&code).starts_with("no: ") && Thief::new().pairs(&code, "Late").is_err());
    assert_eq!((&*all.desk.ask("phones"), &*all.desk.ask("left")), ("", "0"));
}

/// The phone's connection in another's hands, without its owner's approval key: it may stop what runs and read what the phone is
/// shown, and grants nothing, though it plays the owner's own yes again or puts it to another change.
#[test]
fn a_phones_line_without_its_owners_key_grants_nothing() {
    let desk = Process::begin("desk");
    let code = remote_pairing::read(&desk.ask("code")).expect("a code");
    let phone = Thief::new();
    phone.pairs(&code, "The person's phone").expect("paired");
    let mut line = phone.line(&code).expect("a line");
    let feed = {
        let tls = identity::phone_end(phone.who.clone(), &code.desk_fingerprint).expect("a phone");
        let (to, feeds) = channel();
        let shown = Box::new(move |f| drop(to.send(f)));
        let port = u16::try_from(code.port).expect("a port");
        let _line = PhoneLink::open(&code.address, port, &Arc::new(tls), shown).expect("a line");
        feeds.recv_timeout(LONGEST).expect("a feed")
    };
    let review = |n: usize, keep: bool| {
        let print = &feed.reviews[n - 1].print;
        format!(r#"{{"type":"review","conversation":"s1","change":"{n}","keep":{keep},"print":"{print}"}}"#)
    };
    // The owner's own yes, to the first.
    let mut yes = Vec::new();
    let one = remote_messages::decode(&review(1, true)).expect("a message");
    let reply = line.send(&one, now(), &mut |data| {
        yes = phone.approval.sign(data)?;
        Ok(yes.clone())
    });
    assert_eq!(reply.expect("answered").ok.as_deref(), Some("Kept."));
    let stranger = made();
    for message in [review(1, true), review(1, false), review(2, true), start("x").replacen("send ", "", 1)] {
        let message = remote_messages::decode(&message).expect("a message");
        for again in [true, false] {
            let by = &mut |data: &[u8]| if again { Ok(yes.clone()) } else { stranger.sign(data) };
            let said = line.send(&message, now(), by).expect("answered").refused.expect("refused");
            assert!(said.contains("not this phone's approval"), "{said}");
        }
    }
    let stop = remote_messages::decode(r#"{"type":"stop","conversation":"s1"}"#).expect("a message");
    let said = line.send(&stop, now(), &mut |_| Err("never asked".into())).expect("answered");
    assert_eq!((said.ok.as_deref(), &*desk.ask("did")), (Some("Stopping."), "keep s1 1;stop s1"));
}

/// Somebody who says far too much, or a byte at a time, or nothing at all, from the same Wi-Fi: hung up on, and the person's
/// phone is answered all the while.
#[test]
fn whoever_says_too_much_or_too_slowly_holds_up_nobody() {
    let (all, code) = All::new();
    let at = SocketAddr::new(HERE, u16::try_from(code.port).expect("a port"));
    let over = Arc::new(AtomicBool::new(false));
    let mut busy = Vec::new();
    for kind in 0..3 {
        let over = Arc::clone(&over);
        busy.push(thread::spawn(move || {
            while !over.load(Ordering::SeqCst) {
                let Ok(mut socket) = TcpStream::connect(at) else { continue };
                // A greeting that says it is as long as they come.
                let _ = socket.write_all(&[0x16, 0x03, 0x01, 0x40, 0x00, 0x01, 0xff, 0xff, 0xff]);
                for _ in 0..200 {
                    let said = match kind {
                        0 => socket.write_all(&vec![0; 64 * 1024]),
                        1 => socket.write_all(&[0]),
                        _ => Ok(()),
                    };
                    if said.is_err() || over.load(Ordering::SeqCst) {
                        break;
                    }
                    thread::sleep(Duration::from_millis(5));
                }
            }
        }));
    }
    for i in 0..5 {
        let said = all.phone.ask(&start(&format!("brief {i}")));
        assert!(said.starts_with("true: "), "{said}");
    }
    over.store(true, Ordering::SeqCst);
    for one in busy {
        one.join().expect("over");
    }
    assert_eq!(all.did().split(';').count(), 5);
}
