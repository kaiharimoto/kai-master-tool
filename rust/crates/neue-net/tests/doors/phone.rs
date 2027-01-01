//! The paired phone's door: a handshake damaged on its way or made up, a certificate that is not one, what an unpaired phone
//! says in the window, what a paired one says, and what a desk says to its phone.

use std::io;
use std::net::IpAddr;
use std::thread;

use neue_core::ai::remote::remote_approval::{self, Approval};
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::remote_feed::{self, Profile, RemoteFeed};
use neue_core::ai::remote::remote_messages::{self, RemoteMessage, Stop};
use neue_core::ai::remote::remote_pairing::{self, Code, Request};
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};
use neue_net::remote_server::{Desk, RemoteServer};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, ServerConnection, StreamOwned};

use super::*;

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const NOW: i64 = 1_700_000_000_000;

#[derive(Default)]
struct Told {
    devices: Mutex<Vec<RemoteDevice>>,
    applied: Mutex<Vec<RemoteMessage>>,
}

fn its<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

struct TheDesk(Arc<Told>);

impl Desk for TheDesk {
    fn devices(&self) -> Vec<RemoteDevice> {
        its(&self.0.devices).clone()
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        *its(&self.0.devices) = devices.to_vec();
        Ok(())
    }

    fn profiles(&self) -> Vec<String> {
        vec!["study".into()]
    }

    fn apply(&self, _: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        its(&self.0.applied).push(message.clone());
        Ok("done".into())
    }

    fn log(&self, line: &str) {
        assert!(!line.contains(['\r', '\n']), "a line of the log is two: {line:?}");
    }

    fn feed(&self) -> String {
        a_feed()
    }

    fn now(&self) -> i64 {
        NOW
    }
}

fn a_feed() -> String {
    let profiles = vec![Profile { name: "study".into(), minutes: 45 }];
    remote_feed::encode(&RemoteFeed { profiles, ..RemoteFeed::default() }).expect("a feed")
}

fn made(name: &str) -> Arc<Identity> {
    Arc::new(Identity::make(name, NOW).expect("made"))
}

fn print(who: &dyn Signs) -> String {
    identity::fingerprint(who.certificate())
}

/// One whose certificate is `0`, and whose key is another's.
#[derive(Debug)]
struct Shows(Vec<u8>, Arc<Identity>);

impl Signs for Shows {
    fn certificate(&self) -> &[u8] {
        &self.0
    }

    fn sign(&self, data: &[u8]) -> Result<Vec<u8>, String> {
        self.1.sign(data)
    }
}

/// A socket on whose way one byte is changed, the first time so many went by.
struct Changed(TcpStream, Option<(usize, u8)>);

impl Read for Changed {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.0.read(into)
    }
}

impl Write for Changed {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        let mut words = from.to_vec();
        if let Some((at, bits)) = self.1 {
            if let Some(b) = words.get_mut(at) {
                *b ^= bits;
                self.1 = None;
            } else {
                self.1 = Some((at - words.len(), bits));
            }
        }
        self.0.write_all(&words)?;
        Ok(from.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

type Talks = StreamOwned<ClientConnection, Changed>;

/// A line to the desk at `at`, once its handshake is over.
fn line(at: SocketAddr, tls: &Arc<ClientConfig>, change: Option<(usize, u8)>) -> Option<Talks> {
    let socket = TcpStream::connect(at).expect("let in");
    socket.set_nodelay(true).expect("at once");
    socket.set_read_timeout(Some(SOON)).expect("a time");
    let client = ClientConnection::new(Arc::clone(tls), ServerName::from(HERE)).expect("a client");
    let mut tls = StreamOwned::new(client, Changed(socket, change));
    while tls.conn.is_handshaking() {
        tls.conn.complete_io(&mut tls.sock).ok()?;
    }
    Some(tls)
}

/// `words` said through it, and all that comes back until it ends.
fn says(tls: &mut Talks, words: &[u8]) -> String {
    let _ = tls.write_all(words).and_then(|()| tls.flush());
    tls.conn.send_close_notify();
    let _ = tls.flush();
    let (mut said, began) = (Vec::new(), Instant::now());
    let _ = tls.read_to_end(&mut said);
    assert!(began.elapsed() < SOON, "no end to it: {}", shown(words));
    String::from_utf8(said).expect("a desk's words")
}

fn first_line(tls: &mut Talks) -> String {
    let (mut line, mut one) = (Vec::new(), [0]);
    while tls.read(&mut one).is_ok_and(|n| n == 1) && one[0] != b'\n' {
        line.push(one[0]);
    }
    String::from_utf8(line).expect("a desk's words")
}

fn is_nonce(line: &str) -> Option<&str> {
    line.strip_prefix("{\"nonce\":\"")?.strip_suffix("\"}")
}

/// What a phone says, before any of it is signed.
const MESSAGES: &[&str] = &[
    r#"{"type":"stop","conversation":"s1","task":"t2"}"#,
    r#"{"type":"start","profile":"study","brief":"read the field","minutes":30,"deck":"d1","deckName":"Lanterns"}"#,
    r#"{"type":"answer","conversation":"s1","question":"q1","reply":"yes","print":"ab12"}"#,
    r#"{"type":"answer","conversation":"s1","question":"q1","reply":"no"}"#,
    r#"{"type":"review","conversation":"s1","change":"3","keep":true,"print":"ab12"}"#,
    r#"{"type":"schedule","id":"n1","op":"pause","print":"ab12"}"#,
    r#"{"type":"decide","deck":"d1","id":"i1","yes":true,"print":"ab12","parts":["i1/ab","i2/cd"]}"#,
];

pub(super) fn knocked(how: (i64, Duration, usize)) {
    let (who, told) = (made("A desk"), Arc::<Told>::default());
    let server = RemoteServer::new(who.clone(), Box::new(TheDesk(Arc::clone(&told))));
    let at = server.start(HERE, 0).expect("open");
    let (phone, approves) = (made("A phone"), made("Its approval key"));
    let tls = Arc::new(identity::phone_end(phone.clone(), &print(&*who)).expect("a phone"));
    let code = || remote_pairing::read(&server.open_window(HERE).expect("a window")).expect("a code");
    let public = approves.public().expect("a key");
    phone_link::pair(&code(), &tls, "A made-up phone", &print(&*phone), &public).expect("paired");
    let stop = format!("{}\n", MESSAGES[0]);
    let whole = || {
        let mut one = line(at, &tls, None).expect("a handshake");
        let said = says(&mut one, stop.as_bytes());
        assert!(said.contains("{\"ok\":\"done\"}"), "a whole message: {said}");
        assert_eq!(its(&told.applied).drain(..).len(), 1);
    };
    whole();
    let paired = its(&told.devices).clone();

    let mut hello = Vec::new();
    ClientConnection::new(Arc::clone(&tls), ServerName::from(HERE))
        .expect("one")
        .write_tls(&mut hello)
        .expect("written");
    knocks("the phone's door, before the handshake", &[hello.clone(), hello.repeat(2)], how, |s| {
        // Whoever has not shown who they are hears the handshake and its alarms, and never a word of the desk's.
        let said = said_to(at, s);
        assert!(!has(&said, b"nonce") && !has(&said, b"refused"), "a word to nobody: {}", shown(s));
        assert!(its(&told.applied).is_empty() && *its(&told.devices) == paired);
    });
    whole();

    handshakes(at, &tls, &told, how);
    whole();
    strangers(&server, at, (&who, &told), how);
    whole();
    spoken(at, &tls, (&told, &approves), how);
    whole();
    drop(server);
    heard_by_the_phone(&who, &phone, how);
}

/// Bytes changed on the way of a handshake that is right, and of what follows it: the desk does what was said, or nothing.
fn handshakes(at: SocketAddr, tls: &Arc<ClientConfig>, told: &Told, (seed, lasts, least): (i64, Duration, usize)) {
    let mut dice = Random::new(seed);
    let (since, mut times, mut done) = (Instant::now(), 0, 0);
    let said = RemoteMessage::Stop(Stop { conversation: "s1".into(), task: "t2".into() });
    while times < least / 4 || since.elapsed() < lasts {
        let change = (below(&mut dice, 1_700), 1_u8 << below(&mut dice, 8));
        let began = Instant::now();
        if let Some(mut one) = line(at, tls, Some(change)) {
            says(&mut one, format!("{}\n", MESSAGES[0]).as_bytes());
        }
        assert!(began.elapsed() < SOON, "no end to it: {change:?}");
        for did in its(&told.applied).drain(..) {
            assert!(did == said, "another thing was done: {did:?}, {change:?}");
            done += 1;
        }
        nothing_fell("a handshake changed on its way", &format!("{change:?}"));
        times += 1;
    }
    println!("a handshake changed on its way: {times} times, {:?}, {done} done as they were said", since.elapsed());
}

/// In the window: certificates that are none, and requests that are not right. Nobody is paired who did not read the code.
fn strangers(server: &RemoteServer, at: SocketAddr, (who, told): (&Arc<Identity>, &Told), how: (i64, Duration, usize)) {
    let before = its(&told.devices).clone();
    let code: std::cell::RefCell<Option<Code>> = std::cell::RefCell::default();
    let window = || {
        if server.window_left() == 0 {
            let words = server.open_window(HERE).expect("a window");
            *code.borrow_mut() = remote_pairing::read(&words);
        }
        code.borrow().clone().expect("a code")
    };
    let key = made("A stranger");
    let certificate = key.certificate().to_vec();
    let few = (how.0, how.1, how.2 / 4);
    let let_in = AtomicUsize::new(0);
    knocks("a stranger's certificate", &[certificate.clone(), who.certificate().to_vec()], few, |s| {
        window();
        let shows = Arc::new(Shows(s.to_vec(), Arc::clone(&key)));
        let Ok(tls) = identity::phone_end(shows, &print(&**who)) else { return };
        let Some(mut one) = line(at, &Arc::new(tls), None) else { return };
        if says(&mut one, b"{}\n").contains("refused") {
            let_in.fetch_add(1, Ordering::SeqCst);
            // A point's first byte says how it is written: 6 and 7 are 4 with a side of the curve named beside it, the same key.
            let its_key = identity::public_key(s).map(|key| {
                let mut key = key.to_vec();
                key[26] = if matches!(key[26], 6 | 7) { 4 } else { key[26] };
                key
            });
            assert_eq!(its_key, key.public().ok(), "a key it does not have: {}", shown(s));
        }
        assert!(*its(&told.devices) == before, "paired: {}", shown(s));
    });
    println!("  {} of them kept their key, and were told why they are not paired", let_in.load(Ordering::SeqCst));

    let tls = Arc::new(identity::phone_end(key.clone(), &print(&**who)).expect("a phone"));
    let pairs = AtomicUsize::new(0);
    let asks = |secret: &[u8]| {
        let proof = identity::base64(&remote_pairing::proof(secret, &print(&*key)));
        let request = Request { name: "A made-up phone".into(), proof, approval_key: identity::base64(&[7; 91]) };
        format!("{}\n", remote_pairing::encode(&request).expect("plain")).into_bytes()
    };
    // The same faults on the right code's request, which is another each time a window is opened.
    let other = asks(&[1; remote_pairing::SECRET_BYTES]);
    let mark = remote_pairing::proof(&[1; remote_pairing::SECRET_BYTES], &print(&*key));
    knocks("a stranger's request to pair", &[other, b"{\"proof\":\"\"}\n".to_vec()], few, |s| {
        let right = identity::base64(&remote_pairing::proof(&window().secret, &print(&*key)));
        let s = replaced(s, identity::base64(&mark).as_bytes(), right.as_bytes());
        let mut one = line(at, &tls, None).expect("a handshake in the window");
        let said = says(&mut one, &s);
        assert!(said.lines().count() <= 1, "{said}");
        let now = its(&told.devices).clone();
        assert_eq!(said.contains("\"paired\""), now.len() > before.len(), "{said}: {}", shown(&s));
        if now.len() > before.len() {
            pairs.fetch_add(1, Ordering::SeqCst);
            assert!(has(&s, right.as_bytes()), "without the code: {}", shown(&s));
            assert_eq!(now.last().map(|d| d.fingerprint.clone()), Some(print(&*key)));
            server.revoke(&print(&*key)).expect("let go");
        }
        assert!(*its(&told.devices) == before, "who was paired is as before");
    });
    println!("  {} of them still held the code, and paired", pairs.load(Ordering::SeqCst));
    server.close_window();
}

fn replaced(all: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    match all.windows(from.len()).position(|w| w == from) {
        Some(at) => [&all[..at], to, &all[at + from.len()..]].concat(),
        None => all.to_vec(),
    }
}

/// What a paired phone says, right and then damaged: nothing that wants its owner's yes is done but as it was signed, and
/// nothing twice.
fn spoken(at: SocketAddr, tls: &Arc<ClientConfig>, (told, key): (&Told, &Identity), how: (i64, Duration, usize)) {
    let (seed, lasts, least) = how;
    let mut dice = Random::new(seed);
    let (began, mut times, mut done) = (Instant::now(), 0, [0, 0]);
    while times < least / 2 || began.elapsed() < lasts {
        let mut one = line(at, tls, None).expect("a handshake");
        let first = first_line(&mut one);
        let nonce = is_nonce(&first).expect("a nonce").to_string();
        let mut owners = Vec::new();
        let all: Vec<Vec<u8>> = (MESSAGES.iter())
            .map(|m| {
                let message = remote_messages::decode(m).expect("a message");
                let Some((kind, id)) = remote_messages::approves(&message) else {
                    return format!("{m}\n").into_bytes();
                };
                let bytes = remote_approval::signed(kind, &id, &nonce, NOW).expect("plain");
                let signature = identity::base64(&key.sign(&bytes).expect("signed"));
                let approval = Approval { nonce: nonce.clone(), time: NOW, signature };
                let mut signed = message;
                phone_approves(&mut signed, approval);
                owners.push((kind, id));
                format!("{}\n", remote_messages::encode(&signed).expect("a message")).into_bytes()
            })
            .collect();
        let mut s: Vec<u8> = (0..=below(&mut dice, 3)).flat_map(|_| all[below(&mut dice, all.len())].clone()).collect();
        // Some go as they are.
        for _ in 0..below(&mut dice, 4) {
            s = spoilt(&s, &all, &mut dice);
        }
        let said = says(&mut one, &s);
        let lines = s.split(|b| *b == b'\n').count();
        let answers = said.lines().filter(|l| l.starts_with("{\"ok\"") || l.starts_with("{\"refused\"")).count();
        assert!(answers <= lines, "{answers} answers to {}", shown(&s));
        for l in said.lines() {
            let known =
                is_nonce(l).is_some() || ["{\"ok\":", "{\"refused\":", "{\"feed\":"].iter().any(|k| l.starts_with(k));
            assert!(known, "no word of a desk's: {l:?} to {}", shown(&s));
        }
        let did: Vec<RemoteMessage> = its(&told.applied).drain(..).collect();
        let grants: Vec<_> = did.iter().filter_map(remote_messages::approves).collect();
        assert!(grants.iter().all(|g| owners.contains(g)), "never signed: {grants:?} of {}", shown(&s));
        assert!(grants.len() <= 1, "one nonce, twice: {grants:?} of {}", shown(&s));
        done[0] += did.len() - grants.len();
        done[1] += grants.len();
        nothing_fell("a paired phone", &shown(&s));
        times += 1;
    }
    assert!(done[1] > 0, "none was granted, so nothing was tried");
    println!("a paired phone: {times} times, {:?}, {} done unsigned, {} signed", began.elapsed(), done[0], done[1]);
}

fn phone_approves(m: &mut RemoteMessage, approval: Approval) {
    let its = match m {
        RemoteMessage::Start(m) => &mut m.approval,
        RemoteMessage::Answer(m) => &mut m.approval,
        RemoteMessage::Review(m) => &mut m.approval,
        RemoteMessage::Schedule(m) => &mut m.approval,
        RemoteMessage::Decide(m) => &mut m.approval,
        _ => return,
    };
    *its = Some(approval);
}

/// A desk that says damaged things to its phone: the phone is told that it did not answer, and does not fall.
fn heard_by_the_phone(who: &Arc<Identity>, phone: &Arc<Identity>, how: (i64, Duration, usize)) {
    let config = identity::desk_end(who.clone(), Box::new(|_| true), Box::new(|| false)).expect("a desk");
    let config = Arc::new(config);
    let door = std::net::TcpListener::bind((HERE, 0)).expect("a port");
    let at = door.local_addr().expect("its address");
    let tls = Arc::new(identity::phone_end(phone.clone(), &print(&**who)).expect("a phone"));
    let whole = format!("{{\"feed\":{}}}\n{{\"nonce\":\"ab\"}}\n{{\"ok\":\"done\"}}\n{{\"nonce\":\"cd\"}}\n", a_feed());
    let refused = "{\"nonce\":\"ab\"}\n{\"refused\":\"it is late\"}\n{\"nonce\":\"cd\"}\n".to_string();
    let hears = |s: &[u8]| {
        thread::scope(|both| {
            both.spawn(|| {
                let (socket, _) = door.accept().expect("its phone");
                socket.set_read_timeout(Some(SOON)).expect("a time");
                let mut desk = StreamOwned::new(ServerConnection::new(Arc::clone(&config)).expect("one"), socket);
                let _ = desk.write_all(s).and_then(|()| desk.flush());
                desk.conn.send_close_notify();
                let _ = desk.flush();
                // Until the phone goes.
                let _ = desk.read_to_end(&mut Vec::new());
            });
            let began = Instant::now();
            let feeds = Arc::new(AtomicUsize::new(0));
            let seen = Arc::clone(&feeds);
            let shown_to = Box::new(move |_| {
                seen.fetch_add(1, Ordering::SeqCst);
            });
            let mut link = PhoneLink::open("127.0.0.1", at.port(), &tls, shown_to).expect("a line");
            let stop = RemoteMessage::Stop(Stop { conversation: "s1".into(), task: String::new() });
            let reply = link.send(&stop, NOW, &mut |_| Err("nothing to sign".into()));
            assert!(began.elapsed() < SOON, "no end to it: {}", shown(s));
            (reply.ok().map(|r| (r.ok, r.refused)), feeds.load(Ordering::SeqCst))
        })
    };
    let well = || {
        assert_eq!(hears(whole.as_bytes()), (Some((Some("done".into()), None)), 1));
        assert_eq!(hears(refused.as_bytes()), (Some((None, Some("it is late".into()))), 0));
    };
    well();
    knocks(
        "a phone, of its desk",
        &[whole.clone().into_bytes(), refused.clone().into_bytes()],
        (how.0, how.1, how.2 / 4),
        |s| {
            hears(s);
        },
    );
    well();
}
