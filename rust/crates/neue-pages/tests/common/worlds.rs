//! The World as `WorldStudio.kt` and `DeskStudio.kt` seed it for the studio's pictures: a world with a board of every kind,
//! files, a run's lines, and the desktop's own scenes on it.

use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::avatar_pilot::AiDoes;
use neue_core::world::desk::avatar_status;
use neue_core::world::desk::avatar_target::{Anchor, stand};
use neue_core::world::desk::desk_model::{DeskOp, Edge};
use neue_core::world::desk::geometry::DeskPoint;
use neue_core::world::desk::world_notices;
use neue_core::world::world::{Board, SCOPE_DECK, World, YOU, slot};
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

/// `studioWorld`: a world put on the page at once.
pub fn seed(app: &mut App, fresh: bool) {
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
