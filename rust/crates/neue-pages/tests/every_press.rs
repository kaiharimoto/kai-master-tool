//! Every target the builder draws answers a press, or says why it does not (the lead's rule, B305).

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::card::CardId;
use neue_pages::builder::{self, Arrangement, Form, Selection};

type Look = (&'static str, Form, (i32, i32), f32);

const LOOKS: &[Look] = &[
    ("desk", Form::Desk, (1920, 2400), 1.0),
    ("a narrow desk", Form::Desk, (1152, 1400), 1.0),
    ("tablet", Form::Tablet, (2560, 3000), 2.0),
    ("phone", Form::Phone { tall: true }, (1080, 2400), 2.625),
    ("phone lying", Form::Phone { tall: false }, (2400, 1080), 2.625),
];

fn over(look: Look, groups: bool, filters: bool) -> Window {
    let (_, form, size, density) = look;
    let mut w = Window::bare(form, size, density);
    let state = &mut w.hands.app.builder;
    state.groups_on = groups;
    state.prefs.filters_open = filters;
    state.prefs.arrangement = Arrangement::Fitted;
    state.deck.side.truncate(9);
    state.deck.main.truncate(39);
    state.selection = Some(Selection::InPool(CardId(900_000_001), 0));
    w.settled();
    w
}

/// What a press on it leaves as it is: the choice made already, and the page on show.
const CHOSEN: &[&str] = &[
    "pool:all",
    "pool:filter:order:0",
    "deck:arrange:fitted",
    "dock:HALF",
    "dock-pane:cards",
    "shell:go:builder",
    "shell:place",
];

/// All that a press may change but the picture.
fn state(w: &Window) -> String {
    let builder = &w.hands.app.builder;
    let filter = std::sync::Arc::as_ptr(&builder.filter);
    let groups = (&builder.groups, builder.groups_on, &builder.likeness);
    format!("{:?} {filter:?} {:?} {groups:?} {}", w.hands.app.settings(), builder.deck, builder.search_focused)
}

#[test]
fn every_target_answers_a_press_or_says_why_it_does_not() {
    let mut silent = Vec::new();
    let mut walked = 0;
    for look in LOOKS {
        // The facets are one panel wherever they stand: a window lying down and one standing up have them out.
        let out = matches!(look.0, "desk" | "phone");
        for (groups, filters) in [(false, false), (true, out)] {
            let first = over(*look, groups, filters);
            let picture = first.picture();
            let presses = first.hands.page.presses();
            let shown = |r: &[f32; 4]| r[2] - r[0] > 2.0 && r[3] - r[1] > 2.0;
            for (press, _) in presses.iter().filter(|(press, r)| shown(r) && !press.holds() && !press.hands) {
                walked += 1;
                if press.off || CHOSEN.contains(&press.name.as_str()) {
                    if press.off && press.reason.is_none() {
                        silent.push(format!("{}: {} is off and does not say why", look.0, press.name));
                    }
                    continue;
                }
                let mut w = over(*look, groups, filters);
                let before = state(&w);
                if look.1 == Form::Desk {
                    w.click(&press.name);
                } else {
                    w.tap(&press.name);
                }
                if press.name.ends_with(":like") {
                    // Looked for on a thread of its own.
                    for _ in 0..400 {
                        if w.hands.app.builder.likeness.is_some() {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        w.settled();
                    }
                }
                if state(&w) == before && w.asked().is_empty() && w.picture() == picture {
                    silent.push(format!("{}, groups {groups}: nothing comes of {}", look.0, press.name));
                }
            }
        }
    }
    assert!(silent.is_empty(), "{}", silent.join("\n"));
    assert!(walked > 300, "{walked} targets");
}

/// What the builder draws as something to press, by the words a person reads, is a target.
#[test]
fn what_reads_as_a_control_is_one() {
    let w = over(LOOKS[0], true, false);
    let presses = w.hands.page.presses();
    let names = |begins: &str| presses.iter().filter(|(press, _)| press.name.starts_with(begins)).count();
    for name in ["pool:filters", "pool:advanced", "pool:hide", "pool:all", "pool:new", "pool:text", "pool:side"] {
        assert!(
            w.has(name) || names(name) > 0,
            "{name}: {:?}",
            presses.iter().map(|(p, _)| &p.name).collect::<Vec<_>>()
        );
    }
    for name in ["deck:groups", "deck:foil", "deck:extra", "deck:side", "action:sets", "inspect:like", "inspect:group"]
    {
        assert!(w.has(name), "{name}: {:?}", presses.iter().map(|(p, _)| &p.name).collect::<Vec<_>>());
    }
    assert_eq!((names("deck:arrange:"), names("inspect:fold:"), names("inspect:copies:")), (3, 3, 4));
}

#[test]
fn a_pane_put_away_is_brought_back_by_its_word_on_the_deck_s_row() {
    for look in LOOKS.iter().filter(|look| !matches!(look.1, Form::Phone { .. })) {
        let mut w = over(("", look.1, (look.2.0.max(1920), look.2.1), look.3), false, false);
        let press = |w: &mut Window, name: &str| {
            if look.1 == Form::Desk {
                w.click(name);
            } else {
                w.tap(name);
            }
            w.settled();
        };
        assert!(!w.has(builder::SHOW_POOL) && !w.has(builder::SHOW_COLUMN), "{}", look.0);
        press(&mut w, builder::HIDE);
        assert!(!w.has("pool:filters") && w.says("Show cards"));
        press(&mut w, builder::SHOW_POOL);
        assert!(w.has("pool:filters") && !w.has(builder::SHOW_POOL), "{}", look.0);
        press(&mut w, neue_pages::inspector::HIDE);
        assert!(w.says("Show card") && !w.has("inspect:like"));
        w.hands.app.builder.groups_on = true;
        w.settled();
        assert!(w.says("Show groups"));
        press(&mut w, builder::SHOW_COLUMN);
        assert!(w.has("inspect:like") && !w.has(builder::SHOW_COLUMN), "{}", look.0);
    }
    // Where the width hid it, it comes out over the deck and goes again.
    let mut w = over(LOOKS[1], false, false);
    w.click(builder::SHOW_POOL);
    w.settled();
    assert!(w.has("pool:filters"), "{:?}", w.said());
    assert!(w.hands.app.builder.prefs.pool_visible && w.hands.app.builder.pool_out);
    w.key("escape");
    w.settled();
    assert!(!w.has("pool:filters") && w.has(builder::SHOW_POOL));
}
