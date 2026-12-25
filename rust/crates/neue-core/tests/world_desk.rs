//! `:core`'s tests of the World's desktop, transcribed whole: `DeskTest`, `DeskTidyTest`, `DeskCodecTest`, `DeskGridTest`,
//! `DeskPlacerTest`, `FocusPolicyTest`, `BrowserTabsTest`, `TabStripTest`, `TabTitlesTest`, `SnapZonesTest`,
//! `WorldAddressTest` and `PageLeadTest`.
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::kotlin::random::Random;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::browser_tabs::{BrowserTabs, MAX_HISTORY, MAX_TABS, Opening};
use neue_core::world::desk::desk_model::{
    Desk, DeskOp, DeskWindow, Direction, Edge, IconCell, MAX_WINDOWS, WindowMode,
};
use neue_core::world::desk::desk_placer::{CASCADE, INSET, MIN, SLOTS};
use neue_core::world::desk::focus_policy::{FocusDecision, PersonState, QUIET_MS, decide};
use neue_core::world::desk::geometry::{DeskArea, DeskPoint, DeskRect, DeskSize};
use neue_core::world::desk::snap_zones::{self, Snap};
use neue_core::world::desk::tab_strip::{self, Fit, LIST_W, MAX_W, MIN_W, NEW_W};
use neue_core::world::desk::tab_titles::{self, FLOOR};
use neue_core::world::desk::world_address::{self, HOME, WorldAddress};
use neue_core::world::desk::{desk_codec, desk_grid, desk_placer, desk_reducer, desk_tidy, page_lead, world_home};
use neue_core::world::world::{AI, Board, EventKind, RunRecord, World, WorldEvent, YOU};
use neue_core::world::world_limits::{self, Collector, READ_PAGE, WorldPage};
use neue_core::world::world_show;

const AREA: DeskArea = DeskArea::LAPTOP;

fn made(slug: &str) -> AppRef {
    AppRef::Made(slug.to_string())
}

fn open(app: AppRef, at: i64) -> DeskOp {
    DeskOp::Open { app, at, by: YOU.to_string(), behind: false, size: None }
}

fn built(app: BuiltInApp, at: i64) -> DeskOp {
    open(app.app(), at)
}

fn arrive(app: AppRef, decision: FocusDecision, at: i64) -> DeskOp {
    DeskOp::Arrive { app, decision, at, size: None }
}

fn focus(app: &str, at: i64) -> DeskOp {
    DeskOp::Focus { app: app.to_string(), at, person: true }
}

fn keep(app: &str) -> DeskOp {
    DeskOp::Keep { app: app.to_string(), kept: true }
}

fn close(app: &str) -> DeskOp {
    DeskOp::Close { app: app.to_string(), person: true }
}

fn minimise(app: &str) -> DeskOp {
    DeskOp::Minimise(app.to_string())
}

fn icon(app: &str, col: i32, row: i32) -> DeskOp {
    DeskOp::MoveIcon { app: app.to_string(), col, row }
}

fn drag_start(app: &str, pointer: DeskPoint, at: i64) -> DeskOp {
    DeskOp::DragStart { app: app.to_string(), pointer, at }
}

fn drag_end(app: &str, x: f64, y: f64) -> DeskOp {
    DeskOp::DragEnd { app: app.to_string(), pointer: DeskPoint::new(x, y) }
}

fn snap_key(direction: Direction, at: i64) -> DeskOp {
    DeskOp::SnapKey { app: "editor".to_string(), direction, at }
}

fn on(d: &Desk, op: &DeskOp, area: &DeskArea) -> Desk {
    desk_reducer::step(d, op, area).expect("a step").desk
}

/// Each step in turn on the laptop's desk.
fn done(d: Desk, ops: &[DeskOp]) -> Desk {
    ops.iter().fold(d, |d, op| on(&d, op, &AREA))
}

fn window<'d>(d: &'d Desk, app: &str) -> &'d DeskWindow {
    d.window(app).expect("a window")
}

fn rect(d: &Desk, app: &str) -> DeskRect {
    window(d, app).rect(&AREA).expect("a frame")
}

fn apps(d: &Desk) -> Vec<&str> {
    d.windows.iter().map(|w| w.app.as_str()).collect()
}

/// The rules every desk keeps, whatever was done to it.
fn holds(d: &Desk) {
    if let Some(front) = &d.front {
        assert!(!window(d, front).minimised, "a minimised window is never in front");
        assert_eq!(Some(front), d.visible().last().map(|w| &w.app), "the front window is on top");
    }
    assert!(d.windows.len() <= MAX_WINDOWS);
    let mut once = apps(d);
    once.sort_unstable();
    once.dedup();
    assert_eq!(d.windows.len(), once.len(), "one window an app");
}

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} is not {b}");
}

// ---- DeskTest ----

#[test]
fn a_fresh_desktop_has_no_windows() {
    let d = desk_codec::decode(None);
    assert!(d.windows.is_empty());
    assert_eq!(d.front, None);
}

#[test]
fn opening_puts_it_in_front_and_opening_again_brings_it_forward() {
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2)]);
    holds(&d);
    assert_eq!(d.front.as_deref(), Some("editor"));
    let d = done(d, &[built(BuiltInApp::Files, 3)]);
    assert_eq!(d.front.as_deref(), Some("files"));
    assert_eq!(d.windows.len(), 2);
    holds(&d);
}

#[test]
fn a_press_brings_a_window_forward_and_the_desktop_leaves_none_in_front() {
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2), focus("files", 3)]);
    assert_eq!(d.front.as_deref(), Some("files"));
    assert!(window(&d, "files").touched);
    let d = done(d, &[DeskOp::Unfocus]);
    assert_eq!(d.front, None);
    holds(&d);
}

#[test]
fn minimising_the_front_window_hands_the_front_on() {
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2), minimise("editor")]);
    holds(&d);
    assert_eq!(d.front.as_deref(), Some("files"));
    assert!(window(&d, "editor").minimised);
    // A press cannot bring a minimised window forward; opening it again restores it.
    assert_eq!(on(&d, &focus("editor", 3), &AREA).front.as_deref(), Some("files"));
    let d = done(d, &[built(BuiltInApp::Editor, 4)]);
    assert!(!window(&d, "editor").minimised);
    assert_eq!(d.front.as_deref(), Some("editor"));
    let d = done(d, &[minimise("editor"), minimise("files")]);
    assert_eq!(d.front, None);
    holds(&d);
}

#[test]
fn a_drag_moves_the_window_by_the_hands_distance() {
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1)]);
    let before = rect(&d, "files");
    let drag = DeskOp::Drag { app: "files".to_string(), dx: 40.0, dy: 25.0 };
    let after = rect(&done(d, &[drag_start("files", before.center(), 2), drag]), "files");
    near(before.x + 40.0, after.x);
    near(before.y + 25.0, after.y);
    near(before.w, after.w);
}

#[test]
fn a_drag_never_loses_the_title_bar() {
    let drag = |by: f64| DeskOp::Drag { app: "files".to_string(), dx: by, dy: by };
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1), drag(10_000.0)]);
    let r = rect(&d, "files");
    assert!(r.x < AREA.full.right());
    assert!(r.y < AREA.full.bottom() - 16.0);
    let r = rect(&done(d, &[drag(-20_000.0)]), "files");
    assert!(r.right() > AREA.full.x);
    assert!(r.y >= AREA.full.y);
}

#[test]
fn letting_go_at_an_edge_snaps_and_a_drag_off_restores_the_frame_it_came_from() {
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1)]);
    let normal = rect(&d, "editor");
    let d = done(d, &[drag_end("editor", AREA.full.x + 2.0, 300.0)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Snapped);
    assert_eq!(rect(&d, "editor"), snap_zones::frame(Snap::Left, &AREA.full));
    // Off the snap: its own size again, under the hand.
    let d = done(d, &[drag_start("editor", DeskPoint::new(200.0, 10.0), 2)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Normal);
    let back = rect(&d, "editor");
    near(normal.w, back.w);
    near(normal.h, back.h);
    assert!(back.contains(DeskPoint::new(200.0, 11.0)));
}

#[test]
fn the_top_edge_maximises_and_a_corner_quarters() {
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1), drag_end("editor", 600.0, AREA.full.y + 3.0)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Maximised);
    assert_eq!(rect(&d, "editor"), AREA.full);
    let corner = drag_end("editor", AREA.full.right() - 1.0, AREA.full.bottom() - 1.0);
    let d = done(d, &[drag_start("editor", DeskPoint::new(600.0, 10.0), 2), corner]);
    assert_eq!(window(&d, "editor").snap, Some(Snap::BottomRight));
    assert_eq!(rect(&d, "editor"), snap_zones::frame(Snap::BottomRight, &AREA.full));
}

#[test]
fn resizing_holds_the_smallest_window() {
    let resize =
        |edge: &str, dx: f64, dy: f64| DeskOp::Resize { app: "editor".to_string(), edge: Edge::of(edge), dx, dy };
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1), resize("BOTTOM_RIGHT", -5_000.0, -5_000.0)]);
    let r = rect(&d, "editor");
    near(MIN.w, r.w);
    near(MIN.h, r.h);
    let wider = rect(&done(d, &[resize("LEFT", -50.0, 0.0)]), "editor");
    near(r.x - 50.0, wider.x);
    near(r.right(), wider.right());
}

#[test]
fn maximise_toggles_and_remembers_the_frame() {
    let toggle = |at| DeskOp::ToggleMaximise { app: "editor".to_string(), at };
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1)]);
    let normal = rect(&d, "editor");
    let d = done(d, &[toggle(2)]);
    assert_eq!(rect(&d, "editor"), AREA.full);
    assert_eq!(rect(&done(d, &[toggle(3)]), "editor"), normal);
}

#[test]
fn the_snap_keys_do_what_the_table_says() {
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1), snap_key(Direction::Left, 2)]);
    assert_eq!(window(&d, "editor").snap, Some(Snap::Left));
    let d = done(d, &[snap_key(Direction::Right, 3)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Normal, "from the left half, right restores");
    let d = done(d, &[snap_key(Direction::Up, 4)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Maximised);
    let d = done(d, &[snap_key(Direction::Down, 5)]);
    assert_eq!(window(&d, "editor").mode, WindowMode::Normal);
    let d = done(d, &[snap_key(Direction::Down, 6)]);
    assert!(window(&d, "editor").minimised);
    holds(&d);
}

#[test]
fn closing_hands_the_front_on_and_is_remembered_during_a_turn() {
    let two = [built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2), DeskOp::TurnStart, close("editor")];
    let d = done(Desk::default(), &two);
    assert_eq!(d.front.as_deref(), Some("files"));
    assert!(d.closed_this_turn.iter().any(|a| a == "editor"));
    holds(&d);
    // Outside a turn a close is not remembered.
    let e = done(Desk::default(), &[built(BuiltInApp::Editor, 1), close("editor")]);
    assert!(e.closed_this_turn.is_empty());
}

#[test]
fn twelve_windows_at_most_and_the_thirteenth_closes_the_least_recently_used() {
    // The eight built-ins, and Ai's apps to twelve.
    let more = (1..=12 - BuiltInApp::ENTRIES.len()).map(|i| made(&format!("a{i}")));
    let all = BuiltInApp::ENTRIES.iter().map(|a| a.app()).chain(more);
    let mut d = Desk::default();
    for (at, app) in (10..).zip(all) {
        d = on(&d, &open(app, at), &AREA);
    }
    assert_eq!(d.windows.len(), 12);
    let d = done(d, &[keep("files")]);
    let step = desk_reducer::step(&d, &open(made("a6"), 100), &AREA).expect("a step");
    holds(&step.desk);
    assert_eq!(step.desk.windows.len(), 12);
    // Files is the oldest but kept: the editor, next oldest, goes.
    assert_eq!(step.evicted, ["editor"]);
    assert!(step.desk.is_open("files"));
}

#[test]
fn at_most_eight_of_ais_apps_are_open() {
    let ops: Vec<DeskOp> = (1..=8).map(|i| open(made(&format!("app{i}")), i)).collect();
    let d = done(Desk::default(), &ops);
    let step = desk_reducer::step(&d, &open(made("app9"), 50), &AREA).expect("a step");
    assert_eq!(step.evicted, ["app:app1"]);
    let ais = step.desk.windows.iter().filter(|w| matches!(w.app_ref(), Some(AppRef::Made(_)))).count();
    assert_eq!(ais, 8);
}

#[test]
fn the_switcher_steps_through_the_most_recent() {
    let cycle = |at| DeskOp::Cycle { forward: true, at };
    let three = [built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2), built(BuiltInApp::Terminal, 3), cycle(4)];
    let d = done(Desk::default(), &three);
    assert_eq!(d.front.as_deref(), Some("editor"));
    let d = done(d, &[cycle(5)]);
    assert_eq!(d.front.as_deref(), Some("terminal"), "one press each way swaps the two most recent");
    holds(&done(d, &[minimise("terminal"), cycle(6)]));
}

#[test]
fn show_desktop_and_put_away() {
    let d = done(Desk::default(), &[built(BuiltInApp::Files, 1), built(BuiltInApp::Editor, 2), keep("files")]);
    let shown = on(&d, &DeskOp::MinimiseAll, &AREA);
    assert_eq!(shown.front, None);
    assert!(shown.windows.iter().all(|w| w.minimised));
    let d = done(d, &[DeskOp::PutAway]);
    assert_eq!(apps(&d), ["files"]);
    holds(&d);
}

#[test]
fn an_arrival_behind_opens_under_the_front_window() {
    let d = done(
        Desk::default(),
        &[built(BuiltInApp::Files, 1), DeskOp::TurnStart, arrive(BuiltInApp::Terminal.app(), FocusDecision::Behind, 3)],
    );
    assert_eq!(d.front.as_deref(), Some("files"));
    assert_eq!(apps(&d), ["terminal", "files"]);
    assert_eq!(d.ai.as_deref(), Some("terminal"));
    assert_eq!(window(&d, "terminal").by, AI);
    assert!(!window(&d, "terminal").touched);
    let d = done(d, &[arrive(BuiltInApp::Editor.app(), FocusDecision::Mark, 4)]);
    assert!(!d.is_open("editor"), "a mark opens nothing");
    assert_eq!(d.ai.as_deref(), Some("editor"));
    let d = done(d, &[arrive(BuiltInApp::Editor.app(), FocusDecision::Raise, 5)]);
    assert_eq!(d.front.as_deref(), Some("editor"));
    holds(&d);
}

#[test]
fn icons_move_to_cells_and_swap() {
    let d = done(Desk::default(), &[icon("files", 0, 0), icon("editor", 0, 1), icon("files", 0, 1)]);
    let of = |app: &str| d.icons.iter().find(|i| i.app == app).cloned();
    let cell = |app: &str, col, row| Some(IconCell { app: app.to_string(), col, row });
    assert_eq!(of("files"), cell("files", 0, 1));
    assert_eq!(of("editor"), cell("editor", 0, 0));
}

#[test]
fn a_random_walk_keeps_every_rule() {
    const EDGES: [&str; 8] = ["LEFT", "TOP", "RIGHT", "BOTTOM", "TOP_LEFT", "TOP_RIGHT", "BOTTOM_LEFT", "BOTTOM_RIGHT"];
    let mut rnd = Random::new(7);
    let all: Vec<AppRef> =
        BuiltInApp::ENTRIES.iter().map(|a| a.app()).chain((1..=10).map(|i| made(&format!("m{i}")))).collect();
    let mut d = Desk::default();
    for t in 0..3_000 {
        let mut pick = |n: i32| usize::try_from(rnd.next_int_until(n)).expect("a pick");
        let a = all[pick(18)].clone();
        let app = a.key();
        let op = match pick(14) {
            0..=2 => {
                let by = if pick(2) == 0 { AI } else { YOU };
                DeskOp::Open { app: a, at: t, by: by.to_string(), behind: pick(4) == 0, size: None }
            }
            3 => focus(&app, t),
            4 => minimise(&app),
            5 => close(&app),
            6 => DeskOp::ToggleMaximise { app, at: t },
            7 => drag_end(&app, rnd.next_double() * 1400.0, rnd.next_double() * 700.0),
            8 => DeskOp::Cycle { forward: pick(2) == 0, at: t },
            9 => DeskOp::Unfocus,
            10 => arrive(a, [FocusDecision::Raise, FocusDecision::Behind, FocusDecision::Mark][pick(3)], t),
            11 if pick(2) == 0 => DeskOp::TurnStart,
            11 => DeskOp::TurnEnd,
            12 => {
                let ways = [Direction::Up, Direction::Left, Direction::Right, Direction::Down];
                DeskOp::SnapKey { app, direction: ways[pick(4)], at: t }
            }
            _ => {
                let edge = Edge::of(EDGES[pick(8)]);
                let (dx, dy) = (rnd.next_double() * 400.0 - 200.0, rnd.next_double() * 400.0 - 200.0);
                DeskOp::Resize { app, edge, dx, dy }
            }
        };
        d = on(&d, &op, &AREA);
        holds(&d);
        for w in &d.windows {
            let r = w.rect(&AREA).expect("a frame");
            let whole = r.w >= MIN.w - 1e-6 && r.h >= MIN.h * 0.99 - 1e-6;
            assert!(whole || w.mode != WindowMode::Normal, "{w:?} is too small: {r:?}");
        }
    }
}

// ---- DeskTidyTest ----

fn ai(app: AppRef, at: i64) -> DeskOp {
    arrive(app, FocusDecision::Raise, at)
}

fn shown(at: i64, turn: i32, raise: bool) -> Opening<'static> {
    Opening { at, by: AI, turn, select: raise, group: None }
}

fn mine(at: i64) -> Opening<'static> {
    Opening { at, by: YOU, turn: 0, select: true, group: None }
}

#[test]
fn the_answer_stays_and_untouched_windows_of_ais_close() {
    let d =
        done(Desk::default(), &[DeskOp::TurnStart, ai(BuiltInApp::Editor.app(), 2), ai(BuiltInApp::Terminal.app(), 3)]);
    let tabs = DeskOp::Tabs(d.tabs.show("b1", &shown(4, d.turn, true)));
    let d = done(d, &[tabs, ai(BuiltInApp::Browser.app(), 4), DeskOp::AiShowed, DeskOp::TurnEnd]);
    assert_eq!(apps(&d), ["browser"]);
    assert_eq!(d.front.as_deref(), Some("browser"));
    assert!(!d.working);
}

#[test]
fn with_no_page_or_app_the_last_window_it_worked_in_stays() {
    let d = done(
        Desk::default(),
        &[DeskOp::TurnStart, ai(BuiltInApp::Editor.app(), 2), ai(BuiltInApp::Terminal.app(), 3), DeskOp::TurnEnd],
    );
    assert_eq!(apps(&d), ["terminal"]);
    assert_eq!(d.front.as_deref(), Some("terminal"));
}

#[test]
fn an_app_made_this_turn_is_the_answer() {
    let d = done(
        Desk::default(),
        &[
            DeskOp::TurnStart,
            ai(BuiltInApp::Editor.app(), 2),
            ai(made("hand-odds"), 3),
            DeskOp::AiMadeApp("hand-odds".to_string()),
            ai(BuiltInApp::Terminal.app(), 4),
            DeskOp::TurnEnd,
        ],
    );
    assert_eq!(apps(&d), ["app:hand-odds"]);
    assert_eq!(d.front.as_deref(), Some("app:hand-odds"));
}

#[test]
fn nothing_of_the_persons_is_touched() {
    let d = done(
        Desk::default(),
        &[
            built(BuiltInApp::Files, 1),
            DeskOp::TurnStart,
            ai(BuiltInApp::Editor.app(), 3),
            ai(BuiltInApp::Terminal.app(), 4),
            ai(BuiltInApp::Instruments.app(), 5),
            // The person pressed in the terminal Ai opened: it is theirs now.
            focus("terminal", 6),
            keep("editor"),
            DeskOp::TurnEnd,
        ],
    );
    assert!(d.is_open("files"), "the person's own window");
    assert!(d.is_open("terminal"), "touched");
    assert!(d.is_open("editor"), "kept");
    assert!(d.is_open("instruments"), "the last window Ai worked in");
    assert_eq!(window(&d, "files").by, YOU);
}

#[test]
fn windows_from_earlier_turns_stay() {
    let d = done(
        Desk::default(),
        &[
            DeskOp::TurnStart,
            ai(BuiltInApp::Terminal.app(), 2),
            DeskOp::TurnEnd,
            DeskOp::TurnStart,
            ai(BuiltInApp::Editor.app(), 5),
            DeskOp::TurnEnd,
        ],
    );
    assert!(d.is_open("terminal"));
    assert!(d.is_open("editor"));
}

#[test]
fn kept_tabs_survive_and_old_tabs_of_ais_beyond_five_close() {
    let mut tabs = BrowserTabs::default().open(HOME, &mine(0));
    // Eight of Ai's tabs from turn 1, one kept; then turn 2.
    for i in 1..=8 {
        tabs = tabs.show(&format!("b{i}"), &shown(i, 1, false));
    }
    let kept = tabs.showing("world://boards/b1").expect("a tab").id.clone();
    let tabs = tabs.keep(&kept, true);
    let after = desk_tidy::tidy_tabs(&tabs, 2);
    assert!(after.tab(&kept).is_some(), "kept");
    assert!(after.showing(HOME).is_some(), "the person's own");
    let mut ais: Vec<&str> = after.tabs.iter().filter(|t| t.by_ai() && !t.kept).map(|t| t.address.as_str()).collect();
    ais.sort_unstable();
    let newest: Vec<String> = (4..=8).map(|i| format!("world://boards/b{i}")).collect();
    assert_eq!(ais, newest, "the newest five");
    // Ai's tabs of the turn under way are never tidied.
    assert_eq!(desk_tidy::tidy_tabs(&tabs, 1).tabs.len(), tabs.tabs.len());
}

// ---- DeskCodecTest ----

#[test]
fn a_desk_round_trips_and_forgets_the_turn() {
    let d = done(
        Desk::default(),
        &[
            built(BuiltInApp::Editor, 1),
            open(made("hand-odds"), 2),
            DeskOp::ToggleMaximise { app: "editor".to_string(), at: 3 },
            keep("app:hand-odds"),
        ],
    );
    let tabs = DeskOp::Tabs(d.tabs.open(HOME, &mine(4)).show("b1", &shown(5, 0, false)));
    let d = done(
        d,
        &[tabs, icon("files", 0, 3), DeskOp::TurnStart, arrive(BuiltInApp::Terminal.app(), FocusDecision::Behind, 7)],
    );
    let back = desk_codec::decode(Some(&desk_codec::encode(&d).expect("a desk")));
    assert_eq!(back.windows, d.windows);
    assert_eq!(back.front, d.front);
    assert_eq!(back.tabs, d.tabs);
    assert_eq!(back.icons, d.icons);
    assert_eq!(back.turn, d.turn);
    assert!(!back.working, "a turn is never stored");
    assert_eq!(back.ai, None);
}

#[test]
fn a_desk_that_will_not_read_is_an_empty_desktop() {
    for text in [None, Some("not json"), Some("[]")] {
        assert_eq!(desk_codec::decode(text), Desk::default());
    }
}

#[test]
fn a_broken_window_or_tab_is_dropped_alone() {
    let d = desk_codec::decode(Some(
        r#"{"windows":[{"app":"editor","frame":{"x":0.1,"y":0.1,"w":0.5,"h":0.6}},{"app":"terminal","frame":"oops"},{"app":"files","minimised":true}],
               "front":"files","tabs":{"tabs":[{"id":"t1","address":"world://home"},{"address":"world://home"}],"selected":"t9","next":1},"turn":"x"}"#,
    ));
    assert_eq!(apps(&d), ["editor", "files"]);
    assert_eq!(d.front, None, "a minimised window is never in front");
    assert_eq!(d.tabs.tabs.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["t1"]);
    assert_eq!(d.tabs.selected.as_deref(), Some("t1"));
    assert_eq!(d.tabs.next, 2, "past every id it holds");
}

#[test]
fn the_world_home_groups_pages_by_the_run_that_made_them() {
    let board = |id: &str, title: &str, kind: &str, updated: i64, source: Option<&str>, note: &str| Board {
        title: title.to_string(),
        kind: kind.to_string(),
        updated,
        source: source.map(str::to_string),
        note: note.to_string(),
        ..Board::new(id)
    };
    let run = "openings.js";
    let w = World {
        boards: vec![
            board("a", "Opens a starter", "stat", 10, Some(run), ""),
            board("b", "By hand size", "chart", 11, Some(run), ""),
            board("c", "Notes", "markdown", 50, None, "hand traps"),
        ],
        ..World::new("w1", "World")
    };
    let ran = RunRecord {
        lang: "js".to_string(),
        path: None,
        ok: true,
        ms: 0,
        out: String::new(),
        err: String::new(),
        boards: vec!["a".to_string(), "b".to_string()],
        cut: false,
    };
    let log = [WorldEvent {
        t: 9,
        kind: EventKind::Run,
        by: AI.to_string(),
        path: Some(run.to_string()),
        board: None,
        text: "Ran openings.js".to_string(),
        run: Some(ran),
        app: None,
    }];
    let ids = |all: &[Board]| all.iter().map(|b| b.id.clone()).collect::<Vec<_>>();
    let g = world_home::groups(&w, &log, None);
    assert_eq!(g.iter().map(|g| g.title.as_str()).collect::<Vec<_>>(), ["Shown by Ai", run]);
    assert_eq!(ids(&g[1].boards), ["b", "a"]);
    assert_eq!(g[1].run, Some(9));
    let found: Vec<Board> = world_home::groups(&w, &log, Some("traps")).into_iter().flat_map(|g| g.boards).collect();
    assert_eq!(ids(&found), ["c"]);
    assert_eq!(world_home::summary(16, 6, 1), "16 pages \u{b7} 6 files \u{b7} 1 app");
    assert_eq!(world_home::summary(1, 0, 0), "1 page");
    assert_eq!(world_home::summary(0, 0, 0), "");
}

#[test]
fn a_file_is_read_in_pages_that_end_at_a_line() {
    let page = |text: &str, from: i32| WorldPage::of(text, from, READ_PAGE);
    let most = usize::try_from(READ_PAGE).expect("a size");
    let text = (1..=5_000).map(|i| format!("line {i} of the file")).collect::<Vec<_>>().join("\n");
    let first = page(&text, 0);
    assert!(first.text.len() <= most);
    assert!(first.text.ends_with('\n'), "a page ends at a line break");
    let mut all = String::new();
    let mut at = Some(0);
    while let Some(from) = at {
        let p = page(&text, i32::try_from(from).expect("a place"));
        all.push_str(&p.text);
        at = p.next;
    }
    assert_eq!(all, text, "the pages are the file");
    let next = first.next.expect("more to read");
    assert!(first.footer("big.txt").contains(&format!("world_read with from: {next}")));
    assert_eq!(page("short", 0).footer("s.txt"), "");
    assert_eq!(page("short", 0).next, None);
    // A line longer than a page is cut where it must be.
    assert_eq!(page(&"x".repeat(40_000), 0).text.len(), most);
}

#[test]
fn a_long_runs_whole_output_goes_to_its_log() {
    assert_eq!(world_limits::log_path(1_000), "out/rs.log");
    let mut c = Collector::default();
    (0..10).for_each(|_| c.line("short"));
    assert!(!c.needed(), "under 64k nothing needs a log");
    (0..10_000).for_each(|_| c.line("a line of output that is long enough to add up"));
    assert!(c.needed());
    assert_eq!(c.text().lines().filter(|l| !l.is_empty()).count(), 10_010);
    assert_eq!(world_limits::MAX_FILE, 16 * 1024 * 1024);
}

// ---- DeskGridTest ----

#[test]
fn the_icon_columns_grow_with_ais_apps() {
    use neue_core::world::desk::desk_grid::{GAP, INSET, TILE_W};
    let h = 940.0;
    assert_eq!(desk_grid::width(0, h), INSET + TILE_W);
    assert_eq!(desk_grid::width(3, h), INSET + TILE_W * 2.0 + GAP);
    let rows = desk_grid::rows(h);
    assert_eq!(desk_grid::columns(rows + 1, rows), 3, "a full column starts another");
    assert_eq!(desk_grid::rows(10.0), 1, "never no rows");
}

fn cells(made: &[&str], own: &[(&str, i32, i32)], w: f64, h: f64) -> Vec<(String, (i32, i32))> {
    let made: Vec<String> = made.iter().map(|app| (*app).to_string()).collect();
    let own: Vec<IconCell> =
        own.iter().map(|(app, col, row)| IconCell { app: (*app).to_string(), col: *col, row: *row }).collect();
    desk_grid::cells(&made, &own, w, h).into_iter().map(|c| (c.app, (c.col, c.row))).collect()
}

#[test]
fn on_a_short_desktop_the_built_ins_go_on_to_a_second_column() {
    for h in [640.0, 588.0, 400.0] {
        let cells = cells(&["app:a"], &[], 1024.0, h);
        assert_eq!(desk_grid::built(h), 2);
        for (at, (app, (col, row))) in cells.iter().enumerate() {
            let foot = desk_grid::top(*col, h) + desk_grid::TILE_H * f64::from(row + 1);
            assert!(foot <= h, "{app} ends at {foot} on {h}");
            assert!(cells[..at].iter().all(|(_, there)| *there != (*col, *row)), "{app} is over another");
        }
        assert_eq!(cells[8], ("app:a".to_string(), (2, 0)), "Ai's begin after them");
    }
    let tall: Vec<(i32, i32)> = cells(&[], &[], 1024.0, 656.0).into_iter().map(|c| c.1).collect();
    assert_eq!(tall, (0..8).map(|row| (0, row)).collect::<Vec<_>>());
    assert_eq!(desk_grid::built(60.0), 2, "never more than two");
}

#[test]
fn an_icon_put_far_away_is_in_sight_on_a_smaller_desktop() {
    let own = [("files", 9, 1), ("editor", 3, 9)];
    let places = |w, h| cells(&[], &own, w, h)[..2].iter().map(|c| c.1).collect::<Vec<_>>();
    assert_eq!(places(1900.0, 940.0), [(9, 1), (3, 9)]);
    assert_eq!(places(900.0, 588.0), [(0, 0), (0, 1)]);
    // One put on another's place sends that one to the first free.
    let swapped = cells(&[], &[("files", 0, 1)], 1024.0, 800.0);
    assert_eq!((swapped[0].1, swapped[1].1), ((0, 1), (0, 0)));
}

#[test]
fn a_window_opened_on_a_new_app_stands_clear_of_its_column() {
    // The page last measured one column; Ai has since made an app. The window opens right of the new column.
    let full = DeskRect::new(0.0, 0.0, 1872.0, 940.0);
    let now = desk_grid::area(&DeskArea { full, icon_columns: desk_grid::width(0, 940.0) }, 1);
    let size = Some(DeskSize::new(520.0, 620.0));
    let r = desk_placer::place(&made("hand-odds"), &now, 0, size).expect("a place");
    assert!(r.x >= desk_grid::width(1, 940.0), "x {}", r.x);
    let op = DeskOp::Open { app: made("hand-odds"), at: 1, by: YOU.to_string(), behind: false, size };
    let d = on(&Desk::default(), &op, &now);
    assert!(window(&d, "app:hand-odds").rect(&now).expect("a frame").x >= desk_grid::width(1, 940.0));
}

// ---- DeskPlacerTest ----

fn inside(r: &DeskRect, a: &DeskRect) {
    let held = r.x >= a.x - 1e-6 && r.y >= a.y - 1e-6;
    assert!(held && r.right() <= a.right() + 1e-6 && r.bottom() <= a.bottom() + 1e-6, "{r:?} is not inside {a:?}");
}

#[test]
fn comfort_sizes_are_fractions_of_the_work_area() {
    let work = DeskRect::new(0.0, 0.0, 2000.0, 1000.0);
    for app in BuiltInApp::ENTRIES {
        let s = desk_placer::comfort(&app.app(), &work, None);
        let (w, h) = app.comfort();
        near(w * 2000.0, s.w);
        near(h * 1000.0, s.h);
    }
    // The spec's numbers, as written.
    assert_eq!(BuiltInApp::Browser.comfort(), (0.64, 0.86));
    assert_eq!(BuiltInApp::Editor.comfort(), (0.52, 0.72));
    assert_eq!(BuiltInApp::Terminal.comfort(), (0.48, 0.38));
    assert_eq!(BuiltInApp::Files.comfort(), (0.26, 0.62));
    assert_eq!(BuiltInApp::Thoughts.comfort(), (0.32, 0.86));
    assert_eq!(BuiltInApp::Instruments.comfort(), (0.44, 0.66));
    assert_eq!(BuiltInApp::Library.comfort(), (0.64, 0.86));
}

#[test]
fn an_apps_own_size_is_held_to_its_bounds_and_the_work_area() {
    let of = |work: &DeskRect, w: f64, h: f64| desk_placer::comfort(&made("x"), work, Some(DeskSize::new(w, h)));
    let big = DeskRect::new(0.0, 0.0, 4000.0, 2000.0);
    assert_eq!(of(&big, 5000.0, 5000.0), DeskSize::new(1200.0, 900.0));
    assert_eq!(of(&big, 10.0, 10.0), DeskSize::new(320.0, 240.0));
    assert_eq!(of(&big, 600.0, 400.0), DeskSize::new(600.0, 400.0));
    let small = DeskRect::new(0.0, 0.0, 700.0, 500.0);
    assert_eq!(of(&small, 1000.0, 800.0), DeskSize::new(700.0, 500.0));
}

#[test]
fn the_cascade_stays_inside_the_work_area() {
    let area = DeskArea { full: DeskRect::new(0.0, 48.0, 1920.0, 990.0), icon_columns: 200.0 };
    let work = area.work().expect("a work area");
    let place = |app: BuiltInApp, n: i32| desk_placer::place(&app.app(), &area, n, None).expect("a place");
    let mut last: Option<DeskRect> = None;
    for n in 0..20 {
        let r = place(BuiltInApp::Terminal, n);
        inside(&r, &work);
        if let Some(last) = last.filter(|_| n % SLOTS != 0) {
            near(last.x + CASCADE, r.x);
            near(last.y + CASCADE, r.y);
        }
        last = Some(r);
    }
    // The first slot stands in from the work area's corner, right of the icons.
    near(work.x + INSET, place(BuiltInApp::Files, 0).x);
}

#[test]
fn clamped_on_a_netbook() {
    // 1024 by 600, less the bar and the taskbar: every window still opens whole, at least its smallest size.
    let area = DeskArea { full: DeskRect::new(0.0, 48.0, 1024.0, 508.0), icon_columns: 104.0 };
    let work = area.work().expect("a work area");
    for app in BuiltInApp::ENTRIES.iter().map(|a| a.app()).chain([made("x")]) {
        for n in 0..SLOTS {
            let r = desk_placer::place(&app, &area, n, Some(DeskSize::new(1200.0, 900.0))).expect("a place");
            inside(&r, &work);
            assert!(r.w >= MIN.w - 1e-6 && r.h >= MIN.h - 1e-6, "{app:?} at {n}: {r:?}");
        }
    }
}

#[test]
fn a_frame_round_trips_through_fractions() {
    let area = DeskArea { full: DeskRect::new(10.0, 48.0, 1600.0, 900.0), icon_columns: 120.0 };
    let r = DeskRect::new(300.0, 200.0, 640.0, 480.0);
    let back = area.rect(&area.frame(&r));
    near(r.x, back.x);
    near(r.y, back.y);
    near(r.w, back.w);
    near(r.h, back.h);
    // The same frame on a bigger display is the same share of it.
    let big = DeskArea { full: DeskRect::new(0.0, 0.0, 3200.0, 1800.0), icon_columns: 0.0 };
    near(area.frame(&r).w * 3200.0, big.rect(&area.frame(&r)).w);
}

// ---- FocusPolicyTest ----

const NOW: i64 = 100_000;

fn person() -> PersonState {
    PersonState { now: NOW, ..PersonState::default() }
}

#[test]
fn with_the_hands_still_ai_comes_forward() {
    assert_eq!(decide(false, &person(), true), FocusDecision::Raise);
    let still = PersonState { last_input: NOW - 4_000, ..person() };
    assert_eq!(decide(false, &still, true), FocusDecision::Raise);
}

#[test]
fn never_while_typing() {
    assert_eq!(decide(false, &PersonState { typing: true, ..person() }, true), FocusDecision::Behind);
    // Typing an hour after the last press is still typing.
    let slow = PersonState { typing: true, last_input: NOW - 3_600_000, ..person() };
    assert_eq!(decide(false, &slow, true), FocusDecision::Behind);
}

#[test]
fn never_within_four_seconds_of_the_persons_input() {
    for ago in [0, 1, 1_000, 3_999] {
        let busy = PersonState { last_input: NOW - ago, ..person() };
        assert_eq!(decide(false, &busy, true), FocusDecision::Behind, "{ago} ms ago");
    }
    assert_eq!(QUIET_MS, 4_000);
}

#[test]
fn never_over_a_menu_the_launcher_or_a_dialog() {
    assert_eq!(decide(false, &PersonState { overlay: true, ..person() }, true), FocusDecision::Behind);
}

#[test]
fn only_a_mark_with_follow_off_or_a_window_closed_this_turn() {
    assert_eq!(decide(false, &person(), false), FocusDecision::Mark);
    assert_eq!(decide(true, &person(), true), FocusDecision::Mark);
    // A closed window wins over a busy person: it is never reopened, behind or not.
    assert_eq!(decide(true, &PersonState { typing: true, ..person() }, true), FocusDecision::Mark);
}

#[test]
fn no_deferred_raise() {
    // Behind while the person types; the next arrival, once they stop, is judged afresh, and nothing in between raised
    // the first.
    let d = done(Desk::default(), &[built(BuiltInApp::Editor, 1), DeskOp::TurnStart]);
    let closed = d.closed_this_turn.iter().any(|a| a == "terminal");
    let first = decide(closed, &PersonState { typing: true, now: 3, ..PersonState::default() }, true);
    let d = done(d, &[arrive(BuiltInApp::Terminal.app(), first, 3)]);
    assert_eq!(d.front.as_deref(), Some("editor"));
    let second = decide(false, &PersonState { last_input: 3, now: 10_000, ..PersonState::default() }, true);
    assert_eq!(second, FocusDecision::Raise);
    let d = done(d, &[arrive(BuiltInApp::Terminal.app(), second, 10_000)]);
    assert_eq!(d.front.as_deref(), Some("terminal"));
}

// ---- BrowserTabsTest ----

fn current(t: &BrowserTabs) -> &str {
    &t.current().expect("a tab").address
}

fn addresses(t: &BrowserTabs) -> Vec<&str> {
    t.tabs.iter().map(|t| t.address.as_str()).collect()
}

#[test]
fn back_and_forward() {
    let t = BrowserTabs::default().open(HOME, &mine(1));
    let id = t.selected.clone().expect("a tab");
    let t = t.go(&id, "world://boards/a").go(&id, "world://boards/b");
    assert_eq!(current(&t), "world://boards/b");
    let t = t.back(&id);
    assert_eq!(current(&t), "world://boards/a");
    let t = t.back(&id).back(&id);
    assert_eq!(current(&t), HOME, "back past the start stays put");
    let t = t.forward(&id).forward(&id);
    assert_eq!(current(&t), "world://boards/b");
    // A new page clears forward.
    let t = t.back(&id).go(&id, "world://boards/c");
    let now = t.current().expect("a tab");
    assert!(now.forward.is_empty());
    assert_eq!(now.back, [HOME, "world://boards/a"]);
}

#[test]
fn history_is_fifty_deep() {
    let mut t = BrowserTabs::default().open(HOME, &mine(1));
    let id = t.selected.clone().expect("a tab");
    for i in 0..80 {
        t = t.go(&id, &format!("world://boards/b{i}"));
    }
    let back = &t.current().expect("a tab").back;
    assert_eq!(back.len(), MAX_HISTORY);
    assert_eq!(back[0], "world://boards/b29");
}

#[test]
fn a_board_pinned_again_updates_its_tab_in_place() {
    let t = BrowserTabs::default().open(HOME, &mine(1)).show("starter", &shown(2, 1, true));
    assert_eq!(t.tabs.len(), 2);
    assert_eq!(current(&t), "world://boards/starter");
    let t = t.select(&t.tabs[0].id).show("starter", &shown(3, 1, false));
    assert_eq!(t.tabs.len(), 2, "no new tab");
    assert!(t.showing("world://boards/starter").expect("a tab").mark, "changed while not selected: marked");
    let t = t.show("starter", &shown(4, 1, true));
    assert_eq!(current(&t), "world://boards/starter");
    assert!(!t.current().expect("a tab").mark, "selected, the mark goes");
}

#[test]
fn ai_opens_beside_the_selected_one_unselected_unless_raised() {
    let t = BrowserTabs::default().open(HOME, &mine(1)).open("world://boards/x", &mine(2));
    let first = t.tabs[0].id.clone();
    let t = t.select(&first).show("new", &shown(3, 0, false));
    assert_eq!(t.selected, Some(first));
    assert_eq!(addresses(&t), [HOME, "world://boards/new", "world://boards/x"]);
    assert!(t.tabs[1].mark);
    assert!(t.tabs[1].by_ai());
}

#[test]
fn a_runs_pages_stand_together_in_the_order_made() {
    let run = |at| Opening { group: Some("run:openings.js@10"), ..shown(at, 0, false) };
    let t = BrowserTabs::default().open(HOME, &mine(1)).open("world://boards/x", &mine(2));
    let t = t.select(&t.tabs[0].id);
    let t = (10..).zip(["a", "b", "c"]).fold(t, |t, (at, b)| t.show(b, &run(at)));
    let boards = ["world://boards/a", "world://boards/b", "world://boards/c", "world://boards/x"];
    assert_eq!(addresses(&t)[1..], boards);
    // A later page of the same run joins its group even with another tab selected.
    let t = t.select(&t.tabs[4].id).show("d", &run(20));
    assert_eq!(t.tabs[4].address, "world://boards/d");
    assert!(t.starts_group(1), "a divider before the run's pages");
    assert!(!t.starts_group(2), "none inside them");
    assert!(t.starts_group(5), "and one after");
    assert!(!t.starts_group(0));
}

#[test]
fn ctrl_number_jumps_to_a_tab_and_nine_to_the_last() {
    let t = BrowserTabs::default().open(HOME, &mine(1));
    let t = ["a", "b", "c"].iter().fold(t, |t, b| t.open(&format!("world://boards/{b}"), &mine(2)));
    assert_eq!(t.jump(2).selected.as_ref(), Some(&t.tabs[1].id));
    assert_eq!(t.jump(9).selected.as_ref(), Some(&t.tabs[3].id));
    assert_eq!(t.jump(7).selected, t.selected, "past the tabs there are: nothing");
}

#[test]
fn a_tab_the_person_opens_is_never_marked() {
    let beside = |at| Opening { select: false, ..mine(at) };
    let marked = |t: &BrowserTabs, a: &str| t.showing(a).expect("a tab").mark;
    let t = BrowserTabs::default().open(HOME, &mine(1)).open("world://boards/a", &beside(2));
    assert!(!marked(&t, "world://boards/a"), "the person's own tab is not news to them");
    // An instrument the person ran opens its pages the same way: unmarked.
    let t = t.show("b", &beside(3));
    assert!(!marked(&t, "world://boards/b"));
    // Ai's, beside the one being read, is.
    assert!(marked(&t.show("c", &shown(4, 0, false)), "world://boards/c"));
}

#[test]
fn twenty_tabs_and_the_oldest_of_ais_goes_first() {
    let t = BrowserTabs::default().open(HOME, &mine(0));
    let t = (1..=19).fold(t, |t, i| t.show(&format!("b{i}"), &shown(i, 1, false)));
    assert_eq!(t.tabs.len(), 20);
    let first = t.showing("world://boards/b1").expect("a tab").id.clone();
    let t = t.keep(&first, true).show("b20", &shown(20, 2, false));
    assert_eq!(t.tabs.len(), MAX_TABS);
    assert!(t.showing("world://boards/b2").is_none(), "Ai's oldest unkept tab closed");
    assert!(t.showing("world://boards/b1").is_some(), "kept");
    assert!(t.showing(HOME).is_some(), "the person's");
    assert!(t.showing("world://boards/b20").is_some());
}

fn three() -> BrowserTabs {
    let t = BrowserTabs::default().open(HOME, &mine(1));
    t.open("world://boards/a", &mine(2)).open("world://boards/b", &mine(3))
}

fn ids(t: &BrowserTabs) -> Vec<String> {
    t.tabs.iter().map(|t| t.id.clone()).collect()
}

#[test]
fn close_selects_a_neighbour_and_ids_are_never_reused() {
    let t = three();
    let all = ids(&t);
    let t = t.select(&all[1]).close(&all[1]);
    assert_eq!(t.selected.as_ref(), Some(&all[2]));
    let t = t.close(&all[2]);
    assert_eq!(t.selected.as_ref(), Some(&all[0]));
    let t = t.open(HOME, &mine(4));
    assert!(!all.contains(t.selected.as_ref().expect("a tab")), "a new id");
}

#[test]
fn step_and_move() {
    let t = three();
    let all = ids(&t);
    assert_eq!(t.selected.as_ref(), Some(&all[2]));
    let t = t.step(1);
    assert_eq!(t.selected.as_ref(), Some(&all[0]), "wraps");
    let t = t.step(-1);
    assert_eq!(t.selected.as_ref(), Some(&all[2]));
    assert_eq!(ids(&t.move_to(&all[2], 0)), [&*all[2], &*all[0], &*all[1]]);
}

// ---- TabStripTest ----

#[test]
fn a_few_tabs_share_the_room_up_to_their_widest() {
    let f = tab_strip::fit(1160.0, 3);
    assert_eq!((f.width, f.shown), (MAX_W, 3));
    assert!(!f.overflows());
}

#[test]
fn more_tabs_shrink_but_never_past_a_readable_title() {
    let f = tab_strip::fit(1160.0, 6);
    assert!((f.width - (1160.0 - NEW_W) / 6.0).abs() < 1e-9);
    assert!(f.width >= MIN_W);
    assert!(!f.overflows());
}

#[test]
fn past_the_room_whole_tabs_fill_it_and_the_rest_are_counted() {
    let f = tab_strip::fit(1160.0, 12);
    assert!(f.width >= MIN_W, "a title has room: {}", f.width);
    assert_eq!(f.shown + f.hidden, 12);
    assert!(f.overflows());
    // Whole tabs, the + and the count fill the strip exactly: no tab is cut at the edge.
    assert!((f64::from(f.shown) * f.width + NEW_W + LIST_W - 1160.0).abs() < 1e-9);
}

#[test]
fn a_narrow_window_still_shows_one_tab() {
    let f = tab_strip::fit(240.0, 5);
    assert_eq!((f.shown, f.hidden), (1, 4));
    assert!(f.width > 0.0);
    assert_eq!(tab_strip::fit(800.0, 0), Fit { width: MAX_W, shown: 0, hidden: 0 });
}

#[test]
fn the_window_follows_the_selected_tab() {
    assert_eq!(tab_strip::follow(0, 3, 6, 12), 0, "in view: kept");
    assert_eq!(tab_strip::follow(0, 9, 6, 12), 4, "past the end: the least move");
    assert_eq!(tab_strip::follow(5, 2, 6, 12), 2, "before the start");
    assert_eq!(tab_strip::follow(9, -1, 6, 12), 6, "held inside after tabs close");
    assert_eq!(tab_strip::follow(3, 1, 6, 4), 0, "everything fits");
}

// ---- TabTitlesTest ----

fn short(title: &str, max: usize) -> String {
    tab_titles::short(title, max, &[])
}

#[test]
fn a_title_that_fits_is_only_cleaned() {
    assert_eq!(short("Starters seen", 16), "Starters seen");
    assert_eq!(short("\u{201c}Opens a starter\u{201d}", 16), "Opens a starter");
    assert_eq!(tab_titles::clean("\u{201c}\"Starters\" \u{2265} 1\u{201d}"), "Starters \u{2265} 1");
}

#[test]
fn the_little_words_go_before_any_word_is_cut() {
    let s = short("What each card is worth to \u{201c}Starters \u{2265} 1\u{201d}", 24);
    assert_eq!(s, "Card worth Starters \u{2265} 1");
}

#[test]
fn words_every_neighbour_shares_go() {
    let titles = [
        "Opening hands \u{2014} lab openings",
        "Each card's access \u{2014} lab openings",
        "Seen by turn \u{2014} lab openings",
    ]
    .map(str::to_string);
    assert_eq!(tab_titles::short(&titles[0], 16, &titles), "Opening hands");
    assert_eq!(tab_titles::short(&titles[1], 16, &titles), "Card's access");
}

#[test]
fn a_cut_keeps_the_floor_and_says_it_is_cut() {
    let length = |s: &str| s.chars().count();
    for max in [4, 12, 16, 20] {
        let s = short("Who finds whom among the Labrynth engine and its extenders", max);
        assert!(length(&s) <= max.max(FLOOR), "{max}: {s}");
        assert!(length(&s) >= FLOOR, "never a stub below the floor: {s}");
        assert!(s.ends_with('\u{2026}'), "{s}");
    }
    // A word too long for the room is cut inside it.
    let one = short("Supercalifragilisticexpialidocious", 14);
    assert_eq!(length(&one), 14);
    assert!(one.ends_with('\u{2026}'));
}

#[test]
fn a_title_of_only_little_words_keeps_them() {
    assert_eq!(short("What is it", 16), "What is it");
    assert!(short("What is it and how is it what it is for", 14).chars().count() >= FLOOR);
}

// ---- SnapZonesTest ----

const FULL: DeskRect = DeskRect::new(0.0, 48.0, 1600.0, 800.0);

fn zone(x: f64, y: f64) -> Option<Snap> {
    snap_zones::zone(DeskPoint::new(x, y), &FULL)
}

#[test]
fn each_edge_and_corner() {
    assert_eq!(zone(3.0, 400.0), Some(Snap::Left));
    assert_eq!(zone(1599.0, 400.0), Some(Snap::Right));
    assert_eq!(zone(800.0, 50.0), Some(Snap::Top));
    assert_eq!(zone(1.0, 49.0), Some(Snap::TopLeft));
    assert_eq!(zone(1597.0, 52.0), Some(Snap::TopRight));
    assert_eq!(zone(2.0, 846.0), Some(Snap::BottomLeft));
    assert_eq!(zone(1595.0, 845.0), Some(Snap::BottomRight));
    // The bottom edge alone is no zone: the taskbar is there.
    assert_eq!(zone(800.0, 847.0), None);
}

#[test]
fn the_band_is_eight_dp() {
    assert_eq!(zone(8.0, 400.0), Some(Snap::Left));
    assert_eq!(zone(8.5, 400.0), None);
    assert_eq!(zone(1592.0, 400.0), Some(Snap::Right));
    assert_eq!(zone(1591.5, 400.0), None);
    assert_eq!(zone(800.0, 56.0), Some(Snap::Top));
    assert_eq!(zone(800.0, 56.5), None);
    assert_eq!(zone(800.0, 400.0), None);
}

#[test]
fn the_frames_tile_the_desktop() {
    let frame = |s| snap_zones::frame(s, &FULL);
    assert_eq!(frame(Snap::Left), DeskRect::new(0.0, 48.0, 800.0, 800.0));
    assert_eq!(frame(Snap::Right), DeskRect::new(800.0, 48.0, 800.0, 800.0));
    assert_eq!(frame(Snap::Top), FULL);
    assert_eq!(frame(Snap::TopLeft), DeskRect::new(0.0, 48.0, 800.0, 400.0));
    assert_eq!(frame(Snap::BottomRight), DeskRect::new(800.0, 448.0, 800.0, 400.0));
}

#[test]
fn a_drag_off_a_snap_restores() {
    let area = DeskArea { full: FULL, icon_columns: 100.0 };
    let d = on(&Desk::default(), &built(BuiltInApp::Terminal, 1), &area);
    let normal = window(&d, "terminal").frame;
    let d = on(&d, &drag_end("terminal", 1600.0, 400.0), &area);
    assert_eq!(window(&d, "terminal").snap, Some(Snap::Right));
    assert_eq!(window(&d, "terminal").frame, normal, "the normal frame is kept while snapped");
    let d = on(&d, &drag_start("terminal", DeskPoint::new(1000.0, 60.0), 2), &area);
    assert_eq!(window(&d, "terminal").mode, WindowMode::Normal);
    assert!((window(&d, "terminal").frame.w - normal.w).abs() < 1e-9);
}

// ---- WorldAddressTest ----

#[test]
fn parse_and_format_round_trip() {
    let home = |q: &str| WorldAddress::Home(Some(q.to_string()));
    let all = [
        WorldAddress::Home(None),
        home("hand odds"),
        home("Ash & Joyous"),
        WorldAddress::Board("b3-9f2k".to_string()),
        WorldAddress::File("notes/plan.md".to_string()),
        WorldAddress::File("out/1a2b.log".to_string()),
        WorldAddress::Run(1_727_000_000_000),
        WorldAddress::Instrument("card_web".to_string()),
        WorldAddress::App("hand-odds".to_string()),
    ];
    for a in all {
        assert_eq!(world_address::parse(&a.format()), a, "{}", a.format());
    }
    assert_eq!(WorldAddress::Home(None).format(), "world://home");
    assert_eq!(home("hand").format(), "world://home?q=hand");
    assert_eq!(WorldAddress::Run(1_727_000_000_000).format(), "world://runs/m1df7ke8");
}

#[test]
fn a_person_may_leave_the_scheme_off() {
    assert_eq!(world_address::parse("boards/b3"), WorldAddress::Board("b3".to_string()));
    assert_eq!(world_address::parse(""), WorldAddress::Home(None));
    assert_eq!(world_address::parse("  WORLD://home "), WorldAddress::Home(None));
}

#[test]
fn unsafe_paths_and_unknown_addresses_are_refused() {
    for raw in [
        "world://files/../secrets.txt",
        "world://files//etc/passwd",
        "world://files/C:/x",
        "world://files/.hidden",
        "world://files/a/%2E%2E/b",
        "world://apps/Hand_Odds",
        "world://apps/../x",
        "world://boards/<script>",
        "https://example.com",
        "world://nowhere/x",
        "world://runs/!!",
        "world://home/deeper",
    ] {
        assert!(matches!(world_address::parse(raw), WorldAddress::Unknown(..)), "{raw}");
    }
    assert_eq!(world_address::parse("https://example.com").format(), "https://example.com");
}

#[test]
fn a_query_is_decoded() {
    let home = |q: &str| WorldAddress::Home(Some(q.to_string()));
    assert_eq!(world_address::parse("world://home?q=hand+odds"), home("hand odds"));
    assert_eq!(world_address::parse("world://home?q=caf%C3%A9"), home("caf\u{e9}"));
    assert_eq!(world_address::parse(&home("100%").format()), home("100%"));
}

// ---- PageLeadTest ----

fn lead(kind: &str, body: &str) -> Option<String> {
    let (kind, payload) = world_show::parse(kind, body).expect("a board");
    page_lead::card(&Board { kind: kind.serial_name().to_string(), payload, ..Board::new("b") })
}

#[test]
fn a_chart_of_cards_is_led_by_its_largest_bar() {
    let chart = r#"{"type":"hbar","cards":true,"labels":["Ash","Maxx","Imperm"],"series":[{"values":[20,38,12]}]}"#;
    assert_eq!(lead("chart", chart).as_deref(), Some("Maxx"));
    let unsaid = r#"{"labels":["Ash","Maxx"],"series":[{"values":[20,38]}]}"#;
    assert_eq!(lead("chart", unsaid), None, "unsaid: not cards");
}

#[test]
fn a_table_by_its_card_columns_first_row() {
    let table = r#"{"columns":["Card","Copies"],"rows":[["Ash","3"],["Maxx","2"]],"cards":["Card"]}"#;
    assert_eq!(lead("table", table).as_deref(), Some("Ash"));
    assert_eq!(lead("table", r#"{"columns":["Card","Copies"],"rows":[["Ash","3"]]}"#), None);
}

#[test]
fn a_web_by_its_hub() {
    let web = r#"{"nodes":[{"id":"a","label":"Ash","card":"true"},{"id":"b","label":"Maxx","card":"true"},{"id":"c","label":"Imperm","card":"true"},{"id":"d","label":"End"}],"edges":[["a","b"],["b","c"],["b","d"]]}"#;
    assert_eq!(lead("graph", web).as_deref(), Some("Maxx"));
}

#[test]
fn cards_lines_boards_and_words() {
    let cards = "Starters: 3 Ash Blossom & Joyous Spring, 2 Maxx \"C\"";
    assert_eq!(lead("cards", cards).as_deref(), Some("Ash Blossom & Joyous Spring"));
    assert_eq!(lead("line", "1. [[Ash]] Normal Summon\n2. [[Maxx]] searched").as_deref(), Some("Ash"));
    assert_eq!(lead("markdown", "The deck wants [[Maxx]] most, then [[Ash]].").as_deref(), Some("Maxx"));
    assert_eq!(lead("markdown", "No cards named here."), None);
    assert_eq!(lead("stat", r#"{"value":"63%","label":"Opens"}"#), None);
}
