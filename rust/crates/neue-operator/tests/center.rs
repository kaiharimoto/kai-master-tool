//! The operator as the app holds it, with a real window behind it: `OperatorTokenTest` and `OperatorDigestHostTest` by name,
//! what is on disk while it is off, and every tool called over HTTP with keys planted in every place that may hold one.

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

mod desk;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use desk::{Came, SECRET, ask, failed, http, now, on, parsed, rpc, text};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::duel::lounge::lounge_probe::Verdict;
use neue_core::json;
use neue_core::operator::held_questions::Told;
use neue_core::operator::operator_digest::HOUR_MS;
use neue_core::operator::operator_inbox::{self, CRASH, InboxMessage, QUESTION};
use neue_core::operator::operator_log::{self, OperatorAlive, OperatorCall, OperatorRefusal, RefusalTally};
use neue_core::operator::operator_probe;
use neue_core::operator::operator_tools as names;
use neue_core::stored::generated::OperatorPrefs;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_net::tunnel::{Ended, LOUNGE, Line, OPERATOR, Tunnel};
use neue_operator::center::{self, Center, Outside, PREVIEW_PORT, QUIET_MS, SHIPPING_PORT, TOKEN};
use neue_operator::desk::Desk;
use neue_operator::tools::Tools;
use neue_operator::window::{About, Window};
use neue_pages::lounge::center::TUNNEL;
use neue_pages::operator::AtDesk;
use neue_pages::shell::{App, Menu, Row};
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;
use quick::quick;

const STORE: &str = "secrets/credentials.json";

struct Place {
    dir: tempfile::TempDir,
    root: DataRoot,
    secrets: Secrets,
    says: Arc<Mutex<Vec<String>>>,
    window: Window,
}

impl Place {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let secrets = Secrets::new(root.clone(), None);
        Self { dir, root, secrets, says: Arc::default(), window: Window::default() }
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn write(&self, name: &str, text: &str) {
        let at = self.data().join(name);
        std::fs::create_dir_all(at.parent().expect("a folder")).expect("the folder");
        std::fs::write(at, text).expect("written");
    }

    fn read(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.data().join(name)).ok()
    }

    fn center(&self) -> Arc<Center> {
        self.with(None, |_| Err("nobody asks".to_string()))
    }

    /// The same with a tunnel to run, and `knocks` for what answers at the person's address.
    fn with(&self, tunnel: Option<Tunnel>, knocks: fn(&str) -> Result<(u16, String), String>) -> Arc<Center> {
        let says = Arc::clone(&self.says);
        Center::new(Outside {
            tunnel,
            knocks,
            root: self.root.clone(),
            secrets: self.secrets.clone(),
            version: "9.9.9-test".to_string(),
            now,
            zone: |_| 0,
            says: Arc::new(move |words| says.lock().expect("the log").push(words.to_string())),
            window: self.window.clone(),
            crews: None,
            launch: None,
            releases: None,
            runs: None,
            changed: Box::new(|| {}),
        })
    }

    /// The switch on, at a port nobody has.
    fn open(&self) -> (Arc<Center>, u16) {
        let center = self.center();
        center.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
        let port = center.port().unwrap_or_else(|| panic!("open: {:?}", center.view()));
        (center, port)
    }

    /// Every file but the marker, by its path and what it holds.
    fn files(&self) -> Vec<(String, String)> {
        fn walk(at: &Path, out: &mut Vec<PathBuf>) {
            for entry in std::fs::read_dir(at).expect("a folder").flatten() {
                if entry.path().is_dir() { walk(&entry.path(), out) } else { out.push(entry.path()) }
            }
        }
        let mut all = Vec::new();
        walk(&self.data(), &mut all);
        all.iter()
            .map(|p| {
                let name = p.strip_prefix(self.data()).expect("inside").to_string_lossy().replace('\\', "/");
                (name, String::from_utf8_lossy(&std::fs::read(p).expect("read")).into_owned())
            })
            .filter(|(name, _)| name != "neue-rs-preview.json")
            .collect()
    }
}

fn free() -> u16 {
    #[allow(clippy::disallowed_types)] // Only to be told of a port nobody has.
    let held = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    held.local_addr().expect("its address").port()
}

// ---- OperatorTokenTest -----------------------------------------------------------------------------------------------

#[test]
fn an_unreadable_keys_file_is_never_written_over() {
    let place = Place::new();
    // Cut short, as a torn write leaves it.
    let whole = r#"{"connection:c1":"made-up-one","lounge:tunnel":"made-up-tunnel","sync:drive":"tok""#;
    place.write(STORE, whole);
    assert_eq!(place.secrets.get("connection:c1"), None);
    assert!(place.secrets.put(TOKEN, "abc").is_err() && place.secrets.remove("connection:c1").is_err());
    let center = place.center();
    center.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
    let view = center.view();
    assert!(
        !view.running && view.problem.is_some_and(|p| p.contains("could not be read")),
        "it stays shut, and says so"
    );
    assert_eq!((center.port(), center.load_token()), (None, None), "no token is made over it");
    assert!(center.regenerate().is_err());
    assert_eq!(place.read(STORE).as_deref(), Some(whole), "every key is still there to be mended");
}

#[test]
fn a_token_is_made_only_over_a_store_read_whole() {
    let place = Place::new();
    place.secrets.put("connection:c1", "made-up-one").expect("kept");
    let token = place.center().load_token().expect("made");
    assert!(token.len() == 64 && token.bytes().all(|b| b.is_ascii_hexdigit()), "{token}");
    assert_eq!(place.secrets.get("connection:c1").as_deref(), Some("made-up-one"), "the other keys are kept");
    // Read again by the next launch, the same one.
    let next = place.center();
    assert_eq!(next.load_token().as_ref(), Some(&token));
    // Made anew, it is another, and it is that one the launch after finds.
    next.regenerate().expect("kept");
    assert!(next.secrets().contains(&token), "the one before is withheld still");
    let new = next.load_token().expect("made");
    assert!(new != token && place.center().load_token() == Some(new));
}

// ---- OperatorDigestHostTest --------------------------------------------------------------------------------------------

#[test]
fn the_hello_keeps_a_cadence_and_the_digest_reads_the_logs() {
    let place = Place::new();
    let center = place.center();
    let tools = Tools::new(Arc::clone(&center) as Arc<dyn Desk>, Arc::default());
    let hello = ask(&tools, names::HELLO, r#"{"reader":"reader-1","check_in_hours":6}"#);
    assert!(!hello.is_error, "{}", hello.content);
    assert!(
        hello.content.contains("check-in every 6 h") && hello.content.contains("last digest never"),
        "{}",
        hello.content
    );
    let every = || {
        let readers = operator_inbox::read_readers(place.read("operator/readers.json").as_deref());
        readers.0.iter().find(|(name, _)| name == "reader-1").expect("kept").1.every
    };
    assert_eq!(every(), 6 * HOUR_MS);
    // A refusal in the log is in the digest, with the file it came from.
    let mut call = OperatorCall::new(now() - 60_000, "here", "127.0.0.1", names::CREW);
    (call.ok, call.code) = (false, "refused_lock".to_string());
    place.write("operator/log.jsonl", &(operator_log::line(&call) + "\n"));
    let digest = ask(&tools, names::DIGEST, "{}");
    assert!(!digest.is_error, "{}", digest.content);
    for said in ["no model wrote it", "refused_lock 1", "operator/log.jsonl"] {
        assert!(digest.content.contains(said), "{said}: {}", digest.content);
    }
    // Reading a cursor keeps the cadence as it was said.
    ask(&tools, names::INBOX, r#"{"reader":"reader-1"}"#);
    assert_eq!(every(), 6 * HOUR_MS);
}

// ---- Off, and the preview's own place ----------------------------------------------------------------------------------

#[test]
fn off_it_opens_nothing_and_writes_nothing() {
    let place = Place::new();
    let center = place.center();
    center.apply(&OperatorPrefs { door: true, keep_running: true, only_claude: false, ..center::off() });
    center.tell(CRASH, "words nobody would read", &[]);
    center.tells(QUESTION, vec![Told { words: "nor these".into(), about: Vec::new() }]);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!((center.port(), center.view().running), (None, false));
    assert_eq!(place.files(), [], "no token, no stamp, no inbox");
    assert!(place.says.lock().expect("the log").is_empty());
}

#[test]
fn turned_on_it_stamps_the_launch_and_then_the_server_and_off_again_it_is_shut() {
    let place = Place::new();
    let (center, port) = place.open();
    let alive = OperatorAlive::decode(&place.read("operator/alive.json").expect("a stamp")).expect("it reads");
    assert_eq!((alive.version.as_str(), alive.port), ("9.9.9-test", i32::from(port)));
    assert!(alive.at > 0 && alive.server_at >= alive.at, "{alive:?}");
    let auth = format!("Bearer {}", center.load_token().expect("a token"));
    let ping = || http(port, "POST", "/mcp", &[("Authorization", &auth)], rpc("ping", "{}").as_bytes()).status;
    assert_eq!(ping(), 200);
    let view = center.view();
    assert!(view.running && view.last_at > 0 && view.calls.len() == 1, "{view:?}");
    let old = center.load_token();
    center.regenerate().expect("kept");
    assert_eq!(ping(), 401, "the old one is refused from the next request");
    assert_ne!(center.load_token(), old);
    assert!(old.is_some_and(|old| center.secrets().contains(&old)), "and is withheld still");
    center.close();
    assert_eq!((center.port(), center.view().problem), (None, None));
}

#[test]
fn the_calls_of_the_runs_before_are_shown_and_fifty_are_kept() {
    let place = Place::new();
    let line = |n: i64| operator_log::line(&OperatorCall::new(n, "here", "127.0.0.1", "ping")) + "\n";
    place.write("operator/log.jsonl", &(1..=60).map(line).collect::<String>());
    let (center, _) = place.open();
    let shown = || center.view().calls.iter().map(|c| c.at).collect::<Vec<_>>();
    assert_eq!(shown(), (11..=60).rev().collect::<Vec<_>>(), "the newest first");
    assert_eq!(center.view().last_at, 0, "none of them came in now");
    center.called(OperatorCall::new(61, "here", "127.0.0.1", "ping"));
    center.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
    assert_eq!(shown(), (12..=61).rev().collect::<Vec<_>>(), "and another port reads nothing again");
}

#[test]
fn a_crash_of_the_last_week_is_told_once() {
    let place = Place::new();
    let crash = |at: i64, headline: &str| {
        format!(
            r#"{{"kind":"caught","at":{at},"version":"1.2.3","headline":"{headline}","fingerprint":"f","id":"abcd"}}"#
        )
    };
    place.write("crashes/20260101-000000.json", &crash(now() - 8 * 24 * HOUR_MS, "long ago"));
    place.write("crashes/20260102-000000.json", &crash(now() - HOUR_MS, "lately"));
    for _ in 0..2 {
        let center = place.center();
        center.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
        let given_up = Instant::now() + Duration::from_mins(3);
        while center.inbox().expect("one").after(0, 9).is_empty() {
            assert!(Instant::now() < given_up, "it was never told");
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(300));
        let told = center.inbox().expect("one").after(0, 9);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].words.contains("caught on 1.2.3: lately. desk_crashes has it."), "{told:?}");
        center.close();
    }
}

#[test]
fn a_port_somebody_has_stamps_no_server() {
    let place = Place::new();
    #[allow(clippy::disallowed_types)] // The other app.
    let other = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let center = place.center();
    let port = i32::from(other.local_addr().expect("its address").port());
    center.apply(&OperatorPrefs { port, ..on() });
    let alive = OperatorAlive::decode(&place.read("operator/alive.json").expect("a stamp")).expect("it reads");
    assert!(alive.at > 0 && alive.server_at == 0, "alive, and no server of it: {alive:?}");
    assert!(center.view().problem.is_some_and(|p| p.contains("another app has it. Trying again in 5 s")));
}

#[test]
fn the_shipping_apps_place_is_never_taken() {
    assert_eq!(center::port_here(SHIPPING_PORT), PREVIEW_PORT);
    assert_ne!(PREVIEW_PORT, SHIPPING_PORT);
    assert_eq!(center::port_here(50_000), 50_000);
    assert!(center::address(SHIPPING_PORT).contains(&PREVIEW_PORT.to_string()));
    let command = center::command(SHIPPING_PORT, "a-token");
    assert!(
        command.contains(" neue-desk-preview http") && command.contains("47619") && !command.contains("47617"),
        "{command}"
    );
}

#[test]
fn with_no_tunnel_the_door_is_shut_whatever_the_settings_say() {
    let place = Place::new();
    let center = place.center();
    center.apply(&OperatorPrefs { door: true, port: i32::from(free()), ..on() });
    assert!(center.view().running && center.view().tunnel.is_none() && !center.prefs().door);
    assert!(!place.says.lock().expect("the log").iter().any(|l| l.contains("the tunnel")));
}

#[test]
fn a_message_of_ais_is_kept_as_read_and_one_of_the_apps_is_not() {
    let place = Place::new();
    let mut of_ai = InboxMessage::new(3, now(), "ai_done", "It is done.");
    of_ai.from = "ai:c1/root".to_string();
    place.write("operator/channel.json", &operator_inbox::encode_ai(&[of_ai]));
    let mine = InboxMessage::new(2, now(), "notice", "Mine.");
    place.write("operator/inbox.jsonl", &(operator_inbox::line(&mine) + "\n"));
    let center = place.center();
    let tools = Tools::new(Arc::clone(&center) as Arc<dyn Desk>, Arc::default());
    let came = ask(&tools, names::INBOX, "{}").content;
    assert!(came.contains("It is done.") && came.contains("Mine."), "{came}");
    let kept = place.read("operator/delivered.json").expect("kept");
    assert!(kept.starts_with("{\"3@") && !kept.contains("\"2@"), "{kept}");
    // Read again from the start, its first read stays.
    ask(&tools, names::INBOX, r#"{"after":0}"#);
    assert_eq!(place.read("operator/delivered.json"), Some(kept));
}

/// Who comes is said in the app's log once each, and no more of them than a day has: a client's name is its own to change.
#[test]
fn a_new_client_is_said_once_and_who_was_refused_is_counted() {
    let place = Place::new();
    let center = place.center();
    let comes = |client: &str| {
        let mut call = OperatorCall::new(now(), "tunnel", "160.79.104.20", names::STATUS);
        call.client = client.to_string();
        center.called(call);
    };
    let said = || std::mem::take(&mut *place.says.lock().expect("the log"));
    for client in ["claude/1", "claude/1", " ", "claude/1"] {
        comes(client);
    }
    let from = "tunnel from 160.79.104.20";
    let new = |client: &str| format!("Claude at your desk: a new client, {client}, {from}");
    assert_eq!(said(), [new("claude/1"), new("unnamed")]);
    (0..400).for_each(|n| comes(&format!("made up {n}")));
    let many = said().len();
    assert!((200..=256).contains(&many), "{many}");
    assert_eq!(operator_log::read(&place.read("operator/log.jsonl").expect("kept")).len(), 404, "each call is written");

    let row = |count| OperatorRefusal { count, ..refusal() };
    center.refused(&[row(3), row(4)]);
    center.refused(&[row(1)]);
    assert_eq!(center.view().refused, 8);
    assert_eq!(place.read("operator/refused.jsonl").expect("kept").lines().count(), 3);
}

/// One address's knocks refused in a minute.
fn refusal() -> OperatorRefusal {
    let mut tally = RefusalTally::default();
    tally.add(now(), "tunnel", "203.0.113.9", "No token, or not this one");
    tally.all().remove(0)
}

#[test]
fn a_missed_check_in_is_said_once_and_stays_until_it_is_dismissed() {
    let place = Place::new();
    let (at, every) = (now() - 10 * HOUR_MS, HOUR_MS);
    place.write("operator/readers.json", &format!(r#"{{"claude":{{"cursor":3,"at":{at},"every":{every}}}}}"#));
    let center = place.center();
    let said = || place.says.lock().expect("the log").len();
    center.look_for_missed();
    center.look_for_missed();
    let missed = center.view().missed;
    assert_eq!((missed.len(), said()), (1, 1), "{missed:?}");
    // The next launch says nothing again, and shows it still.
    let next = place.center();
    next.look_for_missed();
    assert_eq!((next.view().missed.len(), said()), (1, 1));
    next.dismiss(&missed[0].0);
    next.look_for_missed();
    assert!(next.view().missed.is_empty());
}

/// The readers held for a moment are not begun again over, and are read by the next call (B1423).
#[test]
fn readers_that_cannot_be_read_now_are_kept() {
    let place = Place::new();
    place.write("operator/readers.json", r#"{"other":{"cursor":7,"at":1,"every":5}}"#);
    let tools = Tools::new(Arc::clone(&place.center()) as Arc<dyn Desk>, Arc::default());
    let names =
        || operator_inbox::read_readers(place.read("operator/readers.json").as_deref()).0.into_iter().map(|(n, _)| n);
    place.root.refuse("operator/readers.json", 1);
    ask(&tools, names::HELLO, r#"{"reader":"reader-1"}"#);
    assert!(names().any(|name| name == "other"));
    ask(&tools, names::HELLO, r#"{"reader":"reader-1"}"#);
    assert_eq!(names().collect::<Vec<_>>(), ["other", "reader-1"]);
}

/// A log past its limit that cannot be put aside now grows until it can (B1423).
#[test]
fn a_log_that_cannot_be_put_aside_is_not_let_go_of() {
    let place = Place::new();
    let center = place.center();
    let old = "x".repeat(usize::try_from(operator_log::LIMIT).expect("a length")) + "\n";
    place.write("operator/log.jsonl", &old);
    let call = || Desk::called(&*center, OperatorCall::new(now(), "here", "127.0.0.1", names::CREW));
    let long = |name: &str| place.read(name).map_or(0, |text| text.len());
    place.root.refuse("operator/log.jsonl", u32::MAX);
    call();
    assert!(long("operator/log.jsonl") > old.len(), "it is gone");
    place.root.refuse("operator/log.jsonl", 0);
    call();
    assert!(long("operator/log.1.jsonl") > old.len() && long("operator/log.jsonl") < 1_000);
}

// ---- The inbox and its waits -------------------------------------------------------------------------------------------

/// What became of a question held for kai, as the window tells it.
#[test]
fn a_held_question_and_its_answer_are_in_the_inbox_in_turn() {
    let place = Place::new();
    let (center, _) = place.open();
    let one = |words: &str| Told { words: words.into(), about: vec!["question:q-1".into(), "deck:d1".into()] };
    AtDesk::tells(&*center, QUESTION, vec![one("Ai holds a question for kai."), one("kai said no.")]);
    let desk: Arc<dyn Desk> = center.clone();
    let tools = Tools::new(desk, Arc::default());
    let read = || ask(&tools, names::INBOX, r#"{"after":0}"#).content;
    let late = Instant::now() + Duration::from_secs(10);
    while !read().contains("kai said no.") && Instant::now() < late {
        std::thread::sleep(Duration::from_millis(20));
    }
    let all = read();
    let at = |words: &str| {
        all.find(&format!("question [question:q-1, deck:d1]: {words}")).unwrap_or_else(|| panic!("{all}"))
    };
    assert!(at("Ai holds a question for kai.") < at("kai said no."), "{all}");
    // Pressed one after another as fast as may be, they arrive as they were pressed.
    for n in 0..60 {
        AtDesk::tells(&*center, QUESTION, vec![one(&format!("press {n}."))]);
    }
    let late = Instant::now() + Duration::from_secs(10);
    let presses = || {
        let all = ask(&tools, names::INBOX, r#"{"after":0,"limit":200}"#).content;
        let of = |line: &str| line.split("press ").nth(1).and_then(|n| n.strip_suffix('.')?.parse::<i32>().ok());
        all.lines().filter_map(of).collect::<Vec<_>>()
    };
    while presses().len() < 60 && Instant::now() < late {
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(presses(), (0..60).collect::<Vec<_>>());
}

#[test]
fn a_wait_ends_with_a_message_and_with_the_server_and_three_are_held_at_once() {
    let place = Place::new();
    let (center, port) = place.open();
    let auth = format!("Bearer {}", center.load_token().expect("a token"));
    let wait = move |after: usize| {
        let auth = auth.clone();
        std::thread::spawn(move || {
            let call = format!(r#"{{"name":"desk_wait","arguments":{{"after":{after},"seconds":60}}}}"#);
            http(port, "POST", "/mcp", &[("Authorization", &auth)], rpc("tools/call", &call).as_bytes())
        })
    };
    let began = std::time::Instant::now();
    let first = wait(0);
    std::thread::sleep(Duration::from_millis(200));
    center.tell(CRASH, "It ended on its own.", &["crash:1".to_string()]);
    let came = text(&first.join().expect("answered").result());
    assert!(came.contains("It ended on its own.") && came.contains("[cursor: 1"), "{came}");
    // One that waits its second out leaves its place to another.
    for _ in 0..2 {
        let call = r#"{"name":"desk_wait","arguments":{"seconds":1}}"#;
        let own = format!("Bearer {}", center.load_token().expect("a token"));
        let came = http(port, "POST", "/mcp", &[("Authorization", &own)], rpc("tools/call", call).as_bytes()).result();
        assert!(text(&came).contains("Nothing new after 1."), "{}", text(&came));
    }
    // Three more wait for the next, and a fourth is told to read.
    let held: Vec<_> = (0..3).map(|_| wait(1)).collect();
    std::thread::sleep(Duration::from_millis(500));
    assert!(held.iter().all(|one| !one.is_finished()), "each of the three waits");
    let fourth = wait(1).join().expect("answered").result();
    assert!(failed(&fourth) && text(&fourth).contains("3 waits are already open"), "{}", text(&fourth));
    // The switch turned off lets them go.
    let there = Arc::strong_count(&center);
    center.close();
    for one in held {
        let _ = one.join();
    }
    // Whoever asked is told nothing more, and what answered them ends with it: nothing of the server's holds the app.
    let until = std::time::Instant::now() + Duration::from_secs(5);
    while Arc::strong_count(&center) >= there && std::time::Instant::now() < until {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(Arc::strong_count(&center), 1, "from {there}");
    assert!(began.elapsed() < Duration::from_secs(20), "nobody waited their minute out");
    // Its ids go on from there at the next launch.
    let next = place.center();
    next.apply(&OperatorPrefs { port: i32::from(free()), ..on() });
    assert_eq!(next.inbox().expect("one").last(), 1);
}

// ---- A real window behind it -------------------------------------------------------------------------------------------

fn host(place: &Place) -> Host {
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&place.root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&place.root)), None, Box::new(|_| {}));
    host.app.version = "9.9.9-test".to_string();
    host.set_window(1_600, 900, 1.0);
    host
}

/// One request answered while the window goes on answering what it is asked.
fn through(place: &Place, host: &mut Host, port: u16, auth: &str, body: &str) -> Came {
    let (auth, body) = (auth.to_string(), body.to_string());
    let asks = std::thread::spawn(move || http(port, "POST", "/mcp", &[("Authorization", &auth)], body.as_bytes()));
    let about = || About {
        version: "9.9.9-test".to_string(),
        system: "a test".to_string(),
        ran: 65 * 60_000,
        memory: "a little".to_string(),
        machine: "8 threads".to_string(),
        tunnel: Some(vec!["lounge".to_string(), "operator".to_string()]),
    };
    while !asks.is_finished() {
        place.window.answer(host, &about);
        std::thread::sleep(Duration::from_millis(1));
    }
    asks.join().expect("answered")
}

/// Keys as every place may hold them: where the app keeps them, and where they never should be.
fn plant(place: &Place, host: &mut Host) {
    // One with what JSON writes another way, so that it stands in a file as no search for it would find it.
    let odd = "made\\up\"key/with\u{e9}and-a-tail";
    for (key, value) in [("ai:made-up", SECRET), ("lounge:tunnel", "made-up-tunnel-token-0123456789"), ("odd", odd)] {
        place.secrets.put(key, value).expect("kept");
    }
    let quoted = json::to_text(&json::Element::string(odd));
    let deep = json::to_text(&json::Element::string(&quoted));
    let both = format!("{SECRET} and {odd} and {quoted} and {deep}");
    for name in [
        "ai/credentials.json",
        "browser/Default/Cookies",
        "cli-run/mcp-1.json",
        "logs/neue.log",
        "logs/neue.1.log",
        "ai/notes.md",
        "ai/sessions/s1.json",
        "duel/lines.txt",
        // As a conversation keeps what a tool answered: JSON in JSON.
        "ai/sessions/s2.json",
    ] {
        place.write(name, &both);
    }
    let inside = |shape: &str| shape.replace("KEY", SECRET);
    for (name, shape) in [
        (
            "ai/crews/c1/log-1000.jsonl",
            r#"{"seq":1,"at":5,"from":"t1","kind":"spawned","text":"KEY","role":"KEY","lane":"KEY"}
{"seq":2,"at":9,"from":"t1","kind":"ended","state":"failed","text":"KEY"}"#,
        ),
        (
            "ai/crews/c1/wrote.json",
            r#"[{"n":1,"task":"KEY","role":"KEY","tool":"KEY","resource":"KEY","words":"KEY","at":5,"path":"KEY","kind":"memory"}]"#,
        ),
        ("ai/swarm/camp1/campaign.json", r#"{"id":"camp1","name":"KEY","deck":"KEY","state":"running"}"#),
        ("ai/swarm/camp1/log.jsonl", r#"{"at":1,"text":"KEY"}"#),
        ("ai/courses/study1/course.json", r#"{"state":"KEY","at":3}"#),
        (
            "ai/guides/d1.book.json",
            r#"{"title":"KEY","chapters":[{"id":"c1","title":"KEY","summary":"KEY","sections":[]}]}"#,
        ),
        ("ai/feedback.jsonl", r#"{"id":"1","at":1,"target":"KEY","kind":"good"}"#),
        (
            "crashes/20260101-000000.json",
            r#"{"kind":"caught","at":7,"version":"1.0.0","headline":"KEY","trace":"KEY","fingerprint":"KEY","id":"abcd","log":["KEY"]}"#,
        ),
        ("updates/notes.json", r#"{"1.0.0":"KEY"}"#),
        ("operator/refused.jsonl", r#"{"minute":60000,"door":"here","address":"KEY","count":1,"why":"KEY"}"#),
    ] {
        place.write(name, &inside(shape));
    }
    // And where the window shows it: a deck's name, and a setting.
    host.app.builder.name = format!("My deck {SECRET}");
    host.app.update_settings(|s| {
        s.ai = neue_core::kotlinx::decode(
            &inside(r#"{"connections":[{"id":"c1","provider":"made-up","label":"KEY","model":"KEY","baseUrl":"https://me:KEY@made-up.example"}],"active":"c1"}"#),
            &neue_core::kotlinx::Config::DEFAULT,
        )
        .expect("Ai's settings");
    });
    host.invalidate();
}

/// What every tool is asked with: nothing, something of the wrong kind, and what each is for.
const ASKED: &[&str] = &[
    "{}",
    r#"{"path":5,"id":[1],"kind":{},"offset":"x","tail":"many","grep":null,"crop":7,"under":[],"fingerprint":{"a":1},"deck":3,"chapter":false,"hours":"soon","days":[],"limit":-4,"after":"none","reader":["a"],"seconds":-1,"window":{},"check_in_hours":"often","depth":"deep","glob":9,"brief":"maybe"}"#,
    r#"{"path":"ai/notes.md","id":"c1","kind":"crew","deck":"d1","fingerprint":"abcd","window":"phone","seconds":1,"tail":-1,"offset":-9,"limit":0}"#,
    r#"{"path":"logs/neue.log","id":"camp1","deck":"d1","chapter":"c1","grep":"KEY","under":"My deck","hours":168,"seconds":1,"crop":{"x":0,"y":0,"w":40,"h":40}}"#,
    r#"{"path":"secrets/credentials.json","id":"study1","deck":"../x","fingerprint":"zz","seconds":1,"brief":true,"compare_to":"shot-1"}"#,
    r#"{"path":"","depth":4,"glob":"*","seconds":1,"older":true,"reader":"KEY","request_id":"r1"}"#,
];

/// Whether `tool` is given `key` as it is asked: its own, or one that goes with any; `no_tool` is given all.
fn takes(tool: &str, key: &str) -> bool {
    let spec = names::served().into_iter().find(|spec| spec.name == tool);
    let own = |spec: ToolSpec| tool_spec::obj(&spec.schema, "properties").is_some_and(|all| all.get(key).is_some());
    ["reader", "request_id"].contains(&key) || spec.is_none_or(own)
}

#[test]
fn no_key_leaves_by_any_tool_whatever_it_is_asked() {
    let place = Place::new();
    let mut host = host(&place);
    plant(&place, &mut host);
    let (center, port) = place.open();
    let token = center.load_token().expect("a token");
    let auth = format!("Bearer {token}");
    let keys: Vec<String> = place.secrets.values();
    assert!(keys.len() == 4 && keys.contains(&token));
    let mut answered = 0;
    let mut withheld = 0;
    for tool in names::all().iter().map(|t| t.name.as_str()).chain([names::NOTE, "no_tool"]) {
        for arguments in ASKED {
            // Of each, what this tool takes: with one it does not know, it would say no more than that (B1766).
            let mut of = json::Object::default();
            for (key, value) in parsed(&arguments.replace("KEY", SECRET)).entries().filter(|(key, _)| takes(tool, key))
            {
                of.put(key, value.clone());
            }
            let arguments = json::to_text(&json::Element::Object(of));
            let body = rpc("tools/call", &format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#));
            // Twice, with one id: a tool that reads answers again, and says no more the second time.
            for n in 0..2 {
                if tool == names::WAIT {
                    // Or the one asked with nothing waits its four minutes.
                    center.tell(CRASH, &format!("{SECRET} {n} {arguments}"), &[]);
                }
                let came = through(&place, &mut host, port, &auth, &body);
                assert!(came.status == 200, "{tool} {arguments}: {} {}", came.status, came.body);
                let words = if came.body.contains("\"result\"") { text(&came.result()) } else { String::new() };
                for key in &keys {
                    let written = json::to_text(&json::Element::string(key));
                    let written = &written[1..written.len() - 1];
                    // As JSON holds it once, and as it holds what was JSON already.
                    let again = json::to_text(&json::Element::string(written));
                    let again = &again[1..again.len() - 1];
                    for piece in [key.as_str(), written, again] {
                        assert!(!came.body.contains(piece), "{tool} {arguments}: {}", came.body);
                        assert!(!words.contains(piece), "{tool} {arguments}: {words}");
                    }
                }
                answered += usize::from(!came.body.contains("\"isError\":true"));
                withheld += usize::from(came.body.contains("a key, withheld"));
            }
        }
    }
    assert!(answered > 100 && withheld > 40, "{answered} answered, {withheld} with a key withheld");
    // Nor is one written down: what the operator itself writes, and the app's own log.
    center.close();
    for (name, text) in place.files() {
        let planted = !name.starts_with("operator/") || name == "operator/refused.jsonl";
        assert!(planted || keys.iter().all(|key| !text.contains(key)), "{name}: {text}");
    }
    let said = place.says.lock().expect("the log").join("\n");
    assert!(keys.iter().all(|key| !said.contains(key)), "{said}");
}

#[test]
fn the_window_answers_for_itself_and_a_picture_of_it_draws_nothing_on_the_screen() {
    let place = Place::new();
    let mut host = host(&place);
    let (center, port) = place.open();
    let auth = format!("Bearer {}", center.load_token().expect("a token"));
    // Hidden, as it is while it is minimised, and at rest.
    host.lay_out().expect("a page");
    host.take_redraw();
    host.set_hidden(true);
    let ask = |host: &mut Host, tool: &str, arguments: &str| {
        let body = rpc("tools/call", &format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#));
        through(&place, host, port, &auth, &body).result()
    };
    let status = text(&ask(&mut host, names::STATUS, "{}"));
    for said in [
        "App: Neue (Rust preview) 9.9.9-test on a test",
        "Lounge: closed \u{b7} the tunnel runs for lounge, operator",
        "Running for: 1 h 5 min \u{b7} a little",
        "Page in view: Builder",
        "Connections: none",
        "server open since",
    ] {
        assert!(status.contains(said), "{said}: {status}");
    }
    // With nobody wanting the tunnel, it does not run.
    let asks = std::thread::spawn({
        let center = Arc::clone(&center);
        move || Desk::live(center.as_ref())
    });
    while !asks.is_finished() {
        place.window.answer(&mut host, &About::default);
        std::thread::sleep(Duration::from_millis(1));
    }
    let status = format!("{:?}", asks.join().expect("answered"));
    assert!(status.contains("the tunnel is not running"), "{status}");
    let prefs = text(&ask(&mut host, names::PREFS, "{}"));
    assert!(prefs.contains("\"operator\"") && prefs.contains("\"theme\""), "{prefs}");
    // A connection's address may hold a login, which is no key the app keeps: it is left out whole.
    let ai = r#"{"connections":[{"id":"c1","provider":"made-up","baseUrl":"https://me:a-login@made-up.example"}]}"#;
    let ai = neue_core::kotlinx::decode(ai, &neue_core::kotlinx::Config::DEFAULT).expect("Ai's settings");
    host.app.update_settings(|s| s.ai = ai);
    let prefs = text(&ask(&mut host, names::PREFS, "{}"));
    assert!(prefs.contains("\"connections\"") && !prefs.contains("a-login") && !prefs.contains("baseUrl"), "{prefs}");
    host.lay_out().expect("a page");
    let shot = ask(&mut host, names::SCREENSHOT, "{}");
    assert!(text(&shot).contains("the window is 1600\u{d7}900 pixels, sent at 1280\u{d7}720"), "{}", text(&shot));
    let again = text(&ask(&mut host, names::SCREENSHOT, r#"{"compare_to":"shot-1"}"#));
    assert!(again.contains("Since shot-1: Nothing changed"), "{again}");
    let outside = ask(&mut host, names::SCREENSHOT, r#"{"crop":{"x":1600,"y":0,"w":5,"h":5}}"#);
    assert!(failed(&outside) && text(&outside).contains("1600\u{d7}900"));
    // What the page shows and offers, each where it is.
    let tree = text(&ask(&mut host, names::TREE, "{}"));
    let line = |start: &str| tree.lines().find(|l| l.trim_start_matches(' ').starts_with(start)).map(str::to_string);
    let undo = line("push button \"Undo\"").unwrap_or_else(|| panic!("a button: {tree}"));
    assert!(undo.ends_with("off: Nothing to undo [disabled] (892,12 52\u{d7}24)"), "{undo}");
    assert!(line("card \"Made-up Abacus\"").is_some() && line("text field \"search\"").is_some(), "{tree}");
    assert!(line("text \"Undo\"").is_none(), "its words are said once");
    assert!(!tree.contains("covered by"), "nothing stands over anything");
    // Under a menu everything is covered but the menu.
    host.app.menu = Some(Menu::new("made", (300.0, 300.0), vec![Row::new("one", "The one", |_: &mut App| {})]));
    host.invalidate();
    let tree = text(&ask(&mut host, names::TREE, "{}"));
    let of = |name: &str| tree.lines().find(|l| l.contains(&format!("push button \"{name}\""))).map(str::to_string);
    assert!(of("Undo").is_some_and(|l| l.contains("covered by")), "{tree}");
    assert!(of("The one").is_some_and(|l| !l.contains("covered by")), "{tree}");
    host.app.menu = None;
    host.invalidate();
    host.set_hidden(false);
    host.lay_out().expect("a page");
    host.take_redraw();
    ask(&mut host, names::SCREENSHOT, "{}");
    ask(&mut host, names::TREE, "{}");
    assert!(!host.take_redraw(), "looking at it owes the screen no frame");
}

#[test]
fn a_window_that_does_not_answer_is_said_to_be_busy() {
    quick(Duration::from_secs(5), || {
        let place = Place::new();
        let window = place.window.clone();
        let began = std::time::Instant::now();
        assert!(
            window.live(neue_operator::window::Runs::default()).is_err_and(|why| why.contains("did not answer in 3 s"))
        );
        let took = began.elapsed();
        // And it is not answered late: what nobody waits for is let go of.
        let mut host = host(&place);
        assert!(window.answer(&mut host, &|| panic!("nobody asks any more")));
        assert!(!window.answer(&mut host, &About::default));
        took
    });
}

#[test]
fn an_inbox_that_has_grown_keeps_its_last_five_hundred() {
    let place = Place::new();
    let line = |id: i64| operator_inbox::line(&InboxMessage::new(id, now(), "notice", &"x".repeat(1_700))) + "\n";
    place.write("operator/inbox.jsonl", &(1..=600).map(line).collect::<String>());
    let (center, _) = place.open();
    center.tell(CRASH, "one more", &[]);
    let kept = place.read("operator/inbox.jsonl").expect("kept");
    assert_eq!(kept.lines().count(), 501);
    assert!(
        kept.starts_with("{\"id\":101,") && kept.trim_end_matches('\n').ends_with('}') && kept.contains("one more")
    );
}

/// The round trip of every store (`docs/release/DATA.md`): what the Kotlin app and its Ai had to say to Claude at the desk
/// (`UnderWay.kt`). What was read there stays read, what was not is unread here, the next message is numbered after them, and the log
/// of the calls goes on. `tools/rewrite/stores.sh` runs it on the folder the app just left.
#[test]
fn what_kotlin_left_to_be_read_is_read_here() {
    let Ok(back) = std::env::var("NEUE_STORES_BACK") else { return };
    for back in [back.clone(), back + "-plain"] {
        let theirs = PathBuf::from(&back).join("operator");
        let place = Place::new();
        for file in std::fs::read_dir(&theirs).expect("its folder").map(|f| f.expect("a file")) {
            place.write(&format!("operator/{}", file.file_name().display()), "");
            std::fs::copy(file.path(), place.data().join("operator").join(file.file_name())).expect("copied");
        }
        let read_before = place.read("operator/delivered.json").expect("what was read");
        let (center, _) = place.open();
        let tools = Tools::new(Arc::clone(&center) as Arc<dyn Desk>, Arc::default());
        let came = ask(&tools, names::INBOX, "{}").content;
        for words in ["A made-up notice.", "The first is done.", "The second is done."] {
            assert!(came.contains(words), "{words}: {came}");
        }
        let read = place.read("operator/delivered.json").expect("kept");
        let one = |text: &str| text.trim_matches(['{', '}']).split(',').map(str::to_string).collect::<Vec<_>>();
        assert!(one(&read).contains(&one(&read_before)[0]) && read.contains("\"3@"), "{read_before} then {read}");
        center.tell("notice", "One more.", &[]);
        assert_eq!(center.inbox().expect("one").last(), 4, "numbered on from Kotlin's");
        center.called(OperatorCall::new(now(), "here", "127.0.0.1", "ping"));
        drop(tools);
        center.close();
        for name in ["log.jsonl", "inbox.jsonl", "channel.json", "delivered.json"] {
            std::fs::copy(place.data().join("operator").join(name), theirs.join(name)).expect("copied back");
        }
        let changed = "operator/log.jsonl\t/9999\noperator/inbox.jsonl\t/9999\noperator/delivered.json\t/9999\n";
        let list = format!("{back}.changed.tsv");
        let had = std::fs::read_to_string(&list).expect("what the app changed");
        std::fs::write(list, had + changed).expect("written");
    }
}

// ---- the tunnel --------------------------------------------------------------------------------------------------------

/// What a program in `cloudflared`'s place is told by, one for each that was started, and how many were stopped.
#[derive(Default)]
struct Programs {
    started: Mutex<Vec<(String, Line, Ended)>>,
    stopped: Mutex<usize>,
}

impl Programs {
    /// The app's one tunnel over them, its token read among the app's keys as the app reads it.
    fn tunnel(self: &Arc<Self>, secrets: &Secrets) -> Tunnel {
        let (mine, secrets) = (Arc::clone(self), secrets.clone());
        let start = move |token: &str, line: Line, ended: Ended| {
            mine.started.lock().expect("it").push((token.to_string(), line, ended));
            let mine = Arc::clone(&mine);
            Ok(Box::new(move || *mine.stopped.lock().expect("it") += 1) as Box<dyn FnOnce() + Send>)
        };
        Tunnel::new(Box::new(start), Box::new(move || secrets.get(TUNNEL)))
    }

    fn started(&self) -> usize {
        self.started.lock().expect("it").len()
    }

    fn ends(&self) {
        let ended = self.started.lock().expect("it").last().map(|p| Arc::clone(&p.2)).expect("one runs");
        ended(1);
    }

    fn says(&self, line: &str) {
        let told = self.started.lock().expect("it").last().map(|p| Arc::clone(&p.1)).expect("one runs");
        told(line);
    }
}

/// `done`, waited for a little: the tunnel's lines are heard on a thread of their own.
fn soon(what: &str, done: impl Fn() -> bool) {
    let begun = std::time::Instant::now();
    while !done() {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn says(center: &Center) -> String {
    center.view().tunnel.unwrap_or_default()
}

const UP: &str = "INF Registered tunnel connection connIndex=0";

#[test]
fn both_doors_share_one_tunnel_and_claudes_says_how_it_stands() {
    let place = Place::new();
    let programs = Arc::<Programs>::default();
    let tunnel = programs.tunnel(&place.secrets);
    let center = place.with(Some(tunnel.clone()), |_| Err("nobody asks".to_string()));
    let mut prefs = OperatorPrefs { port: i32::from(free()), door: true, hostname: "desk.example.com".into(), ..on() };
    center.apply(&prefs);
    assert!(center.prefs().door && says(&center).starts_with("No tunnel token yet"), "{}", says(&center));
    assert_eq!(programs.started(), 0);
    // A token pasted for the Lounge is this door's too.
    place.secrets.put(TUNNEL, "made-up-token").expect("kept");
    center.apply(&prefs);
    assert_eq!((programs.started(), says(&center).as_str()), (1, "Connecting\u{2026}"));
    programs.says(UP);
    soon("the connection", || says(&center) == "Connected: Claude can knock at https://desk.example.com/mcp");
    // The Lounge comes and goes, and cuts nobody off.
    let (line, ended): (Line, Ended) = (Arc::new(|_| {}), Arc::new(|_| {}));
    tunnel.want(LOUNGE, &line, &ended).expect("joined");
    tunnel.release(LOUNGE);
    assert_eq!((programs.started(), tunnel.wanting()), (1, vec![OPERATOR.to_string()]));
    programs.says("INF Unregistered tunnel connection connIndex=0");
    soon("its loss", || says(&center).contains("lost its connections"));
    // The door shut lets go of it, and says nothing of it any more.
    prefs.door = false;
    center.apply(&prefs);
    assert_eq!((*programs.stopped.lock().expect("it"), center.view().tunnel), (1, None));
    // The Lounge has it first: the door joins, and hears what is up already.
    tunnel.want(LOUNGE, &line, &ended).expect("up");
    programs.says(UP);
    prefs.door = true;
    center.apply(&prefs);
    soon("what was up", || says(&center).starts_with("Connected"));
    assert_eq!(programs.started(), 2);
    center.close();
    assert_eq!(tunnel.wanting(), [LOUNGE], "the app closing lets go of this door's alone");
    let kept = place.files().into_iter().filter(|(name, _)| name != STORE);
    assert!(!kept.map(|(_, text)| text).any(|text| text.contains("made-up-token")), "and its token is written nowhere");
    assert!(!place.says.lock().expect("the log").iter().any(|l| l.contains("made-up-token")));
}

#[test]
fn a_tunnel_that_ended_is_said_to_have_before_the_next_is_up() {
    let place = Place::new();
    place.secrets.put(TUNNEL, "made-up-token").expect("kept");
    let programs = Arc::<Programs>::default();
    let center = place.with(Some(programs.tunnel(&place.secrets)), |_| Err("nobody asks".to_string()));
    center.apply(&OperatorPrefs { port: i32::from(free()), door: true, ..on() });
    programs.says(UP);
    soon("the connection", || says(&center).starts_with("Connected"));
    programs.ends();
    soon("its end", || says(&center) == "The tunnel stopped (1): starting it again in 5 s");
    let log = place.says.lock().expect("the log").join("\n");
    assert!(log.contains("the tunnel stopped (1); restart 1 in 5 s"), "{log}");
    center.close();
}

/// The test's own way out through the internet and back: to the port in `BACK`, as Cloudflare would send it on.
static BACK: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0);
static CLOCK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(1_798_000_000_000);

fn round(url: &str) -> Result<(u16, String), String> {
    let path = url.strip_prefix("https://desk.example.com").ok_or("another address")?;
    let port = BACK.load(std::sync::atomic::Ordering::SeqCst);
    if port == 0 {
        return Err("nobody answers there".to_string());
    }
    let came = http(port, "GET", path, &[("CF-Connecting-IP", "203.0.113.9")], b"");
    Ok((came.status, came.body))
}

#[test]
fn settings_test_knocks_from_outside_and_a_quiet_tunnel_is_tested_by_itself() {
    use std::sync::atomic::Ordering::SeqCst;
    let place = Place::new();
    place.secrets.put(TUNNEL, "made-up-token").expect("kept");
    let programs = Arc::<Programs>::default();
    let says = Arc::clone(&place.says);
    let center = Center::new(Outside {
        root: place.root.clone(),
        secrets: place.secrets.clone(),
        version: "9.9.9-test".to_string(),
        now: || CLOCK.load(SeqCst),
        zone: |_| 0,
        says: Arc::new(move |words| says.lock().expect("the log").push(words.to_string())),
        window: place.window.clone(),
        tunnel: Some(programs.tunnel(&place.secrets)),
        knocks: round,
        crews: None,
        launch: None,
        releases: None,
        runs: None,
        changed: Box::new(|| {}),
    });
    let found = |words: &str| {
        center.test();
        soon(words, || center.view().check.is_some_and(|c| c.verdict == Verdict::Fail && c.words.starts_with(words)));
    };
    let mut prefs = OperatorPrefs { port: i32::from(free()), door: true, ..on() };
    center.apply(&prefs);
    found("Type the hostname Cloudflare carries");
    prefs.hostname = "desk.example.com".into();
    center.apply(&OperatorPrefs { on: false, ..prefs.clone() });
    found("Turn on Let Claude work in this app first");
    center.apply(&prefs);
    BACK.store(center.port().expect("open"), SeqCst);
    center.test();
    soon("the way round", || center.view().check.is_some_and(|c| c.verdict == Verdict::Ok));
    assert!(center.view().check.expect("found").words.contains("https://desk.example.com/mcp"));
    // Its number is good for the one knock.
    assert_eq!(center.probe_nonce(), None);
    let late = round(&operator_probe::url("desk.example.com", "abc").expect("an address")).expect("answered");
    assert_eq!(late.0, 404);
    // Half an hour with nobody through the tunnel, and it is tested; a call through it begins the half hour again.
    let tested = || place.says.lock().expect("the log").iter().filter(|l| l.contains("tested it")).count();
    center.look_at_tunnel();
    assert_eq!(tested(), 0);
    CLOCK.fetch_add(QUIET_MS - 1, SeqCst);
    center.look_at_tunnel();
    assert_eq!(tested(), 0);
    let call = OperatorCall::new(CLOCK.load(SeqCst), "tunnel", "203.0.113.9", "desk_status");
    Desk::called(center.as_ref(), call);
    CLOCK.fetch_add(QUIET_MS - 1, SeqCst);
    center.look_at_tunnel();
    assert_eq!(tested(), 0, "somebody came through");
    Desk::called(center.as_ref(), OperatorCall::new(CLOCK.load(SeqCst), "here", "127.0.0.1", "desk_status"));
    CLOCK.fetch_add(1, SeqCst);
    center.look_at_tunnel();
    assert_eq!(tested(), 1, "a call on this computer says nothing of the tunnel");
    let log = place.says.lock().expect("the log").clone();
    assert!(log.iter().any(|l| l.contains("for 30 min; tested it: OK: Claude can reach this desk")), "{log:?}");
    center.look_at_tunnel();
    assert_eq!(tested(), 1, "and not again at once");
    // What it found is what is written, when that is that nobody comes through.
    BACK.store(0, SeqCst);
    CLOCK.fetch_add(QUIET_MS, SeqCst);
    center.look_at_tunnel();
    let last = place.says.lock().expect("the log").last().cloned().unwrap_or_default();
    assert!(last.contains("for 30 min; tested it: ") && !last.contains("tested it: OK"), "{last}");
    let tested = || tested() - 1;
    center.apply(&OperatorPrefs { door: false, ..prefs });
    CLOCK.fetch_add(2 * QUIET_MS, SeqCst);
    center.look_at_tunnel();
    assert_eq!(tested(), 1, "nor with the door shut");
}

/// B991: a wait whose client is gone gives its place back, and what comes after is kept as read by nobody.
#[test]
fn a_wait_whose_client_is_gone_gives_its_place_back() {
    use std::io::Write;
    let place = Place::new();
    let (center, port) = place.open();
    let auth = format!("Bearer {}", center.load_token().expect("a token"));
    let asks = |seconds: i32| {
        let call = format!(r#"{{"name":"desk_wait","arguments":{{"after":0,"seconds":{seconds}}}}}"#);
        rpc("tools/call", &call)
    };
    let waits = || {
        let body = asks(240);
        let head = format!("POST /mcp HTTP/1.1\r\nAuthorization: {auth}\r\nContent-Length: {}\r\n\r\n", body.len());
        #[allow(clippy::disallowed_types)] // A client that will not stay for its answer.
        let mut socket = std::net::TcpStream::connect(("127.0.0.1", port)).expect("let in");
        socket.write_all((head + &body).as_bytes()).expect("asked");
        socket
    };
    let wait = || http(port, "POST", "/mcp", &[("Authorization", &auth)], asks(1).as_bytes()).result();
    let gone = [waits(), waits(), waits()];
    std::thread::sleep(Duration::from_millis(500));
    let refused = wait();
    assert!(failed(&refused) && text(&refused).contains("3 waits are already open"), "{}", text(&refused));
    drop(gone);
    std::thread::sleep(Duration::from_millis(1_500));
    let taken = wait();
    assert!(!failed(&taken) && text(&taken).contains("Nothing new after 0."), "{}", text(&taken));
    // One that goes just before word comes is given none of it.
    let one = waits();
    std::thread::sleep(Duration::from_millis(300));
    drop(one);
    std::thread::sleep(Duration::from_millis(50));
    center.tell(CRASH, "It ended on its own.", &["crash:1".to_string()]);
    std::thread::sleep(Duration::from_millis(300));
    let call = rpc("tools/call", r#"{"name":"desk_inbox","arguments":{}}"#);
    let next = http(port, "POST", "/mcp", &[("Authorization", &auth)], call.as_bytes()).result();
    assert!(text(&next).contains("It ended on its own."), "nobody had read it: {}", text(&next));
    center.close();
}
