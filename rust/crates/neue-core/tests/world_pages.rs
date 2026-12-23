//! `:core`'s tests of the World's pages, its files, its maths and its Terminal, transcribed whole: `CardFieldsTest`,
//! `GoalWordsTest`, `InstrumentFormTest`, `TerminalCommandTest` and `WorldTest.kt`'s five classes. A real card's name in
//! Kotlin's test is a made-up one here.
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::ai::report::book::engine_layout::EngineLayout;
use neue_core::ai::report::reader_guide::Edge;
use neue_core::ai::text::chat_chart;
use neue_core::json::{self, Element, Object};
use neue_core::world::apps::ui_node::Ui;
use neue_core::world::apps::ui_tree;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::terminal_command::{self as terminal, TerminalCommand, TerminalHistory};
use neue_core::world::world::{self, Board, BoardKind, EventKind, RunRecord, World, WorldEvent};
use neue_core::world::world_graph::WorldGraph;
use neue_core::world::world_show::{self, Heatmap, Scatter, WorldChart, WorldTable};
use neue_core::world::world_stats::{self as stats, Z95};
use neue_core::world::{goals, graph_layout, instrument_form, instruments, world_codec};

fn near(expected: f64, actual: f64, eps: f64) {
    assert!((expected - actual).abs() < eps, "expected {expected}, was {actual}");
}

fn shown(kind: &str, body: &str) -> (BoardKind, String) {
    world_show::parse(kind, body).expect("a page")
}

fn chart(body: &str) -> WorldChart {
    WorldChart::parse(body).expect("a chart")
}

fn bars(body: &str) -> chat_chart::Chart {
    match chart(body) {
        WorldChart::Bars(c) => c,
        other => panic!("no bars: {other:?}"),
    }
}

fn table(body: &str) -> WorldTable {
    WorldTable::parse(body).expect("a table")
}

// ---- CardFieldsTest ----

#[test]
fn a_chart_whose_labels_are_cards_says_so_and_keeps_it() {
    let (kind, payload) = shown(
        "chart",
        r#"{"type":"hbar","cards":true,"labels":["Quiet Frost & Gentle Dawn","Bell \"C\""],"series":[{"name":"seen","values":[38.1,31]}],"unit":"%"}"#,
    );
    assert_eq!(kind, BoardKind::Chart);
    assert!(bars(&payload).cards);
    // Twice through: what was checked is what is drawn.
    assert_eq!(chart(&payload).encode(), payload);
    // Unsaid, a chart's labels are words.
    let plain = shown("chart", r#"{"labels":["a"],"series":[{"values":[1]}]}"#).1;
    assert!(!bars(&plain).cards);
    assert!(!plain.contains("cards"), "an older build's payload is unchanged");
}

#[test]
fn a_table_names_its_card_columns_by_index_or_name() {
    let by_index = r#"{"columns":["Card","Copies"],"rows":[["Quiet Frost & Gentle Dawn","3"]],"cards":[0]}"#;
    assert_eq!(table(by_index).cards, [0]);
    assert_eq!(table(r#"{"columns":["Copies","Card"],"rows":[["3","Frost"]],"cards":["card"]}"#).cards, [1]);
    assert_eq!(table(r#"{"columns":["Card"],"rows":[["Frost"]],"cards":true}"#).cards, [0]);
    // A column that is not there, or nothing said: no cards.
    assert!(table(r#"{"columns":["Card"],"rows":[["Frost"]],"cards":[4,"Nope"]}"#).cards.is_empty());
    assert!(table(r#"{"columns":["Card"],"rows":[["Frost"]]}"#).cards.is_empty());
    // Round trip.
    let payload = shown("table", r#"{"columns":["Card","Copies"],"rows":[["Frost","3"]],"cards":["Card"]}"#).1;
    assert_eq!(table(&payload).cards, [0]);
    assert_eq!(table(&payload).encode(), payload);
}

#[test]
fn an_app_draws_a_card_by_name_or_passcode() {
    let root = |text: &str| ui_tree::parse(text).root.ui;
    let small = root(r#"{"ui":"card","card":"Quiet Frost & Gentle Dawn","label":"The hand trap"}"#);
    let named = |card: &str, large, label: &str, id: Option<&str>, pickable| Ui::Card {
        card: card.to_string(),
        large,
        label: label.to_string(),
        id: id.map(str::to_string),
        pickable,
    };
    assert_eq!(small, named("Quiet Frost & Gentle Dawn", false, "The hand trap", None, false));
    let large = root(r#"{"ui":"card","card":900000004,"size":"large","id":"pick","pickable":true}"#);
    assert_eq!(large, named("900000004", true, "", Some("pick"), true));
    // No card: drawn in its place as why.
    assert!(matches!(root(r#"{"ui":"card"}"#), Ui::Broken { .. }));
}

#[test]
fn an_apps_table_marks_its_card_columns() {
    let columns = |text: &str| match ui_tree::parse(text).root.ui {
        Ui::Table { card_columns, .. } => card_columns,
        other => panic!("no table: {other:?}"),
    };
    let marked = r#"{"ui":"table","columns":["Card","Odds"],"rows":[["Frost","38%"]],"cards":["Card"]}"#;
    assert_eq!(columns(marked), [0]);
    let plain = r#"{"ui":"table","columns":["Card","Odds"],"rows":[["Frost","38%"]]}"#;
    assert!(columns(plain).is_empty(), "a cell is a card only when it is said to be");
}

#[test]
fn a_charts_values_share_their_places() {
    let labels = chat_chart::labels;
    assert_eq!(labels(&[38.1, 31.0, 12.9], "%"), ["38.1%", "31.0%", "12.9%"]);
    assert_eq!(labels(&[33.76, 39.43, 44.78], ""), ["33.76", "39.43", "44.78"]);
    assert_eq!(labels(&[5.0, 60.0], ""), ["5", "60"]);
    assert_eq!(labels(&[-1.5, 2.25], "ms"), ["-1.50 ms", "2.25 ms"]);
    assert_eq!(chat_chart::fixed(0.07, 2), "0.07");
}

// ---- GoalWordsTest ----

#[test]
fn the_quotes_that_hold_a_name_go_and_the_signs_are_spaced() {
    assert_eq!(goals::words("\"Starters\">=1"), "Starters \u{2265} 1");
    let example = "Starters \u{2265} 1 & Hand traps \u{2265} 1 | Extenders \u{2265} 2";
    assert_eq!(goals::words(goals::EXAMPLE), example);
    assert_eq!(goals::words("\"Salt and Iron Dragon\"=0"), "Salt and Iron Dragon = 0");
    assert_eq!(goals::words("Bricks<2"), "Bricks < 2");
    assert_eq!(goals::words("Bricks <= 2"), "Bricks \u{2264} 2");
    assert_eq!(goals::words("any(Frost, Bell)>=1"), "any(Frost, Bell) \u{2265} 1");
}

#[test]
fn the_default_conditions_read_as_words() {
    // What the instruments ask when no condition is given: each group at least once, its name quoted.
    assert_eq!(goals::words("\"Hand traps\">=1"), "Hand traps \u{2265} 1");
    assert_eq!(goals::words("Starters"), "Starters", "nothing to change");
}

// ---- InstrumentFormTest ----

fn sorted(all: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all: Vec<String> = all.into_iter().collect();
    all.sort_unstable();
    all
}

#[test]
fn every_instrument_has_a_form() {
    let forms: Vec<&str> = instrument_form::ALL.iter().map(|f| f.instrument).collect();
    assert_eq!(instruments::names(), forms);
}

#[test]
fn every_argument_of_every_instrument_has_a_field() {
    for spec in instruments::SPECS {
        let declared = instrument_form::declared(spec);
        assert!(!declared.is_empty(), "{} declares no arguments?", spec.name);
        let form = instrument_form::of(spec.name).expect("a form");
        let fields = form.fields.iter().map(|f| f.name.to_string());
        assert_eq!(sorted(declared), sorted(fields), "{}", spec.name);
    }
}

#[test]
fn the_arguments_are_read_off_the_specs_words() {
    let declared = |name: &str| {
        let spec = instruments::SPECS.iter().find(|s| s.name == name).expect("an instrument");
        sorted(instrument_form::declared(spec))
    };
    let set = |names: &[&str]| sorted(names.iter().map(ToString::to_string));
    let openings = ["deck", "conditions", "groups", "goal", "trials", "seed", "samples"];
    assert_eq!(declared("openings"), set(&openings));
    let ratios = ["deck", "condition", "card", "group", "grow", "from", "to", "cut", "also", "keep_size", "groups"];
    assert_eq!(declared("ratios"), set(&ratios));
    assert_eq!(declared("siding"), set(&["deck", "out", "in", "conditions", "groups"]));
}

#[test]
fn a_form_turns_what_was_typed_into_arguments() {
    let args = |name: &str, typed: &[(&str, &str)]| {
        let typed: Vec<(String, String)> = typed.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
        instrument_form::of(name).expect("a form").args(&typed)
    };
    let read = |text: &str| json::parse(text).expect("json");
    let typed = [("deck", "d1"), ("conditions", "Starters>=1\n\n Hand traps>=1 "), ("trials", "1000"), ("seed", "")];
    let a = args("openings", &typed).expect("arguments");
    assert_eq!(a.get("deck"), Some(&Element::string("d1")));
    assert_eq!(a.get("conditions"), Some(&read(r#"["Starters>=1","Hand traps>=1"]"#)));
    assert_eq!(a.get("trials"), Some(&Element::literal("1000")));
    assert_eq!(a.get("seed"), None, "a blank field leaves the instrument's default");
    assert!(args("openings", &[("trials", "lots")]).is_err());
    assert!(args("openings", &[("trials", "2000000")]).is_err(), "past its bound");
    let typed = [("roles", r#"{"Starters":[8,15]}"#), ("size", "40-42"), ("turn", "first")];
    let roles = args("optimize", &typed).expect("arguments");
    assert!(matches!(roles.get("roles"), Some(Element::Object(_))));
    assert_eq!(roles.get("size"), Some(&read("[40,42]")));
    assert!(args("optimize", &[("roles", "{nope")]).is_err());
    let combos = args("combos", &[("combos", r#"[{"name":"x","needs":["A"]}]"#)]).expect("arguments");
    assert!(matches!(combos.get("combos"), Some(Element::Array(_))));
    let w = args("card_web", &[("include", "main, side")]).expect("arguments");
    assert_eq!(w.get("include"), Some(&read(r#"["main","side"]"#)));
    let d = args("draws", &[("extra", "1, 1, 2")]).expect("arguments");
    assert_eq!(d.get("extra"), Some(&read("[1,1,2]")));
}

// ---- TerminalCommandTest ----

#[test]
fn the_commands() {
    let owned = |s: &str| s.to_string();
    let parse = terminal::parse;
    assert_eq!(parse("run openings.js"), TerminalCommand::Run(owned("openings.js")));
    assert_eq!(parse("  run   lib/sim.py "), TerminalCommand::Run(owned("lib/sim.py")));
    let js = "1 - ygo.atLeast(40, 3, 5, 1)";
    assert_eq!(parse(&format!("js {js}")), TerminalCommand::Js(owned(js)));
    assert_eq!(parse("py print(1 + 1)"), TerminalCommand::Py(owned("print(1 + 1)")));
    let TerminalCommand::Tool(name, args) = parse(r#"tool openings {"deck":"open","trials":0}"#) else {
        panic!("no tool")
    };
    assert_eq!(name, "openings");
    assert_eq!(args.get("deck"), Some(&Element::string("open")));
    assert_eq!(parse("tool composition"), TerminalCommand::Tool(owned("composition"), Object::default()));
    let board = WorldAddress::Board(owned("b3-9f2k"));
    assert_eq!(parse("open world://boards/b3-9f2k"), TerminalCommand::Open(board));
    assert_eq!(parse("ls"), TerminalCommand::Ls(None));
    assert_eq!(parse("ls lib"), TerminalCommand::Ls(Some(owned("lib"))));
    assert_eq!(parse("cat notes/plan.md"), TerminalCommand::Cat(owned("notes/plan.md")));
    assert_eq!(parse("clear"), TerminalCommand::Clear);
    assert_eq!(parse("HELP"), TerminalCommand::Help);
    assert_eq!(parse("   "), TerminalCommand::Blank);
}

#[test]
fn wrong_lines_say_what_would() {
    let wrong = [
        ("run", "run needs a file"),
        ("run notes.md", "not code"),
        ("run ../x.js", "not a path"),
        ("tool", "tool needs an instrument"),
        ("tool nothing", "no instrument"),
        ("tool openings {not json", "JSON object"),
        ("open https://example.com", "no page"),
        ("cat /etc/passwd", "not a path"),
        ("rm -rf /", "no command"),
        ("js", "js needs code"),
    ];
    for (line, why) in wrong {
        match terminal::parse(line) {
            TerminalCommand::Wrong(said) => assert!(said.contains(why), "{line}: {said}"),
            other => panic!("{line}: {other:?}"),
        }
    }
}

#[test]
fn tab_completes_files_and_instruments() {
    let files: Vec<String> = ["openings.js", "openings_old.js", "notes/plan.md", "lib/sim.py"].map(String::from).into();
    let names: Vec<String> = instruments::names().iter().map(ToString::to_string).collect();
    let tab = |line: &str| terminal::complete(line, &files, &names);
    assert_eq!(tab("run op").line, "run openings");
    assert_eq!(tab("run op").choices, ["openings.js", "openings_old.js"]);
    assert_eq!(tab("run lib").line, "run lib/sim.py");
    assert!(tab("run lib").choices.is_empty());
    assert_eq!(tab("cat no").line, "cat notes/plan.md");
    assert_eq!(tab("tool card").line, "tool card_web ");
    assert_eq!(tab("tool co").line, "tool com", "combos and composition share com");
    assert_eq!(tab("ru").line, "run ");
    assert_eq!(tab("open world://files/n").line, "open world://files/notes/plan.md");
}

#[test]
fn up_recalls() {
    let mut h = TerminalHistory::new(&[]);
    for line in ["ls", "run a.js", "run a.js"] {
        h.push(line);
    }
    assert_eq!(h.all(), ["ls", "run a.js"], "a line twice in a row is kept once");
    assert_eq!(h.up(), Some("run a.js"));
    assert_eq!(h.up(), Some("ls"));
    assert_eq!(h.up(), None);
    assert_eq!(h.down(), Some("run a.js"));
    assert_eq!(h.down(), Some(""));
    assert_eq!(h.down(), None);
}

#[test]
fn the_help_names_every_command() {
    for v in ["run", "js", "py", "tool", "open", "ls", "cat", "clear", "help"] {
        assert!(terminal::HELP.iter().any(|(first, _)| first.starts_with(v)), "{v}");
    }
}

// ---- WorldStatsTest ----

#[test]
fn summaries() {
    let xs = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    near(5.0, stats::mean(&xs), 1e-6);
    near((32.0_f64 / 7.0).sqrt(), stats::sd(&xs), 1e-6);
    near(4.5, stats::median(&xs), 1e-6);
    near(2.0, stats::quantile(&xs, 0.0), 1e-6);
    near(9.0, stats::quantile(&xs, 1.0), 1e-6);
}

#[test]
fn a_histogram_counts_every_value_once() {
    let (edges, counts) = stats::histogram(&[0.0, 0.5, 1.0, 9.9, 10.0], 10);
    assert_eq!(edges.len(), 10);
    assert_eq!(counts.iter().sum::<i32>(), 5);
    assert_eq!(counts.last(), Some(&2)); // 9.9 and the closed top, 10
}

#[test]
fn wilson_matches_the_published_interval() {
    // 81 of 263 at 95 %: 0.2553 to 0.3662 (Wilson 1927, as Newcombe 1998 tabulates).
    let (lo, hi) = stats::wilson(81, 263, Z95);
    near(0.2553, lo, 1e-3);
    near(0.3662, hi, 1e-3);
}

#[test]
fn binomial_and_normal_tails() {
    near(0.5, stats::binom_cdf(10, 4, 0.5) + stats::binom_pmf(10, 5, 0.5) / 2.0, 1e-9);
    near(0.975_002, stats::normal_cdf(1.96), 1e-5);
    near(0.5, stats::normal_cdf(0.0), 1e-7);
}

#[test]
fn chi_square_of_a_fair_die() {
    // 60 rolls; the statistic is 3.4 on 5 degrees of freedom, p about 0.639.
    let c = stats::chi_square(&[8.0, 9.0, 14.0, 7.0, 12.0, 10.0], &[10.0; 6]).expect("a statistic");
    near(3.4, c.statistic, 1e-9);
    assert_eq!(c.df, 5);
    near(0.6386, c.p, 1e-3);
}

#[test]
fn the_incomplete_gamma_agrees_with_the_exponential() {
    // P(1, x) = 1 - e^-x.
    for x in [0.1_f64, 1.0, 3.0, 10.0] {
        near(1.0 - (-x).exp(), stats::gamma_p(1.0, x), 1e-9);
    }
}

// ---- ShowSpecTest ----

#[test]
fn a_bar_chart_is_the_chats_chart() {
    let body = r#"{"type":"bar","labels":["a","b"],"series":[{"name":"s","values":[1,2]}]}"#;
    let (kind, payload) = shown("chart", body);
    assert_eq!(kind, BoardKind::Chart);
    assert_eq!(bars(&payload).labels, ["a", "b"]);
}

#[test]
fn a_histogram_is_binned_into_bars() {
    let c = bars(r#"{"type":"histogram","values":[1,2,2,3,3,3],"bins":3}"#);
    assert_eq!(c.series.len(), 1);
    assert_eq!(c.series[0].values, [1.0, 2.0, 3.0]);
}

#[test]
fn a_scatter_and_a_heatmap_read() {
    let s = chart(r#"{"type":"scatter","points":[[1,2],{"x":3,"y":4,"label":"c"}]}"#);
    let WorldChart::Scatter(Scatter { series, .. }) = s else { panic!("no scatter") };
    assert_eq!(series.iter().map(|c| c.points.len()).collect::<Vec<_>>(), [2]);
    let h = chart(r#"{"type":"heatmap","rows":["a","b"],"cols":["x"],"values":[[1],[2]]}"#);
    let WorldChart::Heatmap(h) = h else { panic!("no heatmap") };
    assert_eq!(Heatmap::max(&h), 2.0);
    assert!(WorldChart::parse(r#"{"type":"heatmap","rows":["a"],"cols":["x","y"],"values":[[1]]}"#).is_err());
}

#[test]
fn a_graph_takes_its_nodes_from_its_edges() {
    let g = WorldGraph::parse(r#"{"edges":[["Frost","Bell","beats"],{"from":"Bell","to":"Newt"}]}"#);
    let g = g.expect("a graph");
    assert_eq!(g.nodes.iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["Frost", "Bell", "Newt"]);
    assert_eq!(g.edges[0].label, "beats");
    assert_eq!(WorldGraph::parse(&g.encode()).expect("a graph"), g);
}

#[test]
fn a_table_of_objects_names_its_columns() {
    let t = table(r#"{"rows":[{"card":"Frost","copies":3},{"card":"Bell","odds":"0.4"}]}"#);
    assert_eq!(t.columns, ["card", "copies", "odds"]);
    assert_eq!(t.rows[1], ["Bell", "", "0.4"]);
}

#[test]
fn what_will_not_read_says_why() {
    let e = world_show::parse("sculpture", "x").expect_err("no such kind");
    assert!(format!("{e:?}").contains("unknown kind"), "{e:?}");
    assert!(world_show::parse("table", "not json").is_err());
    assert!(world_show::parse("image", "../../secrets.png").is_err());
    assert_eq!(shown("image", "plot.png").1, "out/plot.png");
}

// ---- GraphLayoutTest ----

type Placed = Vec<(String, (f64, f64))>;

fn force(nodes: &[String], edges: &[(String, String)]) -> Placed {
    // `seed` and `iterations` at Kotlin's defaults.
    graph_layout::force(nodes, edges, 7, 300)
}

fn numbered(range: std::ops::RangeInclusive<i32>) -> Vec<String> {
    range.map(|n| format!("n{n}")).collect()
}

fn chain(names: &[String]) -> Vec<(String, String)> {
    names.windows(2).map(|p| (p[0].clone(), p[1].clone())).collect()
}

fn spot(all: &Placed, name: &str) -> (f64, f64) {
    all.iter().find(|(n, _)| n == name).expect("a node").1
}

#[test]
fn the_same_web_is_drawn_the_same_way() {
    let nodes = numbered(1..=12);
    let edges = chain(&nodes);
    assert_eq!(force(&nodes, &edges), force(&nodes, &edges));
}

#[test]
fn every_node_is_on_the_page_and_linked_nodes_sit_closer() {
    let nodes = numbered(1..=20);
    // Two tight clusters joined by one edge.
    let mut edges = chain(&numbered(1..=10));
    edges.extend(chain(&numbered(11..=20)));
    edges.push(("n10".to_string(), "n11".to_string()));
    let pos = force(&nodes, &edges);
    let page = 0.0..=1.0;
    assert!(pos.iter().all(|(_, (x, y))| page.contains(x) && page.contains(y)));
    let d = |a: &str, b: &str| {
        let ((ax, ay), (bx, by)) = (spot(&pos, a), spot(&pos, b));
        (ax - bx).hypot(ay - by)
    };
    let all: Vec<f64> = edges.iter().map(|(a, b)| d(a, b)).collect();
    let (linked, apart) = (stats::mean(&all), d("n1", "n20"));
    assert!(linked < apart, "linked {linked}, apart {apart}");
}

#[test]
fn lone_nodes_and_empty_webs() {
    assert!(force(&[], &[]).is_empty());
    assert_eq!(force(&["a".to_string()], &[]), [("a".to_string(), (0.5, 0.5))]);
    // Two on one spot, no edges: still parted.
    let p = force(&["a".to_string(), "b".to_string()], &[]);
    assert_ne!(spot(&p, "a"), spot(&p, "b"));
}

// ---- EngineLayoutHubsTest ----

fn edge(from: &str, to: &str) -> Edge {
    Edge { from: from.to_string(), to: to.to_string(), verb: String::new() }
}

#[test]
fn the_hub_is_the_card_every_route_runs_through() {
    let e = [edge("A", "H"), edge("B", "H"), edge("H", "X"), edge("H", "Y")];
    assert_eq!(EngineLayout::of(&e).expect("a layout").hubs, ["H"]);
}

#[test]
fn a_dense_web_is_laid_out_quickly() {
    // Ten rows of eight, every card leading to every card of the next row: 8^10 routes, counted, not walked.
    let mut edges = Vec::new();
    for r in 0..9 {
        for a in 0..8 {
            edges.extend((0..8).map(|b| edge(&format!("r{r}c{a}"), &format!("r{}c{b}", r + 1))));
        }
    }
    assert_eq!(EngineLayout::of(&edges).expect("a layout").rows.len(), 10);
}

// ---- WorldCodecTest ----

#[test]
fn a_world_round_trips_and_a_bad_board_is_dropped_alone() {
    let board = Board {
        title: "Hands".to_string(),
        kind: "stat".to_string(),
        payload: r#"{"value":"63%","label":"x"}"#.to_string(),
        ..Board::new("b1")
    };
    let w = World { scope: Some("deck:abc".to_string()), boards: vec![board], ..World::new("w1", "Odds") };
    let text = world_codec::encode(&w).expect("writes");
    assert_eq!(world_codec::decode(Some(&text)), Some(w));
    let broken =
        r#"{"id":"w2","title":"T","boards":[{"id":"ok","kind":"chart"},{"id":7,"kind":{"no":1}}],"future":true}"#;
    let read = world_codec::decode(Some(broken)).expect("a world");
    assert_eq!(read.boards.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["ok"]);
    assert_eq!(world_codec::decode(Some("not a world")), None);
}

#[test]
fn the_log_skips_a_line_that_will_not_read() {
    let event = |t: i64, kind| WorldEvent {
        t,
        kind,
        by: world::AI.to_string(),
        path: None,
        board: None,
        text: String::new(),
        run: None,
        app: None,
    };
    let a =
        WorldEvent { path: Some("sim.js".to_string()), text: "Wrote sim.js".to_string(), ..event(1, EventKind::Write) };
    let run = RunRecord {
        lang: "js".to_string(),
        path: None,
        ok: true,
        ms: 0,
        out: "ok".to_string(),
        err: String::new(),
        boards: vec!["b1".to_string()],
        cut: false,
    };
    let b = WorldEvent { run: Some(run), ..event(2, EventKind::Run) };
    let text = format!("{}\n{{broken\n{}\n", world_codec::line(&a), world_codec::line(&b));
    assert_eq!(world_codec::events(Some(&text)), [a, b]);
}

#[test]
fn paths_stay_inside_the_world() {
    let safe = |p: &str| world_codec::safe(p);
    assert_eq!(safe("./sim/odds.js").as_deref(), Some("sim/odds.js"));
    assert_eq!(safe("a\\b.py").as_deref(), Some("a/b.py"));
    let long = "x".repeat(200);
    let outside =
        ["../x.js", "a/../../x", "C:/x.js", "/etc/passwd", ".hidden", "a/.git/x", "", "a b.js", long.as_str()];
    for p in outside {
        assert_eq!(safe(p), None, "{p}");
    }
    assert_eq!(world_codec::lang("a.js"), Some("js"));
    assert_eq!(world_codec::lang("a.py"), Some("py"));
    assert_eq!(world_codec::lang("notes.md"), None);
}

#[test]
fn new_boards_find_a_free_slot() {
    assert_eq!(world::free(&[]), (0.0, 0.0));
    assert_eq!(world::free(&[Board::new("a")]), world::slot(1));
}
