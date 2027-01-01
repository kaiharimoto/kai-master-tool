//! The window of an app Ai made, worked as a window works it: every widget pressed, typed into and dragged, what its app then
//! hears, what the desktop does for it on a press, and what it can never do by itself. A picture cannot say any of it.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::quick::quick;
use common::window::Window;
use neue_core::json::Element;
use neue_core::model::card::{BanStatus, Card};
use neue_core::search::card_index::CardIndex;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::AppRef;
use neue_core::world::desk::avatar_target::Anchor;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::shell::{App, PageId};
use neue_pages::world::Worlds;

const HEARS: &str = r"
function on(s, e) {
  s.heard.push(e.id + ' ' + e.type + ' ' + JSON.stringify(e.value));
  if (e.id === 'boom') { null.x; }
  if (e.id === 'slow') { while (true) {} }
  if (!s.deaf) s[e.id] = e.value;
  return s;
}";

const FORM: &str = r"
function init() {
  return { heard: [], count: 2, level: 0.4, live: 0.5, name: 'Reed', size: 40, quick: '', pick: null, way: 'a', on: false,
           some: ['x'], card: null, deck: null };
}
function view(s) {
  return ui.col({ gap: 2 }, [
    ui.stepper({ id: 'count', label: 'Copies', value: s.count, min: 1, max: 3, hint: 'One to three' }),
    ui.stepper({ id: 'fives', label: 'Fives', value: 10, min: 0, max: 20, step: 5 }),
    ui.slider({ id: 'level', label: 'Level', value: s.level, min: 0, max: 1, step: 0.1 }),
    ui.slider({ id: 'live', label: 'Live', value: s.live, min: 0, max: 1, live: true }),
    ui.input({ id: 'name', label: 'Name', value: s.name, placeholder: 'Who' }),
    ui.input({ id: 'size', label: 'Size', value: s.size, kind: 'number', min: 40, max: 60 }),
    ui.input({ id: 'quick', label: 'Quick', value: s.quick, live: true }),
    ui.select({ id: 'pick', label: 'Against', value: s.pick, options: ['Pond', 'Marsh'] }),
    ui.segmented({ id: 'way', label: 'Went', value: s.way, options: [{ value: 'a', label: 'First' }, { value: 'b', label: 'Second' }] }),
    ui.toggle({ id: 'on', label: 'Sided', value: s.on }),
    ui.checks({ id: 'some', label: 'Holds', options: ['x', 'y', 'z'], values: s.some }),
    ui.cardPicker({ id: 'card', label: 'Card', value: s.card }),
    ui.deckPicker({ id: 'deck', label: 'Deck', value: s.deck }),
    ui.row([
      ui.button({ id: 'log', label: 'Log it', kind: 'primary' }),
      ui.button({ id: 'off', label: 'Not now', disabled: true }),
      ui.button({ label: 'Take a copy', copy: 'the words' }),
      ui.button({ label: 'The page', open: 'world://boards/b2' }),
      ui.button({ id: 'boom', label: 'Break' })
    ])
  ]);
}";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.lay_out();
    done
}

/// Heard, as the window hears it, until `ok`.
fn until(w: &mut Window, what: &str, ok: impl Fn(&Worlds) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !on(w, |x, _| ok(x)) {
        assert!(Instant::now() < end, "waited for {what}");
        std::thread::sleep(Duration::from_millis(3));
        w.hands.dispatch(Input::Tick);
    }
    w.settled();
}

fn key(slug: &str) -> String {
    AppRef::Made(slug.into()).key()
}

/// The app `slug` made of `code`, in a window as large as the desktop, its first screen up.
fn made(w: &mut Window, slug: &str, code: &str) {
    let m = AppManifest { name: "Form".into(), kind: "tracker".into(), ..AppManifest::new(slug) };
    on(w, |x, app| x.make_app(app, &m, code)).expect("taken");
    until(w, "the app tried", |x| x.apps.made.is_some());
    on(w, |x, _| x.apps.made.take()).expect("came").expect("it runs");
    on(w, |x, _| {
        x.desk.open(&AppRef::Made(slug.into()));
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: key(slug), at });
    });
    until(w, "its screen", |x| x.apps.live(slug).is_some_and(|h| h.tree.is_some() && h.idle()));
}

fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.go(PageId::World);
    on(&mut w, |x, app| x.create(app, "Apps", None, YOU));
    w
}

fn window(view: &str) -> Window {
    let mut w = over(Form::Desk, (1366, 1600), 1.0);
    made(&mut w, "form", &format!("{view}{HEARS}"));
    w
}

fn idle(w: &mut Window) {
    until(w, "its answers", |x| x.apps.live("form").is_some_and(neue_pages::world::AppHost::idle));
}

/// What the app has heard since it was last asked.
fn heard(w: &mut Window) -> Vec<String> {
    idle(w);
    let state = on(w, |x, _| x.app_state_for_ai("form")).expect("a state");
    let state =
        neue_core::json::parse(state.lines().find(|l| l.starts_with('{')).expect("a line of it")).expect("json");
    let list = state.as_object().and_then(|o| o.get("heard")).cloned();
    let Some(Element::Array(list)) = list else { panic!("no list in {state:?}") };
    let all: Vec<String> = list.iter().filter_map(|e| e.content().map(str::to_string)).collect();
    let was = HEARD.with(|h| h.replace(all.len()));
    all.into_iter().skip(was).collect()
}

thread_local! {
    static HEARD: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The name of a part of the widget whose id is `id`.
fn of(w: &Window, part: &str, id: &str) -> String {
    let names = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
    let tail = format!(":{part}:{id}");
    let mut found = names.filter(|n| n.starts_with("world:made:") && n.ends_with(&tail));
    found.next().unwrap_or_else(|| panic!("no {part} of {id:?}"))
}

fn click(w: &mut Window, part: &str, id: &str) {
    let name = of(w, part, id);
    w.click(&name);
}

fn pressed(w: &mut Window, part: &str, id: &str) -> Vec<String> {
    click(w, part, id);
    heard(w)
}

fn erase(w: &mut Window, many: usize) {
    (0..many).for_each(|_| w.key("backspace"));
}

#[test]
fn a_count_goes_a_step_at_a_time_and_stops_at_its_ends() {
    let mut w = window(FORM);
    assert_eq!(pressed(&mut w, "raise", "count"), ["count change 3"]);
    assert_eq!(w.why_not(&of(&w, "raise", "count")).as_deref(), Some("No more allowed"));
    assert_eq!(pressed(&mut w, "raise", "count"), [""; 0]);
    assert_eq!(pressed(&mut w, "lower", "count"), ["count change 2"]);
    assert_eq!(pressed(&mut w, "lower", "count"), ["count change 1"]);
    assert_eq!(w.why_not(&of(&w, "lower", "count")).as_deref(), Some("None to remove"));
    assert_eq!(pressed(&mut w, "raise", "fives"), ["fives change 11"], "a whole step, whatever step it asked");
    assert!(w.says("steps of 5") && w.says("One to three"));
}

#[test]
fn an_amount_is_stepped_and_scrubbed_and_sent_as_the_hand_lets_go() {
    let mut w = window(FORM);
    assert!(w.says("0.40"));
    assert_eq!(pressed(&mut w, "raise", "level"), ["level change 0.5"]);
    let name = of(&w, "slide", "level");
    let r = w.hands.page.press_at(&name).expect("its figure");
    let (y, wide) = (f32::midpoint(r[1], r[3]), r[2] - r[0]);
    let from = r[0] + 1.0;
    w.point((from, y));
    w.hands.dispatch(Input::Pressed(from, y, Button::Primary, false));
    // Up and down is no way for it to go.
    w.hands.dispatch(Input::Moved(from, y + 4.0));
    assert!(w.says("0.50"));
    w.hands.dispatch(Input::Moved(from + wide * 0.31, y));
    assert!(w.says("0.80"), "{:?}", w.said());
    assert_eq!(heard(&mut w), [""; 0], "nothing is sent while it is held");
    w.hands.dispatch(Input::Moved(from + wide * 9.0, y));
    assert!(w.says("1"), "no further than its end");
    w.hands.dispatch(Input::Moved(from + wide * 0.21, y));
    w.hands.dispatch(Input::Released(from + wide * 0.21, y, Button::Primary));
    let sent = heard(&mut w);
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert!(sent[0].starts_with("level change 0.69999"), "{sent:?}");
    // One with no steps goes by hundredths; a live one is told as it moves, and the last always.
    let sent = pressed(&mut w, "lower", "live");
    assert!(!sent.is_empty() && sent.iter().all(|s| s.starts_with("live change 0.49")), "{sent:?}");
    let r = w.hands.page.press_at(&of(&w, "slide", "live")).expect("its figure");
    let (y, wide) = (f32::midpoint(r[1], r[3]), r[2] - r[0]);
    w.point((r[0] + 1.0, y));
    w.hands.dispatch(Input::Pressed(r[0] + 1.0, y, Button::Primary, false));
    w.hands.dispatch(Input::Moved(r[0] + 1.0 + wide * 0.2, y));
    let sent = heard(&mut w);
    assert!(!sent.is_empty() && sent.iter().all(|s| s.starts_with("live change 0.")), "as it moves: {sent:?}");
    w.hands.dispatch(Input::Released(r[0] + 1.0 + wide * 0.2, y, Button::Primary));
    let sent = heard(&mut w);
    assert!(sent.len() == 1 && sent[0].starts_with("live change 0.68"), "and where it was let go: {sent:?}");
}

#[test]
fn a_line_is_sent_with_enter_or_as_the_keys_leave_it_and_only_when_it_changed() {
    let mut w = window(FORM);
    click(&mut w, "field", "name");
    w.key("enter");
    assert_eq!(heard(&mut w), [""; 0], "it says what the app has");
    w.typed("s");
    assert_eq!(heard(&mut w), [""; 0], "nothing is sent as it is typed");
    w.key("enter");
    assert_eq!(heard(&mut w), ["name change \"Reeds\""]);
    w.typed("!");
    click(&mut w, "field", "size");
    assert_eq!(heard(&mut w), ["name change \"Reeds!\""], "the keys left it");
    // A number is held within its ends, and what is no number is not sent.
    erase(&mut w, 2);
    w.typed("99");
    w.key("enter");
    assert_eq!(heard(&mut w), ["size change 60"]);
    assert!(w.says("60"), "the line says what the app made of it");
    erase(&mut w, 2);
    w.typed("many");
    w.key("enter");
    assert_eq!(heard(&mut w), [""; 0]);
    click(&mut w, "field", "quick");
    assert_eq!(heard(&mut w), [""; 0], "it is still no number as the keys leave it");
    assert!(w.says("many"), "and is not lost");
    w.typed("a");
    assert_eq!(heard(&mut w), ["quick change \"a\""], "a live one as it is typed");
}

#[test]
fn a_choice_is_one_of_its_own_and_the_one_in_force_sends_nothing() {
    let mut w = window(FORM);
    click(&mut w, "menu", "pick");
    assert_eq!(w.menu(), ["Choose", "Pond", "Marsh"]);
    assert_eq!(w.chosen(), ["Choose"]);
    w.click("menu:choices:none");
    assert_eq!(heard(&mut w), [""; 0]);
    click(&mut w, "menu", "pick");
    w.click("menu:choices:1");
    assert_eq!(heard(&mut w), ["pick change \"Marsh\""]);
    click(&mut w, "menu", "pick");
    assert_eq!((w.menu(), w.chosen()), (vec!["Pond".into(), "Marsh".into()], vec!["Marsh".into()]));
    w.click("menu:choices:1");
    heard(&mut w);
    assert_eq!(pressed(&mut w, "0", "way"), [""; 0]);
    assert_eq!(pressed(&mut w, "1", "way"), ["way change \"b\""]);
    assert_eq!(pressed(&mut w, "press", "on"), ["on change true"]);
    assert_eq!(pressed(&mut w, "press", "on"), ["on change false"]);
    assert_eq!(pressed(&mut w, "2", "some"), ["some change [\"x\",\"z\"]"]);
    assert_eq!(pressed(&mut w, "0", "some"), ["some change [\"z\"]"]);
}

#[test]
fn a_card_is_found_by_its_name_and_a_deck_among_the_library_s() {
    let mut w = over(Form::Desk, (1366, 1600), 1.0);
    w.keep("d-b", "the Marsh", &[0, 1], None);
    w.keep("d-c", "anvil", &[2], None);
    w.keep("d-a", "Kiln", &[2], None);
    w.hands.app.builder.deck_id = Some("d-b".into());
    w.hands.app.builder.name = "the Marsh".into();
    made(&mut w, "form", &format!("{FORM}{HEARS}"));
    let card = w.hands.app.builder.cards.cards()[0].clone();
    click(&mut w, "field", "card");
    let words: Vec<char> = card.name.chars().collect();
    w.typed(&words[0].to_string());
    assert!(!w.hands.page.presses().iter().any(|(p, _)| p.name.ends_with(":0:card")), "a letter is too few");
    w.typed(&words[1..].iter().collect::<String>());
    w.settled();
    assert!(w.has(&of(&w, "0", "card")));
    let sent = pressed(&mut w, "0", "card");
    assert_eq!(sent, [format!("card change {}", card.id.0)]);
    assert!(!w.hands.page.presses().iter().any(|(p, _)| p.name.ends_with(":0:card")), "what it offered is put away");
    assert!(w.says(&card.name));
    click(&mut w, "menu", "deck");
    assert_eq!(w.menu(), ["Choose a deck", "the Marsh (open)", "anvil", "Kiln"], "the open one first");
    w.click("menu:choices:2");
    assert_eq!(heard(&mut w), ["deck change \"d-a\""]);
    assert!(w.says("Kiln\u{2026}"));
}

#[test]
fn a_button_sends_its_press_and_the_desktop_copies_and_opens_only_on_one() {
    let mut w = window(FORM);
    let tabs = |w: &mut Window| on(w, |x, _| x.desk.desk.tabs.tabs.len());
    let before = tabs(&mut w);
    assert!(w.asked().is_empty(), "nothing is copied by drawing it");
    assert_eq!(pressed(&mut w, "press", "log"), ["log press true"]);
    assert_eq!(w.why_not(&of(&w, "press", "off")).as_deref(), Some("The app has it turned off"));
    assert_eq!(pressed(&mut w, "press", "off"), [""; 0]);
    let named = |w: &Window, n: usize| {
        let all = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
        all.filter(|n| n.starts_with("world:made:form:") && n.ends_with(":press:")).nth(n).expect("a button")
    };
    let copy = named(&w, 0);
    w.click(&copy);
    assert_eq!(w.asked(), [Ask::Copy { text: "the words".into(), said: "Copied".into() }]);
    assert_eq!(tabs(&mut w), before, "no address is opened without its press");
    let open = named(&w, 1);
    w.click(&open);
    assert_eq!(heard(&mut w), [""; 0], "a button with no name of its own sends nothing");
    let shown = on(&mut w, |x, _| x.desk.desk.tabs.tabs.iter().map(|t| t.address.clone()).collect::<Vec<_>>());
    assert!(shown.contains(&"world://boards/b2".to_string()), "{shown:?}");
}

#[test]
fn what_went_wrong_is_a_line_over_the_app_with_its_code_a_press_away() {
    let mut w = window(FORM);
    click(&mut w, "press", "boom");
    until(&mut w, "the throw", |x| x.apps.live("form").is_some_and(|h| h.failure.is_some()));
    assert!(w.mentions("on(press boom) failed at line"), "{:?}", w.said());
    assert!(w.says("Log it"), "its last screen stays");
    click(&mut w, "code", "");
    let (path, front) = on(&mut w, |x, _| (x.editor_path.clone(), x.desk.desk.front.clone()));
    assert_eq!((path.as_deref(), front.as_deref()), (Some("apps/form/main.js"), Some("editor")));
    let line = on(&mut w, |x, _| x.apps.live("form").and_then(|h| h.failure.as_ref()?.line)).expect("a line");
    assert!(w.mentions(&format!("The error is at line {line}")), "{:?}", w.said());
    // What was being written goes on the disk before a code takes its place.
    on(&mut w, |x, app| {
        x.write(app, "notes.md", "one", YOU).expect("written");
        x.show_file(Some("notes.md".into()));
        x.person_edited("two".into());
        x.desk.open(&AppRef::Made("form".into()));
    });
    click(&mut w, "code", "");
    assert_eq!(on(&mut w, |x, _| x.peek("notes.md")).as_deref(), Some("two"));
}

#[test]
fn its_menu_shows_its_code_goes_back_starts_fresh_and_deletes_after_asking() {
    let mut w = window(FORM);
    click(&mut w, "more", "");
    assert_eq!(
        w.menu(),
        [
            "Show code | In the Editor; a save is a new version",
            "Start fresh | The state kept aside as state.prev.json",
            "Delete\u{2026}"
        ]
    );
    pressed(&mut w, "press", "log");
    w.key("escape");
    pressed(&mut w, "press", "log");
    click(&mut w, "more", "");
    w.click("menu:app:fresh");
    HEARD.with(|h| h.set(0));
    assert_eq!(heard(&mut w), [""; 0], "its state is new");
    on(&mut w, |x, app| x.write(app, "apps/form/main.js", &format!("// two\n{FORM}{HEARS}"), YOU)).expect("written");
    idle(&mut w);
    assert!(w.says("\u{b7} v2"), "{:?}", w.said());
    click(&mut w, "more", "");
    assert_eq!(w.menu()[1], "Back to v1 | Its code as v3; the state kept");
    w.click("menu:app:v1");
    idle(&mut w);
    assert!(w.mentions("Back to v1, now v3"));
    click(&mut w, "more", "");
    w.click("menu:app:delete");
    assert_eq!(w.menu(), ["Delete \u{201c}Form\u{201d} and its state | This cannot be undone", "Keep it"]);
    w.click("menu:app:keep");
    assert!(on(&mut w, |x, _| x.apps.live("form").is_some()));
    click(&mut w, "more", "");
    w.click("menu:app:delete");
    w.click("menu:app:delete");
    w.settled();
    assert!(on(&mut w, |x, _| x.desk.apps.is_empty() && x.apps.live("form").is_none()));
    assert!(w.mentions("Deleted"));
}

const ROWS: &str = r"
function init() { return { heard: [], n: 120 }; }
function view(s) {
  var rows = [];
  for (var i = 0; i < s.n; i++) rows.push(['Row ' + i, String(i)]);
  return ui.col([
    ui.table({ id: 'rows', columns: ['Name', 'Count'], rows: rows, pickable: true }),
    ui.table({ id: 'none', columns: ['Name'], rows: [] }),
    ui.table({ columns: ['Page'], rows: [{ cells: ['The page'], open: 'world://boards/b3' }, { cells: ['A site'], open: 'https://example.com' }] }),
    ui.markdown('See world://boards/b4 and https://example.com, then world://boards/b4 again.')
  ]);
}";

#[test]
fn a_table_shows_fifty_rows_at_a_time_and_only_the_world_s_own_addresses_open() {
    let mut w = over(Form::Desk, (1366, 2600), 1.0);
    made(&mut w, "form", &format!("{ROWS}{HEARS}"));
    assert!(w.says("1\u{2013}50 of 120") && w.says("Row 49") && !w.says("Row 50") && w.says("No rows."));
    assert_eq!(w.why_not(&of(&w, "back", "rows")).as_deref(), Some("The first page"));
    click(&mut w, "next", "rows");
    assert!(w.says("51\u{2013}100 of 120") && w.says("Row 50") && !w.says("Row 49"));
    assert_eq!(pressed(&mut w, "51", "rows"), ["rows pick 51"], "its number in the whole of it");
    click(&mut w, "next", "rows");
    assert!(w.says("101\u{2013}120 of 120"));
    assert_eq!(w.why_not(&of(&w, "next", "rows")).as_deref(), Some("The last page"));
    click(&mut w, "back", "rows");
    assert!(w.says("Row 50"));
    let names: Vec<String> = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone()).collect();
    let bare: Vec<&String> = names.iter().filter(|n| n.starts_with("world:made:form:") && n.ends_with("0:")).collect();
    assert_eq!(bare.len(), 2, "the row with a page and the one link under the words: {bare:?}");
    assert!(!names.iter().any(|n| n.starts_with("world:made:form:3:1:")), "a site is no address of an app's");
    assert!(w.says("boards/b4"), "{:?}", w.said());
    for (name, address) in [(bare[0].clone(), "world://boards/b3"), (bare[1].clone(), "world://boards/b4")] {
        on(&mut w, |x, _| x.desk.open(&AppRef::Made("form".into())));
        w.click(&name);
        let tabs = on(&mut w, |x, _| x.desk.desk.tabs.tabs.iter().map(|t| t.address.clone()).collect::<Vec<_>>());
        assert!(tabs.iter().any(|t| t == address), "{address}: {tabs:?}");
    }
}

const PICKS: &str = r"
function init() { return { heard: [] }; }
function view(s) {
  return ui.col([
    ui.cards({ id: 'strip', cards: [CARDS], pickable: true }),
    ui.cards({ cards: [CARDS] }),
    ui.card({ id: 'one', card: CARD, label: 'The starter', pickable: true }),
    ui.card({ card: 'Nobody', size: 'large', label: 'Not in the pool' })
  ]);
}";

#[test]
fn a_card_to_pick_is_picked_by_the_press_that_opens_it() {
    let mut w = over(Form::Desk, (1366, 1200), 1.0);
    let cards: Vec<_> = w.hands.app.builder.cards.cards()[..3].to_vec();
    let codes = cards.iter().map(|c| format!("'{}'", c.id.0)).collect::<Vec<_>>().join(", ");
    let code = PICKS.replace("[CARDS]", &format!("[{codes}]")).replace("CARD,", &format!("'{}',", cards[1].id.0));
    made(&mut w, "form", &format!("{code}{HEARS}"));
    assert_eq!(pressed(&mut w, "2", "strip"), [format!("strip pick \"{}\"", cards[2].id.0)]);
    assert_eq!(w.hands.app.desk.viewing.take(), Some(cards[2].id));
    w.settled();
    // Beside its art the one card is only picked.
    let r = w.hands.page.press_at(&of(&w, "press", "one")).expect("the card");
    w.click_at((r[2] - 3.0, f32::midpoint(r[1], r[3])), Button::Primary);
    assert_eq!(heard(&mut w), [format!("one pick \"{}\"", cards[1].id.0)]);
    assert_eq!(w.hands.app.desk.viewing, None);
    pressed(&mut w, "art", "one");
    assert_eq!(w.hands.app.desk.viewing.take(), Some(cards[1].id));
    assert!(w.says(&cards[1].name) && w.says("The starter") && w.says("Nobody"));
    // Forbidden, each says so in its corner (B773).
    let noughts = |w: &Window| w.said().iter().filter(|said| *said == "0").count();
    let before = noughts(&w);
    let forbidden = |card: &Card| Card { tcg_ban_status: BanStatus::Forbidden, ..card.clone() };
    let all = w.hands.app.builder.cards.cards().iter().map(forbidden).collect();
    w.hands.app.builder.renew_pool(CardIndex::build(all));
    w.hands.lay_out();
    assert_eq!(noughts(&w), before + 6, "three in the strip, one alone and two more at the foot");
}

#[test]
fn a_screen_that_goes_too_far_is_cut_and_said_and_the_page_goes_on() {
    quick(Duration::from_secs(5), || {
        let hostile = r"
function init() { return { heard: [] }; }
function view(s) {
  var deep = ui.text('the bottom');
  for (var i = 0; i < 60; i++) deep = ui.col([deep]);
  var wide = [];
  for (var j = 0; j < 5000; j++) wide.push(ui.text('w' + j));
  var long = new Array(1000001).join('m');
  return ui.col([
    ui.text(long), deep, ui.text('red', { color: 'no colour', font: 'Comic', size: 90 }),
    ui.stepper({ id: 'n', value: 'lots', min: 'none', max: {} }),
    ui.slider({ id: 's', value: 1e308, min: 5, max: -5 }),
    ui.board('image', '../../../etc/passwd'),
    { type: 'webview', url: 'https://example.com' },
    ui.col(wide)
  ]);
}";
        let mut w = over(Form::Desk, (1366, 768), 1.0);
        made(&mut w, "form", &format!("{hostile}{HEARS}"));
        let from = Instant::now();
        w.hands.lay_out();
        let took = from.elapsed();
        let nodes = on(&mut w, |x, _| x.apps.live("form").and_then(|h| h.tree.as_ref().map(|t| t.nodes)));
        assert!(nodes.is_some_and(|n| n <= 3_001), "{nodes:?}");
        let all: Vec<String> = w.hands.page.readings().into_iter().map(|r| r.value).collect();
        assert!(all.iter().any(|s| s.contains("a widget from a newer version")), "the one nobody knows is named");
        assert!(all.iter().all(|s| s.len() < 100_000 && !s.contains("root:")));
        println!("laid out in {took:?}");
        took
    });
}

#[test]
fn a_window_closed_and_opened_again_begins_from_the_app_s_own_state() {
    let mut w = window(FORM);
    click(&mut w, "field", "name");
    w.typed("s");
    pressed(&mut w, "raise", "count");
    on(&mut w, |x, _| x.desk.close(&key("form")));
    w.settled();
    assert!(on(&mut w, |x, _| x.apps.live("form").is_none()), "nothing of it runs on");
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("form".into())));
    until(&mut w, "its screen", |x| x.apps.live("form").is_some_and(|h| h.tree.is_some()));
    assert!(w.says("3") && w.says("Reed"), "a line half written went with its window: {:?}", w.said());
}

#[test]
fn ai_finds_a_widget_by_its_id() {
    let mut w = window(FORM);
    let at = on(&mut w, |x, _| x.desk.avatar.targets.rect(Some(&key("form")), Anchor::Widget, Some("log")));
    let r = w.hands.page.press_at(&of(&w, "press", "log")).expect("the button");
    let at = at.expect("where it is");
    assert!((at.w - f64::from(r[2] - r[0])).abs() < 20.0 && at.h >= f64::from(r[3] - r[1]), "{at:?} {r:?}");
}

#[test]
fn a_phone_works_an_app_with_a_finger() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    made(&mut w, "form", &format!("{FORM}{HEARS}"));
    let name = of(&w, "raise", "count");
    w.tap(&name);
    assert_eq!(heard(&mut w), ["count change 3"]);
    let name = of(&w, "slide", "level");
    let r = w.hands.page.press_at(&name).expect("its figure");
    assert!(r[3] - r[1] >= 48.0 * 2.625 - 1.0, "a finger's line");
}

/// The app `slug` put where a sync would put it, untried, in a window as large as the desktop.
fn arrived(w: &mut Window, slug: &str, code: Option<&str>) {
    let world = on(w, |x, _| x.open.as_ref().expect("a world").id.clone());
    if let Some(code) = code {
        let root = w.hands.app.folder.clone().expect("a folder");
        let world = format!("world/{world}");
        let store = neue_script::store::AppStore::new(&root, &world);
        store.make(&AppManifest { name: "Came".into(), ..AppManifest::new(slug) }, code, 1).expect("made");
    }
    on(w, |x, _| x.desk.open(&AppRef::Made(slug.into())));
}

#[test]
fn an_app_that_is_not_there_and_one_that_never_started_say_so() {
    let mut w = over(Form::Desk, (1366, 900), 1.0);
    arrived(&mut w, "nobody", None);
    until(&mut w, "it was looked for", |x| x.apps.live("nobody").is_some_and(|h| h.missing));
    assert!(w.says("No such app.") && w.says("It was deleted, or has not reached this device yet."), "{:?}", w.said());

    arrived(&mut w, "broken", Some("function init() { null.x; }\nfunction view(s) { return ui.text('up'); }"));
    assert!(w.says("Starting\u{2026}"), "{:?}", w.said());
    until(&mut w, "its throw", |x| x.apps.live("broken").is_some_and(|h| h.failure.is_some()));
    assert!(w.says("It did not start.") && !w.says("Starting\u{2026}"), "{:?}", w.said());
    let why = "Its first call failed: the line above says where. Ask Ai to fix it, or open its code.";
    assert!(w.says(why) && w.mentions("init() failed at line 1"), "{:?}", w.said());
    // Nothing of it is kept to begin afresh from: its code is what there is.
    assert!(w.says("Show code \u{2192}") || w.mentions("Show code"));
    assert!(!w.mentions("Start fresh"));
}

#[test]
fn a_version_that_cannot_go_on_offers_to_begin_afresh_and_the_line_over_it_goes() {
    let mut w = window(&format!("{FORM}\n"));
    click(&mut w, "raise", "count");
    idle(&mut w);
    // The next version reads what this one never kept.
    let next = "function init() { return { deep: { down: 'here' }, heard: [] }; }\n\
                function view(s) { return ui.text(s.deep.down); }";
    on(&mut w, |x, app| x.put_app(app, "form", next, None, YOU)).expect("written");
    until(&mut w, "its throw", |x| x.apps.live("form").is_some_and(|h| h.failure.is_some()));
    assert!(w.mentions("Start fresh") && w.says("Log it"), "its last screen stays, faded: {:?}", w.said());
    click(&mut w, "fresh", "");
    until(&mut w, "its screen", |x| x.apps.live("form").is_some_and(|h| h.failure.is_none() && h.idle()));
    assert!(w.says("here") && !w.mentions("Start fresh"), "{:?}", w.said());
}

#[test]
fn a_line_of_its_own_stands_over_an_app_until_it_is_dismissed_and_a_long_call_is_said() {
    let mut w = window(FORM);
    assert!(!w.mentions("Dismiss") && !w.says("Working"));
    // More presses than it can take while it is at one that never ends.
    on(&mut w, |x, app| {
        for i in 0..40 {
            let id = if i == 0 { "slow" } else { "log" };
            x.send_app(app, "form", (id, "press", Element::literal("true")), YOU);
        }
    });
    assert!(w.mentions("Events came faster than the app could answer"), "{:?}", w.said());
    until(&mut w, "the word on its bar", |x| x.apps.live("form").is_some_and(|h| h.busy(x.now())));
    assert!(w.says("Working"), "{:?}", w.said());
    click(&mut w, "dismiss", "");
    assert!(!w.mentions("Events came faster"));
}

/// What each part of the app says it does and is called, by part and id.
fn parts(w: &Window) -> Vec<String> {
    let of = |p: &neue_kit::press::Press| {
        let part: Vec<&str> = p.name.strip_prefix("world:made:form:")?.splitn(2, ':').collect();
        let said = [("", &p.caption), ("called ", &p.label), ("why ", &p.reason), ("tip ", &p.tip)];
        let said: Vec<String> = said.iter().filter_map(|(is, w)| Some(format!("{is}{}", w.as_ref()?))).collect();
        Some(format!("{} | {}", part[1], said.join(" | ")))
    };
    w.hands.page.presses().into_iter().filter_map(|(p, _)| of(p)).collect()
}

#[test]
fn every_part_says_what_it_does_and_is_called() {
    let w = window(FORM);
    let form = [
        "more: | called More | tip The app's code, its versions, a fresh start",
        "lower:count | called Remove one",
        "raise:count | called Add one",
        "lower:fives | called Remove one",
        "raise:fives | called Add one",
        "lower:level | called Less Level",
        "slide:level | Level",
        "raise:level | called More Level",
        "lower:live | called Less Live",
        "slide:live | Live",
        "raise:live | called More Live",
        "field:name | ",
        "field:size | ",
        "field:quick | ",
        "menu:pick | Choose the Against",
        "0:way | ",
        "1:way | ",
        "press:on | Turn on | called Sided",
        "0:some | Turn off | called x",
        "1:some | Turn on | called y",
        "2:some | Turn on | called z",
        "field:card | ",
        "menu:deck | Choose the deck",
        "press:log | ",
        "press:off | why The app has it turned off",
        "press: | ",
        "press: | ",
        "press:boom | ",
    ];
    assert_eq!(parts(&w), form);

    // Cards that may be picked, and one that may not; rows that are, that lead somewhere, and that do neither; and what has no
    // name of its own.
    let more = r"
function init() { return { heard: [], on: true }; }
function view(s) {
  return ui.col([
    ui.cards({ id: 'hand', cards: [CARD], pickable: true, title: 'In hand' }),
    ui.cards({ cards: [CARD], title: '  ' }),
    ui.card({ id: 'one', card: CARD, label: 'A light', size: 'large', pickable: true }),
    ui.table({ id: 'rows', columns: ['Way'], rows: [['a'], { cells: ['b'], open: 'world://boards/b1' }], pickable: true }),
    ui.table({ columns: ['Way'], rows: [['c']] }),
    ui.toggle({ id: 'bare', label: ' ', value: s.on }),
    ui.select({ id: 'none', label: ' ', value: 'x', options: ['x'] }),
    ui.slider({ id: 'slid', label: ' ', value: 1, min: 0, max: 4 }),
    ui.progress({ value: 0.5, label: ' ' }),
    ui.button({ id: 'plain', label: ' ' })
  ]);
}";
    let mut w = over(Form::Desk, (1366, 2600), 1.0);
    let card = w.hands.app.builder.cards.cards()[0].name.clone();
    made(&mut w, "form", &format!("{}{HEARS}", more.replace("CARD", &format!("'{card}'"))));
    let said = [
        "more: | called More | tip The app's code, its versions, a fresh start",
        "0:hand | Pick",
        "0:hand | Open",
        "press:one | Pick",
        "art:one | Open",
        "0:rows | Pick",
        "1:rows | Open",
        "press:bare | Turn off",
        "menu:none | Choose",
        "lower:slid | called Less",
        "slide:slid | ",
        "raise:slid | called More",
        "press:plain | ",
    ];
    assert_eq!(parts(&w), said);
    assert!(w.says("A light") && w.says("Progress") && w.says("50%") && !w.says("In hand"), "{:?}", w.said());
}

#[test]
fn an_app_s_lines_are_worked_as_every_field_is_and_one_that_is_live_tells_its_app() {
    let mut w = window(
        "function init() { return { heard: [] }; } function view(s) { return ui.col([ui.input({ id: 'plain', label: 'Plain', value: s.plain || 'marsh' }), \
         ui.input({ id: 'told', label: 'Told', value: s.told || 'marsh', live: true })]); }",
    );
    for id in ["plain", "told"] {
        let name = of(&w, "field", id);
        w.works_as_a_field(&name);
    }
    // At most eight times a second: of letters typed one upon another the first is told at once.
    assert!(heard(&mut w).contains(&"told change \"r\"".to_string()));
}

/// `words` typed in a live field a letter every 40 ms, the app taking 60 to draw: what the field says once all is heard, and
/// what the app was told last. It takes them in long calls, since a loop that only looks at the clock is past an app's steps on a
/// fast machine. `makes` is what the app has there of what it is told.
fn typed_quickly(words: &str, makes: &str) -> (String, String) {
    let mut w = window(&format!(
        "function init() {{ return {{ heard: [], told: '' }}; }} function view(s) {{ \
         var long = new Array(200001).join('x'), t = Date.now(); while (Date.now() - t < 60) JSON.stringify(long); return ui.col([ui.input({{ id: 'told', label: 'Told', value: {makes}, live: true }})]); }}"
    ));
    let name = of(&w, "field", "told");
    w.click(&name);
    for letter in words.chars() {
        w.typed(letter.encode_utf8(&mut [0; 4]));
        let end = Instant::now() + Duration::from_millis(40);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(3));
            w.hands.dispatch(Input::Tick);
            w.hands.lay_out();
        }
    }
    let all = heard(&mut w);
    (w.hands.shell.field(&w.hands.app).expect("the field").to_string(), all.last().expect("told").clone())
}

#[test]
fn a_live_field_keeps_what_is_typed_quickly_and_its_app_hears_the_last_of_it() {
    let whole = ("reed pond".to_string(), "told change \"reed pond\"".to_string());
    assert_eq!(typed_quickly("reed pond", "s.told"), whole);
    HEARD.with(|h| h.set(0));
    // What the app makes of it is the field's, once it has heard it all.
    assert_eq!(typed_quickly("reed", "s.told.toUpperCase()").0, "REED");
    HEARD.with(|h| h.set(0));
    // One whose app has nothing to say of it is left as it is written.
    assert_eq!(typed_quickly("reed", "''").0, "reed");
}

#[test]
fn addresses_pressed_in_an_app_go_on_in_the_tab_in_view_and_back_goes_back() {
    let mut w = window(
        "function init() { return { heard: [] }; } function view(s) { return ui.col([1, 2, 3].map(function (i) { \
         return ui.button({ label: 'Page ' + i, open: 'world://boards/b' + i }); })); }",
    );
    let tabs = |w: &mut Window| on(w, |x, _| x.tabs().tabs.iter().map(|t| t.address.clone()).collect::<Vec<_>>());
    on(&mut w, |x, _| x.browse("world://home"));
    let before = tabs(&mut w).len();
    for i in 0..3 {
        on(&mut w, |x, _| x.desk.open(&AppRef::Made("form".into())));
        let all = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
        let name =
            all.filter(|n| n.starts_with("world:made:form:") && n.ends_with(":press:")).nth(i).expect("a button");
        w.click(&name);
    }
    let now = tabs(&mut w);
    assert_eq!((now.len(), now.contains(&"world://boards/b3".to_string())), (before, true), "{now:?}");
    let back = on(&mut w, |x, _| x.tabs().current().map(|t| t.back.clone())).expect("a tab");
    assert_eq!(back.last().map(String::as_str), Some("world://boards/b2"), "{back:?}");
}

/// An app that logs a game and takes its time over it.
const TARRIES: &str = "function init() { return { n: 0 }; } \
    function view(s) { return ui.col([ui.stat({ value: String(s.n), label: 'Logged' }), ui.button({ id: 'log', label: 'Log it' })]); } \
    function on(s, e) { var end = Date.now() + 700; while (Date.now() < end) {} s.n = s.n + 1; return s; }";

/// What was pressed in a window is answered and kept though the window is closed first, and it holds nothing up.
#[test]
fn a_press_is_kept_though_its_window_is_closed_before_the_answer() {
    let mut w = over(Form::Desk, (1366, 768), 1.0);
    made(&mut w, "form", TARRIES);
    click(&mut w, "press", "log");
    on(&mut w, |x, app| x.send_app(app, "form", ("log", "press", Element::literal("true")), YOU));
    on(&mut w, |x, _| x.desk.close(&key("form")));
    w.settled();
    assert!(on(&mut w, |x, _| x.apps.live("form").is_none()), "nothing of it is in sight");
    let kept = |w: &mut Window| on(w, |x, _| x.app_state_for_ai("form")).expect("words").replace(' ', "");
    let end = Instant::now() + Duration::from_mins(1);
    while !kept(&mut w).contains("\"n\":2") {
        assert!(Instant::now() < end, "both presses are kept: {}", kept(&mut w));
        std::thread::sleep(Duration::from_millis(5));
        w.hands.dispatch(Input::Tick);
    }
    // Opened again while it is at one, it goes on with it.
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("form".into())));
    until(&mut w, "its screen", |x| x.apps.live("form").is_some_and(|h| h.tree.is_some()));
    click(&mut w, "press", "log");
    on(&mut w, |x, _| x.desk.close(&key("form")));
    w.settled();
    on(&mut w, |x, _| x.desk.open(&AppRef::Made("form".into())));
    w.settled();
    until(&mut w, "the answer", |x| x.apps.live("form").is_some_and(neue_pages::world::AppHost::idle));
    assert!(w.says("3"), "{:?}", w.said());
}

/// The window sleeps until the call has been at it for a while, and that tick alone draws the word.
#[test]
fn a_tick_alone_says_that_an_app_is_working() {
    let says_so = || {
        let mut w = over(Form::Desk, (1366, 768), 1.0);
        made(&mut w, "form", TARRIES);
        click(&mut w, "press", "log");
        // Said while it is at it: once it has answered, the answer draws the window too.
        let at_it = |w: &Window| {
            let worlds = w.hands.app.held::<Worlds>().expect("the world");
            worlds.apps.live("form").is_some_and(|h| h.answered == 0)
        };
        while at_it(&w) {
            if w.says("Working") {
                return true;
            }
            std::thread::sleep(Duration::from_millis(5));
            w.hands.dispatch(Input::Tick);
        }
        false
    };
    // A busy machine may not come to a tick in that time: it is given more goes.
    assert!((0..10).any(|_| says_so()), "it is never said");
}

/// The screen is another by the time a press on it is heard: it is no press on what stands there now.
#[test]
fn a_press_on_a_widget_that_has_gone_does_nothing_to_the_one_in_its_place() {
    let mut w = window(
        "function init() { return { heard: [], turn: false }; } function view(s) { \
         return ui.col([ui.button({ id: s.turn ? 'other' : 'one', label: 'Press' })]); }",
    );
    let one = of(&w, "press", "one");
    let r = w.hands.page.press_at(&one).expect("the button");
    let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    w.point(at);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    // Its app answers something else while the button is down, and nothing is laid out yet.
    w.hands.app.with(|x: &mut Worlds, app| x.send_app(app, "form", ("turn", "press", Element::literal("true")), YOU));
    let end = Instant::now() + Duration::from_mins(1);
    while !w.hands.app.with(|x: &mut Worlds, app| {
        x.hear(app);
        x.apps.live("form").is_some_and(|h| h.answered == 1 && h.idle())
    }) {
        assert!(Instant::now() < end, "it never answered");
        std::thread::sleep(Duration::from_millis(3));
    }
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    w.settled();
    let _ = of(&w, "press", "other");
    let all = heard(&mut w);
    assert_eq!(all.len(), 1, "only the turn: {all:?}");
    w.hands.clock += 1_000;
    click(&mut w, "press", "other");
    assert_eq!(heard(&mut w).len(), 1, "and it is pressed as it stands");
}
