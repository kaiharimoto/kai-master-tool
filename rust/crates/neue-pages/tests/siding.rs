//! The Siding page pressed as a window presses it, over the made-up field: every action, menu row, key and gesture it has
//! does what Kotlin's does (`SidingPage.kt`, `SidingEditor.kt`, `SidingBoard.kt`, `OpponentDialog.kt`, `SideCoveragePanel.kt`,
//! `SideChoice.kt`).

use neue_pages_common as common;

use common::window::Window;
use neue_core::cards::banlist_store::BanlistDoc;
use neue_core::cards::banlists::LimitationList;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::hand_goal::{Ask as Asks, HandGoal};
use neue_core::kotlinx;
use neue_core::model::card::{BanStatus, Card, CardId, Format};
use neue_core::search::card_index::CardIndex;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan, Turn};
use neue_core::siding::siding_guide::GuideContent;
use neue_core::stored::generated::{PrepDoc, TestGame};
use neue_pages::banlists::Banlists;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::faces::Faces;
use neue_pages::menus::Ask;
use neue_pages::shell::{App, PageId};
use neue_pages::siding_guide;
use neue_pages::webs::Webs;
use neue_store::decks;

/// The page on the first deck of the field, against the web's deck at `against`.
fn siding(against: usize) -> Window {
    over(Form::Desk, (1920, 1080), 1.0, against)
}

fn over(form: Form, size: (i32, i32), density: f32, against: usize) -> Window {
    let mut window = Window::over(form, size, density, PageId::Format);
    let ids = window.ids();
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[against])));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    window
}

/// The first deck's plans as the library keeps them.
fn kept(window: &Window) -> DeckSiding {
    deck_siding::read(window.deck(&window.ids()[0]).extended.as_ref())
}

fn matchup(window: &Window, against: usize) -> Matchup {
    let ids = window.ids();
    kept(window).against(Some(&ids[against]), None).cloned().unwrap_or_default()
}

fn plan(window: &Window, against: usize, turn: Turn) -> SidePlan {
    matchup(window, against).plan(turn).clone()
}

fn choose(window: &mut Window, menu: &str, key: &str) {
    window.click(&format!("menu:{menu}:{key}"));
    window.settled();
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:?}", window.said());
}

fn silent(window: &Window, words: &str) {
    assert!(!window.mentions(words), "{words:?} is in {:?}", window.said());
}

fn card(window: &Window, section: &str, at: usize) -> CardId {
    let deck = window.deck(&window.ids()[0]).entry.deck;
    let cards = if section == "main" { deck.main } else { deck.side };
    cards[at]
}

/// What is wrong with the board in a window `wide` by `tall` dp: a Side Deck card cut, or a switch short, off the window or
/// over the cards.
fn board_faults(form: Form, (wide, tall): (i32, i32), letters: f32) -> Vec<String> {
    let least = if form.touch() { 27.5 } else { 19.5 };
    let mut window = over(form, (wide * 2, tall * 2), 2.0, 1);
    window.hands.app.font_scale = letters;
    window.settled();
    let at = |name: &str| window.hands.page.press_at(name).unwrap_or_default().map(|v| v / 2.0);
    let first = at("siding:card:main:0");
    let mut out = Vec::new();
    for i in 0..15 {
        let card = at(&format!("siding:card:side:{i}"));
        if (card[2] - card[0] - (first[2] - first[0])).abs() > 1.0 || card[2] > wide as f32 {
            out.push(format!(
                "{wide} x {tall}: card {i} of the Side Deck at {card:?}, one of the Main Deck at {first:?}"
            ));
        }
    }
    for name in ["groups", "arranged:0", "arranged:1", "arranged:2", "extra"] {
        let switch = at(&format!("siding:{name}"));
        if switch[3] - switch[1] < least || switch[2] > wide as f32 || switch[3] > first[1] + 0.5 {
            out.push(format!("{wide} x {tall}: {name} at {switch:?}, the first card at {first:?}"));
        }
    }
    out
}

#[test]
fn a_tablet_s_board_shows_the_whole_side_deck_and_its_switches_clear_of_the_cards_at_every_width() {
    let sizes = (760..=1_320).step_by(20).flat_map(|wide| [(wide, 800), (wide, 1_280)]);
    let out: Vec<String> = sizes.flat_map(|size| board_faults(Form::Tablet, size, 1.0)).collect();
    assert!(out.is_empty(), "{} wrong:\n{}", out.len(), out.join("\n"));
}

#[test]
fn a_desktop_s_board_shows_them_too_down_to_the_least_window() {
    let sizes = (1_024..=1_600).step_by(24).flat_map(|wide| [(wide, 680), (wide, 900)]);
    let each = |size| [1.0, 1.3].into_iter().flat_map(move |letters| board_faults(Form::Desk, size, letters));
    let out: Vec<String> = sizes.flat_map(each).collect();
    assert!(out.is_empty(), "{} wrong:\n{}", out.len(), out.join("\n"));
}

#[test]
fn the_coverage_is_reached_and_offers_each_plan_on_a_phone_either_way_up() {
    for (size, tall) in [((1080, 1920), true), ((1920, 1080), false)] {
        let mut window = over(Form::Phone { tall }, size, 3.0, 1);
        window.hands.app.with(|webs: &mut Webs, _| webs.editor.selected = Some("coverage".to_string()));
        window.settled();
        let mut left = vec!["siding:choose", "siding:plan:0", "siding:plan:1"];
        for step in 0..200 {
            window.hands.app.scrolls.insert("scroll:siding:body".to_string(), step as f32 * 60.0);
            window.hands.lay_out();
            let whole = |at: [f32; 4]| at[3] - at[1] > 100.0 && at[2] - at[0] > 150.0 && at[2] <= size.0 as f32;
            left.retain(|name| !window.hands.page.press_at(name).is_some_and(whole));
        }
        assert!(left.is_empty(), "{size:?}: {left:?} never stands whole");
    }
}

#[test]
fn a_deck_never_saved_is_asked_to_be_saved_and_then_sided() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Siding);
    let was = window.kept().len();
    window.click("siding:save");
    window.settled();
    assert_eq!(window.kept().len(), was + 1);
    assert!(!window.has("siding:save"));
    // On its own, in no web, against whoever is made here.
    assert!(window.has("siding:new"));
    says(&window, "No matchups yet.");
}

#[test]
fn a_card_is_sided_out_and_in_for_the_turn_chosen_and_kept_in_the_deck() {
    let mut window = siding(3);
    assert_eq!(kept(&window).matchups.len(), 3, "none against it yet");
    window.click("siding:card:main:0");
    window.click("siding:card:side:0");
    let (out, into) = (card(&window, "main", 0), card(&window, "side", 0));
    let first = plan(&window, 3, Turn::First);
    assert_eq!((first.out.as_slice(), first.into.as_slice()), ([out].as_slice(), [into].as_slice()));
    assert_eq!(matchup(&window, 3).name, window.names()[3], "under its name, and linked to it");
    assert!(plan(&window, 3, Turn::Second).is_empty());
    says(&window, "1 out \u{b7} 1 in \u{b7} even");
    window.click("siding:turn:1");
    window.click("siding:card:main:1");
    assert_eq!(plan(&window, 3, Turn::Second).out, [card(&window, "main", 1)]);
    assert_eq!(plan(&window, 3, Turn::First), first);
    says(&window, "1 more out");
    // The deck itself is as it was.
    let deck = window.deck(&window.ids()[0]).entry.deck;
    assert_eq!((deck.main.len(), deck.side.len()), (40, 15));
}

/// The page scrolled until `card` is in sight whole: out of it a press is a box with nothing in it.
fn shows(window: &mut Window, card: &str) {
    for step in 0..200 {
        if window.hands.page.press_at(card).is_some_and(|r| r[3] - r[1] > 90.0) {
            return;
        }
        window.hands.app.scrolls.insert("scroll:siding:body".to_string(), step as f32 * 20.0);
        window.settled();
    }
    panic!("{card} is never in sight");
}

/// At any number: a sixth card out opened a second row, and the next tap took back one already out.
#[test]
fn the_deck_stays_where_it_is_however_many_cards_are_sided() {
    for (form, size, density) in [(Form::Desk, (1920, 1200), 1.0), (Form::Phone { tall: true }, (1080, 2400), 3.0)] {
        let mut window = over(form, size, density, 3);
        let main: Vec<String> = (0..12).map(|i| format!("siding:card:main:{i}")).collect();
        // On a phone the deck is under the fold.
        shows(&mut window, &main[11]);
        let side = "siding:card:side:0".to_string();
        let shown = |window: &Window, name: &String| window.hands.page.press_at(name).map(|r| r.map(f32::to_bits));
        let places = |window: &Window| main.iter().chain([&side]).map(|name| shown(window, name)).collect::<Vec<_>>();
        let stood = places(&window);
        for (at, card) in main.iter().enumerate() {
            if form.touch() {
                window.tap(card);
            } else {
                window.click(card);
            }
            assert_eq!(places(&window), stood, "{form:?}, after {} out", at + 1);
        }
        // Past five they lie over one another, and the last of them ends within its own half.
        let out = plan(&window, 3, Turn::First).out;
        assert_eq!(out.len(), 12);
        shows(&mut window, &side);
        if form.touch() {
            window.tap(&side);
        } else {
            window.click(&side);
        }
        let copies = |ids: &[CardId], at: usize| ids[..at].iter().filter(|id| **id == ids[at]).count();
        let shown = |name: String| window.hands.page.whole(&name).unwrap_or_else(|| panic!("{name}"));
        let into = shown(format!("siding:in:0:{}:0", card(&window, "side", 0).0));
        for at in 0..out.len() {
            let r = shown(format!("siding:out:0:{}:{}", out[at].0, copies(&out, at)));
            assert!(r[2] < into[0] && r[1].to_bits() == into[1].to_bits(), "{form:?}, {at}: {r:?} {into:?}");
        }
    }
}

#[test]
fn the_copy_under_the_pointer_is_ringed_and_no_other() {
    let mut window = siding(3);
    let dark = |window: &Window, at: usize| {
        let r = window.hands.page.press_at(&format!("siding:card:main:{at}")).expect("a card").map(|v| v as i32);
        // A line just inside its edge, down its left side.
        window.dark([r[0], r[1] + 8, r[0] + 2, r[3] - 8])
    };
    let (first, second) = (dark(&window, 0), dark(&window, 1));
    window.point(window.at("siding:card:main:0"));
    assert!(dark(&window, 0) > first, "{first}");
    assert_eq!(dark(&window, 1), second);
    window.hands.dispatch(Input::Left);
    assert_eq!(dark(&window, 0), first);
}

#[test]
fn a_copy_pressed_again_a_right_click_and_its_place_in_the_plan_take_it_back() {
    let mut window = siding(3);
    window.click("siding:card:main:0");
    window.click("siding:card:main:0");
    assert!(plan(&window, 3, Turn::First).is_empty());
    window.click("siding:card:main:0");
    window.right_click("siding:card:main:0");
    assert!(plan(&window, 3, Turn::First).is_empty());
    // A right-click on a card the plan does not move does nothing.
    window.right_click("siding:card:main:0");
    assert!(plan(&window, 3, Turn::First).is_empty());
    window.click("siding:card:main:0");
    window.click("siding:card:side:0");
    let (out, into) = (card(&window, "main", 0).0, card(&window, "side", 0).0);
    window.click(&format!("siding:out:0:{out}:0"));
    window.click(&format!("siding:in:0:{into}:0"));
    assert!(plan(&window, 3, Turn::First).is_empty());
    says(&window, "Nothing yet");
}

#[test]
fn the_copy_marked_is_the_one_pressed() {
    let mut window = siding(3);
    let deck = window.deck(&window.ids()[0]).entry.deck;
    // A card the Main Deck holds twice or more, its last copy pressed.
    let at = (0..40).rev().find(|at| deck.main.iter().filter(|c| **c == deck.main[*at]).count() > 1).expect("a pair");
    let card = deck.main[at];
    let copies = deck.main.iter().filter(|c| **c == card).count();
    window.click(&format!("siding:card:main:{at}"));
    let picked = plan(&window, 3, Turn::First);
    assert_eq!((picked.out.len(), picked.out_copies.len()), (1, 1));
    assert_eq!(picked.out_copies[0].1, [i32::try_from(copies - 1).expect("few")]);
    // Every copy may go and not one more.
    for (at, _) in deck.main.iter().enumerate().filter(|(i, c)| **c == card && *i != at) {
        window.click(&format!("siding:card:main:{at}"));
    }
    assert_eq!(plan(&window, 3, Turn::First).out, vec![card; copies]);
}

#[test]
fn the_matchup_s_note_and_a_turn_s_reason_are_written_where_they_stand() {
    let mut window = siding(1);
    let was = matchup(&window, 1);
    assert!(!was.note.is_empty() && !was.first.note.is_empty());
    window.click("siding:note");
    window.typed(" Go second.");
    assert_eq!(matchup(&window, 1).note, format!("{} Go second.", was.note));
    window.click("siding:why:1");
    window.typed("Slow");
    window.key("enter");
    window.typed("hands");
    assert_eq!(plan(&window, 1, Turn::Second).note, "Slow\nhands");
    assert_eq!(plan(&window, 1, Turn::First).note, was.first.note);
    window.key("escape");
    assert_eq!(window.hands.shell.page(), PageId::Siding, "Escape lets go of the field first");
    window.typed("x");
    assert_eq!(plan(&window, 1, Turn::Second).note, "Slow\nhands");
}

#[test]
fn the_marks_beside_the_matchups_say_what_is_written() {
    let mut window = siding(1);
    let marks = |window: &Window| -> Vec<String> {
        let marks = ["\u{2022}", "\u{b7}", "\u{2013}"];
        let own = |words: &String| words.split(' ').count() == 2 && words.split(' ').all(|w| marks.contains(&w));
        window.said().into_iter().filter(own).collect()
    };
    let before = marks(&window);
    assert_eq!(before.len(), 5, "four decks and one made by name: {before:?}");
    assert_eq!(before[2], "\u{2013} \u{2013}");
    let to = format!("siding:to:{}", window.ids()[3]);
    window.click(&to);
    says(&window, "vs Tin Orchard");
    window.click("siding:card:main:0");
    assert_eq!(marks(&window)[2], "\u{b7} \u{2013}");
    window.click("siding:why:0");
    window.typed("Because.");
    assert_eq!(marks(&window)[2], "\u{2022} \u{2013}");
}

#[test]
fn a_plan_that_moves_what_the_deck_lost_says_so_and_what_is_wrong_with_it() {
    let window = siding(1);
    let plan = plan(&window, 1, Turn::Second);
    let deck = window.deck(&window.ids()[0]).entry.deck;
    assert!(!deck_siding::stale(&deck, &plan).is_empty());
    says(&window, "1 no longer in the deck");
    let mut window = siding(1);
    window.click("siding:view:list");
    says(&window, "\u{b7} no longer in the deck");
    assert_eq!(window.hands.app.settings().siding_view, "list");
    window.click("siding:view:art");
    silent(&window, "\u{b7} no longer in the deck");
}

#[test]
fn a_plan_says_what_it_does_to_the_deck_s_questions() {
    let mut window = siding(3);
    // The first deck on the builder, with a question of its own.
    let first = window.ids()[0].clone();
    let main = window.deck(&first).entry.deck.main;
    neue_pages::library::step_to(&mut window.hands.app, &first);
    let state = &mut window.hands.app.builder;
    let group = state.groups.groups.group_of(main[0]).expect("in a group").to_string();
    let ask = |name: &str| HandGoal {
        id: name.to_string(),
        name: name.to_string(),
        hand_size: 5,
        asks: vec![(group.clone(), Asks::AtLeast1)],
        condition: String::new(),
    };
    state.groups.goals = vec![ask("Opens"), ask(" ")];
    window.go(PageId::Siding);
    let ids = window.ids();
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[3])));
    window.settled();
    silent(&window, "Opens ");
    window.click("siding:card:main:0");
    window.click("siding:card:side:0");
    let effect = |window: &Window| window.said().into_iter().find(|said| said.starts_with("Opens ")).expect("the line");
    let line = effect(&window);
    let (one, two) = line.split_once(" \u{b7} ").expect("two questions");
    assert_eq!(two.strip_prefix("A question "), one.strip_prefix("Opens "));
    let (before, after) = one["Opens ".len()..].split_once(" \u{2192} ").expect("before and after");
    let (before, after): (i32, i32) = (before.parse().expect("a percentage"), after.parse().expect("a percentage"));
    assert!(after < before && before < 100, "{line}");
    // Going second there is a sixth card.
    window.click("siding:turn:1");
    window.click("siding:card:main:0");
    let lines: Vec<String> = window.said().into_iter().filter(|said| said.starts_with("Opens ")).collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_ne!(lines[0], lines[1]);
}

#[test]
fn a_plan_kept_while_its_deck_is_on_the_builder_is_in_the_builder_s_payload_too() {
    let mut window = siding(3);
    let ids = window.ids();
    neue_pages::library::step_to(&mut window.hands.app, &ids[0]);
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[3])));
    window.settled();
    window.click("siding:card:main:0");
    let on_it = deck_siding::read(window.hands.app.builder.extended.as_ref());
    assert_eq!(on_it, kept(&window));
    // So the builder's next save does not write the plan of before over it.
    window.hands.app.builder.dirty = true;
    neue_pages::library::save_builder(&mut window.hands.app).expect("saved");
    assert_eq!(plan(&window, 3, Turn::First).out.len(), 1);
}

/// A plan written while its deck was left for a new one is not taken away by the Undo that brings the deck back (B1331).
#[test]
fn a_plan_written_since_a_new_deck_was_begun_is_kept_when_undo_brings_its_deck_back() {
    let mut window = siding(3);
    let ids = window.ids();
    neue_pages::library::step_to(&mut window.hands.app, &ids[0]);
    window.hands.app.builder.new_deck();
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[3])));
    window.settled();
    window.click("siding:card:main:0");
    assert_eq!(plan(&window, 3, Turn::First).out.len(), 1);
    window.hands.app.builder.undo();
    assert_eq!(window.hands.app.builder.deck_id.as_ref(), Some(&ids[0]));
    neue_pages::library::save_builder(&mut window.hands.app).expect("saved");
    assert_eq!(plan(&window, 3, Turn::First).out.len(), 1);
}

#[test]
fn the_board_s_groups_arrangement_and_extra_deck_are_the_settings() {
    let mut window = siding(1);
    let groups = window.hands.app.settings().siding_groups;
    window.click("siding:groups");
    assert_eq!(window.hands.app.settings().siding_groups, !groups);
    if window.hands.app.settings().siding_groups {
        window.click("siding:groups");
    }
    // An arrangement chosen with the groups off brings them out.
    for (at, name) in ["AS_IS", "FITTED", "SEPARATE"].iter().enumerate().rev() {
        window.click(&format!("siding:arranged:{at}"));
        let settings = window.hands.app.settings();
        assert_eq!((settings.siding_arrangement.as_str(), settings.siding_groups), (*name, true));
    }
    let extra = |window: &Window| window.has("siding:card:extra:0");
    assert!(!extra(&window));
    window.click("siding:extra");
    assert!(extra(&window) && window.hands.app.settings().siding_extra);
    window.click("siding:card:extra:0");
    let deck = window.deck(&window.ids()[0]).entry.deck;
    assert!(plan(&window, 1, Turn::First).out.contains(&deck.extra[0]));
}

#[test]
fn how_they_side_follows_the_turn_and_offers_to_side_as_them() {
    let mut window = siding(1);
    if !window.hands.app.settings().siding_theirs {
        window.click("siding:theirs");
    }
    says(&window, "How Marsh Choir sides against you");
    window.is_set(&[("tm", "You go first"), ("t", "\u{2192}"), ("t", "They go second")]);
    window.click("siding:turn:1");
    assert!(window.says("You go second") && window.says("They go first"));
    window.click(&format!("siding:to:{}", window.ids()[4]));
    window.is_set(&[("tq", "Quiet Harbour has no plan against you for this turn yet.")]);
    window.click("siding:side-as");
    window.settled();
    says(&window, "vs Lantern Parade");
    window.click("siding:turn:1");
    // Escape goes back to the builder's own deck, which was never saved, and begins again.
    window.key("escape");
    let editor = |w: &Webs| (w.editor.selected.clone(), w.editor.turn);
    assert_eq!(window.hands.app.held::<Webs>().map(editor), Some((None, Turn::First)));
    window.settled();
    assert!(window.has("siding:save"));
    let mut window = siding(1);
    window.click("siding:theirs");
    says(&window, "sides against you");
    window.click("siding:theirs");
    silent(&window, "sides against you");
    assert!(!window.hands.app.settings().siding_theirs);
}

#[test]
fn the_deck_sided_is_chosen_from_the_web_and_the_way_back_goes_to_it() {
    let mut window = siding(1);
    window.click("siding:as");
    let rows = window.menu();
    assert_eq!(rows.len(), 5, "{rows:?}");
    assert_eq!(window.chosen(), ["\u{2605} Lantern Parade"]);
    let starts = ["\u{2605} Lantern Parade", "\u{2605} Tin Orchard", "Marsh Choir", "Glass Heron", "Quiet Harbour"];
    assert!(rows.iter().zip(starts).all(|(row, name)| row.starts_with(name)), "the person's first: {rows:?}");
    let glass = window.ids()[2].clone();
    choose(&mut window, "sideas", &glass);
    let deck = window.deck(&glass).entry.name;
    let said = window.said();
    let at = said.iter().position(|words| words == "Siding as").expect("whose plans these are");
    assert_eq!(said[at + 1], deck);
    window.click("siding:back");
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Format);
}

/// In no web its name looked as if it could be pressed, and somebody new went round by Decks for another.
#[test]
fn a_deck_in_no_web_is_chosen_from_the_library() {
    let mut window = siding(1);
    let ids = window.ids();
    let copies = webs(&mut window, |webs, app| [2, 0].map(|at| webs.copy_to_library(app, &ids[at]).expect("copied")));
    webs(&mut window, |webs, app| webs.side(app, &copies[0], None));
    let (one, other) = (window.deck(&copies[0]).entry.name, window.deck(&copies[1]).entry.name);
    window.click("siding:as");
    let rows = window.menu();
    assert!(rows.len() >= 2 && rows.iter().all(|row| !row.contains('\u{2605}')), "{rows:?}");
    assert_eq!(window.chosen(), [one]);
    choose(&mut window, "sideas", &copies[1]);
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    let said = window.said();
    let at = said.iter().position(|words| words == "Siding as").expect("whose plans these are");
    assert_eq!(said[at + 1], other);
    // It has no web to go back to.
    assert!(!window.has("siding:back"));
}

fn webs<R>(window: &mut Window, does: impl FnOnce(&mut Webs, &mut App) -> R) -> R {
    let done = window.hands.app.with(does);
    window.settled();
    done
}

/// The page is against the web's deck at `at`.
fn against(window: &Window, at: usize) {
    let name = window.deck(&window.ids()[at]).entry.name;
    says(window, &format!("vs {name}"));
}

/// The web's deck at `from` put first in it.
fn first(window: &mut Window, from: usize) {
    let id = window.ids()[from].clone();
    webs(window, |webs, app| {
        let web = webs.selected().expect("the web").id.clone();
        webs.move_to(app, &web, &id, 0);
    });
}

#[test]
fn the_way_back_goes_to_the_web_of_the_deck_sided_whichever_was_open() {
    let mut window = siding(1);
    let of = |window: &Window| window.hands.app.held::<Webs>().and_then(Webs::selected).expect("a web").id.clone();
    let its = of(&window);
    webs(&mut window, |webs, app| webs.create(app, "Another"));
    assert_ne!(of(&window), its);
    window.click("siding:back");
    window.settled();
    assert_eq!((window.hands.shell.page(), of(&window)), (PageId::Format, its));
}

#[test]
fn it_stays_against_whoever_it_is_on_though_another_comes_before_them() {
    let mut window = siding(1);
    let ids = window.ids();
    webs(&mut window, |webs, app| webs.side(app, &ids[2], None));
    against(&window, 0);
    first(&mut window, 4);
    let name = window.deck(&ids[0]).entry.name;
    says(&window, &format!("vs {name}"));
    // As it does once a matchup was removed, on the first of those left.
    let mut window = siding(1);
    window.click("siding:to:m:m-river");
    window.click("siding:remove");
    window.settled();
    against(&window, 1);
    let name = window.deck(&window.ids()[1]).entry.name;
    first(&mut window, 4);
    says(&window, &format!("vs {name}"));
}

#[test]
fn a_matchup_brought_back_leaves_the_page_on_the_deck_it_went_to() {
    let mut window = siding(1);
    window.click("siding:to:m:m-river");
    window.click("siding:remove");
    window.settled();
    let ids = window.ids();
    webs(&mut window, |webs, app| webs.side(app, &ids[2], Some(&ids[3])));
    against(&window, 3);
    window.click("shell:note");
    window.settled();
    assert!(kept(&window).by_id(Some("m-river")).is_some());
    against(&window, 3);
}

#[test]
fn escape_lets_go_of_the_deck_asked_for_and_of_whom_it_was_against() {
    let mut window = siding(2);
    window.key("escape");
    window.settled();
    let asked = &window.hands.app.held::<Webs>().expect("webs").asked;
    assert_eq!((&asked.deck, &asked.against), (&None, &None));
}

#[test]
fn the_deck_asked_for_outlives_the_builder_s_own_read_again_and_not_another() {
    let mut window = siding(1);
    let ids = window.ids();
    let load = |window: &mut Window, at: usize| {
        let deck = window.deck(&ids[at]);
        window.hands.app.builder.load(deck);
        window.settled();
        let asked = window.hands.app.held::<Webs>().and_then(|webs| webs.asked.deck.clone());
        ids.iter().position(|id| Some(id) == asked.as_ref())
    };
    load(&mut window, 0);
    webs(&mut window, |webs, app| webs.side(app, &ids[2], Some(&ids[3])));
    assert_eq!(load(&mut window, 0), Some(2), "its own, as a sync brings it");
    assert_eq!(load(&mut window, 1), None);
}

#[test]
fn the_builder_s_way_to_the_web_lets_go_of_the_deck_and_not_of_whom_it_was_against() {
    let mut window = siding(1);
    let ids = window.ids();
    window.hands.app.builder.load(window.deck(&ids[0]));
    webs(&mut window, |webs, app| webs.side(app, &ids[2], Some(&ids[3])));
    window.go(PageId::Builder);
    window.click("action:web");
    choose(&mut window, "web", "format");
    let asked = &window.hands.app.held::<Webs>().expect("webs").asked;
    assert_eq!((&asked.deck, asked.against.as_ref()), (&None, Some(&ids[3])));
}

#[test]
fn an_opponent_is_made_from_a_name_and_three_cards() {
    let mut window = siding(1);
    window.click("siding:new");
    says(&window, "New opponent");
    window.is_set(&[("l", "Its cards, 0 of 3"), ("tmq", "Add the opponent")]);
    silent(&window, "No archetype in that name");
    silent(&window, "No card by that name.");
    silent(&window, "Nothing picked");
    window.click("opponent:name");
    window.typed("zz");
    window.is_set(&[("tq", "No archetype in that name: search the pool below.")]);
    silent(&window, "Nothing picked");
    window.key("backspace");
    window.key("backspace");
    window.key("enter");
    assert_eq!(window.why_not("opponent:done").as_deref(), Some("Name the deck first"));
    window.click("opponent:name");
    window.typed("Made-up Lantern");
    says(&window, "Suggested for \u{201c}Made-up Lantern\u{201d}");
    says(&window, "Its cards, 0 of 3");
    window.click("opponent:find");
    window.typed("Kettle");
    let cards = &window.hands.app.builder.cards;
    let found: Vec<i32> = cards.cards().iter().filter(|c| c.name.contains("Kettle")).map(|c| c.id.0).collect();
    window.click(&format!("opponent:pick:{}", found[0]));
    says(&window, "Its cards, 1 of 3");
    window.click(&format!("opponent:take:{}", found[0]));
    says(&window, "Its cards, 0 of 3");
    window.click(&format!("opponent:pick:{}", found[0]));
    // Three and no more.
    window.click("opponent:find");
    for _ in 0..6 {
        window.key("backspace");
    }
    window.typed("qqqqqq");
    window.is_set(&[("tq", "No card by that name.")]);
    for _ in 0..6 {
        window.key("backspace");
    }
    window.typed("Made-up A");
    let more: Vec<i32> = window
        .hands
        .app
        .builder
        .cards
        .cards()
        .iter()
        .filter(|c| c.name.contains("Made-up A"))
        .map(|c| c.id.0)
        .collect();
    assert!(more.len() >= 3, "{more:?}");
    window.click(&format!("opponent:pick:{}", more[0]));
    window.click(&format!("opponent:pick:{}", more[1]));
    let full = window.why_not(&format!("opponent:pick:{}", more[2]));
    assert_eq!(full.as_deref(), Some("Three cards already: take one out first"));
    window.click("opponent:done");
    window.settled();
    let made = kept(&window).matchups.last().cloned().expect("a matchup");
    assert_eq!((made.name.as_str(), made.deck_id.as_deref()), ("Made-up Lantern", None));
    assert_eq!(made.covers, [found[0], more[0], more[1]].map(CardId));
    says(&window, "vs Made-up Lantern");
    // Sided like any other.
    window.click("siding:card:main:0");
    assert_eq!(kept(&window).by_id(Some(&made.id)).map(|m| m.first.out.len()), Some(1));
}

/// B706: a new opponent's window opened with the keys in no field, and Enter after the name added nobody.
#[test]
fn an_opponents_name_is_typed_at_once_and_enter_adds_them() {
    let mut window = siding(1);
    let had = kept(&window).matchups.len();
    window.click("siding:new");
    window.key("enter");
    assert!(window.hands.app.dialog_open(), "nobody has no name");
    window.typed("Made-up Lantern");
    window.key("enter");
    window.settled();
    assert!(!window.hands.app.dialog_open());
    let made = kept(&window).matchups;
    assert_eq!((made.len(), made.last().expect("one").name.as_str()), (had + 1, "Made-up Lantern"));
    assert!(!made.last().expect("one").covers.is_empty(), "what its name suggests");
}

#[test]
fn an_opponent_with_nothing_picked_takes_what_its_name_suggests_and_cancel_makes_none() {
    let mut window = siding(1);
    window.click("siding:new");
    window.click("opponent:name");
    window.typed("Made-up Lantern");
    window.click("opponent:cancel");
    assert_eq!(kept(&window).matchups.len(), 3);
    window.click("siding:new");
    window.click("opponent:name");
    window.typed("Made-up Lantern");
    window.is_set(&[("tq", "Nothing picked: Add the opponent takes the first three suggestions.")]);
    window.click("opponent:done");
    window.settled();
    let made = kept(&window).matchups.last().cloned().expect("a matchup");
    let lantern = window.hands.app.builder.cards.by_name("Made-up Lantern").expect("the card").id;
    assert_eq!(made.covers.first(), Some(&lantern));
}

#[test]
fn an_opponent_made_here_is_renamed_linked_to_a_deck_and_removed() {
    let mut window = siding(1);
    window.click("siding:to:m:m-river");
    says(&window, "vs River Clock");
    says(&window, "No decklist linked");
    let was = kept(&window).by_id(Some("m-river")).cloned().expect("the matchup");
    window.click("siding:edit");
    says(&window, "Edit opponent");
    window.is_set(&[("tm", "Save")]);
    silent(&window, "Add the opponent");
    window.click("opponent:name");
    window.typed(" 2");
    window.click("opponent:done");
    window.settled();
    let now = kept(&window).by_id(Some("m-river")).cloned().expect("the matchup");
    assert_eq!((now.name.as_str(), &now.first, &now.covers), ("River Clock 2", &was.first, &was.covers));
    window.keep("mine", "A clock of mine", &[0, 1], None);
    window.click("siding:link");
    let key = window.hands.app.menu.as_ref().and_then(|m| m.rows.iter().find(|r| r.entry.label.contains("A clock")));
    let key = key.expect("the library's deck").key.clone();
    choose(&mut window, "link", &key);
    assert_eq!(kept(&window).by_id(Some("m-river")).and_then(|m| m.deck_id.clone()).as_deref(), Some("mine"));
    says(&window, "Decklist: A clock of mine");
    window.click("siding:unlink");
    assert_eq!(kept(&window).by_id(Some("m-river")).and_then(|m| m.deck_id.clone()), None);
    let place = kept(&window).matchups.iter().position(|m| m.id == "m-river").expect("the matchup");
    window.click("siding:remove");
    window.settled();
    assert!(kept(&window).by_id(Some("m-river")).is_none());
    silent(&window, "vs River Clock");
    // And back, off the note that said so, among the plans that came from another device since (B333).
    let me = window.ids()[0].clone();
    let mut came = kept(&window);
    came.matchups.push(Matchup { id: "m-elsewhere".into(), name: "Elsewhere".into(), ..Matchup::default() });
    let kept_so = window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &me, &came));
    kept_so.expect("kept");
    window.settled();
    window.click("shell:note");
    window.settled();
    came.matchups.insert(place, now);
    assert_eq!(kept(&window), came);
}

/// B1096: a deck that still has the old tool's plans, in the library and on the builder.
#[test]
fn the_last_plan_taken_out_stays_out() {
    let mut window = siding(1);
    let me = window.ids()[0].clone();
    let old = r#"{"sidingPatterns":{"Marsh":{"out":["900000001"],"in":["900000002"]}}}"#;
    let old = neue_core::json::parse(old).expect("JSON").as_object().cloned();
    let stored = window.deck(&me);
    let app = &mut window.hands.app;
    let library = app.library.as_ref().expect("a library");
    decks::save(library, &me, &stored.entry.name, &stored.entry.deck, old.as_ref(), "", 5).expect("kept");
    (app.builder.deck_id, app.builder.extended) = (Some(me.clone()), old.clone());
    assert_eq!(deck_siding::read(old.as_ref()).matchups.len(), 1);
    app.with(|webs: &mut Webs, app| webs.save_siding(app, &me, &DeckSiding::default())).expect("kept");
    let held = decks::by_id(app.library.as_ref().expect("a library"), &me).expect("read").expect("the deck").extended;
    for of in [held, app.builder.extended.clone()] {
        assert_eq!(deck_siding::read(of.as_ref()), DeckSiding::default());
        assert_eq!(
            of.expect("a payload").get("sidingPatterns"),
            old.as_ref().and_then(|old| old.get("sidingPatterns"))
        );
    }
}

#[test]
fn coverage_counts_every_side_card_and_goes_to_the_decks_with_no_plan() {
    let mut window = siding(1);
    let me = window.ids()[0].clone();
    let coverage = window.hands.app.with(|webs: &mut Webs, app| webs.coverage(app, webs.deck(&me).expect("kept")));
    assert!(coverage.dead_copies > 0 && !coverage.unplanned.is_empty());
    says(&window, &format!("{} dead", coverage.dead_copies));
    window.click("siding:to:coverage");
    says(&window, "By each opponent's share of the field");
    // Each side card's row: its name, who it comes in against, its counts and each turn's share, from the left.
    let left = |words: &str| {
        let all = window.hands.page.readings();
        let found = all.into_iter().find(|r| r.value.starts_with(words));
        found.unwrap_or_else(|| panic!("no {words} in {:?}", window.said())).exact[0]
    };
    let heads = ["Side card", "Held \u{b7} asked", "Going first", "Going second"].map(left);
    assert!(heads[0] < 800.0 && heads[1] > heads[0] + 400.0, "{heads:?}");
    assert!(heads.is_sorted() && heads[3] < 1900.0, "{heads:?}");
    let asked = coverage.cards.iter().find(|c| !c.against.is_empty()).expect("a card asked for");
    window.is_set(&[("tq", &asked.against.join(" \u{b7} "))]);
    window.click("siding:plan:0");
    says(&window, &format!("vs {}", coverage.unplanned[0].split(',').next().expect("a name")));
}

#[test]
fn a_forbidden_side_card_wears_its_mark_in_the_coverage() {
    let mut window = siding(1);
    let side = window.deck(&window.ids()[0]).entry.deck.side[0];
    window.click("siding:to:coverage");
    let noughts = |window: &Window| window.said().iter().filter(|said| *said == "0").count();
    let before = noughts(&window);
    let cards = window.hands.app.builder.cards.cards().iter().cloned();
    let forbid =
        |card: Card| if card.id == side { Card { tcg_ban_status: BanStatus::Forbidden, ..card } } else { card };
    let cards = CardIndex::build(cards.map(forbid).collect());
    window.hands.app.builder.renew_pool(cards);
    window.hands.lay_out();
    assert_eq!(noughts(&window), before + 1);
}

#[test]
fn a_card_whose_copies_are_all_out_is_not_sided_out_once_more() {
    let mut window = siding(1);
    let ids = window.ids();
    let deck = window.deck(&ids[0]).entry.deck;
    let card =
        *deck.main.iter().find(|id| deck.main.iter().filter(|other| other == id).count() == 1).expect("a single");
    for _ in 0..2 {
        window.go(PageId::Builder);
        webs(&mut window, |webs, app| {
            webs.siding_out = Some((Turn::Second, card));
            webs.side(app, &ids[0], Some(&ids[4]));
        });
        assert_eq!(plan(&window, 4, Turn::Second).out.iter().filter(|id| **id == card).count(), 1);
    }
}

/// An older build wrote a matchup by its name alone; one that is of another deck is that deck's, whatever it is called.
#[test]
fn a_matchup_is_found_by_its_name_only_where_it_is_of_no_deck() {
    let named = |deck: Option<&str>| {
        let of =
            Matchup { id: "m".into(), name: " Reeds ".into(), deck_id: deck.map(String::from), ..Matchup::default() };
        DeckSiding { matchups: vec![of] }.against(Some("reeds"), Some("reeds")).is_some()
    };
    assert_eq!((named(None), named(Some("another"))), (true, false));
}

/// Games against a deck with a card in hand or not, won as `won` says.
fn practice(window: &mut Window, against: usize, card: CardId, source: Option<&str>) {
    let ids = window.ids();
    let mut doc: PrepDoc = kotlinx::constant("{}");
    for k in 0..16 {
        let game = r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#;
        let with = k < 8;
        doc.games.push(TestGame {
            id: format!("g{k}"),
            deck_id: Some(ids[0].clone()),
            opponent: ids[against].clone(),
            result: if with { "W" } else { "L" }.to_string(),
            opening: Some(if with { vec![card.0] } else { vec![900_000_002] }),
            source: source.map(String::from),
            ..kotlinx::constant(game)
        });
    }
    window.prepare(doc);
}

#[test]
fn a_side_deck_is_chosen_from_the_games_and_nothing_else() {
    let mut window = siding(1);
    window.click("siding:to:coverage");
    window.click("siding:choose");
    let none = "Nothing rates a card against Marsh Choir, Glass Heron, Quiet Harbour";
    says(&window, none);
    window.click("choice:close");
    assert!(!window.has("choice:close"));
    let good = card(&window, "side", 0);
    // Games Ai played with itself are no evidence of a person's.
    practice(&mut window, 1, good, Some("ai-vs-ai"));
    window.click("siding:choose");
    says(&window, none);
    window.click("choice:close");
    practice(&mut window, 1, good, None);
    let before = kept(&window);
    window.click("siding:choose");
    says(&window, "The Side Deck, 15");
    says(&window, "Marsh Choir +");
    says(&window, "kept from your Side Deck");
    says(&window, "Nothing rates a card against Glass Heron");
    let points = "Points of win chance with their 95 % ranges; a range across zero is not a verdict. Play them out \
                  before keeping any of it.";
    window.is_set(&[
        ("l", "The Side Deck, 15"),
        ("tq", "kept from your Side Deck"),
        ("l", "The plans"),
        ("tq", points),
        ("tm", "Play them out"),
    ]);
    let set = window.set();
    let said = |start: &str| set.iter().any(|s| s.starts_with(start));
    assert!(said("t Against Marsh Choir: ") && said("t Nothing rates a card against Glass Heron"), "{set:#?}");
    // How many, the card, and at the end what it rests on.
    let edge = |words: &str| {
        let found = window.hands.page.readings().into_iter().find(|r| r.value.starts_with(words));
        found.unwrap_or_else(|| panic!("no {words}")).exact
    };
    assert!((edge("kept from your Side Deck")[2] - edge("Marsh Choir +")[2]).abs() <= 1.0, "at one edge");
    // Played out by simulated matches only where the engine plays enough of the deck; here nothing is written.
    let begun = std::time::Instant::now();
    while !window.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded) {
        assert!(begun.elapsed().as_secs() < 60);
        window.hands.dispatch(neue_pages::desk::Input::Tick);
    }
    window.click("choice:play");
    let name = window.names()[0].clone();
    says(&window, &format!("The engine plays less than half of {name}: write its cards' effects first."));
    window.click("choice:close");
    assert_eq!(kept(&window), before, "and nothing is written");
    // A plan that would leave no legal deck is said to.
    let mut long = window.deck(&window.ids()[0]);
    let more: Vec<CardId> = long.entry.deck.main.iter().copied().cycle().take(61).collect();
    long.entry.deck.main = more;
    neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &long).expect("kept");
    neue_pages::webs::reread(&mut window.hands.app);
    window.settled();
    window.click("siding:choose");
    let set = window.set();
    assert!(set.iter().any(|s| s == "t Against Marsh Choir: Your Main Deck holds at most 60 cards"), "{set:#?}");
}

#[test]
fn a_phone_s_matchups_are_tags_and_its_page_is_one_scroll() {
    let mut window = over(Form::Phone { tall: true }, (1080, 2400), 2.625, 1);
    says(&window, "Coverage");
    let tin = window.ids()[3].clone();
    window.tap(&format!("siding:to:{tin}"));
    says(&window, "vs Tin Orchard");
    window.tap("siding:to:coverage");
    says(&window, "Side Deck coverage");
    let narrow = over(Form::Phone { tall: true }, (720, 1560), 2.0, 1);
    for r in narrow.hands.page.readings() {
        let b = r.exact;
        assert!(b[0] >= -0.5 && b[2] <= 720.5, "{:?} at {b:?}", r.value);
    }
}

#[test]
fn a_short_window_scrolls_the_plans_and_keeps_the_board_s_first_row_in_reach() {
    let mut window = over(Form::Desk, (1100, 560), 1.0, 1);
    assert!(window.has("siding:turn:0"));
    window.click("siding:turn:1");
    assert!(window.hands.app.held::<Webs>().is_some_and(|w| w.editor.turn == Turn::Second));
}

#[test]
fn a_press_on_nothing_changes_nothing_and_a_still_page_asks_for_nothing() {
    let mut window = siding(1);
    let was = kept(&window);
    window.click_at((1_915.0, 1_075.0), Button::Primary);
    window.click_at((1_915.0, 1_075.0), Button::Secondary);
    assert_eq!(kept(&window), was);
    window.hands.wait(20_000);
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
}

/// As `webs.rs` has it: `T`itle, `t`ext, `l`abel, `m`edium, `q`uiet.
#[test]
fn every_word_is_set_as_kotlin_sets_it() {
    let mut window = siding(1);
    window.is_set(&[
        ("l", "Siding as"),
        ("tm", "Art"),
        ("tq", "List"),
        ("tm", "Siding guide \u{b7} PDF"),
        ("tq", "How they side"),
        ("t", "Side Deck coverage"),
        ("lq", "7 dead"),
        ("tm", "Marsh Choir"),
        ("l", "\u{2022} \u{b7}"),
        ("t", "Glass Heron"),
        ("lq", "\u{b7} \u{2013}"),
        ("lq", "Not in this web"),
        ("T", "vs Marsh Choir"),
        ("tm", "Going first"),
        ("l", "3 out \u{b7} 3 in \u{b7} even"),
        ("tq", "Going second"),
        ("lq", "4 out \u{b7} 4 in \u{b7} even"),
        ("lq", "1 no longer in the deck"),
        ("l", "Main Deck"),
        ("lq", "40"),
        ("tq", "click to side out, going first"),
        ("tq", "Groups"),
    ]);
    window.click("siding:turn:1");
    window.click("siding:theirs");
    window.is_set(&[
        ("tq", "Going first"),
        ("tm", "Going second"),
        ("tm", "How they side"),
        ("l", "How Marsh Choir sides against you"),
        ("tm", "You go second"),
        ("t", "They go first"),
        ("tq", "Follows the turn you are siding."),
        ("t", "Side as Marsh Choir"),
    ]);
    window.click("siding:to:coverage");
    window.is_set(&[
        ("T", "Side Deck coverage"),
        ("tm", "Side Deck coverage"),
        ("l", "7 dead"),
        ("t", "Marsh Choir"),
        ("t", "7 of 15 Side Deck copies come in against nothing."),
        ("tm", "Not legal: River Clock, going second: not card for card (1 more in)."),
        ("lq", "Held \u{b7} asked"),
        ("tq", "1 dead"),
        ("t", "1 short"),
        ("l", "Moved against most of the field"),
    ]);
}

#[test]
fn a_deck_on_the_builder_is_sided_in_the_groups_it_has_there() {
    let mut window = siding(1);
    window.click("siding:arranged:2");
    let ids = window.ids();
    let places = |window: &Window| -> Vec<(f32, f32)> {
        (0..40).map(|at| window.at(&format!("siding:card:main:{at}"))).collect()
    };
    let kept = places(&window);
    neue_pages::library::step_to(&mut window.hands.app, &ids[0]);
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
    window.settled();
    assert_eq!(places(&window), kept, "each group on rows of its own, as it was saved");
    window.hands.app.builder.groups.groups = DeckGroups::default();
    window.hands.lay_out();
    assert_ne!(places(&window), kept);
}

#[test]
fn a_list_says_when_a_side_of_the_plan_is_bare_and_never_that_the_last_copy_is_gone() {
    let mut window = siding(3);
    window.click("siding:view:list");
    let bare = |window: &Window| window.said().iter().filter(|s| *s == "Nothing yet").count();
    assert_eq!(bare(&window), 4);
    let first = card(&window, "main", 0);
    let main = window.deck(&window.ids()[0]).entry.deck.main;
    let copies: Vec<usize> = (0..main.len()).filter(|at| main[*at] == first).collect();
    for at in &copies {
        window.click(&format!("siding:card:main:{at}"));
    }
    assert_eq!(plan(&window, 3, Turn::First).out, vec![first; copies.len()]);
    assert_eq!(bare(&window), 3);
    silent(&window, "no longer in the deck");
    window.click("siding:view:art");
    silent(&window, "no longer in the deck");
}

#[test]
fn the_plans_take_what_they_need_up_to_half_the_room() {
    let top = |window: &Window| window.at("siding:card:main:0").1;
    // As lists a plan of nothing is short, and the board stands right under it.
    let mut window = siding(3);
    window.click("siding:view:list");
    let bare = top(&window);
    window.click("siding:card:main:0");
    window.click("siding:card:main:5");
    let more = top(&window);
    assert!(bare < more, "{bare} then {more}");
    // In a short window they stop at the half.
    let short = over(Form::Desk, (1400, 600), 1.0, 1);
    let at = top(&short);
    assert!((300.0..460.0).contains(&at), "{at}");
}

#[test]
fn their_plan_shows_what_they_bring_in_and_take_out_and_their_deck_by_its_groups() {
    let mut window = siding(1);
    let ids = window.ids();
    let as_if = |window: &mut Window, me: usize, them: usize| {
        window.hands.app.with(|webs: &mut Webs, app| {
            webs.side(app, &ids[me], Some(&ids[them]));
            webs.begin(app);
        });
        window.settled();
    };
    let marsh = window.deck(&ids[1]).entry.deck;
    // Their own side of it: going second, two for one, and why.
    as_if(&mut window, 1, 0);
    window.click("siding:turn:1");
    window.click("siding:card:main:0");
    window.click("siding:card:side:0");
    window.click("siding:card:side:1");
    as_if(&mut window, 0, 1);
    if !window.hands.app.settings().siding_theirs {
        window.click("siding:theirs");
    }
    window.is_set(&[
        ("tm", "You go first"),
        ("t", "They go second"),
        ("l", "They bring in"),
        ("tq", "what you will face"),
        ("l", "They take out"),
        ("tq", "less to play around"),
    ]);
    silent(&window, "has no plan against you");
    silent(&window, "\u{201c}");
    let name = |id: CardId| window.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
    let (gone, come) = (name(marsh.main[0]), [name(marsh.side[0]), name(marsh.side[1])]);
    let counted = |name: &str, n: usize| format!("\u{d7}{n} {name}");
    let (out, into) = (counted(&gone, 1), if come[0] == come[1] { counted(&come[0], 2) } else { counted(&come[0], 1) });
    silent(&window, &out);
    let mut window = window;
    window.click("siding:view:list");
    // Three to a row, a name is two lines.
    window.is_set(&[("tq", &out), ("t", &into)]);
    silent(&window, "Marsh Choir, by its groups");
    // From the other seat: theirs is sorted into groups, and said by them.
    as_if(&mut window, 1, 0);
    let lantern = window.deck(&ids[0]);
    let groups = neue_core::deck::deck_groups_codec::read(lantern.extended.as_ref()).groups;
    let first = groups.ordered()[0].clone();
    window.is_set(&[("l", "Lantern Parade, by its groups")]);
    assert!(window.set().iter().any(|s| s.starts_with("t Made-up openers \u{b7} Made-up Lantern")));
    let line = window.said().into_iter().find(|s| s.starts_with(&format!("{} \u{b7} ", first.name))).expect("its line");
    let cards = &window.hands.app.builder.cards;
    let own = |id: &CardId| groups.group_of(*id) == Some(first.id.as_str());
    let named = |id: &CardId| line.contains(&cards.by_id(*id).expect("a card").name);
    let deck = &lantern.entry.deck;
    assert!(deck.main.iter().any(own) && deck.main.iter().all(|id| own(id) == named(id)), "{line}");
    // A plan of a reason alone brings in nothing.
    as_if(&mut window, 1, 0);
    window.click("siding:why:0");
    window.typed("Keep it");
    window.key("escape");
    as_if(&mut window, 0, 1);
    window.click("siding:turn:1");
    window.is_set(&[("t", "\u{201c}Keep it\u{201d}"), ("tq", "Nothing")]);
}

#[test]
fn a_phone_s_board_is_its_sections_one_under_another() {
    let mut window = over(Form::Phone { tall: true }, (1080, 6000), 2.625, 3);
    if !window.has("siding:card:extra:0") {
        window.tap("siding:extra");
    }
    let place = |window: &Window, name: &str| window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    for (section, last) in [("main", 39), ("extra", 14), ("side", 14)] {
        let first = place(&window, &format!("siding:card:{section}:0"));
        let end = place(&window, &format!("siding:card:{section}:{last}"));
        assert!(first[0] >= 0.0 && end[2] <= 1080.0 && end[1] > first[1], "{section}: {first:?} to {end:?}");
        if section != "main" {
            // Ten across, the whole width of the page between its margins.
            let tenth = place(&window, &format!("siding:card:{section}:9"));
            assert!((tenth[1] - first[1]).abs() < 1.0 && tenth[2] > 1080.0 - 16.0 * 2.625 - 12.0, "{tenth:?}");
        }
    }
    let tops = ["main", "extra", "side"].map(|s| place(&window, &format!("siding:card:{s}:0"))[1]);
    assert!(tops.is_sorted() && tops[1] > place(&window, "siding:card:main:39")[1], "{tops:?}");
    silent(&window, "The Side Deck is empty.");
    // What is moved says which way.
    let gap = |window: &Window| window.said().iter().filter(|s| *s == "Out" || *s == "In").count();
    let before = gap(&window);
    window.tap("siding:card:main:0");
    assert_eq!(gap(&window), before + 1);
}

/// Hands of the first deck against `against`, judged as Shootout's page will judge them, and kept where it keeps them.
fn judge(window: &Window, against: usize, hands: usize) {
    use neue_core::deck::deck_groups_codec;
    use neue_core::shootout::bench::deck_bench::{Bench, BenchInput, Given, Opponent};
    use neue_core::shootout::bench::shootout_reasons::TrialMarks;
    use neue_core::shootout::bench::shootout_run::ShootoutRun;
    use neue_core::shootout::bench::trial_draws::SeenDraws;
    use neue_core::shootout::model::trial::Answer;
    use neue_core::shootout::select::proposal::Proposal;
    use neue_core::shootout::store::shootout_log::{self, ShootoutLog};
    use neue_core::shootout::store::shootout_paths;
    let ids = window.ids();
    let (mine, theirs) = (window.deck(&ids[0]), window.deck(&ids[against]));
    let plans = |of: &neue_store::decks::StoredDeck, with: usize| {
        let siding = deck_siding::read(of.extended.as_ref());
        let matchup = siding.against(Some(&ids[with]), Some(&window.deck(&ids[with]).entry.name)).cloned();
        Turn::ENTRIES.map(|turn| matchup.as_ref().map(|m| m.plan(turn).clone()))
    };
    let (my, their) = (plans(&mine, against), plans(&theirs, 0));
    let cards = &window.hands.app.builder.cards;
    let find = |id: CardId| cards.by_id(id);
    let input = BenchInput {
        deck: &mine.entry.deck,
        cards: &find,
        groups: &deck_groups_codec::read(mine.extended.as_ref()).groups,
        opponent: Some(Opponent { id: &ids[against], name: &theirs.entry.name, deck: &theirs.entry.deck }),
        mine: [my[0].as_ref(), my[1].as_ref()],
        theirs: [their[0].as_ref(), their[1].as_ref()],
        trials: &[],
        swap: None,
        priors: None,
    };
    let bench = Bench::of(&input).expect("a bench");
    let mut run = ShootoutRun::new(&bench, ShootoutLog::new(ids[0].as_str()), None, 7, true).expect("a run");
    for n in 0..hands {
        let Proposal::Rate(p) = run.next_proposal().expect("a hand") else { continue };
        let given = Given {
            id: &format!("t{n}"),
            at: 1_000 + n as i64,
            ms: None,
            session: None,
            saw_ai: false,
            mode: None,
            draws: SeenDraws::default(),
            marks: TrialMarks::default(),
        };
        let answer = if n % 3 == 0 { Answer::LeanLoss } else { Answer::ClearWin };
        run.answer(&p, answer, &given).expect("kept");
    }
    let root = window.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(&shootout_paths::folder(&ids[0])).expect("made");
    let text = shootout_log::encode(run.log()).expect("written");
    root.write(&shootout_paths::file(&ids[0], Some(&ids[against])), text.as_bytes()).expect("kept");
}

#[test]
fn hands_judged_on_shootout_are_evidence_too() {
    let mut window = siding(1);
    window.click("siding:to:coverage");
    window.click("siding:choose");
    says(&window, "Nothing rates");
    window.click("choice:close");
    judge(&window, 1, 24);
    window.click("siding:choose");
    let said = window.said();
    // Nothing is chosen to take out, so there is no plan to play out.
    assert_eq!(window.why_not("choice:play").as_deref(), Some("No plan to play out"));
    let unrated = said.iter().find(|s| s.starts_with("Nothing rates a card against ")).expect("the others");
    assert!(!unrated.contains("Marsh Choir") && unrated.contains("Glass Heron"), "{unrated}");
    // The same hands kept for a deck nobody can read say nothing.
    window.click("choice:close");
    let ids = window.ids();
    let path = neue_core::shootout::store::shootout_paths::file(&ids[0], Some(&ids[1]));
    window.hands.app.folder.as_ref().expect("a folder").write(&path, b"{").expect("kept");
    window.click("siding:choose");
    says(&window, "Nothing rates");
    never_rated(&window, "Marsh Choir");
}

fn never_rated(window: &Window, name: &str) {
    let said = window.said();
    assert!(
        said.iter().any(|s| s.starts_with("Nothing rates") && (s.contains(name) || !s.contains("against "))),
        "{said:?}"
    );
}

/// Where a copy is pressed: its left, top, right and bottom.
fn cell(window: &Window, section: &str, at: usize) -> [f32; 4] {
    let name = format!("siding:card:{section}:{at}");
    window.hands.page.press_at(&name).unwrap_or_else(|| panic!("no {name}"))
}

/// The first deck with no Side Deck, sided on `form`.
fn with_no_side(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Format);
    let ids = window.ids();
    let mut deck = window.deck(&ids[0]);
    deck.entry.deck.side.clear();
    neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &deck).expect("kept");
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[3])));
    window.settled();
    window
}

#[test]
fn the_pieces_stand_whole_gaps_apart_under_their_names() {
    let mut window = siding(3);
    // The space to the next card along, and down, between every two cards beside each other.
    let spaces = |window: &Window| {
        let cells: Vec<[f32; 4]> = (0..40).map(|at| cell(window, "main", at)).collect();
        for (n, a) in cells.iter().enumerate() {
            for b in &cells[n + 1..] {
                let apart = a[2] <= b[0] + 0.5 || b[2] <= a[0] + 0.5 || a[3] <= b[1] + 0.5 || b[3] <= a[1] + 0.5;
                assert!(apart, "{a:?} lies over {b:?}");
            }
        }
        let next = |from: usize, to: usize| {
            let across = 1 - from;
            let mut out = Vec::new();
            for a in &cells {
                let on = cells.iter().filter(|b| (b[across] - a[across]).abs() < 1.0 && b[from] > a[from] + 1.0);
                out.extend(on.map(|b| b[from] - a[to]).min_by(f32::total_cmp));
            }
            out
        };
        (next(0, 2), next(1, 3))
    };
    let widest = |spaces: &[f32]| spaces.iter().copied().fold(0.0, f32::max);
    if window.hands.app.settings().siding_groups {
        window.click("siding:groups");
    }
    let (along, down) = spaces(&window);
    assert!(widest(&along) < 10.0 && widest(&down) < 10.0, "{along:?} {down:?}");
    assert!((cell(&window, "main", 0)[1] - cell(&window, "side", 0)[1]).abs() < 1.0, "no names over a plain deck");
    for arranged in 0..3 {
        window.click(&format!("siding:arranged:{arranged}"));
        let (along, down) = spaces(&window);
        assert!(widest(&along).max(widest(&down)) >= 20.0, "{arranged}: {along:?} {down:?}");
        let highest = (0..40).map(|at| cell(&window, "main", at)[1]).fold(f32::MAX, f32::min);
        assert!(highest >= cell(&window, "side", 0)[1] + 14.0, "{arranged}: room for the names");
    }
}

#[test]
fn a_side_deck_card_in_a_group_wears_its_colour_on_the_board() {
    let mut window = siding(3);
    let ids = window.ids();
    neue_pages::library::step_to(&mut window.hands.app, &ids[0]);
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[3])));
    window.settled();
    if !window.hands.app.settings().siding_groups {
        window.click("siding:groups");
    }
    let deck = window.deck(&ids[0]).entry.deck;
    let at = (0..deck.side.len()).find(|at| !deck.main.contains(&deck.side[*at])).expect("a card of the side alone");
    let id = deck.side[at];
    let own = window.hands.app.builder.groups.groups.clone();
    let group = own.groups[0].id.clone();
    let mut drawn = |groups: DeckGroups| {
        window.hands.app.builder.groups.groups = groups;
        window.hands.lay_out();
        let area = cell(&window, "side", at).map(|v| v.round() as i32);
        (area, window.dark(area))
    };
    let mut out = own;
    out.assignments.retain(|(card, _)| *card != id);
    let mut within = out.clone();
    within.assignments.push((id, group));
    let (place, worn) = drawn(within);
    let (same, bare) = drawn(out);
    assert_eq!(place, same);
    assert_ne!(worn, bare);
}

#[test]
fn an_empty_side_deck_is_said_beside_the_board_and_under_it() {
    let window = with_no_side(Form::Desk, (1920, 1080), 1.0);
    window.is_set(&[("tq", "Empty"), ("tq", "click to bring in")]);
    let window = with_no_side(Form::Phone { tall: true }, (1080, 6000), 2.625);
    window.is_set(&[("tq", "The Side Deck is empty."), ("tq", "tap to bring in, going first")]);
}

#[test]
fn fifteen_stand_across_from_six_hundred_on() {
    let row = |width: i32| {
        let window = over(Form::Phone { tall: true }, (width, 3000), 1.0, 3);
        let top = cell(&window, "side", 0)[1];
        (0..15).filter(|at| (cell(&window, "side", *at)[1] - top).abs() < 1.0).count()
    };
    let margins = 2 * cell(&over(Form::Phone { tall: true }, (500, 3000), 1.0, 3), "side", 0)[0].round() as i32;
    assert_eq!((row(599 + margins), row(600 + margins)), (10, 15));
}

#[test]
fn the_coverage_is_set_as_kotlin_sets_it_to_its_foot() {
    let mut window = over(Form::Desk, (1920, 2000), 1.0, 1);
    window.click("siding:to:coverage");
    window.is_set(&[
        ("lq", "Side card"),
        ("t", "Made-up Saddle"),
        ("t", "2 \u{b7} 2"),
        ("t", "67%"),
        ("tq", "--"),
        ("tq", "Made-up Yoke"),
        ("t", "Choose for the field\u{2026}"),
        ("t", "Plan Quiet Harbour"),
        ("t", "Out going first against 67%: Made-up Abacus \u{2014} a candidate for the Side Deck."),
        ("t", "In going first against 67%: Made-up Saddle \u{2014} a candidate for the Main Deck."),
    ]);
    let set = window.set();
    let starts = |how: &str| assert!(set.iter().any(|s| s.starts_with(how)), "{how:?} is not in {set:#?}");
    starts("t No plan against Tin Orchard, ");
    starts("tq A card is \"asked\" for as many copies as any one plan brings in; ");
    // Its face before its name.
    let all = window.hands.page.readings();
    let saddle: Vec<[f32; 4]> = all.into_iter().filter(|r| r.value == "Made-up Saddle").map(|r| r.exact).collect();
    assert_eq!((saddle[0][2] - saddle[0][0]).round() as i32, 22, "{saddle:?}");
    assert!(saddle[1][0] >= saddle[0][2] + 7.0, "{saddle:?}");
}

#[test]
fn a_deck_with_no_plans_has_nothing_to_change_places_and_every_opponent_to_plan() {
    let mut window = siding(1);
    let ids = window.ids();
    let whole = kept(&window);
    let save = |window: &mut Window, plans: &DeckSiding| {
        window.hands.app.with(|webs: &mut Webs, app| {
            webs.save_siding(app, &ids[0], plans).expect("kept");
            webs.reread(app);
        });
        window.settled();
    };
    let emptied = |which: &dyn Fn(&Matchup) -> bool| {
        let mut plans = whole.clone();
        for m in plans.matchups.iter_mut().filter(|m| which(m)) {
            (m.first, m.second) = Default::default();
        }
        plans
    };
    save(&mut window, &emptied(&|_| true));
    window.click("siding:to:coverage");
    silent(&window, "Moved against most of the field");
    let set = window.set();
    assert!(set.iter().any(|s| s.starts_with("t Every saved plan leaves a legal deck")), "{set:#?}");
    // An opponent made here is gone to as a web's deck is.
    save(&mut window, &emptied(&|m| m.name == "River Clock"));
    let me = window.hands.app.with(|webs: &mut Webs, app| webs.coverage(app, webs.deck(&ids[0]).expect("kept")));
    let at = me.unplanned.iter().position(|name| name == "River Clock").expect("made here, with no plan");
    window.click(&format!("siding:plan:{at}"));
    says(&window, "vs River Clock");
}

#[test]
fn fitted_groups_are_laid_out_for_the_room_the_board_has() {
    let mut window = over(Form::Desk, (2560, 1000), 1.0, 3);
    let width = |window: &Window| cell(window, "main", 0)[2] - cell(window, "main", 0)[0];
    if window.hands.app.settings().siding_groups {
        window.click("siding:groups");
    }
    let plain = width(&window);
    window.click("siding:arranged:1");
    let fitted = width(&window);
    assert!(fitted > plain * 0.8, "{plain} plain, and {fitted}");
}

#[test]
fn with_no_side_deck_and_nothing_known_the_choice_is_one_quiet_line() {
    let mut window = with_no_side(Form::Desk, (1920, 1080), 1.0);
    window.click("siding:to:coverage");
    window.click("siding:choose");
    silent(&window, "The Side Deck, ");
    assert!(!window.has("choice:play"));
    let set = window.set();
    assert!(set.iter().any(|s| s.starts_with("tq Nothing rates a card for the field yet: ")), "{set:#?}");
}

// ---- the guide a player prints ---------------------------------------------------------------------------------------

fn made(id: &str, name: &str) -> Matchup {
    Matchup { id: id.into(), name: name.into(), ..Matchup::default() }
}

/// The guide made by pressing `button`, its name and its file.
fn printed(window: &mut Window, button: &str) -> (String, Vec<u8>) {
    window.asked();
    window.click(button);
    // It is made away from the window, which says so and takes no second press for it.
    if window.hands.app.asked.is_empty() {
        says(window, "Making the guide\u{2026}");
        window.click(button);
    }
    arrives(window)
}

/// The guide under way, its name and its file, once it is made.
fn arrives(window: &mut Window) -> (String, Vec<u8>) {
    let end = std::time::Instant::now() + std::time::Duration::from_mins(1);
    while window.hands.app.asked.is_empty() {
        assert!(std::time::Instant::now() < end, "never made: {:?}", window.said());
        window.settled();
        std::thread::sleep(std::time::Duration::from_millis(3));
    }
    window.settled();
    says(window, "Siding guide \u{b7} PDF");
    let asked = window.asked();
    let [Ask::KeepDocument { name, bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    (name.clone(), bytes.clone())
}

const PICTURE: &[u8] = include_bytes!("../../../../fixtures/ui/builder/art/900000006.png");

/// It said that it was being made for as long as the app stood open, where a picture was still to come as it was asked for.
#[test]
fn a_guide_that_waits_for_pictures_is_made_once_they_are_here_or_nowhere() {
    for comes in [true, false] {
        let mut window = siding(3);
        window.click("siding:card:main:0");
        window.click("siding:card:side:0");
        window.asked();
        window.hands.app.faces = Faces::new();
        window.hands.app.faces.fetch(true);
        window.click("siding:guide");
        let owed = window.hands.app.faces.owed();
        assert!(!owed.is_empty());
        window.settled();
        assert!(window.hands.app.asked.is_empty(), "it waits for them");
        for passcode in owed {
            if comes {
                window.hands.app.faces.add(passcode, PICTURE).expect("a picture");
            } else {
                window.hands.app.faces.fail(passcode);
            }
        }
        let (name, bytes) = arrives(&mut window);
        assert!(name.ends_with("siding guide.pdf") && bytes.starts_with(b"%PDF"), "{name}");
    }
}

fn guide(window: &Window, linked: bool) -> GuideContent {
    siding_guide::content(&window.hands.app, &window.ids()[0], linked).expect("a deck")
}

#[test]
fn the_siding_guide_is_every_opponent_with_both_plans_and_what_is_written_of_nobody_there() {
    let mut window = siding(1);
    let ids = window.ids();
    let (a, b) = (card(&window, "main", 0), card(&window, "side", 0));
    let name = |id: CardId| window.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
    let (first, second) = (name(a), name(b));
    let plan = |out: CardId, into: CardId, note: &str| SidePlan {
        out: vec![out, CardId(77), out],
        into: vec![into],
        note: note.into(),
        ..SidePlan::default()
    };
    let one = Matchup { note: "Slow.".into(), first: plan(a, b, "Why."), ..made("m-1", "Old name") };
    let one = Matchup { deck_id: Some(ids[1].clone()), ..one };
    let alone = Matchup { covers: vec![b], note: "By hand.".into(), ..made("m-2", "Nobody's deck") };
    let blank = made("m-3", "Nothing said");
    let theirs = Matchup { deck_id: Some(ids[0].clone()), second: plan(b, a, "Theirs."), ..made("m-4", "Me") };
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.save_siding(app, &ids[0], &DeckSiding { matchups: vec![one, alone, blank] }).expect("kept");
        webs.save_siding(app, &ids[1], &DeckSiding { matchups: vec![theirs] }).expect("kept");
    });
    window.settled();
    let said = guide(&window, true);
    let webs = window.hands.app.held::<Webs>().expect("the webs");
    let web = webs.library().web_of(Some(&ids[0])).expect("a web");
    let deck = window.deck(&ids[0]);
    assert_eq!((&said.deck_name, &said.web_name, &said.web_notes), (&deck.entry.name, &web.name, &web.notes));
    let sizes = [&deck.entry.deck.main, &deck.entry.deck.extra, &deck.entry.deck.side].map(|c| c.len().to_string());
    assert_eq!(said.counts, sizes.join(" \u{b7} "));
    // Every other deck of the web in its order, the one it is about never; then the one made by name, and not the blank one.
    let others: Vec<String> =
        webs.decks_of(web).iter().filter(|d| d.entry.id != ids[0]).map(|d| d.entry.name.clone()).collect();
    let named: Vec<String> = said.matchups.iter().map(|m| m.name.clone()).collect();
    assert_eq!(named, [others, vec!["Nobody's deck".to_string()]].concat());
    let shown = said.matchups.iter().find(|m| m.note == "Slow.").expect("the first");
    assert_eq!(shown.share, web.entry(&ids[1]).and_then(|entry| entry.share));
    assert!(!shown.covers.is_empty() && shown.covers.len() <= 3);
    let ours = shown.turns[0].plan.as_ref().expect("a plan");
    let read = |cards: &[neue_core::siding::siding_guide::GuideCard]| -> Vec<(String, i32)> {
        cards.iter().map(|c| (c.name.clone(), c.count)).collect()
    };
    assert_eq!(read(&ours.out), [(first.clone(), 2), ("#77".to_string(), 1)]);
    assert_eq!((read(&ours.into), ours.note.as_str()), (vec![(second.clone(), 1)], "Why."));
    // What they do going second answers what is done going first.
    let answer = shown.turns[0].theirs.as_ref().expect("their plan");
    assert_eq!((read(&answer.into), answer.note.as_str()), (vec![(first, 1)], "Theirs."));
    assert!(shown.turns[1].theirs.as_ref().is_some_and(|plan| !plan.written()));
    let last = said.matchups.last().expect("one made by name");
    assert_eq!((last.share, last.covers.clone(), last.note.as_str()), (None, vec![b], "By hand."));
    assert!(last.turns.iter().all(|turn| turn.theirs.is_none()));
    assert!(!said.coverage.is_empty());
}

#[test]
fn a_deck_only_linked_is_in_the_guide_from_siding_and_named_alone_from_format() {
    let mut window = siding(1);
    window.keep("deck-outside", "Outside", &[0, 0, 1], None);
    window.settled();
    let ids = window.ids();
    let of = Matchup { deck_id: Some("deck-outside".into()), note: "Linked.".into(), ..made("m-1", "By name") };
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.reread(app);
        webs.save_siding(app, &ids[0], &DeckSiding { matchups: vec![of] }).expect("kept");
    });
    let last = |said: GuideContent| said.matchups.last().map(|m| (m.name.clone(), m.covers.len())).expect("one");
    assert_eq!(last(guide(&window, true)), ("Outside".to_string(), 2));
    // By the name it has today, as in the other, and not by the one it had when the plan was written.
    assert_eq!(last(guide(&window, false)), ("Outside".to_string(), 0));
}

#[test]
fn the_siding_guide_is_made_once_and_offered_by_the_decks_name() {
    let mut window = siding(1);
    let deck = window.deck(&window.ids()[0]).entry.name;
    let (name, art) = printed(&mut window, "siding:guide");
    assert_eq!(name, format!("{deck} \u{b7} siding guide.pdf"));
    assert!(art.starts_with(b"%PDF-") && art.len() > 5_000);
    // As the page shows its plans: a list has no picture of a plan's card.
    window.click("siding:view:list");
    window.settled();
    let (_, list) = printed(&mut window, "siding:guide");
    assert!(list.starts_with(b"%PDF-") && list != art);
    window.hands.app.go(PageId::Format, None);
    window.settled();
    window.click("format:view:2");
    window.settled();
    let (again, bytes) = printed(&mut window, "format:guide");
    assert!(again == name && bytes == list, "{again}");
}

/// The number the first copy on the board wears in its corner: a list's, or its points.
fn worn(window: &Window) -> Option<String> {
    let [left, top, right, foot] = window.hands.page.press_at("siding:card:main:0").expect("a card");
    let on = |r: &[f32; 4]| r[0] >= left && r[1] >= top && r[2] <= right && r[3] <= foot;
    let numbers = |r: &neue_kit::layout::Reading| r.value.parse::<i32>().is_ok() && on(&r.exact);
    window.hands.page.readings().into_iter().find(numbers).map(|r| r.value)
}

/// The board marked its cards by the region's list whatever the builder checked against, so one allowed there failed on the
/// builder, and the other way round (B83).
#[test]
fn the_board_marks_a_card_by_the_rules_in_force() {
    let mut window = siding(1);
    let id = card(&window, "main", 0);
    let mut cards = window.hands.app.builder.cards.cards().to_vec();
    let mine = cards.iter_mut().find(|c| c.id == id).expect("a card");
    (mine.tcg_ban_status, mine.genesys_points) = (BanStatus::Forbidden, Some(33));
    let name = mine.name.clone();
    window.hands.app.builder.renew_pool(CardIndex::build(cards));
    let list = |title: &str, start: &str, on: Vec<(String, BanStatus)>| {
        LimitationList::new(Format::Tcg, title, start, None, on)
    };
    let lists = vec![
        list("January 2025 Lists (TCG)", "2025-01-01", Vec::new()),
        list("June 2025 Lists (TCG)", "2025-06-01", vec![(name, BanStatus::Limited)]),
    ];
    let doc = BanlistDoc { lists, ..BanlistDoc::default() };
    window.hands.app.with(|kept: &mut Banlists, _| kept.hold(Format::Tcg, doc));
    window.hands.app.update_settings(|s| s.limit_marks = true);
    window.settled();
    assert_eq!(worn(&window).as_deref(), Some("0"), "by today's list");
    for (day, mark) in [("2025-02-01", None), ("2025-07-04", Some("1")), ("", Some("0"))] {
        window.hands.app.update_settings(|s| s.legal_as_of = day.into());
        window.settled();
        assert_eq!(worn(&window).as_deref(), mark, "by the list of {day:?}");
    }
    window.hands.app.update_settings(|s| s.genesys = true);
    window.settled();
    assert_eq!(worn(&window), None, "Genesys has no list, and the board says no points");
}

/// The decks asked for again from a drive slower than the page waits for: it goes on with those it read before. The drive answers
/// once the page has gone on, however late this machine is.
fn slow(window: &mut Window) {
    let (answers, held) = std::sync::mpsc::channel::<()>();
    let library = window.hands.app.library.as_mut().expect("one");
    // Its end let go of is its answer.
    library.ask_each(move |_| held.recv().is_ok());
    window.hands.app.with(Webs::reread);
    drop(answers);
    window.settled();
}

/// B1251. From a drive slower than a page waits for, the page has the decks as they were last read, and an edit made then wrote
/// that over what another device had put there, or over the edit before it.
#[test]
fn an_edit_made_while_the_disk_is_slow_keeps_the_plans_that_came() {
    // As sync writes it, and as the page then reads it.
    let comes = |window: &mut Window| {
        let (id, now) = (window.ids()[0].clone(), kept(window));
        let theirs = Matchup { id: "m-theirs".into(), name: "Theirs".into(), ..Matchup::default() };
        let stored = window.deck(&id);
        let extended = deck_siding::write(stored.extended.as_ref(), &now.with_matchup(theirs));
        let library = window.hands.app.library.as_deref().expect("one");
        let entry = &stored.entry;
        decks::save(library, &id, &entry.name, &entry.deck, extended.as_ref(), &entry.notes, 2).expect("kept");
        slow(window);
    };
    let there = |window: &Window, id: &str| kept(window).by_id(Some(id)).is_some();
    let theirs = |window: &Window| there(window, "m-theirs");
    let begun = |against: usize| {
        let mut window = siding(against);
        window.hands.app.library.as_mut().expect("one").goes_away(|| ());
        webs(&mut window, Webs::reread);
        window
    };

    let mut window = begun(3);
    comes(&mut window);
    window.click("siding:card:main:0");
    assert!(theirs(&window), "a card marked");
    slow(&mut window);
    window.click("siding:card:main:1");
    let out = plan(&window, 3, Turn::First).out;
    assert_eq!(out, [card(&window, "main", 0), card(&window, "main", 1)], "two in a row");

    let mut window = begun(1);
    window.click("siding:to:m:m-river");
    comes(&mut window);
    window.click("siding:remove");
    assert!(theirs(&window) && !there(&window, "m-river"), "a matchup removed");
    comes(&mut window);
    window.click("shell:note");
    assert!(theirs(&window) && there(&window, "m-river"), "and brought back");

    let mut window = begun(1);
    window.click("siding:new");
    window.click("opponent:name");
    window.typed("Lantern");
    comes(&mut window);
    window.click("opponent:done");
    assert!(theirs(&window) && kept(&window).matchups.iter().any(|m| m.name == "Lantern"), "an opponent made");

    let mut window = begun(1);
    comes(&mut window);
    let id = window.ids()[0].clone();
    let copy = webs(&mut window, |webs, app| webs.copy_to_library(app, &id)).expect("copied");
    let copied = deck_siding::read(window.deck(&copy).extended.as_ref());
    assert!(copied.by_id(Some("m-theirs")).is_some(), "a copy out of its web");
}

/// The deck's first card came to stand elsewhere on another device, and the page still draws it first: what is pressed is what is
/// sided out.
#[test]
fn the_card_pressed_is_the_one_sided_though_the_deck_came_anew() {
    let mut window = siding(3);
    window.hands.app.library.as_mut().expect("one").goes_away(|| ());
    webs(&mut window, Webs::reread);
    let id = window.ids()[0].clone();
    let pressed = card(&window, "main", 0);
    let stored = window.deck(&id);
    let entry = &stored.entry;
    let mut deck = entry.deck.clone();
    let other = deck.main.iter().position(|c| *c != pressed).expect("another card");
    deck.main.swap(0, other);
    let library = window.hands.app.library.as_deref().expect("one");
    decks::save(library, &id, &entry.name, &deck, stored.extended.as_ref(), &entry.notes, 2).expect("kept");
    slow(&mut window);
    let shown = window.hands.app.held::<Webs>().and_then(|webs| webs.deck(&id)).expect("read before");
    assert_eq!(shown.entry.deck.main[0], pressed, "it is drawn as it was");
    window.click("siding:card:main:0");
    assert_eq!(plan(&window, 3, Turn::First).out, [pressed]);
}

/// B1249: a board stacked for a phone that says the Side Deck is empty has the way to the deck, which is where one is put in.
#[test]
fn an_empty_side_deck_has_the_way_to_its_deck_on_the_builder() {
    let (phone, long) = (Form::Phone { tall: true }, (1080, 6000));
    assert!(!over(phone, long, 2.625, 1).has("siding:builder"), "a Side Deck with cards says nothing of it");
    let mut window = with_no_side(phone, long, 2.625);
    says(&window, "The Side Deck is empty.");
    window.tap("siding:builder");
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Builder);
    assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some(window.ids()[0].as_str()));
}

/// B1311: *Save* on an opponent's name and cards put the matchup's plans back as they were when the window was opened.
#[test]
fn an_opponent_s_name_saved_leaves_the_plans_made_meanwhile() {
    let mut window = siding(1);
    window.click("siding:to:m:m-river");
    window.click("siding:edit");
    says(&window, "Edit opponent");
    let of = kept(&window).by_id(Some("m-river")).cloned().expect("it");
    let plan = SidePlan { note: "Ai's".into(), ..SidePlan::default() };
    let next = kept(&window).with_matchup(of.with_plan(Turn::First, plan));
    let id = window.ids()[0].clone();
    webs(&mut window, |webs, app| webs.save_siding(app, &id, &next)).expect("saved");
    window.click("opponent:done");
    let now = kept(&window).by_id(Some("m-river")).cloned().expect("still there");
    assert_eq!(now.plan(Turn::First).note, "Ai's");
}

/// What the note said last says.
fn noted(window: &Window) -> String {
    let of_a_step = |said: &String| {
        ["Taken back: ", "Done again: ", "Nothing to ", "Changed since"].iter().any(|begins| said.starts_with(begins))
    };
    window.said().into_iter().rfind(of_a_step).unwrap_or_default()
}

fn steps(window: &mut Window, shift: bool) -> String {
    window.hands.dispatch(Input::Key("z", true, shift, false));
    window.hands.lay_out();
    noted(window)
}

/// Ctrl Z on Siding takes back what was done on Siding, a thing at a time and in words, and Ctrl Shift Z does it again. The deck, which is
/// not on the page, keeps what was done to it (B1564).
#[test]
fn ctrl_z_takes_back_what_was_done_on_the_page_and_nothing_of_the_deck() {
    let mut window = siding(1);
    let was = kept(&window);
    // A step of the deck's own, on the builder: its last.
    let ids = window.ids();
    neue_pages::library::step_to(&mut window.hands.app, &ids[0]);
    let gone = window.hands.app.builder.deck.main[39];
    let gone = window.hands.app.builder.cards.by_id(gone).expect("a card").clone();
    assert!(window.hands.app.builder.remove_at(&gone, neue_core::model::deck::DeckSection::Main, 39));
    let deck = window.hands.app.builder.deck.clone();
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
    window.settled();
    let name = |window: &Window, id: CardId| window.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
    window.click("siding:turn:0");
    let before = plan(&window, 1, Turn::First);
    let at = (0..40).find(|at| !before.out.contains(&card(&window, "main", *at))).expect("one not out");
    let out = card(&window, "main", at);
    window.click(&format!("siding:card:main:{at}"));
    let marked = plan(&window, 1, Turn::First);
    assert_eq!(marked.out.len(), before.out.len() + 1);
    window.click("siding:turn:1");
    window.click("siding:why:1");
    for letter in ["T", "h", "e", "y"] {
        window.typed(letter);
    }
    window.key("escape");
    assert!(plan(&window, 1, Turn::Second).note.contains("They"));

    assert_eq!(steps(&mut window, false), "Taken back: the why, going second", "the letters are one thing");
    assert_eq!(
        plan(&window, 1, Turn::Second),
        was.against(None, None).map_or_else(|| plan(&window, 1, Turn::Second), |m| m.second.clone())
    );
    let words = format!("{} out, going first", name(&window, out));
    assert_eq!(steps(&mut window, false), format!("Taken back: {words}"));
    assert_eq!(kept(&window), was, "as it was before any of it");
    assert_eq!(
        window.hands.app.held::<Webs>().expect("webs").editor.turn,
        Turn::First,
        "and the turn is the one changed"
    );
    assert_eq!(steps(&mut window, false), "Nothing to undo on this page.");
    assert_eq!(window.hands.app.builder.deck, deck, "the deck's own step is the builder's to take back");
    assert_eq!(steps(&mut window, true), format!("Done again: {words}"));
    assert_eq!(plan(&window, 1, Turn::First), marked);
    assert_eq!(steps(&mut window, true), "Done again: the why, going second");
    assert_eq!(steps(&mut window, true), "Nothing to redo on this page.");
}

/// What has changed since, by Ai's hand or another device's, is not written over; what is of another matchup stays as well.
#[test]
fn a_step_leaves_what_came_since() {
    let mut window = siding(3);
    window.click("siding:card:main:0");
    let id = window.ids()[0].clone();
    let mut theirs = kept(&window);
    let own = matchup(&window, 3).id;
    theirs.matchups[0].note = "Ai's".into();
    window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &id, &theirs)).expect("kept");
    assert!(steps(&mut window, false).starts_with("Taken back: "), "{}", noted(&window));
    let now = kept(&window);
    assert!(now.by_id(Some(&own)).is_none() && now.matchups[0].note == "Ai's", "{now:?}");
    window.click("siding:card:main:0");
    let mut theirs = kept(&window);
    theirs.matchups.last_mut().expect("one").note = "Ai's".into();
    window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &id, &theirs)).expect("kept");
    assert!(steps(&mut window, false).starts_with("Changed since, so it stays: "), "{}", noted(&window));
    assert_eq!(kept(&window), theirs);
}

// ---- where the pictures are not here ---------------------------------------------------------------------------------

/// B1888: in a hall with no network *Out*, *In* and their plan were grey squares with no name on one. They stand by name while a picture is not
/// to be had, whatever the person chose, and as they chose once it is here.
#[test]
fn a_plan_stands_by_name_while_its_pictures_are_not_to_be_had() {
    let why = "could not be fetched, so the cards stand by name";
    for (form, size, density) in [(Form::Phone { tall: true }, (945, 6000), 2.625), (Form::Desk, (1920, 1080), 1.0)] {
        let mut window = over(form, size, density, 1);
        let moved = plan(&window, 1, Turn::First);
        assert!(moved.sided());
        let name = |window: &Window, id| window.hands.app.builder.cards.by_id(id).expect("known").name.clone();
        let rows = |window: &Window| {
            let all: Vec<String> = moved.out.iter().chain(&moved.into).map(|id| name(window, *id)).collect();
            let presses = window.hands.page.presses();
            let of = |way: &str| presses.iter().filter(|(p, _)| p.name.starts_with(way)).count();
            (all.iter().all(|name| window.says(name)), of("siding:out:0") + of("siding:in:0"))
        };
        let pictures = rows(&window);
        assert_eq!(pictures.1, moved.out.len() + moved.into.len(), "a picture a copy");
        silent(&window, why);
        let faces = std::mem::take(&mut window.hands.app.faces);
        for card in window.hands.app.builder.cards.cards().to_vec() {
            window.hands.app.faces.miss(card.id.0);
        }
        for _ in 0..4 {
            window.settled();
            says(&window, why);
            let (named, pressed) = rows(&window);
            assert!(named && pressed < pictures.1, "{form:?}: {:?}", window.said());
        }
        assert_eq!(window.hands.app.settings().siding_view, "art", "what they chose stays");
        window.hands.app.faces = faces;
        window.settled();
        assert_eq!(rows(&window), pictures);
        silent(&window, why);
    }
}
