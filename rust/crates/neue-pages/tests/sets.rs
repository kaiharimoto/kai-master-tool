//! A deck's sets of groups, chosen, made, renamed and deleted as a person does it, and kept so an older app reads them.

use neue_pages_common as common;

use common::window::Window;
use neue_core::deck::deck_groups_codec;
use neue_core::json::Element;
use neue_pages::builder::{Arrangement, Form};
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::shell::PageId;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

fn over((form, size, density): (Form, (i32, i32), f32)) -> Window {
    let mut w = Window::bare(form, size, density);
    w.settled();
    w
}

/// The sets' names, the one in use in brackets, and how many groups the deck stands in.
fn sets(w: &Window) -> (Vec<String>, usize) {
    let groups = &w.hands.app.builder.groups;
    let current = &groups.sets.current().id;
    let named = |set: &neue_core::deck::group_sets::GroupSet| {
        if set.id == *current { format!("[{}]", set.name) } else { set.name.clone() }
    };
    (groups.sets.sets.iter().map(named).collect(), groups.groups.groups.len())
}

fn said(w: &Window) -> Option<&str> {
    w.hands.app.builder.said()
}

fn palette(w: &mut Window, words: &str) {
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.typed(words);
    w.key("enter");
    w.settled();
}

#[test]
fn a_new_set_is_empty_and_in_use_and_the_first_keeps_its_groups() {
    let mut w = over(DESK);
    assert!(!w.hands.app.builder.groups_on, "the scene opens plain");
    w.click("action:sets");
    let rows = [
        "Sets of groups",
        "Set 1 | In use",
        "New set | No groups",
        "Copy \u{201c}Set 1\u{201d} | To change",
        "Rename \u{201c}Set 1\u{201d}\u{2026}",
        "[Delete \u{201c}Set 1\u{201d}]",
    ];
    assert_eq!(w.menu(), rows);
    assert_eq!(w.why_not("menu:sets:delete").as_deref(), Some("A deck keeps one set"));
    w.click("menu:sets:new");
    assert_eq!(sets(&w), (vec!["Set 1".into(), "[Set 2]".into()], 0));
    assert!(w.hands.app.builder.groups_on, "a set chosen is a set to look at");
    assert_eq!(said(&w), Some("Set 2: no groups yet."));
    w.click("action:sets");
    assert_eq!(w.menu()[1..3], ["Set 1 | 5 groups", "Set 2 | In use"]);
    w.click("menu:sets:use-s1");
    assert_eq!((sets(&w), said(&w)), ((vec!["[Set 1]".into(), "Set 2".into()], 5), Some("Set 1.")));
}

#[test]
fn each_change_is_one_step_of_undo_and_a_choice_of_the_one_in_use_is_none() {
    let mut w = over(DESK);
    let already = w.hands.app.builder.history.undo.len();
    let steps = |w: &Window| w.hands.app.builder.history.undo.len() - already;
    w.click("action:sets");
    w.click("menu:sets:copy");
    assert_eq!((sets(&w).1, said(&w)), (5, Some("Set 1 copy: a copy to change.")));
    assert_eq!(steps(&w), 1);
    w.click("deck:groups");
    assert!(!w.hands.app.builder.groups_on);
    w.click("action:sets");
    w.click("menu:sets:use-s2");
    assert!(w.hands.app.builder.groups_on, "it brings its groups out");
    assert_eq!(steps(&w), 1, "and changes nothing");
    w.click("action:sets");
    w.click("menu:sets:delete");
    assert_eq!((sets(&w).0, said(&w)), (vec!["[Set 1]".to_string()], Some("Deleted Set 1 copy.")));
    w.hands.app.builder.take_back();
    assert_eq!(sets(&w), (vec!["Set 1".into(), "[Set 1 copy]".into()], 5), "the note's Undo brings it back");
    w.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(sets(&w).0, ["[Set 1]"]);
    assert!(!w.hands.app.builder.groups_on, "and how the deck was looked at then");
    w.hands.dispatch(Input::Key("z", true, true, false));
    assert_eq!(sets(&w).0, ["Set 1", "[Set 1 copy]"]);
}

#[test]
fn a_set_is_renamed_by_enter_or_its_button_and_never_to_nothing() {
    let mut w = over(DESK);
    let steps = w.hands.app.builder.history.undo.len();
    w.click("action:sets");
    w.click("menu:sets:rename");
    assert!(w.says("Rename the set") && w.says("A name for this way of grouping the deck"));
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("Set 1"), "its field has the keys, and what it is called");
    w.hands.chooses("a set's name");
    (0..7).for_each(|_| w.key("backspace"));
    assert_eq!(w.why_not("set:done").as_deref(), Some("Give it a name"));
    w.typed("  ");
    w.key("enter");
    assert!(w.has("set:done"), "a blank name closes nothing");
    w.typed("Roles ");
    w.key("enter");
    assert!(!w.has("set:done"));
    assert_eq!(sets(&w).0, ["[Roles]"]);
    assert_eq!(w.hands.app.builder.history.undo.len(), steps + 1);
    assert!(w.says("Roles"), "the button says it");
    palette(&mut w, "rename this set");
    w.typed(" too");
    w.click("set:cancel");
    assert_eq!(sets(&w).0, ["[Roles]"]);
    palette(&mut w, "rename this set");
    w.typed(" too");
    w.click("set:done");
    assert_eq!(sets(&w).0, ["[Roles too]"]);
}

#[test]
fn the_palette_uses_makes_and_copies_a_set() {
    let mut w = over(DESK);
    palette(&mut w, "new set of groups");
    palette(&mut w, "copy this set");
    assert_eq!(sets(&w), (vec!["Set 1".into(), "Set 2".into(), "[Set 2 copy]".into()], 0));
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.typed("breakdown");
    let rows = w.said();
    let uses = |name: &str| rows.contains(&format!("Use the set of groups \u{201c}{name}\u{201d}"));
    assert!(uses("Set 1") && uses("Set 2") && !uses("Set 2 copy"), "each but the one in use: {rows:?}");
    w.key("escape");
    palette(&mut w, "groups \u{201c}Set 1\u{201d}");
    assert_eq!(sets(&w), (vec!["[Set 1]".into(), "Set 2".into(), "Set 2 copy".into()], 5));
}

#[test]
fn a_phone_has_them_under_more() {
    let mut w = over(PHONE);
    w.tap("action:more");
    let row = w.menu().into_iter().find(|row| row.starts_with("Sets of groups"));
    assert_eq!(row.as_deref(), Some("Sets of groups\u{2026} | Set 1"));
    // More holds more rows than a phone is high.
    let (wide, high) = w.hands.size;
    for _ in 0..40 {
        if w.at("menu:more:sets").1 > 0.0 {
            break;
        }
        w.point((wide as f32 / 2.0, high as f32 * 0.7));
        let wheel = Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
        w.hands.dispatch(Input::Wheel(wheel));
        w.settled();
    }
    w.tap("menu:more:sets");
    assert_eq!(w.menu()[1], "Set 1 | In use");
    w.tap("menu:sets:new");
    assert_eq!(sets(&w).0, ["Set 1", "[Set 2]"]);
}

#[test]
fn a_deck_saved_with_sets_is_read_whole_again_and_an_older_app_reads_the_one_in_use() {
    let mut w = over(DESK);
    w.click("action:sets");
    w.click("menu:sets:new");
    w.click("action:sets");
    w.click("menu:sets:use-s1");
    let live = w.hands.app.builder.groups.groups.clone();
    library::save_builder(&mut w.hands.app).expect("saved");
    let id = w.hands.app.builder.deck_id.clone().expect("an id");
    let kept = w.deck(&id).extended.expect("a payload");
    // What a build without sets reads: the deck's own groups, where they always were.
    let mut old = kept.clone();
    old.put("groupSets", Element::literal("null"));
    assert_eq!(deck_groups_codec::read(Some(&old)).groups, live);
    let read = deck_groups_codec::read(Some(&kept));
    assert_eq!((read.groups, read.sets.sets.len(), read.sets.current().name.as_str()), (live, 2, "Set 1"));
    w.hands.app.builder.new_deck();
    w.hands.app.go(PageId::Builder, None);
    library::open_kept(&mut w.hands.app, &id);
    w.settled();
    assert_eq!(sets(&w), (vec!["[Set 1]".into(), "Set 2".into()], 5));
}

#[test]
fn the_deck_s_row_puts_the_groups_the_foil_and_each_deck_away_and_back() {
    let mut w = over(DESK);
    let foil = w.hands.app.builder.prefs.foil;
    for (name, on) in [("deck:foil", !foil), ("deck:extra", false), ("deck:side", false)] {
        w.click(name);
        let prefs = &w.hands.app.builder.prefs;
        let now = match name {
            "deck:foil" => prefs.foil,
            "deck:extra" => prefs.extra_visible,
            _ => prefs.side_visible,
        };
        assert_eq!(now, on, "{name}");
    }
    assert!(!w.hands.app.settings().extra_visible && !w.hands.app.settings().side_visible, "and kept");
    for (key, how) in
        [("as-is", Arrangement::AsIs), ("separate", Arrangement::Separate), ("fitted", Arrangement::Fitted)]
    {
        w.click("deck:groups");
        assert_eq!(w.hands.app.builder.groups_on, key == "as-is", "on, then off again each time");
        w.click(&format!("deck:arrange:{key}"));
        assert_eq!((w.hands.app.builder.prefs.arrangement, w.hands.app.builder.groups_on), (how, true));
    }
}

#[test]
fn a_narrow_deck_s_row_has_the_three_ways_in_a_menu() {
    let mut w = over((Form::Desk, (1280, 800), 1.0));
    assert!(w.has("deck:arrange") && !w.has("deck:arrange:fitted"), "the deck between two panes is under 720 wide");
    w.click("deck:arrange");
    assert_eq!(
        (w.menu(), w.chosen()),
        (vec!["As is".into(), "Fitted".into(), "Separate".into()], vec!["Fitted".into()])
    );
    w.click("menu:arrange:separate");
    assert_eq!(w.hands.app.builder.prefs.arrangement, Arrangement::Separate);
    assert!(w.hands.app.builder.groups_on);
}

#[test]
fn naming_a_set_leaves_the_groups_put_away_as_they_were() {
    let mut w = over(DESK);
    w.hands.app.builder.groups_on = false;
    w.settled();
    palette(&mut w, "rename this set");
    w.typed(" too");
    w.click("set:done");
    assert_eq!(sets(&w).0, ["[Set 1 too]"]);
    assert!(!w.hands.app.builder.groups_on);
}
