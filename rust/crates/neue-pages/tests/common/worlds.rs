//! The World as `WorldStudio.kt` and `DeskStudio.kt` seed it for the studio's pictures: a world with a board of every kind,
//! files, a run's lines, and the desktop's own scenes on it.

use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_core::ai::chat::{AiSession, ChatTurn, SESSION_JSON};
use neue_core::ai::report::session_report;
use neue_core::duel::ai::combos::{self as book, Combo, ComboBook};
use neue_core::json::Element;
use neue_core::kotlin::random::Random;
use neue_core::kotlinx;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::apps::ui_node::{CHANGE, PRESS};
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status::{self, AiNow};
use neue_core::world::desk::avatar_target::{Anchor, stand};
use neue_core::world::desk::browser_tabs::Tab;
use neue_core::world::desk::desk_model::{DeskOp, Edge};
use neue_core::world::desk::geometry::{DeskPoint, DeskSize};
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::desk::world_notices;
use neue_core::world::world::{AI, Board, SCOPE_DECK, World, YOU, slot};
use neue_core::world::world_show;
use neue_pages::desk::Input;
use neue_pages::shell::{App, PageId};
use neue_pages::world::{AppHost, LineKind, TermLine, Worlds};
use neue_profile::DataRoot;
use neue_script::store::AppStore;

use super::decks::{Shot, settle};
use super::frame::Framed;

/// The titles of the studio's boards, in their order, and their kinds.
pub const BOARDS: [(&str, &str); 16] = [
    ("stat", "Opens a starter"),
    ("chart", "Starters seen"),
    ("chart", "Hand strength"),
    ("chart", "Matchups"),
    ("graph", "Who finds whom"),
    ("flow", "The main line"),
    ("table", "Every card"),
    ("chart", "Starters by turn"),
    ("chart", "What a hand holds"),
    ("cards", "The core"),
    ("board", "The end board"),
    ("line", "The main line, step by step"),
    ("image", "Hands, pictured"),
    ("markdown", "What I found"),
    ("timeline", "From a newer build"),
    ("chart", "Half-written chart"),
];

const SCRIPT: &str = "// How often does the deck open a starter? 100,000 seeded hands, going first.
var deck = ygo.deck();
var starters = deck.groups.Starters || [];
var r = ygo.rng(7);

var opens = 0, two = 0;
for (var i = 0; i < 100000; i++) {
  var hand = ygo.hand(deck.main, r, 5);
  var n = hand.filter(function (c) { return starters.indexOf(c) >= 0; }).length;
  if (n > 0) opens++;
  if (n > 1) two++;
}

print('opens: ' + (opens / 1000).toFixed(1) + '%');
print('two or more: ' + (two / 1000).toFixed(1) + '%');
ygo.show.stat({ value: (opens / 1000).toFixed(1) + '%', label: 'Opens a starter' }, { note: '100,000 hands, seed 7' });
";

/// The file Ai types in the scene that is at work.
const OPENINGS: &str = "// How often does the deck open a starter? Exact, then checked.
var deck = ygo.deck();
var starters = deck.groups.Starters || [];
var N = deck.main.length, K = starters.length;

var first = ygo.atLeast(N, K, 5, 1);
var second = ygo.atLeast(N, K, 6, 1);
print('going first:  ' + (first * 100).toFixed(1) + '%');
print('going second: ' + (second * 100).toFixed(1) + '%');

var r = ygo.rng(7), hits = 0;
for (var i = 0; i < 100000; i++) {
  var hand = ygo.hand(deck.main, r, 5);
  if (hand.some(function (c) { return starters.indexOf(c) >= 0; })) hits++;
}
print('simulated: ' + (hits / 1000).toFixed(1) + '%');
ygo.show.stat({ value: (first * 100).toFixed(1) + '%', label: 'Opens a starter' });
";

fn line(kind: LineKind, text: &str) -> TermLine {
    TermLine::new(kind, text)
}

/// What each of the studio's boards says, `names` the deck's own cards in their order.
#[allow(clippy::many_single_char_names)] // The studio's own.
pub fn payload(i: usize, names: &[String]) -> String {
    let n = |i: usize| names[i % names.len()].as_str();
    let text: String = match i {
        0 => r#"{"value":"63.4%","label":"Opens a starter","detail":"Of 100,000 seeded five-card hands, going first. 1 in 8 opens two."}"#.into(),
        1 => r#"{"type":"hbar","cards":true,"title":"","labels":["@0@","@1@","@2@","@3@","@4@"],"series":[{"name":"in hand","values":[38.1,33.2,29.8,21.4,12.9]},{"name":"live","values":[31.0,30.1,22.6,18.9,10.2]}],"unit":"%"}"#.into(),
        3 => r#"{"type":"heatmap","title":"","rows":[@field@],"cols":[@field@],"values":[[50,46,58,61,55],[54,50,52,48,60],[42,48,50,57,51],[39,52,43,50,47],[45,40,49,53,50]],"unit":"%"}"#.into(),
        4 => r#"{"nodes":[{"id":"a","label":"@0@","group":"Starter","card":"true"},{"id":"b","label":"@1@","group":"Starter","card":"true"},{"id":"c","label":"@2@","group":"Extender","card":"true"},{"id":"d","label":"@3@","group":"Extender","card":"true"},{"id":"e","label":"@4@","group":"Payoff","card":"true"},{"id":"f","label":"Link 2","group":"Payoff"},{"id":"g","label":"End board","group":"Payoff"}],"edges":[["a","c","searches"],["b","c","summons"],["c","d","adds"],["a","f","links"],["d","f","links"],["f","e","revives"],["e","g","makes"],["b","d","sends"]]}"#.into(),
        5 => r#"{"nodes":[{"id":"Normal @0@","group":"Starter"},{"id":"Search @2@","group":"Extender"},{"id":"Special @3@","group":"Extender"},{"id":"Link 2","group":"Payoff"},{"id":"Revive @4@","group":"Payoff"},{"id":"Rank 4","group":"Payoff"},{"id":"End: 2 interruptions","group":"Payoff"}],"edges":[["Normal @0@","Search @2@","effect"],["Normal @0@","Special @3@","material"],["Search @2@","Link 2"],["Special @3@","Link 2"],["Link 2","Revive @4@"],["Revive @4@","Rank 4"],["Rank 4","End: 2 interruptions"],["Link 2","End: 2 interruptions","negate"]]}"#.into(),
        7 => r#"{"type":"line","title":"","labels":["T1","T2","T3","T4","T5"],"series":[{"name":"going first","values":[63,71,78,83,87]},{"name":"going second","values":[68,75,81,85,89]}],"unit":"%"}"#.into(),
        8 => r#"{"type":"stacked","title":"","labels":["0","1","2","3+"],"series":[{"name":"starters","values":[36,41,17,6]},{"name":"hand traps","values":[22,30,12,4]},{"name":"bricks","values":[12,9,4,1]}]}"#.into(),
        2 => {
            let mut r = Random::new(11);
            let mut cloud = |many: i32, up: fn(f64, f64) -> f64| {
                let point = |_| {
                    let x = r.next_double() * 10.0;
                    format!("[{x:.2},{:.2}]", up(x, r.next_double()))
                };
                (0..many).map(point).collect::<Vec<_>>().join(",")
            };
            let (a, b) = (cloud(70, |x, r| x * 0.7 + r * 3.0), cloud(40, |_, r| 2.0 + r * 4.0));
            format!(
                r#"{{"type":"scatter","title":"","x":"starters","y":"end board","series":[{{"name":"going first","points":[{a}]}},{{"name":"going second","points":[{b}]}}]}}"#
            )
        }
        6 => {
            let row = |i: usize| {
                let role = ["Starter", "Extender", "Hand trap", "Brick"][i % 4];
                let (opens, value) = (40.0 - i as f64 * 2.3, 1.0 - i as f64 * 0.05);
                format!(r#"["@{i}@",{},"{opens:.1}%","{role}","{value:.2}"]"#, 3 - i % 3)
            };
            let rows = (0..14).map(row).collect::<Vec<_>>().join(",");
            format!(r#"{{"columns":["Card","Copies","Opens","Role","Value"],"rows":[{rows}],"cards":["Card"]}}"#)
        }
        9 => format!("Starters: 3 {}, 3 {}\nExtenders: 2 {}, 1 {}\nPayoff: 1 {}", n(0), n(1), n(2), n(3), n(4)),
        10 => format!(
            "Monsters: {}, -, {}, -, -\nSpells/Traps: {} (set), -, -, -, -\nHand: {}\nGY: {}, {}",
            n(4),
            n(2),
            n(5),
            n(1),
            n(0),
            n(3)
        ),
        11 => format!(
            "1. [[{}]] Normal Summon\n2. [[{}]] searched by its effect\n3. [[{}]] Special Summoned\n4. [[{}]] revived: \
             two interruptions",
            n(0),
            n(2),
            n(3),
            n(4)
        ),
        12 => "out/hands.png".into(),
        13 => format!(
            "## Openings\n\nThe deck opens a starter in **63 %** of hands, but only **41 %** of those survive one hand trap.\n\n- [[{}]] \
             is the best single card: it starts every line.\n- Two copies of [[{other}]] would lift the survival rate by about 4 \
             points.\n\n| Change | Opens | Survives |\n| --- | ---: | ---: |\n| As is | 63% | 41% |\n| +1 {other} | 66% | 45% |",
            n(0),
            other = n(5)
        ),
        14 => "{}".into(),
        _ => r#"{"type":"bar""#.into(),
    };
    let text =
        (0..14).fold(text, |text, i| text.replace(&format!("@{i}@"), &n(i).replace('\\', "\\\\").replace('"', "\\\"")));
    let text = text.replace("@field@", r#""Us","Pond","Marsh","Kiln","Reed""#);
    // As a run pins it: written again as it was read.
    let (kind, _) = BOARDS[i];
    world_show::parse(kind, &text).map_or(text, |(_, payload)| payload)
}

/// The boards of `fixtures/ui/world/boards.json`, which the studio draws after its own: the ways a chart may be that no study
/// makes. As a run pins them, or as they are written where they do not read.
pub fn more_boards(app: &App, first: usize) -> Vec<Board> {
    let file = super::decks::folder_of("world").join("boards.json");
    let all: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(file).expect("the boards")).expect("JSON");
    let mut names: Vec<String> = Vec::new();
    for card in app.builder.deck.main.iter().filter_map(|id| app.builder.cards.by_id(*id)) {
        if !names.contains(&card.name) {
            names.push(card.name.clone());
        }
    }
    let board = |(i, o): (usize, &serde_json::Value)| {
        let of = |key: &str| o[key].as_str().expect("text").to_string();
        let body = (0..3).fold(of("body"), |text, i| text.replace(&format!("@{i}@"), &names[i]));
        let mut board = Board::new(&format!("b{}", first + i + 1));
        (board.kind, board.title) = (of("kind"), of("title"));
        board.payload = world_show::parse(&board.kind, &body).map_or(body, |(_, payload)| payload);
        board
    };
    all.as_array().expect("a list").iter().enumerate().map(board).collect()
}

/// What Ai said of a board of `kind`, in the studio's words.
fn note(kind: &str) -> &'static str {
    match kind {
        "stat" => "Seeded so it can be run again and agree.",
        "graph" => "Arrows are what a card does to reach the next.",
        _ => "",
    }
}

/// `studioWorld`: a world put on the page at once.
pub fn seed(app: &mut App, fresh: bool) {
    app.update_settings(|s| s.ai.enabled = false);
    // The studio's deck is one of its library's.
    app.builder.deck_id.get_or_insert_with(|| "made-up".into());
    let scope = app.builder.deck_id.clone().map(|deck| format!("{SCOPE_DECK}{deck}"));
    let index = &app.builder.cards;
    let mut names: Vec<String> = Vec::new();
    for name in app.builder.deck.main.iter().filter_map(|id| index.by_id(*id)).map(|card| card.name.clone()) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let third = names[2 % names.len()].clone();
    let name = app.builder.name.clone();
    app.with(|w: &mut Worlds, app| {
        if fresh {
            let mut world = World::new("wfresh", "lab openings");
            world.scope = scope;
            return w.seed(app, world, &[("README.md", "# lab openings\n")], Vec::new(), Vec::new(), None);
        }
        let title = format!("{name} openings");
        let mut world = World::new("wstudio", &title);
        world.scope = scope;
        world.open = Some("openings.js".into());
        let now = w.now();
        for ((kind, title), i) in BOARDS.iter().zip(0..) {
            let (x, y) = slot(i);
            let mut board = Board::new(&format!("b{}", i + 1));
            (board.kind, board.title, board.x, board.y) = ((*kind).into(), (*title).into(), x, y);
            board.payload = payload(i as usize, &names);
            board.updated = now;
            if i < 14 {
                // The last two are a newer build's and one half written, which nothing says the source of.
                board.source = Some("openings.js".into());
                board.note = note(kind).into();
            }
            world.boards.push(board);
        }
        let readme = format!("# {title}\n\nHow often the deck opens, and what it opens into.\n");
        let engine = "import ygo\n\nd = ygo.deck()\nfor name in d['main']:\n    print(name, searches[name])\n";
        let hands = "// Opening hands for any study: the first n of a fair shuffle.\nfunction hands(cards, seed, n, trials) \
                     {\n  var r = ygo.rng(seed);\n  return ygo.simulate(trials, seed, function () { return \
                     ygo.hand(cards, r, n); });\n}\n";
        let plan = "1. Count starters\n2. Map the engine\n3. Compare the flex slots\n";
        let files = [
            ("README.md", readme.as_str()),
            ("openings.js", SCRIPT),
            ("engine.py", engine),
            ("lib/hands.js", hands),
            ("notes/plan.md", plan),
        ];
        let lines = vec![
            line(LineKind::Command, "js openings.js"),
            line(LineKind::Out, "opens: 63.4%"),
            line(LineKind::Out, "two or more: 12.6%"),
            line(LineKind::Note, "\u{2014} done in 412 ms, 1 board(s)"),
            line(LineKind::Command, "python engine.py"),
            line(LineKind::Err, "NameError: name 'searches' is not defined (line 4)"),
            line(LineKind::Command, "instrument card_web {\"deck\":\"open\"}"),
            line(LineKind::Out, &format!("18 cards, 31 edges, hubs: {third}")),
            line(LineKind::Note, "\u{2014} done in 96 ms, 2 board(s)"),
        ];
        w.seed(app, world, &files, lines, Vec::new(), Some("openings.js"));
        w.selected_board = Some("b1".into());
        // What Ai said last, which a phone's list of what is open has a line of.
        let said = format!(
            "**63 %** of hands open a starter. {third} is the hub of the engine \u{2014} every line passes through it."
        );
        w.talk.session = Some(conversation(&name, "chat", vec![ChatTurn::assistant(&said, 0)]));
    });
}

/// The apps of Ai's in the scene that has some, by their folders.
const APPS: [(&str, &str); 2] = [
    (
        "odds",
        r#"{"name":"Lantern odds","kind":"calculator","monogram":"LO","by":"ai","version":2,"created":1,"size":{"w":420,"h":300}}"#,
    ),
    ("tides", r#"{"name":"Tide table with a long name","by":"you","version":1,"created":2}"#),
];

/// `place`: a window moved and sized as a hand would, by shares of the desktop.
fn place(w: &mut Worlds, app: BuiltInApp, (x, y, wide, tall): (f64, f64, f64, f64)) {
    let (key, full) = (app.id(), w.desk.area.full);
    let rect = |w: &Worlds| w.desk.desk.window(key).and_then(|win| win.rect(&w.desk.area).ok());
    let Some(r) = rect(w) else { return };
    let to = DeskPoint::new(full.x + x * full.w, full.y + y * full.h);
    let (app, at) = (key.to_string(), w.now());
    w.desk.apply(&DeskOp::DragStart { app: app.clone(), pointer: DeskPoint::new(r.x + 60.0, r.y + 16.0), at });
    w.desk.apply(&DeskOp::Drag { app: app.clone(), dx: to.x - r.x, dy: to.y - r.y });
    w.desk.apply(&DeskOp::DragEnd { app: app.clone(), pointer: DeskPoint::new(to.x + 60.0, to.y + 16.0) });
    let Some(now) = rect(w) else { return };
    let (dx, dy) = (wide * full.w - now.w, tall * full.h - now.h);
    w.desk.apply(&DeskOp::Resize { app, edge: Edge::of("BOTTOM_RIGHT"), dx, dy });
}

/// The wall's clock, no two looks at it alike: what is done one after the other is so many moments apart, however fast.
fn moments() -> i64 {
    static LOOKS: AtomicI64 = AtomicI64::new(0);
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("after 1970");
    i64::try_from(now.as_millis()).expect("a time") + LOOKS.fetch_add(1, Ordering::Relaxed)
}

fn open(w: &mut Worlds, app: BuiltInApp) {
    let at = w.now();
    w.desk.apply(&DeskOp::Open { app: app.app(), at, by: YOU.into(), behind: false, size: None });
}

/// The window that Ai's `status` is said beside, opened: the Library it reads, or its Thoughts, where it waits on the person.
fn opened_for(framed: &mut Framed, status: Option<&str>) {
    if status == Some("reading") {
        framed.app.with(|w: &mut Worlds, app| {
            let library = BuiltInApp::Library.app();
            w.arrive_now(app, &library, &AiDoes::Read(library.clone(), "Pond guide".into()));
        });
        until(framed, "the catalogue", |w| w.library.ready);
        settle(framed);
    }
    if status == Some("waiting") {
        framed.app.with(|w: &mut Worlds, app| {
            w.desk.open(&BuiltInApp::Thoughts.app());
            place(w, BuiltInApp::Thoughts, (0.62, 0.04, 0.34, 0.8));
            w.waiting(app);
        });
        settle(framed);
    }
}

/// Ai's face stepped, so that it has its look and its eyes: it is only while Ai is on, which the pictures' app has off.
fn looks(framed: &mut Framed) {
    for (on, at) in [(true, 100), (true, 200), (true, 300), (false, 300)] {
        framed.app.update_settings(|s| s.ai.enabled = on);
        settle(framed);
        if on {
            framed.dispatch_at(Input::Tick, 1_000 + at);
        }
    }
}

/// The ring round Ai's face as far into its breath as the studio had it, its first tick the beginning.
fn breathed(framed: &mut Framed) {
    for at in (0..=700).step_by(100) {
        settle(framed);
        framed.dispatch_at(Input::Tick, 1_000 + at);
    }
}

impl Shot {
    /// `studioWorld`, before the page is turned to.
    pub(super) fn world_seeded(&self, app: &mut App) {
        // The Effects app's window opens over the same world, with Ai on.
        let effects = self.arg("effects").is_some();
        if self.arg("page") == Some("world") {
            app.update_settings(|s| s.ai.enabled = false);
        }
        if self.arg("world-app") == Some("library") || self.arg("world-status") == Some("reading") {
            // The studio's deck is saved, and its id is another each time: the one it had in this picture.
            let file = super::decks::folder_of("world").join(format!("{}.semantics.jsonl", self.name));
            let said = std::fs::read_to_string(super::answers::kept(&file)).unwrap_or_default();
            let path = said.split_once("ai/").map_or("", |(_, rest)| rest.split('.').next().unwrap_or(""));
            let id = path.rsplit_once('/').map_or("", |(_, id)| id);
            app.builder.deck_id =
                Some(if id.is_empty() { "made-up0-0000-0000-0000-000000000000" } else { id }.to_string());
            neue_pages::library::save_builder(app).expect("the deck is saved");
            app.builder.toast = None;
        }
        if let Some(world) = self.arg("world").or(effects.then_some("demo")) {
            seed(app, world == "fresh");
        }
        if effects {
            app.update_settings(|s| s.ai.enabled = true);
        }
    }

    /// `studioDesk`: the desktop's scene.
    pub(super) fn on_the_desk(&self, framed: &mut Framed) {
        let Some(scene) = self.arg("world-desk") else { return };
        if self.arg("page") == Some("world") {
            framed.app.go(PageId::World, None);
        }
        settle(framed);
        framed.app.with(|w: &mut Worlds, _| (w.clock, w.desk.clock) = (moments, moments));
        framed.app.with(|w: &mut Worlds, app| match scene {
            "apps" => {
                let id = w.open.as_ref().expect("a world").id.clone();
                let root = app.folder.clone().expect("a folder");
                for (slug, manifest) in APPS {
                    let at = format!("world/{id}/apps/{slug}");
                    root.create_dir(&at).expect("made");
                    root.write(&format!("{at}/app.json"), manifest.as_bytes()).expect("written");
                    let code = b"app.view = function () { return []; };\n";
                    root.write(&format!("{at}/main.js"), code).expect("written");
                }
                root.create_dir(&format!("world/{id}/files/out")).expect("made");
                let saved = picture().encode().expect("a picture");
                root.write(&format!("world/{id}/files/out/hands.png"), &saved).expect("written");
                w.desk.refresh_apps();
                w.refresh(app);
                w.desk.selected_icon = Some("editor".into());
                open(w, BuiltInApp::Files);
                place(w, BuiltInApp::Files, (0.4, 0.1, 0.4, 0.7));
            }
            "large" => {
                let text = (1..=80_000).map(|i| format!("var line{i} = {i};")).collect::<Vec<_>>().join("\n");
                w.write(app, "big.js", &text, YOU).expect("a file");
                w.show_file(Some("big.js".into()));
                open(w, BuiltInApp::Editor);
                place(w, BuiltInApp::Editor, (0.2, 0.1, 0.6, 0.7));
            }
            "bare" => {
                w.show_file(None);
                for (app, at) in [
                    (BuiltInApp::Files, (0.1, 0.05, 0.25, 0.6)),
                    (BuiltInApp::Terminal, (0.4, 0.55, 0.5, 0.4)),
                    (BuiltInApp::Editor, (0.4, 0.05, 0.5, 0.45)),
                ] {
                    open(w, app);
                    place(w, app, at);
                }
            }
            "several" | "launcher" | "switcher" | "notices" => {
                let mut windows = [
                    (BuiltInApp::Files, (0.09, 0.03, 0.2, 0.6)),
                    (BuiltInApp::Thoughts, (0.7, 0.04, 0.28, 0.88)),
                    (BuiltInApp::Terminal, (0.3, 0.6, 0.5, 0.36)),
                    (BuiltInApp::Editor, (0.16, 0.06, 0.5, 0.62)),
                ];
                if self.name == "apps-switcher-phone" {
                    // The studio opened these two in one millisecond, and they are listed as they were opened.
                    windows.swap(1, 2);
                }
                for (app, at) in windows {
                    open(w, app);
                    place(w, app, at);
                }
                if scene == "switcher" {
                    // Two of the studio's were in front in the same moment, and stand as they were opened.
                    let used = w.desk.desk.window("terminal").map_or(0, |t| t.used);
                    w.desk.desk.windows.iter_mut().filter(|w| w.app == "thoughts").for_each(|w| w.used = used);
                }
                match scene {
                    "launcher" => w.desk.launcher_open = true,
                    "switcher" => {
                        w.desk.cycle(true, true);
                        // Its key has been held a while.
                        if let Some(walk) = &mut w.desk.switching {
                            walk.since -= 1_000;
                        }
                    }
                    "notices" => {
                        let now = w.now();
                        w.desk.notify(world_notices::run_finished("openings.js", 1_240, 3, now, false));
                        w.desk.notify(world_notices::new_pages(2, false, None));
                    }
                    _ => {}
                }
            }
            _ => {}
        });
        if scene == "working" {
            self.working(framed);
        }
        settle(framed);
        self.stands_over(framed);
    }

    /// `studioWorldApps`: one of the desktop's own programs, or an app of Ai's, in a window as large as the desktop.
    pub(super) fn in_the_app(&self, framed: &mut Framed) {
        let Some(which) = self.arg("world-app") else { return };
        framed.app.update_settings(|s| s.ai.enabled = self.arg("ai-off") == Some("false"));
        framed.app.go(PageId::World, None);
        settle(framed);
        let foes = ["Pond", "Marsh", "Kiln"];
        framed.app.with(|w: &mut Worlds, app| {
            let index = &app.builder.cards;
            let mut names: Vec<String> = Vec::new();
            for card in app.builder.deck.main.iter().filter_map(|id| index.by_id(*id)) {
                if !names.contains(&card.name) {
                    names.push(card.name.clone());
                }
            }
            let root = app.folder.clone().expect("a folder");
            let deck = app.builder.deck_id.clone().expect("a deck");
            combos(&root, &deck, &names);
            knows(&root, &deck, &app.builder.name.clone(), self.arg("world-library-files").is_some());
            let world = format!("world/{}", w.open.as_ref().expect("a world").id);
            let store = AppStore::new(&root, &world);
            self.makes(which, &store, &foes, &names);
            w.reload(app);
            if self.arg("world-boards").is_some() {
                let world = w.open.as_mut().expect("a world");
                let now = moments();
                let more = more_boards(app, BOARDS.len()).into_iter();
                world.boards.extend(more.map(|b| Board { updated: now, ..b }));
            }
            // Saved after the files were listed, as the studio saves it.
            let out = format!("{world}/files/out");
            root.create_dir(&out).expect("the folder a script saves in");
            root.write(&format!("{out}/hands.png"), &picture().encode().expect("a picture")).expect("saved");
            w.talk.session = Some(conversation(&w.open.as_ref().expect("a world").title, "world", Vec::new()));
            let study = neue_core::json::parse(r#"{"trials":5000}"#).expect("json");
            w.tool(app, "openings", study.as_object().expect("an object"), YOU).expect("it begins");
        });
        let end = Instant::now() + Duration::from_mins(1);
        while framed.app.held::<Worlds>().is_some_and(|w| w.running().is_some()) {
            assert!(Instant::now() < end, "the study never ended");
            std::thread::sleep(Duration::from_millis(2));
            framed.dispatch(Input::Tick);
        }
        settle(framed);
        self.browses(framed);
        let app = BuiltInApp::of(which).map_or_else(|| AppRef::Made(which.into()), BuiltInApp::app);
        framed.app.with(|w: &mut Worlds, _| {
            w.desk.open(&app);
            if self.arg("world-app-window") != Some("normal") {
                let at = w.now();
                w.desk.apply(&DeskOp::ToggleMaximise { app: app.key(), at });
            }
        });
        settle(framed);
        if let AppRef::Made(slug) = &app {
            self.used(framed, slug, &foes);
        }
        if which == "library" {
            self.read(framed);
        }
        self.over_the_page(framed);
        if let Some(study) = self.arg("world-study") {
            // As the form's own menu says it.
            framed.app.with(|w: &mut Worlds, _| w.chosen_in_menu = Some(format!("\n{study}")));
        }
        // How long the studio took to draw it decides whether the notice of the study's pages is up still.
        let file = super::decks::folder_of("world").join(format!("{}.semantics.jsonl", self.name));
        let up = |file| super::semantics_at(file).iter().any(|r| r.1.ends_with("new pages"));
        if self.studio(&self.name).is_some() && !up(&file) {
            framed.app.with(|w: &mut Worlds, _| w.desk.notices = w.desk.notices.dismiss());
        }
        settle(framed);
        stands(framed);
    }

    /// The apps of Ai's the studio seeds, and one the shot has the code of, called `which`.
    fn makes(&self, which: &str, store: &AppStore, foes: &[&str; 3], names: &[String]) {
        let file = |name: &str| super::folder().join("../../..").join(name);
        let source = std::fs::read_to_string(file(STUDIO)).expect("the studio's apps");
        let at = moments();
        let make = |slug: &str, of: [&str; 4], size: (f64, f64), code: &str| {
            let [name, kind, glyph, monogram] = of.map(str::to_string);
            let (glyph, monogram) = (Some(glyph), Some(monogram));
            let about = match slug {
                "hand-odds" => "The odds of seeing a card in the opening hand",
                "combo-lines" => "The deck's saved combos, a step at a time",
                "matchups" => "Games against the field, with how sure each rate is",
                _ => "One of each",
            };
            let size = DeskSize { w: size.0, h: size.1 };
            let m =
                AppManifest { name, kind, glyph, monogram, description: about.into(), size, ..AppManifest::new(slug) };
            store.make(&m, code, at).expect("made");
        };
        let tracker = kotlin_text(&source, "MATCHUP_TRACKER");
        let (from, to) = (tracker.find("covers: {").expect("covers"), tracker.find("} };").expect("their end") + 1);
        let covers: Vec<String> =
            foes.iter().zip(names).map(|(foe, name)| format!("'{foe}': '{}'", name.replace('\'', "\\'"))).collect();
        let tracker = format!("{}covers: {{ {} }}{}", &tracker[..from], covers.join(", "), &tracker[to..]);
        let tracker = ["Snake-Eye", "Tenpai", "Yubel"].iter().zip(foes).fold(tracker, |t, (a, b)| t.replace(a, b));
        let own = |name: &str| kotlin_text(&source, name);
        make("hand-odds", ["Hand odds", "calculator", "odds", "HO"], (520.0, 620.0), &own("HAND_ODDS"));
        make("combo-lines", ["Combo lines", "explorer", "line", "CL"], (640.0, 640.0), &own("COMBO_LINES"));
        make("matchups", ["Matchup tracker", "tracker", "versus", "MT"], (720.0, 640.0), &tracker);
        if let Some(code) = self.arg("world-app-code") {
            let code = std::fs::read_to_string(code.replace("<repo>/", &file("").to_string_lossy())).expect("the app");
            make(which, ["Every widget", "other", "gear", "EW"], (720.0, 640.0), &code);
        }
    }

    /// The Browser's tabs, and the page the shot asks for in view.
    fn browses(&self, framed: &mut Framed) {
        framed.app.with(|w: &mut Worlds, _| {
            for id in ["b1", "b2", "b5", "b6", "b7", "b14"] {
                w.new_tab(&format!("world://boards/{id}"), false);
            }
            let run = w.activity.iter().rev().find(|e| e.run.is_some()).expect("a run").clone();
            // Which of a run's pages were pinned in one millisecond is another each time: the first was the studio's first.
            let pinned = run.run.map(|r| r.boards).unwrap_or_default();
            let boards = &mut w.open.as_mut().expect("a world").boards;
            for b in boards.iter_mut().filter(|b| pinned.contains(&b.id)) {
                b.updated = run.t - i64::from(b.id == pinned[0]);
            }
            let run = run.t;
            let page = match self.arg("world-page").unwrap_or("b2") {
                "home" => world_address::HOME.to_string(),
                "run" => WorldAddress::Run(run).format(),
                page if page.contains('/') => page.to_string(),
                board => format!("world://boards/{board}"),
            };
            w.new_tab(&page, true);
        });
    }

    /// What of the Browser's stands over the page.
    fn over_the_page(&self, framed: &mut Framed) {
        match self.arg("world-tabs") {
            Some("peek") => framed.app.with(|w: &mut Worlds, _| {
                let on = w.tabs().selected.clone();
                let board = |t: &&Tab| Some(&t.id) != on.as_ref() && matches!(t.parsed(), WorldAddress::Board(_));
                w.browser.peek = w.tabs().tabs.iter().find(board).map(|t| t.id.clone());
            }),
            Some("overview") => framed.app.with(|w: &mut Worlds, _| w.browser.overview = true),
            _ => {}
        }
    }

    /// The Library on what the shot asks it for.
    fn read(&self, framed: &mut Framed) {
        until(framed, "the catalogue", |w| w.library.ready);
        let asks = self.arg("world-library").unwrap_or_default();
        framed.app.with(|w: &mut Worlds, app| {
            if let Some(words) = asks.strip_prefix("search:") {
                w.library.search(app, words);
            } else if asks != "shelves" {
                let kind = asks.strip_prefix("kind:");
                let shelved = w.library.shelved();
                let doc = shelved.iter().find(|d| kind.is_none_or(|kind| d.kind.name() == kind));
                w.library.open(app, doc.expect("a document"), None);
            }
        });
        if asks.starts_with("search:") {
            until(framed, "the search", |w| !w.library.seeks());
        } else if asks != "shelves" {
            until(framed, "the document", |w| w.library.opened.is_some());
        }
        settle(framed);
    }

    /// An app of Ai's with its first screen up, and a few presses as the person's.
    fn used(&self, framed: &mut Framed, slug: &str, foes: &[&str]) {
        waits(framed, slug, |h| h.tree.is_some() && h.idle());
        let (deck, card) = (framed.app.builder.deck_id.clone().expect("a deck"), framed.app.builder.deck.main[0].0);
        let word = |w: &str| Element::string(w);
        let mut send = |id: &str, kind: &str, value: Element| {
            framed.app.with(|w: &mut Worlds, app| w.send_app(app, slug, (id, kind, value), YOU));
            waits(framed, slug, AppHost::idle);
        };
        match slug {
            "hand-odds" => {
                send("deck", CHANGE, word(&deck));
                send("card", CHANGE, Element::literal(card.to_string()));
                send("hand", CHANGE, Element::literal("6"));
            }
            "combo-lines" => send("deck", CHANGE, word(&deck)),
            "matchups" => {
                for (i, result) in ["won", "won", "lost", "won", "lost", "won", "lost", "won"].into_iter().enumerate() {
                    send("result", CHANGE, word(result));
                    send("opp", CHANGE, word(foes[i % 3]));
                    send("log", PRESS, Element::literal("true"));
                }
            }
            _ => {}
        }
        if self.arg("world-app-fail") == Some("true") {
            send("nope-not-a-widget", PRESS, Element::literal("true"));
        }
        settle(framed);
    }

    /// What stands over the scene (`--world-over`).
    fn stands_over(&self, framed: &mut Framed) {
        framed.app.with(|w: &mut Worlds, app| match self.arg("world-over") {
            Some("launcher") => w.desk.launcher_open = true,
            Some("tray") => {
                let now = w.now();
                w.desk.notify(world_notices::run_finished("openings.js", 4_240, 3, now, false));
                w.desk.notify(Some(world_notices::window_closed("Tide table")));
                let why = "ReferenceError: a name that is not defined, said at some length so that it goes on to a second \
                           line and past it as well";
                w.desk.notify(Some(world_notices::run_failed("hands.js", why, now)));
                w.desk.tray_open = true;
            }
            Some("new") => neue_pages::pages::world::ask_new_file(app),
            Some("rename") => neue_pages::pages::world::ask_rename(app, "lib/hands.js"),
            Some("delete") => neue_pages::pages::world::ask_delete(app, "lib/hands.js"),
            Some("switcher") => w.desk.phone_switcher = true,
            _ => {}
        });
        settle(framed);
    }

    /// Ai's turn: it ran a study in the Terminal, then writes the next file, as far as the studio's picture had it written.
    fn working(&self, framed: &mut Framed) {
        framed.app.update_settings(|s| s.world.typing = 90);
        framed.app.with(|w: &mut Worlds, app| {
            w.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("hands.js".into()));
            place(w, BuiltInApp::Terminal, (0.6, 0.6, 0.38, 0.34));
        });
        settle(framed);
        let typed = self.typed();
        // Left to its own loop, Ai's avatar goes after what is typed as it is typed.
        let rides =
            matches!(self.arg("world-avatar"), Some("caret" | "home")) || self.arg("world-status") == Some("writing");
        framed.app.with(|w: &mut Worlds, app| {
            w.write(app, "openings.js", OPENINGS, AI).expect("it is typed");
            // It has got to its window.
            w.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("openings.js".into()));
            // Its typing is on a clock of its own here, which stops where the picture was made.
            // The studio's turn is over by the time some of its pictures are made.
            if !self.in_turn() {
                w.desk.turn_since = 0;
            }
        });
        let start = framed.app.held::<Worlds>().map_or(0, Worlds::now) + 1_000_000_000;
        let mut now = start;
        while framed.app.held::<Worlds>().is_some_and(|w| w.is_typing() && w.editor_text.chars().count() < typed) {
            framed.app.with(|w: &mut Worlds, app| w.type_on(app, now));
            if rides {
                framed.dispatch_at(Input::Tick, now - start + 2_000);
                settle(framed);
            }
            now += 16;
        }
        settle(framed);
        let t: f64 = self.arg("world-avatar-t").map_or(0.3, |t| t.parse().expect("a share"));
        let (posed, status) = (self.arg("world-avatar"), self.arg("world-status"));
        opened_for(framed, status);
        // On a phone nothing of the Terminal is in sight, and the studio stands Ai where its typing had got to.
        let caret =
            (self.arg("form") == Some("phone")).then(|| self.face()).flatten().map(|[left, top, right, bottom]| {
                let (d, page) = (self.number("density", 1.0), framed.lay_out().targets("world:page")[0].1);
                let dp = |a: i32, b: i32, corner: f32| (f64::from(a + b) / 2.0 - f64::from(corner)) / f64::from(d);
                DeskPoint::new(dp(left, right, page[0]), dp(top, bottom, page[1]))
            });
        framed.app.with(|w: &mut Worlds, _| {
            let at = |w: &Worlds, app: BuiltInApp, anchor| {
                w.desk.avatar.targets.rect(Some(app.id()), anchor, None).map(|r| stand(&r, anchor, 28.0))
            };
            let home = w.desk.avatar.targets.rect(None, Anchor::Home, None);
            let home = home.map_or(DeskPoint::new(1200.0, 820.0), |r| r.center());
            let icon = at(w, BuiltInApp::Editor, Anchor::Icon).unwrap_or(home);
            let line = at(w, BuiltInApp::Terminal, Anchor::Line)
                .or_else(|| at(w, BuiltInApp::Terminal, Anchor::Title))
                .or(caret)
                .unwrap_or(icon);
            let does = |does| avatar_status::of(&does);
            let writing = does(AiDoes::Write("openings.js".into()));
            let running = does(AiDoes::Run("hands.js".into()));
            let editor = ("Writing openings.js", Some("editor"));
            let terminal = ("Running hands.js", Some("terminal"));
            match (posed, status) {
                (Some("icon"), _) => w.desk.avatar.freeze(icon, icon, 1.0, editor, writing),
                (Some("travel"), _) => w.desk.avatar.freeze(home, icon, t, editor, writing),
                (Some("terminal"), _) | (_, Some("running")) => {
                    w.desk.avatar.freeze(line, line, 1.0, terminal, running);
                }
                (_, Some("instrument")) => {
                    let study = avatar_status::instrument("openings", None);
                    let study = does(AiDoes::Tool("openings".into(), Some(study)));
                    w.desk.avatar.freeze(line, line, 1.0, ("Running openings", Some("terminal")), study);
                }
                (_, Some(ended @ ("pleased" | "worried"))) => {
                    let (now, wrong) = (w.now() + 60_000, "ReferenceError: starters is not defined (hands.js#12)");
                    if ended == "pleased" {
                        w.desk.ran("hands.js", Ok(()), 1_240, 1, now, AI);
                    } else {
                        w.desk.ran("hands.js", Err(wrong), 80, 0, now, AI);
                    }
                    w.desk.avatar.freeze(line, line, 1.0, terminal, running);
                }
                (_, Some("reading")) => {
                    let body = at(w, BuiltInApp::Library, Anchor::Body).unwrap_or(icon);
                    let reads = does(AiDoes::Read(BuiltInApp::Library.app(), "Pond guide".into()));
                    w.desk.avatar.freeze(body, body, 1.0, ("Reading Pond guide", Some("library")), reads);
                }
                (_, Some("thinking")) => {
                    let title = at(w, BuiltInApp::Editor, Anchor::Title).unwrap_or(icon);
                    w.talk.now = AiNow { running: true, ..AiNow::default() };
                    w.desk.avatar.freeze(title, title, 1.0, editor, writing);
                }
                (_, Some("waiting")) => {
                    let thoughts = BuiltInApp::Thoughts;
                    let asks =
                        at(w, thoughts, Anchor::Composer).or_else(|| at(w, thoughts, Anchor::Title)).unwrap_or(icon);
                    w.talk.now = AiNow { running: true, asking: true, ..AiNow::default() };
                    let says = ("Waiting on you", Some("thoughts"));
                    w.desk.avatar.freeze(asks, asks, 1.0, says, Some(avatar_status::waiting()));
                }
                _ => {}
            }
        });
        if status.is_some() {
            looks(framed);
        }
        if status == Some("waiting") {
            breathed(framed);
        }
    }

    /// How many letters of its file Ai had typed when the studio's picture was made; all of them before it is made.
    fn typed(&self) -> usize {
        let read = self.studio(&self.name).map(|_| {
            super::semantics_at(&super::decks::folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name)))
        });
        let says = |r: &super::Read| r.0 == "EditableText" && OPENINGS.starts_with(r.1.as_str()) && !r.1.is_empty();
        let read = read.and_then(|all| all.into_iter().find(says));
        read.map_or(usize::MAX, |r| r.1.chars().count())
    }

    /// Whether the studio's clock says how long Ai's turn has lasted.
    fn in_turn(&self) -> bool {
        let file = super::decks::folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name));
        self.studio(&self.name).is_none()
            || super::semantics_at(&file).iter().any(|r| r.0 == "Text" && r.1.contains(" \u{b7} 0:"))
    }

    /// Where the Browser says when something was, or how long it took, which is another each time, with room for a longer one;
    /// and the body of a page whose words are not set here as they are there.
    pub(super) fn pages(&self) -> Vec<[i32; 4]> {
        if self.arg("world-app") != Some("browser") || self.studio(&self.name).is_none() {
            return Vec::new();
        }
        let file = super::decks::folder_of("world").join(format!("{}.semantics.jsonl", self.name));
        let (width, height) = (self.number("width", 1920.0) as i32, self.number("height", 1080.0) as i32);
        let timed = |words: &str| {
            let figures = |s: &[u8]| s.iter().all(u8::is_ascii_digit);
            words.ends_with(" ms")
                || words.as_bytes().windows(5).any(|w| w[2] == b':' && figures(&w[..2]) && figures(&w[3..]))
        };
        let read = super::semantics_at(&file).into_iter().filter(|r| r.0 == "Text" && timed(&r.1));
        let mut aside: Vec<[i32; 4]> = read
            .map(|r| {
                let [left, top, right, foot] = super::covering(r.2);
                [(left - 2).max(0), (top - 2).max(0), (right + 24).min(width), (foot + 2).min(height)]
            })
            .collect();
        if self.arg("world-page") == Some("run") {
            // Its address is when it ran.
            let read = super::semantics_at(&file).into_iter();
            aside.extend(read.filter(|r| r.1.starts_with("world://runs/")).map(|r| super::covering(r.2)));
        }
        // A tile of the pictures of every tab is a page of words, and another of cards.
        aside.extend(match self.name.as_str() {
            "tabs-all" | "tabs-all-dark" => {
                // And the slivers of a row cut at the foot of a page of a table, and a word of two letters a quarter its size.
                vec![
                    [262, 488, 508, 628],
                    [1018, 756, 1264, 896],
                    [262, 616, 1000, 624],
                    [262, 882, 1012, 890],
                    [46, 517, 58, 529],
                    [1306, 517, 1318, 529],
                ]
            }
            // An icon's name lies under what says when a page was made.
            "tabs-all-tablet" => vec![[648, 1080, 1140, 1370], [150, 1018, 314, 1068]],
            "page-run" => vec![[118, 216, 194, 240]],
            // A card's picture made smaller, a pixel of its edge the other way: judged with its board alone.
            "board-5" | "board-5-dark" => vec![[150, 690, 210, 764]],
            // The same of one card each.
            "board-10" => vec![[186, 440, 258, 548]],
            "board-11" => vec![[94, 588, 144, 640]],
            "board-12" => vec![[69, 440, 109, 479]],
            // Kotlin has a small picture of the card before its name in the World's words, and this app has none yet: the two lines
            // that name one.
            "board-14" => vec![[34, 334, 562, 382]],
            _ => Vec::new(),
        });
        // The words on the picture a script saved are Java's own font's: judged with its board alone.
        if let Some("b13" | "b16" | "files/out/hands.png") = self.arg("world-page") {
            let foot = (if self.arg("form") == Some("phone") { 104.0 } else { 44.0 }) * self.number("density", 1.0);
            let top = aside.iter().filter(|a| a[1] < height / 3).map(|a| a[3]).max().unwrap_or(height / 5 + 20);
            aside.push([0, top, width, height - foot as i32]);
        }
        aside
    }

    /// Where the studio has Ai's face, which comes with Ai (R7.8), with the room its frame may differ by.
    pub fn face(&self) -> Option<[i32; 4]> {
        self.studio(&self.name)?;
        let file = super::decks::folder_of(&self.page).join(format!("{}.semantics.jsonl", self.name));
        let face =
            super::semantics_at(&file).into_iter().find(|r| r.0 == "ContentDescription" && r.1.starts_with("Ai"))?;
        let [left, top, right, bottom] = super::covering(face.2);
        // On its icon it stands over a part of the app's name.
        let on_icon = left < 80 && (120..200).contains(&top);
        Some(if on_icon {
            [left - 25, top - 6, right + 10, bottom + 15]
        } else {
            [left - 3, top - 3, right + 3, bottom + 3]
        })
    }
}

/// Heard until `ok` of the worlds.
fn until(framed: &mut Framed, what: &str, ok: impl Fn(&Worlds) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !framed.app.held::<Worlds>().is_some_and(&ok) {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(1));
        framed.dispatch(Input::Tick);
    }
}

/// `MADE_UP_DAY`: 1 December 2026, noon.
const MADE_UP_DAY: u64 = 1_796_126_400_000;

/// `seedLibrary`: what Ai knows about the builder's deck and itself.
fn knows(root: &DataRoot, deck: &str, name: &str, files: bool) {
    let put = |path: &str, text: &str| {
        let path = format!("ai/{path}");
        if let Some((folder, _)) = path.rsplit_once('/') {
            root.create_dir(folder).expect("a folder");
        }
        root.write(&path, text.as_bytes()).expect("written");
        let file = std::fs::File::options().write(true).open(root.file_path(&path).expect("inside")).expect("there");
        file.set_modified(UNIX_EPOCH + Duration::from_millis(MADE_UP_DAY)).expect("dated");
    };
    let mut guide = format!(
        "# How {name} plays\n\nThe deck wins by ending turn one on two interruptions, and by keeping one card that starts the \
         engine through a hand trap.\n\n## Openings\n\nA hand with one starter goes first comfortably. The deck opens a starter \
         in **63 %** of hands (100,000 seeded hands, openings instrument).\n\n- Lead with the starter that searches; hold the \
         one that summons for after Reed Warden.\n- Two starters is a hand to extend, not to over-commit with.\n\n## Going \
         second\n\nBreak the board before you build one. Count their interruptions before the first Normal Summon.\n\n"
    );
    for i in 0..40 {
        guide += &format!(
            "### Note {}\n\nA line from Fine Tuning: when the opponent holds the Kiln Star, stop at four summons and pass with \
             the backup set. Seen in practice game {}.\n\n",
            i + 1,
            i + 3
        );
    }
    put(&format!("guides/{deck}.md"), &guide);
    let notes = "# Notes\n\n- Side out the second copy of the slow starter against Marsh.\n- the player prefers going first in \
                 the mirror.\n";
    put(&format!("decks/{deck}.md"), notes);
    let lessons = "# Lessons\n\n- Seed every simulation and print the seed.\n- Check a simulation against the exact odds \
                   before believing it.\n";
    put("MEMORY.md", lessons);
    put("USER.md", "# About the player\n\nPlays at locals weekly; likes to see the numbers behind a choice.\n");
    let at = MADE_UP_DAY - 86_400_000;
    let report = format!(
        r#"[{{"deckId":"{deck}","deckName":"{name}","at":{at},"mode":"fine-tuning","intensity":"deep","summary":"Taught the main line and its backups.","learned":["The hub card carries every line"],"insights":["Going second wants a board breaker"],"understanding":72,"playing":58,"mirror":40,"why":"Knows the lines; has not played the mirror yet.","startedAt":{}}}]"#,
        at - 1_800_000
    );
    let report = session_report::write(&session_report::read(Some(&report))).expect("written");
    put(&format!("reports/{deck}.json"), &report);
    if files {
        for (file, path) in
            [("evidence", format!("evidence/{deck}.json")), ("book", format!("guides/{deck}.book.json"))]
        {
            let from = super::decks::folder_of("world").join(format!("{file}.json"));
            put(&path, &std::fs::read_to_string(from).expect("the fixture"));
        }
    }
}

/// The notice that is up has only just come, however long a machine takes over the scene.
fn stands(framed: &mut Framed) {
    framed.app.with(|w: &mut Worlds, _| w.desk.notices.toast_since = w.now());
}

/// Heard until `ok` of the app's live window.
fn waits(framed: &mut Framed, slug: &str, ok: impl Fn(&AppHost) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !framed.app.held::<Worlds>().and_then(|w| w.apps.live(slug)).is_some_and(&ok) {
        assert!(Instant::now() < end, "{slug} never answered");
        std::thread::sleep(Duration::from_millis(2));
        stands(framed);
        framed.dispatch(Input::Tick);
    }
}

/// Where the studio's own apps are written.
const STUDIO: &str = "app/studio/src/jvmMain/kotlin/com/kaiharimoto/mastertool/studio/WorldAppsStudio.kt";

/// The text Kotlin keeps in `name`, between its three quotes.
fn kotlin_text(source: &str, name: &str) -> String {
    let from = source.split_once(&format!("val {name} = \"\"\"\n")).expect("there").1;
    from.split_once("\"\"\"").expect("its end").0.to_string()
}

/// `seedLibrary`'s two combos of the builder's deck.
fn combos(root: &DataRoot, deck: &str, names: &[String]) {
    let [a, b, c] = [&names[0], &names[1], &names[2]];
    let combo = |id: &str, name: String, needs: &str, steps: Vec<String>| Combo {
        id: id.to_string(),
        name,
        deck_id: Some(deck.to_string()),
        needs: vec![needs.to_string()],
        steps,
        notes: String::new(),
        created: 0,
    };
    let steps = vec![
        format!("Normal Summon {a}"),
        format!("{a} searches {b}"),
        format!("Special Summon {b}"),
        "Link into the boss".into(),
        format!("Set {c}"),
    ];
    let alone = vec![format!("Activate {b}"), format!("Add {c}"), "Set two".into()];
    let book = ComboBook {
        combos: vec![
            combo("c1", format!("{a} into the end board"), a, steps),
            combo("c2", format!("{b} alone"), b, alone),
        ],
        version: 1,
    };
    let path = format!("duel/{}", book::path(deck));
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    root.write(&path, book.encode().as_bytes()).expect("kept");
}

/// `picture`: what a script had saved, the studio's without the words it says on it.
pub fn picture() -> neue_specimen::picture::Picture {
    let mut out = neue_specimen::picture::Picture::new(640, 400, vec![255; 640 * 400 * 4]).expect("a picture");
    let mut fill = |[left, top, right, foot]: [u32; 4], colour: [u8; 3]| {
        (top..foot).for_each(|y| (left..right).for_each(|x| out.set_rgb(x, y, colour)));
    };
    fill([60, 340, 601, 341], [40; 3]);
    fill([60, 40, 61, 341], [40; 3]);
    for (i, value) in [36, 41, 17, 5, 1].into_iter().enumerate() {
        let left = 90 + i as u32 * 100;
        fill([left, 340 - value * 7, left + 60, 340], [70, 110, 180]);
    }
    out
}

/// A conversation in `mode`: `turns`, or with none the studio's in Thoughts about the world called `title`, its own words.
fn conversation(title: &str, mode: &str, turns: Vec<ChatTurn>) -> AiSession {
    let said = turns;
    let turns = format!(
        r#"[{{"role":"USER","parts":[{{"type":"text","text":"In Ai World, in the world “{title}”: study my deck's openings."}}]}},
        {{"role":"ASSISTANT","parts":[
          {{"type":"reasoning","text":"The question is how often a hand has a starter, and how often that starter survives a hand trap. A seeded simulation answers the first; the engine map answers which cards the second depends on."}},
          {{"type":"text","text":"I'll count first, then map who finds whom."}},
          {{"type":"tool_use","id":"s1","name":"world_write","input":{{"path":"openings.js"}}}},
          {{"type":"tool_use","id":"s2","name":"world_run","input":{{"path":"openings.js"}}}}]}},
        {{"role":"USER","parts":[
          {{"type":"tool_result","id":"s1","name":"world_write","content":"{{}}","summary":"Wrote openings.js (19 lines)"}},
          {{"type":"tool_result","id":"s2","name":"world_run","content":"{{}}","summary":"Ran openings.js · 412 ms · opens 63.4%"}}]}},
        {{"role":"ASSISTANT","parts":[
          {{"type":"reasoning","text":"63% is fine but the two-starter rate is low. The engine map should show whether the hub carries every line."}},
          {{"type":"tool_use","id":"s3","name":"world_show","input":{{"id":"b5"}}}},
          {{"type":"tool_use","id":"s4","name":"world_app","input":{{"slug":"hand-odds"}}}}]}},
        {{"role":"USER","parts":[
          {{"type":"tool_result","id":"s3","name":"world_show","content":"{{}}","summary":"Pinned “Who finds whom”"}},
          {{"type":"tool_result","id":"s4","name":"world_app","content":"{{}}","summary":"Made Hand odds"}}]}},
        {{"role":"ASSISTANT","parts":[{{"type":"text","text":"**63 %** of hands open a starter. The web shows one card every line passes through: see *Who finds whom*. I made **Hand odds** for you to try other cards."}}]}}]"#
    );
    let text = format!(r#"{{"id":"studio-world-thoughts","title":"Openings","mode":"{mode}","turns":{turns}}}"#);
    let text = neue_core::json::parse(&text).expect("json");
    let mut session: AiSession = kotlinx::from_tree(&text, &SESSION_JSON).expect("a conversation");
    if !said.is_empty() {
        session.turns = said;
    }
    session
}
