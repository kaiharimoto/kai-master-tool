//! The Browser as a window works it: tabs, back and forward, the address, home and its filter, every kind of page, a tab's page
//! shown small, every tab as a picture; and what it never does, which is to reach anything outside the world.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::world::apps::app_manifest::AppManifest;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::desk::desk_model::DeskOp;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::world::{AI, Board, EventKind, RunRecord, WorldEvent, YOU};
use neue_kit::press::Press;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::world::pages::table_of;
use neue_pages::shell::{App, PageId};
use neue_pages::world::Worlds;

const ADDRESS: &str = "world:field:address";
const FILTER: &str = "world:field:pages";
const FIND: &str = "world:field:tabs";

fn on<R>(w: &mut Window, does: impl FnOnce(&mut Worlds, &mut App) -> R) -> R {
    let done = w.hands.app.with(does);
    w.hands.dispatch(Input::Tick);
    w.settled();
    done
}

fn ended(w: &mut Window) {
    let end = Instant::now() + Duration::from_mins(1);
    while on(w, |x, _| x.running().is_some()) {
        assert!(Instant::now() < end, "it never ended");
        std::thread::sleep(Duration::from_millis(2));
    }
}

fn boards(n: usize) -> Vec<Board> {
    let one = |i: usize| {
        let mut b = Board::new(&format!("b{i}"));
        (b.kind, b.title) = ("stat".into(), format!("Lantern count {i}"));
        b.payload = format!("{{\"value\":\"{i}0 %\",\"label\":\"lanterns\"}}");
        (b.updated, b.note) = (1_000 + i as i64, format!("Note {i}"));
        b
    };
    (1..=n).map(one).collect()
}

/// A world of three boards and a few files, and the Browser as large as the desktop, on nothing.
fn over(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.update_settings(|s| (s.world.typing, s.world.follow) = (0, false));
    w.go(PageId::World);
    on(&mut w, |x, app| {
        x.create(app, "Ponds", None, YOU);
        let files = [
            ("notes.md", "# Reeds\n\nA line of them.\n"),
            ("sums.js", "print('forty')\n"),
            ("bad.js", "nowhere.at(all)\n"),
            ("depths.csv", "Pond,Depth\nMill,\"1,5\"\nKiln,2\n"),
            ("deep.json", "{\"a\":[1,2]}"),
        ];
        for (path, text) in files {
            x.write(app, path, text, YOU).expect("written");
        }
        x.open.as_mut().expect("a world").boards = boards(3);
        x.desk.open(&BuiltInApp::Browser.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Browser.id().into(), at });
    });
    w
}

fn desk() -> Window {
    over(Form::Desk, (1366, 768), 1.0)
}

fn browse(w: &mut Window, to: &str) {
    on(w, |x, _| x.browse(to));
}

/// The tabs' addresses in their order, the one in view after a star.
fn tabs(w: &mut Window) -> Vec<String> {
    on(w, |x, _| {
        let all = x.tabs();
        let of = |t: &neue_core::world::desk::browser_tabs::Tab| {
            let star = if all.selected.as_ref() == Some(&t.id) { "*" } else { "" };
            format!("{star}{}", t.address.trim_start_matches("world://"))
        };
        all.tabs.iter().map(of).collect()
    })
}

/// What is pressed of a tab's, by its place: `tab`, `shut` or `picture`.
fn of_tab(w: &mut Window, what: &str, i: usize) -> String {
    on(w, |x, _| format!("world:browser:{what}:{}", x.tabs().tabs[i].id))
}

fn front(w: &mut Window) -> Option<String> {
    on(w, |x, _| x.desk.desk.front.clone())
}

fn press<'w>(w: &'w Window, name: &str) -> &'w Press {
    w.hands.page.presses().into_iter().find(|(p, _)| p.name == name).unwrap_or_else(|| panic!("no {name}")).0
}

fn address(w: &mut Window, words: &str) {
    w.click(ADDRESS);
    w.key("end");
    for _ in 0..60 {
        w.key("backspace");
    }
    w.typed(words);
    w.key("enter");
    w.settled();
}

#[test]
fn nothing_outside_the_world_opens_from_its_address() {
    let mut w = desk();
    for outside in
        ["https://example.com/", "HTTP://10.0.0.1/keys", "//example.com", "file:///etc/hosts", "javascript:1"]
    {
        address(&mut w, outside);
        assert!(w.says("No such page"), "{outside}: {:?}", w.said());
    }
    // A way out of the world's own folder is no path, however it is written.
    for out in ["files/../../secrets/key", "files/%2e%2e/%2e%2e/a", "files//etc/hosts", "world://files/..%2f..%2fa"] {
        address(&mut w, out);
        assert!(w.says("No such page") && w.mentions("not a path inside the world"), "{out}: {:?}", w.said());
    }
    assert!(w.asked().is_empty(), "and nothing was asked of the system");
    address(&mut w, "https://example.com/");
    assert!(w.mentions("only world:// addresses open here") && w.says("https://example.com/"));
    w.click("world:browser:go:world://home");
    assert!(w.says("Ponds") && w.says("Home"));
}

#[test]
fn an_address_opens_where_one_stands_and_an_app_s_opens_its_window() {
    let mut w = desk();
    address(&mut w, "boards/b1");
    assert_eq!(tabs(&mut w), ["*boards/b1"]);
    address(&mut w, " boards/b2 ");
    assert_eq!(tabs(&mut w), ["*boards/b2"], "in the tab in view");
    // The line has the address as it is written, and is written on still.
    assert!(w.says("world://boards/b2"), "{:?}", w.said());
    address(&mut w, "");
    assert_eq!(tabs(&mut w), ["*home"]);
    address(&mut w, "apps/dice");
    assert_eq!((tabs(&mut w), front(&mut w)), (vec!["*home".into()], Some("app:dice".into())));
    // The one that shows it already comes forward.
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Browser.app()));
    on(&mut w, |x, _| x.new_tab("world://boards/b3", true));
    address(&mut w, "home");
    assert_eq!(tabs(&mut w), ["*home", "boards/b3"]);
    // Ctrl L puts the keys on it.
    w.key("escape");
    w.hands.dispatch(Input::Key("l", true, false, false));
    w.settled();
    w.key("end");
    w.typed("?q=two");
    w.key("enter");
    w.settled();
    assert_eq!(tabs(&mut w)[0], "*home?q=two");
}

#[test]
fn back_and_forward_are_off_with_nowhere_to_go() {
    let mut w = desk();
    let (back, forward) = ("world:browser:back", "world:browser:forward");
    browse(&mut w, "boards/b1");
    assert_eq!(w.why_not(back).as_deref(), Some("Nowhere to go back to"));
    assert_eq!(w.why_not(forward).as_deref(), Some("Nowhere to go forward to"));
    browse(&mut w, "boards/b2");
    w.click(back);
    assert_eq!(tabs(&mut w), ["*boards/b1"]);
    assert!(w.says("10 %") && w.why_not(back).is_some());
    w.click(forward);
    assert!(w.says("20 %") && w.why_not(forward).is_some());
}

#[test]
fn tabs_are_opened_shown_and_closed_from_the_strip() {
    let mut w = desk();
    assert!(!w.has("world:browser:keep"), "there is no tab to keep");
    w.click("world:browser:new");
    // Each beside the one in view.
    for id in ["b3", "b2", "b1"] {
        on(&mut w, |x, _| x.new_tab(&format!("world://boards/{id}"), false));
    }
    assert_eq!(tabs(&mut w), ["*home", "boards/b1", "boards/b2", "boards/b3"]);
    let (second, third) = (of_tab(&mut w, "tab", 1), of_tab(&mut w, "tab", 2));
    assert_eq!(press(&w, &second).tip.as_deref().map(|t| t.starts_with("Lantern count 1 \u{b7} pinned ")), Some(true));
    // Only the one in view, and the one under the pointer, has its ×.
    let shut = of_tab(&mut w, "shut", 1);
    assert!(!w.has(&shut));
    w.point(w.at(&second));
    w.settled();
    assert!(w.has(&shut));
    w.click(&second);
    assert!(w.says("10 %") && tabs(&mut w)[1] == "*boards/b1");
    w.click(&shut);
    assert_eq!(tabs(&mut w).len(), 3);
    let at = w.at(&third);
    w.click_at(at, neue_pages::desk::Button::Middle);
    w.settled();
    assert_eq!(tabs(&mut w).iter().filter(|t| t.contains("b2")).count(), 0);

    // Kept, it says so.
    w.click("world:browser:keep");
    assert!(on(&mut w, |x, _| x.tabs().current().expect("one").kept));
    assert_eq!(press(&w, "world:browser:keep").tip.as_deref(), Some("Kept: never put away"));
}

#[test]
fn more_tabs_than_fit_are_counted_and_the_one_in_view_is_in_the_strip() {
    let mut w = desk();
    on(&mut w, |x, _| x.open.as_mut().expect("a world").boards = boards(12));
    for i in 1..=12 {
        on(&mut w, |x, _| x.new_tab(&format!("world://boards/b{i}"), true));
    }
    let shown = |w: &Window| {
        let names = w.hands.page.presses().into_iter().map(|(p, _)| p.name.clone());
        names.filter(|n| n.starts_with("world:browser:tab:")).collect::<Vec<_>>()
    };
    let fits = shown(&w).len();
    let first = of_tab(&mut w, "tab", 0);
    on(&mut w, |x, _| x.show_tab(first.rsplit(':').next().expect("an id")));
    assert!(fits < 12 && w.mentions(&format!("+{}", 12 - fits)), "{fits}: {:?}", w.said());
    let last = of_tab(&mut w, "tab", 11);
    assert!(!w.has(&last));
    on(&mut w, |x, _| x.show_tab(&x.tabs().tabs[11].id.clone()));
    assert!(w.has(&last) && shown(&w).len() == fits);
    // Whole tabs, each inside the strip.
    let right = w.hands.page.press_at(&last).expect("the last")[2];
    assert!(right <= w.hands.page.press_at("world:browser:new").expect("the new one")[0]);
}

#[test]
fn home_is_every_page_file_and_app_and_is_filtered_while_it_is_in_view() {
    let mut w = desk();
    assert!(w.says("Ponds") && w.says("Shown by Ai") && w.says("Files"), "{:?}", w.said());
    assert!(w.says("Lantern count 2") && w.says("Note 2") && w.says("depths.csv"));
    w.click(FILTER);
    w.typed("count 2");
    w.settled();
    assert!(w.says("Lantern count 2") && !w.says("Lantern count 1") && !w.says("depths.csv"), "{:?}", w.said());
    w.typed(" of none");
    w.settled();
    assert!(w.says("No page matches."));
    // An address may ask for one, which is typed over; another page is not filtered by what was typed.
    browse(&mut w, "home?q=depths");
    assert!(w.says("depths.csv") && !w.says("Lantern count 1"));
    browse(&mut w, "home");
    assert!(w.says("depths.csv") && w.says("Lantern count 1"));
    // A page in it opens here, and with the middle button beside it.
    let row = "world:browser:row:world://boards/b2";
    let at = w.at(row);
    w.click_at(at, neue_pages::desk::Button::Middle);
    w.settled();
    assert_eq!(tabs(&mut w), ["*home", "boards/b2"]);
    w.click("world:browser:row:world://boards/b3");
    assert_eq!(tabs(&mut w), ["*boards/b3", "boards/b2"]);
    on(&mut w, |x, _| x.open = None);
    browse(&mut w, "home");
    assert!(w.says("No world open."), "{:?}", w.said());
}

#[test]
fn a_file_is_read_as_what_it_is_and_again_once_it_is_another() {
    let mut w = desk();
    browse(&mut w, "files/notes.md");
    assert!(w.says("Reeds") && w.says("A line of them.") && w.says("notes.md"), "{:?}", w.said());
    assert!(!w.has("world:browser:run"), "words are not run");
    browse(&mut w, "files/depths.csv");
    assert!(w.says("POND") && w.says("1,5") && w.says("Kiln"), "{:?}", w.said());
    browse(&mut w, "files/deep.json");
    assert!(w.says("    \"a\": ["), "{:?}", w.said());
    browse(&mut w, "files/none.js");
    assert!(w.says("There is no none.js in this world."));
    browse(&mut w, "files/sums.js");
    assert!(w.says("print('forty')") && w.says("1"));
    on(&mut w, |x, app| x.write(app, "sums.js", "print('forty')\nprint('two')\n", YOU).map(drop).expect("written"));
    assert!(w.says("print('two')"), "{:?}", w.said());

    w.click("world:browser:edit");
    assert_eq!(front(&mut w).as_deref(), Some("editor"));
    assert_eq!(on(&mut w, |x, _| x.editor_path.clone()).as_deref(), Some("sums.js"));
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Browser.app()));
    w.click("world:browser:run");
    ended(&mut w);
    let ran = on(&mut w, |x, _| x.activity.iter().rev().find_map(|e| e.run.clone()).expect("a run"));
    assert_eq!((ran.ok, neue_core::kotlin::trim(&ran.out)), (true, "forty\ntwo"));
}

#[test]
fn a_long_file_lays_out_only_the_lines_in_sight() {
    let mut w = desk();
    let long: String = (0..20_000).map(|i| format!("line {i} of it")).collect::<Vec<_>>().join("\n");
    on(&mut w, |x, app| x.write(app, "long.txt.log", &long, YOU).map(drop).expect("written"));
    browse(&mut w, "files/long.txt.log");
    assert!(w.says("line 0 of it") && !w.says("line 500 of it"), "{:?}", w.said().len());
    assert!(w.says("    1"), "its number is as wide as the last one's");
    let (_, most) = w.hands.page.scroll("scroll:world:page").expect("its lines");
    assert!(most > 20_000 * 15, "{most}");
    w.hands.app.scrolls.insert("scroll:world:page".into(), most as f32);
    w.hands.lay_out();
    w.settled();
    assert!(w.says("line 19999 of it") && !w.says("line 0 of it"));
    // Another page begins at its top.
    browse(&mut w, "files/sums.js");
    browse(&mut w, "files/long.txt.log");
    assert!(w.says("line 0 of it"));
}

#[test]
fn a_run_says_what_it_printed_what_went_wrong_and_what_it_pinned() {
    let mut w = desk();
    on(&mut w, |x, app| {
        let code = "print('forty'); ygo.show.stat({value: '4', label: 'lanterns'}, {title: 'Four', id: 'four'});\n";
        x.write(app, "pins.js", code, YOU).map(drop).expect("written");
        x.run(app, Some("pins.js"), None, None, 30, YOU).expect("it begins");
    });
    ended(&mut w);
    let t = on(&mut w, |x, _| x.activity.iter().rev().find(|e| e.run.is_some()).expect("a run").t);
    let to = neue_core::world::desk::world_address::WorldAddress::Run(t).format();
    browse(&mut w, &to);
    assert!(w.says("pins.js") && w.says("Output") && w.mentions("forty"), "{:?}", w.said());
    assert!(w.mentions("you") && w.mentions("ok") && w.says("Pages it pinned") && !w.says("Error"));
    w.click("world:browser:row:world://boards/four");
    // The page says which run pinned it, and leads back there.
    assert!(w.says("Four") && w.says("lanterns") && w.mentions("ran "), "{:?}", w.said());
    w.click(&format!("world:browser:go:{to}"));
    assert!(w.says("Pages it pinned"));

    on(&mut w, |x, app| x.run(app, Some("bad.js"), None, None, 30, YOU).expect("it begins"));
    ended(&mut w);
    let t = on(&mut w, |x, _| x.activity.iter().rev().find(|e| e.run.is_some()).expect("a run").t);
    browse(&mut w, &neue_core::world::desk::world_address::WorldAddress::Run(t).format());
    assert!(w.says("Error") && w.mentions("nowhere") && w.mentions("failed") && !w.says("Output"), "{:?}", w.said());
    browse(&mut w, "runs/zz");
    assert!(w.mentions("no run at that time"));
}

#[test]
fn an_instrument_s_page_leads_to_its_form() {
    let mut w = desk();
    browse(&mut w, "instruments/ratios");
    assert!(w.says("What is a card's or a group's copies worth?") && w.says("From code") && w.says("keep_size"));
    w.click("world:browser:study:ratios");
    assert_eq!(front(&mut w).as_deref(), Some("instruments"));
    assert!(w.says("Ratios\u{2026}"), "{:?}", w.said());
    browse(&mut w, "instruments/none");
    on(&mut w, |x, _| x.desk.open(&BuiltInApp::Browser.app()));
    assert!(w.mentions("there is no such instrument"));
}

#[test]
fn a_page_taken_down_is_asked_about_first_and_then_says_so() {
    let mut w = desk();
    browse(&mut w, "boards/b2");
    w.click("world:browser:more");
    let menu = w.menu();
    assert!(menu.contains(&"[Open the source file]".into()) && menu.contains(&"[Show the run]".into()), "{menu:?}");
    w.click("menu:world:down");
    w.settled();
    assert_eq!(
        w.menu(),
        ["Take down \u{201c}Lantern count 2\u{201d} | The page is removed. A tab that shows it says so", "Keep it"]
    );
    assert!(w.says("20 %"));
    w.click("menu:world:down");
    w.settled();
    assert!(w.mentions("this page was taken down, or never pinned"), "{:?}", w.said());
    assert_eq!(on(&mut w, |x, _| x.open.as_ref().expect("a world").boards.len()), 2);
    // The pages whose names are nearest are a press away.
    browse(&mut w, "boards/lantern-none");
    assert!(w.says("Did you mean this?") && w.says("Lantern count 1") && w.says("Lantern count 3"));
    w.click("world:browser:more");
    assert!(w.menu().iter().any(|row| row.starts_with("[Take the page down")), "{:?}", w.menu());
    w.click("menu:world:copy");
    let asked = w.asked();
    assert!(format!("{asked:?}").contains("world://boards/lantern-none"), "{asked:?}");
}

#[test]
fn a_pointer_that_rests_on_a_tab_shows_its_page_until_it_leaves() {
    let mut w = desk();
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| x.new_tab("world://boards/b2", false));
    let (other, own) = (of_tab(&mut w, "tab", 1), of_tab(&mut w, "tab", 0));
    let peek = other.replace(":tab:", ":peek:");
    // The clock's own: the test's hands move it.
    let begun = Instant::now();
    w.point(w.at(&other));
    w.settled();
    assert!(!w.has(&peek), "not at once");
    while !w.has(&peek) {
        assert!(begun.elapsed() < Duration::from_mins(1), "it never came");
        std::thread::sleep(Duration::from_millis(10));
        w.hands.wait(10);
    }
    assert!(begun.elapsed() >= Duration::from_millis(440), "{:?}", begun.elapsed());
    assert!(w.says("20 %") && w.says("10 %"), "both pages: {:?}", w.said());
    // Nothing in the picture is pressed: it is one press, and the page's own names are the page's.
    w.point(w.at(&own));
    w.settled();
    assert!(!w.has(&peek));
    // Moved over the tab the while, it comes all the same, however late the clock is looked at.
    w.point(w.at(&other));
    std::thread::sleep(Duration::from_millis(460));
    let (x, y) = w.at(&other);
    w.point((x + 1.0, y));
    w.hands.wait(20);
    w.settled();
    assert!(w.has(&peek));
    w.point(w.at(&own));
    w.settled();
    // With the right button, or held by a finger, it is shown at once; tapped, that tab is the one in view.
    w.right_click(&other);
    w.settled();
    assert!(w.has(&peek));
    w.tap(&peek);
    w.settled();
    assert_eq!(tabs(&mut w), ["boards/b1", "*boards/b2"]);
    assert!(!w.has(&peek));
}

#[test]
fn every_tab_as_a_picture_is_found_shown_closed_and_carried() {
    let mut w = desk();
    for i in [1, 3, 2] {
        on(&mut w, |x, _| x.new_tab(&format!("world://boards/b{i}"), i == 1));
    }
    w.click("world:browser:all");
    assert!(w.says("3 tabs") && w.says("10 %") && w.says("30 %"), "{:?}", w.said());
    w.click(FIND);
    w.typed("COUNT 3");
    w.settled();
    let first = of_tab(&mut w, "picture", 0);
    let last = of_tab(&mut w, "picture", 2);
    assert!(!w.has(&first) && w.has(&last));
    w.typed(" none");
    w.settled();
    assert!(w.says("No tab has \u{201c}COUNT 3 none\u{201d} in its title, card or address."));
    for _ in 0..20 {
        w.key("backspace");
    }
    w.settled();
    // Carried onto the last, it takes its place; let go near where it was, it stays.
    let last = of_tab(&mut w, "picture", 2);
    let (from, to) = (w.at(&first), w.at(&last));
    drag(&mut w, from, (from.0 + 40.0, from.1 + 10.0), false);
    assert_eq!(tabs(&mut w), ["*boards/b1", "boards/b2", "boards/b3"]);
    drag(&mut w, from, to, true);
    assert_eq!(tabs(&mut w), ["boards/b2", "boards/b3", "*boards/b1"]);
    let shut = of_tab(&mut w, "shut", 0);
    w.click(&shut);
    assert_eq!(tabs(&mut w), ["boards/b3", "*boards/b1"]);
    let third = of_tab(&mut w, "picture", 0);
    w.click(&third);
    w.settled();
    assert_eq!(tabs(&mut w), ["*boards/b3", "boards/b1"]);
    assert!(!w.has(&third) && w.says("30 %"), "the page is back");
}

/// The mouse goes down, over and up; `sees` that what is carried is under it on the way.
fn drag(w: &mut Window, from: (f32, f32), to: (f32, f32), sees: bool) {
    let button = neue_pages::desk::Button::Primary;
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, button, false));
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        w.point((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    if sees {
        assert!(w.says("10 %"), "{:?}", w.said());
    }
    w.hands.dispatch(Input::Released(to.0, to.1, button));
    w.settled();
}

#[test]
fn on_a_phone_the_tabs_are_a_count_and_a_list() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| x.new_tab("world://boards/b2", false));
    assert!(!w.has("world:browser:new") && !w.has("world:browser:keep") && w.says("Tabs") && w.says("2"));
    for name in ["world:browser:back", "world:browser:tabs", "world:browser:more", ADDRESS] {
        let [left, _, right, _] = w.hands.page.press_at(name).expect("pressed");
        assert!(left >= 0.0 && right <= 1080.0, "{name}: {left} to {right}");
    }
    w.tap("world:browser:tabs");
    assert!(w.says("Lantern count 1") && w.says("Lantern count 2") && w.says("New tab") && !w.says("10 %"));
    let second = of_tab(&mut w, "tab", 1);
    w.tap(&second);
    w.settled();
    assert!(w.says("20 %") && !w.says("New tab"), "{:?}", w.said());
    w.tap("world:browser:tabs");
    let shut = of_tab(&mut w, "shut", 0);
    w.tap(&shut);
    w.settled();
    assert!(tabs(&mut w) == ["*boards/b2"] && w.says("New tab"), "the list stays");
    w.tap("world:browser:new");
    w.settled();
    assert!(w.says("Files") && tabs(&mut w) == ["boards/b2", "*home"]);
    w.tap("world:browser:more");
    assert_eq!(w.menu()[0], "Keep this tab | Never put away");
}

#[test]
fn values_are_read_as_a_table_however_they_are_quoted() {
    let read = |text: &str, sep| table_of(text, sep);
    assert_eq!(
        read("a,b\n\"1,2\",\"say \"\"so\"\"\"\n\n3", ','),
        r#"{"columns":["a","b"],"rows":[["1,2","say \"so\""],["3",""]]}"#
    );
    assert_eq!(read("a\tb\n1,2\t3\t4", '\t'), r#"{"columns":["a","b"],"rows":[["1,2","3"]]}"#);
    assert_eq!(read("", ','), r#"{"columns":[],"rows":[]}"#);
    let long = format!("n\n{}", "1\n".repeat(900));
    assert_eq!(read(&long, ',').matches("[\"1\"]").count(), 300);
}

#[test]
fn every_part_says_what_it_does_and_is_called() {
    let mut w = desk();
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| {
        x.new_tab("world://boards/b2", false);
        let boards = &mut x.open.as_mut().expect("a world").boards;
        (boards[0].source, boards[1].source) = (Some("sums.js".into()), Some("apps/dice/main.js".into()));
    });
    let ids: Vec<String> = on(&mut w, |x, _| x.tabs().tabs.iter().map(|t| t.id.clone()).collect());
    let told = |w: &Window| {
        let all = w.does("world:browser:").join("\n");
        // What a person's own clock and keys would say.
        let keys = [DeskAction::WorldTabNew, DeskAction::WorldTabBack, DeskAction::WorldTabForward];
        let keys = keys.map(|action| neue_pages::shell::keys(action).expect("keys"));
        let all = keys.iter().zip(["KEYS N", "KEYS B", "KEYS F"]).fold(all, |all, (k, is)| all.replace(k.as_str(), is));
        let when = w.hands.app.clock(1_001);
        let all = all.replace(&format!("pinned {when}"), "pinned");
        let all = ids.iter().zip(["ONE", "TWO"]).fold(all, |all, (id, is)| all.replace(id.as_str(), is));
        all.split('\n').map(str::to_string).collect::<Vec<_>>()
    };
    assert_eq!(
        told(&w),
        [
            "tab:ONE | called Lantern count 1 | tip Lantern count 1 · from sums.js · pinned",
            "shut:ONE | called Close tab",
            "tab:TWO | Show | called Lantern count 2 | tip Lantern count 2 · from apps/dice/main.js · pinned",
            "new | called New tab | tip A new tab · KEYS N",
            "all | All tabs | tip Every tab, as pictures",
            "back | called Back | tip Back · KEYS B | why Nowhere to go back to",
            "forward | called Forward | tip Forward · KEYS F | why Nowhere to go forward to",
            "reload | tip Show it again",
            "keep | called Keep | tip Keep this tab: it is never put away at the end of Ai's turn",
            "more",
            "go:world://files/sums.js"
        ]
    );
    browse(&mut w, "boards/b2");
    assert_eq!(
        told(&w),
        [
            "tab:ONE | Show | called Lantern count 1 | tip Lantern count 1 · from sums.js · pinned",
            "tab:TWO | called Lantern count 2 | tip Lantern count 2 · from apps/dice/main.js · pinned",
            "shut:TWO | called Close tab",
            "new | called New tab | tip A new tab · KEYS N",
            "all | All tabs | tip Every tab, as pictures",
            "back | called Back | tip Back · KEYS B | why Nowhere to go back to",
            "forward | called Forward | tip Forward · KEYS F | why Nowhere to go forward to",
            "reload | tip Show it again",
            "keep | called Keep | tip Keep this tab: it is never put away at the end of Ai's turn",
            "more",
            "app:dice"
        ]
    );
    w.click("world:browser:more");
    assert_eq!(
        w.menu(),
        [
            "Copy address",
            "Open the source file",
            "[Show the run]",
            "Open in a new tab",
            "Home | Every page of this world",
            "Take the page down"
        ]
    );
    w.hands.app.menu = None;
    w.settled();
    w.click("world:browser:all");
    assert_eq!(
        told(&w),
        [
            "tab:ONE | Show | called Lantern count 1 | tip Lantern count 1 · from sums.js · pinned",
            "tab:TWO | called Lantern count 2 | tip Lantern count 2 · from apps/dice/main.js · pinned",
            "shut:TWO | called Close tab",
            "new | called New tab | tip A new tab · KEYS N",
            "all | All tabs | tip Every tab, as pictures",
            "back | called Back | tip Back · KEYS B | why Nowhere to go back to",
            "forward | called Forward | tip Forward · KEYS F | why Nowhere to go forward to",
            "reload | tip Show it again",
            "keep | called Keep | tip Keep this tab: it is never put away at the end of Ai's turn",
            "more",
            "done | called Back to the page",
            "picture:ONE | Show, or drag to move",
            "shut:ONE | called Close tab",
            "picture:TWO | Show, or drag to move",
            "shut:TWO | called Close tab"
        ]
    );
}

#[test]
fn with_every_program_open_the_page_at_rest_asks_for_its_clock_alone() {
    const DIE: &str = "function init() { return {}; } function view(s) { return ui.text('a die'); }";
    let mut w = desk();
    browse(&mut w, "boards/b1");
    let m = neue_core::world::apps::app_manifest::AppManifest::new("dice");
    on(&mut w, |x, app| x.make_app(app, &m, DIE)).expect("taken");
    let end = Instant::now() + Duration::from_mins(1);
    while !on(&mut w, |x, _| x.apps.made.is_some()) {
        assert!(Instant::now() < end, "it was never made");
        std::thread::sleep(Duration::from_millis(5));
    }
    on(&mut w, |x, app| {
        for of in BuiltInApp::ENTRIES {
            x.desk.open(&of.app());
        }
        x.desk.open(&neue_core::world::desk::app_ref::AppRef::Made("dice".into()));
        x.app_host(app, "dice");
    });
    let up = |x: &Worlds| x.apps.live("dice").is_some_and(|h| h.tree.is_some() && h.idle()) && x.library.ready;
    while !on(&mut w, |x, _| up(x)) {
        assert!(Instant::now() < end, "they never came up");
        std::thread::sleep(Duration::from_millis(5));
    }
    // What was said of them goes by itself, and the desktop is written down.
    on(&mut w, |x, _| {
        x.desk.notices = x.desk.notices.dismiss();
        x.desk.flush();
    });
    w.hands.app.notes = neue_pages::shell::Notes::default();
    w.hands.app.builder.toast = None;
    w.hands.wait(5_000);
    // The window's clock was moved on by hand and the wall's was not: told of it, the page does not look for a minute that turns
    // meanwhile before it has.
    w.hands.dispatch(Input::Tick);
    let mut frames = 0;
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_millis(1_500) {
        let next = w.hands.shell.wakes(&w.hands.app, w.hands.clock);
        let soon = next.is_some_and(|at| at <= w.hands.clock);
        frames += i32::from(soon);
        if soon {
            w.hands.dispatch(Input::Tick);
        }
        std::thread::sleep(Duration::from_millis(16));
        w.hands.clock += 16;
    }
    assert!(frames <= 1, "{frames} frames in a second and a half of rest");
    assert_eq!(on(&mut w, |x, _| x.desk.desk.windows.len()), BuiltInApp::ENTRIES.len() + 1);
}

/// A run put in what the world remembers, at `t`.
fn ran(w: &mut Window, t: i64, change: impl FnOnce(&mut WorldEvent, &mut RunRecord)) {
    let mut run = RunRecord { ms: 12, path: Some("sums.js".into()), ..neue_core::kotlinx::constant("{}") };
    let mut e = WorldEvent { t, kind: EventKind::Run, by: YOU.into(), ..neue_core::kotlinx::constant("{}") };
    change(&mut e, &mut run);
    e.run = Some(run);
    on(w, |x, _| x.activity.push(e));
}

#[test]
fn a_run_says_who_ran_it_what_was_cut_and_which_of_its_pages_are_gone() {
    let mut w = desk();
    ran(&mut w, 100, |e, r| {
        e.by = AI.into();
        (r.out, r.cut, r.ok) = ("many lines".into(), true, true);
        r.boards = vec!["b1".into(), "gone".into()];
    });
    ran(&mut w, 200, |e, r| (e.text, r.lang, r.path) = ("ratios".into(), "instrument".into(), Some("ratios".into())));
    browse(&mut w, &WorldAddress::Run(100).format());
    assert!(w.mentions("\u{b7} Ai \u{b7} 12 ms \u{b7} ok"), "{:?}", w.said());
    assert!(w.mentions("The output ran past what is kept") && w.says("gone (taken down)") && w.says("Lantern count 1"));
    assert!(w.has("world:browser:go:world://files/sums.js"), "its file is a press away");
    // One that printed nothing and pinned nothing says neither, and an instrument is no file.
    browse(&mut w, &WorldAddress::Run(200).format());
    assert!(!w.says("Output") && !w.says("Pages it pinned") && !w.mentions("ran past") && !w.says("Error"));
    assert!(!w.has("world:browser:go:world://files/ratios"));
    // A page it pinned, written down in the same millisecond and before it, gives neither the page nor its tab its words.
    on(&mut w, |x, _| {
        let text = "Pinned \u{201c}Lantern count 1\u{201d}".to_string();
        let pinned = WorldEvent { t: 250, kind: EventKind::Show, text, ..neue_core::kotlinx::constant("{}") };
        x.activity.push(pinned);
    });
    ran(&mut w, 250, |_, _| {});
    browse(&mut w, &WorldAddress::Run(250).format());
    assert!(w.mentions("sums.js") && !w.mentions("Pinned"), "{:?}", w.said());
    // What was not a run at that time is none.
    on(&mut w, |x, _| {
        x.activity.push(WorldEvent { t: 300, kind: EventKind::Note, ..neue_core::kotlinx::constant("{}") });
    });
    browse(&mut w, &WorldAddress::Run(300).format());
    assert!(w.mentions("no run at that time"));
}

#[test]
fn a_page_says_where_it_came_from_as_far_as_that_is_known() {
    let mut w = desk();
    ran(&mut w, 100, |_, r| r.boards = vec!["b1".into(), "b2".into()]);
    on(&mut w, |x, _| {
        let boards = &mut x.open.as_mut().expect("a world").boards;
        boards[0].source = Some("sums.js".into());
        (boards[2].updated, boards[2].title) = (0, " ".into());
    });
    let ran = format!("ran {}", w.hands.app.clock(100));
    browse(&mut w, "boards/b1");
    assert!(w.says("from") && w.says("sums.js") && w.says("\u{b7}") && w.says(&ran) && w.says("\u{b7} 12 ms"));
    browse(&mut w, "boards/b2");
    assert!(!w.says("from") && w.says(&ran) && !w.says("\u{b7}"), "{:?}", w.said());
    // Neither its source nor its hour, and no title: its id is its name.
    browse(&mut w, "boards/b3");
    assert!(w.says("b3") && !w.mentions("pinned") && !w.says("from"));
    let tab = of_tab(&mut w, "tab", 0);
    assert_eq!(press(&w, &tab).tip.as_deref(), Some("b3 \u{b7} a page of this world"));
    w.click("world:browser:more");
    w.click("menu:world:down");
    assert!(w.menu()[0].starts_with("Take down \u{201c}b3\u{201d}"), "{:?}", w.menu());
    w.hands.app.menu = None;
    // With no world open there is nothing any of them could be of.
    on(&mut w, |x, _| x.open = None);
    assert!(w.mentions("no world is open"));
    browse(&mut w, "files/sums.js");
    assert!(w.mentions("no world is open"));
}

#[test]
fn home_has_the_apps_and_finds_them_by_what_they_are_for() {
    let mut w = over(Form::Desk, (1366, 1400), 1.0);
    assert!(!w.says("Apps") || !w.has("world:browser:app:dice"));
    let root = w.hands.app.folder.clone().expect("a folder");
    let world = on(&mut w, |x, _| format!("world/{}", x.open.as_ref().expect("a world").id));
    let store = neue_script::store::AppStore::new(&root, &world);
    let app = |slug: &str, name: &str, about: &str| AppManifest {
        name: name.into(),
        description: about.into(),
        ..AppManifest::new(slug)
    };
    let code = "function init() { return {}; } function view(s) { return ui.text('up'); }";
    store.make(&app("dice", "Dice", "Rolls a pair"), code, 1).expect("made");
    store.make(&app("tides", "Tide table", ""), code, 1).expect("made");
    w.click("world:browser:reload");
    w.settled();
    let boards = boards(3);
    on(&mut w, |x, _| x.open.as_mut().expect("a world").boards = boards);
    assert!(w.has("world:browser:app:dice") && w.says("Rolls a pair") && w.says("by Ai") && w.says("Tide table"));
    w.click(FILTER);
    w.typed(" ROLLS ");
    w.settled();
    assert!(w.has("world:browser:app:dice") && !w.has("world:browser:app:tides"), "{:?}", w.said());
    for _ in 0..8 {
        w.key("backspace");
    }
    w.typed("tide");
    w.settled();
    assert!(!w.has("world:browser:app:dice") && w.has("world:browser:app:tides"));
    w.click("world:browser:app:tides");
    assert_eq!(front(&mut w).as_deref(), Some("app:tides"));
}

#[test]
fn a_tab_that_changed_unseen_is_marked_and_a_kept_one_said() {
    let mut w = desk();
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| x.new_tab("world://boards/b2", false));
    let dots = |w: &Window| w.said().iter().filter(|s| *s == "\u{2022}").count();
    assert_eq!(dots(&w), 0);
    on(&mut w, |x, _| {
        let tabs = &mut x.desk.desk.tabs.tabs;
        (tabs[1].mark, tabs[1].kept) = (true, true);
    });
    assert_eq!(dots(&w), 1);
    w.click("world:browser:all");
    assert_eq!(dots(&w), 2, "in the strip and on its picture");
    assert!(w.says("Kept"));
    w.click("world:browser:done");
    assert!(!w.says("Kept") && w.says("10 %"), "the page is back");

    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625);
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| {
        x.new_tab("world://boards/b2", false);
        x.desk.desk.tabs.tabs[1].mark = true;
    });
    w.tap("world:browser:tabs");
    assert_eq!(dots(&w), 1);
    w.is_set(&[("tm", "Lantern count 1"), ("t", "Lantern count 2")]);
    assert!(w.says("1") && w.says("2"));
}

#[test]
fn the_address_follows_the_page_while_it_is_written_and_the_editor_is_saved_before_a_file_opens() {
    let mut w = desk();
    browse(&mut w, "files/sums.js");
    w.click(ADDRESS);
    on(&mut w, |x, _| x.new_tab("world://boards/b2", true));
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("world://boards/b2"));
    browse(&mut w, "files/sums.js");
    on(&mut w, |x, _| {
        x.show_file(Some("notes.md".into()));
        x.person_edited("mine".into());
    });
    w.click("world:browser:edit");
    assert_eq!(on(&mut w, |x, _| x.peek("notes.md")).as_deref(), Some("mine"));
}

#[test]
fn a_window_over_the_browser_keeps_its_tabs_from_the_pointer() {
    let mut w = desk();
    browse(&mut w, "boards/b1");
    on(&mut w, |x, _| x.new_tab("world://boards/b2", false));
    let (other, at) = (of_tab(&mut w, "tab", 1), 0);
    let point = w.at(&other);
    on(&mut w, |x, _| {
        x.desk.open(&BuiltInApp::Files.app());
        let at = x.now();
        x.desk.apply(&DeskOp::ToggleMaximise { app: BuiltInApp::Files.id().into(), at });
    });
    w.point(point);
    std::thread::sleep(Duration::from_millis(470));
    w.hands.wait(20);
    w.settled();
    assert_eq!((at, on(&mut w, |x, _| x.browser.peek.clone())), (0, None));
}

#[test]
fn values_and_words_of_every_ending_are_read_as_they_are() {
    let mut w = desk();
    on(&mut w, |x, app| {
        for (path, text) in [
            ("a.TSV", "Pond\tDeep\nMill\t3\n"),
            ("b.txt", "# Plain"),
            ("c.markdown", "# Marked"),
            ("d.log", "# As it is"),
        ] {
            x.write(app, path, text, YOU).expect("written");
        }
    });
    browse(&mut w, "files/a.TSV");
    assert!(w.says("POND") && w.says("Mill") && w.says("3"), "{:?}", w.said());
    browse(&mut w, "files/b.txt");
    assert!(w.says("Plain"));
    browse(&mut w, "files/c.markdown");
    assert!(w.says("Marked"));
    browse(&mut w, "files/d.log");
    assert!(w.says("# As it is"));
}

#[test]
fn a_document_is_set_with_its_quotes_its_numbers_and_its_code() {
    let mut w = desk();
    let text = "# One\n\n> Said once\n\n3. third\n4. fourth\n\n- dashed\n\n---\n\n```\nlet a = 1\n```\n";
    on(&mut w, |x, app| x.write(app, "all.md", text, YOU).map(drop).expect("written"));
    browse(&mut w, "files/all.md");
    for said in ["One", "Said once", "03", "third", "04", "fourth", "\u{2013}", "dashed", "let a = 1"] {
        assert!(w.says(said), "{said}: {:?}", w.said());
    }
}

/// A card the words name stands before its name as a small picture, in the line and as tall as a capital and a half, and opens as the name
/// does (B1495). It is said and come to once. A table's words are words, and so is a name nobody knows.
#[test]
fn a_card_named_in_a_document_has_its_picture_before_its_name() {
    let mut w = desk();
    let card = w.hands.app.builder.cards.cards()[0].clone();
    let name = &card.name;
    let text = format!(
        "Play [[{name}]] first.\n\nNot [[Nobody at all]].\n\n| Card | Copies |\n|---|---|\n| [[{name}]] | 3 |\n"
    );
    on(&mut w, |x, app| x.write(app, "all.md", &text, YOU).map(drop).expect("written"));
    browse(&mut w, "files/all.md");
    w.settled();
    let named = format!("ai:card:{}", card.id.0);
    let read: Vec<_> = w.hands.page.readings();
    let line =
        read.iter().find(|r| r.value == format!("Play {name} first.")).expect("the line, and no sign in it").exact;
    let pictures: Vec<_> =
        read.iter().filter(|r| r.property.name() == "ContentDescription" && r.value == *name).collect();
    let [picture] = pictures[..] else { panic!("one picture: {pictures:?}") };
    let [left, top, right, foot] = picture.exact;
    assert_eq!((right - left, foot - top), (13.0, 19.0));
    assert!(left > line[0] && top >= line[1] && foot <= line[3], "in its line: {picture:?} {line:?}");
    let places: Vec<[f32; 4]> =
        w.hands.page.presses().into_iter().filter(|(p, _)| p.name == named).map(|(_, at)| at).collect();
    assert_eq!(places.len(), 3, "a name, its picture, and the table's name: {places:?}");
    assert!(places[0][0] >= right && places[0][0] < right + 6.0, "the name is right after it: {places:?}");
    assert_eq!(w.hands.page.said().all().iter().filter(|s| s.name == *name).count(), 2, "said once in each place");
    // Pressed, the picture opens the card.
    w.click_at((f32::midpoint(left, right), f32::midpoint(top, foot)), Button::Primary);
    w.settled();
    assert_eq!(w.hands.app.desk.viewing, Some(card.id));
}

#[test]
fn the_browser_s_lines_are_worked_as_every_field_is() {
    let mut w = over(Form::Desk, (1366, 768), 1.0);
    w.works_as_a_field(ADDRESS);
    w.key("escape");
    w.works_as_a_field(FILTER);
}
