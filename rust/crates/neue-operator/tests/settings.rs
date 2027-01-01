//! Settings › Claude at your desk, and the bar's Claude, pressed in a real window with the operator behind it.

mod desk;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use desk::{http, now, rpc};
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_net::tunnel::Tunnel;
use neue_operator::center::{Center, Outside};
use neue_operator::desk::{Install, Launch};
use neue_operator::window::Window;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::operator::{self, AtDesk};
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;

struct Seat {
    _dir: tempfile::TempDir,
    host: Host,
    center: Arc<Center>,
}

impl Seat {
    fn new() -> Self {
        Self::with(None)
    }

    fn with(tunnel: Option<Tunnel>) -> Self {
        Self::over(tunnel, None)
    }

    fn over(tunnel: Option<Tunnel>, launch: Option<Arc<dyn Launch>>) -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
        // Tall enough for the whole section.
        host.set_window(1_600, 3_000, 1.0);
        let shown = host.app.waker.clone();
        let center = Center::new(Outside {
            secrets: Secrets::new(root.clone(), None),
            root,
            version: "9.9.9-test".to_string(),
            now,
            zone: |_| 0,
            says: Arc::new(|_| {}),
            window: Window::default(),
            tunnel,
            knocks: |_| Ok((530, String::new())),
            crews: None,
            launch,
            releases: None,
            runs: None,
            changed: Box::new(move || shown.wake()),
        });
        operator::stands(&mut host.app, Arc::clone(&center) as Arc<dyn AtDesk>);
        Self { _dir: dir, host, center }
    }

    /// As the window does between two events.
    fn follow(&mut self) {
        let prefs = self.host.app.settings().operator.clone();
        self.center.apply(&prefs);
        self.host.tick();
    }

    fn shows(&mut self, words: &str) -> bool {
        self.host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value.contains(words))
    }

    fn press(&mut self, name: &str) {
        let at = self.host.lay_out().expect("a page").placed.press_at(name);
        let [left, top, right, bottom] = at.unwrap_or_else(|| panic!("nothing to press called {name}"));
        let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, bottom));
        // One press arriving twice is one, so the next is a moment after.
        std::thread::sleep(Duration::from_millis(30));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }

    fn settings(&mut self) {
        self.host.app.go(PageId::Settings, None);
        self.host.dispatch(Input::Tick);
        // Searched for, and the first of what was found opened.
        self.host.dispatch(Input::Key("slash", false, false, false));
        self.host.dispatch(Input::Typed("let claude work"));
        self.host.dispatch(Input::Key("enter", false, false, false));
    }

    fn copied(&mut self) -> String {
        match self.host.app.asked.pop() {
            Some(Ask::Copy { text, .. }) => text,
            _ => panic!("nothing copied"),
        }
    }
}

#[test]
fn the_switch_opens_it_the_bar_says_claude_and_disconnect_shuts_it() {
    let mut seat = Seat::new();
    seat.settings();
    assert!(seat.shows("Let Claude work in this app") && seat.shows("None yet"), "the section");
    assert!(!seat.shows("On at http"));
    // Another port than the one two apps begin with: the shipping app's is not among them.
    seat.press("settings:operator:port");
    assert!(seat.shows("47619") && !seat.shows("47617"), "the ports");
    #[allow(clippy::disallowed_types)] // Only to be told of a port nobody has.
    let free = std::net::TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("its address").port();
    seat.host.app.menu = None;
    seat.host.app.update_settings(|s| s.operator.port = i32::from(free));
    seat.host.invalidate();
    seat.press("settings:operator:on:on");
    assert!(seat.host.app.settings().operator.on, "turned on by the person's press");
    seat.follow();
    let port = seat.center.port().expect("open");
    assert!(seat.shows(&format!("On at http://127.0.0.1:{port}/mcp")), "it says where");
    // The token is shown by its last four, and copied whole.
    seat.press("settings:operator:copy-token");
    let token = seat.copied();
    assert!(token.len() == 64 && seat.shows(&format!("\u{2022}\u{2022}{}", &token[60..])) && !seat.shows(&token[..60]));
    seat.press("settings:operator:copy-line");
    let line = seat.copied();
    assert!(line.contains("neue-desk-preview") && line.contains(&token) && line.contains(&port.to_string()), "{line}");
    seat.press("settings:operator:copy-address");
    assert_eq!(seat.copied(), format!("http://127.0.0.1:{port}/mcp"));
    // A call comes in: the bar says so on every page, and the section holds it.
    assert!(
        !seat.shows("What Claude did ") && seat.host.laid().expect("a page").placed.press_at("shell:claude").is_none()
    );
    let auth = format!("Bearer {token}");
    let ping = |auth: &str| http(port, "POST", "/mcp", &[("Authorization", auth)], rpc("ping", "{}").as_bytes()).status;
    assert_eq!(ping(&auth), 200);
    seat.host.tick();
    assert!(seat.shows("here  ping  ok"), "written down");
    seat.host.app.go(PageId::Decks, None);
    seat.host.dispatch(Input::Tick);
    // A new token shuts out whoever holds the old one.
    seat.center.regenerate().expect("kept");
    assert_eq!(ping(&auth), 401);
    seat.press("shell:claude");
    assert!(seat.shows("Everything Claude did") && seat.shows("Disconnect"));
    // All of it is kept in Settings, and the press leads to that row (B1722).
    seat.press("menu:claude:all");
    seat.host.dispatch(Input::Tick);
    assert!(seat.shows("What Claude did") && seat.shows("here  ping  ok"));
    seat.press("shell:claude");
    seat.press("menu:claude:off");
    assert!(!seat.host.app.settings().operator.on);
    seat.follow();
    assert_eq!(seat.center.port(), None);
    assert!(seat.host.lay_out().expect("a page").placed.press_at("shell:claude").is_none(), "and the word is gone");
}

#[test]
fn a_window_with_no_operator_says_the_section_is_not_here() {
    let mut seat = Seat::new();
    seat.host.app.with(|held: &mut operator::Operator, _| *held = operator::Operator::default());
    seat.settings();
    assert!(seat.shows("Only the app's own window opens a door to Claude, and this is not one."));
    assert!(seat.shows("“Let Claude work in this app” is unavailable with the current setup."));
    assert!(seat.host.lay_out().expect("a page").placed.press_at("settings:operator:on:on").is_none());
}

#[test]
fn the_door_its_hostname_and_the_test_are_the_persons_to_set() {
    // They stand where there is a tunnel, and every setting of the section that is shown is here.
    let mut seat = Seat::new();
    seat.settings();
    assert!(!seat.shows("Through your door") && !seat.shows("Hostname") && !seat.shows("Not in this version yet"));
    let start = |_: &str, _: neue_net::tunnel::Line, _: neue_net::tunnel::Ended| {
        Ok(Box::new(|| {}) as Box<dyn FnOnce() + Send>)
    };
    let mut seat = Seat::with(Some(Tunnel::new(Box::new(start), Box::new(|| None))));
    seat.settings();
    // Where its asking each time is turned off, in the words of its own documentation (IMPROVEMENTS 7).
    assert!(seat.shows(
        "Always allow, where it asks, stops that for that one tool, and Tool permissions on the connector's own page"
    ));
    assert!(seat.shows("Closed") && seat.shows("https://<hostname>/mcp") && !seat.shows("Not in this version yet"));
    seat.press(DOOR);
    seat.press("settings:operator:only:off");
    let operator = seat.host.app.settings().operator.clone();
    assert!(operator.door && !operator.only_claude && !operator.on, "each its own switch");
    assert!(seat.shows("Open") && !seat.shows("Closed"));
    // With no hostname there is nothing to test or copy.
    seat.press("settings:operator:test");
    assert!(!seat.center.view().checking && seat.center.view().check.is_none());
    assert!(seat.host.lay_out().expect("a page").placed.press_at("settings:operator:copy-connector").is_none());
    // A whole address is kept as its name, and what is no name as none.
    let typed = |seat: &mut Seat, words: &str| {
        seat.press("settings:operator:hostname");
        seat.host.dispatch(Input::Key("a", true, false, false));
        seat.host.dispatch(Input::Typed(words));
        seat.host.dispatch(Input::Key("enter", false, false, false));
        seat.host.app.settings().operator.hostname.clone()
    };
    assert_eq!(typed(&mut seat, "https://Desk.Example.com/mcp"), "desk.example.com");
    assert_eq!(typed(&mut seat, "not a name"), "");
    assert_eq!(typed(&mut seat, "desk.example.com"), "desk.example.com");
    seat.press("settings:operator:copy-connector");
    assert_eq!(seat.copied(), "https://desk.example.com/mcp");
    #[allow(clippy::disallowed_types)] // Only to be told of a port nobody has.
    let free = std::net::TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("its address").port();
    seat.host.app.update_settings(|s| (s.operator.port, s.operator.on) = (i32::from(free), true));
    seat.follow();
    assert!(seat.shows("No tunnel token yet: paste it in Settings"), "what the tunnel says stands under its door");
    seat.press("settings:operator:test");
    let begun = std::time::Instant::now();
    while seat.center.view().check.is_none() {
        assert!(begun.elapsed() < std::time::Duration::from_mins(1), "it never came");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    seat.host.tick();
    assert!(seat.shows("Not reached") && seat.shows("Cloudflare reached no tunnel for desk.example.com (530)"));
}

const DOOR: &str = "settings:operator:door:on";

/// How the system starts an app that is made up.
#[derive(Default)]
struct Starts {
    can: bool,
    left: AtomicBool,
    fails: AtomicBool,
    asked: Mutex<Vec<bool>>,
}

impl Launch for Starts {
    fn can_keep_running(&self) -> bool {
        self.can
    }
    fn keep_running(&self, on: bool) -> Result<(), String> {
        self.asked.lock().expect("the record").push(on);
        if self.fails.load(Ordering::SeqCst) { Err("the system said no".into()) } else { Ok(()) }
    }
    fn keep_running_left(&self) -> bool {
        self.left.load(Ordering::SeqCst)
    }
    fn extension(&self) -> &'static str {
        "msi"
    }
    fn can_install(&self) -> Result<(), String> {
        Err("Nothing is installed by this one.".into())
    }
    fn install(&self, _: &Install<'_>) -> Result<(), String> {
        unreachable!("nobody asks for one here")
    }
    fn end(&self) {}
}

#[test]
fn keep_neue_running_is_made_to_match_its_switch_and_what_was_left_is_taken_away() {
    let starts = Arc::new(Starts { can: true, ..Starts::default() });
    let mut h = Seat::over(None, Some(Arc::clone(&starts) as Arc<dyn Launch>));
    let asked = |h: &mut Seat, want: &[bool]| {
        let began = Instant::now();
        while *starts.asked.lock().expect("the record") != want {
            assert!(began.elapsed() < Duration::from_mins(1), "{:?} never was {want:?}", starts.asked);
            h.follow();
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    h.settings();
    assert!(h.shows("Keep Neue running") && h.host.laid().is_some());
    asked(&mut h, &[]);
    h.press("settings:operator:keep:on");
    assert!(h.host.app.settings().operator.keep_running);
    asked(&mut h, &[true]);
    assert!(h.shows("Registered"));
    // Another of its switches asks nothing more of the system.
    h.host.app.update_settings(|s| s.operator.only_claude = false);
    h.follow();
    starts.fails.store(true, Ordering::SeqCst);
    h.press("settings:operator:keep:off");
    asked(&mut h, &[true, false]);
    let began = Instant::now();
    while !h.shows("Could not remove it: the system said no") {
        assert!(began.elapsed() < Duration::from_mins(1), "it is said");
        h.follow();
        std::thread::sleep(Duration::from_millis(5));
    }

    // The next start: off, and nothing left of it, asks nothing; something left is taken away once, here or on a build that
    // could not register it.
    for (left, can, want) in [(false, true, &[][..]), (true, true, &[false]), (true, false, &[false])] {
        let starts = Arc::new(Starts { can, left: left.into(), ..Starts::default() });
        let mut h = Seat::over(None, Some(Arc::clone(&starts) as Arc<dyn Launch>));
        let began = Instant::now();
        while starts.asked.lock().expect("the record").len() < want.len() {
            assert!(began.elapsed() < Duration::from_mins(1), "never asked. left: {left}, can: {can}");
            h.follow();
            std::thread::sleep(Duration::from_millis(5));
        }
        // And nothing more after it.
        for _ in 0..40 {
            h.follow();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(*starts.asked.lock().expect("the record"), want, "left: {left}, can: {can}");
    }
    // On a build that cannot, the switch is not offered, and one set elsewhere registers nothing.
    let starts = Arc::new(Starts::default());
    let mut h = Seat::over(None, Some(Arc::clone(&starts) as Arc<dyn Launch>));
    h.settings();
    assert!(!h.shows("Keep Neue running"));
    h.host.app.update_settings(|s| s.operator.keep_running = true);
    for _ in 0..40 {
        h.follow();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(starts.asked.lock().expect("the record").is_empty() && !h.shows("Registered"));
}
