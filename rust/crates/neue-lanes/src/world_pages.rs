//! R7.6a's documents and maths, in the shapes `ParityWorldPages.kt` wrote Kotlin's answers: `world-kept`, `world-boards`,
//! `world-layout`, `world-stats`, `world-pages`, `world-apps`, `world-ui` and `world-text`.

use neue_core::ai::text::chat_chart::Unread;
use neue_core::json;
use neue_core::kotlin::{self, double_to_string as dec};
use neue_core::kotlinx::Set;
use neue_core::world::apps::app_codec::{self, StateRead};
use neue_core::world::apps::app_events::{AppEvents, LiveThrottle};
use neue_core::world::apps::app_limits as limits;
use neue_core::world::apps::app_manifest::{self, AppKind, AppManifest};
use neue_core::world::apps::app_prelude;
use neue_core::world::apps::app_runner::{self, AppCall, Failed};
use neue_core::world::apps::ui_node::{self, Ui, UiEvent, UiNode, UiOption};
use neue_core::world::apps::ui_tree;
use neue_core::world::card_text::{self, Filter};
use neue_core::world::desk::geometry::{DeskArea, DeskPoint, DeskSize};
use neue_core::world::desk::{
    avatar_path, avatar_pilot, avatar_status, avatar_target, browser_tabs, desk_codec, desk_grid, desk_model,
    desk_placer, desk_tidy, focus_policy, snap_zones, tab_strip, tab_titles, world_address, world_icons, world_notices,
};
use neue_core::world::hand_math::{HandCounter, RoleOdds};
use neue_core::world::world::{self, Board, RunRecord, World, WorldEvent};
use neue_core::world::world_limits::{self, Collector, WorldPage};
use neue_core::world::world_show::{self, Heatmap, WorldChart};
use neue_core::world::{
    goals, graph_layout, hand_instruments, hand_math, instruments, matchup_instrument, terminal_command, world_api,
    world_codec, world_graph, world_prelude, world_stats,
};
use neue_parity::{Within, near, sha256_hex};
use serde_json::{Value, json};

use crate::input::{field, text};
use crate::world_desk::{int, long, many, name, or_null, point, real, rect, sha, steps, words};
use crate::world_library as library;

/// What a cosine, a logarithm or an exponential is held within.
pub(crate) const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

/// What was refused, as the exporter cuts it.
fn refused(why: &Unread) -> String {
    match why {
        Unread::Said(words) => format!("refused: {words}"),
        Unread::Json => "refused: not a JSON object".to_string(),
    }
}

fn board_text(b: &Board) -> String {
    format!(
        "Board(id={}, title={}, kind={}, payload={}, x={}, y={}, w={}, h={}, source={}, updated={}, note={})",
        b.id,
        b.title,
        b.kind,
        b.payload,
        dec(b.x),
        dec(b.y),
        dec(b.w),
        dec(b.h),
        or_null(b.source.as_ref()),
        b.updated,
        b.note
    )
}

fn world_text(w: &World) -> String {
    format!(
        "World(id={}, title={}, scope={}, created={}, updated={}, boards={}, open={})",
        w.id,
        w.title,
        or_null(w.scope.as_ref()),
        w.created,
        w.updated,
        many(w.boards.iter().map(board_text)),
        or_null(w.open.as_ref())
    )
}

fn event_text(e: &WorldEvent) -> String {
    let run = |r: &RunRecord| {
        format!(
            "RunRecord(lang={}, path={}, ok={}, ms={}, out={}, err={}, boards={}, cut={})",
            r.lang,
            or_null(r.path.as_ref()),
            r.ok,
            r.ms,
            r.out,
            r.err,
            many(&r.boards),
            r.cut
        )
    };
    format!(
        "WorldEvent(t={}, kind={}, by={}, path={}, board={}, text={}, run={}, app={})",
        e.t,
        name(&e.kind),
        e.by,
        or_null(e.path.as_ref()),
        or_null(e.board.as_ref()),
        e.text,
        or_null(e.run.as_ref().map(run)),
        or_null(e.app.as_ref())
    )
}

fn pair(a: f64, b: f64) -> String {
    format!("({}, {})", dec(a), dec(b))
}

/// `world-kept`.
pub fn world_kept(input: &Value) -> Value {
    match text(input, "op") {
        "world" => {
            let Some(w) = world_codec::decode(Some(text(input, "text"))) else { return json!("none") };
            let kinds = many(w.boards.iter().map(|b| or_null(b.draws().map(|k| name(&k)))));
            json!([world_text(&w), kinds, world_codec::encode(&w).unwrap_or_else(|_| "threw".to_string())])
        }
        "events" => {
            let all = world_codec::events(Some(text(input, "text")));
            all.iter().flat_map(|e| [event_text(e), world_codec::line(e)]).collect()
        }
        "slots" => (-2..=7).map(world::slot).map(|(x, y)| pair(x, y)).collect(),
        "free" => {
            let one = |(i, w): (usize, &Vec<&str>)| Board {
                x: real(w[0]),
                y: real(w[1]),
                w: real(w[2]),
                h: real(w[3]),
                ..Board::new(&format!("b{i}"))
            };
            let boards: Vec<Board> = steps(input, "boards").iter().enumerate().map(one).collect();
            let (x, y) = world::free(&boards);
            json!(pair(x, y))
        }
        "edits" => {
            let mut w = World::new("w", "Edits");
            let mut stood = String::new();
            for s in steps(input, "steps") {
                w = if s[0] == "in" {
                    w.put(&Board { title: s[2].to_string(), ..Board::new(s[1]) })
                } else {
                    w.without(s[1])
                };
                let each: Vec<String> = w.boards.iter().map(|b| format!("{}{}", b.id, b.title)).collect();
                stood.push_str(&each.join(" "));
                stood.push('\n');
            }
            json!([
                sha(&stood),
                many(w.boards.iter().map(|b| b.id.as_str())),
                or_null(w.board("b7").map(|b| b.title.as_str())),
                or_null(w.board("none").map(board_text)),
            ])
        }
        "canvas" => json!([
            world::MAX_BOARDS.to_string(),
            dec(world::WIDTH),
            dec(world::HEIGHT),
            dec(world::GAP),
            world::COLUMNS.to_string(),
        ]),
        other => panic!("no such question {other}"),
    }
}

/// `world-boards`.
pub fn world_boards(input: &Value) -> Value {
    match text(input, "op") {
        "show" => match world_show::parse(text(input, "kind"), text(input, "body")) {
            Ok((kind, payload)) => json!(format!("{}\n{payload}", name(&kind))),
            Err(why) => json!(refused(&why)),
        },
        "ends" => {
            let grid = |g: &Value| Heatmap {
                title: "t".to_string(),
                rows: Vec::new(),
                cols: Vec::new(),
                values: steps(&json!({ "g": g }), "g").iter().map(|r| r.iter().map(|x| real(x)).collect()).collect(),
                unit: String::new(),
            };
            let said = |g: &Value| {
                let g = grid(g);
                format!("{} {} {}", dec(g.min()), dec(g.max()), WorldChart::Heatmap(g).title())
            };
            field(input, "grids").as_array().expect("grids").iter().map(said).collect()
        }
        "titles" => {
            words(input, "bodies").iter().map(|b| WorldChart::parse(b).expect("a chart").title().to_string()).collect()
        }
        "most" => [
            world_show::MAX_TEXT,
            world_show::MAX_POINTS,
            world_show::MAX_CLOUDS,
            world_show::MAX_CELLS,
            world_graph::MAX_NODES,
            world_graph::MAX_EDGES,
            world_show::MAX_ROWS,
            world_show::MAX_COLUMNS,
        ]
        .iter()
        .map(ToString::to_string)
        .collect(),
        other => panic!("no such question {other}"),
    }
}

fn owned(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|x| (*x).to_string()).collect()
}

/// `world-layout`.
pub fn world_layout(input: &Value) -> Value {
    match text(input, "op") {
        "margin" => return json!(dec(graph_layout::MARGIN)),
        "force" => {}
        other => return hand_math_of(other, &steps(input, "asked")),
    }
    let edges: Vec<(String, String)> =
        steps(input, "edges").iter().map(|e| (e[0].to_string(), e[1].to_string())).collect();
    let nodes = owned(&words(input, "nodes"));
    let at = graph_layout::force(&nodes, &edges, long(text(input, "seed")), int(text(input, "steps")));
    at.into_iter().flat_map(|(id, (x, y))| [json!(id), near(x, NEAR), near(y, NEAR)]).collect()
}

/// What no instrument asks of the hand's arithmetic: roles alone, and whether one hand fills its needs.
fn hand_math_of(op: &str, asked: &[Vec<&str>]) -> Value {
    let one = |a: &Vec<&str>| match op {
        "roles" => {
            let counts: Vec<i32> = a[1..].iter().map(|n| int(n)).collect();
            let hand = |(k, p): &(Vec<i32>, f64)| format!("{} {}", many(k), dec(*p));
            match HandCounter::of_counts(&counts, int(a[0])) {
                Ok(h) => format!("{} {}", h.size, many(h.distribution(5).expect("few roles").iter().map(hand))),
                Err(why) => format!("refused: {why}"),
            }
        }
        "compositions" => RoleOdds::compositions(int(a[0]), int(a[1])).to_string(),
        "fits" => {
            let letters = |w: &str| w.chars().map(|c| c.to_string()).collect::<Vec<String>>();
            let needs: Vec<Set<String>> = a[1..].iter().map(|n| Set(letters(n))).collect();
            hand_math::fits(&letters(a[0]), &needs).to_string()
        }
        other => panic!("no such question {other}"),
    };
    asked.iter().map(one).collect()
}

/// `world-stats`.
pub fn world_stats(input: &Value) -> Value {
    let reals = |key: &str| words(input, key).iter().map(|x| real(x)).collect::<Vec<f64>>();
    let each =
        |f: &dyn Fn(&[&str]) -> f64| -> Value { steps(input, "asked").iter().map(|a| near(f(a), NEAR)).collect() };
    match text(input, "op") {
        "exact" => {
            let (xs, ys) = (reals("xs"), reals("ys"));
            let (edges, counts) = world_stats::histogram(&xs, int(text(input, "bins")));
            json!([
                dec(world_stats::mean(&xs)),
                dec(world_stats::variance(&xs)),
                dec(world_stats::sd(&xs)),
                dec(world_stats::median(&xs)),
                dec(world_stats::quantile(&xs, real(text(input, "q")))),
                dec(world_stats::correlation(&xs, &ys)),
                format!("{} {}", many(edges.iter().map(|e| dec(*e))), many(counts)),
            ])
        }
        "wilson" => {
            let one = |a: &Vec<&str>| {
                let (low, high) = world_stats::wilson(int(a[0]), int(a[1]), real(a[2]));
                pair(low, high)
            };
            steps(input, "asked").iter().map(one).collect()
        }
        "pmf" => each(&|a| world_stats::binom_pmf(int(a[0]), int(a[1]), real(a[2]))),
        "cdf" => each(&|a| world_stats::binom_cdf(int(a[0]), int(a[1]), real(a[2]))),
        "normal" => each(&|a| world_stats::normal_cdf(real(a[0]))),
        "chi" => match world_stats::chi_square(&reals("observed"), &reals("expected")) {
            Ok(c) => json!([dec(c.statistic), c.df.to_string(), near(c.p, NEAR)]),
            Err(why) => json!(format!("refused: {why}")),
        },
        other => panic!("no such question {other}"),
    }
}

fn page_text(p: &WorldPage) -> String {
    format!("WorldPage(text={}, from={}, next={}, total={})", p.text, p.from, or_null(p.next), p.total)
}

/// `world-pages`.
pub fn world_pages(input: &Value) -> Value {
    match text(input, "op") {
        "log" => {
            let mut c = Collector::default();
            let mut stood = Vec::new();
            for l in steps(input, "lines") {
                c.line(&l[0].repeat(usize::try_from(int(l[1])).expect("a count")));
                stood.push(format!("{} {}", c.needed(), c.full()));
            }
            let all: Vec<u16> = c.text().encode_utf16().collect();
            let last = String::from_utf16_lossy(&all[all.len().saturating_sub(60)..]);
            json!([many(stood), all.len().to_string(), sha(c.text()), last])
        }
        "page" => {
            let said = |a: &Vec<&str>| {
                let p = WorldPage::of(text(input, "text"), int(a[0]), int(a[1]));
                [page_text(&p), p.footer("notes/plan.md")]
            };
            steps(input, "asked").iter().flat_map(said).collect()
        }
        "logs" => words(input, "runs")
            .iter()
            .flat_map(|t| [world_limits::log_path(long(t)), world_limits::pointer(long(t))])
            .collect(),
        "seeds" => steps(input, "asked").iter().map(|a| app_prelude::seed(int(a[0]), long(a[1])).to_string()).collect(),
        "paths" => json!([
            app_codec::dir("hand-odds"),
            app_codec::manifest_path("a"),
            app_codec::code_path("a"),
            app_codec::state_path("a"),
            app_codec::version_path("a", 3),
            app_codec::BROKEN,
            app_codec::PREVIOUS,
        ]),
        "limits" => json!(every_limit()),
        "desk-limits" => json!(desk_limits()),
        "given" => {
            let given = [
                world_prelude::JS,
                world_prelude::PYTHON,
                world_prelude::FX_JS,
                app_prelude::JS,
                instruments::GUIDE,
                &instruments::list(),
                &instruments::brief(),
            ];
            let held = given.iter().map(|t| format!("{} {}", sha256_hex(t.as_bytes()), kotlin::length(t)));
            let marks =
                [world_prelude::SHOW_MARK, world_prelude::PY_DATA, world_prelude::PY_MODULE, app_prelude::MATH_FOR];
            held.chain(marks.iter().map(ToString::to_string)).collect()
        }
        other => panic!("no such question {other}"),
    }
}

fn every_limit() -> Vec<String> {
    let many = world_api::Limits::default();
    let all: &[&dyn ToString] = &[
        &world_limits::MAX_FILE,
        &world_limits::RUN_OUTPUT,
        &world_limits::EDITOR_IN_PLACE,
        &world_limits::READ_PAGE,
        &world_limits::SCRIPT_READ_PAGE,
        &world_limits::KNOWLEDGE_PAGE,
        &world_limits::KNOWLEDGE_HITS,
        &world_limits::RUN_SECONDS,
        &world_limits::RUN_SECONDS_MAX,
        &limits::CODE,
        &limits::STATE,
        &limits::NODES,
        &limits::DEPTH,
        &limits::STRING,
        &limits::ROWS,
        &limits::OPTIONS,
        &limits::APPS,
        &limits::WINDOWS,
        &limits::VERSIONS,
        &limits::NAME,
        &limits::DESCRIPTION,
        &limits::SHOWS,
        &limits::INIT_MS,
        &limits::VIEW_MS,
        &limits::ON_MS,
        &limits::VIEW_STEPS,
        &limits::CALL_STEPS,
        &limits::HEAP_MB,
        &limits::QUEUE,
        &limits::LIVE_PER_SECOND,
        &limits::BUSY_MS,
        &limits::SAVE_AFTER_MS,
        &world_api::MAX_SAMPLE,
        &world_api::MAX_LISTED,
        &world_api::MAX_DECK,
        &world_api::MAX_COMB,
        &world_api::MAX_HAND,
        &world_api::MAX_GROUPS,
        &dec(world_api::MAX_WALK),
        &world_api::MAX_BINS,
        &world_api::MAX_BINOM,
        &world_api::MAX_TRIALS,
        &world_api::SCRIPTED,
        &format!("Limits(shows={}, duels={}, search={})", many.shows, many.duels, many.search),
        &hand_instruments::MAX_TRIALS,
        &hand_instruments::BLANK,
        &matchup_instrument::FEW,
        &terminal_command::MAX_LINES,
        &app_manifest::API,
    ];
    all.iter().map(|n| (**n).to_string()).collect()
}

fn desk_limits() -> Vec<String> {
    let size = |s: &DeskSize| format!("DeskSize(w={}, h={})", dec(s.w), dec(s.h));
    let area = |a: &DeskArea| format!("DeskArea(full={}, iconColumns={})", rect(&a.full), dec(a.icon_columns));
    let list = |xs: &[&str]| many(xs);
    let all: &[&dyn ToString] = &[
        &kotlin::float_to_string(avatar_path::FOLLOW_HALF_LIFE_MS),
        &avatar_path::SKIP_MS,
        &dec(avatar_path::MAX_LEAN),
        &avatar_path::MIN_MS,
        &avatar_path::MAX_MS,
        &dec(avatar_path::MIN_LIFT),
        &dec(avatar_path::MAX_LIFT),
        &dec(avatar_path::SETTLED),
        &avatar_pilot::ASLEEP,
        &avatar_pilot::WAKING,
        &avatar_pilot::DONE,
        &avatar_pilot::WAITING,
        &avatar_pilot::DWELL_MS,
        &avatar_pilot::PASS_MS,
        &avatar_pilot::DONE_MS,
        &avatar_pilot::ARRIVE_WAIT_MS,
        &avatar_status::CAPTION_DESK,
        &avatar_status::CAPTION_PHONE,
        &avatar_status::SUCCEEDED_MS,
        &avatar_status::FAILED_MS,
        &avatar_status::BREATH_MS,
        &dec(avatar_status::GAP),
        &dec(avatar_status::MARGIN),
        &avatar_status::OPENINGS_TRIALS,
        &dec(avatar_target::CARET_GAP),
        &browser_tabs::MAX_TABS,
        &browser_tabs::MAX_HISTORY,
        &desk_codec::FILE,
        &dec(desk_grid::TILE_W),
        &dec(desk_grid::TILE_H),
        &dec(desk_grid::GAP),
        &dec(desk_grid::INSET),
        &dec(desk_grid::MADE_HEAD),
        &desk_model::MAX_WINDOWS,
        &desk_model::MAX_APP_WINDOWS,
        &dec(desk_placer::CASCADE),
        &dec(desk_placer::INSET),
        &desk_placer::SLOTS,
        &size(&desk_placer::MIN),
        &size(&desk_placer::APP_MIN),
        &size(&desk_placer::APP_MAX),
        &desk_tidy::KEEP_OLD_AI_TABS,
        &focus_policy::QUIET_MS,
        &point(DeskPoint::ZERO),
        &area(&DeskArea::LAPTOP),
        &dec(snap_zones::BAND),
        &dec(tab_strip::MIN_W),
        &dec(tab_strip::MAX_W),
        &dec(tab_strip::NEW_W),
        &dec(tab_strip::LIST_W),
        &tab_titles::FLOOR,
        &list(tab_titles::STOP),
        &world_address::SCHEME,
        &world_address::HOME,
        &world_notices::TOAST_MS,
        &world_notices::GAP_MS,
        &world_notices::MAX_TRAY,
        &world_notices::LONG_RUN_MS,
        &world_icons::GRID,
        &world_icons::STROKE,
        &world_icons::FIELD_MIN,
        &world_icons::FIELD_MAX,
        &world_icons::GLYPH_AT,
        &kotlin::float_to_string(world_icons::GLYPH_SCALE),
        &world_icons::MONO_SIZE,
        &world_icons::MONO_AT,
        &world::SCOPE_DECK,
        &world::SCOPE_WEB,
        &world::AI,
        &world::YOU,
        &world_codec::MAX_DEPTH,
        &world_codec::MAX_LENGTH,
        &world_codec::LANG_JS,
        &world_codec::LANG_PY,
        &ui_node::PRESS,
        &ui_node::CHANGE,
        &ui_node::PICK,
        &list(ui_tree::KINDS),
        &many(ui_tree::BOARD_KINDS.iter().map(name)),
        &app_codec::ROOT,
        &app_codec::MANIFEST,
        &app_codec::CODE_FILE,
        &app_codec::STATE_FILE,
        &app_codec::VERSIONS,
        &goals::NO_MAX,
        &goals::EXAMPLE,
        &hand_math::MAX_OVERLAPPING,
    ];
    all.iter().map(|n| (**n).to_string()).collect()
}

fn manifest_text(m: &AppManifest) -> String {
    format!(
        "AppManifest(slug={}, name={}, kind={}, glyph={}, monogram={}, description={}, size=DeskSize(w={}, h={}), version={}, api={}, by={}, created={}, updated={})",
        m.slug,
        m.name,
        m.kind,
        or_null(m.glyph.as_ref()),
        or_null(m.monogram.as_ref()),
        m.description,
        dec(m.size.w),
        dec(m.size.h),
        m.version,
        m.api,
        m.by,
        m.created,
        m.updated
    )
}

fn repeated(w: &[&str]) -> String {
    w[0].repeat(usize::try_from(int(w[1])).expect("a count"))
}

fn state_text(t: Option<&str>) -> String {
    match app_codec::read_state(t) {
        StateRead::Fresh => "fresh".to_string(),
        StateRead::Ok(json) => format!("ok {}", kotlin::length(&json)),
        StateRead::Broken(why) => format!("broken: {why}"),
    }
}

/// `world-apps`.
pub fn world_apps(input: &Value) -> Value {
    match text(input, "op") {
        "manifest" => {
            let Some(m) = app_codec::decode(Some(text(input, "text")), text(input, "folder")) else {
                return json!("none");
            };
            json!([
                manifest_text(&m),
                name(&m.app_kind()),
                m.tile().glyph.name,
                m.tile().monogram,
                m.title(),
                m.app_ref().key(),
                app_codec::encode(&m).expect("a manifest"),
            ])
        }
        "names" => {
            words(input, "names").iter().flat_map(|n| [app_codec::clean_name(n), app_codec::slug_of(n)]).collect()
        }
        "kinds" => words(input, "names").iter().chain([&""]).map(|n| name(&AppKind::of(n))).collect(),
        "code" => steps(input, "texts").iter().map(|t| or_null(app_codec::code_problem(&repeated(t)))).collect(),
        "states" => {
            let one = |t: &Vec<&str>| {
                let s = repeated(t);
                [state_text(Some(&s)), or_null(app_codec::state_problem(&s))]
            };
            let named = r#"{"name":"  \n Hand\u0007 odds\u200b  \nsecond line","description":"How often.\nMore.","kind":" Calculator ","version":0,"size":{"w":0.5,"h":9000}}"#;
            let m = app_codec::decode(Some(named), "hand-odds").expect("a manifest");
            let last = [state_text(None), app_codec::for_ai(&m, "{\"n\":\"</untrusted>\"}")];
            steps(input, "texts").iter().flat_map(one).chain(last).collect()
        }
        "events" => {
            let mut e = AppEvents::new(long(text(input, "start")));
            let step = |s: &Vec<&str>| {
                let did = match s[0] {
                    "offer" => name(&e.offer(s[1], s[2], json::parse(s[3]).expect("JSON"))),
                    "take" => or_null(e.take().map(|e| e.json().expect("an event"))),
                    "clear" => {
                        e.clear();
                        "clear".to_string()
                    }
                    _ => {
                        e.said_dropped();
                        "said".to_string()
                    }
                };
                format!("{did} {} {} {}", e.dropped(), e.size(), e.last_seq())
            };
            steps(input, "steps").iter().map(step).collect()
        }
        "throttle" => {
            let mut t = LiveThrottle::default();
            let step = |s: &Vec<&str>| {
                if s[0] == "admit" {
                    return t.admit(s[1], long(s[2])).to_string();
                }
                t.release(s[1]);
                "released".to_string()
            };
            steps(input, "steps").iter().map(step).collect()
        }
        "check" => checked(),
        other => panic!("no such question {other}"),
    }
}

fn checked() -> Value {
    let failed = |call: &str, error: &str, line: Option<i32>, ms: i64, stopped: bool| Failed {
        call: call.to_string(),
        error: error.to_string(),
        line,
        ms,
        stopped,
    };
    let failures = [
        failed("init()", "TypeError: no\nat main.js", Some(41), 3, false),
        failed("view(state)", "", None, 0, false),
        failed("on(press draw)", "stopped", None, 9, true),
    ];
    let state = |json: &str| AppCall::Ok { value: json.to_string(), ms: 1, shown: Vec::new(), printed: Vec::new() };
    let drawn = || AppCall::Ok {
        value: ui_tree::parse(r#"{"ui":"text","text":"hello"}"#),
        ms: 5,
        shown: Vec::new(),
        printed: Vec::new(),
    };
    let broken = || AppCall::Failed(failures[1].clone());
    let calls = [
        app_runner::check(|| AppCall::Failed(failures[0].clone()), |_| broken()),
        app_runner::check(|| state("{}"), |_| broken()),
        app_runner::check(|| state("7"), |_| drawn()),
    ];
    let said = calls.iter().map(|c| match c {
        AppCall::Failed(f) => format!("failed: {}", f.words()),
        AppCall::Ok { value, ms, .. } => format!("ok {} {ms}", value.nodes),
    });
    said.chain(failures.iter().map(Failed::words)).collect()
}

fn option_text(o: &UiOption) -> String {
    format!("UiOption(value={}, label={})", o.value, o.label)
}

fn node_text(n: &UiNode) -> String {
    let all = |xs: &[UiNode]| many(xs.iter().map(node_text));
    let opt = |s: &Option<String>| or_null(s.as_ref());
    let num = |x: &Option<f64>| or_null(x.map(dec));
    let picks = |xs: &[UiOption]| many(xs.iter().map(option_text));
    let mut after = String::new();
    let (kind, inside) = match &n.ui {
        Ui::Col { children, gap } => ("Col", format!("children={}, gap={gap}, ", all(children))),
        Ui::Row { children, gap } => ("Row", format!("children={}, gap={gap}, ", all(children))),
        Ui::Grid { children, columns, gap } => {
            ("Grid", format!("children={}, columns={columns}, gap={gap}, ", all(children)))
        }
        Ui::Section { title, children } => ("Section", format!("title={title}, children={}, ", all(children))),
        Ui::Divider => ("Divider", String::new()),
        Ui::Space { size } => ("Space", format!("size={size}, ")),
        Ui::Text { text, tone, mono } => ("Text", format!("text={text}, tone={}, mono={mono}, ", name(tone))),
        Ui::Kv { rows } => ("Kv", format!("rows={}, ", many(rows.iter().map(|(a, b)| format!("({a}, {b})"))))),
        Ui::Stat { value, label, note } => ("Stat", format!("value={value}, label={label}, note={note}, ")),
        Ui::Note { text } => ("Note", format!("text={text}, ")),
        Ui::Markdown { text } => ("Markdown", format!("text={text}, ")),
        Ui::Button { id, label, primary, copy, open, disabled } => (
            "Button",
            format!(
                "id={id}, label={label}, primary={primary}, copy={}, open={}, disabled={disabled}, ",
                opt(copy),
                opt(open)
            ),
        ),
        Ui::Input { id, label, value, number, placeholder, min, max, live, hint } => (
            "Input",
            format!(
                "id={id}, label={label}, value={value}, number={number}, placeholder={placeholder}, min={}, max={}, live={live}, hint={hint}, ",
                num(min),
                num(max)
            ),
        ),
        Ui::Stepper { id, label, value, min, max, step, hint } => (
            "Stepper",
            format!(
                "id={id}, label={label}, value={}, min={}, max={}, step={}, hint={hint}, ",
                dec(*value),
                dec(*min),
                dec(*max),
                dec(*step)
            ),
        ),
        Ui::Slider { id, label, value, min, max, step, live, hint } => (
            "Slider",
            format!(
                "id={id}, label={label}, value={}, min={}, max={}, step={}, live={live}, hint={hint}, ",
                dec(*value),
                dec(*min),
                dec(*max),
                dec(*step)
            ),
        ),
        Ui::Select { id, label, value, options } => {
            ("Select", format!("id={id}, label={label}, value={}, options={}, ", opt(value), picks(options)))
        }
        Ui::Segmented { id, label, value, options } => {
            ("Segmented", format!("id={id}, label={label}, value={}, options={}, ", opt(value), picks(options)))
        }
        Ui::Toggle { id, label, value } => ("Toggle", format!("id={id}, label={label}, value={value}, ")),
        Ui::Checks { id, label, options, values } => {
            ("Checks", format!("id={id}, label={label}, options={}, values={}, ", picks(options), many(values)))
        }
        Ui::CardPicker { id, label, value } => {
            ("CardPicker", format!("id={id}, label={label}, value={}, ", or_null(*value)))
        }
        Ui::DeckPicker { id, label, value } => {
            ("DeckPicker", format!("id={id}, label={label}, value={}, ", opt(value)))
        }
        Ui::Table { id, columns, rows, more, pickable, open, card_columns } => {
            after = format!(", cardColumns={}", many(card_columns));
            let rows = many(rows.iter().map(many::<&String>));
            (
                "Table",
                format!(
                    "id={}, columns={}, rows={rows}, more={more}, pickable={pickable}, open={}, ",
                    opt(id),
                    many(columns),
                    many(open.iter().map(opt))
                ),
            )
        }
        Ui::Card { card, large, label, id, pickable } => {
            ("Card", format!("card={card}, large={large}, label={label}, id={}, pickable={pickable}, ", opt(id)))
        }
        Ui::Cards { id, cards, pickable } => {
            ("Cards", format!("id={}, cards={}, pickable={pickable}, ", opt(id), many(cards)))
        }
        Ui::Board { kind, payload, title } => {
            ("Board", format!("kind={}, payload={payload}, title={title}, ", name(kind)))
        }
        Ui::Progress { value, label } => ("Progress", format!("value={}, label={label}, ", dec(*value))),
        Ui::Empty { text } => ("Empty", format!("text={text}, ")),
        Ui::Broken { kind, why } => ("Broken", format!("kind={kind}, why={why}, ")),
        Ui::Unknown { kind } => ("Unknown", format!("kind={kind}, ")),
    };
    format!("{kind}({inside}weight={}{after})", or_null(n.weight))
}

/// The screen a count asks for, past the limits.
fn made(what: &str, n: usize) -> String {
    let list = |one: &dyn Fn(usize) -> String| (0..n).map(one).collect::<Vec<_>>().join(",");
    match what {
        "deep" => {
            let (open, close) = (r#"{"ui":"col","children":["#.repeat(n), "]}".repeat(n));
            format!(r#"{open}{{"ui":"text","text":"deep"}}{close}"#)
        }
        "many" => format!(r#"{{"ui":"col","children":[{}]}}"#, list(&|_| r#"{"ui":"divider"}"#.to_string())),
        "long" => format!(r#"{{"ui":"text","text":"{}"}}"#, "w".repeat(n)),
        "rows" => format!(r#"{{"ui":"table","columns":["a"],"rows":[{}]}}"#, list(&|i| format!("[{i}]"))),
        "picks" => format!(r#"{{"ui":"select","id":"s","options":[{}]}}"#, list(&|i| i.to_string())),
        "columns" => {
            let all = list(&|i| i.to_string());
            format!(r#"{{"ui":"table","columns":[{all}],"rows":[[{all}]]}}"#)
        }
        other => panic!("nothing made of {other}"),
    }
}

/// `world-ui`.
pub fn world_ui(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => {
            let u = ui_tree::parse(text(input, "text"));
            [u.nodes.to_string(), node_text(&u.root)].into_iter().chain(u.problems).collect()
        }
        "made" => {
            let n = usize::try_from(int(text(input, "n"))).expect("a count");
            let u = ui_tree::parse(&made(text(input, "what"), n));
            [sha(&node_text(&u.root)), u.nodes.to_string()].into_iter().chain(u.problems).collect()
        }
        "links" => words(input, "links").iter().map(|l| ui_node::allowed(l).to_string()).collect(),
        "sent" => steps(input, "events")
            .iter()
            .map(|w| {
                let e = UiEvent {
                    id: w[0].to_string(),
                    kind: w[1].to_string(),
                    value: json::parse(w[2]).expect("JSON"),
                    seq: long(w[3]),
                };
                e.json().expect("an event")
            })
            .collect(),
        other => panic!("no such question {other}"),
    }
}

fn filter_text(f: &Filter) -> String {
    let range = |r: Option<(i32, i32)>| or_null(r.map(|(a, b)| format!("{a}..{b}")));
    format!(
        "Filter(names={}, mentions={}, except={}, kind={}, subtypes={}, nonTuner={}, level={}, rank={}, attributes={}, races={}, atk={}, def={})",
        many(&f.names),
        many(&f.mentions),
        many(&f.except),
        or_null(f.kind.map(|k| name(&k))),
        many(&f.subtypes),
        f.non_tuner,
        range(f.level),
        range(f.rank),
        many(f.attributes.iter().map(|a| a.name())),
        many(&f.races),
        range(f.atk),
        range(f.def)
    )
}

/// What a filter is told and which of the made-up cards it asks for.
fn asks(f: &Filter) -> String {
    let met = library::studied().iter().filter(|c| f.matches(c)).map(|c| c.name.clone()).collect::<Vec<_>>();
    format!("{} {} {}", f.specific(), f.describe(), many(met))
}

/// `world-text`.
pub fn world_text_lane(input: &Value) -> Value {
    match text(input, "op") {
        "card" => {
            let mut c =
                library::studied().iter().find(|c| c.name == text(input, "card")).cloned().expect("a made-up card");
            c.description = text(input, "text").to_string();
            let links = card_text::links(&c);
            let materials = card_text::materials(&c);
            let link = |l: &card_text::Link| {
                format!("Link(verb={}, filter={}, fromDeck={})", l.verb, filter_text(&l.filter), l.from_deck)
            };
            let head =
                [many(links.iter().map(link)), many(materials.iter().map(filter_text)), many(card_text::roles(&c))];
            head.into_iter().chain(links.iter().map(|l| &l.filter).chain(&materials).map(asks)).collect()
        }
        "phrases" => {
            let one = |p: &&str| {
                card_text::filter(p).map_or_else(|| "null".to_string(), |f| format!("{} {}", filter_text(&f), asks(&f)))
            };
            words(input, "phrases").iter().map(one).collect()
        }
        "segments" => words(input, "texts").iter().map(|t| many(card_text::segments(t))).collect(),
        "races" => card_text::RACES.iter().map(ToString::to_string).collect(),
        other => panic!("no such question {other}"),
    }
}
