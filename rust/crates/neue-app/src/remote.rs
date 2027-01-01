//! The desk's door for its paired phones (`RemoteDoor.jvm.kt`), handed to the window's settings: the server is `neue-ai`'s, its
//! identity among the app's keys, and what a phone reaches of the desk by the files in the data folder ([`Standing`]). Made as
//! the window opens; nothing listens until the person opens it.

use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};

use neue_ai::remote::ai_files::AiFiles;
use neue_ai::remote::desk::OpenDeck;
use neue_ai::remote::remote_door::{Around, RemoteDoor};
use neue_ai::remote::standing::{Now as Told, Standing};
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::unwatched::Unwatched;
use neue_core::ai::remote::remote_devices::RemoteDevice;
use neue_net::identity::{Identity, Signs};
use neue_net::remote_server;
use neue_operator::desk::CrewWrites;
use neue_pages::library::now;
use neue_pages::remote::{Desk, Now, Paired};
use neue_pages::shell::Waker;
use neue_store::secrets::Secrets;

use neue_runs::crews::Runs;

/// What the desk's certificate is called.
const NAME: &str = "Neue Master Tool";

/// Where it stands: this computer's networks, its keys, its log and its clock.
struct Here {
    secrets: Secrets,
    log: fn(&str),
    addresses: fn() -> Vec<(String, IpAddr)>,
    newly: Newly,
}

/// The phones paired that the window was not told of yet, and what wakes it for one.
type Newly = Arc<Mutex<(Vec<Paired>, Option<Waker>)>>;

fn known(d: RemoteDevice) -> Paired {
    Paired { name: d.name, fingerprint: d.fingerprint, paired_at: d.paired_at, last_seen: d.last_seen }
}

impl Around for Here {
    fn addresses(&self) -> Vec<(String, IpAddr)> {
        (self.addresses)()
    }

    /// `RemoteServer.identity(…)`. One that could not be kept is none: its phones would not know this desk the next time.
    fn identity(&self) -> Result<Arc<dyn Signs>, String> {
        let put = |key: &str, value: String| self.secrets.put(key, &value);
        Ok(Arc::new(Identity::kept(|key| self.secrets.look(key), put, NAME, now())?))
    }

    fn log(&self, line: &str) {
        (self.log)(line);
    }

    fn paired(&self, device: &RemoteDevice) {
        let mut newly = self.newly.lock().unwrap_or_else(PoisonError::into_inner);
        newly.0.push(known(device.clone()));
        if let Some(waker) = &newly.1 {
            waker.wake();
        }
    }

    fn now(&self) -> i64 {
        now()
    }
}

/// The door, for the window.
pub struct Door {
    standing: Arc<Standing>,
    its: RemoteDoor,
    newly: Newly,
}

impl Door {
    /// The door of the app whose crews are `runs` and whose keys are `secrets`; `log` is its log's.
    pub fn new(runs: &Arc<Runs>, secrets: Secrets, log: fn(&str)) -> Self {
        // One hand on each of the crews' files: a phone's Keep and the desk's are one after the other.
        let files = runs.files();
        let standing = Standing::new(files.clone(), Box::new(runs.on_desk()), Box::new(log), now);
        Self::on((files, standing.over(runs.crews().clone())), secrets, log, remote_server::addresses)
    }

    fn on(
        (files, standing): (Arc<AiFiles>, Standing),
        secrets: Secrets,
        log: fn(&str),
        addresses: fn() -> Vec<(String, IpAddr)>,
    ) -> Self {
        let standing = Arc::new(standing);
        let newly = Newly::default();
        let here = Here { secrets, log, addresses, newly: Arc::clone(&newly) };
        let its = RemoteDoor::new(standing.clone(), files, Arc::new(here));
        Self { standing, its, newly }
    }

    /// The port on this computer alone where a phone comes in that the Lounge's door carried; none while the door is shut, or
    /// the person lets nobody come that way.
    pub fn end(&self) -> Option<u16> {
        self.its.door_end()
    }

    /// The door of an app at `root` with no crews, for a test.
    #[cfg(test)]
    pub(crate) fn alone(
        root: neue_profile::DataRoot,
        secrets: Secrets,
        addresses: fn() -> Vec<(String, IpAddr)>,
    ) -> Self {
        let files = Arc::new(AiFiles::new(root));
        let none = Box::new(neue_ai::remote::standing::NoneRuns);
        let standing = Standing::new(files.clone(), none, Box::new(|_| {}), now);
        Self::on((files, standing), secrets, |_| {}, addresses)
    }
}

/// Claude at the desk keeps and undoes a crew's write by the same hand as the person and their phones.
impl CrewWrites for Door {
    fn of(&self, conversation: &str) -> Vec<CrewWrite> {
        self.standing.writes().of(conversation)
    }

    fn unknown(&self, conversation: &str) -> Vec<Unwatched> {
        self.standing.writes().outside().unknown_of(conversation)
    }

    fn may_keep(&self, conversation: &str, write: &CrewWrite) -> Result<(), String> {
        self.standing.writes().may_keep(conversation, write)
    }

    fn keep(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.standing.writes().keep(conversation, n, why)
    }

    fn undo(&self, conversation: &str, n: i32, why: &str) -> Result<(), String> {
        self.standing.take_back(conversation, n, why)
    }
}

impl Desk for Door {
    fn told(&self, now: &Now) {
        let deck = now.deck.clone().map(|(id, name, web)| OpenDeck { id, name, web });
        self.standing.told(Told { ai_on: now.ai_on, deck, address: now.address.clone() });
    }

    fn addresses(&self) -> Vec<(String, String)> {
        self.its.addresses()
    }

    fn chosen(&self) -> Option<String> {
        self.its.chosen()
    }

    fn choose(&self, address: &str) -> Result<(), String> {
        self.its.choose(address)
    }

    fn is_open(&self) -> bool {
        self.its.is_open()
    }

    fn open(&self) -> Result<(), String> {
        self.its.open()
    }

    fn close(&self) {
        self.its.close();
    }

    fn pairing_code(&self) -> Result<String, String> {
        self.its.pairing_code()
    }

    fn window_left(&self) -> i64 {
        self.its.window_left()
    }

    fn devices(&self) -> Vec<Paired> {
        self.its.devices().into_iter().map(known).collect()
    }

    fn newly(&self, waker: &Waker) -> Vec<Paired> {
        let mut newly = self.newly.lock().unwrap_or_else(PoisonError::into_inner);
        if newly.1.is_none() {
            newly.1 = Some(waker.clone());
        }
        std::mem::take(&mut newly.0)
    }

    fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        self.its.revoke(fingerprint)
    }

    fn take_letters(&self) -> Result<bool, String> {
        self.its.take_letters()
    }

    fn tells(&self, whole: bool) -> Result<(), String> {
        self.its.tells(whole)
    }

    fn through_door(&self) -> bool {
        self.its.through_door()
    }

    fn set_through_door(&self, on: bool) -> Result<(), String> {
        self.its.set_through_door(on)
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use neue_ai::remote::Files;
    use neue_core::ai::remote::remote_feed::RemoteFeed;
    use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
    use neue_core::ai::remote::remote_pairing;
    use neue_net::identity;
    use neue_net::phone_link::{self, PhoneLink};
    use neue_profile::{DataRoot, Scratch};

    use super::*;

    fn a_door(folder: &Scratch) -> Door {
        let here = || vec![("Made-up".to_string(), IpAddr::V4(Ipv4Addr::LOCALHOST))];
        // A desk whose crews do not run: a phone that would start one is told so.
        Door::alone(folder.root().clone(), Secrets::new(folder.root().clone(), None), here)
    }

    fn on() -> Now {
        Now { ai_on: true, deck: Some(("d1".into(), "A made-up deck".into(), None)), address: String::new() }
    }

    fn does(link: &mut PhoneLink, message: &str) -> phone_link::Reply {
        let message: RemoteMessage = remote_messages::decode(message).expect("a message");
        link.send(&message, now(), &mut |_| Err("not asked".into())).expect("answered")
    }

    /// The whole of it as the app holds it: a phone paired over this device, shown the deck that is open, known again after
    /// the app was closed and opened, and gone when it is let go of.
    #[test]
    fn a_phone_pairs_with_the_app_and_is_known_when_it_opens_again() {
        let folder = DataRoot::scratch().expect("a folder");
        let desk = a_door(&folder);
        assert!(!desk.is_open() && desk.open().is_err(), "not until the window says that Ai is on");
        desk.told(&on());
        assert!(folder.root().list("secrets").is_err(), "no key is made until the door is opened");
        desk.open().expect("open");
        let code = remote_pairing::read(&desk.pairing_code().expect("a code")).expect("it reads");
        let who = Arc::new(Identity::make("made up", now()).expect("made"));
        let print = identity::fingerprint(who.certificate());
        let tls = Arc::new(identity::phone_end(who.clone(), &code.desk_fingerprint).expect("an end"));
        phone_link::pair(&code, &tls, "A made-up phone", &print, &who.public().expect("a key")).expect("paired");
        assert_eq!(desk.devices().iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["A made-up phone"]);
        // The window is told of it once, and woken for the next.
        let waker = Waker::default();
        assert_eq!(desk.newly(&waker).iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["A made-up phone"]);
        assert!(desk.newly(&waker).is_empty());

        // The app closed and opened: the same desk to its phone, by the keys it kept.
        drop(desk);
        let desk = a_door(&folder);
        desk.told(&on());
        desk.open().expect("open");
        let again = remote_pairing::read(&desk.pairing_code().expect("a code")).expect("it reads");
        assert_eq!(again.desk_fingerprint, code.desk_fingerprint);
        let (to, feeds) = std::sync::mpsc::channel();
        let shown = Box::new(move |feed: RemoteFeed| drop(to.send(feed)));
        let port = u16::try_from(again.port).expect("a port");
        let mut link = PhoneLink::open("127.0.0.1", port, &tls, shown).expect("a line");
        let feed = feeds.recv_timeout(std::time::Duration::from_secs(10)).expect("a feed");
        assert_eq!((feed.deck_name.as_str(), feed.door.as_str()), ("A made-up deck", ""));
        assert_eq!(does(&mut link, r#"{"type":"stop","conversation":"s1"}"#).ok.as_deref(), Some("Stopping."));
        // After a sync the desk writes what a phone with no line is shown, sealed as its own.
        assert_eq!(desk.take_letters(), Ok(false), "no letter came");
        let written = folder.root().read(&format!("ai/{}", neue_core::ai::remote::remote_mail::FEED));
        assert!(written.is_ok());
        // Ai off, though the door were still open: nothing is done.
        desk.told(&Now { ai_on: false, ..on() });
        let said = does(&mut link, r#"{"type":"stop","conversation":"s1"}"#).ok.expect("an answer");
        assert!(said.starts_with("Ai is off on the desk"), "{said}");
        desk.revoke(&print).expect("let go");
        assert!(desk.devices().is_empty());
    }

    /// Keys that cannot be read are never written over, and a desk that cannot keep its own does not open.
    #[test]
    fn a_desk_whose_keys_do_not_read_stays_shut() {
        let folder = DataRoot::scratch().expect("a folder");
        let desk = a_door(&folder);
        desk.told(&on());
        folder.root().create_dir("secrets").expect("made");
        folder.root().write("secrets/credentials.json", b"{ not whole").expect("written");
        let why = desk.open().expect_err("not open");
        assert!(why.starts_with("The door could not open: The keys file could not be read."), "{why}");
        assert!(!desk.is_open());
        assert_eq!(folder.root().read("secrets/credentials.json").expect("there"), b"{ not whole");
        // Its files are Ai's own.
        AiFiles::new(folder.root().clone()).write("remote/x", Some("x")).expect("written");
        assert!(folder.root().read("ai/remote/x").is_ok());
    }
}
