//! The World as `WorldStudio.kt` and `DeskStudio.kt` seed it for the studio's pictures: a world with a board of every kind,
//! files, a run's lines, and the desktop's own scenes on it.

use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status;
use neue_core::world::desk::avatar_target::{Anchor, stand};
use neue_core::world::desk::desk_model::{DeskOp, Edge};
use neue_core::world::desk::geometry::DeskPoint;
use neue_core::world::desk::world_notices;
use neue_core::kotlin::random::Random;
use neue_core::world::world::{Board, SCOPE_DECK, World, YOU, slot};
use neue_core::world::world_show;
use neue_pages::shell::{App, PageId};
use neue_pages::world::{LineKind, TermLine, Worlds};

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
        13 => format!("## Openings\n\n- [[{}]] is the best single card: it starts every line.", n(0)),
        14 => "{}".into(),
        _ => r#"{"type":"bar""#.into(),
    };
    let text = (0..14).fold(text, |text, i| text.replace(&format!("@{i}@"), &n(i).replace('\\', "\\\\").replace('"', "\\\"")));
    let text = text.replace("@field@", r#""Us","Pond","Marsh","Kiln","Reed""#);
    // As a run pins it: written again as it was read.
    let (kind, _) = BOARDS[i];
    world_show::parse(kind, &text).map_or(text, |(_, payload)| payload)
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
        for ((kind, title), i) in BOARDS.iter().zip(0..) {
            let (x, y) = slot(i);
            let mut board = Board::new(&format!("b{}", i + 1));
            (board.kind, board.title, board.x, board.y) = ((*kind).into(), (*title).into(), x, y);
            board.payload = payload(i as usize, &names);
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
    });
}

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

fn open(w: &mut Worlds, app: BuiltInApp) {
    let at = w.now();
    w.desk.apply(&DeskOp::Open { app: app.app(), at, by: YOU.into(), behind: false, size: None });
}

impl Shot {
    /// `studioWorld`, before the page is turned to.
    pub(super) fn world_seeded(&self, app: &mut App) {
        if let Some(world) = self.arg("world") {
            seed(app, world == "fresh");
        }
    }

    /// `studioDesk`: the desktop's scene.
    pub(super) fn on_the_desk(&self, framed: &mut Framed) {
        let Some(scene) = self.arg("world-desk") else { return };
        if self.arg("page") == Some("world") {
            framed.app.go(PageId::World, None);
        }
        settle(framed);
        framed.app.with(|w: &mut Worlds, _| match scene {
            "several" | "launcher" | "switcher" | "notices" => {
                for (app, at) in [
                    (BuiltInApp::Files, (0.09, 0.03, 0.2, 0.6)),
                    (BuiltInApp::Thoughts, (0.7, 0.04, 0.28, 0.88)),
                    (BuiltInApp::Terminal, (0.3, 0.6, 0.5, 0.36)),
                    (BuiltInApp::Editor, (0.16, 0.06, 0.5, 0.62)),
                ] {
                    open(w, app);
                    place(w, app, at);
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
    }

    /// Ai's turn: it ran a study in the Terminal, then writes the next file.
    fn working(&self, framed: &mut Framed) {
        framed.app.update_settings(|s| s.world.typing = 0);
        framed.app.with(|w: &mut Worlds, app| {
            w.arrive_now(app, &BuiltInApp::Terminal.app(), &AiDoes::Run("hands.js".into()));
            place(w, BuiltInApp::Terminal, (0.6, 0.6, 0.38, 0.34));
            w.arrive_now(app, &BuiltInApp::Editor.app(), &AiDoes::Write("openings.js".into()));
            w.editor_text = OPENINGS.into();
        });
        settle(framed);
        let t: f64 = self.arg("world-avatar-t").map_or(0.3, |t| t.parse().expect("a share"));
        let (posed, status) = (self.arg("world-avatar"), self.arg("world-status"));
        framed.app.with(|w: &mut Worlds, _| {
            let targets = &w.desk.avatar.targets;
            let at = |app: BuiltInApp, anchor| {
                targets.rect(Some(app.id()), anchor, None).map(|r| stand(&r, anchor, 28.0))
            };
            let home = targets.rect(None, Anchor::Home, None).map_or(DeskPoint::new(1200.0, 820.0), |r| r.center());
            let icon = at(BuiltInApp::Editor, Anchor::Icon).unwrap_or(home);
            let line = at(BuiltInApp::Terminal, Anchor::Line).unwrap_or(icon);
            let writing = avatar_status::of(&AiDoes::Write("openings.js".into()));
            let running = avatar_status::of(&AiDoes::Run("hands.js".into()));
            let editor = ("Writing openings.js", Some("editor"));
            let terminal = ("Running hands.js", Some("terminal"));
            let avatar = &mut w.desk.avatar;
            match (posed, status) {
                (Some("icon"), _) => avatar.freeze(icon, icon, 1.0, editor, writing),
                (Some("travel"), _) => avatar.freeze(home, icon, t, editor, writing),
                (Some("terminal"), _) | (_, Some("running")) => avatar.freeze(line, line, 1.0, terminal, running),
                _ => {}
            }
        });
    }
}
