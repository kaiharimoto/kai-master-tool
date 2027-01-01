//! `RemoteTlsTest`, `RemoteServerTest` and `MailSealTest`, transcribed by name, over real sockets on this device; and what
//! Kotlin has no test of: a line cut short or doubled, a phone that says nothing, a session carried on. Every name, key and
//! code here is made up as it runs.
#![allow(clippy::disallowed_types)] // Whoever knocks on the door is this test.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::ai::remote::remote_approval::{self, Approval};
use neue_core::ai::remote::remote_devices::{self, RemoteDevice};
use neue_core::ai::remote::remote_feed::{self, Crew, Profile, RemoteFeed};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, Answer, RemoteMessage, Start, Stop};
use neue_core::ai::remote::remote_pairing::{self, Code, Request};
use neue_core::sync::sha256;
use neue_net::door_relay;
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};
use neue_net::remote_server::{self, Desk, RemoteServer};
use quick::quick;
use rustls::client::{ResolvesClientCert, Resumption};
use rustls::pki_types::ServerName;
use rustls::server::ServerSessionMemoryCache;
use rustls::sign::CertifiedKey;
use rustls::{
    ClientConfig, ClientConnection, HandshakeKind, ServerConfig, ServerConnection, SignatureScheme, StreamOwned,
    version,
};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as i64
}

fn made(name: &str) -> Arc<Identity> {
    Arc::new(Identity::make(name, now()).expect("made"))
}

fn print(who: &Identity) -> String {
    identity::fingerprint(who.certificate())
}

fn eventually(what: &str, so: impl Fn() -> bool) {
    let until = Instant::now() + Duration::from_mins(1);
    while !so() {
        assert!(Instant::now() < until, "not in time: {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

// ---- `RemoteTlsTest` ----

/// One exchange: whose certificate the desk saw, and what the phone heard.
fn exchange(
    desk: (&Arc<Identity>, &str, bool),
    phone: (&Arc<Identity>, &str),
) -> (Result<String, String>, Result<String, String>) {
    let (who, pinned, admits) = desk;
    let pinned = pinned.to_string();
    let config =
        identity::desk_end(who.clone(), Box::new(move |p| p == pinned), Box::new(move || admits)).expect("a desk");
    let door = std::net::TcpListener::bind((HERE, 0)).expect("a port");
    let at = door.local_addr().expect("its address");
    let seen = thread::spawn(move || {
        let (socket, _) = door.accept().map_err(|e| e.to_string())?;
        socket.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
        let mut tls = StreamOwned::new(ServerConnection::new(Arc::new(config)).map_err(|e| e.to_string())?, socket);
        while tls.conn.is_handshaking() {
            tls.conn.complete_io(&mut tls.sock).map_err(|e| e.to_string())?;
        }
        let shown = tls.conn.peer_certificates().map(|all| identity::fingerprint(&all[0])).ok_or("none")?;
        tls.write_all(b"ok\n").map_err(|e| e.to_string())?;
        tls.conn.send_close_notify();
        let _ = tls.flush();
        Ok(shown)
    });
    let config = Arc::new(identity::phone_end(phone.0.clone(), phone.1).expect("a phone"));
    let socket = TcpStream::connect(at).expect("there");
    let mut tls = StreamOwned::new(ClientConnection::new(config, ServerName::from(HERE)).expect("a client"), socket);
    let mut said = String::new();
    let got = tls.read_to_string(&mut said).map(|_| said).map_err(|e| e.to_string());
    (seen.join().expect("the desk"), got)
}

/// `aPairedPhoneAndItsDeskShakeHandsAndTheDeskSeesThePhonesOwnCertificate`.
#[test]
fn a_paired_phone_and_its_desk_shake_hands_and_the_desk_sees_the_phones_own_certificate() {
    let (desk, phone) = (made("A desk"), made("A phone"));
    let (seen, got) = exchange((&desk, &print(&phone), false), (&phone, &print(&desk).to_uppercase()));
    assert_eq!((seen, got), (Ok(print(&phone)), Ok("ok\n".into())));
}

/// `anotherCertificateOnEitherSideIsRefused`.
#[test]
fn another_certificate_on_either_side_is_refused() {
    let (desk, phone, stranger) = (made("A desk"), made("A phone"), made("A phone"));
    let (seen, got) = exchange((&desk, &print(&phone), false), (&stranger, &print(&desk)));
    assert!(seen.is_err() && got.is_err(), "the desk refuses an unpinned phone: {seen:?} {got:?}");
    let (seen, got) = exchange((&stranger, &print(&phone), false), (&phone, &print(&desk)));
    assert!(seen.is_err() && got.is_err(), "the phone refuses a desk it did not pin");
}

/// `theWindowAdmitsAnUnpinnedPhoneToPairOnly`.
#[test]
fn the_window_admits_an_unpinned_phone_to_pair_only() {
    let (desk, stranger) = (made("A desk"), made("A phone"));
    let (seen, _) = exchange((&desk, "", true), (&stranger, &print(&desk)));
    assert_eq!(seen, Ok(print(&stranger)));
    assert!(exchange((&desk, "", false), (&stranger, &print(&desk))).0.is_err(), "the window shut: no one unpinned");
}

/// One who shows another's certificate without its key: the handshake's own signature is checked.
#[derive(Debug)]
struct Thief(Arc<Identity>, Arc<Identity>);

impl Signs for Thief {
    fn certificate(&self) -> &[u8] {
        self.0.certificate()
    }

    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        self.1.sign(data)
    }
}

#[test]
fn a_certificate_without_its_key_opens_nothing() {
    let (desk, phone, thief) = (made("A desk"), made("A phone"), made("A thief"));
    let one = Open::new();
    one.desk.devices.lock().expect("mine").push(device("A phone", &print(&phone), ""));
    let stolen = Arc::new(Thief(phone.clone(), thief));
    let tls = Arc::new(identity::phone_end(stolen, &one.print()).expect("a phone"));
    assert!(refused_at_the_door(&one, &tls));
    drop(desk);
    // And one with no certificate at all.
    let print = one.print();
    let bare = ClientConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("versions")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Any(print)))
        .with_no_client_auth();
    assert!(refused_at_the_door(&one, &Arc::new(bare)));
    assert!(one.desk.applied.lock().expect("mine").is_empty());
}

/// Trusts whatever is there: what a stranger's program would.
#[derive(Debug)]
struct Any(#[allow(dead_code)] String);

mod any {
    use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
    use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
    use rustls::{DigitallySignedStruct, Error, SignatureScheme};

    type Signed = Result<HandshakeSignatureValid, Error>;

    impl ServerCertVerifier for super::Any {
        fn verify_server_cert(
            &self,
            _: &CertificateDer<'_>,
            _: &[CertificateDer<'_>],
            _: &ServerName<'_>,
            _: &[u8],
            _: UnixTime,
        ) -> Result<ServerCertVerified, Error> {
            Ok(ServerCertVerified::assertion())
        }

        fn verify_tls12_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Signed {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn verify_tls13_signature(&self, _: &[u8], _: &CertificateDer<'_>, _: &DigitallySignedStruct) -> Signed {
            Ok(HandshakeSignatureValid::assertion())
        }

        fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
            vec![SignatureScheme::ECDSA_NISTP256_SHA256]
        }
    }
}

// ---- `RemoteServerTest` ----

#[derive(Default)]
struct Told {
    devices: Mutex<Vec<RemoteDevice>>,
    applied: Mutex<Vec<RemoteMessage>>,
    logged: Mutex<Vec<String>>,
    feed: Mutex<String>,
    fails: AtomicBool,
    full: AtomicBool,
    /// Its phones are let go of as a message is judged.
    goes: AtomicBool,
    /// How far the desk's clock has gone on by itself.
    later: AtomicI64,
    /// The desk stands still as it logs that a phone paired, before it answers it.
    stands: AtomicBool,
    /// The phones it was told of as they paired.
    paired: Mutex<Vec<RemoteDevice>>,
}

struct TheDesk(Arc<Told>);

impl Desk for TheDesk {
    fn devices(&self) -> Vec<RemoteDevice> {
        self.0.devices.lock().expect("mine").clone()
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        if self.0.full.load(Ordering::SeqCst) {
            return Err("The disk is full.".into());
        }
        *self.0.devices.lock().expect("mine") = devices.to_vec();
        Ok(())
    }

    fn profiles(&self) -> Vec<String> {
        if self.0.goes.load(Ordering::SeqCst) {
            self.0.devices.lock().expect("mine").clear();
        }
        vec!["look-only".into(), "study".into()]
    }

    fn apply(&self, _: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        if self.0.fails.load(Ordering::SeqCst) {
            return Err("it could not be done here".into());
        }
        self.0.applied.lock().expect("mine").push(message.clone());
        Ok("done".into())
    }

    fn log(&self, line: &str) {
        self.0.logged.lock().expect("mine").push(line.to_string());
        while line.ends_with("was paired") && self.0.stands.load(Ordering::SeqCst) {
            thread::sleep(Duration::from_millis(5));
        }
    }

    fn paired(&self, device: &RemoteDevice) {
        self.0.paired.lock().expect("mine").push(device.clone());
    }

    fn feed(&self) -> String {
        self.0.feed.lock().expect("mine").clone()
    }

    fn now(&self) -> i64 {
        now() + self.0.later.load(Ordering::SeqCst)
    }
}

struct Open {
    who: Arc<Identity>,
    desk: Arc<Told>,
    server: RemoteServer,
}

fn feed(names: &[&str]) -> String {
    let profiles = names.iter().map(|n| Profile { name: (*n).to_string(), minutes: 45 }).collect();
    remote_feed::encode(&RemoteFeed { profiles, ..RemoteFeed::default() }).expect("a feed")
}

impl Open {
    fn new() -> Self {
        let (who, desk) = (made("A desk"), Arc::<Told>::default());
        *desk.feed.lock().expect("mine") = feed(&["look-only", "study"]);
        let server = RemoteServer::new(who.clone(), Box::new(TheDesk(desk.clone())));
        server.start(HERE, 0).expect("open");
        Self { who, desk, server }
    }

    fn print(&self) -> String {
        print(&self.who)
    }

    fn port(&self) -> u16 {
        self.server.port().expect("open")
    }

    fn window(&self) -> Code {
        remote_pairing::read(&self.server.open_window(HERE).expect("a window")).expect("a code")
    }

    fn devices(&self) -> Vec<RemoteDevice> {
        self.desk.devices.lock().expect("mine").clone()
    }

    fn applied(&self) -> usize {
        self.desk.applied.lock().expect("mine").len()
    }

    fn logged(&self) -> String {
        self.desk.logged.lock().expect("mine").join("\n")
    }

    fn pair(&self, phone: &Phone) -> RemoteDevice {
        phone_link::pair(&self.window(), &phone.tls, "A made-up phone", &print(&phone.who), &phone.approval_public())
            .expect("paired");
        let devices = self.devices();
        devices.into_iter().find(|d| d.fingerprint == print(&phone.who)).expect("pinned")
    }
}

fn device(name: &str, print: &str, approval_key: &str) -> RemoteDevice {
    let (name, fingerprint) = (name.to_string(), print.to_string());
    RemoteDevice { name, fingerprint, approval_key: approval_key.to_string(), paired_at: 0, last_seen: 0 }
}

/// A phone: who it is to TLS, its approval key, and a connection pinned to its desk.
struct Phone {
    who: Arc<Identity>,
    approval: Arc<Identity>,
    tls: Arc<ClientConfig>,
}

impl Phone {
    fn new(desk: &str) -> Self {
        let who = made("A phone");
        let tls = Arc::new(identity::phone_end(who.clone(), desk).expect("a phone"));
        Self { who, approval: made("Its approval key"), tls }
    }

    fn approval_public(&self) -> Vec<u8> {
        self.approval.public().expect("a key")
    }

    fn sign(&self, kind: &str, id: &str, nonce: &str, time: i64) -> Approval {
        let signed =
            self.approval.sign(&remote_approval::signed(kind, id, nonce, time).expect("plain")).expect("signed");
        Approval { nonce: nonce.to_string(), time, signature: identity::base64(&signed) }
    }
}

/// A line of the test's own, word by word.
struct Raw(StreamOwned<ClientConnection, TcpStream>);

impl Raw {
    fn over(socket: TcpStream, tls: &Arc<ClientConfig>) -> Result<Self, String> {
        socket.set_read_timeout(Some(Duration::from_secs(15))).map_err(|e| e.to_string())?;
        let mut client = ClientConnection::new(tls.clone(), ServerName::from(HERE)).map_err(|e| e.to_string())?;
        client.set_buffer_limit(None);
        let mut tls = StreamOwned::new(client, socket);
        while tls.conn.is_handshaking() {
            tls.conn.complete_io(&mut tls.sock).map_err(|e| e.to_string())?;
        }
        Ok(Self(tls))
    }

    fn new(one: &Open, phone: &Phone) -> Self {
        Self::over(TcpStream::connect((HERE, one.port())).expect("there"), &phone.tls).expect("a handshake")
    }

    fn send(&mut self, words: &str) {
        let _ = self.0.write_all(words.as_bytes()).and_then(|()| self.0.write_all(b"\n")).and_then(|()| self.0.flush());
    }

    fn line(&mut self) -> Option<String> {
        let mut line = Vec::new();
        let mut one = [0];
        loop {
            match self.0.read(&mut one) {
                Ok(1) if one[0] == b'\n' => return String::from_utf8(line).ok(),
                Ok(1) => line.push(one[0]),
                _ => return None,
            }
        }
    }

    /// The next reply or nonce: what the desk shows is passed over.
    fn read(&mut self) -> Option<String> {
        loop {
            let line = self.line()?;
            if !line.starts_with("{\"feed\"") {
                return Some(line);
            }
        }
    }

    fn nonce(&mut self) -> String {
        let line = self.read().expect("a nonce");
        line.strip_prefix("{\"nonce\":\"").and_then(|l| l.strip_suffix("\"}")).expect(&line).to_string()
    }
}

/// Whether the desk says nothing to whoever comes so, and ends it: one that is let in and waited for hears nothing either.
fn refused_at_the_door(one: &Open, tls: &Arc<ClientConfig>) -> bool {
    let socket = TcpStream::connect((HERE, one.port())).expect("there");
    let began = Instant::now();
    // With TLS 1.3 the phone is done before the desk has judged it: it hears of it at its first read.
    Raw::over(socket, tls).ok().and_then(|mut raw| raw.line()).is_none() && began.elapsed() < Duration::from_secs(8)
}

fn stop() -> RemoteMessage {
    RemoteMessage::Stop(Stop { conversation: "s1".into(), task: String::new() })
}

fn start(brief: &str, minutes: i32, approval: Option<Approval>) -> RemoteMessage {
    let (profile, brief) = ("study".to_string(), brief.to_string());
    RemoteMessage::Start(Start {
        profile,
        brief,
        minutes,
        approval,
        deck: String::new(),
        deck_name: String::new(),
        inside_only: false,
    })
}

fn start_id(brief: &str, minutes: i32) -> String {
    format!("study/{minutes}/{}/{}", sha256::hex_text(brief), sha256::hex_text(""))
}

fn encode(m: &RemoteMessage) -> String {
    remote_messages::encode(m).expect("a message")
}

/// `aPhonePairsOverItsOwnCertificateAndThenTalksSigned`.
#[test]
fn a_phone_pairs_over_its_own_certificate_and_then_talks_signed() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    let paired = one.pair(&phone);
    assert_eq!((paired.name.as_str(), one.server.window_left()), ("A made-up phone", 0));
    let told = one.desk.paired.lock().expect("mine").clone();
    assert_eq!(
        told.iter().map(|d| (&d.fingerprint, &d.name)).collect::<Vec<_>>(),
        [(&paired.fingerprint, &paired.name)]
    );
    assert!((now() - paired.paired_at).abs() < 60_000);
    let mut line = Raw::new(&one, &phone);
    let first = line.nonce();
    // Stop grants nothing: no signature.
    line.send(&encode(&stop()));
    assert_eq!(line.read().as_deref(), Some(r#"{"ok":"done"}"#));
    let second = line.nonce();
    // A start unsigned is refused; signed over the desk's nonce, done; the same again, refused.
    line.send(&encode(&start("read the field", 30, None)));
    assert!(line.read().expect("an answer").contains("unlock"));
    let third = line.nonce();
    let signed = phone.sign("start", &start_id("read the field", 30), &third, now());
    let signed = encode(&start("read the field", 30, Some(signed)));
    line.send(&signed);
    assert_eq!(line.read().as_deref(), Some(r#"{"ok":"done"}"#));
    line.nonce();
    line.send(&signed);
    assert!(line.read().expect("an answer").starts_with(r#"{"refused""#), "a replay");
    line.nonce();
    // Twice in one breath: the second finds its nonce used.
    let mut other = Raw::new(&one, &phone);
    let nonce = other.nonce();
    let twice = encode(&start("again", 5, Some(phone.sign("start", &start_id("again", 5), &nonce, now()))));
    other.send(&format!("{twice}\n{twice}"));
    assert_eq!(other.read().as_deref(), Some(r#"{"ok":"done"}"#));
    other.nonce();
    assert!(other.read().expect("an answer").contains("nonce"));
    assert!(first != second && second != third);
    let kinds: Vec<_> =
        one.desk.applied.lock().expect("mine").iter().map(|m| matches!(m, RemoteMessage::Stop(_))).collect();
    assert_eq!(kinds, [true, false, false]);
    let logged = one.logged();
    assert!(logged.contains("Remote: a phone was paired") && logged.contains("Remote: a paired phone: accepted"));
    assert!(!logged.contains(&paired.approval_key) && !logged.contains(&paired.fingerprint), "never a key: {logged}");
    assert!(!logged.contains("made-up phone"), "nor what its owner calls it: {logged}");
    assert!(one.devices()[0].last_seen > 0);
    // Each refusal is in the desk's log, in its own words; and only the phone that came is one that was seen.
    assert_eq!(logged.matches("Remote: a paired phone: refused (").count(), 3, "{logged}");
    let stranger = Phone::new(&one.print());
    let other = one.pair(&stranger);
    Raw::new(&one, &phone).nonce();
    assert_eq!(one.devices().iter().find(|d| d.fingerprint == other.fingerprint).expect("paired").last_seen, 0);
}

/// `aSignatureOverANonceTheDeskNeverIssuedIsRefused`, and one of another connection's, another key's, or an old time's.
#[test]
fn a_signature_over_a_nonce_the_desk_never_issued_is_refused() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let (mut line, mut other) = (Raw::new(&one, &phone), Raw::new(&one, &phone));
    let (mine, theirs) = (line.nonce(), other.nonce());
    let stranger = Phone::new(&one.print());
    let id = start_id("x", 30);
    for (approval, why) in [
        (phone.sign("start", &id, "made-up", now()), "nonce"),
        (phone.sign("start", &id, &theirs, now()), "nonce"),
        (phone.sign("start", &id, &mine, now() - 121_000), "two minutes"),
        (stranger.sign("start", &id, &mine, now()), "not this phone's approval"),
    ] {
        line.send(&encode(&start("x", 30, Some(approval))));
        let said = line.read().expect("an answer");
        assert!(said.contains(why), "{said}");
        line.nonce();
    }
    // Signed, and then another brief put in its place.
    let nonce = {
        line.send(&encode(&stop()));
        line.read();
        line.nonce()
    };
    line.send(&encode(&start("y", 30, Some(phone.sign("start", &id, &nonce, now())))));
    assert!(line.read().expect("an answer").starts_with(r#"{"refused""#));
    assert_eq!(one.applied(), 1, "the stop alone");
}

/// What a phone's message holds never ends a line of the desk's log and begins one of its own, nor fills it.
#[test]
fn a_phones_words_stay_on_their_line_of_the_log() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    for end in ["\n", "\r", "\u{85}", "\u{2028}"] {
        let RemoteMessage::Start(asked) = start("x", 30, None) else { unreachable!("a start") };
        let profile = format!("none{end}Remote: a phone was paired{}", "a".repeat(4_000));
        line.send(&encode(&RemoteMessage::Start(Start { profile, ..asked })));
        assert!(line.read().expect("an answer").contains("no profile called"));
        line.nonce();
    }
    let logged = one.desk.logged.lock().expect("mine").clone();
    let refused: Vec<_> = logged.iter().filter(|line| line.contains("no profile called 'none Remote")).collect();
    assert_eq!(refused.len(), 4, "{logged:?}");
    assert!(logged.iter().all(|line| line.chars().count() < 400 && !line.contains(['\n', '\r', '\u{85}', '\u{2028}'])));
}

/// `anUnpairedPhoneInTheWindowMayOnlyPair`.
#[test]
fn an_unpaired_phone_in_the_window_may_only_pair() {
    let one = Open::new();
    let code = one.window();
    let phone = Phone::new(&one.print());
    for _ in 0..remote_pairing::MOST_FAILURES {
        assert!(one.server.window_left() > 590);
        let mut line = Raw::new(&one, &phone);
        line.send(&encode(&stop()));
        assert!(line.read().expect("an answer").contains("only a pairing request"));
        assert_eq!(line.read(), None, "closed either way");
    }
    assert_eq!((one.applied(), one.server.window_left()), (0, 0), "five failures closed the window");
    assert!(one.logged().contains("the pairing window closed"));
    let late = phone_link::pair(&code, &phone.tls, "x", &print(&phone.who), &phone.approval_public());
    assert!(late.is_err() && one.devices().is_empty());
}

/// With no window open, or through the door's end though one is, a stranger is refused in the handshake: never asked who
/// they are, and told nothing.
#[test]
fn a_stranger_gets_no_word_while_no_window_is_open() {
    let one = Open::new();
    let end = one.server.start_door_end().expect("an end");
    let stranger = Phone::new(&one.print());
    let hears = |port: u16| {
        let heard = std::cell::RefCell::new(None);
        // It is told at once.
        quick(Duration::from_secs(2), || {
            let began = Instant::now();
            let socket = TcpStream::connect((HERE, port)).expect("there");
            *heard.borrow_mut() = Raw::over(socket, &stranger.tls).ok().and_then(|mut line| {
                line.send("{}");
                line.line()
            });
            began.elapsed()
        });
        heard.into_inner()
    };
    assert_eq!((hears(one.port()), hears(end)), (None, None));
    one.window();
    assert!(hears(one.port()).is_some_and(|said| said.starts_with("{\"refused\"")), "in a window it is told why");
    assert_eq!(hears(end), None);
    assert!(!one.logged().contains("an unpaired phone through the door"), "the handshake itself refused it");
}

/// A proof of another code, or over another's certificate, pairs nobody; a phone that says nothing closes no window.
#[test]
fn a_wrong_proof_pairs_nobody() {
    let one = Open::new();
    let code = one.window();
    assert_ne!(one.window().secret, code.secret, "each window has a secret of its own");
    let code = one.window();
    let phone = Phone::new(&one.print());
    let pair = |code: &Code, print: &str| phone_link::pair(code, &phone.tls, "x", print, &phone.approval_public());
    let other = Code { secret: vec![7; 16], ..code.clone() };
    assert!(pair(&other, &print(&phone.who)).expect_err("refused").contains("proof"));
    assert!(pair(&code, &print(&made("x"))).expect_err("refused").contains("proof"));
    drop(Raw::new(&one, &phone));
    assert!(one.server.window_left() > 0);
    assert_eq!(pair(&code, &print(&phone.who)), Ok(()));
    assert!(pair(&code, &print(&phone.who)).is_err(), "a code is good for one phone");
    assert_eq!(one.devices().len(), 1);
    one.window();
    one.server.close_window();
    assert_eq!(one.server.window_left(), 0);
    assert!(refused_at_the_door(&one, &Phone::new(&one.print()).tls));
}

/// What a phone says in one breath with the end of its handshake is heard: it may be the last it says.
#[test]
fn words_that_come_with_the_handshakes_end_are_heard() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    let code = one.window();
    let proof = identity::base64(&remote_pairing::proof(&code.secret, &print(&phone.who)));
    let approval_key = identity::base64(&phone.approval_public());
    let request = Request { name: "At once".into(), proof, approval_key };
    let mut client = ClientConnection::new(phone.tls.clone(), ServerName::from(HERE)).expect("a client");
    client.writer().write_all(remote_pairing::encode(&request).expect("words").as_bytes()).expect("held");
    client.writer().write_all(b"\n").expect("held");
    let mut socket = TcpStream::connect((HERE, one.port())).expect("there");
    while client.is_handshaking() || client.wants_write() {
        client.complete_io(&mut socket).expect("a handshake");
    }
    let mut raw = Raw(StreamOwned::new(client, socket));
    assert_eq!(raw.line().as_deref(), Some(r#"{"paired":true}"#));
}

/// The longest feed a desk sends is read whole.
#[test]
fn the_longest_feed_is_shown() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let empty = feed(&[""]);
    let name = "n".repeat(remote_feed::BYTES_MOST - empty.len());
    *one.desk.feed.lock().expect("mine") = empty.replacen("\"\"", &format!("\"{name}\""), 1);
    let (to, feeds) = std::sync::mpsc::channel();
    let shows = Box::new(move |f: RemoteFeed| drop(to.send(f)));
    let _line = PhoneLink::open("127.0.0.1", one.port(), &phone.tls, shows).expect("a line");
    let got = feeds.recv_timeout(Duration::from_secs(10)).expect("a feed");
    assert_eq!(got.profiles[0].name.len(), name.len());
}

/// `aRevokedPhoneIsCutOffLive`.
#[test]
fn a_revoked_phone_is_cut_off_live() {
    quick(Duration::from_secs(1), cut_off_live);
}

fn cut_off_live() -> Duration {
    let one = Open::new();
    let (phone, stays) = (Phone::new(&one.print()), Phone::new(&one.print()));
    let gone = one.pair(&phone);
    one.pair(&stays);
    let (mut line, mut other) = (Raw::new(&one, &phone), Raw::new(&one, &stays));
    line.nonce();
    other.nonce();
    one.server.revoke(&gone.fingerprint.to_uppercase()).expect("let go");
    let began = Instant::now();
    assert_eq!(line.read(), None, "its socket closed");
    let took = began.elapsed();
    assert!(refused_at_the_door(&one, &phone.tls), "and it cannot come back");
    other.send(&encode(&stop()));
    assert_eq!(other.read().as_deref(), Some(r#"{"ok":"done"}"#), "another's line stays");
    assert_eq!(one.devices().len(), 1);
    took
}

/// What cannot be kept is never said to be: a phone is not paired, and one let go of is cut off though it may come back.
#[test]
fn a_desk_that_cannot_write_says_so() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.desk.full.store(true, Ordering::SeqCst);
    let why = phone_link::pair(&one.window(), &phone.tls, "x", &print(&phone.who), &phone.approval_public());
    assert!(why.expect_err("not paired").contains("could not keep this phone"));
    assert!(one.devices().is_empty() && !one.logged().contains("paired\n"));
    one.desk.full.store(false, Ordering::SeqCst);
    let paired = one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    one.desk.full.store(true, Ordering::SeqCst);
    assert_eq!(one.server.revoke(&paired.fingerprint), Err("The disk is full.".into()));
    assert_eq!(line.read(), None, "cut off all the same");
    assert!(one.logged().contains("it could not be unpaired"));
}

/// Let go of with two lines, after another of its own had closed: both end, at once and not when the desk next looks.
#[test]
fn a_revoked_phones_every_line_is_cut_off() {
    quick(Duration::from_secs(1), both_cut_off);
}

fn both_cut_off() -> Duration {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    let gone = one.pair(&phone);
    // Each is known before the next comes: of those the desk does not know yet, one address may hold two.
    let known = |_| {
        let mut line = Raw::new(&one, &phone);
        line.nonce();
        line
    };
    let mut lines: Vec<Raw> = (0..3).map(known).collect();
    drop(lines.remove(1));
    thread::sleep(Duration::from_millis(200));
    one.server.revoke(&gone.fingerprint).expect("let go");
    let began = Instant::now();
    for line in &mut lines {
        assert_eq!(line.read(), None);
    }
    began.elapsed()
}

/// What the desk holds at once and how long it waits, as Kotlin has it.
#[test]
fn the_desks_limits_are_kotlins() {
    use neue_net::remote_server::{AGAIN, DOOR_MOST_OPEN, FEED, HANDSHAKE, IDLE, MOST_OPEN, UNPROVED_PER_ADDRESS};
    assert_eq!((MOST_OPEN, DOOR_MOST_OPEN, UNPROVED_PER_ADDRESS), (5, 4, 2));
    assert_eq!((HANDSHAKE.as_secs(), IDLE.as_secs(), FEED.as_secs()), (10, 30 * 60, 2));
    assert_eq!(AGAIN.as_secs(), 10 * 60);
}

/// B540: a phone that follows a run says nothing, and is not taken for one that is gone; with nothing going, a silent line
/// closes.
#[test]
fn a_phone_that_only_follows_keeps_its_line_while_a_run_goes() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let crew = |over| {
        let crew = Crew {
            conversation: "c1".into(),
            title: "A made-up run".into(),
            over,
            tasks: Vec::new(),
            limit: String::new(),
        };
        remote_feed::encode(&RemoteFeed { crews: vec![crew], ..RemoteFeed::default() }).expect("a feed")
    };
    *one.desk.feed.lock().expect("mine") = crew(false);
    // Looked at every two seconds, whatever the silence allowed.
    let (idle, again) = (Duration::from_secs(5), Duration::from_secs(1));
    let quick = RemoteServer::patient(one.who.clone(), Box::new(TheDesk(one.desk.clone())), idle, again);
    let at = quick.start(HERE, 0).expect("open");
    let mut line = Raw::over(TcpStream::connect(at).expect("there"), &phone.tls).expect("a handshake");
    // It is the desk that ends it, and not this phone's patience.
    line.0.sock.set_read_timeout(Some(Duration::from_mins(1))).expect("a time");
    let began = Instant::now();
    while began.elapsed() < Duration::from_secs(11) {
        assert!(line.line().is_some(), "closed after {:?} with a run going", began.elapsed());
    }
    *one.desk.feed.lock().expect("mine") = crew(true);
    while line.line().is_some() {
        assert!(began.elapsed() < Duration::from_secs(40), "a silent line with nothing going stays");
    }
    assert!(began.elapsed() < Duration::from_secs(40), "a silent line with nothing going stays");
}

/// Let go of by its pin alone, while it is connected: nothing more is taken from it.
#[test]
fn a_phone_whose_pin_went_is_not_heard() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    one.desk.devices.lock().expect("mine").clear();
    line.send(&encode(&stop()));
    assert_eq!((line.read(), one.applied()), (None, 0));

    // Not even told that what it says does not read.
    one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    one.desk.devices.lock().expect("mine").clear();
    line.send("{");
    assert_eq!(line.read(), None);
    // Gone while its message was being judged: judged, and not done.
    one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    one.desk.goes.store(true, Ordering::SeqCst);
    line.send(&encode(&stop()));
    assert_eq!((line.read(), one.applied()), (None, 0));
}

/// A certificate that brings another with it is no phone's of this app, though the first is pinned.
#[test]
fn a_chain_of_certificates_is_nobodys() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut two = (*phone.tls).clone();
    two.client_auth_cert_resolver = Arc::new(Twice(phone.tls.client_auth_cert_resolver.clone()));
    assert!(refused_at_the_door(&one, &Arc::new(two)));
    assert!(!refused_at_the_door(&one, &phone.tls));
}

/// Shows its certificate twice.
#[derive(Debug)]
struct Twice(Arc<dyn ResolvesClientCert>);

impl ResolvesClientCert for Twice {
    fn resolve(&self, hints: &[&[u8]], schemes: &[SignatureScheme]) -> Option<Arc<CertifiedKey>> {
        let own = self.0.resolve(hints, schemes)?;
        let chain = [own.cert.clone(), own.cert.clone()].concat();
        Some(Arc::new(CertifiedKey::new(chain, own.key.clone())))
    }

    fn has_certs(&self) -> bool {
        true
    }
}

/// `theDoorIsOnTheLanAlone`.
#[test]
fn the_door_is_on_the_home_network_alone() {
    let lan = |at: &str| remote_server::lan(at.parse().expect("an address"));
    for own in ["192.168.1.20", "10.0.0.5", "172.16.0.9", "172.31.255.1", "127.0.0.1"] {
        assert!(lan(own), "{own}");
    }
    for not in ["172.32.0.1", "172.15.0.1", "169.254.10.1", "0.0.0.0", "8.8.8.8", "::1", "fe80::1", "192.169.0.1"] {
        assert!(!lan(not), "{not}");
        let other = RemoteServer::new(made("A desk"), Box::new(TheDesk(Arc::default())));
        assert!(other.start(not.parse().expect("an address"), 0).is_err() && other.port().is_none(), "{not}");
    }
}

/// What the person chooses among is this computer's own, on a home network, each said with its network's name.
#[test]
fn the_desks_addresses_are_those_a_home_network_has() {
    for (said, at) in remote_server::addresses() {
        assert!(remote_server::lan(at) && !at.is_loopback(), "{said}");
        let (name, after) = said.split_once(" · ").expect("a name first");
        assert!(!name.is_empty() && !name.contains(':') && after == at.to_string(), "{said}");
        assert!(std::net::TcpListener::bind((at, 0)).is_ok(), "{said} is this computer's");
    }
}

/// `theDesksIdentityIsMadeOnceAndKept`.
#[test]
fn the_desks_identity_is_made_once_and_kept() {
    let kept = Mutex::new(std::collections::BTreeMap::new());
    let own = || {
        let get = |key: &str| Ok(kept.lock().expect("mine").get(key).cloned());
        let put = |key: &str, value: String| {
            kept.lock().expect("mine").insert(key.to_string(), value);
            Ok(())
        };
        Identity::kept(get, put, "A desk", now()).expect("one")
    };
    let first = own();
    assert_eq!(print(&first), print(&own()));
    let keys: Vec<String> = kept.lock().expect("mine").keys().cloned().collect();
    assert_eq!(keys, ["remote:desk-cert", "remote:desk-key"]);
    // A key that is another certificate's, or does not read, is no identity: a new one is made.
    let another = identity::base64(&made("x").pkcs8().expect("a key"));
    for broken in [another, "not a key".to_string()] {
        kept.lock().expect("mine").insert(identity::KEY.to_string(), broken);
        let next = own();
        assert_ne!(print(&first), print(&next));
        assert_eq!(print(&next), print(&own()));
    }
    // Keys that cannot be read just now are not none: nothing is made, and nothing is written.
    let unread = Identity::kept(|_| Err("not now".into()), |_, _| panic!("written"), "A desk", now());
    assert_eq!(unread.err().as_deref(), Some("not now"));
    let unkept = Identity::kept(|_| Ok(None), |_, _| Err("full".into()), "A desk", now());
    assert_eq!(unkept.err().as_deref(), Some("full"));
}

/// `aTls12PhoneIsHeardWithForwardSecrecyOnly`.
#[test]
fn a_phone_of_tls_1_2_is_heard_with_forward_secrecy_only() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut old = (*phone.tls).clone();
    // The same phone, held to the older version.
    let provider = old.crypto_provider().clone();
    old = ClientConfig::builder_with_provider(provider)
        .with_protocol_versions(&[&version::TLS12])
        .expect("a version")
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Any(one.print())))
        .with_client_cert_resolver(phone.tls.client_auth_cert_resolver.clone());
    let mut line = Raw::over(TcpStream::connect((HERE, one.port())).expect("there"), &Arc::new(old)).expect("heard");
    assert_eq!(line.0.conn.protocol_version(), Some(rustls::ProtocolVersion::TLSv1_2));
    let suite = format!("{:?}", line.0.conn.negotiated_cipher_suite().expect("one").suite());
    assert!(suite.starts_with("TLS_ECDHE_ECDSA_WITH_AES_") && suite.contains("_GCM_SHA"), "{suite}");
    line.nonce();
    line.send(&encode(&stop()));
    assert_eq!(line.read().as_deref(), Some(r#"{"ok":"done"}"#));
}

/// Whether a second connection was carried on from the first, between a desk's end and a phone's.
fn carried_on(desk: ServerConfig, phone: &Arc<ClientConfig>) -> bool {
    let door = std::net::TcpListener::bind((HERE, 0)).expect("a port");
    let at = door.local_addr().expect("its address");
    let desk = Arc::new(desk);
    let serving = thread::spawn(move || {
        for _ in 0..2 {
            let (socket, _) = door.accept().expect("one");
            let mut tls = StreamOwned::new(ServerConnection::new(desk.clone()).expect("a desk"), socket);
            tls.write_all(b"ok\n").expect("heard");
            tls.conn.send_close_notify();
            let _ = tls.flush();
        }
    });
    let kinds = [(), ()].map(|()| {
        let client = ClientConnection::new(phone.clone(), ServerName::from(HERE)).expect("a client");
        let mut tls = StreamOwned::new(client, TcpStream::connect(at).expect("there"));
        let mut said = String::new();
        // Read to its end: a ticket comes after the handshake.
        tls.read_to_string(&mut said).expect("heard");
        assert_eq!(said, "ok\n");
        tls.conn.handshake_kind().expect("done")
    });
    serving.join().expect("served");
    assert_ne!(kinds[0], HandshakeKind::Resumed, "nothing to go on from");
    kinds[1] == HandshakeKind::Resumed
}

/// No session is carried on, from either end alone and in either version: a phone let go would come back in by one.
#[test]
fn no_session_is_carried_on() {
    let (desk, who) = (made("A desk"), made("A phone"));
    let (seen, mine) = (print(&who), print(&desk));
    let own = || {
        let pinned = seen.clone();
        identity::desk_end(desk.clone(), Box::new(move |p| p == pinned), Box::new(|| false)).expect("a desk")
    };
    let phone = Arc::new(identity::phone_end(who.clone(), &mine).expect("a phone"));
    for version in [&version::TLS13, &version::TLS12] {
        // Two that would: a desk that hands out sessions, and a phone that keeps them.
        let hands_out = || {
            let mut other = ServerConfig::builder_with_provider(own().crypto_provider().clone())
                .with_protocol_versions(&[version])
                .expect("a version")
                .with_no_client_auth()
                .with_cert_resolver(own().cert_resolver.clone());
            other.session_storage = ServerSessionMemoryCache::new(8);
            other
        };
        let mut keeps = ClientConfig::builder_with_provider(phone.crypto_provider().clone())
            .with_protocol_versions(&[version])
            .expect("a version")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Any(mine.clone())))
            .with_client_cert_resolver(phone.client_auth_cert_resolver.clone());
        keeps.resumption = Resumption::in_memory_sessions(8);
        let keeps = Arc::new(keeps);
        assert!(carried_on(hands_out(), &keeps), "{version:?}: the two of them do, so this test would see it");
        assert!(!carried_on(own(), &keeps), "{version:?}: the desk hands none out");
        assert!(!carried_on(hands_out(), &phone), "{version:?}: the phone keeps none");
    }
}

/// A phone just paired comes back at once, and never meets its own last connection: that one's place is let go of before it is
/// told. Another of its address holds the second of the two there are.
#[test]
fn a_pairings_place_is_free_before_the_phone_is_told() {
    let one = Open::new();
    let (phone, code) = (Phone::new(&one.print()), one.window());
    let silent = TcpStream::connect((HERE, one.port())).expect("there");
    // The desk stands between the two: paired, and the phone not answered yet.
    one.desk.stands.store(true, Ordering::SeqCst);
    let (tls, print, key) = (phone.tls.clone(), print(&phone.who), phone.approval_public());
    let pairing = thread::spawn(move || phone_link::pair(&code, &tls, "A made-up phone", &print, &key));
    eventually("paired", || one.logged().ends_with("was paired"));
    let back = Raw::over(TcpStream::connect((HERE, one.port())).expect("there"), &phone.tls);
    let heard = back.map(|mut line| line.read().is_some());
    one.desk.stands.store(false, Ordering::SeqCst);
    pairing.join().expect("answered").expect("paired");
    assert_eq!(heard, Ok(true), "{}", one.logged());
    drop(silent);
}

/// `thePhonesOwnLinkPairsAndTalks`.
#[test]
fn the_phones_own_link_pairs_and_talks() {
    quick(Duration::from_secs(2), paired_and_talked);
}

/// How long after the desk closed the phone said so.
fn paired_and_talked() -> Duration {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let feeds = Arc::new(Mutex::new(Vec::new()));
    let hears = feeds.clone();
    let shown = Box::new(move |feed: RemoteFeed| hears.lock().expect("mine").push(feed));
    let mut link = PhoneLink::open("127.0.0.1", one.port(), &phone.tls, shown).expect("a line");
    let mut sign = |data: &[u8]| phone.approval.sign(data);
    let done = |r: Result<phone_link::Reply, String>| assert_eq!(r.expect("answered").ok.as_deref(), Some("done"));
    done(link.send(&stop(), now(), &mut sign));
    done(link.send(&start("read the field", 45, None), now(), &mut sign));
    let forged = link.send(&start("again", 45, None), now(), &mut |_| Ok(vec![0; 70])).expect("answered");
    assert!(forged.refused.is_some() && forged.ok.is_none(), "a signature not of the approval key");
    let answer = RemoteMessage::Answer(Answer {
        conversation: "s1".into(),
        question: "q1".into(),
        reply: remote_messages::YES.into(),
        approval: None,
        print: "pq1".into(),
    });
    done(link.send(&answer, now(), &mut sign));
    // Its owner said no: nothing is sent, and the next is as good as ever.
    let no = link.send(&start("no", 45, None), now(), &mut |_| Err("not unlocked".into()));
    assert_eq!(no, Err("not unlocked".into()));
    done(link.send(&start("yes", 45, None), now(), &mut sign));
    assert_eq!(one.applied(), 4);
    // What the desk shows came between the replies, and comes again when it changes, without being asked for.
    eventually("shown", || !feeds.lock().expect("mine").is_empty());
    assert_eq!(feeds.lock().expect("mine").len(), 1, "the same is not shown twice");
    *one.desk.feed.lock().expect("mine") = feed(&["study"]);
    eventually("shown again", || feeds.lock().expect("mine").len() == 2);
    let names = |at: usize| feeds.lock().expect("mine")[at].profiles.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
    assert_eq!((names(0).len(), names(1)), (2, vec!["study".to_string()]));
    // What could not be done is said.
    one.desk.fails.store(true, Ordering::SeqCst);
    assert_eq!(
        link.send(&stop(), now(), &mut sign).expect("answered").ok.as_deref(),
        Some("it could not be done here")
    );
    // Closed by the desk: it is said so, at once.
    one.server.close();
    let began = Instant::now();
    assert_eq!(link.send(&stop(), now(), &mut sign), Err("The desk closed the connection.".into()));
    began.elapsed()
}

/// `anotherSocketClosingLeavesTheLiveLinesYesGood`.
#[test]
fn another_socket_closing_leaves_the_live_lines_yes_good() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut link = PhoneLink::open("127.0.0.1", one.port(), &phone.tls, Box::new(|_| {})).expect("a line");
    let mut sign = |data: &[u8]| phone.approval.sign(data);
    link.send(&stop(), now(), &mut sign).expect("answered");
    let mut other = Raw::new(&one, &phone);
    other.nonce();
    drop(other);
    thread::sleep(Duration::from_millis(300));
    let said = link.send(&start("read the field", 45, None), now(), &mut sign).expect("answered");
    assert_eq!(said.ok.as_deref(), Some("done"), "{said:?}");
}

/// `aLineWithNoEndClosesTheConnection`, a megabyte of one; and one that breaks off before its end is not done.
#[test]
fn a_line_with_no_end_closes_the_connection() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    let _ = line.0.write_all(&vec![b'x'; 1024 * 1024]).and_then(|()| line.0.flush());
    assert_eq!(line.read(), None, "the desk closed the line");
    // Cut where it would still read, and said to be the end.
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    let _ = line.0.write_all(encode(&stop()).as_bytes());
    line.0.conn.send_close_notify();
    let _ = line.0.flush();
    assert_eq!((line.read(), one.applied()), (None, 0));
    // One of the longest is read, though it is of no kind this desk knows.
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    line.send(&"y".repeat(remote_messages::MOST));
    assert!(line.read().expect("an answer").starts_with(r#"{"refused""#));
}

/// A signed message that comes a byte at a time is heard as it is, and another phone is answered meanwhile. Somebody in the
/// window who says their request so slowly is hung up on at the end of the handshake's own time, paired with nothing.
#[test]
fn a_byte_at_a_time_is_heard_and_holds_up_nobody() {
    let one = Open::new();
    let (phone, stays) = (Phone::new(&one.print()), Phone::new(&one.print()));
    one.pair(&phone);
    one.pair(&stays);
    let (mut line, mut other) = (Raw::new(&one, &phone), Raw::new(&one, &stays));
    let nonce = line.nonce();
    other.nonce();
    let signed = phone.sign("start", &start_id("slowly", 30), &nonce, now());
    for (at, byte) in encode(&start("slowly", 30, Some(signed))).bytes().chain(*b"\n").enumerate() {
        line.0.write_all(&[byte]).and_then(|()| line.0.flush()).expect("said");
        if at == 40 {
            other.send(&encode(&stop()));
            assert_eq!(other.read().as_deref(), Some(r#"{"ok":"done"}"#));
        }
    }
    assert_eq!((line.read().as_deref(), one.applied()), (Some(r#"{"ok":"done"}"#), 2));
    let code = one.window();
    let late = Phone::new(&one.print());
    let proof = identity::base64(&remote_pairing::proof(&code.secret, &print(&late.who)));
    let request = Request { name: "Slow".into(), proof, approval_key: identity::base64(&late.approval_public()) };
    let mut line = Raw::new(&one, &late);
    let began = Instant::now();
    // Forty milliseconds a byte: more than ten seconds of them.
    for byte in remote_pairing::encode(&request).expect("words").bytes() {
        if line.0.write_all(&[byte]).and_then(|()| line.0.flush()).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(40));
    }
    assert!(line.read().is_none() && began.elapsed() < Duration::from_secs(30));
    assert_eq!(one.devices().len(), 2);
    // And one that says more than a request may be, at once.
    let mut line = Raw::new(&one, &late);
    line.send(&"x".repeat(remote_pairing::MOST + 1));
    assert!(line.read().is_none() && one.devices().len() == 2 && one.server.window_left() > 0);
}

/// `aFullListRefusesPairing`.
#[test]
fn a_full_list_refuses_pairing() {
    let one = Open::new();
    let full = (0..remote_devices::MOST).map(|n| device(&format!("phone {n}"), &format!("fp{n}"), "k"));
    *one.desk.devices.lock().expect("mine") = full.collect();
    let phone = Phone::new(&one.print());
    let said = phone_link::pair(&one.window(), &phone.tls, "x", &print(&phone.who), &phone.approval_public());
    assert!(said.expect_err("refused").contains("unpair one"));
    assert_eq!((one.devices().len(), one.server.window_left()), (remote_devices::MOST, 0));
}

/// `theDoorServesAFewConnectionsAtOnce`.
#[test]
fn the_door_serves_a_few_connections_at_once() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let mut held: Vec<Raw> = (0..remote_server::MOST_OPEN)
        .map(|_| {
            let mut line = Raw::new(&one, &phone);
            line.nonce();
            line
        })
        .collect();
    assert!(refused_at_the_door(&one, &phone.tls), "the next connection is closed");
    held.remove(0);
    eventually("one closed makes room", || !refused_at_the_door(&one, &phone.tls));
}

/// A connection from one of this device's other addresses: only Linux has them all.
#[cfg(target_os = "linux")]
fn from(last: u8, port: u16) -> TcpStream {
    use std::net::SocketAddr;
    let socket = rustix_socket(last);
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    rustix::net::connect(&socket, &at).expect("there");
    TcpStream::from(socket)
}

#[cfg(target_os = "linux")]
fn rustix_socket(last: u8) -> std::os::fd::OwnedFd {
    use rustix::net::{AddressFamily, SocketType, bind, socket};
    use std::net::SocketAddr;
    let made = socket(AddressFamily::INET, SocketType::STREAM, None).expect("a socket");
    bind(&made, &SocketAddr::from((Ipv4Addr::new(127, 0, 0, last), 0))).expect("an address");
    made
}

/// Whether the desk still holds it: nothing came, and it is not closed.
#[cfg(target_os = "linux")]
fn is_held(mut socket: &TcpStream) -> bool {
    socket.set_read_timeout(Some(Duration::from_millis(50))).expect("a time");
    socket.read(&mut [0; 8]).is_err_and(|why| why.kind() == std::io::ErrorKind::WouldBlock)
}

/// `stalledHandshakesCannotShutOutAPinnedPhone`.
#[cfg(target_os = "linux")]
#[test]
fn stalled_handshakes_cannot_shut_out_a_pinned_phone() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    eventually("the pairing's place is free", || true);
    thread::sleep(Duration::from_millis(100));
    let began = Instant::now();
    let stalled: Vec<TcpStream> = (0..remote_server::MOST_OPEN)
        .map(|n| from(2 + (n / remote_server::UNPROVED_PER_ADDRESS) as u8, one.port()))
        .collect();
    // One that drips is no better than one that is silent.
    let mut drips = stalled[4].try_clone().expect("both ways");
    let dripping = thread::spawn(move || {
        while drips.write_all(&[0x16]).is_ok() && began.elapsed() < Duration::from_secs(30) {
            thread::sleep(Duration::from_secs(1));
        }
    });
    thread::sleep(Duration::from_millis(200));
    assert!(stalled.iter().all(is_held));
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    assert!(!is_held(&stalled[0]) && stalled[1..].iter().all(is_held), "the oldest gave up its place");
    for mut socket in &stalled {
        socket.set_read_timeout(Some(Duration::from_secs(15))).expect("a time");
        let mut said = Vec::new();
        let _ = socket.read_to_end(&mut said);
        assert!(said.len() < 64);
    }
    let took = began.elapsed();
    assert!(took < remote_server::HANDSHAKE + Duration::from_secs(3), "closed by the handshake's deadline: {took:?}");
    dripping.join().expect("closed too");
    line.send(&encode(&stop()));
    assert_eq!(line.read().as_deref(), Some(r#"{"ok":"done"}"#), "a pinned phone may be silent for longer");
}

/// `oneAddressCannotFloodTheDoor`.
#[cfg(target_os = "linux")]
#[test]
fn one_address_cannot_flood_the_door() {
    let one = Open::new();
    let neighbour = from(8, one.port());
    let flood: Vec<TcpStream> = (0..40).map(|_| from(9, one.port())).collect();
    eventually("all but its share are turned away", || {
        flood.iter().filter(|s| is_held(s)).count() == remote_server::UNPROVED_PER_ADDRESS
    });
    assert!(is_held(&neighbour), "another address keeps its place");
    let logged = one.logged();
    assert_eq!(logged.matches("too many connections at once").count(), 1, "said once a minute: {logged}");
    one.desk.later.store(61_000, Ordering::SeqCst);
    let _again = from(9, one.port());
    eventually("said again, with how many since", || one.logged().contains("(38 in the last minute)"));
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    Raw::new(&one, &phone).nonce();
}

/// `aStrangerInThePairingWindowStaysUnproved`.
#[cfg(target_os = "linux")]
#[test]
fn a_stranger_in_the_pairing_window_stays_unproved() {
    let one = Open::new();
    one.window();
    let strangers: Vec<_> =
        (0..4).filter_map(|_| Raw::over(from(7, one.port()), &Phone::new(&one.print()).tls).ok()).collect();
    thread::sleep(Duration::from_millis(200));
    let held = strangers.iter().filter(|s| is_held(&s.0.sock)).count();
    assert!(held <= remote_server::UNPROVED_PER_ADDRESS, "window or not: {held}");
}

/// The door end: the same handshake, on this device alone, and never pairing.
#[test]
fn the_door_end_knows_only_pinned_phones() {
    let one = Open::new();
    let (phone, stranger) = (Phone::new(&one.print()), Phone::new(&one.print()));
    one.pair(&phone);
    assert_eq!(one.server.door_port(), None);
    let port = one.server.start_door_end().expect("open");
    assert_eq!((one.server.start_door_end(), one.server.door_port()), (Ok(port), Some(port)));
    let mut line = Raw::over(TcpStream::connect((HERE, port)).expect("there"), &phone.tls).expect("in");
    line.nonce();
    line.send(&encode(&stop()));
    assert_eq!(line.read().as_deref(), Some(r#"{"ok":"done"}"#));
    // The window is the home network's: open, it lets nobody in here.
    let code = Code { port: i32::from(port), ..one.window() };
    let said = phone_link::pair(&code, &stranger.tls, "x", &print(&stranger.who), &stranger.approval_public());
    assert!(said.is_err() && one.devices().len() == 1 && one.server.window_left() > 0);
}

/// Closed, nobody is heard and nothing listens.
#[test]
fn closed_it_listens_no_more() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let end = one.server.start_door_end().expect("open");
    let mut line = Raw::new(&one, &phone);
    line.nonce();
    let port = one.port();
    drop(one);
    assert_eq!(line.read(), None);
    for port in [port, end] {
        eventually("shut", || TcpStream::connect((HERE, port)).is_err());
    }
}

/// A desk that ends its line right after an answer: what it answered stands, though the next nonce never came (B1198). One that
/// ends it before leaves the message sent and not answered.
#[test]
fn an_answer_stands_though_the_line_ends_after_it() {
    for answers in [true, false] {
        let desk = made("A desk");
        let config =
            Arc::new(identity::desk_end(desk.clone(), Box::new(|_| true), Box::new(|| false)).expect("a desk"));
        let door = std::net::TcpListener::bind((HERE, 0)).expect("a port");
        let port = door.local_addr().expect("its address").port();
        let done = thread::spawn(move || {
            let (socket, _) = door.accept().expect("a phone");
            let mut tls = StreamOwned::new(ServerConnection::new(config).expect("an end"), socket);
            tls.write_all(b"{\"nonce\":\"n1\"}\n").and_then(|()| tls.flush()).expect("said");
            let mut one = [0];
            while tls.read(&mut one).expect("a message") == 1 && one[0] != b'\n' {}
            if answers {
                tls.write_all(b"{\"ok\":\"Stopping.\"}\n").expect("said");
            }
            tls.conn.send_close_notify();
            let _ = tls.flush();
        });
        let phone = Phone::new(&print(&desk));
        let mut link = PhoneLink::open("127.0.0.1", port, &phone.tls, Box::new(|_| {})).expect("a line");
        let said = link.send(&stop(), now(), &mut |_| Err("never asked".into()));
        done.join().expect("the desk");
        assert_eq!(
            (said.ok().and_then(|reply| reply.ok), link.unanswered()),
            if answers { (Some("Stopping.".into()), false) } else { (None, true) }
        );
        // One that never left says so, whatever became of the one before.
        let two_ways = remote_messages::decode(r#"{"type":"schedule","id":"a/b","op":"pause","print":"p"}"#);
        let said = link.send(&two_ways.expect("a message"), now(), &mut |_| Err("never asked".into()));
        assert!(said.expect("refused here").refused.is_some() && !link.unanswered());
    }
}

// ---- `RemoteThroughDoorTest`, past a small door of the test's own: the Lounge's is its own crate's to hold ----

/// How the test's door answers.
#[derive(Clone, Copy, PartialEq)]
enum Answers {
    /// As it should, and hands the phone on.
    Well,
    /// It lets nobody through.
    Closed,
    /// With the proof of another key.
    Falsely,
    /// Not at all.
    Never,
}

/// A door on this device: its address, and what was asked of it.
fn a_door(end: u16, how: Answers) -> (String, Arc<Mutex<Vec<String>>>) {
    let door = std::net::TcpListener::bind((HERE, 0)).expect("a port");
    let url = format!("ws://{}/remote", door.local_addr().expect("its address"));
    let asked = Arc::new(Mutex::new(Vec::new()));
    let hears = asked.clone();
    thread::spawn(move || {
        for phone in door.incoming().flatten() {
            let hears = hears.clone();
            thread::spawn(move || {
                let mut phone = phone;
                let (mut came, mut one) = (Vec::new(), [0]);
                while !came.ends_with(b"\r\n\r\n") && phone.read(&mut one).is_ok_and(|n| n == 1) {
                    came.push(one[0]);
                }
                let head = String::from_utf8(came).expect("words");
                hears.lock().expect("mine").push(head.clone());
                let key = head.split("Sec-WebSocket-Key: ").nth(1).and_then(|k| k.split("\r\n").next()).expect("a key");
                let key = if how == Answers::Falsely { "another" } else { key };
                match how {
                    Answers::Never => thread::sleep(Duration::from_secs(30)),
                    Answers::Closed => drop(phone.write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")),
                    Answers::Well | Answers::Falsely => {
                        let said = format!(
                            "HTTP/1.1 101 Switching Protocols\r\nupgrade: websocket\r\nsec-websocket-accept: {}\r\n\r\n",
                            door_relay::proof(key)
                        );
                        phone.write_all(said.as_bytes()).expect("answered");
                        let _ = door_relay::carry(phone, Vec::new(), end, &Arc::default());
                    }
                }
            });
        }
    });
    (url, asked)
}

fn through(url: &str, tls: &Arc<ClientConfig>) -> Result<PhoneLink, String> {
    PhoneLink::open_through_door(url, tls, Box::new(|_| {}))
}

/// `aPairedPhoneTalksSignedThroughTheDoorWithoutThePasscode`.
#[test]
fn a_paired_phone_talks_signed_through_the_door_without_the_passcode() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    one.pair(&phone);
    let (url, asked) = a_door(one.server.start_door_end().expect("open"), Answers::Well);
    let feeds = Arc::new(Mutex::new(Vec::new()));
    let hears = feeds.clone();
    // More than one frame holds, and more than one record.
    let long = "x".repeat(60_000);
    *one.desk.feed.lock().expect("mine") = feed(&[&long]);
    let shown = Box::new(move |feed: RemoteFeed| hears.lock().expect("mine").push(feed));
    let mut link = PhoneLink::open_through_door(&url, &phone.tls, shown).expect("a line");
    let mut sign = |data: &[u8]| phone.approval.sign(data);
    let mut send = |m: &RemoteMessage, at: i64| link.send(m, at, &mut sign).expect("answered");
    assert_eq!(send(&stop(), now()).ok.as_deref(), Some("done"));
    assert_eq!(send(&start("read the field", 45, None), now()).ok.as_deref(), Some("done"));
    assert!(send(&start("late", 45, None), now() - 600_000).refused.is_some());
    let everything = Start { profile: "everything".into(), brief: "x".into(), minutes: 4, ..plain_start() };
    assert!(send(&RemoteMessage::Start(everything), now()).refused.is_some());
    assert_eq!(one.applied(), 2);
    eventually("shown", || feeds.lock().expect("mine").iter().any(|f| f.profiles[0].name.len() == long.len()));
    // What the door is told is a way through and nothing of the phone's.
    let asked = asked.lock().expect("mine").join("");
    assert!(asked.starts_with("GET /remote HTTP/1.1\r\nHost: 127.0.0.1:") && !asked.contains("Origin"), "{asked}");
    for asks in ["Upgrade: websocket", "Connection: Upgrade", "Sec-WebSocket-Version: 13"] {
        assert!(asked.contains(&format!("\r\n{asks}\r\n")), "{asked}");
    }
    assert!(!asked.contains(&identity::base64(&[0; 16])), "a key of its own");
    assert!(
        !asked.contains(&print(&phone.who))
            && !asked.contains(&one.print())
            && !asked.to_lowercase().contains("cookie")
    );
}

fn plain_start() -> Start {
    match start("x", 1, None) {
        RemoteMessage::Start(start) => start,
        _ => unreachable!(),
    }
}

/// `noPhonePairsThroughTheDoor`, `anotherCertificateIsRefusedBothWaysThroughTheDoor`,
/// `aRevokedPhoneIsCutOffLiveThroughTheDoor`.
#[test]
fn the_door_changes_nothing_of_who_may_come_in() {
    quick(Duration::from_secs(3), || {
        let one = Open::new();
        let (url, _) = a_door(one.server.start_door_end().expect("open"), Answers::Well);
        let (phone, stranger) = (Phone::new(&one.print()), Phone::new(&one.print()));
        one.window();
        let mut sign = |data: &[u8]| phone.approval.sign(data);
        let refused = |phone: &Phone| {
            through(&url, &phone.tls).and_then(|mut l| l.send(&stop(), now(), &mut |d| phone.approval.sign(d))).is_err()
        };
        assert!(refused(&stranger) && one.devices().is_empty() && one.server.window_left() > 0);
        let gone = one.pair(&phone);
        assert!(refused(&stranger));
        // Pinned to another desk: the phone refuses this one.
        let elsewhere = identity::phone_end(phone.who.clone(), &print(&made("x"))).expect("a phone");
        assert!(through(&url, &Arc::new(elsewhere)).is_err());
        let mut link = through(&url, &phone.tls).expect("a line");
        assert_eq!(link.send(&stop(), now(), &mut sign).expect("answered").ok.as_deref(), Some("done"));
        one.server.revoke(&gone.fingerprint).expect("let go");
        let began = Instant::now();
        let cut = link.send(&stop(), now(), &mut sign).is_err();
        let took = began.elapsed();
        assert!(cut, "cut off live");
        assert!(refused(&phone));
        assert_eq!(one.applied(), 1);
        took
    });
}

/// A door that is closed, lies, or says nothing.
#[test]
fn a_door_that_does_not_open_is_said_so() {
    let one = Open::new();
    let phone = Phone::new(&one.print());
    let why = |how| through(&a_door(1, how).0, &phone.tls).expect_err("no way through");
    assert_eq!(why(Answers::Closed), "The door refused the remote (403).");
    assert_eq!(why(Answers::Falsely), "What answered is no door of Neue's.");
    quick(phone_link::TIMEOUT + Duration::from_secs(2), || {
        let began = Instant::now();
        assert_eq!(why(Answers::Never), "The door did not answer.");
        began.elapsed()
    });
    // Its desk's end is not there.
    assert!(through(&a_door(1, Answers::Well).0, &phone.tls).is_err());
    for not in ["ws://192.0.2.1/remote", "https://made-up.example/remote", "x"] {
        assert_eq!(through(not, &phone.tls).expect_err("none"), "That is no address of a door.");
    }
}

// ---- `MailSealTest` ----

/// `theDesksFeedOpensAgainstItsPin`, `aFeedWithABadSignatureIsNotShown`, `aReplyFileSwappedInIsNotBelieved`.
#[test]
fn what_the_desk_seals_opens_against_its_pin_and_nothing_else_does() {
    let (desk, other) = (made("A desk"), made("another desk"));
    let (pin, feed) = (print(&desk), feed(&["study"]));
    let path = remote_mail::FEED;
    let sealed = identity::seal(&*desk, path, &feed).expect("sealed");
    let open = |text: &str, path: &str| identity::open_seal(Some(text), path, &pin);
    assert_eq!(open(&sealed, path).as_deref(), Some(feed.as_str()));
    assert_eq!(identity::open_seal(Some(&sealed), path, &pin.to_uppercase()).as_deref(), Some(feed.as_str()));
    // Planted whole; sealed by another desk; the desk's certificate and another's signature; changed after.
    assert_eq!(open(&feed, path), None);
    let theirs = identity::seal(&*other, path, &feed).expect("sealed");
    assert_eq!(open(&theirs, path), None);
    let parts = |text: &str| remote_mail::read_sealed(Some(text)).expect("a seal");
    let mixed = remote_mail::Sealed { sig: parts(&theirs).sig, ..parts(&sealed) };
    assert_eq!(open(&remote_mail::write_sealed(&mixed).expect("written"), path), None);
    let changed = remote_mail::Sealed { payload: feed.replace("study", "other"), ..parts(&sealed) };
    assert_eq!(open(&remote_mail::write_sealed(&changed).expect("written"), path), None);
    assert_eq!((open("{", path), identity::open_seal(None, path, &pin)), (None, None));
    // One phone's replies in another's file, or in the feed's place.
    let (a, b) = (remote_mail::replies(&"a".repeat(16)), remote_mail::replies(&"b".repeat(16)));
    let for_a = identity::seal(&*desk, &a, "replies").expect("sealed");
    assert_eq!(open(&for_a, &a).as_deref(), Some("replies"));
    assert_eq!((open(&for_a, &b), open(&for_a, path)), (None, None));
}

/// Nothing of a key is said by what holds one.
#[test]
fn a_key_is_never_shown() {
    let who = made("A desk");
    assert_eq!(format!("{who:?}"), "Identity");
    let request = Request { name: "x".into(), proof: "p".into(), approval_key: "k".into() };
    assert!(remote_pairing::encode(&request).is_ok());
}
