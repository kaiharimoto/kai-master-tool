//! Settings' Remote, on a desk with a door and on a phone with one to call (`RemoteRows`), each a stand-in that keeps what it
//! was asked. Every name, address and code is made up.

mod common;

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::remote::{self, Desk, Now, Paired, Phone};
use neue_pages::shell::PageId;

const CODE: &str = "NMTR1:192.168.1.20:41000:00112233445566778899aabbccddeeff:ab";

fn held<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().expect("mine")
}

/// A door that opens nothing.
#[derive(Default)]
struct Door {
    did: Mutex<Vec<String>>,
    now: Mutex<Option<Now>>,
    open: AtomicBool,
    through: AtomicBool,
    fails: AtomicBool,
    left: AtomicI64,
    chosen: Mutex<Option<String>>,
    addresses: Mutex<Vec<(String, String)>>,
    devices: Mutex<Vec<Paired>>,
}

impl Door {
    fn does(&self, what: &str) -> Result<(), String> {
        held(&self.did).push(what.to_string());
        if self.fails.load(Ordering::SeqCst) { Err(format!("Not {what}.")) } else { Ok(()) }
    }

    fn done(&self) -> Vec<String> {
        std::mem::take(&mut *held(&self.did))
    }
}

impl Desk for Door {
    fn told(&self, now: &Now) {
        *held(&self.now) = Some(now.clone());
    }

    fn addresses(&self) -> Vec<(String, String)> {
        held(&self.addresses).clone()
    }

    fn chosen(&self) -> Option<String> {
        held(&self.chosen).clone()
    }

    fn choose(&self, address: &str) -> Result<(), String> {
        self.does(&format!("choose {address}"))?;
        *held(&self.chosen) = Some(address.to_string());
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    fn open(&self) -> Result<(), String> {
        self.does("open")?;
        self.open.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn close(&self) {
        let _ = self.does("close");
        self.open.store(false, Ordering::SeqCst);
    }

    fn pairing_code(&self) -> Result<String, String> {
        self.does("code")?;
        Ok(CODE.to_string())
    }

    fn window_left(&self) -> i64 {
        self.left.load(Ordering::SeqCst)
    }

    fn devices(&self) -> Vec<Paired> {
        held(&self.devices).clone()
    }

    fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        self.does(&format!("revoke {fingerprint}"))?;
        held(&self.devices).retain(|d| d.fingerprint != fingerprint);
        Ok(())
    }

    fn through_door(&self) -> bool {
        self.through.load(Ordering::SeqCst)
    }

    fn set_through_door(&self, on: bool) -> Result<(), String> {
        self.does(&format!("through {on}"))?;
        self.through.store(on, Ordering::SeqCst);
        Ok(())
    }
}

fn paired(name: &str, fingerprint: &str, last_seen: i64) -> Paired {
    Paired { name: name.into(), fingerprint: fingerprint.into(), last_seen }
}

fn runs(window: &mut Window) {
    window.go(PageId::Settings);
    let topic = SettingsTopic::Runs;
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    window.click(&format!("settings:family:{}", topic.family().ordinal()));
    window.click(&format!("settings:topic:{place}"));
}

/// A desk with a made-up door, on the topic the remote is in.
fn a_desk() -> (Window, Arc<Door>) {
    let mut window = Window::bare(Form::Desk, (1920, 1600), 1.0);
    let door = Arc::new(Door::default());
    *held(&door.addresses) = vec![("Wi-Fi \u{b7} 192.168.1.20".into(), "192.168.1.20".into())];
    window.hands.app.update_settings(|s| s.ai.enabled = true);
    remote::desk_by(&mut window.hands.app, door.clone());
    assert!(held(&door.now).is_some(), "told of the window as it is handed over");
    runs(&mut window);
    (window, door)
}

/// The words on the page.
fn words(window: &Window) -> String {
    window.said().join("\n")
}

fn says(window: &Window, what: &str) -> bool {
    words(window).contains(what)
}

fn there(window: &Window, name: &str) -> bool {
    window.hands.page.presses().iter().any(|(press, _)| press.name == name)
}

#[test]
fn the_door_opens_pairs_a_phone_and_closes_from_here() {
    let (mut window, door) = a_desk();
    assert!(says(&window, "On Wi-Fi \u{b7} 192.168.1.20") && says(&window, "No phone is paired."));
    assert!(there(&window, "settings:remote:open") && !there(&window, "settings:remote:pair"));
    assert!(!there(&window, "settings:remote:close"));
    assert!(door.done().is_empty(), "looking at it opens nothing");

    // Not opened: why, and it is still shut; and once it is, nothing is said of before.
    door.fails.store(true, Ordering::SeqCst);
    window.click("settings:remote:open");
    assert!(says(&window, "Not open.") && there(&window, "settings:remote:open"));
    door.fails.store(false, Ordering::SeqCst);
    window.click("settings:remote:open");
    assert!(!says(&window, "Not open.") && there(&window, "settings:remote:pair"));
    assert_eq!(door.done(), ["open", "open"]);

    // A code for one phone, counted down, and gone with its time.
    door.left.store(600, Ordering::SeqCst);
    window.click("settings:remote:pair");
    assert!(
        window.hands.page.whole("settings:remote:code").is_some() && says(&window, "good for 10:00, for one phone.")
    );
    window.hands.wait(10);
    door.left.store(65, Ordering::SeqCst);
    window.hands.wait(1_100);
    assert!(says(&window, "good for 1:05, for one phone."));
    *held(&door.devices) = vec![paired("A made-up phone", "ab", 0)];
    window.hands.wait(1_100);
    assert!(
        says(&window, "A made-up phone") && !says(&window, "No phone is paired."),
        "whoever paired is there at once"
    );
    door.left.store(0, Ordering::SeqCst);
    window.hands.wait(1_100);
    assert!(window.hands.page.whole("settings:remote:code").is_none());
    let hands = &window.hands;
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None, "nothing is counted any more");

    // One that could not be made is said.
    door.fails.store(true, Ordering::SeqCst);
    window.click("settings:remote:pair");
    assert!(says(&window, "Not code.") && window.hands.page.whole("settings:remote:code").is_none());
    door.fails.store(false, Ordering::SeqCst);

    // A code goes with the page, and with the door.
    door.left.store(600, Ordering::SeqCst);
    window.click("settings:remote:pair");
    assert!(!says(&window, "Not code."), "what went wrong before is not said beside a code that was made");
    window.go(PageId::Builder);
    runs(&mut window);
    assert!(window.hands.page.whole("settings:remote:code").is_none());
    window.click("settings:remote:pair");
    door.done();
    window.click("settings:remote:close");
    assert_eq!(door.done(), ["close"]);
    assert!(window.hands.page.whole("settings:remote:code").is_none() && there(&window, "settings:remote:open"));
}

#[test]
fn a_phone_is_unpaired_and_the_way_through_the_door_is_the_persons() {
    let (mut window, door) = a_desk();
    *held(&door.devices) = vec![paired("First", "aa", 0), paired("Second", "bb", 1_766_534_400_000)];
    runs(&mut window);
    assert!(says(&window, "Second \u{b7} last here 2025-12-24 00:00") && !says(&window, "First \u{b7}"));
    window.click("settings:remote:unpair:1");
    assert_eq!(door.done(), ["revoke bb"]);
    assert!(says(&window, "First") && !says(&window, "Second"));
    door.fails.store(true, Ordering::SeqCst);
    window.click("settings:remote:unpair:0");
    assert!(says(&window, "Not revoke aa.") && says(&window, "First"), "one not let go of is still there");
    door.fails.store(false, Ordering::SeqCst);

    assert!(says(&window, "set the Lounge's address first (Settings \u{203a} Lounge)."));
    window.hands.app.update_settings(|s| s.lounge.address = "made-up.example".into());
    assert_eq!(held(&door.now).as_ref().expect("told").address, "made-up.example");
    runs(&mut window);
    assert!(says(&window, "Also through your door (made-up.example)"));
    door.done();
    window.click("settings:remote:through:on");
    window.click("settings:remote:through:on");
    assert_eq!(door.done(), ["through true"], "on already, it is not asked again");
    window.click("settings:remote:through:off");
    assert_eq!(door.done(), ["through false"]);
}

#[test]
fn of_several_networks_the_person_says_which() {
    let (mut window, door) = a_desk();
    held(&door.addresses).push(("Cable \u{b7} 10.0.0.5".into(), "10.0.0.5".into()));
    runs(&mut window);
    assert!(says(&window, "Choose the network your phone is on"));
    let choose = |window: &mut Window, address: &str| {
        window.click("settings:remote:network");
        window.click(&format!("menu:network:{address}"));
    };
    choose(&mut window, "10.0.0.5");
    assert_eq!(door.done(), ["choose 10.0.0.5"], "a door that is shut stays so");
    assert!(says(&window, "Cable \u{b7} 10.0.0.5") && !says(&window, "Choose the network"));
    window.click("settings:remote:open");
    door.done();
    choose(&mut window, "192.168.1.20");
    assert_eq!(door.done(), ["choose 192.168.1.20", "open"], "an open one opens again there");
}

/// Ai turned off from anywhere shuts the door at once, and leaves only the ways to stop it.
#[test]
fn ai_turned_off_shuts_the_door() {
    let (mut window, door) = a_desk();
    *held(&door.devices) = vec![paired("First", "aa", 0)];
    door.left.store(600, Ordering::SeqCst);
    window.click("settings:remote:open");
    window.click("settings:remote:pair");
    door.done();
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    assert_eq!(door.done(), ["close"]);
    assert!(!held(&door.now).as_ref().expect("told").ai_on && !door.is_open());
    runs(&mut window);
    assert!(says(&window, "The assistant is off: the door is closed and nothing a phone sends is acted on"));
    for not in ["open", "pair", "close", "through:on", "through:off"] {
        assert!(!there(&window, &format!("settings:remote:{not}")), "{not}");
    }
    window.click("settings:remote:unpair:0");
    assert_eq!(door.done(), ["revoke aa"]);
    // On again, nothing opens by itself; and a change of something else closes nothing.
    window.hands.app.update_settings(|s| s.ai.enabled = true);
    window.hands.app.update_settings(|s| s.scale = 1.1);
    assert!(door.done().is_empty() && !door.is_open());
}

/// The door knows the saved deck that is open, and no other.
#[test]
fn the_door_is_told_of_the_deck_that_is_open() {
    let (mut window, door) = a_desk();
    let deck = || held(&door.now).as_ref().expect("told").deck.clone();
    window.hands.app.builder.deck_id = None;
    window.hands.app.follow_rules();
    assert_eq!(deck(), None);
    window.hands.app.builder.deck_id = Some("d1".into());
    window.hands.app.builder.name = "A made-up deck".into();
    window.hands.app.follow_rules();
    assert_eq!(deck(), Some(("d1".into(), "A made-up deck".into(), None)));
}

#[test]
fn where_there_is_no_remote_its_row_says_so() {
    let mut window = Window::bare(Form::Desk, (1920, 1600), 1.0);
    window.hands.app.update_settings(|s| s.ai.enabled = true);
    runs(&mut window);
    assert!(!words(&window).contains("Open the door"));
    assert!(!window.hands.page.presses().iter().any(|(press, _)| press.name.starts_with("settings:remote:")));
}

// ---- The phone's side ----

#[derive(Default)]
struct Pocket {
    did: Mutex<Vec<String>>,
    desk: Mutex<Option<(String, i64)>>,
    locked: Mutex<Option<String>>,
    ai: Mutex<String>,
    /// The desk answers once this is let go of.
    waits: Mutex<()>,
}

impl Phone for Pocket {
    fn called(&self, ai: &str) {
        *held(&self.ai) = ai.to_string();
    }

    fn desk(&self) -> Option<(String, i64)> {
        held(&self.desk).clone()
    }

    fn refusal(&self) -> Option<String> {
        held(&self.locked).clone()
    }

    fn scan(&self, camera: bool) {
        held(&self.did).push(format!("scan {camera}"));
    }

    fn pair(&self, code: &str, name: &str, _: i64) -> Result<(), String> {
        drop(held(&self.waits));
        held(&self.did).push(format!("pair {name}"));
        if code != CODE {
            return Err("its proof is wrong".into());
        }
        *held(&self.desk) = Some(("192.168.1.20".into(), 1_766_534_400_000));
        Ok(())
    }

    fn unpair(&self) {
        *held(&self.desk) = None;
    }
}

fn a_phone() -> (Window, Arc<Pocket>) {
    let mut window = Window::bare(Form::Phone { tall: true }, (1080, 4000), 2.625);
    window.hands.app.android = true;
    window.hands.app.device = "A made-up phone".into();
    window.hands.app.update_settings(|s| s.ai.enabled = true);
    let pocket = Arc::new(Pocket::default());
    remote::phone_by(&mut window.hands.app, pocket.clone());
    window.go(PageId::Settings);
    (window, pocket)
}

/// The remote's row found by the search, as a phone's hand finds it.
fn found(window: &mut Window) {
    window.go(PageId::Builder);
    window.go(PageId::Settings);
    window.click("settings:find");
    window.hands.dispatch(Input::Typed("unpair"));
    window.click("settings:result:0");
}

fn answered(window: &mut Window) {
    let until = Instant::now() + Duration::from_secs(10);
    while !window.hands.app.waker.take() {
        assert!(Instant::now() < until, "nobody answered");
        std::thread::sleep(Duration::from_millis(5));
    }
    window.hands.dispatch(Input::Tick);
}

#[test]
fn a_phone_pairs_by_a_desks_code_and_waits_off_the_windows_thread() {
    let (mut window, pocket) = a_phone();
    assert_eq!(*held(&pocket.ai), "Ai");
    window.hands.app.update_settings(|s| s.ai.name = "Made up".into());
    assert_eq!(*held(&pocket.ai), "Made up", "the owner's prompt says what Ai is called now");
    found(&mut window);
    window.click("settings:remote:scan:camera");
    window.click("settings:remote:scan:picture");
    assert_eq!(*held(&pocket.did), ["scan true", "scan false"]);
    let read = |window: &mut Window, text: &str| {
        remote::code_read(&mut window.hands.app, &[text.to_string()]);
        window.hands.lay_out();
    };
    read(&mut window, "NMT1:A DECK");
    assert!(says(&window, "That is not a code from Neue's Remote on a computer."));
    remote::said(&mut window.hands.app, "No code was found.");
    window.hands.lay_out();
    assert!(says(&window, "No code was found."));

    read(&mut window, "NMTR1:wrong");
    answered(&mut window);
    assert!(says(&window, "its proof is wrong") && there(&window, "settings:remote:scan:camera"));

    // While the desk is waited for the window goes on, and nothing else is begun.
    let waits = held(&pocket.waits);
    read(&mut window, CODE);
    assert!(says(&window, "Pairing") && !says(&window, "its proof is wrong"));
    read(&mut window, CODE);
    drop(waits);
    answered(&mut window);
    assert!(says(&window, "Paired.") && says(&window, "Paired with 192.168.1.20 since 2025-12-24"));
    let pairs = held(&pocket.did).iter().filter(|d| *d == "pair A made-up phone").count();
    assert_eq!(pairs, 2, "one at a time");
    window.click("settings:remote:unpair");
    assert!(says(&window, "Unpaired. Unpair it on the computer too, under Remote."));
    assert!(there(&window, "settings:remote:scan:camera"));
}

#[test]
fn a_phone_with_no_lock_or_with_ai_off_cannot_begin() {
    let (mut window, pocket) = a_phone();
    *held(&pocket.locked) = Some("Set a screen lock on this phone first.".into());
    found(&mut window);
    assert!(says(&window, "Set a screen lock on this phone first.") && !there(&window, "settings:remote:scan:camera"));
    *held(&pocket.locked) = None;
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    found(&mut window);
    assert!(says(&window, "Turn the assistant on to pair this phone."));
    assert!(!there(&window, "settings:remote:scan:camera"));
    // Paired before, it can still be let go of.
    *held(&pocket.desk) = Some(("192.168.1.20".into(), 0));
    found(&mut window);
    window.click("settings:remote:unpair");
    assert!(held(&pocket.desk).is_none());
}
