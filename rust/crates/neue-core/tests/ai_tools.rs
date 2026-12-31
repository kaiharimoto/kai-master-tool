//! `AiToolsTest`, by the names its tests have there: the catalogue of what Ai is offered, how its input is read, what it may
//! set, and how the words it is given are understood. The lanes hold the same functions on more; these are Kotlin's own.
//!
//! The cards are made up. The model names are those Kotlin's own test and its `Providers` table name.

use std::collections::BTreeSet;

use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat;
use neue_core::ai::providers::providers::{self, ConnectKind, Os};
use neue_core::ai::providers::setup_steps::{self, SetupStep};
use neue_core::ai::text::chat_markdown::{self, Block, Inline};
use neue_core::ai::tool_spec::{self, ToolSpec};
use neue_core::ai::{ai_modes, ai_settings, ai_tools, claude_tools, course_tools, crew_tools, seminar_tools};
use neue_core::duel::text::letters;
use neue_core::input::desk_menu_bar;
use neue_core::input::desk_shortcuts::{self, DeskAction, DeskContext};
use neue_core::input::key_chord::KeyChord;
use neue_core::json::{Element, Object, parse};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiPrefs, NeuePreferences};

fn object(text: &str) -> Object {
    let Ok(Element::Object(o)) = parse(text) else { panic!("{text}") };
    o
}

/// Preferences as the app begins with them.
fn plain<T: Typed>() -> T {
    kotlinx::decode("{}", &Config::DEFAULT).expect("every field has a default")
}

fn names<'a>(all: impl IntoIterator<Item = &'a ToolSpec>) -> Vec<&'a str> {
    all.into_iter().map(|t| t.name.as_str()).collect()
}

fn property<'a>(tool: &'a ToolSpec, name: &str) -> &'a Object {
    let of = tool_spec::obj(&tool.schema, "properties").and_then(|p| tool_spec::obj(p, name));
    of.unwrap_or_else(|| panic!("{} takes no {name}", tool.name))
}

/// What a property of a tool may be.
fn values(tool: &str, name: &str) -> Vec<String> {
    tool_spec::strings(property(ai_tools::named(tool).expect("a tool"), name), "enum")
}

fn has_all<T: PartialEq + std::fmt::Debug>(all: &[T], these: &[T]) {
    let missing: Vec<&T> = these.iter().filter(|x| !all.contains(x)).collect();
    assert!(missing.is_empty(), "missing {missing:?}");
}

#[test]
fn names_are_unique_and_every_schema_is_an_object_that_names_its_required_fields() {
    let mut seen = Vec::new();
    for tool in ai_tools::all() {
        let name = tool.name.as_str();
        assert!(!seen.contains(&name), "{name} twice");
        seen.push(name);
        assert!((3..=64).contains(&name.len()) && name.bytes().all(|b| b == b'_' || b.is_ascii_lowercase()), "{name}");
        assert_eq!(tool_spec::string(&tool.schema, "type"), Some("object"), "{name}");
        let of = tool_spec::obj(&tool.schema, "properties").expect("properties");
        for needed in tool_spec::strings(&tool.schema, "required") {
            assert!(of.get(&needed).is_some(), "{name} requires a field it lacks: {needed}");
        }
        assert!((20..=1200).contains(&tool.description.encode_utf16().count()), "{name}");
    }
}

#[test]
fn every_desk_action_is_reachable_through_run_action() {
    let offered = values("run_action", "action");
    let closed = |a: DeskAction| a.ai_may_run() || offered.iter().all(|n| n != a.name());
    let missing: Vec<&str> = DeskAction::ENTRIES
        .iter()
        .filter(|a| a.ai_may_run() && offered.iter().all(|n| n != a.name()))
        .map(|a| a.name())
        .collect();
    assert!(missing.is_empty(), "run_action cannot reach {missing:?}");
    assert!(DeskAction::ENTRIES.iter().all(|a| closed(*a)), "and reaches nothing it may not run");
}

#[test]
fn what_only_the_person_does_is_never_run_action() {
    let offered = values("run_action", "action");
    let persons = DeskAction::person_only();
    for a in &persons {
        assert!(!a.ai_may_run() && offered.iter().all(|n| n != a.name()), "{}", a.name());
    }
    let named = |start: &str| -> Vec<DeskAction> {
        DeskAction::ENTRIES.iter().filter(|a| a.name().starts_with(start)).copied().collect()
    };
    // Every answer, mark and session start of Shootout's, and card against card's.
    for a in named("SHOOTOUT_ANSWER_").into_iter().chain(named("SHOOTOUT_TAG_")) {
        assert!(persons.contains(&a), "{}", a.name());
    }
    let shootout = ["LEFT", "RIGHT", "START", "ACCEPT", "DECIDING", "DRAW_MINE", "DRAW_THEIRS"];
    let shootout = shootout.map(|n| format!("SHOOTOUT_{n}"));
    // Every zone key, the Shortcut window's answers and the moves that are no verb.
    let moves = [
        "DUEL_DEFAULT",
        "DUEL_DRAW",
        "DUEL_SHUFFLE",
        "DUEL_NEXT_PHASE",
        "DUEL_END_TURN",
        "DUEL_RESOLVE",
        "DUEL_RESOLVE_ALL",
        "DUEL_PASS",
        "DUEL_FOCUS_ACT",
        "DUEL_ROLL",
        "WORLD_RUN",
    ];
    for name in shootout.iter().map(String::as_str).chain(moves) {
        assert!(persons.iter().any(|a| a.name() == name), "{name}");
    }
    // Every verb key of the duel table.
    has_all(&persons, &letters::ROWS.iter().filter_map(|row| row.key).collect::<Vec<_>>());
    has_all(&persons, &named("DUEL_ZONE_"));
    has_all(&persons, &named("SHORTCUT_"));
    // What only looks or arranges stays Ai's to press.
    for name in ["GO_SHOOTOUT", "SHOOTOUT_RESULTS", "GO_DUEL", "DUEL_FACING", "TOGGLE_THEME"] {
        assert!(offered.iter().any(|n| n == name), "{name}");
    }
}

#[test]
fn only_the_tools_that_delete_are_destructive() {
    let mut deleting = names(ai_tools::all().iter().filter(|t| t.destructive));
    deleting.sort_unstable();
    assert_eq!(deleting, ["delete_deck", "delete_web", "remove_from_web"]);
}

#[test]
fn the_decks_are_closed_while_ai_learns_a_deck_or_the_person() {
    let owned = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
    let changing = owned(ai_tools::DECK_CHANGING);
    has_all(&owned(&names(ai_tools::all())), &changing);
    let learning = [
        chat::MODE_TUNE,
        chat::MODE_STUDY,
        chat::MODE_PRINCIPLES,
        chat::MODE_REFACTOR,
        chat::MODE_WRITE,
        chat::MODE_SEMINAR,
    ];
    let in_ = |mode: &str, tool: &str| ai_tools::barred_in(mode).iter().any(|t| t == tool);
    for mode in learning.into_iter().chain([chat::MODE_PROFILE]) {
        has_all(&ai_tools::barred_in(mode), &changing);
        assert!(in_(mode, "edit_deck") && !in_(mode, "memory"), "{mode}");
        assert!(ai_tools::barred_why(mode, "edit_deck").expect("closed").contains("not changed"), "{mode}");
        assert_eq!(ai_tools::barred_why(mode, "card_info"), None, "{mode}: looking stays open");
    }
    // The guide follows the builder's deck: no other deck is opened while one is learned.
    assert!(learning.iter().all(|mode| in_(mode, "open_deck")));
    assert!(!in_(chat::MODE_PROFILE, "open_deck"), "the person's profile follows no deck");
    // Seminars are read in their own mode, and closed wherever the person's answers are held out.
    let seminars = seminar_tools::names();
    assert!(seminars.iter().all(|t| !in_(chat::MODE_SEMINAR, t)));
    for mode in [chat::MODE_PRINCIPLES, chat::MODE_SHOOTOUT, chat::MODE_SLEEP] {
        has_all(&ai_tools::barred_in(mode), &seminars);
    }
    has_all(ai_tools::read_only(), &seminars);
    // First principles keeps its own bar and its own words.
    has_all(&ai_tools::barred_in(chat::MODE_PRINCIPLES), &ai_tools::first_principles_barred());
    assert!(!in_(chat::MODE_STUDY, "web_search"), "a study reads online");
    let why = ai_tools::barred_why(chat::MODE_PRINCIPLES, "web_search").expect("closed");
    assert!(why.contains("card text and the rules"), "{why}");
    has_all(&ai_tools::barred_in(chat::MODE_PRINCIPLES), &crew_tools::names());
    assert!(!in_(chat::MODE_STUDY, "agent_spawn"), "a study may start scouts");
    // An ordinary conversation closes the course study's own browser and record, and nothing else.
    let same = |mode: &str, more: &[Vec<String>]| {
        let mut closed = ai_tools::barred_in(mode);
        let mut asked: Vec<String> = course_tools::all().iter().map(|t| t.name.clone()).collect();
        asked.extend(more.iter().flatten().cloned());
        closed.sort();
        asked.sort();
        assert_eq!(closed, asked, "{mode}");
    };
    same(chat::MODE_CHAT, &[]);
    same(chat::MODE_PRESENT, &[claude_tools::names()]);
    same(chat::MODE_RESTYLE, &[claude_tools::names()]);
    same(chat::MODE_DUEL, &[claude_tools::names(), vec!["consult".into()]]);
}

#[test]
fn the_first_release_offers_the_harness_and_later_phases_add_to_it() {
    let first = names(ai_tools::offered(1));
    assert!(first.contains(&"edit_deck") && first.contains(&"set_setting"));
    assert!(!first.contains(&"ygopro_field_snapshot"));
    // All but the one a run on a deck's goals is given by the code that begins it.
    let later: Vec<&str> = ai_tools::all().iter().filter(|t| t.phase > 3).map(|t| t.name.as_str()).collect();
    assert_eq!(later, [neue_core::ai::goal_tools::GOAL]);
}

#[test]
fn a_tools_input_is_checked_before_it_runs() {
    let rename = ai_tools::named("rename_deck").expect("a tool");
    let problem = |text: &str| tool_spec::problem(rename, &object(text));
    assert_eq!(problem(r#"{"name":"x"}"#), None);
    assert!(problem("{}").expect("refused").contains("name"));
    assert!(problem(r#"{"name":"x","nme":1}"#).expect("refused").contains("nme"));
    let lenient = object(r#"{"n":"3","b":"yes","s":"a\nb"}"#);
    assert_eq!(tool_spec::int(&lenient, "n"), Some(3));
    assert_eq!(tool_spec::bool(&lenient, "b"), Some(true));
    assert_eq!(tool_spec::strings(&lenient, "s"), ["a", "b"]);
}

#[test]
fn a_goldfish_target_is_named_by_its_own_tool_and_the_goldfish_is_an_instrument() {
    let target = ai_tools::named("fx_target").expect("a tool");
    assert!(!ai_tools::read_only().contains(&target.name));
    assert_eq!(target.phase, 3);
    let of = tool_spec::obj(&target.schema, "properties").expect("properties");
    assert!(["deck_id", "name", "all", "remove"].iter().all(|key| of.get(key).is_some()));
    assert_eq!(tool_spec::problem(target, &object(r#"{"name":"x","all":[]}"#)), None);
    assert!(values("world_tool", "name").iter().any(|n| n == "goldfish"));
    // An effects session may name targets; nothing about it changes a deck.
    assert!(!ai_tools::DECK_CHANGING.contains(&"fx_target"));
}

#[test]
fn every_setting_is_described_or_deliberately_internal() {
    let described = |key: &str| ai_settings::DESCRIBED.iter().any(|(k, _)| *k == key);
    let all = ai_settings::flatten(&plain());
    let loose: Vec<&String> = all
        .iter()
        .map(|(key, _)| key)
        .filter(|key| !described(key) && !ai_settings::INTERNAL.contains(&key.as_str()))
        .collect();
    assert!(loose.is_empty(), "settings Ai cannot see or set: {loose:?}");
}

fn set(prefs: &NeuePreferences, key: &str, value: &str) -> Option<NeuePreferences> {
    ai_settings::set(prefs, key, &parse(value).expect("JSON")).ok()
}

#[test]
fn settings_are_set_by_key_in_the_shape_they_have() {
    let prefs = plain::<NeuePreferences>();
    let to = |key: &str, value: &str| set(&prefs, key, value).unwrap_or_else(|| panic!("{key} is not {value}"));
    let larger = to("phoneCardSize", r#""LARGE""#);
    assert_eq!(larger.phone_card_size, "LARGE");
    assert!(!larger.phone_overview);
    assert!(set(&larger, "phoneOverview", "true").expect("set").phone_overview);
    assert!((prefs.deck_zoom - larger.deck_zoom).abs() < f32::EPSILON);
    assert_eq!(set(&larger, "phoneCardSize", r#""unknown""#).expect("set").phone_card_size, "STANDARD");
    assert!((to("scale", r#""1.25""#).scale - 1.25).abs() < f32::EPSILON);
    assert_eq!(to("ai.name", r#""Roboppi""#).ai.name, "Roboppi");
    assert!(!to("ai.enabled", r#""false""#).ai.enabled);
    assert!((to("scale", "99").scale - 2.0).abs() < f32::EPSILON, "sanitised on the way in");
    assert!(set(&prefs, "window", "1").is_none());
    assert!(set(&prefs, "nonsense", "1").is_none());
    let described = ai_settings::describe(&prefs, "TCG", true);
    let format = tool_spec::obj(&described, "format").expect("a format");
    assert_eq!(tool_spec::string(format, "value"), Some("TCG"));
}

#[test]
fn ai_chooses_material_as_settings_does_and_never_the_give_back() {
    let material = set(&plain(), "look", r#""material""#).expect("offered to everyone");
    assert_eq!(material.look.as_deref(), Some("material"));
    assert_eq!(material.theme.serial_name(), "INK", "a build from before it reads its nearest flat look");
    assert!(ai_settings::INTERNAL.contains(&"restGiveBack"));
    assert!(set(&plain(), "restGiveBack", "false").is_none());
}

#[test]
fn the_ai_key_is_dead_while_ai_is_off() {
    let ctrl_i = KeyChord { key: "i", ctrl: true, shift: false, alt: false };
    let off = DeskContext { ai: false, ..DeskContext::default() };
    assert_eq!(desk_shortcuts::resolve(&ctrl_i, &DeskContext::default()), Some(DeskAction::AiPanel));
    assert_eq!(desk_shortcuts::resolve(&ctrl_i, &off), None);
    assert!(!desk_menu_bar::enabled(DeskAction::AiPanel, &off));
    let shown = |ai: bool| {
        desk_menu_bar::menus(ai).iter().flat_map(|m| &m.items).any(|item| item.action == DeskAction::AiPanel)
    };
    assert!(!shown(false) && shown(true));
}

#[test]
fn ai_prefs_are_sanitised() {
    let p = AiPrefs {
        name: "   ".into(),
        panel_width: 9999.0,
        effort: "ludicrous".into(),
        active: Some("gone".into()),
        ..plain()
    };
    let p = p.sanitised();
    assert_eq!((p.name.as_str(), p.effort.as_str(), p.active), ("Ai", "", None));
    assert!((p.panel_width - 720.0).abs() < f32::EPSILON);
}

fn index() -> CardIndex {
    let card = |id: i32, name: &str, type_name: &str| Card {
        name: name.into(),
        type_name: type_name.into(),
        id: CardId(id),
        frame_type: "effect".into(),
        description: String::new(),
        race: None,
        attribute: Attribute::Unknown,
        atk: None,
        def: None,
        level: None,
        link_value: None,
        link_markers: Vec::new(),
        pendulum_scale: None,
        archetype: None,
        image_url: None,
        image_url_small: None,
        tcg_ban_status: BanStatus::Unlimited,
        ocg_ban_status: BanStatus::Unlimited,
        alternate_ids: vec![CardId(id)],
        konami_id: None,
        tcg_date: None,
        ocg_date: None,
        formats: Vec::new(),
        genesys_points: None,
        absent_from: BTreeSet::new(),
    };
    CardIndex::build(vec![
        card(900_000_001, "Ember Bloom & Quiet Spring", "Tuner Monster"),
        card(900_000_002, "Halden, the Old Stone", "Effect Monster"),
        card(900_000_003, "Gatecode Runner", "Link Monster"),
        card(900_000_004, "Endless Stillness", "Trap Card"),
    ])
}

#[test]
fn cards_are_read_the_way_players_write_them() {
    let index = index();
    let found = |said: &str| match card_words::resolve(said, &index) {
        Resolved::Found { card, count, guessed, .. } => (card.name.clone(), count, guessed),
        Resolved::Unknown { text, .. } => panic!("{text} is no card"),
    };
    let ember = "Ember Bloom & Quiet Spring";
    assert_eq!(found("3 Ember Bloom & Quiet Spring"), (ember.into(), 3, false));
    assert_eq!(found("Ember Bloom & Quiet Spring x2"), (ember.into(), 2, false));
    assert_eq!(found("900000001").0, ember);
    assert_eq!(found("ember bloom & quiet spring").0, ember);
    let (name, _, guessed) = found("Ember Bloom");
    assert!(name == ember && guessed);
    assert!(matches!(card_words::resolve("Not A Real Card At All", &index), Resolved::Unknown { .. }));
}

#[test]
fn a_posted_decklist_is_read() {
    let said = "Main Deck (4)\n3 Ember Bloom & Quiet Spring\n1 Halden, the Old Stone\n\nExtra Deck (1)\n1 Gatecode Runner\n\
                Side:\n2x Endless Stillness\nMystery Card";
    let (deck, problems) = card_words::deck_list(said, &index());
    assert_eq!((deck.main.len(), deck.section(DeckSection::Extra).len(), deck.side.len()), (4, 1, 2));
    assert_eq!(problems.len(), 1);
}

/// B410: a card whose name begins as a section's heading does was dropped, and what stood under it went to that section.
#[test]
fn a_card_named_like_a_section_is_a_card_and_a_heading_is_a_heading() {
    let names = ["Quiet Reed", "Extra Pond", "Sideways Heron", "Side Gate", "Mainsail Kite", "Main Street Lamp"];
    let plain = index().cards()[0].clone();
    let card = |(id, name): (i32, &&str)| Card { id: CardId(id), name: (*name).into(), ..plain.clone() };
    let pool = CardIndex::build((900_000_101..).zip(&names).map(card).collect());
    let read = |text: &str| {
        let (deck, problems) = card_words::deck_list(text, &pool);
        let said = |ids: &[CardId]| -> Vec<String> {
            ids.iter().map(|id| pool.by_id(*id).expect("a card").name.clone()).collect()
        };
        (said(&deck.main), said(&deck.extra), said(&deck.side), problems.len())
    };
    let words = |names: &[&str]| -> Vec<String> { names.iter().map(ToString::to_string).collect() };
    let quiet = "Quiet Reed";
    let main = words(&[quiet, quiet, quiet, "Extra Pond", "Extra Pond", quiet]);
    assert_eq!(read("Quiet Reed x3\nExtra Pond x2\nQuiet Reed"), (main, words(&[]), words(&[]), 0));
    let (main, side) = (words(&["Mainsail Kite", "Main Street Lamp"]), words(&["Sideways Heron", "Side Gate"]));
    let said = "Mainsail Kite\nMain Street Lamp\nSide Deck\nSideways Heron\nSide Gate";
    assert_eq!(read(said), (main, words(&[]), side, 0));
    let heads =
        ["Side", "side:", "Side Deck (15)", "Side (15 cards):", "SIDE DECK - 15", "Sideboard", "Sidedeck x15", "!side"];
    for head in heads {
        let said = format!("Quiet Reed\n{head}\nQuiet Reed");
        assert_eq!(read(&said), (words(&[quiet]), words(&[]), words(&[quiet]), 0), "{head}");
    }
    // A card on the heading's own line is read too, and what is neither is said.
    assert_eq!(read("Side: 2 Quiet Reed\nSide Gate").2, [quiet, quiet, "Side Gate"]);
    assert_eq!(read("Extra Nothing Such\nQuiet Reed").3, 1);
}

#[test]
fn markdown_is_read_into_blocks_and_cards_become_chips() {
    let said = "## Plan\n\nAdd **three** [[Ember Bloom]].\n\n- one\n- two\n\n1. first\n2. second\n\n```\ncode\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |";
    let blocks = chat_markdown::parse(said, false);
    let [
        Block::Heading(..),
        Block::Paragraph(said),
        Block::Bullets(points),
        Block::Numbered(steps, _),
        Block::Code(code, _),
        Block::Table(_, rows, _),
    ] = &blocks[..]
    else {
        panic!("{blocks:?}")
    };
    has_all(said, &[Inline::Bold("three".into()), Inline::Card("Ember Bloom".into())]);
    assert_eq!((points.len(), steps.len(), code.as_str(), rows.len()), (2, 2, "code", 1));
    assert_eq!(chat_markdown::inline("an ** unclosed"), [Inline::Text("an ** unclosed".into())]);
    assert_eq!(chat_markdown::cards("[[A]] and [[B]] and [[A]]"), ["A", "B"]);
}

#[test]
fn providers_are_step_by_step_and_the_cli_ones_need_a_desk() {
    use SetupStep::{Connect, Done, Install, Key, Model, Name, Permissions, Provider, Server, SignIn};
    assert_eq!(
        setup_steps::of(Some(&providers::CLAUDE_CODE)),
        [Name, Connect, Provider, Install, SignIn, Model, Permissions, Done]
    );
    assert_eq!(setup_steps::next(Provider, Some(&providers::ANTHROPIC)), Some(Key));
    assert_eq!(setup_steps::next(Provider, Some(&providers::OLLAMA)), Some(Server));
    assert!(!providers::available(&providers::CODEX, Os::Android));
    assert!(providers::available(&providers::ANTHROPIC, Os::Android));
    assert_eq!(ConnectKind::ENTRIES.len(), 3);
    let listed = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
    let claudes = listed(&["claude-haiku-4-5", "claude-opus-5-5", "claude-sonnet-5-5"]);
    assert_eq!(providers::recommended(&providers::ANTHROPIC, &claudes).as_deref(), Some("claude-opus-5-5"));
    let gpts = listed(&["text-embedding-3", "gpt-4o", "gpt-5.1", "whisper-1"]);
    assert_eq!(providers::recommended(&providers::OPENAI, &gpts).as_deref(), Some("gpt-5.1"));
    assert_eq!(providers::chat_models(&listed(&["gpt-4o", "text-embedding-3-small", "tts-1"])), ["gpt-4o"]);
}

#[test]
fn plain_http_only_on_this_machine_or_the_local_network() {
    for url in [
        "http://localhost:11434/v1",
        "http://192.168.1.20:1234/v1",
        "https://api.example.com/v1",
        "http://[::1]:8080/v1",
    ] {
        assert!(providers::plain_http_allowed(url), "{url}");
    }
    // The host is the one a client connects to, however the address is written.
    for url in [
        "http://api.example.com/v1",
        "http://8.8.8.8/v1",
        "http://localhost@example.com/v1",
        "http://localhost:1@example.com/v1",
        "http://example.com?.local",
        "http://example.com#.lan",
        "http://example.com\\.local/v1",
        "http://10.1.1.1.example.com/v1",
        "http://10.0.0.1.5.example/v1",
        "http://010.0.0.1/v1",
        "http://10.0.0.256/v1",
        "http://[10.0.0.1]/v1",
        "http://example.com%2f.local/v1",
    ] {
        assert!(!providers::plain_http_allowed(url), "{url}");
    }
    assert!(providers::is_this_device("http://127.0.0.1:11434/v1") && providers::is_this_device("http://[::1]/v1"));
    for url in ["http://127.example.com/v1", "http://localhost@example.com/v1"] {
        assert!(!providers::is_this_device(url), "{url}");
    }
    let wrong = providers::key_problem(&providers::ANTHROPIC, "sk-proj-abc").expect("another's");
    assert!(wrong.contains("sk-ant-"), "{wrong}");
    assert_eq!(providers::key_problem(&providers::ANTHROPIC, "sk-ant-abc"), None);
}

#[test]
fn ai_never_loosens_its_own_safeguards() {
    for key in ai_settings::GUARDS {
        assert!(ai_settings::DESCRIBED.iter().any(|(k, _)| k == key), "{key}");
        let loose = if key.ends_with("factCheck") { "false" } else { "true" };
        assert!(set(&plain(), key, loose).is_none(), "{key}");
    }
}

/// `ArchitectureLawTest.everyModeOfAConversationHasItsRow`: each `MODE_` constant is a row of the modes, one list per fact.
#[test]
fn every_mode_of_a_conversation_has_its_row() {
    let source = include_str!("../src/ai/chat.rs");
    let id = |line: &'static str| line.strip_prefix("pub const MODE_")?.split('"').nth(1);
    let mut modes: Vec<&str> = source.lines().filter_map(id).collect();
    let mut rows: Vec<&str> = ai_modes::ALL.iter().map(|m| m.id).collect();
    assert!(modes.len() > 10, "read {} modes", modes.len());
    modes.sort_unstable();
    rows.sort_unstable();
    assert_eq!(modes, rows);
}
