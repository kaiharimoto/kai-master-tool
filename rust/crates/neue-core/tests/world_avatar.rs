//! `:core`'s tests of Ai's avatar on the World's desktop, its icons and its notices, transcribed whole: `AvatarPathTest`,
//! `AvatarPilotTest`, `AvatarStatusTest`, `WorldIconsTest` and `WorldNoticesTest`.
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::ai::avatar::Expression;
use neue_core::json::{Element, Object};
use neue_core::kotlin::random::Random;
use neue_core::motion::family_ease::ease;
use neue_core::world::apps::app_manifest::AppKind;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};
use neue_core::world::desk::avatar_path::{self, AvatarPath, MAX_LEAN, MAX_LIFT, MAX_MS, SKIP_MS};
use neue_core::world::desk::avatar_pilot::{
    self, ASLEEP, AiDoes, AvatarPilot, DONE, DONE_MS, DWELL_MS, PASS_MS, WAITING, WAKING,
};
use neue_core::world::desk::avatar_status::{
    self, AiNow, AvatarSign, AvatarStatus, BREATH_MS, CAPTION_DESK, CAPTION_PHONE, FAILED_MS, GAP, Kind, MARGIN, Plate,
    SUCCEEDED_MS, Standing,
};
use neue_core::world::desk::avatar_target::{Anchor, AvatarTarget, AvatarTargets, CARET_GAP};
use neue_core::world::desk::desk_model::{Desk, DeskOp};
use neue_core::world::desk::desk_reducer;
use neue_core::world::desk::focus_policy::FocusDecision;
use neue_core::world::desk::geometry::{DeskArea, DeskPoint, DeskRect};
use neue_core::world::desk::tab_titles::FLOOR;
use neue_core::world::desk::world_icons::{self, ALL, FIELD_MAX, FIELD_MIN, GLYPHS, IconShape};
use neue_core::world::desk::world_notices::{self, MAX_TRAY, TOAST_MS, WorldNotices};
use neue_core::world::world::{BoardKind, YOU};

const fn at(x: f64, y: f64) -> DeskPoint {
    DeskPoint::new(x, y)
}

fn near(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within, "{a} is not {b}");
}

// ---- AvatarPathTest ----

#[test]
fn durations_and_lifts_are_in_bounds() {
    assert_eq!(avatar_path::duration(0.0), 280);
    assert_eq!(avatar_path::duration(80.0), 280);
    assert_eq!(avatar_path::duration(400.0), 240 + 180);
    assert_eq!(avatar_path::duration(5_000.0), 680);
    for d in [0.0, 10.0, 100.0, 500.0, 2_000.0, 10_000.0] {
        assert!((280..=680).contains(&avatar_path::duration(d)));
        assert!((12.0..=64.0).contains(&avatar_path::lift(d)));
    }
    near(avatar_path::lift(200.0), 36.0, 1e-9);
}

#[test]
fn eased_progress_is_monotonic() {
    let mut last = -1.0;
    for i in 0..=1_000_i16 {
        let e = ease(f32::from(i) / 1_000.0);
        assert!(e >= last - 1e-6, "the ease went back at {i}");
        last = e;
    }
    assert!(ease(0.0).abs() <= 1e-6);
    assert!((ease(1.0) - 1.0).abs() <= 1e-4);
}

#[test]
fn a_hop_arrives_on_time_lifted_and_then_wants_no_frames() {
    let mut p = AvatarPath::new(at(0.0, 500.0), false);
    p.hop_to(at(400.0, 500.0), 1_000, None);
    let ms = avatar_path::duration(400.0);
    let mut highest: f64 = 500.0;
    let mut t = 1_000;
    while t <= 1_000 + ms {
        highest = highest.min(p.step(t).y);
        assert!(p.wants_frames(t));
        t += 16;
    }
    p.step(1_000 + ms);
    assert_eq!(p.position(), at(400.0, 500.0));
    // A hop, never a slide along the floor: the middle is lifted (up is less y).
    assert!(highest < 500.0 - avatar_path::lift(400.0) * 0.8, "it rose only to {highest}");
    assert!(!p.wants_frames(1_000 + ms + 100), "settled: no frames wanted");
    assert_eq!(p.landed_at(), Some(1_000 + ms));
}

#[test]
fn a_replan_keeps_position_and_direction() {
    let mut p = AvatarPath::new(at(100.0, 400.0), false);
    p.hop_to(at(700.0, 400.0), 0, None);
    p.step(150);
    let (stood, heading) = (p.position(), p.direction(150));
    p.hop_to(at(300.0, 100.0), 150, None);
    assert_eq!(p.position(), stood, "no jump");
    let after = p.direction(150);
    let same = (heading.x - after.x).abs() < 1e-6 && (heading.y - after.y).abs() < 1e-6;
    assert!(same, "it leaves along the old tangent: {heading:?} then {after:?}");
}

#[test]
fn random_replans_never_jump() {
    // The largest step a frame may take: what a 680 ms hop covers in one 16 ms frame at the ease's steepest, along the
    // longest arc this desktop allows: a re-planned arc may bow out to three times the distance it crosses, and the lift.
    let (w, h) = (1920.0_f64, 1080.0_f64);
    let mut steepest: f64 = 0.0;
    for i in 0..2_000_i16 {
        let by = (ease(f32::from(i + 1) / 2_000.0) - ease(f32::from(i) / 2_000.0)) * 2_000.0;
        steepest = steepest.max(f64::from(by));
    }
    let longest = w.hypot(h) * 3.0 + 4.0 * MAX_LIFT;
    let bound = steepest * longest * 16.0 / f64::from(i32::try_from(MAX_MS).expect("a time"));
    let mut rnd = Random::new(11);
    let point = |rnd: &mut Random| at(rnd.next_double() * w, rnd.next_double() * h);
    for _ in 0..40 {
        let mut p = AvatarPath::new(point(&mut rnd), false);
        let mut t = 0;
        let mut last = p.step(0);
        p.hop_to(point(&mut rnd), 0, None);
        for _ in 0..400 {
            t += 16;
            if rnd.next_int_until(8) == 0 {
                p.hop_to(point(&mut rnd), t, None);
            }
            let now = p.step(t);
            let step = now.distance_to(last);
            assert!(step <= bound, "a {step} dp step in one frame (bound {bound})");
            last = now;
        }
    }
}

#[test]
fn skip_finishes_in_120_ms() {
    let mut p = AvatarPath::new(at(0.0, 0.0), false);
    p.hop_to(at(1_000.0, 0.0), 0, None);
    p.step(50);
    p.skip(50);
    p.step(50 + SKIP_MS);
    assert_eq!(p.position(), at(1_000.0, 0.0));
    assert!(!p.wants_frames(50 + SKIP_MS + 20));
}

#[test]
fn following_approaches_a_moving_point_independent_of_the_frame_rate() {
    let run = |frame: i64| {
        let mut p = AvatarPath::new(at(0.0, 0.0), false);
        let mut t = 0;
        p.step(0);
        while t < 60 {
            t += frame;
            p.follow(at(100.0, 0.0), t);
        }
        p.position()
    };
    let (slow, fast) = (run(16), run(4));
    // After 60 ms, its half-life give or take a frame, it has closed about half the gap, at 60 Hz and 240 Hz alike.
    assert!((slow.x - fast.x).abs() < 6.0, "{slow:?} and {fast:?}");
    assert!((40.0..=65.0).contains(&slow.x), "{slow:?}");
    let mut p = AvatarPath::new(at(0.0, 0.0), false);
    p.step(0);
    for i in 1..=200 {
        p.follow(at(100.0, 0.0), i * 16);
    }
    assert!(!p.wants_frames(200 * 16), "settled at the point: no frames");
}

#[test]
fn reduced_motion_fades_in_place_of_a_hop() {
    let mut p = AvatarPath::new(at(0.0, 0.0), true);
    p.hop_to(at(500.0, 0.0), 0, None);
    p.step(10);
    assert_eq!(p.position(), at(0.0, 0.0), "no travel");
    assert!(p.alpha(10) < 1.0);
    assert_eq!(p.lean(10), 0.0);
    p.step(avatar_path::duration(500.0));
    assert_eq!(p.position(), at(500.0, 0.0));
}

#[test]
fn the_head_leans_into_its_travel_and_no_further() {
    let mut p = AvatarPath::new(at(0.0, 300.0), false);
    p.hop_to(at(800.0, 300.0), 0, None);
    let mut most: f32 = 0.0;
    for t in (0..700).step_by(8) {
        p.step(t);
        most = most.max(p.lean(t).abs());
    }
    assert!(most > 4.0 && f64::from(most) <= MAX_LEAN + 1e-3, "{most}");
}

// ---- AvatarPilotTest ----

fn with_editor() -> Desk {
    let open = DeskOp::Open { app: BuiltInApp::Editor.app(), at: 1, by: YOU.to_string(), behind: false, size: None };
    desk_reducer::step(&Desk::default(), &open, &DeskArea::LAPTOP).expect("a step").desk
}

fn write(path: &str) -> AiDoes {
    AiDoes::Write(path.to_string())
}

fn run(path: &str) -> AiDoes {
    AiDoes::Run(path.to_string())
}

fn show(tab: &str) -> AiDoes {
    AiDoes::Show(tab.to_string(), None)
}

fn read(app: BuiltInApp, what: &str) -> AiDoes {
    AiDoes::Read(app.app(), what.to_string())
}

fn route(does: &AiDoes) -> Vec<AvatarTarget> {
    avatar_pilot::route(does, &Desk::default(), FocusDecision::Raise)
}

fn anchors(r: &[AvatarTarget]) -> Vec<(Anchor, Option<&str>)> {
    r.iter().map(|t| (t.anchor, t.app.as_deref())).collect()
}

fn each(r: &[AvatarTarget]) -> Vec<Anchor> {
    r.iter().map(|t| t.anchor).collect()
}

fn end(does: &AiDoes) -> AvatarTarget {
    route(does).last().cloned().expect("a target")
}

#[test]
fn a_write_with_the_editor_closed_goes_by_its_icon_to_the_caret() {
    let r = route(&write("lib/openings.js"));
    let editor = Some("editor");
    assert_eq!(anchors(&r), [(Anchor::Launch, editor), (Anchor::Title, editor), (Anchor::Caret, editor)]);
    assert!(r[0].press, "a press opens it");
    assert!(r[2].follow, "it rides the caret");
    assert!(r.iter().all(|t| t.status == "Writing openings.js"));
}

#[test]
fn a_write_with_the_editor_open_goes_straight_to_its_title_and_caret() {
    let r = avatar_pilot::route(&write("a.js"), &with_editor(), FocusDecision::Raise);
    assert_eq!(anchors(&r), [(Anchor::Title, Some("editor")), (Anchor::Caret, Some("editor"))]);
}

#[test]
fn each_tools_route() {
    let terminal = Some("terminal");
    let ran = route(&run("openings.js"));
    assert_eq!(anchors(&ran), [(Anchor::Launch, terminal), (Anchor::Title, terminal), (Anchor::Line, terminal)]);
    assert_eq!(end(&AiDoes::Tool("openings".to_string(), None)).status, "Running openings");
    let shown = route(&show("t3"));
    assert_eq!(each(&shown), [Anchor::Launch, Anchor::Title, Anchor::Tabs, Anchor::Tab, Anchor::Head]);
    assert_eq!(shown[3].key.as_deref(), Some("t3"));
    assert!(shown[3].press);
    let made = route(&AiDoes::MakeApp("hand-odds".to_string(), "Hand odds".to_string()));
    let odds = Some("app:hand-odds");
    assert_eq!(anchors(&made), [(Anchor::Icon, odds), (Anchor::Title, odds)]);
    assert!(made[0].press);
    let press = end(&AiDoes::Press("hand-odds".to_string(), "Hand odds".to_string(), "draw".to_string()));
    assert_eq!((press.anchor, press.key.as_deref()), (Anchor::Widget, Some("draw")));
    let guide = end(&read(BuiltInApp::Library, "the guide"));
    assert_eq!((guide.anchor, guide.status.as_str()), (Anchor::Body, "Reading the guide"));
    let q = end(&AiDoes::Question);
    assert_eq!((q.anchor, q.status.as_str()), (Anchor::Composer, WAITING));
    assert_eq!(each(&route(&AiDoes::TurnStart)), [Anchor::Home]);
    let over = route(&AiDoes::TurnEnd);
    assert_eq!(each(&over), [Anchor::Here, Anchor::Home]);
    assert_eq!(over[0].dwell, Some(DONE_MS));
}

#[test]
fn a_window_that_will_not_come_forward_is_stood_on_at_its_cell() {
    for d in [FocusDecision::Behind, FocusDecision::Mark] {
        let r = avatar_pilot::route(&run("x.js"), &Desk::default(), d);
        assert_eq!(anchors(&r), [(Anchor::Cell, Some("terminal"))]);
    }
}

#[test]
fn the_wait_before_a_window_opens_is_only_with_follow_and_the_avatar_on() {
    let asked = [(true, true), (false, true), (true, false), (false, false)];
    assert_eq!(asked.map(|(follow, shown)| avatar_pilot::arrive_wait(follow, shown)), [700, 0, 0, 0]);
}

fn on(p: &mut AvatarPilot, does: &AiDoes, desk: &Desk) {
    p.on(does, desk, FocusDecision::Raise);
}

fn next(p: &mut AvatarPilot, now: i64, arrived: bool) -> Anchor {
    p.next(now, arrived).expect("a target").anchor
}

#[test]
fn the_queue_dwells_then_moves_on() {
    let desk = Desk::default();
    let mut p = AvatarPilot::default();
    assert!(p.asleep());
    assert!(p.next(0, true).is_none());
    on(&mut p, &AiDoes::TurnStart, &desk);
    assert_eq!(p.current().expect("home").anchor, Anchor::Home);
    assert_eq!(p.status(), WAKING);
    on(&mut p, &run("x.js"), &desk);
    // Arrived at home; waits its beat there, then on.
    assert_eq!(next(&mut p, 10, true), Anchor::Home);
    assert_eq!(next(&mut p, 10 + PASS_MS, true), Anchor::Launch);
    assert_eq!(p.status(), "Running x.js");
    // Not there yet: it keeps heading for it.
    assert_eq!(next(&mut p, 400, false), Anchor::Launch);
    assert_eq!(next(&mut p, 500, true), Anchor::Launch);
    assert_eq!(next(&mut p, 500 + PASS_MS, true), Anchor::Title);
    assert_eq!(next(&mut p, 700, true), Anchor::Title);
    assert_eq!(next(&mut p, 700 + PASS_MS, true), Anchor::Line);
    // The line is followed for as long as nothing is next.
    assert_eq!(next(&mut p, 10_000, true), Anchor::Line);
    on(&mut p, &AiDoes::TurnEnd, &desk);
    assert_eq!(next(&mut p, 10_000 + DWELL_MS, true), Anchor::Here);
    assert_eq!(p.status(), DONE);
    assert_eq!(next(&mut p, 11_000, true), Anchor::Here, "Done stands where it is");
    assert_eq!(next(&mut p, 11_000 + DONE_MS, true), Anchor::Home);
    p.next(20_000, true);
    p.next(20_000 + DWELL_MS, true);
    assert!(p.asleep());
    assert_eq!(p.status(), ASLEEP);
}

#[test]
fn never_more_than_a_hop_behind() {
    let mut p = AvatarPilot::default();
    on(&mut p, &write("a.js"), &Desk::default());
    on(&mut p, &run("a.js"), &with_editor());
    assert_eq!(p.behind(), 1);
    on(&mut p, &show("t1"), &with_editor());
    // Two were waiting: only the newest is kept, and only its end.
    assert_eq!(p.behind(), 1);
    p.next(0, true);
    assert_eq!(next(&mut p, DWELL_MS, true), Anchor::Head);
}

#[test]
fn skip_drops_what_waits() {
    let mut p = AvatarPilot::default();
    on(&mut p, &write("a.js"), &Desk::default());
    on(&mut p, &run("a.js"), &with_editor());
    p.skip();
    assert_eq!(p.behind(), 0);
    p.next(0, true);
    assert_eq!(next(&mut p, DWELL_MS, true), Anchor::Line, "straight to the newest's end");
}

#[test]
fn targets_resolve_to_where_the_avatar_stands() {
    let mut t = AvatarTargets::default();
    let target = |anchor, app| AvatarTarget::new(anchor, Some(app), "");
    t.report(Some("editor"), Anchor::Caret, DeskRect::new(300.0, 200.0, 2.0, 18.0), None);
    let p = t.point(&target(Anchor::Caret, "editor"), DeskPoint::ZERO, 28.0).expect("the caret");
    near(p.x, 302.0 + CARET_GAP + 14.0, 1e-9);
    near(p.y, 209.0, 1e-9);
    // The icon or the cell, whichever is nearer.
    t.report(Some("terminal"), Anchor::Icon, DeskRect::new(16.0, 100.0, 32.0, 32.0), None);
    t.report(Some("terminal"), Anchor::Cell, DeskRect::new(600.0, 700.0, 44.0, 44.0), None);
    let launch = target(Anchor::Launch, "terminal");
    assert_eq!(t.point(&launch, at(0.0, 0.0), 28.0), Some(at(32.0, 116.0)));
    near(t.point(&launch, at(700.0, 700.0), 28.0).expect("the cell").x, 622.0, 1e-9);
    t.forget("terminal");
    assert!(t.rect(Some("terminal"), Anchor::Icon, None).is_some(), "an icon outlives its window");
    assert_eq!(t.point(&target(Anchor::Title, "nowhere"), DeskPoint::ZERO, 28.0), None);
}

// ---- AvatarStatusTest ----

fn status(does: &AiDoes) -> AvatarStatus {
    avatar_status::of(does).expect("a status")
}

fn trials(n: i32) -> Object {
    let mut o = Object::default();
    o.put("trials", Element::literal(n.to_string()));
    o
}

#[test]
fn each_activity_has_its_words_face_and_sign() {
    let write_status = status(&write("lib/deck-odds.js"));
    assert_eq!(write_status.text(), "Writing deck-odds.js");
    assert!(write_status.named, "a file's name is set as itself");
    assert_eq!(write_status.kind.expression(), Expression::Working, "focused");
    assert_eq!(write_status.kind.sign(), AvatarSign::Write);

    let running = status(&run("hands.js"));
    assert_eq!(running.text(), "Running hands.js");
    assert_eq!(running.kind.expression(), Expression::Listening, "watching");
    assert_eq!(running.kind.sign(), AvatarSign::Run);

    let words = avatar_status::instrument("openings", Some(&trials(10_000)));
    let tool = status(&AiDoes::Tool("openings".to_string(), Some(words)));
    assert_eq!(tool.text(), "Running 10,000 hands");
    assert!(!tool.named);
    assert_eq!(status(&AiDoes::Tool("card_web".to_string(), None)).text(), "Running card web");

    let reading = status(&read(BuiltInApp::Library, "Labrynth guide"));
    assert_eq!(reading.text(), "Reading Labrynth guide");
    assert_eq!(reading.kind.expression(), Expression::Reading);
    assert_eq!(reading.kind.sign(), AvatarSign::Read);
    assert_eq!(status(&read(BuiltInApp::Library, "Library")).text(), "Reading the Library");
    assert_eq!(status(&read(BuiltInApp::Browser, "Browser")).kind.sign(), AvatarSign::Browse);

    let shown = status(&AiDoes::Show("t1".to_string(), Some("\u{201c}Opening hands\u{201d}".to_string())));
    assert_eq!(shown.text(), "Showing Opening hands");
    assert_eq!(shown.kind.expression(), Expression::Found, "pleased");
    assert_eq!(status(&show("t1")).text(), "Showing a page");

    let odds = || ("hand-odds".to_string(), "Hand odds".to_string());
    assert_eq!(status(&AiDoes::MakeApp(odds().0, odds().1)).text(), "Making Hand odds");
    let press = AiDoes::Press(odds().0, odds().1, "draw".to_string());
    assert_eq!(status(&press).kind.sign(), AvatarSign::Press);
    let waiting = avatar_status::waiting();
    assert_eq!(status(&AiDoes::Question), waiting);
    assert_eq!(waiting.text(), "Waiting on you", "the taskbar's and the notice's words");
    assert_eq!(waiting.kind.expression(), Expression::Waiting);
    assert_eq!(waiting.kind.sign(), AvatarSign::Ask);
    assert_eq!(status(&AiDoes::TurnEnd).kind, Kind::Done);
    assert_eq!(avatar_status::of(&AiDoes::TurnStart), None, "waking at home says nothing beside it");
    assert_eq!(avatar_status::think().kind.expression(), Expression::Thinking);
}

#[test]
fn a_runs_end_is_pleased_worried_or_waiting_on_the_person() {
    let ok = avatar_status::ran("lib/hands.js", true, "");
    assert_eq!(ok.text(), "Ran hands.js");
    assert_eq!(ok.kind.expression(), Expression::Done);
    let failed = avatar_status::ran("hands.js", false, "ReferenceError: starters is not defined");
    assert_eq!(failed.text(), "Failed hands.js");
    assert_eq!(failed.kind.expression(), Expression::Oops, "worried");
    assert_eq!(failed.kind.sign(), AvatarSign::Failed);
    let off = "Python is off on this computer: the person allows it in Settings \u{203a} Ai World.";
    let python = avatar_status::ran("odds.py", false, off);
    assert_eq!(python.kind, Kind::Blocked);
    assert!(python.pulses(), "it holds the waiting pose: only the person can turn Python on");
    assert!(avatar_status::waiting().pulses());
    assert!(!failed.pulses());
}

const SIGNS: [AvatarSign; 12] = [
    AvatarSign::Write,
    AvatarSign::Run,
    AvatarSign::Read,
    AvatarSign::Browse,
    AvatarSign::Show,
    AvatarSign::App,
    AvatarSign::Press,
    AvatarSign::Think,
    AvatarSign::Ask,
    AvatarSign::Done,
    AvatarSign::Failed,
    AvatarSign::Ask,
];

#[test]
fn every_sign_is_drawn_from_the_icon_grid() {
    for s in SIGNS {
        assert!(ALL.contains(&world_icons::sign(s)), "{s:?}");
    }
}

fn working() -> AiNow {
    AiNow { running: true, ..AiNow::default() }
}

fn with_tool(tool: &str) -> AiNow {
    AiNow { tool: Some(tool.to_string()), ..working() }
}

#[test]
fn the_order_of_what_it_says() {
    let write_status = status(&write("a.js"));
    let ran_ok = avatar_status::ran("a.js", true, "");
    let failed = avatar_status::ran("a.js", false, "boom");
    let (think, waiting, done) = (avatar_status::think(), avatar_status::waiting(), avatar_status::done());
    let says = |doing: Option<(&AvatarStatus, i64)>, over: Option<(&AvatarStatus, i64)>, ai: &AiNow, now: i64| {
        avatar_status::resolve(doing, over, ai, now)
    };
    let went = Some((&write_status, 0));
    // A question beats everything.
    let asking = AiNow { asking: true, ..working() };
    assert_eq!(says(went, Some((&failed, 10)), &asking, 20).as_ref(), Some(&waiting));
    // The tool it went for, while it runs.
    assert_eq!(says(went, None, &with_tool("world_write"), 20).as_ref(), Some(&write_status));
    assert_eq!(says(went, None, &with_tool("mcp__neue__world_write"), 20).as_ref(), Some(&write_status));
    // Between tools it thinks: what it went to do is done.
    assert_eq!(says(went, None, &working(), 20).as_ref(), Some(&think));
    let answering = AiNow { answering: true, ..working() };
    assert_eq!(says(went, None, &answering, 20), Some(avatar_status::answer()));
    // Another tool than the World's says itself.
    let text = |tool: &str| says(went, None, &with_tool(tool), 20).map(|s| s.text());
    assert_eq!(text("card_info").as_deref(), Some("Reading cards"));
    assert_eq!(text("mcp__neue__web_search").as_deref(), Some("Searching the web"));
    // A run's end, for its while.
    let over = 100 + SUCCEEDED_MS;
    assert_eq!(says(went, Some((&ran_ok, 100)), &working(), over - 1).as_ref(), Some(&ran_ok));
    assert_eq!(says(went, Some((&ran_ok, 100)), &working(), over).as_ref(), Some(&think));
    assert_eq!(says(went, Some((&failed, 100)), &with_tool("world_run"), over).as_ref(), Some(&failed));
    assert_eq!(avatar_status::expires(Some(&failed), 0), Some(FAILED_MS));
    // ...until it goes to do something new.
    let anew = says(Some((&write_status, 200)), Some((&failed, 100)), &with_tool("world_write"), 300);
    assert_eq!(anew.as_ref(), Some(&write_status));
    // The turn's Done takes over a success, never a failure.
    let still = AiNow::default();
    let after = |over| says(Some((&done, 200)), Some((over, 100)), &still, 300);
    assert_eq!(after(&ran_ok).as_ref(), Some(&done));
    assert_eq!(after(&failed).as_ref(), Some(&failed));
    // A question answered is no longer waited on.
    assert_eq!(says(Some((&waiting, 0)), None, &working(), 10).as_ref(), Some(&think));
    assert_eq!(says(Some((&waiting, 0)), None, &still, 10), None);
    // Done stays Done while the reply's last words land.
    assert_eq!(says(Some((&done, 0)), None, &working(), 10).as_ref(), Some(&done));
    // The walk home says nothing.
    assert_eq!(says(None, None, &still, 10), None);
}

#[test]
fn the_plate_keeps_to_the_settings_and_the_recede() {
    let write_status = status(&write("a.js"));
    let out = Standing { avatar_on: true, asleep: false, at_home: false, recede: true, person_took_over: false };
    let plate = avatar_status::plate;
    assert_eq!(plate(Some(&write_status), out), Plate::Full);
    assert_eq!(plate(Some(&write_status), Standing { avatar_on: false, ..out }), Plate::None, "avatar off: nothing");
    assert_eq!(plate(Some(&write_status), Standing { asleep: true, ..out }), Plate::None);
    let home = Standing { at_home: true, ..out };
    assert_eq!(plate(Some(&write_status), home), Plate::None, "home: the taskbar's line says it");
    assert_eq!(plate(None, out), Plate::None, "idle: it fades");
    // The person's hands on the page quiet it to its sign, as the windows stop receding.
    let theirs = Standing { person_took_over: true, ..out };
    assert_eq!(plate(Some(&write_status), theirs), Plate::Sign);
    let kept = Standing { recede: false, ..theirs };
    assert_eq!(plate(Some(&write_status), kept), Plate::Full, "recede off: nothing steps back");
    // ...but what wants the person still says so.
    assert_eq!(plate(Some(&avatar_status::waiting()), theirs), Plate::Full);
    assert_eq!(plate(Some(&avatar_status::ran("a.js", false, "x")), theirs), Plate::Full);
}

#[test]
fn captions_shorten_by_words_never_to_a_stub() {
    let length = |s: &str| s.chars().count();
    let made = |kind, verb: &str, subject: &str, named| AvatarStatus {
        kind,
        verb: verb.to_string(),
        subject: Some(subject.to_string()),
        named,
    };
    let long = made(Kind::Writing, "Writing", "matchup-labrynth-vs-snake-eye-v2.js", true);
    let subject = |max| long.words(max).subject.expect("a subject");
    assert_eq!(subject(32), "matchup-labrynth-\u{2026}-v2.js");
    assert!(length(&long.words(32).text()) <= 32);
    assert_eq!(subject(30), "matchup-\u{2026}-v2.js");
    assert_eq!(status(&write("deck-odds.js")).words(CAPTION_PHONE).text(), "Writing deck-odds.js");
    let worth = "What each card is worth to \u{201c}Starters \u{2265} 1\u{201d} in the Labrynth deck";
    let r = made(Kind::Reading, "Reading", worth, false).words(CAPTION_DESK);
    assert!(length(&r.text()) <= CAPTION_DESK, "{}", r.text());
    assert!(r.subject.as_ref().is_some_and(|s| s.starts_with("Card worth")), "{:?}", r.subject);
    // However narrow, a subject keeps the floor.
    for max in [1, 8, 14, 20] {
        let s = subject(max);
        assert!(length(&s) >= FLOOR, "{max}: {s}");
        assert!(s.rsplit_once('.').is_some_and(|(_, e)| e == "js"), "the extension stays: {s}");
    }
    assert_eq!(avatar_status::waiting().words(4).text(), "Waiting on you", "a verb alone is never cut");
    let short = avatar_status::short_name;
    assert_eq!(short("one-two-three-four-five-six-seven", 12), "one-\u{2026}-seven");
    assert_eq!(short("onetwothreefourfive", 12), "onetwothree\u{2026}");
    assert_eq!(short("opening-hands-against-the-field-v3.py", 20), "opening-\u{2026}-v3.py");
    assert!(avatar_status::looks_like_file("snippet.js"));
    assert!(!avatar_status::looks_like_file("the guide"));
}

#[test]
fn the_plate_flips_sides_at_an_edge_and_stays_on_the_page() {
    let page = DeskRect::new(0.0, 0.0, 800.0, 600.0);
    let place = |x, y| avatar_status::place(at(x, y), 28.0, 180.0, 24.0, Some(&page));
    let mid = place(200.0, 300.0);
    assert!(mid.right);
    assert_eq!(mid.x, 200.0 + 14.0 + GAP);
    assert_eq!(mid.y, 288.0, "its middle on the avatar's");
    let edge = place(760.0, 300.0);
    assert!(!edge.right, "near the right edge it goes left");
    assert_eq!(edge.x, 760.0 - 14.0 - GAP - 180.0);
    assert_eq!(place(200.0, 2.0).y, MARGIN, "never over the page's top");
    assert_eq!(place(200.0, 599.0).y, 600.0 - MARGIN - 24.0);
    // A phone too narrow for either side: the roomier side, held on the page.
    let phone = DeskRect::new(0.0, 0.0, 200.0, 600.0);
    let squeezed = avatar_status::place(at(100.0, 300.0), 24.0, 150.0, 24.0, Some(&phone));
    assert!(squeezed.x >= MARGIN && squeezed.x + 150.0 <= 200.0 - MARGIN, "{squeezed:?}");
    // A phone's home is the face in Neue's bar, above the page: no plate stands apart from it there.
    let on_page = avatar_status::on_page;
    assert!(!on_page(at(150.0, -24.0), Some(&phone), 24.0));
    assert!(on_page(at(150.0, -6.0), Some(&phone), 24.0), "standing on a title bar at the page's top");
    assert!(on_page(at(100.0, 300.0), Some(&phone), 0.0));
    assert!(on_page(at(100.0, -300.0), None, 0.0));
}

#[test]
fn the_breath_is_slow_smooth_and_periodic() {
    let breath = avatar_status::breath;
    let close = |a: f32, b: f32| assert!((a - b).abs() <= 1e-6, "{a} is not {b}");
    close(breath(0), 0.0);
    close(breath(BREATH_MS / 2), 1.0);
    close(breath(300), breath(300 + 5 * BREATH_MS));
    // Never a jump: a 50 ms step moves it by little.
    let mut last = breath(0);
    for t in (50..=10_000).step_by(50) {
        let b = breath(t);
        assert!((0.0..=1.0).contains(&b));
        assert!((b - last).abs() < 0.08, "{t}: {last} then {b}");
        last = b;
    }
}

#[test]
fn numbers_are_grouped() {
    assert_eq!(avatar_status::grouped(50_000), "50,000");
    assert_eq!(avatar_status::grouped(1_000_000), "1,000,000");
    assert_eq!(avatar_status::grouped(999), "999");
    assert_eq!(avatar_status::instrument("openings", None), "50,000 hands");
    assert_eq!(avatar_status::instrument("openings", Some(&trials(0))), "the opening odds");
    assert_eq!(avatar_status::instrument("composition", None), "composition");
}

#[test]
fn the_route_carries_what_it_went_to_do() {
    let doing = |t: &AvatarTarget| t.doing.as_ref().map(AvatarStatus::text);
    assert!(route(&write("lib/openings.js")).iter().all(|t| doing(t).as_deref() == Some("Writing openings.js")));
    let over = route(&AiDoes::TurnEnd);
    assert_eq!(over[0].doing.as_ref().map(|d| d.kind), Some(Kind::Done));
    assert_eq!(over[1].doing, None, "home says nothing");
    let mut pilot = AvatarPilot::default();
    assert_eq!(pilot.doing(), None);
    on(&mut pilot, &run("hands.js"), &Desk::default());
    assert_eq!(pilot.doing().map(AvatarStatus::text).as_deref(), Some("Running hands.js"));
}

// ---- WorldIconsTest ----

#[test]
fn every_icon_is_inside_the_field() {
    let field = FIELD_MIN..=FIELD_MAX;
    let (low, high) = (f64::from(FIELD_MIN) - 1e-9, f64::from(FIELD_MAX) + 1e-9);
    for icon in ALL {
        for shape in icon.shapes {
            let held = match *shape {
                IconShape::Path(points, _) => points.iter().all(|(x, y)| field.contains(x) && field.contains(y)),
                IconShape::Box { x, y, w, h, .. } => {
                    field.contains(&x) && field.contains(&y) && x + w <= FIELD_MAX && y + h <= FIELD_MAX
                }
                IconShape::Arc { cx, cy, r, start, sweep } => (start..=start + sweep).all(|deg| {
                    let turn = f64::from(deg).to_radians();
                    let x = f64::from(cx) + f64::from(r) * turn.cos();
                    let y = f64::from(cy) + f64::from(r) * turn.sin();
                    (low..=high).contains(&x) && (low..=high).contains(&y)
                }),
            };
            assert!(held, "{}: {shape:?}", icon.name);
        }
    }
}

#[test]
fn nothing_under_two_units() {
    for icon in ALL {
        for shape in icon.shapes {
            let held = match *shape {
                IconShape::Box { w, h, .. } => w >= 2 && h >= 2,
                IconShape::Path(points, _) => points.len() >= 2 && points.windows(2).all(|p| p[0] != p[1]),
                IconShape::Arc { r, sweep, .. } => r >= 2 && (1..=360).contains(&sweep),
            };
            assert!(held, "{}: {shape:?}", icon.name);
        }
    }
}

#[test]
fn names_are_unique_and_every_kind_has_a_glyph() {
    let mut names: Vec<&str> = ALL.iter().map(|i| i.name).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), ALL.len());
    for k in BoardKind::ENTRIES {
        assert!(ALL.contains(&world_icons::page(Some(*k))), "{k:?} has a page glyph");
    }
    assert_eq!(world_icons::page(None), world_icons::PAGE_MARKDOWN, "a newer kind draws as markdown");
    for k in AppKind::ENTRIES {
        assert!(GLYPHS.iter().any(|(n, _)| *n == world_icons::default_glyph(k)), "{k:?} has a default glyph");
    }
    for app in BuiltInApp::ENTRIES {
        assert!(ALL.contains(&world_icons::built_in(app)));
    }
    assert_eq!(GLYPHS.len(), 15);
    assert!(GLYPHS.iter().all(|(_, icon)| ALL.contains(icon)));
}

#[test]
fn the_specs_numbers() {
    // A few that a careless edit would move.
    let filled = |x, y, w, h, filled| IconShape::Box { x, y, w, h, filled };
    assert_eq!(world_icons::EDITOR.shapes.last(), Some(&filled(17, 20, 2, 5, true)));
    let arc = IconShape::Arc { cx: 16, cy: 22, r: 11, start: 180, sweep: 180 };
    assert_eq!(world_icons::INSTRUMENTS.shapes[0], arc);
    assert_eq!(world_icons::LIBRARY.shapes[1], filled(12, 5, 5, 21, true));
    assert_eq!(world_icons::TERMINAL.shapes[0], filled(5, 7, 22, 18, false));
}

#[test]
fn a_tile_is_a_glyph_and_a_monogram() {
    let letters = world_icons::monogram;
    assert_eq!(letters("Hand odds", None), "HO");
    assert_eq!(letters("Matchup tracker", None), "MT");
    assert_eq!(letters("Combo lines", Some("")), "CL");
    assert_eq!(letters("Anything", Some("x9!")), "X9");
    assert_eq!(letters("Anything", Some("abc")), "AB");
    assert_eq!(letters("\u{2014}", None), "AI");
    let glyph = |name, kind, glyph, letters| world_icons::tile(name, kind, glyph, letters).glyph;
    let versus = glyph("Matchup tracker", AppKind::Tracker, Some("versus"), Some("MT"));
    assert_eq!(versus, world_icons::GLYPH_VERSUS);
    let unknown = glyph("Tracker", AppKind::Tracker, Some("hologram"), None);
    assert_eq!(unknown, world_icons::GLYPH_TALLY, "an unknown glyph is the kind's");
    assert_eq!(glyph("Hand odds", AppKind::Calculator, None, None), world_icons::PAGE_STAT);
}

// ---- WorldNoticesTest ----

#[test]
fn each_notices_rule() {
    let odds = world_notices::app_made("Hand odds", "hand-odds");
    assert_eq!(odds.kind.action(), "Open");
    assert_eq!(odds.address.as_deref(), Some("world://apps/hand-odds"));
    // A run that ends with the Terminal in front is no news, unless it took over three seconds.
    assert_eq!(world_notices::run_finished("openings.js", 1_200, 3, 5, true), None);
    let ran = world_notices::run_finished("openings.js", 1_200, 3, 5, false).expect("a notice");
    assert_eq!(ran.text, "openings.js \u{b7} 1.2 s \u{b7} 3 pages");
    assert!(world_notices::run_finished("long.js", 3_500, 0, 5, true).is_some());
    let failed = world_notices::run_failed("x.js", "TypeError: x is undefined\n  at line 3", 9);
    assert_eq!(failed.kind.action(), "Show in Terminal");
    assert_eq!(failed.text, "x.js: TypeError: x is undefined");
    assert_eq!(world_notices::new_pages(3, true, None), None);
    assert_eq!(world_notices::new_pages(3, false, None).expect("a notice").title, "3 new pages");
    assert_eq!(world_notices::ai_is_in("terminal", "Terminal").title, "Ai is in the Terminal");
    assert_eq!(world_notices::waiting().kind.action(), "Answer");
    let app = world_notices::app_failed("Hand odds", "hand-odds", "on(press draw)", Some(41));
    assert_eq!(app.text, "Hand odds: on(press draw) failed at line 41");
    assert_eq!(app.kind.action(), "Show code");
    assert_eq!(world_notices::seconds(412), "412 ms");
}

fn pages(n: &WorldNotices, count: i32, now: i64) -> WorldNotices {
    n.post(&world_notices::new_pages(count, false, None).expect("a notice"), now)
}

fn app_made(n: &WorldNotices, name: &str, now: i64) -> WorldNotices {
    n.post(&world_notices::app_made(name, &name.to_lowercase()), now)
}

fn toast(n: &WorldNotices) -> Option<&str> {
    n.toast.as_ref().map(|t| t.text.as_str())
}

#[test]
fn new_pages_coalesce_while_unread() {
    let n = pages(&pages(&WorldNotices::default(), 1, 0), 2, 100);
    assert_eq!(n.tray.len(), 1);
    assert_eq!((n.tray[0].title.as_str(), n.tray[0].count), ("3 new pages", 3));
    let said = n.toast.as_ref().map(|t| t.title.as_str());
    assert_eq!(said, Some("3 new pages"), "the toast on screen says the new count");
    let n = pages(&n.read_all(), 1, 10_000);
    assert_eq!(n.tray.len(), 2, "once read, the next pages are news of their own");
    assert_eq!(n.tray[0].title, "1 new page");
}

#[test]
fn one_toast_at_a_time_and_at_most_one_every_two_seconds() {
    let n = app_made(&WorldNotices::default(), "A", 0);
    assert_eq!(toast(&n), Some("\u{201c}A\u{201d}"));
    let n = app_made(&n, "B", 500);
    assert_eq!(toast(&n), Some("\u{201c}A\u{201d}"), "one at a time: B goes to the count");
    assert_eq!(n.unread(), 2);
    let n = n.tick(TOAST_MS);
    assert_eq!(toast(&n), None);
    let n = app_made(&n, "C", TOAST_MS + 100);
    assert_eq!(toast(&n), Some("\u{201c}C\u{201d}"));
    let n = app_made(&n.dismiss(), "D", TOAST_MS + 900);
    assert_eq!(toast(&n), None, "under two seconds after the last toast");
    assert_eq!(n.unread(), 4);
}

#[test]
fn a_held_toast_stays() {
    let n = WorldNotices::default().post(&world_notices::waiting(), 0).hold(true, 1_000).tick(60_000);
    assert!(n.toast.is_some());
    let n = n.hold(false, 60_000).tick(60_000 + TOAST_MS - 1);
    assert!(n.toast.is_some());
    assert!(n.tick(60_000 + TOAST_MS).toast.is_none());
}

#[test]
fn the_tray_keeps_fifty_newest_first() {
    let n = (0..80).fold(WorldNotices::default(), |n, i| app_made(&n, &format!("A{i}"), i * 10_000));
    assert_eq!(n.tray.len(), MAX_TRAY);
    assert_eq!(n.tray[0].text, "\u{201c}A79\u{201d}");
    let n = n.acted(n.tray[0].id);
    assert_eq!(n.unread(), 49);
    assert!(n.clear().tray.is_empty());
}

#[test]
fn the_app_a_notice_points_at_answers_it_when_it_comes_to_the_front() {
    let made = |slug: &str| AppRef::Made(slug.to_string()).key();
    let n = pages(&WorldNotices::default(), 6, 0);
    let both = n.post(&world_notices::app_made("Hand odds", "hand-odds"), 10_000);
    assert!(both.toast.is_some());
    assert_eq!(both.unread(), 2);
    // The Terminal in front answers neither.
    assert_eq!(both.looked("terminal"), both);
    // The Browser in front: its pages are seen, and the toast over it goes.
    let n = n.looked("browser");
    assert_eq!(n.toast, None);
    assert_eq!(n.unread(), 0);
    // An app Ai made is answered by its own window, and only that one.
    let n = WorldNotices::default().post(&world_notices::app_made("Hand odds", "hand-odds"), 0);
    assert_eq!(n.looked(&made("combo-lines")).unread(), 1);
    assert_eq!(n.looked(&made("hand-odds")).unread(), 0);
    // A failed app still wants its code read.
    let failed = world_notices::app_failed("Hand odds", "hand-odds", "on(press draw)", Some(41));
    assert_eq!(WorldNotices::default().post(&failed, 0).looked(&made("hand-odds")).unread(), 1);
}
