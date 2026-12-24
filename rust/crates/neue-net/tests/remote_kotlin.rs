//! What Kotlin wrote for the remote, read as it is (`fixtures/remote/kotlin.json`, by `RemoteExchangeTest`): kai's phone is
//! paired with a desk whose key and certificate Kotlin made. And the two apps talking, each as the desk and as the phone,
//! when both are here (`tools/rewrite/remote-talk.sh`). Every name and key was made up for it.

use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::ai::remote::remote_approval;
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_core::ai::remote::remote_feed::{self, Profile, RemoteFeed};
use neue_core::ai::remote::remote_mail;
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::remote::remote_pairing;
use neue_net::identity::{self, Identity, Signs};
use neue_net::phone_link::{self, PhoneLink};
use neue_net::remote_server::{Desk, RemoteServer};
use serde_json::Value;

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

fn fixture(name: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/remote").join(name);
    fs::read_to_string(&at).unwrap_or_else(|why| panic!("{}: {why}", at.display()))
}

fn kotlin() -> Value {
    serde_json::from_str(&fixture("kotlin.json")).expect("JSON")
}

fn text<'a>(o: &'a Value, key: &str) -> &'a str {
    o[key].as_str().unwrap_or_else(|| panic!("no {key}"))
}

fn bytes(o: &Value, key: &str) -> Vec<u8> {
    identity::unbase64(text(o, key)).expect("base64")
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970").as_millis() as i64
}

/// Every certificate of Kotlin's: the same one by its number, its dates and its name, its key read and written back.
#[test]
fn kotlins_certificates_are_ours_byte_for_byte() {
    let all = kotlin();
    let all = all["certificates"].as_array().expect("some");
    assert_eq!(all.len(), 6);
    for one in all {
        let (key, certificate) = (bytes(one, "key"), bytes(one, "certificate"));
        assert_eq!(identity::fingerprint(&certificate), text(one, "fingerprint"));
        assert_eq!(identity::public_key(&certificate), Some(&bytes(one, "public")[..]));
        let own = Identity::read(&key, &certificate).expect("it reads");
        assert_eq!((own.pkcs8(), own.public()), (Ok(key.clone()), Ok(bytes(one, "public"))));
        let serial: [u8; 16] = bytes(one, "serial").try_into().expect("sixteen");
        let again =
            Identity::certify(&key, text(one, "name"), one["now"].as_i64().expect("when"), serial).expect("made");
        // All but the signature, which is another each time, and is checked by the key itself.
        let (whole, signed) = (tbs(&certificate), tbs(again.certificate()));
        assert_eq!(signed, whole, "{}", text(one, "name"));
        assert!(identity::signed_by(&bytes(one, "public"), whole, signature(&certificate)));
        assert!(identity::signed_by(&bytes(one, "public"), signed, signature(again.certificate())));
    }
}

/// How long a field is, and where it begins.
fn field(der: &[u8]) -> (usize, usize) {
    match der[1] {
        0x81 => (3, usize::from(der[2])),
        0x82 => (4, usize::from(der[2]) << 8 | usize::from(der[3])),
        n => (2, usize::from(n)),
    }
}

fn tbs(certificate: &[u8]) -> &[u8] {
    let inside = &certificate[field(certificate).0..];
    let (at, long) = field(inside);
    &inside[..at + long]
}

fn signature(certificate: &[u8]) -> &[u8] {
    let after = &certificate[field(certificate).0 + tbs(certificate).len()..];
    let (at, long) = field(after);
    let bits = &after[at + long..];
    &bits[field(bits).0 + 1..]
}

/// What is no certificate gives no key, wherever it is cut or added to.
#[test]
fn what_is_no_certificate_gives_no_key() {
    let all = kotlin();
    let whole = bytes(&all["certificates"][0], "certificate");
    for cut in 0..whole.len() {
        assert_eq!(identity::public_key(&whole[..cut]), None, "{cut}");
    }
    let more = [&whole[..], &[0]].concat();
    assert_eq!(identity::public_key(&more), None);
    // Any byte another: never more than a wrong key, and never a fault.
    for at in 0..whole.len() {
        for to in [0, 0x30, 0x7f, 0x81, 0x84, 0xff] {
            let mut other = whole.clone();
            other[at] = to;
            let _ = identity::public_key(&other);
        }
    }
    let key = bytes(&all["certificates"][0], "key");
    assert!(Identity::read(&key, &bytes(&all["certificates"][1], "certificate")).is_none(), "another's certificate");
    assert!(Identity::read(&key[1..], &whole).is_none());
}

#[test]
fn kotlins_seal_and_its_phones_signature_are_believed() {
    let all = kotlin();
    let (seal, approval) = (&all["seal"], &all["approval"]);
    let open = |path: &str, pin: &str| identity::open_seal(Some(text(seal, "text")), path, pin);
    let pin = text(seal, "fingerprint");
    assert_eq!(open(text(seal, "path"), pin).as_deref(), Some(text(seal, "payload")));
    assert_eq!((open("mail/desk/other.json", pin), open(text(seal, "path"), &"0".repeat(64))), (None, None));

    let time = approval["time"].as_i64().expect("when");
    let signed = |id: &str| remote_approval::signed(text(approval, "kind"), id, text(approval, "nonce"), time);
    let (public, signature) = (bytes(approval, "public"), bytes(approval, "signature"));
    let by = |id: &str| identity::signed_by(&public, &signed(id).expect("plain"), &signature);
    assert!(by(text(approval, "id")) && !by("study/60/a/b"));
    // A key in another form is none, though it is the same.
    let raw = &public[public.len() - 65..];
    assert!(!identity::signed_by(raw, &signed(text(approval, "id")).expect("plain"), &signature));
    assert!(!identity::signed_by(&[], b"", b""));
}

fn messages() -> Vec<RemoteMessage> {
    let all = fixture("messages.txt");
    all.lines().map(|line| remote_messages::decode(line).unwrap_or_else(|| panic!("{line}"))).collect()
}

#[derive(Default)]
struct Told {
    devices: Mutex<Vec<RemoteDevice>>,
    applied: Mutex<Vec<String>>,
}

struct TheDesk(Arc<Told>);

impl Desk for TheDesk {
    fn devices(&self) -> Vec<RemoteDevice> {
        self.0.devices.lock().expect("mine").clone()
    }

    fn save(&self, devices: &[RemoteDevice]) -> Result<(), String> {
        *self.0.devices.lock().expect("mine") = devices.to_vec();
        Ok(())
    }

    fn profiles(&self) -> Vec<String> {
        vec!["study".into()]
    }

    fn apply(&self, _: &RemoteDevice, message: &RemoteMessage) -> Result<String, String> {
        self.0.applied.lock().expect("mine").push(bare(message));
        Ok("done".into())
    }

    fn log(&self, _: &str) {}

    fn feed(&self) -> String {
        let profiles = vec![Profile { name: "study".into(), minutes: 45 }];
        remote_feed::encode(&RemoteFeed { profiles, ..RemoteFeed::default() }).expect("a feed")
    }

    fn now(&self) -> i64 {
        now()
    }
}

/// A message without the approval it carries.
fn bare(message: &RemoteMessage) -> String {
    let mut whole: Value = serde_json::from_str(&remote_messages::encode(message).expect("words")).expect("JSON");
    whole.as_object_mut().expect("an object").remove("approval");
    whole.to_string()
}

/// The desk that Kotlin's phone talks to here, its certificate one of Kotlin's, and the phone that talks to it.
fn play(phone_plays: impl FnOnce(&RemoteServer)) {
    let all = kotlin();
    let own = &all["certificates"][0];
    let who = Arc::new(Identity::read(&bytes(own, "key"), &bytes(own, "certificate")).expect("it reads"));
    let told = Arc::<Told>::default();
    let server = RemoteServer::new(who, Box::new(TheDesk(told.clone())));
    server.start(HERE, 0).expect("open");
    phone_plays(&server);
    let sent: Vec<String> = messages().iter().map(bare).collect();
    assert_eq!(*told.applied.lock().expect("mine"), sent);
    assert_eq!(told.devices.lock().expect("mine").len(), 1);
}

/// A phone of ours pairs with the desk `code` names, and sends every message there is.
fn send_all(code: &str) {
    let code = remote_pairing::read(code).expect("a code");
    let (who, approval) =
        (Arc::new(Identity::make("A phone", now()).expect("made")), Identity::make("k", now()).expect("made"));
    let tls = Arc::new(identity::phone_end(who.clone(), &code.desk_fingerprint).expect("a phone"));
    let print = identity::fingerprint(who.certificate());
    phone_link::pair(&code, &tls, "A Rust phone", &print, &approval.public().expect("a key")).expect("paired");
    let feeds = Arc::new(Mutex::new(Vec::new()));
    let hears = feeds.clone();
    let shown = Box::new(move |feed: RemoteFeed| hears.lock().expect("mine").push(feed));
    let port = u16::try_from(code.port).expect("a port");
    let mut link = PhoneLink::open(&code.address, port, &tls, shown).expect("a line");
    for message in messages() {
        let said = link.send(&message, now(), &mut |data| approval.sign(data)).expect("answered");
        assert_eq!(said.ok.as_deref(), Some("done"), "{message:?}: {said:?}");
    }
    let signed = messages().into_iter().find(|m| remote_messages::approves(m).is_some()).expect("one");
    assert!(link.send(&signed, now(), &mut |_| Ok(vec![0; 70])).expect("answered").refused.is_some());
    assert_eq!(feeds.lock().expect("mine").last().expect("a feed").profiles[0].name, "study");
}

/// Every message of `RemoteMessage`, through our own phone and our own desk, whose certificate is one of Kotlin's.
#[test]
fn every_message_goes_through() {
    let kinds: std::collections::BTreeSet<_> =
        messages().iter().map(std::mem::discriminant).map(|d| format!("{d:?}")).collect();
    assert_eq!(kinds.len(), 12, "each kind there is");
    play(|server| send_all(&server.open_window(HERE).expect("a window")));
}

/// `NEUE_REMOTE_TALK`: Kotlin's phone and our desk, then its desk and our phone, over this device's loopback.
#[test]
#[ignore = "both apps have to be here: tools/rewrite/remote-talk.sh"]
fn kotlin_and_this_app_talk_both_ways() {
    let folder = PathBuf::from(std::env::var_os("NEUE_REMOTE_TALK").expect("a folder"));
    let give = |name: &str, words: &str| {
        fs::write(folder.join(format!("{name}.part")), words).expect("written");
        fs::rename(folder.join(format!("{name}.part")), folder.join(name)).expect("given");
    };
    let waited = |name: &str| {
        let until = Instant::now() + Duration::from_mins(2);
        while !folder.join(name).is_file() {
            assert!(Instant::now() < until, "{name} never came");
            std::thread::sleep(Duration::from_millis(20));
        }
        fs::read_to_string(folder.join(name)).expect("read")
    };
    let desk = Identity::make("A Rust desk", now()).expect("made");
    let kept = [desk.pkcs8().expect("a key"), desk.certificate().to_vec()].map(|b| identity::base64(&b));
    give("rust.identity", &kept.join("\n"));
    play(|server| {
        let own = kotlin();
        let own = &own["certificates"][0];
        let who = Identity::read(&bytes(own, "key"), &bytes(own, "certificate")).expect("it reads");
        give("rust.seal", &identity::seal(&who, remote_mail::FEED, "sealed by Rust").expect("sealed"));
        give("rust.code", &server.open_window(HERE).expect("a window"));
        give("messages.txt", &fixture("messages.txt"));
        // Kotlin's desk opens once its phone is done with ours.
        waited("kotlin.code");
    });
    send_all(&waited("kotlin.code"));
    give("rust-phone.done", "ok");
    assert_eq!(waited("kotlin.done"), "ok");
}
