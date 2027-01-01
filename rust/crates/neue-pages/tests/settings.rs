//! The Settings page's own hands: every topic and what it holds on each device, every choice made and unmade, the search and
//! its keys, what Back and Esc put away, and the page in a short window and at 360 dp.

use neue_pages_common as common;

use common::window::Window;
use neue_core::data::pool_sync::{PoolCheck, PoolProgress};
use neue_core::edition;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::settings::settings_catalog::{self as catalog, SettingsFamily, SettingsTopic};
use neue_core::stored::generated::{NeuePreferences, NeueTheme};
use neue_pages::builder::Form;
use neue_pages::chessy::takeover::Takeovers;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::menus::Ask;
use neue_pages::offline::{self, Job};
use neue_pages::shell::{PageId, Work};
use neue_pages::{backups, diagnostics, start};
use std::sync::{Arc, Mutex};

const PHONE: Form = Form::Phone { tall: true };
const DETAIL: &str = "scroll:settings:detail";
const INDEX: &str = "scroll:settings:index";
const RESULTS: &str = "scroll:settings:results";

/// The page in a window of `size` pixels at `density`.
fn sized(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::bare(form, size, density);
    window.hands.app.version = "0.4.0".into();
    window.go(PageId::Settings);
    window
}

fn desk() -> Window {
    sized(Form::Desk, (1920, 1080), 1.0)
}

fn phone() -> Window {
    sized(PHONE, (1080, 2400), 2.625)
}

fn family_name(family: SettingsFamily) -> String {
    format!("settings:family:{}", family.ordinal())
}

fn topic_name(topic: SettingsTopic) -> String {
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    format!("settings:topic:{place}")
}

/// `topic` opened from the index beside the settings.
fn turn(window: &mut Window, topic: SettingsTopic) {
    window.click(&family_name(topic.family()));
    window.click(&topic_name(topic));
}

/// The settings on the page, down it.
fn rows(window: &Window) -> Vec<String> {
    let rows = window.hands.page.targets("settings:row:");
    rows.into_iter().map(|(name, _)| name["settings:row:".len()..].to_string()).collect()
}

/// The topics the index lists, a family over its own.
fn listed(window: &Window) -> Vec<String> {
    let presses = window.hands.page.presses();
    let names = presses.iter().filter_map(|(press, _)| {
        let at = |prefix: &str| press.name.strip_prefix(prefix)?.parse::<usize>().ok();
        let family = at("settings:family:").map(|at| SettingsFamily::ENTRIES[at].title().to_uppercase());
        family.or_else(|| at("settings:topic:").map(|at| SettingsTopic::ENTRIES[at].title().to_string()))
    });
    names.collect()
}

/// `name`'s choice pressed, and what became of the settings.
fn chosen(window: &mut Window, name: &str) -> NeuePreferences {
    window.click(name);
    window.hands.app.settings().clone()
}

/// The settings with `change`, as the app would hold them.
fn with(settings: &NeuePreferences, change: impl FnOnce(&mut NeuePreferences)) -> NeuePreferences {
    let mut next = settings.clone();
    change(&mut next);
    next
}

/// Nothing of it asks for another frame, and nothing moves by itself.
fn still(window: &Window) {
    let hands = &window.hands;
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock + 60_000), None, "something asks for a frame");
}

fn ctrl(window: &mut Window, key: &str) {
    window.hands.dispatch(Input::Key(key, true, false, false));
}

fn shift(window: &mut Window, key: &str) {
    window.hands.dispatch(Input::Key(key, false, true, false));
}

fn wheel(window: &mut Window, at: (f32, f32), notches: f32) {
    window.point(at);
    let wheel = Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    window.hands.dispatch(Input::Wheel(wheel));
}

fn rect(window: &Window, name: &str) -> [f32; 4] {
    window.hands.rect(name)
}

/// `list` scrolled until what is called `name` stands whole in it, as a wheel does it a notch at a time.
fn reach(window: &mut Window, name: &str, list: &str) {
    let over = |window: &Window| {
        let seen = rect(window, list);
        (f32::midpoint(seen[0], seen[2]), f32::midpoint(seen[1], seen[3]))
    };
    let at = over(window);
    wheel(window, at, -400.0);
    for _ in 0..400 {
        if within(window, name, list) {
            return;
        }
        wheel(window, at, 0.5);
    }
    panic!("{name} never comes into sight");
}

/// Whether what is called `name` stands whole inside the box `list`.
fn within(window: &Window, name: &str, list: &str) -> bool {
    let page = &window.hands.page;
    let (row, seen) = (page.whole(name).expect("it is there"), page.whole(list).expect("a list"));
    row[1] >= seen[1] && row[3] <= seen[3]
}

// ---- What it holds ----------------------------------------------------------------------------------------------------

#[test]
fn a_family_opens_over_its_topics_and_a_topic_beside_them() {
    let mut window = desk();
    let families: Vec<String> = SettingsFamily::ENTRIES.iter().map(|f| f.title().to_uppercase()).collect();
    let open = |family: SettingsFamily, topics: &[&str]| {
        let mut all = families.clone();
        for (at, topic) in topics.iter().enumerate() {
            all.insert(family.ordinal() + 1 + at, (*topic).to_string());
        }
        all
    };
    assert_eq!(listed(&window), open(SettingsFamily::Appearance, &["Display", "Card treatment", "Navigation"]));
    window.is_set(&[("l", "01"), ("lq", "02"), ("tm", "Appearance & input"), ("tm", "Display"), ("tq", "Navigation")]);
    window.is_set(&[("T", "Display"), ("l", "Appearance & input")]);
    // A family is only opened: what is on the right stays until one of its topics is chosen.
    window.click("settings:family:3");
    assert_eq!(
        listed(&window),
        open(SettingsFamily::Data, &["Device sync", "Backups & restore", "Offline cards & art"])
    );
    assert!(rows(&window).contains(&"Look".to_string()));
    window.is_set(&[
        ("tm", "Data & offline"),
        ("tq", "Appearance & input"),
        ("l", "04"),
        ("lq", "01"),
        ("tq", "Device sync"),
    ]);
    window.click(&topic_name(SettingsTopic::Backups));
    assert_eq!(rows(&window), ["Backups"]);
    window.is_set(&[("tm", "Backups & restore"), ("T", "Backups & restore"), ("tq", "Device sync")]);
    // Its numeral stands again beside its name.
    let fours = window.said().iter().filter(|said| *said == "04").count();
    assert_eq!(fours, 2, "the family's, in the index and over its topic");
    window.click("settings:family:3");
    assert!(listed(&window).contains(&"Device sync".to_string()), "a press on the open one leaves it open");
    still(&window);
}

#[test]
fn every_topic_holds_its_settings_in_kotlins_order() {
    let mut window = desk();
    let expect: [(SettingsTopic, &[&str]); 18] = [
        (SettingsTopic::Display, &["Look", "Contrast", "Interface scale", "Text size"]),
        (SettingsTopic::CardTreatment, &["Foil", "Card names", "Limit marks"]),
        (SettingsTopic::Navigation, &["Zen by itself", "Index"]),
        (SettingsTopic::Pool, &["Pool columns", "Search card text"]),
        (SettingsTopic::Pictures, &["Screenshot"]),
        (SettingsTopic::Connections, &["Assistant", "Connection", "Reasoning", "Chat settings"]),
        (SettingsTopic::Permissions, &["Changes", "Deleting", "Outside the app"]),
        (
            SettingsTopic::Teaching,
            &[
                "Who answers",
                "Takeover",
                "Name",
                "Seminars",
                "Seminar speech model",
                "Seminar language",
                "Keep a seminar's sound",
            ],
        ),
        (
            SettingsTopic::Memory,
            &[
                "What it knows",
                "Numbers from Ai's code",
                "The brain's insights",
                "The brain at the table",
                "Cooled items at the table",
                "Studies as swarms",
                "Heavy Swarm",
            ],
        ),
        (
            SettingsTopic::Runs,
            &[
                "Test scores",
                "Usage",
                "Ai World follows",
                "Typing",
                "Python in Ai World",
                "The harness lab",
                "Allow trials",
                "Its budget",
                "What is weak",
            ],
        ),
        (SettingsTopic::Sync, &["Sync"]),
        (SettingsTopic::Backups, &["Backups"]),
        (SettingsTopic::Offline, &["Card pool", "High-resolution art", "Ready for offline"]),
        (
            SettingsTopic::Lounge,
            &[
                "The Lounge",
                "Passcode",
                "Address",
                "Can friends reach it?",
                "Install cloudflared",
                "Cloudflare tunnel",
                "Local network",
                "Ai at the tables",
                "Port and name",
                // Rust's own (IMPROVEMENTS 120).
                "Guests",
            ],
        ),
        (SettingsTopic::Site, &["Your site", "Repository", "Token", "The guide that is up"]),
        (SettingsTopic::Updates, &["What Neue asks for by itself", "Version", "Setup", "Report an issue"]),
        (SettingsTopic::Diagnostics, &["Diagnostics", "Phone preview", "Data folder"]),
        // Rust's own (B1560).
        (SettingsTopic::Licences, &["Licences", "All licences"]),
    ];
    for (topic, settings) in expect {
        turn(&mut window, topic);
        assert_eq!(rows(&window), settings, "{}", topic.title());
        still(&window);
    }
}

/// Everybody's licences are one press away, and who the words of others come from is named (B1560).
#[test]
fn all_licences_are_opened_from_their_row() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Licences);
    // Every word of it: the studio's picture has not these, and leaves them out of what it judges.
    for words in [
        "Instrument Sans, Inter and JetBrains Mono, SIL Open Font License 1.1. Card images and data from YGOPRODeck. Rulings from \
         YGOrganization and Yugipedia. Banlists and guides to archetypes from Yugipedia, CC BY-SA 4.0. Neue Master Tool is not \
         affiliated with Konami.",
        "All licences",
        "Who wrote everything Neue is built with, and each licence in full.",
        "Open",
    ] {
        assert!(window.says(words), "{words}: {:?}", window.said());
    }
    window.click("settings:notices");
    assert_eq!(window.hands.app.asked, [Ask::Notices]);
}

/// What can be pressed on the right, by its name.
fn pressable(window: &Window) -> Vec<String> {
    let mine = |name: &str| {
        name.starts_with("settings:")
            && !["settings:family:", "settings:topic:", "settings:find"].iter().any(|own| name.starts_with(own))
    };
    let presses = window.hands.page.presses();
    presses.iter().filter(|(press, _)| mine(&press.name) && !press.off).map(|(press, _)| press.name.clone()).collect()
}

#[test]
fn no_setting_says_that_its_part_is_not_here() {
    let mut window = desk();
    let absent = edition::THIS.says("Not in this version yet.", "The app you have now has it.");
    let said = |window: &Window| window.said().iter().filter(|said| **said == absent).count();
    // The door to Claude is the app's own window's alone.
    turn(&mut window, SettingsTopic::Operator);
    assert_eq!((said(&window), pressable(&window)), (0, Vec::new()));
    assert!(window.mentions("Only the app's own window opens a door to Claude"));
    for topic in SettingsTopic::ENTRIES {
        turn(&mut window, topic);
        assert_eq!(said(&window), 0, "{}", topic.title());
    }
    // A long page, whole.
    let mut tall = sized(Form::Desk, (1920, 3000), 1.0);
    turn(&mut tall, SettingsTopic::Lounge);
    assert_eq!(said(&tall), 0, "Lounge hosting");
}

#[test]
fn who_answers_is_chosen_there_and_her_own_settings_come_with_her() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Teaching);
    let ai = |window: &Window| window.hands.app.settings().ai.clone();
    let hers = ["Cat mode", "Petting sounds"];
    assert!(window.says("Takeover") && window.says("Play it") && !hers.iter().any(|row| window.says(row)));
    window.is_set(&[("tm", "Ai"), ("tq", "Chessy")]);
    window.click("settings:ai:persona:1");
    assert!(ai(&window).persona == "chessy" && hers.iter().all(|row| window.says(row)));
    window.click("settings:ai:cat:on");
    window.click("settings:ai:pets:off");
    window.click("settings:ai:horn:off");
    let now = ai(&window);
    assert_eq!((now.cat_mode, now.pet_sound, now.takeover_sound), (true, false, false));
    window.click("settings:ai:persona:0");
    assert_eq!(ai(&window).persona, "ai");
    window.click("settings:ai:takeover");
    assert!(window.hands.app.held::<Takeovers>().is_some_and(Takeovers::is_on));
}

#[test]
fn with_ai_off_nothing_of_it_is_left_but_the_way_to_turn_it_on_and_what_stands_without_it() {
    let mut window = desk();
    window.hands.app.update_settings(|s| s.ai.enabled = false);
    window.settled();
    window.click(&family_name(SettingsFamily::Assistant));
    let assistant: Vec<String> = listed(&window).into_iter().skip(3).take(3).collect();
    assert_eq!(assistant, ["Connections", "Runs & usage", "DATA & OFFLINE"]);
    window.click(&topic_name(SettingsTopic::Connections));
    assert_eq!(rows(&window), ["Assistant"]);
    window.click(&topic_name(SettingsTopic::Runs));
    assert_eq!(rows(&window), ["The harness lab", "Allow trials", "Its budget"]);
    // Nor does a search find what is not there.
    ctrl(&mut window, "f");
    for (words, found) in [("usage", 1), ("test scores", 0), ("typing", 0), ("heavy swarm", 0), ("harness lab", 2)] {
        window.hands.dispatch(Input::Query(words));
        let results = (0..20).filter(|at| window.has(&format!("settings:result:{at}"))).count();
        assert_eq!(results, found, "{words}");
    }
    assert!(!window.says("Usage"));
}

#[test]
fn what_a_setting_takes_brings_its_own_with_it() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Memory);
    window.hands.app.update_settings(|s| s.ai.heavy_swarm = true);
    window.settled();
    let swarm = [
        "Heavy Swarm",
        "Study a line",
        "Campaigns",
        "Keep the computer awake",
        "Start when you log in",
        "The advisor's journal",
    ];
    assert_eq!(rows(&window)[6..], swarm);
    turn(&mut window, SettingsTopic::Teaching);
    assert!(!rows(&window).contains(&"Cat mode".to_string()));
    window.hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    window.settled();
    assert_eq!(rows(&window)[..5], ["Who answers", "Cat mode", "Takeover", "Petting sounds", "Name"]);
    turn(&mut window, SettingsTopic::Sync);
    for (service, shown) in [
        ("folder", vec!["Sync", "Folder", "This device", "Status"]),
        ("webdav", vec!["Sync", "WebDAV", "This device", "Status"]),
        ("off", vec!["Sync"]),
    ] {
        window.hands.app.update_settings(|s| s.sync.service = service.into());
        window.settled();
        assert_eq!(rows(&window), shown, "{service}");
    }
    turn(&mut window, SettingsTopic::Runs);
    window.hands.app.update_settings(|s| s.world.python = true);
    window.settled();
    assert!(rows(&window).contains(&"Python to run".to_string()));
    // A connection to answer through.
    assert!(!rows(&window).contains(&"Sleep".to_string()));
    let connection = neue_core::kotlinx::constant(r#"{"id":"c1","provider":"anthropic","model":"made-up"}"#);
    window.hands.app.update_settings(|s| s.ai.connections.push(connection));
    window.settled();
    assert!(rows(&window).contains(&"Sleep".to_string()));
    turn(&mut window, SettingsTopic::Connections);
    assert_eq!(rows(&window), ["Assistant", "Connection", "Thinking", "Reasoning", "Chat settings"]);
    turn(&mut window, SettingsTopic::Permissions);
    assert_eq!(rows(&window).first().map(String::as_str), Some("Limit on Anthropic"));
}

// ---- Ai World ---------------------------------------------------------------------------------------------------------

/// A made-up Python that says it is `version`.
#[cfg(unix)]
fn a_python(folder: &std::path::Path, version: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let at = folder.join("python-of-its-own");
    std::fs::write(&at, format!("#!/bin/sh\necho {version}\n")).expect("written");
    std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).expect("its own");
    at.to_string_lossy().into_owned()
}

/// Settled until `words` are on the page: what looks for a Python is another program.
#[cfg(unix)]
fn says_in_time(window: &mut Window, words: &str) {
    let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !window.mentions(words) {
        assert!(std::time::Instant::now() < until, "{words:?} was never said: {:?}", window.said());
        std::thread::sleep(std::time::Duration::from_millis(10));
        window.hands.dispatch(Input::Tick);
        window.settled();
    }
}

#[test]
fn ai_world_follows_types_and_runs_python_as_it_is_set_here() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Runs);
    let world = |window: &Window| window.hands.app.settings().world.clone();
    let key = if cfg!(target_os = "macos") { "\u{2318}8" } else { "Ctrl 8" };
    let follows = "the page comes forward so nothing it does is out of sight.";
    assert!(window.says(&format!("When Ai starts working in Ai World ({key}), {follows}")));
    assert!(world(&window).follow);
    window.click("settings:world:follow:off");
    assert!(!world(&window).follow);
    window.click("settings:world:follow:on");
    assert!(world(&window).follow);
    assert!(window.says("How fast Ai's code types into the World's editor as you watch."));
    for (at, word, speed) in [(0, "Instant", 0), (1, "Fast", 1_500), (3, "Slow", 200), (2, "Steady", 600)] {
        assert!(window.says(word), "{word}");
        window.click(&format!("settings:world:typing:{at}"));
        assert_eq!(world(&window).typing, speed, "{word}");
    }
    // Which Python is asked for only where it may run.
    assert!(!world(&window).python && !window.has("settings:world:path"));
    window.click("settings:world:python:on");
    assert!(world(&window).python && window.has("settings:world:path"));
    window.click("settings:world:python:off");
    assert!(!world(&window).python && !window.has("settings:world:path"));
}

#[cfg(unix)]
#[test]
fn the_python_that_runs_is_looked_for_and_said() {
    let folder = tempfile::tempdir().expect("a folder");
    let own = a_python(folder.path(), "Python 3.99.7");
    let mut window = desk();
    window.hands.app.update_settings(|s| (s.world.python, s.world.python_path) = (true, "/nowhere/python3".into()));
    turn(&mut window, SettingsTopic::Runs);
    says_in_time(&mut window, "to run on this computer. No Python 3 found");
    // The path is kept at Enter, without the blanks round it, and looked at then.
    window.click("settings:world:path");
    window.hands.dispatch(Input::Query(&format!("  {own} ")));
    assert_eq!(window.hands.app.settings().world.python_path, "/nowhere/python3");
    window.key("enter");
    assert_eq!(window.hands.app.settings().world.python_path, own);
    says_in_time(&mut window, "to run on this computer. Python 3.99.7");
    // One put in its place is found the next time the page is opened.
    a_python(folder.path(), "Python 3.99.8");
    turn(&mut window, SettingsTopic::Memory);
    turn(&mut window, SettingsTopic::Runs);
    says_in_time(&mut window, "to run on this computer. Python 3.99.8");
    // No more than Kotlin's field takes.
    window.click("settings:world:path");
    window.hands.dispatch(Input::Query(&"p".repeat(401)));
    window.key("enter");
    assert_eq!(window.hands.app.settings().world.python_path.len(), 400);
}

/// Every file that names a Python of the settings' or of its own, how often, and how often it names the World's settings whole. Written alone in
/// `pages/settings/world.rs`, by its row, and in `start.rs`, by the setup's.
const PYTHON_NAMED: &[(&str, usize, usize)] = &[
    ("neue-core/src/stored/generated.rs", 0, 4),
    ("neue-lanes/src/world_study.rs", 1, 0),
    ("neue-pages/src/ai/hands.rs", 1, 0),
    ("neue-pages/src/pages/settings/rows.rs", 1, 0),
    ("neue-pages/src/pages/settings/world.rs", 9, 0),
    ("neue-pages/src/start.rs", 2, 0),
    ("neue-pages/src/tools/world.rs", 1, 0),
    ("neue-pages/src/world/mod.rs", 1, 0),
    ("neue-pages/src/world/runs.rs", 6, 0),
];

/// The Mapper's trainer has a Python of its own, which it names as often as it likes. A world's it only reads the path of, where it has none.
const TRAINERS: [&str; 5] = [
    "neue-pages/src/mapper/training.rs",
    "neue-pages/src/pages/mapper/training.rs",
    "neue-pages/src/tools/training.rs",
    "neue-prior/src/desk.rs",
    "neue-prior/src/process.rs",
];

/// Python runs as the person: only their press on its row here or in the setup allows it, and only this row says which.
#[test]
fn nothing_but_a_persons_press_allows_python() {
    fn sources(folder: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(folder).expect("a folder") {
            let path = entry.expect("a file").path();
            if path.is_dir() { sources(&path, out) } else { out.push(path) }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates");
    let (mut files, mut found, mut trainers) = (Vec::new(), Vec::new(), 0);
    for name in std::fs::read_dir(&crates).expect("the crates") {
        let src = name.expect("a crate").path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    // Whatever reads or writes the field of any settings called so, however it comes by it, and whatever makes the settings of a world.
    for file in files.iter().filter(|file| file.extension().is_some_and(|e| e == "rs") && !file.ends_with("tests.rs")) {
        let text = std::fs::read_to_string(file).expect("a source");
        let code: Vec<&str> = text.lines().filter(|l| !neue_core::kotlin::trim_start(l).starts_with("//")).collect();
        let code = code.join("\n");
        let field = |rest: &str| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '(');
        let ends = code.match_indices(".python").map(|(at, name)| at + name.len());
        let count = ends.filter(|end| field(code[*end..].trim_start_matches("_path"))).count();
        let made = code.matches("WorldPrefs").count();
        let name = file.strip_prefix(&crates).expect("under it").to_string_lossy().replace('\\', "/");
        if TRAINERS.contains(&name.as_str()) {
            trainers += 1;
            let other = neue_core::kotlin::lowercase(&code.replace("&app.settings().world.python_path", ""));
            assert!(!other.contains("world"), "{name} has nothing to do with a world but to read where its Python is");
        } else if count + made > 0 {
            found.push((name, count, made));
        }
    }
    found.sort();
    let found: Vec<(&str, usize, usize)> =
        found.iter().map(|(file, count, made)| (file.as_str(), *count, *made)).collect();
    assert_eq!(trainers, TRAINERS.len(), "each of the trainer's files is where it is said to be");
    assert_eq!(found, PYTHON_NAMED, "whoever names it anew says here what for: only a person's press writes it");
}

// ---- What is chosen ---------------------------------------------------------------------------------------------------

#[test]
fn a_look_is_worn_the_moment_it_is_chosen() {
    let mut window = desk();
    let was = window.hands.app.settings().clone();
    window.is_set(&[("tm", "Light"), ("tq", "Dark"), ("tq", "Material")]);
    let dark = with(&was, |s| (s.theme, s.look) = (NeueTheme::Ink, None));
    assert_eq!(chosen(&mut window, "settings:look:1"), dark);
    window.is_set(&[("tm", "Dark"), ("tq", "Light")]);
    assert!(!rows(&window).contains(&"Motion".to_string()));
    let material = with(&was, |s| (s.theme, s.look) = (NeueTheme::Ink, Some("material".into())));
    assert_eq!(chosen(&mut window, "settings:look:2"), material);
    assert_eq!(rows(&window)[..2], ["Look", "Motion"], "its ground's motion is a setting of its own");
    window.hands.app.take_unsaved();
    assert_eq!(chosen(&mut window, "settings:look:2"), material);
    assert!(!window.hands.app.unsaved(), "a press on the one in force changes nothing");
    assert_eq!(chosen(&mut window, "settings:look:0"), with(&was, |s| (s.theme, s.look) = (NeueTheme::Paper, None)));
    assert!(window.hands.app.unsaved(), "it is kept");
}

#[test]
fn every_choice_of_words_changes_its_own_setting_alone() {
    type Change = fn(&mut NeuePreferences);
    let mut window = desk();
    let choices: [(SettingsTopic, &str, Change, &str, &str); 17] = [
        (SettingsTopic::Display, "settings:contrast:1", |s| s.contrast = "high".into(), "High", "Standard"),
        (SettingsTopic::Display, "settings:contrast:0", |s| s.contrast = "standard".into(), "Standard", "High"),
        (SettingsTopic::CardTreatment, "settings:foil:0", |s| s.foil = "holo".into(), "Holographic", "Classic"),
        (SettingsTopic::CardTreatment, "settings:foil:2", |s| s.foil = "off".into(), "Off", "Holographic"),
        (SettingsTopic::CardTreatment, "settings:foil:1", |s| s.foil = "classic".into(), "Classic", "Holographic"),
        (
            SettingsTopic::CardTreatment,
            "settings:names:1",
            |s| s.foil_names = "outline".into(),
            "Foil, outlined",
            "Foil",
        ),
        (SettingsTopic::CardTreatment, "settings:names:2", |s| s.foil_names = "printed".into(), "Printed", "Foil"),
        (SettingsTopic::CardTreatment, "settings:names:0", |s| s.foil_names = "foil".into(), "Foil", "Printed"),
        (SettingsTopic::Navigation, "settings:pinned:1", |s| s.rail_pinned = true, "Pinned", "Auto-hide"),
        (SettingsTopic::Navigation, "settings:pinned:0", |s| s.rail_pinned = false, "Auto-hide", "Pinned"),
        (SettingsTopic::Navigation, "settings:zen:on", |s| s.auto_zen = true, "On", "Off"),
        (SettingsTopic::Navigation, "settings:zen:off", |s| s.auto_zen = false, "Off", "On"),
        (SettingsTopic::Pictures, "settings:shot:1", |s| s.shot_style = "list".into(), "List", "Picture"),
        (SettingsTopic::Pictures, "settings:shot:0", |s| s.shot_style = "picture".into(), "Picture", "List"),
        (SettingsTopic::CardTreatment, "settings:marks:on", |s| s.limit_marks = true, "On", "Off"),
        // The words are set at the size chosen, so these are the last.
        (SettingsTopic::Display, "settings:text:2", |s| s.text_scale = Some(1.3), "130%", "115%"),
        (SettingsTopic::Display, "settings:text:1", |s| s.text_scale = Some(1.15), "115%", "130%"),
    ];
    for (topic, name, change, on, off) in choices {
        turn(&mut window, topic);
        let expected = with(window.hands.app.settings(), change);
        assert_eq!(chosen(&mut window, name), expected, "{name}");
        if !name.contains("text") {
            window.is_set(&[("tm", on), ("tq", off)]);
        }
        assert!(window.hands.app.take_unsaved(), "{name} is kept");
        assert_eq!(chosen(&mut window, name), expected);
        assert!(!window.hands.app.unsaved(), "{name} again changes nothing");
        still(&window);
    }
}

#[test]
fn a_switch_is_its_two_words_on_a_desk_and_its_whole_row_under_a_finger() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Pool);
    assert!(
        window.hands.app.builder.prefs.search_effects && !window.has("settings:effects:"),
        "a row is no press of a pointer's"
    );
    let caption = |window: &Window, name: &str| {
        let presses = window.hands.page.presses();
        presses.iter().find(|(press, _)| press.name == name).and_then(|(press, _)| press.caption.clone())
    };
    assert_eq!(
        (caption(&window, "settings:effects:on"), caption(&window, "settings:effects:off").as_deref()),
        (None, Some("Turn off"))
    );
    window.click("settings:effects:off");
    assert!(!window.hands.app.builder.prefs.search_effects);
    assert_eq!(
        (caption(&window, "settings:effects:on").as_deref(), caption(&window, "settings:effects:off")),
        (Some("Turn on"), None)
    );
    window.click("settings:effects:off");
    assert!(!window.hands.app.builder.prefs.search_effects);
    window.click("settings:effects:on");
    assert!(window.hands.app.builder.prefs.search_effects);
    // A finger's: anywhere on the row turns it over, and each word still says which.
    let mut window = phone();
    window.tap("settings:topics");
    window.tap("settings:topic:1");
    let row = rect(&window, "settings:row:Limit marks");
    assert!(!window.hands.app.settings().limit_marks);
    window.hands.tap((row[0] + 30.0, row[1] + 60.0));
    assert!(window.hands.app.settings().limit_marks);
    window.hands.clock += 1_000;
    window.hands.tap((row[0] + 30.0, row[1] + 60.0));
    assert!(!window.hands.app.settings().limit_marks);
    window.tap("settings:marks:off");
    assert!(!window.hands.app.settings().limit_marks, "off already");
    window.tap("settings:marks:on");
    assert!(window.hands.app.settings().limit_marks);
    window.tap("settings:marks:off");
    assert!(window.hands.app.settings().foil_tilt);
    window.tap("settings:tilt:off");
    assert!(!window.hands.app.settings().foil_tilt && !window.hands.app.settings().limit_marks);
}

#[test]
fn a_size_and_the_pools_columns_are_chosen_from_their_menus() {
    let mut window = desk();
    let was = window.hands.app.settings().clone();
    window.click("settings:scale");
    let sizes = ["88%", "100%", "112%", "125%", "150%", "175%", "200%"];
    assert_eq!((window.menu(), window.chosen()), (sizes.map(String::from).to_vec(), vec!["100%".to_string()]));
    let (value, menu) = (rect_of(&window, "settings:scale"), window.hands.app.menu.as_ref().expect("a menu").at);
    assert_eq!(menu, (value[0] - 16.0, value[3]), "it opens under its value, its words under the value's");
    window.click("menu:scale:125");
    assert_eq!(*window.hands.app.settings(), with(&was, |s| s.scale = 1.25));
    assert!(window.says("125%\u{2026}") && window.hands.app.menu.is_none());
    window.click("settings:scale");
    assert_eq!(window.chosen(), ["125%"]);
    window.key("escape");
    assert!(window.hands.app.menu.is_none());
    assert_eq!(window.hands.shell.page(), PageId::Settings);
    turn(&mut window, SettingsTopic::Pool);
    assert!(window.says("Auto\u{2026}"));
    window.click("settings:columns");
    assert_eq!(
        (window.menu(), window.chosen()),
        (["Auto", "3", "4", "5", "6", "8"].map(String::from).to_vec(), vec!["Auto".to_string()])
    );
    window.click("menu:columns:5");
    assert_eq!(window.hands.app.settings().pool_columns, 5);
    assert_eq!(window.hands.app.builder.prefs.pool_columns, 5, "and the pool is drawn so at once");
    window.click("settings:columns");
    assert_eq!(window.chosen(), ["5"]);
    window.click("menu:columns:0");
    assert_eq!(window.hands.app.settings().pool_columns, 0);
}

/// Where what is pressed called `name` is drawn.
fn rect_of(window: &Window, name: &str) -> [f32; 4] {
    window.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name}"))
}

#[test]
fn a_phone_turns_its_screen_from_here_and_its_text_stands_at_its_own_size() {
    let mut window = phone();
    assert_eq!(rows(&window), ["Look", "Screen", "Contrast", "Interface scale", "Text size"]);
    assert!(window.mentions("For larger text alone, use Text size."));
    window.is_set(&[("tm", "Portrait"), ("tq", "Landscape"), ("tq", "Auto")]);
    for (place, key) in [(1, "landscape"), (2, "auto"), (0, "portrait")] {
        window.tap(&format!("settings:screen:{place}"));
        assert_eq!(window.hands.app.settings().orientation.as_deref(), Some(key));
    }
    assert_eq!(window.hands.app.settings().text_scale, None, "and the text's size is still the phone's own");
    reach(&mut window, "settings:row:Text size", DETAIL);
    window.is_set(&[("tm", "100%"), ("tq", "115%")]);
    window.tap("settings:text:0");
    assert_eq!(window.hands.app.settings().text_scale, None, "the one it stands at is chosen already");
    window.tap("settings:text:2");
    assert_eq!(window.hands.app.settings().text_scale, Some(1.3));
}

// ---- What is asked of the rest of the app ------------------------------------------------------------------------------

/// How far `progress` is, as its bar says it.
fn percent(progress: PoolProgress) -> String {
    format!("{}%", (progress.fraction() * 100.0) as i32)
}

#[test]
fn the_pool_is_asked_after_and_fetched_and_says_how_far_it_is() {
    let mut window = desk();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&asked);
    offline::worked_by(&mut window.hands.app, Arc::new(move |job| heard.lock().expect("heard").push(job)));
    window.hands.app.zone = |_| 0;
    turn(&mut window, SettingsTopic::Offline);
    window.click("settings:pool:check");
    assert_eq!(*asked.lock().expect("heard"), [Job::Check]);
    assert!(window.says("Checking") && !window.says("Check for updates"));
    assert_eq!(window.why_not("settings:pool:check").as_deref(), Some("Asking YGOPRODeck"));
    window.click("settings:pool:check");
    assert_eq!(asked.lock().expect("heard").len(), 1, "once while it is under way");
    window.is_set(&[("tq", "Not yet")]);
    let behind =
        PoolCheck::Behind { local: Some("1.0".into()), remote: "1.1".into(), cards: 60, checked_at: 1_797_893_759_000 };
    offline::checked(&mut window.hands.app, behind);
    window.settled();
    assert!(window.says("Check for updates"));
    window.click("settings:pool:update");
    assert_eq!(*asked.lock().expect("heard"), [Job::Check, Job::Update]);
    let asking = percent(PoolProgress::Asking);
    assert!(window.says("Downloading") && window.says(&asking), "{asking}: {:?}", window.said());
    assert!(!window.has("settings:pool:check") && !window.has("settings:pool:update"));
    let half = PoolProgress::Downloading { bytes: 30, expected: 60 };
    let said = percent(half);
    window.hands.app.pool.progress = Some(half);
    window.settled();
    assert!(said != asking && window.says(&said), "{said}: {:?}", window.said());
    window.hands.app.syncing = false;
    window.settled();
    assert!(window.has("settings:pool:update"));
    still(&window);
    let current = PoolCheck::Current { version: Some("1.1".into()), cards: 60, checked_at: 1_797_893_759_000 };
    offline::checked(&mut window.hands.app, current);
    window.settled();
    window.is_set(&[("tq", "Not ready for offline yet: download the art."), ("tq", "Not yet")]);
}

#[test]
fn an_issue_the_data_folder_and_the_setup_are_opened_from_here() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Updates);
    window.click("settings:report");
    let asked = window.asked();
    let [Ask::Browse(url)] = &asked[..] else { panic!("{asked:?}") };
    assert!(url.contains("/issues/new?") && url.contains("0.4.0"), "{url}");
    // What the app asks for by itself is said here, with the page that says all of it.
    assert!(window.mentions("Card dates and banlists, from Yugipedia"));
    window.click("settings:privacy");
    assert!(matches!(&window.asked()[..], [Ask::Browse(url)] if url.ends_with("/privacy.html")));
    window.click("settings:setup");
    assert!(start::open(&window.hands.app));
    window.key("escape");
    assert!(!start::open(&window.hands.app));
    assert_eq!(window.hands.shell.page(), PageId::Settings, "back where it was asked for");
    // A window with no way to ask says so.
    window.click("settings:updates:check");
    assert!(window.mentions("no releases to ask after"));
    turn(&mut window, SettingsTopic::Diagnostics);
    let folder = window.hands.app.folder.as_ref().expect("a folder").describe();
    assert!(window.says(&folder), "it says where it is");
    window.click("settings:data");
    assert_eq!(window.asked(), [Ask::DataFolder]);
}

#[test]
fn the_phone_s_preview_is_opened_and_closed_by_its_one_row() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Diagnostics);
    assert!(window.hands.app.preview.is_none() && !window.has("settings:phone-turned"));
    window.click("settings:phone");
    assert!(window.hands.app.preview.is_some() && window.has("settings:phone-turned"));
    window.click("settings:phone");
    assert!(window.hands.app.preview.is_none() && !window.has("settings:phone-turned"));
}

#[test]
fn a_backup_is_begun_exported_and_restored_from_the_same_row() {
    let mut window = desk();
    backups::at_once(&mut window.hands.app, || 1_797_893_759_000);
    turn(&mut window, SettingsTopic::Backups);
    assert!(window.mentions("None yet. One is made by itself"));
    window.click("settings:backup");
    assert!(window.mentions("Last: ") && window.mentions("by hand."), "{:?}", window.said());
    window.click("settings:backup:export");
    assert!(matches!(&window.asked()[..], [Ask::KeepDocument { name, .. }] if name.ends_with(".nmtbackup")));
    window.click("settings:backup:restore");
    assert!(window.says("Restore a backup"));
    // Who syncs is told that the other devices get it too, and nobody else (B184).
    assert!(window.mentions("backed up first.") && !window.mentions("your other devices"));
    window.hands.app.update_settings(|s| s.sync.service = "folder".into());
    window.settled();
    assert!(window.mentions("your other devices get what is put back too"), "{:?}", window.said());
}

/// The file is gathered away from the window, holds the page of what it is and the app's own files, and nothing of the
/// person's: a conversation, a key, a deck's name and this computer's folders are planted beside them, and looked for.
#[test]
fn the_diagnostics_file_is_gathered_said_and_handed_over() {
    let mut window = desk();
    let folder = window.hands.app.folder.clone().expect("a folder");
    let put = |place: &str, text: &str| {
        folder.create_dir(place.rsplit_once('/').expect("a folder").0).expect("made");
        folder.write(place, text.as_bytes()).expect("written");
    };
    put("logs/neue.log", &format!("started\nthe art library \u{b7} {}/art/1.jpg: no space\n", folder.describe()));
    let tool = |name: &str, ms: u32| format!(r#"{{"name":"{name}","ms":{ms}}}"#);
    let tools = [tool("quick", 1_000), tool("slow", 4_000), tool("slower", 5_000), tool("middling", 2_000)].join(",");
    let runs = [
        format!(r#"{{"id":"r1","served":"model-b","tools":[{tools}]}}"#),
        r#"{"id":"r2","failure":"x"}"#.to_string(),
        r#"{"id":"r3"}"#.to_string(),
    ];
    put("ai/traces/2026-12-21.jsonl", &runs.join("\n"));
    put("ai/sessions/s1.json", "planted-words");
    put("secrets/key", "planted-key");
    window.keep("d9", "planted-deck", &[0], None);
    // A clock on the wall that always says 22:55 on the 21st.
    window.hands.app.zone = |now| 1_797_893_759_000 - now;
    window.hands.app.memory = Some(std::sync::Arc::new(|| "process resident 9 MB".to_string()));
    window.hands.app.update_settings(|settings| {
        let one = |id: &str, model: &str| {
            format!(r#"{{"id":"{id}","provider":"openai","label":"planted-label","model":"{model}"}}"#)
        };
        let list = format!("[{},{}]", one("a", "model-a"), one("b", ""));
        settings.ai.connections =
            neue_core::kotlinx::decode(&list, &neue_core::kotlinx::Config::DEFAULT).expect("connections");
        settings.ai.active = Some("b".to_string());
    });
    turn(&mut window, SettingsTopic::Diagnostics);
    assert!(window.says("Save the file"));
    window.click("settings:diagnostics");
    assert!(diagnostics::working(&window.hands.app).is_some());
    window.settled();
    assert!(window.says("Gathering"), "{:?}", window.said());
    // Asked for again meanwhile it is still the one.
    window.click("settings:diagnostics");
    let until = std::time::Instant::now() + std::time::Duration::from_mins(1);
    while diagnostics::working(&window.hands.app).is_some() {
        assert!(std::time::Instant::now() < until, "it never came");
        std::thread::sleep(std::time::Duration::from_millis(2));
        let asked = window.hands.app.asked.len();
        let came = diagnostics::follow(&mut window.hands.app);
        let over = diagnostics::working(&window.hands.app).is_none();
        assert_eq!(came, over || window.hands.app.asked.len() > asked, "the window is drawn again for what came");
    }
    assert!(!diagnostics::follow(&mut window.hands.app), "nothing more comes of it");
    let asked = window.asked();
    let [Ask::KeepDocument { name, bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!(name, "neue-diagnostics-2026-12-21-2255.zip");
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let mut texts = Vec::new();
    for at in 0..zip.len() {
        let mut one = zip.by_index(at).expect("an entry");
        let mut text = String::new();
        std::io::Read::read_to_string(&mut one, &mut text).expect("words");
        texts.push((one.name().expect("a name").into_owned(), text));
    }
    let names: Vec<&str> = texts.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["about.txt", "logs/neue.log", "traces/2026-12-21.jsonl"]);
    let about: Vec<&str> = texts[0].1.lines().collect();
    assert!(about[0].starts_with("Neue (Rust preview) 0.4.0"), "{about:?}");
    assert_eq!(about[1], "Memory: process resident 9 MB");
    assert_eq!(about[2], "Written: 2026-12-21 22:55");
    assert_eq!(about[3], "Ai: openai \u{b7} its default model");
    assert_eq!(about[4], "Connection 1: openai \u{b7} model-a");
    assert_eq!(about[5], "Connection 2: openai \u{b7} its default model (in use)");
    assert_eq!(about[6], "Models that answered, two weeks: model-b");
    assert!(about[7].starts_with("Ai's runs, two weeks: "), "{about:?}");
    let slowest: Vec<&str> = about[8].split(" \u{b7} ").collect();
    assert!(slowest.len() == 3 && slowest[0].starts_with("Slowest tools: slower 1"), "{about:?}");
    assert_eq!(about[9], "Ai's runs that failed: 1");
    assert!(texts[1].1.contains("the art library \u{b7} <data>/art/1.jpg"), "{texts:?}");
    let all: String = texts.iter().map(|(_, text)| text.as_str()).collect();
    assert!(!all.contains("planted") && !all.contains(&folder.describe()), "{all}");
}

/// A made-up scene keeps nothing, and says so rather than doing nothing.
#[test]
fn a_window_with_no_folder_has_nothing_to_send() {
    let mut window = desk();
    window.hands.app.folder = None;
    diagnostics::save(&mut window.hands.app);
    assert!(diagnostics::working(&window.hands.app).is_none());
    let said = window.hands.app.notes.said().map(neue_pages::shell::Note::words);
    assert_eq!(said, Some("This window keeps nothing, so there is nothing to send"));
}

// ---- The search -------------------------------------------------------------------------------------------------------

#[test]
fn a_setting_is_found_by_its_name_or_its_task_and_opened_where_it_stands() {
    let mut window = desk();
    window.click("settings:find");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some(""));
    window.typed("restore");
    assert!(window.says("Search results") && window.says("Clear"));
    let found = catalog::search("restore", |_| true);
    let count =
        if found.len() == 1 { "1 matching setting".to_string() } else { format!("{} matching settings", found.len()) };
    assert!(window.says(&count), "{:?}", window.said());
    assert_eq!(found[0].label, "Restore");
    assert!(window.says("Data & offline \u{b7} Backups & restore"));
    window.is_set(&[
        ("T", "Search results"),
        ("l", &count),
        ("t", "Restore"),
        ("lq", "Data & offline \u{b7} Backups & restore"),
    ]);
    assert!(
        !window.set().contains(&"tm Display".to_string()),
        "no topic is the one open while something is searched for"
    );
    let presses = window.hands.page.presses();
    let caption = presses.iter().find(|(p, _)| p.name == "settings:result:0").expect("a result").0.caption.clone();
    assert_eq!(caption.as_deref(), Some("Open Restore"));
    window.click("settings:result:0");
    assert_eq!(rows(&window), ["Backups"]);
    assert!(window.says("Back to results") && !window.says("Search results"));
    assert_eq!(window.hands.shell.field(&window.hands.app), None, "the keys are the page's again");
    assert!(listed(&window).contains(&"Backups & restore".to_string()), "its family is the one open");
    let presses = window.hands.page.presses();
    let back = presses.iter().find(|(p, _)| p.name == "settings:back").expect("the way back").0.caption.clone();
    assert_eq!(back.as_deref(), Some("Return to results for restore"));
    // Back to the results, on the one it was opened from.
    window.click("settings:back");
    assert!(window.says("Search results") && window.says(&count));
    window.key("enter");
    assert_eq!(rows(&window), ["Backups"], "the keys were on it");
    // The search, while something found is open, begins anew.
    window.click("settings:find");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some(""));
    window.typed("foil");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some("foil"));
    window.click("settings:clear");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some(""), "and the keys stay in the search");
    assert!(!window.says("Search results") && !window.has("settings:back"));
    assert_eq!(rows(&window), ["Backups"], "the topic it was on");
}

#[test]
fn the_search_and_what_it_finds_are_walked_by_the_keys() {
    let mut window = desk();
    for (key, with_ctrl) in [("f", true), ("slash", false)] {
        window.hands.dispatch(Input::Key(key, with_ctrl, false, false));
        assert_eq!(window.hands.shell.field(&window.hands.app), Some(""), "{key}");
        window.key("escape");
        assert_eq!(window.hands.shell.field(&window.hands.app), None, "Esc lets go of it, as of every field");
        window.hands.dispatch(Input::Key(key, with_ctrl, false, false));
        window.click_at((1500.0, 1000.0), Button::Primary);
        assert_eq!(window.hands.shell.field(&window.hands.app), None, "a press on the page lets go of it");
    }
    ctrl(&mut window, "f");
    window.typed("data/");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some("data/"), "a stroke typed in it is a stroke");
    window.hands.dispatch(Input::Query("foil"));
    let found = catalog::search("foil", |_| true);
    assert!(found.len() >= 2, "{found:?}");
    let marked = |window: &Window| {
        // The mark round a result: what is drawn more than its words.
        let at = |place: usize| rect(window, &format!("settings:result:{place}"));
        (0..2).map(|place| window.dark(at(place).map(|v| v as i32))).collect::<Vec<_>>()
    };
    let plain = marked(&window);
    window.key("down");
    assert_eq!(window.hands.shell.field(&window.hands.app), None, "the keys go to what was found");
    let first = marked(&window);
    assert!(first[0] > plain[0] && first[1] == plain[1]);
    ctrl(&mut window, "tab");
    window.alt("tab");
    assert_eq!(marked(&window), first, "Tab alone goes on");
    window.key("tab");
    let second = marked(&window);
    assert!(second[0] == plain[0] && second[1] > plain[1]);
    shift(&mut window, "tab");
    assert_eq!(marked(&window), first);
    shift(&mut window, "tab");
    assert_eq!(marked(&window), first, "nothing stands before the first");
    for _ in 0..found.len() + 2 {
        window.key("tab");
    }
    window.key("enter");
    let last = found.last().expect("one");
    assert_eq!(rows(&window), rows_of(last.topic), "nothing stands after the last: {last:?}");
    // Esc puts away what was opened, then the search, then nothing.
    window.key("escape");
    assert!(window.says("Search results"));
    window.key("escape");
    assert!(!window.says("Search results") && window.hands.shell.field(&window.hands.app).is_none());
    window.key("escape");
    assert_eq!(window.hands.shell.page(), PageId::Settings);
    // Enter in the search opens the first; Down and Enter with nothing found do nothing.
    ctrl(&mut window, "f");
    window.typed("limit marks");
    window.key("enter");
    assert_eq!(rows(&window), ["Foil", "Card names", "Limit marks"]);
    ctrl(&mut window, "f");
    window.hands.dispatch(Input::Query("nothing at all like it"));
    assert!(window.says("No settings match \u{201c}nothing at all like it\u{201d}."));
    assert!(window.says("Try a setting name or a task such as \u{201c}restore\u{201d}."));
    window.key("down");
    window.key("enter");
    assert!(window.says("No settings match \u{201c}nothing at all like it\u{201d}."));
    assert_eq!(window.hands.shell.field(&window.hands.app), Some("nothing at all like it"));
}

/// `topic`'s settings on a desk with nothing set up.
fn rows_of(topic: SettingsTopic) -> Vec<String> {
    let mut window = desk();
    turn(&mut window, topic);
    rows(&window)
}

#[test]
fn a_setting_found_that_is_gone_since_says_so() {
    let mut window = desk();
    window.click("settings:look:2");
    ctrl(&mut window, "f");
    window.typed("motion");
    window.key("enter");
    assert!(rows(&window).contains(&"Motion".to_string()));
    let gone = "\u{201c}Motion\u{201d} is unavailable with the current setup.";
    assert!(!window.says(gone));
    window.click("settings:look:0");
    assert!(window.says(gone), "{:?}", window.said());
    window.is_set(&[("tq", gone)]);
    // The topics of the index put it away.
    window.click(&topic_name(SettingsTopic::Navigation));
    assert!(!window.says(gone) && !window.has("settings:back"));
}

#[test]
fn a_press_on_the_page_lets_go_of_the_search_and_keeps_what_was_found() {
    let mut window = desk();
    window.click("settings:find");
    window.typed("look");
    let find = rect(&window, "settings:find").map(|v| v as i32);
    let written = window.dark(find);
    let at = (rect(&window, RESULTS)[2] - 8.0, rect(&window, RESULTS)[3] - 8.0);
    window.point(at);
    let pressed = window.hands.dispatch(Input::Pressed(at.0, at.1, neue_pages::desk::Button::Primary, false));
    assert!(pressed.redraw, "the caret is taken away there and then");
    assert_eq!(window.hands.shell.field(&window.hands.app), None);
    assert!(window.dark(find) < written && window.says("Search results"));
}

#[test]
fn what_is_found_stands_no_lower_than_a_finger_needs() {
    for (form, size, density, least) in [(Form::Desk, (1600, 1000), 1.0, 24.0), (Form::Tablet, (2560, 1600), 2.0, 96.0)]
    {
        let mut window = sized(form, size, density);
        window.click("settings:find");
        window.typed("look");
        let r = rect(&window, "settings:result:0");
        let words = window.hands.page.readings().into_iter().find(|read| read.value == "Look" && read.exact[1] >= r[1]);
        let words = words.expect("its words").exact;
        assert!(r[3] - r[1] >= least && words[1] >= r[1] && words[3] <= r[3], "{form:?} {r:?} {words:?}");
    }
}

/// What the bar says is at work leads to where it stands, and not to Settings' first topic (B1722).
#[test]
fn what_is_at_work_leads_to_its_own_place() {
    let mut window = desk();
    window.go(PageId::Decks);
    window.hands.app.work = Some(Work { label: "Card pool".into(), figure: "3%".into(), detail: "Updating".into() });
    window.hands.lay_out();
    window.click("shell:work");
    assert_eq!(window.hands.shell.page(), PageId::Settings);
    assert!(window.has("settings:pool:check"), "{:?}", window.said());
}

#[test]
fn every_visit_begins_at_the_first_topic() {
    let mut window = sized(Form::Desk, (1920, 260), 1.0);
    ctrl(&mut window, "f");
    window.typed("data folder");
    window.key("enter");
    assert!(window.hands.app.scrolled(DETAIL) > 0);
    window.go(PageId::Decks);
    window.go(PageId::Settings);
    assert_eq!(rows(&window), ["Look", "Contrast", "Interface scale", "Text size"]);
    assert_eq!(window.hands.app.scrolled(DETAIL), 0);
    assert!(!window.has("settings:back") && window.hands.shell.field(&window.hands.app).is_none());
    assert!(window.says("Name or task"), "nothing is searched for");
}

// ---- The window's edges -----------------------------------------------------------------------------------------------

#[test]
fn a_short_window_scrolls_its_settings_and_its_topics_apart() {
    let mut window = sized(Form::Desk, (1920, 330), 1.0);
    let (_, most) = window.hands.page.scroll(DETAIL).expect("the settings");
    assert!(most > 0);
    let seen = rect(&window, DETAIL);
    assert!(seen[3] <= 330.0);
    let over = (f32::midpoint(seen[0], seen[2]), f32::midpoint(seen[1], seen[3]));
    wheel(&mut window, over, 4.0);
    assert!(window.hands.app.scrolled(DETAIL) > 0 && window.hands.app.scrolled(INDEX) == 0);
    wheel(&mut window, over, 400.0);
    assert_eq!(window.hands.page.scroll(DETAIL).expect("the settings").0, most, "no further than its end");
    assert!(within(&window, "settings:row:Text size", DETAIL));
    window.click("settings:text:2");
    assert_eq!(window.hands.app.settings().text_scale, Some(1.3), "what is at the end is pressed as anywhere");
    let index = rect(&window, INDEX);
    wheel(&mut window, (f32::midpoint(index[0], index[2]), f32::midpoint(index[1], index[3])), 400.0);
    assert!(window.hands.app.scrolled(INDEX) > 0);
    window.click("settings:family:5");
    // Another topic begins at its top, and the same one again stays where it is.
    window.click(&topic_name(SettingsTopic::Diagnostics));
    assert_eq!(window.hands.app.scrolled(DETAIL), 0);
    wheel(&mut window, over, 4.0);
    let at = window.hands.app.scrolled(DETAIL);
    window.click(&topic_name(SettingsTopic::Diagnostics));
    assert!(at > 0 && window.hands.app.scrolled(DETAIL) == at);
}

#[test]
fn what_is_found_is_brought_into_view_by_as_little_as_shows_it() {
    let mut window = sized(Form::Desk, (1920, 300), 1.0);
    ctrl(&mut window, "f");
    window.typed("data folder");
    window.key("enter");
    assert!(within(&window, "settings:row:Data folder", DETAIL));
    let (row, seen) = (rect(&window, "settings:row:Data folder"), rect(&window, DETAIL));
    assert!((row[3] - seen[3]).abs() < 1.5, "its foot at the box's: {row:?} {seen:?}");
    // One already in sight moves nothing.
    ctrl(&mut window, "f");
    window.typed("diagnostics");
    let place = (0..9).find(|at| window.hands.page.press_at(&format!("settings:result:{at}")).is_some());
    assert!(place.is_some());
    window.hands.dispatch(Input::Query("look"));
    window.key("enter");
    assert_eq!(window.hands.app.scrolled(DETAIL), 0);
    // A list of results longer than the window, walked to its end and back.
    ctrl(&mut window, "f");
    window.typed("a");
    let count = window.said().iter().find_map(|said| said.strip_suffix(" matching settings")?.parse::<usize>().ok());
    let count = count.expect("many");
    assert!(window.hands.page.scroll(RESULTS).expect("the results").1 > 0, "longer than the window");
    window.key("down");
    for _ in 1..count {
        window.key("tab");
    }
    let last = format!("settings:result:{}", count - 1);
    assert!(within(&window, &last, RESULTS), "{:?} {:?}", rect(&window, &last), rect(&window, RESULTS));
    for _ in 1..count {
        shift(&mut window, "tab");
    }
    assert!(within(&window, "settings:result:0", RESULTS));
    assert_eq!(window.hands.app.scrolled(RESULTS), 0);
    // Another search begins at its top again.
    wheel(&mut window, (1500.0, 200.0), 400.0);
    assert!(window.hands.app.scrolled(RESULTS) > 0);
    ctrl(&mut window, "f");
    window.hands.dispatch(Input::Query("e"));
    assert_eq!(window.hands.app.scrolled(RESULTS), 0);
}

#[test]
fn a_page_with_no_room_for_both_lists_its_topics_in_the_settings_place() {
    // A dp either side of where a page is a phone's.
    let mut window = sized(Form::Desk, (800, 900), 1.0);
    assert!(!window.has("settings:topics") && window.has("settings:topic:0"));
    window = sized(Form::Desk, (799, 900), 1.0);
    assert!(window.has("settings:topics") && !window.has("settings:topic:0"));
    assert!(window.says("Topics") && rows(&window).contains(&"Look".to_string()));
    window.click("settings:topics");
    assert!(window.says("Done") && !window.says("Topics") && rows(&window).is_empty());
    // A family opens its topics and stays; a topic is turned to and the list goes.
    window.click("settings:family:5");
    assert!(rows(&window).is_empty());
    window.click(&topic_name(SettingsTopic::Updates));
    assert_eq!(rows(&window), ["What Neue asks for by itself", "Version", "Setup", "Report an issue"]);
    assert!(window.says("Topics"));
    window.click("settings:topics");
    window.click("settings:topics");
    assert_eq!(
        rows(&window),
        ["What Neue asks for by itself", "Version", "Setup", "Report an issue"],
        "Done leaves it as it was"
    );
    window.click("settings:topics");
    window.key("escape");
    assert!(!rows(&window).is_empty(), "and so does Esc");
    // The search put over the topics, by what is typed.
    window.click("settings:topics");
    window.click("settings:find");
    window.typed("look");
    assert!(window.says("Search results") && window.says("Topics"));
    // Its topics put over what was found, there is nothing found to walk to.
    window.click("settings:topics");
    window.click("settings:find");
    window.key("down");
    assert_eq!(window.hands.shell.field(&window.hands.app), Some("look"), "the search is still written in");
    window.click("settings:topics");
    assert!(window.says("Search results"));
    // A window made wide again lists them beside the settings.
    window.key("escape");
    window.click("settings:topics");
    window.hands.size = (1400, 900);
    window.hands.lay_out();
    assert!(window.has(&topic_name(SettingsTopic::Updates)) && !rows(&window).is_empty());
    window.hands.size = (700, 900);
    window.settled();
    assert!(!rows(&window).is_empty(), "and narrow again it shows the settings");
}

#[test]
fn a_phone_of_360_dp_holds_every_topic_with_nothing_past_its_edges() {
    let mut window = sized(PHONE, (360, 640), 1.0);
    let topics = SettingsTopic::ENTRIES;
    for topic in topics {
        window.tap("settings:topics");
        reach(&mut window, &family_name(topic.family()), INDEX);
        window.tap(&family_name(topic.family()));
        reach(&mut window, &topic_name(topic), INDEX);
        window.tap(&topic_name(topic));
        // The operator's is words alone where no desk of its own was given.
        let door = "Only the app's own window opens a door to Claude";
        let words = topic == SettingsTopic::Operator && window.said().iter().any(|said| said.starts_with(door));
        assert!(words || !rows(&window).is_empty(), "{}", topic.title());
        let many = window.hands.page.presses().into_iter();
        for (press, r) in many.filter(|(press, _)| press.name.starts_with("settings:")) {
            assert!(r[0] >= 0.0 && r[2] <= 360.0, "{} stands at {r:?}", press.name);
        }
        for read in window.hands.page.readings() {
            assert!(read.exact[2] <= 360.0 && read.exact[0] >= 0.0, "{:?} at {:?}", read.value, read.exact);
        }
    }
    // Back: the topics, then the search, then the builder.
    window.tap("settings:topics");
    assert!(window.hands.shell.back(&mut window.hands.app));
    window.hands.lay_out();
    assert!(!rows(&window).is_empty());
    assert!(window.hands.shell.back(&mut window.hands.app));
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn a_setting_stands_beside_its_control_while_there_is_room_for_both() {
    // The settings' own width: 600 dp of it from a window of this one.
    let stacked = |width: i32| {
        let window = sized(PHONE, (width, 1600), 1.0);
        let (row, look) = (rect(&window, "settings:row:Look"), rect_of(&window, "settings:look:0"));
        look[0] < row[0] + 100.0
    };
    assert!(stacked(631) && !stacked(632), "under 600 dp it stands under its words");
    // On a desk its numeral and its topics take their modules, and more of them the wider the page is.
    let start = |width: i32| {
        let window = sized(Form::Desk, (width, 1000), 1.0);
        (rect(&window, DETAIL)[0], rect(&window, "settings:row:Look")[0])
    };
    let (narrow, wide, halves) = (start(1199), start(1200), start(1680));
    assert!(wide.0 > narrow.0 && halves.0 > wide.0, "{narrow:?} {wide:?} {halves:?}");
    assert!(near(narrow.0, narrow.1) && wide.1 > wide.0, "under 1200 dp there is no numeral's module");
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

#[test]
fn a_tablet_and_a_phone_have_what_is_theirs() {
    let mut window = sized(Form::Tablet, (2560, 1600), 2.0);
    window.hands.app.android = true;
    window.settled();
    let topics: Vec<&str> = SettingsTopic::ENTRIES
        .into_iter()
        .filter(|topic| {
            window.click(&family_name(topic.family()));
            window.has(&topic_name(*topic))
        })
        .map(SettingsTopic::title)
        .collect();
    for gone in ["Deck pictures", "Lounge hosting", "Claude at your desk"] {
        assert!(!topics.contains(&gone), "{gone}");
    }
    assert_eq!(topics.len(), 16);
    turn(&mut window, SettingsTopic::Navigation);
    assert_eq!(rows(&window), ["Zen by itself"], "a finger's index is pinned by its own hands");
    turn(&mut window, SettingsTopic::CardTreatment);
    assert_eq!(rows(&window), ["Foil", "Foil follows the tilt", "Card names", "Limit marks"]);
    turn(&mut window, SettingsTopic::Diagnostics);
    assert_eq!(rows(&window), ["Diagnostics", "Data folder"]);
    assert!(window.mentions("In the Files app as Neue Master Tool, read only. Your keys are never in it."));
    window.click("settings:data");
    assert!(window.asked().iter().any(|ask| matches!(ask, Ask::DataFolder)), "it is opened there");
    turn(&mut window, SettingsTopic::Teaching);
    assert_eq!(rows(&window), ["Who answers", "Takeover", "Name"]);
    turn(&mut window, SettingsTopic::Memory);
    assert!(!rows(&window).iter().any(|row| row == "Heavy Swarm" || row == "Studies as swarms"));
    turn(&mut window, SettingsTopic::Runs);
    assert_eq!(rows(&window), ["Test scores", "Usage", "Ai World follows", "Typing", "What is weak"]);
    // One device's word for itself, on each.
    for (form, size, density, word) in [
        (Form::Desk, (1920, 1080), 1.0, "computer"),
        (Form::Tablet, (2560, 1600), 2.0, "tablet"),
        (PHONE, (1080, 2400), 2.625, "phone"),
    ] {
        let window = sized(form, size, density);
        assert!(window.mentions(&format!("Stored on this {word} \u{b7} v0.4.0")), "{word}: {:?}", window.said());
    }
}

#[test]
fn the_words_of_a_key_are_the_keys_own() {
    let window = desk();
    let key = |action| neue_pages::shell::keys(action).expect("it has keys");
    let help = format!(
        "Everything, text and cards alike. {} and {} step through it from anywhere.",
        key(DeskAction::ZoomIn),
        key(DeskAction::ZoomOut)
    );
    assert!(window.says(&help), "{:?}", window.said());
}

#[test]
fn material_s_motion_is_a_switch_of_its_own_and_no_other_look_s() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Display);
    assert!(!rows(&window).contains(&"Motion".to_string()));
    window.hands.app.update_settings(|s| s.look = Some("material".into()));
    window.hands.lay_out();
    assert!(rows(&window).contains(&"Motion".to_string()));
    assert!(window.hands.app.settings().material_motion, "it moves until the person says");
    for (name, on) in [("settings:motion:off", false), ("settings:motion:on", true)] {
        let expected = with(window.hands.app.settings(), |s| s.material_motion = on);
        assert_eq!(chosen(&mut window, name), expected);
    }
}

/// Every key that reaches a page is told of, and a full stop is the sign on the key: it said seven of the ten pages, and
/// "Ctrl Shift PERIOD" (LATER 66). A Mac's signs are the other way of saying the same.
#[cfg(not(target_os = "macos"))]
#[test]
fn the_keys_named_are_all_there_are_and_as_the_keyboard_has_them() {
    let mut window = desk();
    turn(&mut window, SettingsTopic::Navigation);
    assert!(
        window.mentions("Ctrl 1 to Ctrl 9, and Ctrl Shift M for the Mapper, reach the pages either way."),
        "{:?}",
        window.said()
    );
    turn(&mut window, SettingsTopic::Teaching);
    assert!(window.mentions("Ctrl Shift .") && !window.mentions("PERIOD"), "{:?}", window.said());
}

/// What a field keeps as it is left (`onFocusChange`), however it is left.
#[test]
fn a_field_left_by_esc_by_tab_or_with_the_page_keeps_what_was_typed() {
    for leaves in ["escape", "tab", "1"] {
        for (topic, name) in [
            (SettingsTopic::Lounge, "settings:lounge:address"),
            (SettingsTopic::Runs, "settings:lab:run"),
            (SettingsTopic::Sync, "settings:sync:name"),
        ] {
            let mut window = desk();
            window.hands.app.update_settings(|s| s.sync.service = "folder".into());
            window.settled();
            turn(&mut window, topic);
            reach(&mut window, name, DETAIL);
            window.click(name);
            ctrl(&mut window, "a");
            window.typed("12");
            assert_eq!(window.hands.shell.field(&window.hands.app), Some("12"));
            window.hands.dispatch(Input::Key(leaves, leaves == "1", false, false));
            window.settled();
            let settings = window.hands.app.settings();
            match topic {
                SettingsTopic::Lounge => assert_eq!(settings.lounge.address, "12", "{leaves}"),
                SettingsTopic::Runs => assert_eq!(settings.lab.run_tokens, 12_000_000, "{leaves}"),
                // Renamed by its button or by Enter alone.
                _ => assert_eq!(settings.sync.device_name, "", "{leaves}"),
            }
            assert_ne!(window.hands.shell.field(&window.hands.app), Some("12"), "{name} let go of by {leaves}");
        }
    }
}
