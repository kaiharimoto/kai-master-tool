//! Settings' Remote, on a desk with a door and on a phone with one to call (`RemoteRows`), each a stand-in that keeps what it
//! was asked. Every name, address and code is made up.

use neue_pages_common as common;

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::ai::crew::{run_profile, schedules};
use neue_core::ai::remote::remote_feed;
use neue_core::ai::remote::remote_messages::{self, RemoteMessage};
use neue_core::ai::swarm::swarm_feed;
use neue_core::kotlinx::{self, Config};
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::sync::http::Http;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::remote::{self, Desk, Letters, Live, Now, Paired, Phone};
use neue_pages::shell::{PageId, Waker};
use neue_pages::sync;
use neue_parity::hurt::{self, Dice};
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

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
    /// It answered a phone's letter as it took them in.
    answers: AtomicBool,
    left: AtomicI64,
    /// How often it was asked to tell its phones what is new.
    told: AtomicI64,
    chosen: Mutex<Option<String>>,
    addresses: Mutex<Vec<(String, String)>>,
    devices: Mutex<Vec<Paired>>,
    newly: Mutex<Vec<Paired>>,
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

    fn newly(&self, _: &Waker) -> Vec<Paired> {
        std::mem::take(&mut *held(&self.newly))
    }

    fn revoke(&self, fingerprint: &str) -> Result<(), String> {
        self.does(&format!("revoke {fingerprint}"))?;
        held(&self.devices).retain(|d| d.fingerprint != fingerprint);
        Ok(())
    }

    fn tells(&self, _: bool) -> Result<(), String> {
        self.told.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn take_letters(&self) -> Result<bool, String> {
        self.does("letters")?;
        Ok(self.answers.load(Ordering::SeqCst))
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
    Paired { name: name.into(), fingerprint: fingerprint.into(), paired_at: 0, last_seen }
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
    window.holds_a_key("settings:remote:code", CODE);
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
    assert!(says(&window, "Second \u{b7} last here 24 Dec 2025, 00:00") && !says(&window, "First \u{b7}"));
    window.click("settings:remote:unpair:1");
    assert_eq!(door.done(), ["revoke bb"]);
    assert!(says(&window, "First") && !says(&window, "Second"));
    door.fails.store(true, Ordering::SeqCst);
    window.click("settings:remote:unpair:0");
    assert!(says(&window, "Not revoke aa.") && says(&window, "First"), "one not let go of is still there");
    door.fails.store(false, Ordering::SeqCst);

    assert!(says(
        &window,
        "set the Lounge's address first (Settings \u{203a} Sharing & integrations \u{203a} Lounge hosting)."
    ));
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

/// A phone that was paired is said on whatever page the person is by then, by the name it gave, and let go of from there.
#[test]
fn a_phone_paired_just_now_is_said_wherever_the_person_is() {
    let (mut window, door) = a_desk();
    window.go(PageId::Decks);
    let one = Paired { paired_at: 1_766_534_400_000, ..paired("Somebody's phone", "aa", 0) };
    (*held(&door.devices), *held(&door.newly)) = (vec![one.clone()], vec![one]);
    // The window is woken, and draws it by that alone.
    window.hands.dispatch(Input::Tick);
    assert!(says(
        &window,
        "A phone was paired just now: \u{201c}Somebodys phone\u{201d}. If it is not yours, unpair it."
    ));
    window.hands.app.follow_rules();
    door.done();
    window.click("shell:note");
    assert_eq!(door.done(), ["revoke aa"]);
    assert!(!says(&window, "A phone was paired just now"));
    *held(&door.devices) = vec![Paired { paired_at: 1_766_534_400_000, ..paired("Mine\nand\u{202e} yours", "bb", 0) }];
    window.hands.app.follow_rules();
    remote::desk_by(&mut window.hands.app, door.clone());
    runs(&mut window);
    assert!(says(&window, "Mine and yours \u{b7} paired 24 Dec 2025, 00:00") && !says(&window, "last here"));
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
fn a_desk_takes_in_its_phones_letters_after_a_sync() {
    let (mut window, door) = a_desk();
    door.done();
    assert!(!remote::owes_a_sync(&mut window.hands.app));
    for (answers, owes) in [(true, true), (false, false)] {
        door.answers.store(answers, Ordering::SeqCst);
        remote::synced(&mut window.hands.app);
        let until = Instant::now() + Duration::from_mins(1);
        while held(&door.did).is_empty() {
            assert!(Instant::now() < until, "nobody took them");
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(door.done(), ["letters"]);
        assert_eq!(remote::owes_a_sync(&mut window.hands.app), owes, "what it answered goes with another sync");
        assert!(!remote::owes_a_sync(&mut window.hands.app));
    }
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
    live: Mutex<Live>,
    letters: Mutex<Letters>,
    sent: Mutex<Vec<(RemoteMessage, String)>>,
    /// Why there is no line to the desk; empty for one that answers.
    far: Mutex<String>,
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

    fn live(&self) -> Live {
        held(&self.live).clone()
    }

    fn watched(&self) {
        held(&self.did).push("watched".into());
    }

    fn closed(&self) {
        held(&self.did).push("closed".into());
    }

    fn connect(&self) {
        held(&self.did).push("connect".into());
        let mut live = held(&self.live);
        if held(&self.far).is_empty() {
            live.connected = true;
        } else {
            live.note = Some(held(&self.far).clone());
        }
    }

    fn send(&self, message: &RemoteMessage, _: i64, asked: &str) {
        held(&self.sent).push((message.clone(), asked.to_string()));
        held(&self.live).note = Some("Done there.".into());
    }

    fn send_by_sync(&self, message: &RemoteMessage, _: i64, asked: &str) -> bool {
        held(&self.sent).push((message.clone(), format!("by sync: {asked}")));
        !held(&self.live).busy && held(&self.far).as_str() != "No pen."
    }

    fn letters(&self) -> Letters {
        held(&self.letters).clone()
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
    window.hands.typed("unpair");
    window.click("settings:result:0");
}

/// While Android shows none of the app's notifications, the phone's rows say so, and lead to Android's own page; and no longer than that
/// (B1711).
#[test]
fn a_phone_that_may_tell_nothing_out_of_sight_says_so() {
    const TURN_ON: &str = "settings:remote:notices";
    let (mut window, _pocket) = a_phone();
    found(&mut window);
    assert!(!window.has(TURN_ON));
    window.hands.app.unnoticed = true;
    window.settled();
    assert!(says(&window, "Neue's notifications are off in Android.") && says(&window, "Turn on in Android"));
    window.click(TURN_ON);
    assert_eq!(window.asked(), [neue_pages::menus::Ask::NoticeLeave]);
    window.hands.app.unnoticed = false;
    window.settled();
    assert!(!window.has(TURN_ON) && !says(&window, "Neue's notifications are off in Android."));
}

/// The desk's answer to the pairing, waited for by itself: work that ends wakes the window once more after its answer, and
/// that wake may come as the next pairing waits.
fn answered(window: &mut Window) {
    let until = Instant::now() + Duration::from_mins(1);
    // A window drawn between the desk's answer and its telling shows the desk already, and no more "Pairing".
    while !says(window, "Paired.") {
        assert!(Instant::now() < until, "nobody answered");
        if window.hands.app.waker.take() {
            window.hands.dispatch(Input::Tick);
            window.hands.lay_out();
        } else {
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

/// Ticks, as whatever is told wakes the window, until it says `words`.
fn comes(window: &mut Window, words: &str) {
    let until = Instant::now() + Duration::from_mins(1);
    while !says(window, words) {
        assert!(Instant::now() < until, "never {words:?}");
        std::thread::sleep(Duration::from_millis(5));
        window.hands.dispatch(Input::Tick);
        window.hands.lay_out();
    }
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
    comes(&mut window, "its proof is wrong");
    assert!(there(&window, "settings:remote:scan:camera"));

    // While the desk is waited for the window goes on, and nothing else is begun.
    let waits = held(&pocket.waits);
    read(&mut window, CODE);
    assert!(says(&window, "Pairing") && !says(&window, "its proof is wrong"));
    read(&mut window, CODE);
    drop(waits);
    answered(&mut window);
    assert!(says(&window, "Paired.") && says(&window, "Paired with 192.168.1.20 since 24 Dec 2025"));
    let pairs = held(&pocket.did).iter().filter(|d| *d == "pair A made-up phone").count();
    assert_eq!(pairs, 2, "one at a time");
    window.click("settings:remote:unpair");
    assert!(says(&window, "Unpaired. Unpair it on the computer too, under Remote."));
    assert!(there(&window, "settings:remote:scan:camera"));
    assert!(!remote::is_open(&window.hands.app));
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

// ---- The phone's view of its desk ----

const FEED: &str = r#"{
  "deck":"d1","deckName":"A made-up deck",
  "profiles":[{"name":"look-only","minutes":30},{"name":"study","minutes":45}],
  "questions":[
    {"conversation":"s1","id":"q1","who":"worker","title":"Read a made-up page?","detail":"made-up.example","print":"the desk's own word"},
    {"conversation":"s1","id":"q2","who":"worker","title":"Another","detail":"cut","tooLong":true}],
  "reviews":[{"conversation":"s1","n":"3","who":"worker","on":"the guide","words":"A made-up line.","summary":"1 line added","outside":true}],
  "crews":[{"conversation":"s1","title":"Read the field","limit":"45 minutes","tasks":[
     {"id":"t1","role":"scout","state":"done","report":"Nothing new."},
     {"id":"t2","role":"worker","state":"running","progress":"reading"}]},
    {"conversation":"s0","title":"Before","over":true,"tasks":[]}],
  "schedules":[{"id":"n1","brief":"Old desk","rhythm":"every day","paused":false,"runsHere":true}]
}"#;

fn with_feed(text: &str) -> (Window, Arc<Pocket>) {
    let (window, pocket) = a_phone();
    *held(&pocket.desk) = Some(("192.168.1.20".into(), 0));
    held(&pocket.live).feed = Some(remote_feed::decode(text).expect("a feed"));
    (window, pocket)
}

/// The desk opened from Settings, and its line there.
fn opened(window: &mut Window, pocket: &Pocket) {
    let calls = || held(&pocket.did).iter().filter(|did| *did == "connect").count();
    let before = calls();
    found(window);
    window.click("settings:remote:desk");
    // The desk is called on a thread of its own.
    until(window, |_| calls() > before);
}

/// Every thread heard out, once `is`.
fn until(window: &mut Window, is: impl Fn(&Window) -> bool) {
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_mins(1) {
        settled(window);
        if is(window) {
            return settled(window);
        }
    }
    panic!("never: {:?}", window.said());
}

/// Every thread heard out.
fn settled(window: &mut Window) {
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(5));
        window.hands.dispatch(Input::Tick);
    }
}

/// The press that does `does` with the question `id` on show, and with the change `n`.
fn question(pocket: &Pocket, does: &str, id: &str) -> String {
    let feed = held(&pocket.live).feed.clone().or_else(|| held(&pocket.letters).feed.clone()).expect("a feed");
    let q = feed.questions.iter().find(|q| q.id == id).expect("asked");
    format!("desk:{does}:{}", remote_messages::print_question(q))
}

fn sent(window: &mut Window, pocket: &Pocket, press: &str) -> (String, String) {
    window.click(press);
    until(window, |_| !held(&pocket.sent).is_empty());
    let mut all = std::mem::take(&mut *held(&pocket.sent));
    assert_eq!(all.len(), 1, "{press}");
    let (message, asked) = all.remove(0);
    (remote_messages::encode(&message).expect("it writes"), asked)
}

#[test]
fn the_desk_is_followed_from_the_phone() {
    let (mut window, pocket) = with_feed(FEED);
    opened(&mut window, &pocket);
    let did = held(&pocket.did).clone();
    assert_eq!(did, ["watched", "connect"]);
    assert!(says(&window, "Your desk") && says(&window, "Every yes asks you to unlock this phone first."));
    for words in [
        "Waiting for you",
        "made-up.example",
        "the guide \u{2014} 1 line added",
        "worker \u{b7} it read outside the app",
        "A made-up line.",
        "Read the field",
        "scout \u{b7} done",
        "worker \u{b7} working \u{b7} reading",
        "Nothing new.",
        "Before \u{b7} over",
        "On A made-up deck, the deck open on your desk.",
        "Update Neue on your computer to act on this schedule from here.",
        "Too long for the phone: open it on the desk.",
    ] {
        assert!(says(&window, words), "{words}");
    }
    assert!(!there(&window, &question(&pocket, "yes", "q2")), "what is not shown whole is not signed");
    // The one that signs in medium ink, and what is only said in quiet.
    window.is_set(&[
        ("tm", "Read a made-up page?"),
        ("t", "made-up.example"),
        ("t", "No"),
        ("tm", "Yes"),
        ("tm", "Keep"),
        ("t", "Undo"),
        ("tq", "worker \u{b7} it read outside the app"),
        ("tq", "Too long for the phone: open it on the desk."),
    ]);
    assert!(!there(&window, "desk:stop:s1/t1") && !there(&window, "desk:stop:s0") && !says(&window, "Pause"));

    // The print of a yes is worked out from what is on show, never the desk's word for it.
    let feed = held(&pocket.live).feed.clone().expect("a feed");
    let print = remote_messages::print_question(&feed.questions[0]);
    let yes = format!(r#"{{"type":"answer","conversation":"s1","question":"q1","reply":"yes","print":"{print}"}}"#);
    assert_eq!(sent(&mut window, &pocket, &question(&pocket, "yes", "q1")), (yes, "Read a made-up page?".into()));
    assert!(says(&window, "Done there."));
    let plain = |reply: &str| format!(r#"{{"type":"answer","conversation":"s1","question":"q1","reply":"{reply}"}}"#);
    assert_eq!(sent(&mut window, &pocket, &question(&pocket, "no", "q1")), (plain("no"), String::new()));
    assert_eq!(sent(&mut window, &pocket, &question(&pocket, "assume", "q1")), (plain("assume"), String::new()));
    let print = remote_messages::print_change(&feed.reviews[0]);
    let about = "the guide, 1 line added".to_string();
    for (press, does) in [("keep", r#""keep":true"#), ("undo", r#""keep":false"#)] {
        let review = format!(r#"{{"type":"review","conversation":"s1","change":"3",{does},"print":"{print}"}}"#);
        assert_eq!(sent(&mut window, &pocket, &format!("desk:{press}:{print}")), (review, about.clone()));
    }
    for (press, kind) in [("good", "good"), ("not-good", "not_good")] {
        let tap =
            format!(r#"{{"type":"feedback","conversation":"s1","change":"3","kind":"{kind}","print":"{print}"}}"#);
        assert_eq!(sent(&mut window, &pocket, &format!("desk:{press}:{print}")), (tap, about.clone()));
    }
    let stop = |task: &str| format!(r#"{{"type":"stop","conversation":"s1"{task}}}"#);
    assert_eq!(sent(&mut window, &pocket, "desk:stop:s1/t2").0, stop(r#","task":"t2""#));
    assert_eq!(sent(&mut window, &pocket, "desk:stop:s1").0, stop(""));

    held(&pocket.did).clear();
    assert!(remote::is_open(&window.hands.app));
    window.click("desk:close");
    assert!(!remote::is_open(&window.hands.app));
    assert_eq!(*held(&pocket.did), ["closed"]);
    assert!(!says(&window, "Waiting for you"));
}

#[test]
fn a_press_answers_what_was_drawn_and_one_at_a_time() {
    let (mut window, pocket) = with_feed(FEED);
    opened(&mut window, &pocket);
    let (x, y) = window.at(&question(&pocket, "yes", "q1"));
    window.point((x, y));
    // Another question comes to the same place as the press begins: it is not answered by a press meant for the first.
    let other = FEED.replace("Read a made-up page?", "Spend a made-up fortune?").replace("\"q1\"", "\"q9\"");
    held(&pocket.live).feed = remote_feed::decode(&other);
    window.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
    window.hands.dispatch(Input::Released(x, y, Button::Primary));
    settled(&mut window);
    let answered: Vec<_> = held(&pocket.sent).drain(..).map(|(_, asked)| asked).collect();
    assert!(!answered.iter().any(|asked| asked.contains("fortune")), "{answered:?}");
    assert!(says(&window, "Spend a made-up fortune?"));

    held(&pocket.live).busy = true;
    settled(&mut window);
    window.click(&question(&pocket, "no", "q9"));
    settled(&mut window);
    assert!(held(&pocket.sent).is_empty(), "nothing goes while a message is on its way");
}

/// The tray on the phone: one question at a time, whole, and both answers signed over what it shows, the person's words with them.
#[test]
fn a_question_of_the_tray_is_answered_from_the_phone() {
    let ask = |id: &str, claim: &str| {
        format!(
            r#"{{"deck":"d1","deckName":"Lanterns","change":"Read by the desk: in 3","earlier":["Two come in — you said no"],
            "question":{{"id":"{id}","at":1,"claim":"{claim}","why":"It lost twice.","changes":"Three come in.",
            "for":[{{"text":"Lost 3 of 3","from":"duel_records"}}],"against":[{{"text":"One seminar says otherwise","outside":true}}]}}}}"#
        )
    };
    let long = r#"{"deck":"d1","deckName":"Lanterns","title":"A long one","tooLong":true}"#;
    let feed =
        format!(r#"{{"asks":[{},{},{long}]}}"#, ask("q-1", "The Harbour comes in"), ask("q-2", "The Moth goes out"));
    let (mut window, pocket) = with_feed(&feed);
    opened(&mut window, &pocket);
    for words in [
        "Your yes or no",
        "Lanterns \u{b7} 3 left",
        "The Harbour comes in",
        "It lost twice.",
        "Lost 3 of 3",
        "One seminar says otherwise",
        "read outside the app",
        "Three come in.",
        "Read by the desk: in 3",
        "Two come in \u{2014} you said no",
    ] {
        assert!(says(&window, words), "{words}");
    }
    assert!(!says(&window, "The Moth goes out"));
    let feed = held(&pocket.live).feed.clone().expect("a feed");
    let print = |at: usize| neue_core::ai::questions::telling::print_ask(&feed.asks[at]).expect("whole");
    window.click("desk:why");
    window.typed("Only going second");
    let (said, asked) = sent(&mut window, &pocket, &format!("desk:ask-no:{}", print(0)));
    let wanted = format!(
        r#"{{"type":"decide","deck":"d1","id":"q-1","yes":false,"why":"Only going second","print":"{}"}}"#,
        print(0)
    );
    assert_eq!((said, asked.as_str()), (wanted, "The Harbour comes in\nThree come in.\nRead by the desk: in 3"));
    // Its words went with it, and the next one comes when it is asked for: a second press in its place answers nothing.
    assert!(
        says(&window, "You said no.") && !says(&window, "Only going second") && !says(&window, "The Moth goes out")
    );
    let stands = window.at(&format!("desk:ask-no:{}", print(0)));
    window.click_at(stands, neue_pages::desk::Button::Primary);
    settled(&mut window);
    assert!(held(&pocket.sent).is_empty() && says(&window, "The Harbour comes in"));
    // The desk took it, and an older one came meanwhile.
    let mut after = feed.clone();
    after.asks.remove(0);
    held(&pocket.live).feed = Some(after);
    settled(&mut window);
    window.click("desk:ask-next");
    assert!(says(&window, "The Moth goes out") && !there(&window, &format!("desk:ask-yes:{}", print(0))));
    let (said, _) = sent(&mut window, &pocket, &format!("desk:ask-yes:{}", print(1)));
    assert!(said.contains(r#""yes":true"#) && !said.contains("why"), "{said}");
    let mut after = feed.clone();
    after.asks.drain(..2);
    held(&pocket.live).feed = Some(after);
    settled(&mut window);
    // One that is not shown whole has nothing to press.
    window.click("desk:ask-next");
    assert!(says(&window, "A long one") && says(&window, "Too long for the phone"));
    assert!(!window.hands.page.presses().iter().any(|(p, _)| p.name.starts_with("desk:ask-yes")));
}

/// The phone says how many wait at the desk, and not how many it was sent.
#[test]
fn what_did_not_come_to_the_phone_is_counted() {
    let one = r#"{"deck":"d1","deckName":"Lanterns","question":{"id":"q-1","at":1,"claim":"It comes in","why":"w"}}"#;
    let (mut window, pocket) = with_feed(&format!(r#"{{"asks":[{one}],"asksMore":71}}"#));
    opened(&mut window, &pocket);
    assert!(says(&window, "72 left"), "{:?}", window.said());
}

/// How much of it the app proved, so that it is in already, is told over the list; it is no part of what is answered.
#[test]
fn a_list_says_how_much_is_in_already() {
    let part = r#"{"deck":"d1","deckName":"Lanterns","title":"The start","change":"c","question":{"id":"q-1","at":1,"claim":"It is right","why":"w","changes":"It stays.","outside":["a page"]}}"#;
    let ask = |more: &str| {
        let feed = format!(
            r#"{{"asks":[{{"deck":"d1","deckName":"Lanterns","title":"One thing is right","change":"It stays.","parts":[{part}]{more}}}]}}"#
        );
        let (mut window, pocket) = with_feed(&feed);
        opened(&mut window, &pocket);
        let all: Vec<_> = window.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
        (window.said(), all.into_iter().find(|name| name.starts_with("desk:ask-yes")))
    };
    let ((said, yes), (bare, same)) = (ask(r#","proved":12,"over":3"#), ask(""));
    let head = "12 were proved and stay in. The rest is in too, until you say. Of that, 3 were proved as well: a run keeps 20 at most by itself. Undo for the 12 is on your desk.";
    assert!(said.iter().any(|s| s == head), "{said:?}");
    assert!(!bare.iter().any(|s| s.contains("proved")), "{bare:?}");
    assert!(yes.is_some() && yes == same);
}

/// Each *Read it* stands on the first line of its title: `first` begins one of the titles, and there are so many.
fn level(window: &Window, first: &str, many: usize) {
    let all = window.hands.page.readings();
    let presses: Vec<_> = all.iter().filter(|r| r.value == "Read it").collect();
    let titles: Vec<_> = all.iter().filter(|r| r.value.starts_with(&first[..5]) && !r.value.contains('\n')).collect();
    assert_eq!((presses.len(), titles.len()), (many, many));
    for (press, title) in presses.iter().zip(&titles) {
        let line = press.exact[3] - press.exact[1];
        assert!((press.exact[1] - title.exact[1]).abs() <= 1.0, "{:?} {:?}", press.exact, title.exact);
        assert!(title.exact[3] - title.exact[1] >= line - 1.0);
    }
}

/// A list says before any of its things how many something speaks against, and those stand first. Where it comes from stands under its title.
#[test]
fn a_list_begins_with_what_is_spoken_against() {
    let part = |id: &str, against: &str| {
        format!(
            r#"{{"deck":"d1","deckName":"Lanterns","title":"Thing {id}","change":"c","question":{{"id":"{id}","at":1,"claim":"It is right","why":"w","changes":"It stays.","outside":["web_fetch https://lamps.example.com/{id}"],"against":[{against}]}}}}"#
        )
    };
    let no = r#"{"text":"It cannot be followed.","from":"the app"}"#;
    let parts = [part("q-1", ""), part("q-2", ""), part("q-3", no), part("q-4", "")].join(",");
    let feed = format!(
        r#"{{"asks":[{{"deck":"d1","deckName":"Lanterns","title":"Four things are right","change":"All of it stays.","parts":[{parts}]}}]}}"#
    );
    let (mut window, pocket) = with_feed(&feed);
    opened(&mut window, &pocket);
    let said = window.said();
    let at = |words: &str| said.iter().position(|s| s.contains(words)).unwrap_or_else(|| panic!("{words}: {said:?}"));
    let from = at("Written after reading outside the app: \u{201c}https://lamps.example.com/q-1\u{201d}; ");
    assert!(said[from].ends_with("/q-3\u{201d}; and 1 more, named at the end."), "{}", said[from]);
    let order = [
        at("Four things are right"),
        from,
        at("All of it stays."),
        at("Something speaks against 1 of them. It stands first."),
        at("Thing q-3"),
        at("Against it, by the app"),
        at("Thing q-1"),
        at("Thing q-2"),
        at("Thing q-4"),
        at("All that was read: "),
    ];
    assert!(order.is_sorted(), "{order:?} {said:?}");
    // Its press stands on the title's first line, however many lines that has.
    level(&window, "Thing q-1", 4);
    assert!(!said.iter().any(|s| s.contains("web_fetch")), "{said:?}");
}

/// What one swarm wrote is one question on the phone too, with each thing to read, and one letter for the list; or one by one.
#[test]
fn a_list_is_answered_at_once_from_the_phone() {
    let part = |id: &str, title: &str, change: &str| {
        format!(
            r#"{{"deck":"d1","deckName":"Lanterns","title":"{title}","change":"{change}","question":{{"id":"{id}","at":1,"claim":"It is right","why":"w","changes":"It stays.","outside":["a page"],"against":[{{"text":"{change} It cannot be followed.","from":"the app"}}]}}}}"#
        )
    };
    let (one, two) = (part("q-1", "The start", "It opens the turn."), part("q-2", "The end", "It ends the turn."));
    let feed = format!(
        r#"{{"asks":[{{"deck":"d1","deckName":"Lanterns","title":"Two things are right","change":"All of it stays.","parts":[{one},{two}]}}]}}"#
    );
    let (mut window, pocket) = with_feed(&feed);
    opened(&mut window, &pocket);
    assert!(says(&window, "Two things are right") && says(&window, "The start") && says(&window, "The end"));
    let shown = |window: &Window, words: &str| window.said().iter().any(|said| said == words);
    assert!(!shown(&window, "It opens the turn."));
    assert!(
        says(&window, "Against it, by the app: It ends the turn. It cannot be followed."),
        "said though it is shut"
    );
    window.click("desk:ask-open:q-1");
    assert!(shown(&window, "It opens the turn.") && !shown(&window, "It ends the turn."));
    let yes = |window: &Window| {
        let all: Vec<_> = window.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
        all.into_iter().find(|name| name.starts_with("desk:ask-yes")).expect("to press")
    };
    let press = yes(&window);
    let (said, asked) = sent(&mut window, &pocket, &press);
    assert!(said.contains(r#""id":"@""#) && said.contains(r#""parts":["q-1/"#) && said.contains(r#","q-2/"#), "{said}");
    assert!(asked.contains("The start") && asked.contains("The end"), "{asked}");
    assert!(asked.contains("The end: Against it, by the app: It ends the turn. It cannot be followed."), "{asked}");
    let (mut window, pocket) = with_feed(&feed);
    opened(&mut window, &pocket);
    window.click("desk:ask-singly");
    assert!(says(&window, "2 left") && says(&window, "It opens the turn.") && !says(&window, "The end"));
    let press = yes(&window);
    let (said, _) = sent(&mut window, &pocket, &press);
    assert!(said.contains(r#""id":"q-1""#) && !said.contains("parts"), "{said}");
}

/// What comes to the desk while a question is read on the phone does not take its place; one that is gone says so, and its words go with it.
#[test]
fn a_question_on_the_phone_stays_until_the_next_is_asked_for() {
    let ask = |id: &str, claim: &str| {
        format!(
            r#"{{"deck":"d1","deckName":"Lanterns","question":{{"id":"{id}","at":1,"claim":"{claim}","why":"w"}}}}"#
        )
    };
    let of = |asks: &[String]| remote_feed::decode(&format!(r#"{{"asks":[{}]}}"#, asks.join(","))).expect("a feed");
    let (one, two) = (ask("q-1", "The Harbour comes in"), ask("q-2", "The Moth goes out"));
    let (mut window, pocket) = with_feed(&format!(r#"{{"asks":[{one}]}}"#));
    opened(&mut window, &pocket);
    window.click("desk:why");
    window.typed("Only the Harbour");
    held(&pocket.live).feed = Some(of(&[two.clone(), one]));
    settled(&mut window);
    assert!(says(&window, "The Harbour comes in") && says(&window, "2 left") && !says(&window, "The Moth"));
    held(&pocket.live).feed = Some(of(&[two]));
    settled(&mut window);
    assert!(says(&window, "needs no answer from you any more") && !says(&window, "The Moth"));
    window.click("desk:ask-next");
    assert!(says(&window, "The Moth goes out") && !says(&window, "Only the Harbour"));
    // Answered, and its owner's prompt closed: their desk still asks it, so it is asked again.
    let print = |window: &Window| {
        let all: Vec<_> = window.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
        all.into_iter().find(|name| name.starts_with("desk:ask-yes")).expect("to press")
    };
    let press = print(&window);
    sent(&mut window, &pocket, &press);
    held(&pocket.live).note = Some("Not unlocked.".into());
    settled(&mut window);
    assert!(says(&window, "Not unlocked.") && says(&window, "You said yes."));
    window.click("desk:close");
    held(&pocket.live).connected = false;
    opened(&mut window, &pocket);
    assert_eq!(print(&window), press);
}

#[test]
fn a_swarm_is_started_from_the_phone() {
    let (mut window, pocket) = with_feed(FEED);
    opened(&mut window, &pocket);
    assert!(says(&window, "Say what to do."));
    window.click("desk:start");
    settled(&mut window);
    assert!(held(&pocket.sent).is_empty());
    // A note says why the press did nothing, and goes by itself.
    window.hands.clock += 60_000;
    window.hands.dispatch(Input::Tick);
    window.click("desk:brief");
    window.hands.typed(" Read the field ");
    assert!(!says(&window, "Say what to do."));
    window.click("desk:minutes");
    window.hands.dispatch(Input::Query("9x99998"));
    assert!(says(&window, "Between 1 and 1440 minutes.") && says(&window, "9999"));
    assert!(!says(&window, "99998"));
    window.hands.dispatch(Input::Query("0"));
    assert!(says(&window, "Between 1 and 1440 minutes."));
    // Another profile brings its own minutes.
    window.click("desk:profile");
    window.click("menu:desk:profile:study");
    assert!(says(&window, "45") && !says(&window, "Between 1 and"));
    window.click("desk:inside");
    let start = r#"{"type":"start","profile":"study","brief":"Read the field","minutes":45,"deck":"d1","deckName":"A made-up deck","insideOnly":true}"#;
    assert_eq!(sent(&mut window, &pocket, "desk:start").0, start);
    assert!(says(&window, "Say what to do."), "sent, it is not said twice");
}

#[test]
fn a_schedule_is_shown_whole_before_it_is_signed() {
    let profile = kotlinx::encode(&run_profile::preset("study", "ask", None, None), &Config::DEFAULT).expect("one");
    let whole = format!(
        r#"{{"id":"n1","brief":"Read the made-up field.","profile":{profile},"everyMinutes":1440,"desk":"x"}}"#
    );
    let feed = format!(
        r#"{{"schedules":[{{"id":"n1","brief":"b","rhythm":"every day","paused":true,"runsHere":false,"schedule":{whole}}}]}}"#
    );
    let (mut window, pocket) = with_feed(&feed);
    opened(&mut window, &pocket);
    let schedule = held(&pocket.live).feed.clone().expect("a feed").schedules.remove(0).schedule.expect("whole");
    assert!(
        says(&window, "every day \u{b7} paused \u{b7} not confirmed on the desk") && says(&window, "None running.")
    );
    assert!(says(&window, "Each run is a new conversation"), "its whole card");
    let print = schedules::print(&schedule);
    let does = |op: &str| format!(r#"{{"type":"schedule","id":"n1","op":"{op}","print":"{print}"}}"#);
    assert_eq!(
        sent(&mut window, &pocket, &format!("desk:confirm:{print}")),
        (does("confirm"), schedules::card(&schedule))
    );
    assert_eq!(sent(&mut window, &pocket, &format!("desk:resume:{print}")), (does("resume"), String::new()));
}

#[test]
fn with_no_line_the_same_goes_through_sync() {
    let (mut window, pocket) = with_feed(FEED);
    let place = tempfile::tempdir().expect("a place");
    syncs(&mut window, &place);
    let feed = held(&pocket.live).feed.take();
    *held(&pocket.far) = "The desk did not answer.".into();
    let said = (1..=4).map(|n| (n, format!("Answer {n}."))).collect();
    *held(&pocket.letters) = Letters { feed, problem: None, said };
    opened(&mut window, &pocket);
    assert!(says(&window, "The desk did not answer.") && says(&window, "Not reachable now: through sync instead."));
    assert!(says(&window, "Letter 4: Answer 4.") && says(&window, "Letter 2:") && !says(&window, "Letter 1:"));
    assert!(!says(&window, "live. Every yes"));
    assert!(!remote::owes_a_sync(&mut window.hands.app));
    assert_eq!(sent(&mut window, &pocket, &question(&pocket, "yes", "q1")).1, "by sync: Read a made-up page?");
    // The letter is for a sync to carry, asked for once; and what a sync brought is read by the page that is open.
    let app = &mut window.hands.app;
    assert!(remote::owes_a_sync(app) && !remote::owes_a_sync(app));
    held(&pocket.letters).said.push((5, "Done at last.".into()));
    settled(&mut window);
    assert!(!says(&window, "Letter 5:"));
    remote::synced(&mut window.hands.app);
    until(&mut window, |w| says(w, "Letter 5: Done at last."));
    *held(&pocket.far) = "No pen.".into();
    sent(&mut window, &pocket, &question(&pocket, "no", "q1"));
    assert!(!remote::owes_a_sync(&mut window.hands.app), "one that was not written goes nowhere");
    // One its desk did not seal is not shown, and why is said.
    *held(&pocket.letters) = Letters { problem: Some("Not your desk's.".into()), ..Letters::default() };
    held(&pocket.live).busy = true;
    until(&mut window, |w| says(w, "Not your desk's."));
    assert!(!says(&window, "Waiting for you"));
    held(&pocket.live).busy = false;
    // Reached after all: the letters are put down.
    held(&pocket.far).clear();
    held(&pocket.did).clear();
    window.click("desk:again");
    until(&mut window, |_| !held(&pocket.did).is_empty());
    assert!(
        says(&window, "Waiting for the desk") && !says(&window, "Not your desk's.") && !there(&window, "desk:again")
    );
    // Put away by Back, the line is let go of all the same.
    held(&pocket.did).clear();
    window.hands.dispatch(Input::Key("escape", false, false, false));
    assert_eq!(*held(&pocket.did), ["closed"]);
}

/// With no line and sync off nothing carries a letter: none is signed, whatever was pressed, and that is said (B1645).
#[test]
fn with_no_line_and_no_sync_nothing_is_signed_and_the_page_says_so() {
    let unsent = "Your desk is not reached, and sync is off on this phone: nothing was sent. Try again.";
    for (feed, presses) in [(FEED, vec!["yes", "no"]), (SWARM, vec!["swarm:do:c1/pause"])] {
        let (mut window, pocket) = with_feed(feed);
        *held(&pocket.far) = "The line to your desk ended.".into();
        opened(&mut window, &pocket);
        assert!(!says(&window, unsent), "nothing was pressed yet");
        for press in presses {
            let press = if press.starts_with("swarm:") { press.to_string() } else { question(&pocket, press, "q1") };
            window.click(&press);
            until(&mut window, |w| says(w, unsent));
            assert!(held(&pocket.sent).is_empty() && !remote::owes_a_sync(&mut window.hands.app), "{press}");
        }
        // Reached again, it is said no more, and goes as ever.
        held(&pocket.far).clear();
        window.click("desk:again");
        until(&mut window, |w| !there(w, "desk:again"));
        assert!(!says(&window, unsent));
        if feed == FEED {
            assert_eq!(sent(&mut window, &pocket, &question(&pocket, "yes", "q1")).1, "Read a made-up page?");
        }
    }
}

/// What a sync brought before it was turned off is shown still, and no sync is promised beside it (B1645).
#[test]
fn what_an_earlier_sync_left_promises_no_sync_while_it_is_off() {
    let (mut window, pocket) = with_feed(FEED);
    let feed = held(&pocket.live).feed.take();
    *held(&pocket.far) = "The desk did not answer.".into();
    *held(&pocket.letters) = Letters { feed, problem: None, said: vec![(4, "Answer 4.".into())] };
    opened(&mut window, &pocket);
    let holds = |w: &Window| {
        assert!(says(w, "this is the desk as it last wrote. Sync is off on this phone, so nothing can be sent."));
        assert!(!says(w, "through sync instead") && !says(w, "next sync"));
        assert!(says(w, "Letter 4: Answer 4."), "what was sent before is listed still");
    };
    holds(&window);
    window.click(&question(&pocket, "yes", "q1"));
    until(&mut window, |w| says(w, "nothing was sent"));
    holds(&window);
    assert!(held(&pocket.sent).is_empty());
    // Turned on, it is through sync again.
    let place = tempfile::tempdir().expect("a place");
    syncs(&mut window, &place);
    settled(&mut window);
    assert!(says(&window, "through sync instead") && !says(&window, "nothing can be sent"));
}

#[test]
fn ai_off_opens_no_desk() {
    let (mut window, pocket) = with_feed(FEED);
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    found(&mut window);
    assert!(!there(&window, "settings:remote:desk") && there(&window, "settings:remote:unpair"));
    assert!(held(&pocket.did).is_empty());
}

const SWARM: &str = r#"{"swarm":{
  "campaigns":[
    {"id":"c1","name":"First","deck":"d1","state":"running","running":2,"queued":3,"waiting":4,"held":2,"spot":[7],"spend":"A made-up spend","review":"Waiting for you: 20 drafts to review","counts":{"kept":5},"targets":[{"id":"play:1","words":"A made-up play"}]},
    {"id":"c2","name":"Second","deck":"d2","state":"paused","counts":{}}],
  "journal":[
    {"campaign":"c1","n":7,"title":"Seven","outcome":"kept","by":"the advisor","sure":2,"reasons":["because"],"outside":true},
    {"campaign":"c1","n":8,"title":"Eight","outcome":"held","by":"the advisor","reasons":["one","two","three"]},
    {"campaign":"c1","n":9,"title":"Nine","outcome":"held","by":"the advisor","sameModel":true},
    {"campaign":"c1","n":5,"title":"Five","outcome":"undone","by":"you","reversed":true},
    {"campaign":"c2","n":1,"title":"Theirs","outcome":"held","by":"the advisor"}],
  "drafts":[{"campaign":"c1","draft":"x","title":"A made-up chapter","outcome":"waiting"}],
  "classes":[{"cls":"plays","words":"Plays are yours for now","paused":true},{"cls":"notes","words":"Notes","paused":false}],
  "orders":["cheap"]}}"#;

#[test]
fn heavy_swarm_is_steered_from_the_phone() {
    let (mut window, pocket) = with_feed(SWARM);
    opened(&mut window, &pocket);
    let feed = held(&pocket.live).feed.clone().expect("a feed").swarm.expect("a swarm");
    let (c, print) = (&feed.campaigns[0], swarm_feed::print_campaign(&feed.campaigns[0]));
    assert!(says(&window, "First: running") && says(&window, "2 running \u{b7} 3 queued \u{b7} 4 drafts waiting"));
    assert!(says(&window, "5 kept") && says(&window, "A made-up spend"));
    assert!(says(&window, "Waiting for you: 20 drafts to review"));
    let start = |op: &str| match op {
        "start" => format!(r#"{{"type":"swarm-start","campaign":"c1","print":"{print}"}}"#),
        op => format!(r#"{{"type":"swarm-start","campaign":"c1","op":"{op}","print":"{print}"}}"#),
    };
    assert_eq!(sent(&mut window, &pocket, "swarm:do:c1/pause"), (start("pause"), "First".into()));
    assert_eq!(sent(&mut window, &pocket, "swarm:do:c1/stop"), (start("stop"), "First".into()));
    let route = format!(r#"{{"type":"swarm-route","campaign":"c1","order":"cheap","print":"{print}"}}"#);
    assert_eq!(sent(&mut window, &pocket, "swarm:order:c1/cheap"), (route, String::new()));

    window.click("swarm:tab:1");
    assert!(says(&window, "Draft \u{b7} not kept \u{2014} A made-up chapter (waiting)"));
    let none = "swarm:mark:c1//3";
    window.click(none);
    settled(&mut window);
    assert!(held(&pocket.sent).is_empty(), "a mark is on something");
    window.click("swarm:target:c1/play:1");
    window.click("swarm:words");
    window.hands.typed(" not so ");
    let steer = format!(
        r#"{{"type":"swarm-steer","campaign":"c1","deck":"d1","target":"play:1","mark":"WRONG","words":"not so","print":"{print}"}}"#
    );
    assert_eq!(sent(&mut window, &pocket, "swarm:mark:c1/play:1/3"), (steer, "play:1".into()));
    assert!(!says(&window, "not so"));

    window.click("swarm:tab:2");
    assert!(
        says(&window, "Today's spot check")
            && says(&window, "kept by the advisor \u{b7} read from outside \u{b7} sure 2/5")
    );
    assert!(
        window.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("swarm:agree:")).count() == 3,
        "one reversed is done with"
    );
    let row = |n: i32| feed.journal.iter().find(|r| r.n == n).expect("it").clone();
    window.click("swarm:why:c1/7");
    window.hands.typed("made up");
    let reverse = |n: i32, rest: &str| {
        let print = swarm_feed::print_row(&row(n));
        let (before, after) = rest.split_once('|').expect("two");
        format!(r#"{{"type":"swarm-reverse","campaign":"c1","n":{n},{before},"print":"{print}"{after}}}"#)
    };
    let undo = reverse(7, r#""to":"undo","why":"made up"|,"sampled":true"#);
    assert_eq!(
        sent(&mut window, &pocket, &format!("swarm:undo:{}", swarm_feed::print_row(&row(7)))),
        (undo, "Seven".into())
    );
    let agree = reverse(7, r#""to":"agree"|,"sampled":true"#);
    assert_eq!(
        sent(&mut window, &pocket, &format!("swarm:agree:{}", swarm_feed::print_row(&row(7)))),
        (agree, "Seven".into())
    );
    assert_eq!(
        sent(&mut window, &pocket, &format!("swarm:keep:{}", swarm_feed::print_row(&row(8)))),
        (reverse(8, r#""to":"keep"|"#), "Eight".into())
    );
    let class = swarm_feed::print_class(&feed.classes[0]);
    let class = format!(r#"{{"type":"swarm-class","campaign":"c1","cls":"plays","op":"resume","print":"{class}"}}"#);
    assert_eq!(
        sent(&mut window, &pocket, &format!("swarm:class:c1/{}", swarm_feed::print_class(&feed.classes[0]))),
        (class, "Plays are yours for now".into())
    );
    for (filter, there_is, is_not) in [(1, "Seven", "Nine"), (2, "Nine", "Seven"), (3, "Seven", "Eight")] {
        window.click(&format!("swarm:filter:{filter}"));
        assert!(says(&window, there_is) && !says(&window, is_not), "{filter}");
    }

    window.click("swarm:tab:3");
    assert!(says(&window, "8. Eight") && !says(&window, "three") && !says(&window, "Theirs"));
    let rows = [row(8), row(9)];
    let batch = format!(
        r#"{{"type":"swarm-reverse-batch","campaign":"c1","ns":[8,9],"to":"keep","print":"{}"}}"#,
        swarm_feed::batch_print(&rows)
    );
    assert_eq!(
        sent(&mut window, &pocket, &format!("swarm:batch:keep:{}", swarm_feed::batch_print(&rows))),
        (batch, "8. Eight\n9. Nine".into())
    );
    assert_eq!(c.spot, [7]);

    window.click("swarm:campaign");
    window.click("menu:swarm:campaign:c2");
    assert!(says(&window, "1. Theirs"));
    window.click("swarm:tab:0");
    assert!(
        says(&window, "Second: paused") && there(&window, "swarm:do:c2/start") && !there(&window, "swarm:do:c2/pause")
    );
}

#[test]
fn each_of_several_is_answered_by_its_own_press() {
    let two = r#"{"questions":[
        {"conversation":"s1","id":"q1","who":"w","title":"First?","detail":""},
        {"conversation":"s1","id":"q3","who":"w","title":"Third?","detail":""}]}"#;
    let (mut window, pocket) = with_feed(two);
    opened(&mut window, &pocket);
    let press = question(&pocket, "yes", "q3");
    assert_eq!(sent(&mut window, &pocket, &press).1, "Third?");
    let press = question(&pocket, "yes", "q1");
    assert_eq!(sent(&mut window, &pocket, &press).1, "First?");
    // Asked for twice, the desk is called once at a time.
    held(&pocket.did).clear();
    held(&pocket.live).connected = false;
    settled(&mut window);
    window.click("desk:again");
    until(&mut window, |_| !held(&pocket.did).is_empty());
    let did = held(&pocket.did).clone();
    assert_eq!(did, ["connect"]);
}

/// A press begun on one campaign, or on a batch, never ends on another that came in its place.
#[test]
fn a_press_on_a_campaign_is_on_no_other() {
    let (mut window, pocket) = with_feed(SWARM);
    opened(&mut window, &pocket);
    let press = |window: &mut Window, name: &str, feed: String| {
        let (x, y) = window.at(name);
        window.point((x, y));
        window.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
        held(&pocket.live).feed = remote_feed::decode(&feed);
        window.hands.dispatch(Input::Released(x, y, Button::Primary));
        settled(window);
    };
    // The first campaign goes, and the second stands where it stood, running too.
    let gone = SWARM.replace(r#""id":"c1""#, r#""id":"c9""#).replace("First", "Another");
    press(&mut window, "swarm:do:c1/stop", gone);
    for (message, _) in held(&pocket.sent).drain(..) {
        assert!(remote_messages::encode(&message).expect("it writes").contains(r#""campaign":"c1""#));
    }
    assert!(there(&window, "swarm:do:c9/stop") && !there(&window, "swarm:do:c1/stop"));
}

#[test]
fn what_to_do_is_no_longer_than_the_desk_reads() {
    let (mut window, pocket) = with_feed(FEED);
    opened(&mut window, &pocket);
    window.click("desk:brief");
    window.hands.dispatch(Input::Query(&"a".repeat(5_000)));
    let (start, _) = sent(&mut window, &pocket, "desk:start");
    assert_eq!(start.matches('a').count(), 4_000 + start.replace(&"a".repeat(4_000), "").matches('a').count());
    assert!(!start.contains(&"a".repeat(4_001)));
}

// ---- With the sync that carries the letters ---------------------------------------------------------------------------

/// A folder to sync through, and nothing else.
struct Folder;

impl sync::Ways for Folder {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(std::path::Path::new(folder)).of(device)))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("None here.".into())
    }
    fn drive(&self) -> Option<sync::Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody came back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("a".repeat(length))
    }
}

/// The window syncs through `place`, and what that began has ended.
fn syncs(window: &mut Window, place: &tempfile::TempDir) {
    let app = &mut window.hands.app;
    let secrets = Secrets::new(app.folder.clone().expect("a folder"), None);
    sync::reached_by(app, Arc::new(Folder), secrets);
    sync::folder_chosen(app, place.path().to_str().expect("its name"));
    rests(window);
}

/// The window looks until sync has nothing under way, and what it left to the remote is done.
fn rests(window: &mut Window) {
    let until = Instant::now() + Duration::from_mins(1);
    let mut still = 0;
    while still < 20 {
        assert!(Instant::now() < until, "it never ends");
        sync::follow(&mut window.hands.app);
        still = if sync::running(&window.hands.app) { 0 } else { still + 1 };
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// What the door did once it has taken the letters in, which it does on a thread after a sync, and all is at rest.
fn letters(window: &mut Window, door: &Door) -> Vec<String> {
    let until = Instant::now() + Duration::from_mins(1);
    while !held(&door.did).iter().any(|did| did == "letters") {
        assert!(Instant::now() < until, "they are never taken in");
        sync::follow(&mut window.hands.app);
        std::thread::sleep(Duration::from_millis(5));
    }
    rests(window);
    door.done()
}

#[test]
fn a_desk_takes_its_phones_letters_in_after_a_sync_and_sends_its_answers_with_the_next() {
    let (mut window, door) = a_desk();
    let place = tempfile::tempdir().expect("a folder");
    syncs(&mut window, &place);
    assert!(sync::status(&window.hands.app).starts_with("Synced at"), "{}", sync::status(&window.hands.app));
    letters(&mut window, &door);
    // Nothing to answer: one sync, and no more. Its phones are told what is new before it, so that it carries that.
    let told = door.told.load(Ordering::SeqCst);
    sync::sync_now(&mut window.hands.app);
    assert_eq!(letters(&mut window, &door), ["letters"]);
    assert_eq!(door.told.load(Ordering::SeqCst), told + 1);
    // It answers once: the answers go with a sync of their own, after which there is nothing more to say.
    door.answers.store(true, Ordering::SeqCst);
    sync::sync_now(&mut window.hands.app);
    while door.done().is_empty() {
        sync::follow(&mut window.hands.app);
        std::thread::sleep(Duration::from_millis(1));
    }
    door.answers.store(false, Ordering::SeqCst);
    assert_eq!(letters(&mut window, &door), ["letters"]);
    // By itself turned off, the answers wait for the person's own sync.
    window.hands.app.update_settings(|s| s.sync.auto = false);
    door.answers.store(true, Ordering::SeqCst);
    sync::sync_now(&mut window.hands.app);
    assert_eq!(letters(&mut window, &door), ["letters"]);
    // And the letters are taken in after that one too, and after each there is.
    sync::sync_now(&mut window.hands.app);
    assert_eq!(letters(&mut window, &door), ["letters"]);
}

#[test]
fn a_phone_with_its_desk_open_looks_for_what_came_every_ten_seconds() {
    let (mut window, pocket) = with_feed(FEED);
    let place = tempfile::tempdir().expect("a folder");
    syncs(&mut window, &place);
    let ten = Duration::from_secs(10);
    assert!(sync::wait(&window.hands.app).is_some_and(|wait| wait > ten * 2));
    opened(&mut window, &pocket);
    sync::follow(&mut window.hands.app);
    assert!(sync::wait(&window.hands.app).is_some_and(|wait| wait <= ten));
}

/// Whatever a desk's feed says, the phone draws it within a moment, on each of its tabs, and holds no more than it warrants:
/// numbers told as others, one spoilt anywhere, and as much as a line of the desk's can hold of any of its lists.
#[test]
fn a_feed_made_to_hurt_is_drawn_or_left() {
    let mut texts: Vec<(String, String)> = [FEED, SWARM].iter().flat_map(|feed| hurt::told(feed)).collect();
    let mut dice = Dice(hurt::seed());
    texts.extend((0..hurt::cases(400)).map(|n| {
        let (one, other) = if n % 2 == 0 { (FEED, SWARM) } else { (SWARM, FEED) };
        (format!("spoilt {n}"), hurt::bad(&mut dice, one, other))
    }));
    // Each list of either, its first said until the line is full.
    for feed in [FEED, SWARM] {
        let whole: serde_json::Value = serde_json::from_str(feed).expect("JSON");
        for at in ["/questions", "/reviews", "/crews", "/crews/0/tasks", "/schedules", "/profiles"].into_iter().chain([
            "/swarm/campaigns",
            "/swarm/journal",
            "/swarm/drafts",
            "/swarm/classes",
            "/swarm/campaigns/0/targets",
        ]) {
            let Some(one) = whole.pointer(at).and_then(|list| list.get(0)) else { continue };
            let mut feed = whole.clone();
            let many = remote_feed::BYTES_MOST / one.to_string().len();
            *feed.pointer_mut(at).expect("a list") = vec![one.clone(); many].into();
            texts.push((format!("{at} {many} times"), feed.to_string()));
        }
        for at in ["/crews/0/title", "/questions/0/detail", "/swarm/campaigns/0/name", "/swarm/journal/0/title"] {
            let mut feed = whole.clone();
            let Some(place) = feed.pointer_mut(at) else { continue };
            *place = "made-up ".repeat(remote_feed::BYTES_MOST / 8).into();
            texts.push((format!("{at} long"), feed.to_string()));
        }
    }
    let mut drawn = 0;
    let (mut window, pocket) = with_feed(SWARM);
    opened(&mut window, &pocket);
    for (what, text) in texts {
        let ((), took, more) = hurt::weighed(|| {
            let feed = remote_feed::decode(&text);
            assert!(feed.is_some() || !(what.ends_with(" times") || what.ends_with(" long")), "{what} is a feed");
            let Some(feed) = feed else { return };
            drawn += 1;
            held(&pocket.live).feed = Some(feed);
            for tab in 0..3 {
                window.hands.dispatch(Input::Tick);
                window.hands.lay_out();
                let tab = format!("swarm:tab:{tab}");
                if there(&window, &tab) {
                    window.click(&tab);
                }
            }
        });
        assert!(took < Duration::from_secs(20) && more < 512, "{what}: {took:?}, {more} MB");
        if took > Duration::from_secs(2) {
            println!("{what}: {took:?}, {more} MB");
        }
    }
    assert!(drawn > 100, "{drawn}");
    held(&pocket.live).feed = remote_feed::decode(SWARM);
    settled(&mut window);
    assert!(says(&window, "First: running") || there(&window, "swarm:tab:0"));
}
