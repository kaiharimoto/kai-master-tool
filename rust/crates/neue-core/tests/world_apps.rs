//! `:core`'s tests of the apps Ai makes in its World, transcribed whole: `AppCodecTest`, `AppEventsOrderTest` and
//! `UiTreeTest`. `AppStoreTest` is the files' (`AppStore` is not in this crate), and the sandbox's tests need the engine.
#![allow(clippy::float_cmp)] // Kotlin's tests ask for the same number.

use neue_core::json::Element;
use neue_core::world::apps::app_codec::{self as codec, StateRead};
use neue_core::world::apps::app_events::{AppEvents, Offered};
use neue_core::world::apps::app_limits as limits;
use neue_core::world::apps::app_manifest::{AppKind, AppManifest};
use neue_core::world::apps::ui_node::{self, CHANGE, PRESS, Tone, Ui, UiNode, UiOption};
use neue_core::world::apps::ui_tree;
use neue_core::world::desk::geometry::DeskSize;
use neue_core::world::world::BoardKind;

fn decode(text: &str, folder: &str) -> AppManifest {
    codec::decode(Some(text), folder).expect("a manifest")
}

// ---- AppCodecTest ----

#[test]
fn a_manifest_round_trips() {
    let m = AppManifest {
        name: "Hand odds".to_string(),
        kind: "calculator".to_string(),
        glyph: Some("odds".to_string()),
        monogram: Some("HO".to_string()),
        description: "Odds of a card by hand size".to_string(),
        size: DeskSize::new(520.0, 440.0),
        version: 3,
        api: 1,
        by: "ai".to_string(),
        created: 10,
        updated: 20,
        ..AppManifest::new("hand-odds")
    };
    assert_eq!(decode(&codec::encode(&m).expect("writes"), "hand-odds"), m);
}

#[test]
fn a_broken_manifest_is_salvaged_to_its_slug_and_name() {
    let cut = r#"{"name":"Hand odds","kind":"calculator","size":"huge","version":"seven""#;
    assert_eq!(decode(cut, "hand-odds").slug, "hand-odds");
    // Not JSON that closes: whatever reads is kept, the rest defaulted.
    let n = decode(r#"{"name":"Hand odds","kind":"calculator","size":{"w":"x"}}"#, "hand-odds");
    assert_eq!((n.name.as_str(), n.kind.as_str()), ("Hand odds", "calculator"));
    // No manifest at all: the folder's name.
    assert_eq!(codec::decode(None, "tracker"), Some(AppManifest::new("tracker")));
    assert_eq!(decode("\u{bf}", "tracker").slug, "tracker");
}

#[test]
fn the_folder_is_the_slug() {
    // A manifest copied into another folder names that folder's app, never the one it came from.
    let original = AppManifest { name: "Original".to_string(), ..AppManifest::new("original") };
    assert_eq!(decode(&codec::encode(&original).expect("writes"), "copy").slug, "copy");
}

#[test]
fn slug_rules() {
    // `validSlug` is asked through `decode`, which refuses a folder that is none.
    let long = "a".repeat(32);
    for slug in ["hand-odds", "a", "x1", long.as_str()] {
        assert!(codec::decode(Some("{}"), slug).is_some(), "{slug}");
    }
    let longer = "a".repeat(33);
    for slug in ["", "Hand", "a_b", "a b", "../x", longer.as_str(), "caf\u{e9}"] {
        assert!(codec::decode(Some("{}"), slug).is_none(), "{slug}");
    }
    assert_eq!(codec::slug_of("Hand odds!"), "hand-odds");
    assert_eq!(codec::slug_of("  Matchup -- tracker (v2) "), "matchup-tracker-v2");
    assert_eq!(codec::slug_of("\u{2014}"), "app");
    assert!(codec::slug_of(&"x".repeat(80)).len() <= 32);
}

#[test]
fn a_name_is_one_clean_line() {
    assert_eq!(codec::clean_name("Hand\u{7} odds\nSecond line"), "Hand odds");
    assert_eq!(codec::clean_name(&"y".repeat(100)).len(), limits::NAME);
    assert_eq!(codec::clean_name("\u{202e}Odds"), "Odds", "no direction overrides in a title bar");
    assert_eq!(decode(r#"{"name":"\n\n"}"#, "hand-odds").name, "hand-odds", "an empty name is the slug");
}

#[test]
fn an_unknown_kind_is_kept_and_drawn_as_a_viewer() {
    let m = decode(r#"{"kind":"spreadsheet","glyph":"hologram"}"#, "s");
    assert_eq!(m.kind, "spreadsheet");
    assert_eq!(m.app_kind(), AppKind::Viewer);
    let again = decode(&codec::encode(&m).expect("writes"), "s");
    assert_eq!(again.kind, "spreadsheet", "kept for the newer build that wrote it");
}

#[test]
fn a_state_that_will_not_read_is_set_aside() {
    assert_eq!(codec::read_state(None), StateRead::Fresh);
    assert_eq!(codec::read_state(Some("  ")), StateRead::Fresh);
    assert_eq!(codec::read_state(Some(r#"{"a":1}"#)), StateRead::Ok(r#"{"a":1}"#.to_string()));
    assert!(matches!(codec::read_state(Some(r#"{"a":"#)), StateRead::Broken(_)));
    let long = format!("\"{}\"", "x".repeat(limits::STATE + 10));
    assert!(matches!(codec::read_state(Some(&long)), StateRead::Broken(_)));
    assert!(codec::state_problem(&"x".repeat(limits::STATE + 1)).is_some());
    assert_eq!(codec::state_problem("{}"), None);
}

#[test]
fn code_is_bounded() {
    assert!(codec::code_problem("").is_some());
    assert!(codec::code_problem(&"x".repeat(limits::CODE + 1)).is_some());
    assert_eq!(codec::code_problem("function init() { return {}; }"), None);
}

#[test]
fn the_files_live_under_apps() {
    assert_eq!(codec::manifest_path("hand-odds"), "apps/hand-odds/app.json");
    assert_eq!(codec::code_path("hand-odds"), "apps/hand-odds/main.js");
    assert_eq!(codec::state_path("hand-odds"), "apps/hand-odds/state.json");
    assert_eq!(codec::version_path("hand-odds", 2), "apps/hand-odds/versions/2.js");
}

// ---- AppEventsOrderTest ----

#[test]
fn a_change_behind_a_press_keeps_its_place() {
    let mut q = AppEvents::new(0);
    let yes = || Element::literal("true");
    q.offer("opp", CHANGE, Element::string("A"));
    q.offer("log", PRESS, yes());
    assert_eq!(q.offer("opp", CHANGE, Element::string("B")), Offered::Queued);
    q.offer("log", PRESS, yes());
    let order: Vec<(String, Element)> = std::iter::from_fn(|| q.take()).map(|e| (e.id, e.value)).collect();
    let log = || ("log".to_string(), yes());
    let opp = |v: &str| ("opp".to_string(), Element::string(v));
    assert_eq!(order, [opp("A"), log(), opp("B"), log()]);
}

#[test]
fn a_slider_moving_replaces_its_own_last_change() {
    let mut q = AppEvents::new(0);
    q.offer("x", CHANGE, Element::literal("1"));
    assert_eq!(q.offer("x", CHANGE, Element::literal("2")), Offered::Replaced);
    assert_eq!(q.size(), 1);
    assert_eq!(q.take().expect("a change").value, Element::literal("2"));
}

// ---- UiTreeTest ----

fn one(text: &str) -> UiNode {
    ui_tree::parse(text).root
}

fn children(node: UiNode) -> Vec<UiNode> {
    match node.ui {
        Ui::Col { children, .. } | Ui::Row { children, .. } => children,
        other => panic!("no children: {other:?}"),
    }
}

const EVERY: &str = r#"
{"ui":"col","gap":4,"children":[
  {"ui":"row","children":[{"ui":"text","text":"a","tone":"muted","mono":true,"weight":2},{"ui":"space","size":3}]},
  {"ui":"grid","columns":3,"children":[{"ui":"divider"}]},
  {"ui":"section","title":"Odds","children":[{"ui":"note","text":"n"},{"ui":"markdown","text":"**b**"}]},
  {"ui":"kv","rows":[["Deck","40"],{"label":"Hand","value":5}]},
  {"ui":"stat","value":"74%","label":"to open"},
  {"ui":"button","id":"go","label":"Go","kind":"primary"},
  {"ui":"input","id":"name","label":"Name","value":"x","placeholder":"..."},
  {"ui":"input","id":"n","kind":"number","value":3,"min":0,"max":9,"live":true},
  {"ui":"stepper","id":"hand","value":5,"min":5,"max":6,"hint":"5 going first"},
  {"ui":"slider","id":"p","value":0.4,"min":0,"max":1,"step":0.1,"live":true},
  {"ui":"select","id":"s","value":"b","options":["a",{"value":"b","label":"Bee"}]},
  {"ui":"segmented","id":"g","options":["first","second"]},
  {"ui":"toggle","id":"t","value":true},
  {"ui":"checks","id":"c","options":["x","y"],"values":["y"]},
  {"ui":"cardPicker","id":"card","value":900000004},
  {"ui":"deckPicker","id":"deck","value":"d1"},
  {"ui":"table","columns":["a","b"],"rows":[[1,2],{"a":3,"b":4}],"pickable":true},
  {"ui":"cards","cards":["Quiet Frost & Gentle Dawn", 900000004]},
  {"ui":"board","kind":"chart","body":{"type":"bar","labels":["5","6"],"series":[{"name":"odds","values":[50,60]}]}},
  {"ui":"progress","value":1.7,"label":"done"},
  {"ui":"empty","text":"Nothing yet."}
]}
"#;

#[test]
fn every_widget_reads() {
    let tree = ui_tree::parse(EVERY);
    assert!(tree.problems.is_empty(), "{:?}", tree.problems);
    let kids = children(tree.root);
    assert_eq!(kids.len(), 21);
    let text = children(kids[0].clone()).remove(0);
    assert_eq!(text.weight, Some(2));
    assert_eq!(text.ui, Ui::Text { text: "a".to_string(), tone: Tone::Muted, mono: true });
    assert!(matches!(kids[1].ui, Ui::Grid { columns: 3, .. }));
    let pair = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(kids[3].ui, Ui::Kv { rows: vec![pair("Deck", "40"), pair("Hand", "5")] });
    assert!(matches!(kids[5].ui, Ui::Button { primary: true, .. }));
    assert!(matches!(kids[7].ui, Ui::Input { number: true, .. }));
    assert!(matches!(kids[8].ui, Ui::Stepper { value, .. } if value == 5.0));
    let bee = UiOption { value: "b".to_string(), label: "Bee".to_string() };
    assert!(matches!(&kids[10].ui, Ui::Select { options, .. } if options[1] == bee));
    assert!(matches!(&kids[13].ui, Ui::Checks { values, .. } if *values == ["y"]));
    assert!(matches!(kids[14].ui, Ui::CardPicker { value: Some(900_000_004), .. }));
    assert!(matches!(&kids[16].ui, Ui::Table { rows, .. } if *rows == [["1", "2"], ["3", "4"]]));
    assert!(matches!(kids[18].ui, Ui::Board { kind: BoardKind::Chart, .. }));
    assert!(matches!(kids[19].ui, Ui::Progress { value, .. } if value == 1.0), "held to 0..1");
}

fn listed(n: std::ops::RangeInclusive<usize>, each: impl Fn(usize) -> String) -> String {
    n.map(each).collect::<Vec<_>>().join(",")
}

#[test]
fn the_limits() {
    // 3,000 nodes at most.
    let many = listed(1..=5_000, |i| format!(r#"{{"ui":"text","text":"{i}"}}"#));
    let big = ui_tree::parse(&format!(r#"{{"ui":"col","children":[{many}]}}"#));
    assert!(big.nodes <= limits::NODES + 1);
    assert!(big.problems.iter().any(|p| p.contains("3000") || p.contains("3,000")));
    // 24 deep at most: what is deeper is drawn as one broken line.
    let mut deep = r#"{"ui":"text","text":"bottom"}"#.to_string();
    for _ in 0..40 {
        deep = format!(r#"{{"ui":"col","children":[{deep}]}}"#);
    }
    let mut n = one(&deep);
    let mut depth = 0;
    while let Ui::Col { mut children, .. } = n.ui {
        assert_eq!(children.len(), 1);
        n = children.remove(0);
        depth += 1;
    }
    assert!(matches!(n.ui, Ui::Broken { .. }));
    assert_eq!(depth, limits::DEPTH);
    // A string is cut at 20,000 characters.
    let long = one(&format!(r#"{{"ui":"text","text":"{}"}}"#, "x".repeat(30_000)));
    assert!(matches!(long.ui, Ui::Text { text, .. } if text.chars().count() == limits::STRING));
    // 2,000 rows a page; the rest counted.
    let rows = listed(1..=2_500, |i| format!("[{i}]"));
    let t = one(&format!(r#"{{"ui":"table","columns":["n"],"rows":[{rows}]}}"#));
    assert!(matches!(t.ui, Ui::Table { rows, more: 500, .. } if rows.len() == limits::ROWS));
    // 200 options.
    let opts = listed(1..=300, |i| format!("\"o{i}\""));
    let s = one(&format!(r#"{{"ui":"select","id":"s","options":[{opts}]}}"#));
    assert!(matches!(s.ui, Ui::Select { options, .. } if options.len() == limits::OPTIONS));
}

#[test]
fn a_broken_node_is_drawn_in_its_place_and_the_rest_stands() {
    let tree = ui_tree::parse(
        r#"{"ui":"col","children":[{"ui":"stepper","label":"no id"},{"ui":"text","text":"still here"},{"ui":"board","kind":"chart","body":"not json"},{"label":"no kind"}]}"#,
    );
    let kids = children(tree.root);
    assert!(matches!(&kids[0].ui, Ui::Broken { why, .. } if why.contains("id")));
    assert!(matches!(&kids[1].ui, Ui::Text { text, .. } if text == "still here"));
    assert!(matches!(kids[2].ui, Ui::Broken { .. }));
    assert!(matches!(kids[3].ui, Ui::Broken { .. }));
    assert_eq!(tree.problems.len(), 3);
    assert!(matches!(one("this is not json").ui, Ui::Broken { .. }));
}

#[test]
fn one_primary_a_screen() {
    let row = one(
        r#"{"ui":"row","children":[{"ui":"button","id":"a","kind":"primary"},{"ui":"button","id":"b","kind":"primary"},{"ui":"button","id":"c","primary":true}]}"#,
    );
    let primary: Vec<bool> = children(row).iter().map(|b| matches!(b.ui, Ui::Button { primary: true, .. })).collect();
    assert_eq!(primary, [true, false, false]);
}

#[test]
fn colour_keys_are_ignored() {
    let n = one(
        r##"{"ui":"text","text":"hi","color":"#ff0000","background":"red","font":"Comic Sans","x":10,"y":20,"style":{"fontSize":99}}"##,
    );
    let hi = Ui::Text { text: "hi".to_string(), tone: Tone::Body, mono: false };
    assert_eq!(n, UiNode::from(hi), "nothing of the colour, the font or the place survives");
    let go = Ui::Button {
        id: "go".to_string(),
        label: "Go".to_string(),
        primary: false,
        copy: None,
        open: None,
        disabled: false,
    };
    assert_eq!(one(r#"{"ui":"button","id":"go","label":"Go","color":"red"}"#), UiNode::from(go));
}

#[test]
fn an_unknown_widget_is_kept() {
    let n = one(r#"{"ui":"hologram","id":"h","weight":3}"#);
    assert_eq!(n, UiNode { weight: Some(3), ui: Ui::Unknown { kind: "hologram".to_string() } });
    // A canvas is no widget: there is no drawing.
    assert!(matches!(one(r#"{"ui":"canvas","paths":[]}"#).ui, Ui::Unknown { .. }));
}

#[test]
fn a_board_takes_only_the_kinds_an_app_may_draw() {
    let ui = |text: &str| one(text).ui;
    assert!(matches!(ui(r#"{"ui":"board","kind":"image","body":"out/x.png"}"#), Ui::Broken { .. }));
    let stat = r#"{"ui":"board","kind":"stat","body":{"value":"1","label":"x"}}"#;
    assert!(matches!(ui(stat), Ui::Broken { .. }));
    assert!(matches!(ui(r##"{"ui":"board","kind":"markdown","body":"# hi"}"##), Ui::Board { .. }));
}

#[test]
fn links_are_only_world_addresses() {
    let allowed = ui_node::allowed;
    assert!(allowed("world://boards/b1"));
    assert!(allowed("world://apps/hand-odds"));
    assert!(!allowed("https://evil.example"));
    assert!(!allowed("world://files/../x"));
    assert!(!allowed("javascript:alert(1)"));
    let b = one(r#"{"ui":"button","id":"b","open":"https://evil.example"}"#);
    assert!(matches!(b.ui, Ui::Button { open: None, .. }), "an outside address is never a button's to open");
    // An input is never a password field.
    assert!(matches!(one(r#"{"ui":"input","id":"pw","kind":"password"}"#).ui, Ui::Input { number: false, .. }));
}
