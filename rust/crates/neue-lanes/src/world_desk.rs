//! R7.6a's desktop lanes, in the shapes `ParityWorldDesk.kt` wrote Kotlin's answers: `world-geometry`, `world-desk`,
//! `world-focus`, `world-tabs`, `world-address`, `world-notices` and `world-home`. Every number stands in words; what is
//! done to a value is a list of steps, each a list of words, done here as the exporter did it.

use std::fmt::Debug;

use neue_core::duel::Thrown;
use neue_core::kotlin::double_to_string as dec;
use neue_core::kotlin::hypot::hypot;
use neue_core::world::desk::app_ref::{AppRef, BuiltInApp, MADE};
use neue_core::world::desk::browser_tabs::{BrowserTabs, Opening, Tab};
use neue_core::world::desk::desk_model::{Desk, DeskOp, Direction, Edge, IconCell};
use neue_core::world::desk::focus_policy::{self, FocusDecision, PersonState};
use neue_core::world::desk::geometry::{DeskArea, DeskPoint, DeskRect, DeskSize, Frame};
use neue_core::world::desk::snap_zones::{self, Snap};
use neue_core::world::desk::world_address::{self, WorldAddress};
use neue_core::world::desk::world_notices::{self, Notice, NoticeKind, WorldNotices};
use neue_core::world::desk::{desk_codec, desk_grid, desk_placer, desk_reducer, desk_tidy};
use neue_core::world::desk::{page_lead, tab_strip, tab_titles, world_home};
use neue_core::world::world::Board;
use neue_core::world::world_codec;
use neue_parity::sha256_hex;
use serde_json::{Value, json};

use crate::input::{field, text};

/// The words under `key`.
pub(crate) fn words<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    listed(field(input, key))
}

fn listed(v: &Value) -> Vec<&str> {
    v.as_array().expect("a list").iter().map(|w| w.as_str().expect("words")).collect()
}

/// The steps under `key`, each its words.
pub(crate) fn steps<'a>(input: &'a Value, key: &str) -> Vec<Vec<&'a str>> {
    field(input, key).as_array().expect("steps").iter().map(listed).collect()
}

pub(crate) fn real(w: &str) -> f64 {
    neue_core::kotlin::to_double_or_null(w).expect("a decimal")
}

pub(crate) fn long(w: &str) -> i64 {
    w.parse().expect("a Long")
}

pub(crate) fn int(w: &str) -> i32 {
    w.parse().expect("an Int")
}

/// `-` for none.
pub(crate) fn opt(w: &str) -> Option<&str> {
    Some(w).filter(|w| *w != "-")
}

/// An enum's Kotlin name: `TopLeft` is `TOP_LEFT`.
pub(crate) fn name(v: &impl Debug) -> String {
    let mut out = String::new();
    for c in format!("{v:?}").chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// The one of `all` with that Kotlin name.
pub(crate) fn of<T: Debug + Clone>(all: &[T], word: &str) -> T {
    all.iter().find(|v| name(v) == word).cloned().unwrap_or_else(|| panic!("no value is named {word:?}"))
}

pub(crate) fn sha(t: &str) -> String {
    sha256_hex(t.as_bytes())[..16].to_string()
}

pub(crate) fn or_null<T: ToString>(v: Option<T>) -> String {
    v.map_or_else(|| "null".to_string(), |v| v.to_string())
}

/// A Kotlin list's `toString`.
pub(crate) fn many<T: ToString>(xs: impl IntoIterator<Item = T>) -> String {
    format!("[{}]", xs.into_iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

pub(crate) fn point(p: DeskPoint) -> String {
    format!("DeskPoint(x={}, y={})", dec(p.x), dec(p.y))
}

pub(crate) fn rect(r: &DeskRect) -> String {
    format!("DeskRect(x={}, y={}, w={}, h={})", dec(r.x), dec(r.y), dec(r.w), dec(r.h))
}

fn frame(f: &Frame) -> String {
    format!("Frame(x={}, y={}, w={}, h={})", dec(f.x), dec(f.y), dec(f.w), dec(f.h))
}

fn tried<T>(r: Result<T, Thrown>, say: impl Fn(&T) -> String) -> String {
    r.map_or_else(|_| "threw".to_string(), |v| say(&v))
}

pub(crate) fn rect_of(w: &[&str]) -> DeskRect {
    DeskRect::new(real(w[0]), real(w[1]), real(w[2]), real(w[3]))
}

fn area_of(input: &Value) -> DeskArea {
    let w = words(input, "area");
    DeskArea { full: rect_of(&w), icon_columns: real(w[4]) }
}

/// `world-geometry`.
pub fn world_geometry(input: &Value) -> Value {
    match text(input, "op") {
        "hypot" => steps(input, "pairs").iter().map(|p| dec(hypot(real(p[0]), real(p[1])))).collect(),
        "flat" => {
            let said = |w: &Vec<&str>| {
                let full = rect_of(w);
                let framed = DeskArea { full, icon_columns: 0.0 }.frame(&DeskRect::new(10.0, 10.0, 20.0, 5.0));
                format!("{} {}", frame(&framed), tried(DeskArea { full, icon_columns: 9.0 }.work(), rect))
            };
            steps(input, "of").iter().map(said).collect()
        }
        "rects" => {
            let at = area_of(input);
            let said = |w: &Vec<&str>| {
                let x = rect_of(w);
                let f = Frame { x: real(w[0]) / 1000.0, y: 0.25, w: real(w[2]) / 1600.0, h: 0.3 };
                let corner = DeskPoint::new(x.right(), x.bottom());
                json!([
                    tried(x.inside(&at.full, DeskSize::new(0.0, 0.0)), rect),
                    tried(x.inside(&at.full, desk_placer::MIN), rect),
                    tried(at.work(), rect),
                    frame(&at.frame(&x)),
                    rect(&at.rect(&f)),
                    dec(x.right()),
                    dec(x.bottom()),
                    point(x.center()),
                    rect(&x.moved(3.5, -2.25)),
                    x.contains(DeskPoint::new(100.0, 50.0)).to_string(),
                    x.contains(DeskPoint::new(x.x, x.y)).to_string(),
                    x.contains(corner).to_string(),
                ])
            };
            steps(input, "rects").iter().map(said).collect()
        }
        "snap" => {
            let at = area_of(input);
            let zone = |p: &Vec<&str>| {
                or_null(snap_zones::zone(DeskPoint::new(real(p[0]), real(p[1])), &at.full).map(|z| name(&z)))
            };
            let frames = Snap::ENTRIES.iter().map(|s| rect(&snap_zones::frame(*s, &at.full)));
            steps(input, "points").iter().map(zone).chain(frames).collect()
        }
        "place" => {
            let at = area_of(input);
            let said = |w: &Vec<&str>| {
                let size = size_of(w[2]);
                let app = AppRef::parse(w[0]).expect("an app");
                let placed = desk_placer::place(&app, &at, int(w[1]), size);
                let fit = at.work().map(|work| desk_placer::comfort(&app, &work, size));
                let sized = |s: &DeskSize| format!("DeskSize(w={}, h={})", dec(s.w), dec(s.h));
                format!("{} {}", tried(placed, rect), tried(fit, sized))
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "grid" => {
            let at = area_of(input);
            let said = |w: &str| {
                let (apps, height) = (int(w), at.full.h);
                let rows = desk_grid::rows(height);
                format!(
                    "{rows} {} {} {} {}",
                    desk_grid::columns(apps, rows),
                    dec(desk_grid::width(apps, height)),
                    dec(desk_grid::area(&at, apps).icon_columns),
                    desk_grid::columns(apps, 0)
                )
            };
            words(input, "apps").into_iter().map(said).collect()
        }
        "icons" => {
            let size = |name: &str| real(input[name].as_str().expect("a size"));
            let (w, h) = (size("w"), size("h"));
            let made: Vec<String> = words(input, "made").into_iter().map(str::to_string).collect();
            let own = |c: &Vec<&str>| IconCell { app: c[0].to_string(), col: int(c[1]), row: int(c[2]) };
            let own: Vec<IconCell> = steps(input, "own").iter().map(own).collect();
            let tops: Vec<String> = (0..4).map(|col| dec(desk_grid::top(col, h))).collect();
            let measures = format!("{} {} [{}]", desk_grid::built(h), dec(desk_grid::left(2)), tops.join(", "));
            let cells = desk_grid::cells(&made, &own, w, h).into_iter();
            let cells = cells.map(|c| format!("{} {} {}", c.app, c.col, c.row));
            let drops = steps(input, "drops");
            let dropped = drops.iter().map(|at| {
                let (col, row) = desk_grid::under(real(at[0]), real(at[1]), w, h);
                format!("({col}, {row})")
            });
            std::iter::once(measures).chain(cells).chain(dropped).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

fn size_of(w: &str) -> Option<DeskSize> {
    let (a, b) = opt(w)?.split_once(' ').expect("two numbers");
    Some(DeskSize::new(real(a), real(b)))
}

fn app_of(w: &str) -> AppRef {
    match w.strip_prefix(MADE) {
        Some(slug) => AppRef::Made(slug.to_string()),
        None => BuiltInApp::of(w).expect("a built-in").app(),
    }
}

const DECISIONS: &[FocusDecision] = &[FocusDecision::Raise, FocusDecision::Behind, FocusDecision::Mark];

pub(crate) fn decision(w: &str) -> FocusDecision {
    of(DECISIONS, w)
}

fn op(w: &[&str], d: &Desk) -> DeskOp {
    let app = || w[1].to_string();
    let yes = |i: usize| w[i] == "true";
    let at = |i: usize| DeskPoint::new(real(w[i]), real(w[i + 1]));
    match w[0] {
        "open" => DeskOp::Open {
            app: app_of(w[1]),
            at: long(w[2]),
            by: w[3].to_string(),
            behind: yes(4),
            size: size_of(w[5]),
        },
        "focus" => DeskOp::Focus { app: app(), at: long(w[2]), person: yes(3) },
        "unfocus" => DeskOp::Unfocus,
        "drag-start" => DeskOp::DragStart { app: app(), pointer: at(2), at: long(w[4]) },
        "drag" => DeskOp::Drag { app: app(), dx: real(w[2]), dy: real(w[3]) },
        "drag-end" => DeskOp::DragEnd { app: app(), pointer: at(2) },
        "resize" => DeskOp::Resize { app: app(), edge: Edge::of(w[2]), dx: real(w[3]), dy: real(w[4]) },
        "maximise" => DeskOp::ToggleMaximise { app: app(), at: long(w[2]) },
        "minimise" => DeskOp::Minimise(app()),
        "snap-key" => {
            let ways = [Direction::Up, Direction::Left, Direction::Right, Direction::Down];
            DeskOp::SnapKey { app: app(), direction: of(&ways, w[2]), at: long(w[3]) }
        }
        "close" => DeskOp::Close { app: app(), person: yes(2) },
        "keep" => DeskOp::Keep { app: app(), kept: yes(2) },
        "cycle" => DeskOp::Cycle { forward: yes(1), at: long(w[2]) },
        "minimise-all" => DeskOp::MinimiseAll,
        "tidy-icons" => DeskOp::TidyIcons,
        "put-away" => DeskOp::PutAway,
        "icon" => DeskOp::MoveIcon { app: app(), col: int(w[2]), row: int(w[3]) },
        "turn-start" => DeskOp::TurnStart,
        "arrive" => DeskOp::Arrive { app: app_of(w[1]), decision: decision(w[2]), at: long(w[3]), size: size_of(w[4]) },
        "showed" => DeskOp::AiShowed,
        "made" => DeskOp::AiMadeApp(app()),
        "turn-end" => DeskOp::TurnEnd,
        "tabs" => DeskOp::Tabs(tab(&w[1..], &d.tabs)),
        other => panic!("no step {other:?}"),
    }
}

fn tab(w: &[&str], t: &BrowserTabs) -> BrowserTabs {
    let how = || Opening { at: long(w[2]), by: w[3], turn: int(w[4]), select: w[5] == "true", group: opt(w[6]) };
    match w[0] {
        "open" => t.open(w[1], &how()),
        "show" => t.show(w[1], &how()),
        "go" => t.go(w[1], w[2]),
        "back" => t.back(w[1]),
        "forward" => t.forward(w[1]),
        "close" => t.close(w[1]),
        "select" => t.select(w[1]),
        "step" => t.step(int(w[1])),
        "jump" => t.jump(int(w[1])),
        "move" => t.move_to(w[1], int(w[2])),
        "keep" => t.keep(w[1], w[2] == "true"),
        "changed" => t.changed(w[1]),
        "tidy" => desk_tidy::tidy_tabs(t, int(w[1])),
        other => panic!("no step {other:?}"),
    }
}

fn stands(d: &Desk, gone: &[String], on: &DeskArea) -> String {
    let apps = |of: Vec<&neue_core::world::desk::desk_model::DeskWindow>| many(of.iter().map(|w| &w.app));
    let mut out = desk_codec::encode(d).expect("finite");
    out.push('\n');
    out.push_str(&many([
        d.working.to_string(),
        or_null(d.ai.as_ref()),
        many(&d.closed_this_turn),
        d.facts.pages.to_string(),
        many(&d.facts.apps),
        or_null(d.facts.last.as_ref()),
        many(gone),
        many(desk_tidy::answer(d)),
        apps(d.visible()),
        apps(d.recent()),
    ]));
    for app in d.windows.iter().map(|w| w.app.as_str()).chain(["files"]) {
        out.push_str(&format!(" {} {}", d.hidden(app), d.is_open(app)));
    }
    for w in &d.windows {
        out.push('\n');
        out.push_str(&tried(w.rect(on), rect));
    }
    out
}

/// `world-desk`.
pub fn world_desk(input: &Value) -> Value {
    match text(input, "op") {
        "apps" => {
            let one = |a: BuiltInApp| {
                let (w, h) = a.comfort();
                format!("{} {} {} {} {} {}", a.id(), a.title(), a.alt(), a.pinned(), dec(w), dec(h))
            };
            let key = |k: &str| or_null(AppRef::parse(k).map(|a| a.key()));
            BuiltInApp::ENTRIES.into_iter().map(one).chain(words(input, "keys").into_iter().map(key)).collect()
        }
        "walk" => {
            let at = area_of(input);
            let mut d = desk_codec::decode(input.get("from").and_then(Value::as_str));
            let mut seen = Vec::new();
            for w in steps(input, "steps") {
                let mut gone = Vec::new();
                let mut said = "ok";
                if w[0] == "reload" {
                    d = desk_codec::decode(Some(&desk_codec::encode(&d).expect("finite")));
                } else {
                    match desk_reducer::step(&d, &op(&w, &d), &at) {
                        Ok(s) => (d, gone) = (s.desk, s.evicted),
                        Err(_) => said = "threw",
                    }
                }
                seen.push(sha(&format!("{said}{}", stands(&d, &gone, &at))));
            }
            seen.push(stands(&d, &[], &at));
            json!(seen)
        }
        other => panic!("no op {other:?}"),
    }
}

/// `world-focus`.
pub fn world_focus(input: &Value) -> Value {
    let said = |w: &Vec<&str>| {
        let yes = |i: usize| w[i] == "true";
        let p = PersonState { typing: yes(0), last_input: long(w[4]), overlay: yes(1), now: long(w[5]) };
        format!("{} {}", p.busy(), name(&focus_policy::decide(yes(2), &p, yes(3))))
    };
    steps(input, "asked").iter().map(said).collect()
}

fn tab_text(t: &Tab) -> String {
    format!(
        "Tab(id={}, address={}, back={}, forward={}, by={}, turn={}, kept={}, mark={}, opened={}, group={})",
        t.id,
        t.address,
        many(&t.back),
        many(&t.forward),
        t.by,
        t.turn,
        t.kept,
        t.mark,
        t.opened,
        or_null(t.group.as_ref())
    )
}

fn tabbed(t: &BrowserTabs) -> String {
    format!(
        "BrowserTabs(tabs={}, selected={}, next={}) {} {} {} {} {}",
        many(t.tabs.iter().map(tab_text)),
        or_null(t.selected.as_ref()),
        t.next,
        or_null(t.current().map(|c| address(&c.parsed()))),
        many((0..t.tabs.len()).map(|i| t.starts_group(i))),
        t.starts_group(usize::MAX),
        or_null(t.showing("world://home").map(|t| &t.id)),
        many(t.tabs.iter().map(Tab::by_ai))
    )
}

/// `world-tabs`.
pub fn world_tabs(input: &Value) -> Value {
    match text(input, "op") {
        "walk" => {
            let mut t = BrowserTabs::default();
            let mut seen = Vec::new();
            for w in steps(input, "steps") {
                t = tab(&w, &t);
                seen.push(sha(&tabbed(&t)));
            }
            seen.push(tabbed(&t));
            json!(seen)
        }
        "fit" => {
            let said = |w: &Vec<&str>| {
                let f = tab_strip::fit(real(w[0]), int(w[1]));
                format!("Fit(width={}, shown={}, hidden={}) {}", dec(f.width), f.shown, f.hidden, f.overflows())
            };
            steps(input, "asked").iter().map(said).collect()
        }
        "follow" => {
            let said = |w: &Vec<&str>| tab_strip::follow(int(w[0]), int(w[1]), int(w[2]), int(w[3])).to_string();
            steps(input, "asked").iter().map(said).collect()
        }
        "titles" => {
            let sets: Vec<Vec<String>> =
                steps(input, "sets").iter().map(|s| s.iter().map(|t| (*t).to_string()).collect()).collect();
            let short = |w: &Vec<&str>| {
                let max = usize::try_from(int(w[1])).unwrap_or(0);
                tab_titles::short(w[0], max, &sets[usize::try_from(int(w[2])).expect("a set")])
            };
            let clean = words(input, "clean").into_iter().map(tab_titles::clean);
            clean.chain(steps(input, "asked").iter().map(short)).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

/// `WorldAddress.toString()`.
pub(crate) fn address(a: &WorldAddress) -> String {
    match a {
        WorldAddress::Home(q) => format!("Home(q={})", or_null(q.as_ref())),
        WorldAddress::Board(id) => format!("Board(id={id})"),
        WorldAddress::File(path) => format!("File(path={path})"),
        WorldAddress::Run(t) => format!("Run(t={t})"),
        WorldAddress::Instrument(n) => format!("Instrument(name={n})"),
        WorldAddress::App(slug) => format!("App(slug={slug})"),
        WorldAddress::Unknown(raw, why) => format!("Unknown(raw={raw}, why={why})"),
    }
}

/// `world-address`.
pub fn world_address(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => {
            let said = |raw: &str| {
                let a = world_address::parse(raw);
                let written = a.format();
                format!(
                    "{} {written} {} {} {} {} {}",
                    address(&a),
                    world_address::parse(&written) == a,
                    world_address::encode(raw),
                    world_address::decode(raw),
                    or_null(world_codec::safe(raw)),
                    or_null(world_codec::lang(raw))
                )
            };
            words(input, "raw").into_iter().map(said).collect()
        }
        "runs" => {
            let homes = [None, Some(""), Some("  "), Some(" a b "), Some("q&a=1")];
            let home = |q: Option<&str>| WorldAddress::Home(q.map(str::to_string)).format();
            let run = |t: &str| WorldAddress::Run(long(t)).format();
            words(input, "times").into_iter().map(run).chain(homes.into_iter().map(home)).collect()
        }
        other => panic!("no op {other:?}"),
    }
}

fn notice(w: &[&str]) -> Option<Notice> {
    match w[1] {
        "app-made" => Some(world_notices::app_made(w[2], w[3])),
        "run-finished" => world_notices::run_finished(w[2], long(w[3]), int(w[4]), long(w[5]), w[6] == "true"),
        "run-failed" => Some(world_notices::run_failed(w[2], w[3], long(w[4]))),
        "new-pages" => world_notices::new_pages(int(w[2]), w[3] == "true", opt(w[4])),
        "ai-is-in" => Some(world_notices::ai_is_in(w[2], w[3])),
        "waiting" => Some(world_notices::waiting()),
        "app-failed" => Some(world_notices::app_failed(w[2], w[3], w[4], opt(w[5]).map(int))),
        "window-closed" => Some(world_notices::window_closed(w[2])),
        other => panic!("no notice {other:?}"),
    }
}

fn notice_text(n: &Notice) -> String {
    format!(
        "Notice(id={}, kind={}, title={}, text={}, address={}, at={}, count={}, read={})",
        n.id,
        name(&n.kind),
        n.title,
        n.text,
        or_null(n.address.as_ref()),
        n.at,
        n.count,
        n.read
    )
}

fn notices(n: &WorldNotices) -> String {
    format!(
        "WorldNotices(tray={}, toast={}, toastSince={}, held={}, lastToast={}, nextId={}) {}",
        many(n.tray.iter().map(notice_text)),
        or_null(n.toast.as_ref().map(notice_text)),
        n.toast_since,
        n.held,
        n.last_toast,
        n.next_id,
        n.unread()
    )
}

const KINDS: [NoticeKind; 8] = [
    NoticeKind::AppMade,
    NoticeKind::RunFinished,
    NoticeKind::RunFailed,
    NoticeKind::NewPages,
    NoticeKind::AiIsIn,
    NoticeKind::Waiting,
    NoticeKind::AppFailed,
    NoticeKind::WindowClosed,
];

/// `world-notices`.
pub fn world_notices(input: &Value) -> Value {
    match text(input, "op") {
        "said" => {
            let apps = || BuiltInApp::ENTRIES.iter().map(|a| a.id()).chain(["app:hand-odds"]);
            let said = |w: &Vec<&str>| match notice(w) {
                None => "null null null".to_string(),
                Some(n) => {
                    let by = many(apps().filter(|a| world_notices::answers(&n, a)));
                    format!("{} {} {by}", notice_text(&n), n.kind.action())
                }
            };
            let mut out: Vec<String> = steps(input, "asked").iter().map(said).collect();
            out.extend(KINDS.iter().map(|k| k.action().to_string()));
            out.extend([0, 999, 1_000, 1_099, 1_100, 61_950, -5].map(world_notices::seconds));
            json!(out)
        }
        "walk" => {
            let mut n = WorldNotices::default();
            let mut seen = Vec::new();
            for all in steps(input, "steps") {
                let (at, w) = (long(all[0]), &all[1..]);
                n = match w[0] {
                    "post" => notice(w).map_or_else(|| n.clone(), |it| n.post(&it, at)),
                    "tick" => n.tick(at),
                    "hold" => n.hold(w[1] == "true", at),
                    "looked" => n.looked(w[1]),
                    "acted" => n.acted(long(w[1])),
                    "dismiss" => n.dismiss(),
                    "read-all" => n.read_all(),
                    "clear" => n.clear(),
                    other => panic!("no step {other:?}"),
                };
                seen.push(sha(&notices(&n)));
            }
            seen.push(notices(&n));
            json!(seen)
        }
        other => panic!("no op {other:?}"),
    }
}

/// `world-home`.
pub fn world_home(input: &Value) -> Value {
    match text(input, "op") {
        "groups" => {
            let world = world_codec::decode(Some(text(input, "world"))).expect("a world");
            let log = world_codec::events(Some(text(input, "log")));
            let said = |g: &world_home::Group| {
                let ids = many(g.boards.iter().map(|b| &b.id));
                format!("{}|{}|{}|{ids}", g.title, or_null(g.run), g.at)
            };
            world_home::groups(&world, &log, input.get("q").and_then(Value::as_str)).iter().map(said).collect()
        }
        "summary" => {
            let said = |w: &Vec<&str>| world_home::summary(int(w[0]), int(w[1]), int(w[2]));
            steps(input, "counts").iter().map(said).collect()
        }
        "lead" => {
            let said = |w: &Vec<&str>| {
                let page = Board { kind: w[0].to_string(), payload: w[1].to_string(), ..Board::new("b") };
                or_null(page_lead::card(&page))
            };
            steps(input, "pages").iter().map(said).collect()
        }
        other => panic!("no op {other:?}"),
    }
}
