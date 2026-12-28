//! `EffectsTest.kt`, by its names, over a folder of the test's own: a script written through a World compiles, is checked and is
//! read by every printing; the library's own files are never a World's to write; a newer build's script is never compiled over;
//! and nothing is written by Ai that the person did not ask for.

use neue_pages_common as common;

use std::fs;
use std::path::PathBuf;

use common::mapper::{app, asked, until};
use common::window::Window;
use neue_core::ai::chat::Usage;
use neue_core::ai::providers::prices;
use neue_core::duel::effects::fx_asks::{FxAsk, FxAsked, FxRequest, NOT_STARTED, WRITTEN};
use neue_core::duel::effects::fx_library::{self, FxStatus, PERSON};
use neue_core::json;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_core::world::world::{AI, YOU};
use neue_pages::builder::Form;
use neue_pages::effects::Effects;
use neue_pages::shell::App;
use neue_pages::world::{LineKind, Worlds, Written};

const HERALD: i32 = 900_000_201;
const ALT: i32 = 900_000_202;
const SQUIRE: i32 = 900_000_203;
const BROKEN: i32 = 900_000_204;
const NEWER: i32 = 900_000_205;

const HERALD_JS: &str = "fx.card(900000201, {
  effects: [
    fx.trigger('e1', { label: 'Search', on: fx.on.normalSummoned(), opt: fx.opt.byName(),
      does: [ fx.add({ from: 'your deck', where: fx.all(fx.nameHas('Example'), fx.monster()) }) ] }),
  ],
})";

fn card(code: i32, name: &str, kind: &str, frame: &str) -> Card {
    Card { id: CardId(code), name: name.into(), type_name: kind.into(), frame_type: frame.into(), ..Card::default() }
}

fn cards() -> CardIndex {
    let herald = Card {
        description: "If this card is Normal Summoned: You can add 1 \"Example\" monster from your Deck to your hand. You can only use this effect of \"Example Herald\" once per turn.".into(),
        alternate_ids: vec![CardId(ALT)],
        ..card(HERALD, "Example Herald", "Effect Monster", "effect")
    };
    CardIndex::build(vec![herald, card(SQUIRE, "Example Squire", "Normal Monster", "normal")])
}

fn files(w: &Window) -> PathBuf {
    w.dir.path().join("data").join("effects")
}

/// The app over the two made-up cards, and over what `change` puts in the library first, with a World open.
fn over(change: impl FnOnce(PathBuf)) -> Window {
    let mut w = Window::bare(Form::Desk, (1366, 768), 1.0);
    fs::create_dir_all(files(&w)).expect("a folder");
    change(files(&w));
    app(&mut w).builder.renew_pool(cards());
    app(&mut w).update_settings(|s| s.world.typing = 0);
    effects(&mut w, |_, _| ());
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.hands.app.with(|x: &mut Worlds, app| x.create(app, "Effects", None, YOU));
    w
}

fn effects<R>(w: &mut Window, does: impl FnOnce(&mut Effects, &mut App) -> R) -> R {
    w.hands.app.with(does)
}

fn status(w: &Window, card: i32) -> FxStatus {
    w.hands.app.held::<Effects>().expect("read").status(&w.hands.app, card)
}

fn entry(w: &Window, card: i32) -> Option<&fx_library::FxEntry> {
    w.hands.app.held::<Effects>()?.shelf().entry(&w.hands.app.builder.cards, card)
}

fn list(w: &Window) -> FxAsked {
    w.hands.app.held::<Effects>().expect("read").shelf().asked.clone()
}

fn ask(w: &Window, card: i32) -> FxAsk {
    list(w).of(card).cloned().expect("asked for")
}

fn terminal(w: &Window) -> Vec<String> {
    let worlds = w.hands.app.held::<Worlds>().expect("a world");
    worlds.terminal.iter().filter(|l| l.kind == LineKind::Note).map(|l| l.text.clone()).collect()
}

/// `path` written in the World by whoever `by` is, and what the terminal says of it once it is compiled.
fn write(w: &mut Window, name: &str, text: &str, by: &str) -> Result<String, String> {
    let before = terminal(w).len();
    let path = format!("lib/effects/{name}");
    let written = w.hands.app.with(|x: &mut Worlds, app| x.write(app, &path, text, by))?;
    assert!(matches!(written, Written::Done(_)));
    if by == AI {
        return Ok(String::new());
    }
    until(w, "what it compiled to", |w| terminal(w).len() > before);
    Ok(terminal(w).last().expect("a line").clone())
}

fn request(cards: &[i32]) -> FxRequest {
    let cards: Vec<String> = cards.iter().map(ToString::to_string).collect();
    neue_core::kotlinx::constant(&format!(
        r#"{{"id":"r1","at":1,"from":"viewer","what":"some cards","cards":[{}]}}"#,
        cards.join(",")
    ))
}

#[test]
fn a_source_written_in_a_world_compiles_checks_and_joins_the_book() {
    let mut w = over(|_| ());
    let said = write(&mut w, "900000201.js", HERALD_JS, YOU).expect("written");
    assert!(said.contains("Compiled Example Herald") && said.contains("0 errors, 0 warnings"), "{said}");
    let folder = files(&w);
    assert!(folder.join("900000201.js").is_file() && folder.join("900000201.json").is_file());
    let worlds = w.hands.app.held::<Worlds>().expect("a world");
    assert!(worlds.files.iter().any(|f| f == "lib/effects/900000201.js"), "{:?}", worlds.files);
    assert_eq!(status(&w, HERALD), FxStatus::Untested);
    assert_eq!(status(&w, ALT), FxStatus::Untested, "every printing reads the one script");
    assert_eq!(status(&w, SQUIRE), FxStatus::None);
    let gone = w.hands.app.with(|x: &mut Worlds, app| x.delete(app, "lib/effects/900000201.js", YOU));
    assert!(gone.is_ok_and(|said| said.contains("Removed 900000201's script from the library.")));
    assert!(!folder.join("900000201.json").exists());
    assert!(entry(&w, HERALD).is_none());
}

#[test]
fn the_librarys_own_files_are_never_a_worlds_to_write() {
    let mut w = over(|_| ());
    for name in ["900000201.json", "900000201.review.json", "asked.json", "played.json", "goldfish/d1.json"] {
        assert!(write(&mut w, name, "{}", YOU).is_err(), "{name}");
        assert!(!files(&w).join(name).exists(), "{name}");
    }
    let alt = write(&mut w, "900000202.js", HERALD_JS, YOU).expect_err("another printing's");
    assert!(alt.contains("900000201.js"), "{alt}");
    let ai = write(&mut w, "900000201.js", HERALD_JS, AI).expect_err("nobody asked");
    assert!(ai.contains("not asked for; offer it with fx_request"), "{ai}");
    assert!(!files(&w).join("900000201.js").exists());
    assert!(write(&mut w, "900000201.js", HERALD_JS, YOU).is_ok());
}

#[test]
fn a_script_synced_in_is_compiled_and_checked_again_and_a_newer_one_is_kept_untouched() {
    let newer = r#"{"card":900000205,"vocab":99,"name":"Later","effects":[{"id":"e1","kind":"FUTURE"}]}"#;
    let w = over(|folder| {
        let put = |name: &str, text: &str| fs::write(folder.join(name), text).expect("written");
        put("900000201.js", HERALD_JS);
        put(
            "900000201.json",
            r#"{"card":900000201,"vocab":1,"name":"Example Herald","source":"000000000000","effects":[]}"#,
        );
        put(
            "900000204.js",
            "fx.card(900000204, { effects: [ fx.ignition('e1', { from: 'monsters', does: [ fx.destroy({ ref: 'nobody' }) ] }) ] })",
        );
        put("900000205.js", "fx.card(900000205, {})");
        put("900000205.json", newer);
    });
    assert_eq!(status(&w, HERALD), FxStatus::Untested);
    let kept = fs::read_to_string(files(&w).join("900000201.json")).expect("compiled");
    assert!(!kept.contains("000000000000") && kept.contains("e1"), "compiled again from the source that came: {kept}");
    assert_eq!(status(&w, BROKEN), FxStatus::Broken);
    assert!(
        entry(&w, BROKEN)
            .and_then(|e| e.report.as_ref())
            .is_some_and(neue_core::duel::effects::fx_check::FxReport::broken)
    );
    assert_eq!(fs::read_to_string(files(&w).join("900000205.json")).expect("there"), newer, "never compiled over");
    assert!(entry(&w, NEWER).is_some_and(|e| e.compile_error.is_none()));
}

#[test]
fn a_helper_is_used_and_a_change_to_it_compiles_its_cards_again() {
    let mut w = over(|_| ());
    let helper = "function heraldSearch() { return fx.add({ from: 'your deck', where: fx.nameHas('Example') }); }";
    assert_eq!(write(&mut w, "_herald.js", helper, YOU).as_deref(), Ok("No card's script uses _herald.js yet."));
    let source = "ygo.use('lib/effects/_herald.js');\nfx.card(900000201, { effects: [ fx.trigger('e1', { on: fx.on.normalSummoned(), opt: fx.opt.byName(), does: [ heraldSearch() ] }) ] })";
    let said = write(&mut w, "900000201.js", source, YOU).expect("written");
    assert!(said.contains("Compiled Example Herald"), "{said}");
    let before = fs::read_to_string(files(&w).join("900000201.json")).expect("compiled");
    let other = helper.replace("fx.nameHas('Example')", "fx.all(fx.nameHas('Example'), fx.monster())");
    let said = write(&mut w, "_herald.js", &other, YOU).expect("written");
    assert_eq!(said, "Compiled again the 1 card that use _herald.js.");
    assert_ne!(fs::read_to_string(files(&w).join("900000201.json")).expect("compiled"), before);
}

#[test]
fn ask_then_go_then_write_then_compile_and_what_it_cost_is_kept() {
    let mut w = over(|_| ());
    // Ai's own go is none, and an offer is no go.
    assert_eq!(effects(&mut w, |e, app| e.go(app, &request(&[HERALD]), AI)), Ok(None));
    let (refused, _) = asked(&mut w, "fx_request", r#"{"cards":["Example Herald"]}"#);
    assert!(!refused && list(&w).asks.is_empty() && !files(&w).join("asked.json").exists());
    // The person's, of another printing, puts the card itself on the list.
    let go = effects(&mut w, |e, app| e.go(app, &request(&[ALT]), PERSON)).expect("kept").expect("a go");
    assert_eq!(go.cards, [HERALD]);
    let price = prices::of("anthropic", "claude-sonnet-5-5");
    let model = Some("anthropic/claude-sonnet-5-5".to_string());
    let used = |input, output| Usage { input, output, ..Usage::default() };
    effects(&mut w, |e, app| e.begin(app, "session-1", &go, used(1_000, 0), (model, price)));
    let (failed, said) = asked(
        &mut w,
        "world_write",
        &format!(
            r#"{{"path":"lib/effects/900000201.js","text":{}}}"#,
            json::to_text(&json::Element::string(HERALD_JS))
        ),
    );
    assert!(!failed && said.contains("Compiled Example Herald"), "{said}");
    effects(&mut w, |e, app| e.checked(app, HERALD, "session-1", &used(21_000, 4_000)));
    let first = ask(&w, HERALD);
    assert_eq!((first.state.as_str(), first.tokens), (WRITTEN, 24_000));
    // Another conversation's check costs nothing.
    effects(&mut w, |e, app| e.checked(app, HERALD, "other", &used(99_000, 0)));
    assert_eq!(ask(&w, HERALD).tokens, 24_000);
    let kept = fs::read_to_string(files(&w).join("asked.json")).expect("kept");
    assert!(kept.contains("24000"), "{kept}");
}

#[test]
fn a_session_that_stops_leaves_its_cards_asked_not_started() {
    let mut w = over(|_| ());
    let go = effects(&mut w, |e, app| e.go(app, &request(&[HERALD, BROKEN]), PERSON)).expect("kept").expect("a go");
    effects(&mut w, |e, app| {
        e.begin(app, "session-2", &go, Usage::default(), (None, None));
        e.ended(app, "session-2");
    });
    assert_eq!((ask(&w, HERALD).state, ask(&w, BROKEN).state), (NOT_STARTED.to_string(), NOT_STARTED.to_string()));
}

/// Another device's ask for `card`, its file put in place as a sync puts it, before the list is read again.
fn brought(w: &Window, card: i32) {
    let file = files(w).join("asked.json");
    let here = FxAsked::decode(fs::read_to_string(&file).ok().as_deref());
    fs::write(file, here.go(&request(&[card]), PERSON).expect("a go").encode()).expect("written");
}

#[test]
fn what_another_device_asked_for_outlives_a_write_a_check_and_a_conversations_end() {
    let mut w = over(|_| ());
    let go = effects(&mut w, |e, app| e.go(app, &request(&[HERALD, BROKEN]), PERSON)).expect("kept").expect("a go");
    effects(&mut w, |e, app| e.begin(app, "session-1", &go, Usage::default(), (None, None)));
    let there = |w: &Window| list(w).asks.iter().map(|a| a.card).filter(|c| *c > 900_000_300).collect::<Vec<_>>();
    brought(&w, 900_000_301);
    write(&mut w, "900000201.js", HERALD_JS, AI).expect("written");
    assert_eq!(there(&w), [900_000_301], "a write");
    brought(&w, 900_000_302);
    effects(&mut w, |e, app| e.checked(app, HERALD, "session-1", &Usage { input: 9_000, ..Usage::default() }));
    assert_eq!(there(&w), [900_000_301, 900_000_302], "a check");
    brought(&w, 900_000_303);
    effects(&mut w, |e, app| e.ended(app, "session-1"));
    assert_eq!(there(&w), [900_000_301, 900_000_302, 900_000_303], "the end");
    assert_eq!((ask(&w, HERALD).state, ask(&w, BROKEN).state), (WRITTEN.to_string(), NOT_STARTED.to_string()));
}

#[test]
fn a_list_and_targets_that_cannot_be_read_are_never_written_over() {
    let torn = "{\"asks\": 7";
    let mut w = over(|folder| {
        fs::write(folder.join("asked.json"), torn).expect("written");
        fs::create_dir_all(folder.join("goldfish")).expect("a folder");
        fs::write(folder.join("goldfish/d1.json"), torn).expect("written");
    });
    let why = effects(&mut w, |e, app| e.go(app, &request(&[HERALD]), PERSON)).expect_err("not read");
    assert!(why.contains("asked.json"), "{why}");
    assert!(effects(&mut w, |e, app| e.go_profile(app, &request(&[HERALD]), "crew", 5)).is_err());
    assert_eq!(fs::read_to_string(files(&w).join("asked.json")).expect("there"), torn);
    app(&mut w).builder.deck_id = Some("d1".into());
    let held = "This deck's goldfish targets and results are there but could not be read just now";
    for input in ["{}", r#"{"name":"Two bodies","all":[{"t":"interruptions","n":1}]}"#, r#"{"remove":"x"}"#] {
        let (failed, said) = asked(&mut w, "fx_target", input);
        assert!(failed && said.starts_with(held), "{input}: {said}");
    }
    assert_eq!(fs::read_to_string(files(&w).join("goldfish/d1.json")).expect("there"), torn);
    // Once the list reads again, what was asked for before is still there beside the new.
    fs::write(files(&w).join("asked.json"), r#"{"asks":[{"card":900000203}]}"#).expect("mended");
    effects(&mut w, |e, app| e.go(app, &request(&[HERALD]), PERSON)).expect("kept").expect("a go");
    assert_eq!(list(&w).asks.iter().map(|a| a.card).collect::<Vec<_>>(), [SQUIRE, HERALD]);
}

#[test]
fn a_card_that_throws_is_said_and_never_played() {
    let mut w = over(|_| ());
    for (text, why) in
        [("fx.card(900000201, {", "SyntaxError"), ("fx.card(900000201, { effects: [ nothing ] })", "nothing")]
    {
        let said = write(&mut w, "900000201.js", text, YOU).expect("written");
        assert!(said.contains("did not compile") && said.contains(why) && said.contains("line 1"), "{said}");
        assert_eq!(status(&w, HERALD), FxStatus::Broken);
    }
    let (failed, said) = asked(&mut w, "fx_check", r#"{"card":"Example Herald"}"#);
    assert!(failed && said.contains("did not compile"), "{said}");
}
