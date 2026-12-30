//! A notch of the wheel over the pool, the commonest thing done on the builder, lays the page out once: the card that comes under
//! a pointer that stands still is read in that one, and the caption is painted over it.

use neue_pages_common as common;

use std::sync::OnceLock;

use common::frame::Framed;
use common::hands::Hands;
use neue_kit::kit::Kit;
use neue_kit::layout::Placed;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::shell::{Drawn, SETTLES};
use neue_pages::world::Worlds;

/// Whether the page is asked for once more after `input` and the page it leads to, and how many cards were read on the way.
fn again(hands: &mut Hands, input: Input<'_>) -> bool {
    let size = hands.size;
    let outcome = {
        let drawn = Drawn { placed: &hands.page, size, density: hands.kit.density };
        hands.shell.input(&mut hands.app, &drawn, input, hands.clock)
    };
    if !outcome.redraw {
        return false;
    }
    let mut page = hands.shell.lay_out(&hands.kit, &hands.app, size.0, size.1);
    let drawn = Drawn { placed: &page, size, density: hands.kit.density };
    let asked = hands.shell.settle(&mut hands.app, &drawn);
    // And it is the page laid out afresh, pixel for pixel, with the caption where it belongs.
    hands.lay_out();
    let once = common::window::painted(size, |canvas| page.paint(canvas));
    let afresh = common::window::painted(size, |canvas| hands.page.paint(canvas));
    assert!(asked || once == afresh, "it is drawn as it is afresh");
    asked
}

#[test]
fn a_notch_over_the_pool_lays_the_page_out_once() {
    for (width, height, density) in [(1920, 1080, 1.0), (2560, 1440, 1.25)] {
        let mut hands = Hands::new(Form::Desk, width, height, density);
        let pool = hands.page.targets("wheel:pool").first().expect("the pool").1;
        let (mut read, mut turns) = (Vec::new(), 0);
        // Over cards, the gaps round them and the grid's own edges.
        for across in [0.01, 0.2, 0.5, 0.8, 0.999] {
            for down in [0.01, 0.4, 0.97] {
                let at = (pool[0] + (pool[2] - pool[0]) * across, pool[1] + (pool[3] - pool[1]) * down);
                hands.dispatch(Input::Moved(at.0, at.1));
                for notches in [1.0, 1.0, 1.0, -1.0, -1.0, -1.0] {
                    let before = hands.app.builder.pool_scroll;
                    let wheel = Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 };
                    let asked = again(&mut hands, Input::Wheel(wheel));
                    let now = hands.app.builder.hovered;
                    assert!(!asked, "{notches} at {at:?} of {width}, over {now:?}");
                    turns += i32::from(before != hands.app.builder.pool_scroll);
                    if !read.contains(&now) {
                        read.push(now);
                    }
                }
            }
        }
        assert!(turns > 40 && read.len() > 5, "{turns} turned it, over {} cards", read.len());
    }
}

/// The page laid out until nothing more is asked, as the window lays it out.
fn laid(framed: &mut Framed, kit: &Kit) -> Placed {
    let size = framed.size;
    let mut placed = framed.shell.lay_out(kit, &framed.app, size.0, size.1);
    for _ in 0..SETTLES {
        let drawn = Drawn { placed: &placed, size, density: kit.density };
        if !framed.shell.settle(&mut framed.app, &drawn) {
            break;
        }
        placed = framed.shell.lay_out(kit, &framed.app, size.0, size.1);
    }
    placed
}

/// The wall's clock, stopped where it was first looked at.
fn stood() -> i64 {
    static AT: OnceLock<i64> = OnceLock::new();
    *AT.get_or_init(neue_pages::library::now)
}

/// Where a move of the pointer asks for no layout, the page is the one it was: what stands over it alone is drawn anew.
#[test]
fn a_move_that_lays_nothing_out_leaves_the_page_as_it_would_be_laid_out() {
    let states = [
        ("ai", "scores"),
        ("building", "view"),
        ("building", "view-material"),
        ("decks", "decks"),
        ("duel", "chain"),
        ("effects", "pane-dark"),
        ("format", "matchups"),
        ("frame", "pinned"),
        ("mapper", "compare"),
        ("prep", "drills"),
        ("present", "camera"),
        ("reader", "at-cells"),
        ("rules", "genesys"),
        ("settings", "display"),
        ("setup", "name-dark"),
        ("shootout", "hands"),
        ("siding", "siding"),
        ("world", "launcher"),
    ];
    let (mut spared, mut tried) = (0, 0);
    for (page, name) in states {
        let shots = common::decks::shots_of(page);
        let shot = shots.iter().find(|shot| shot.name == name).or(shots.first()).expect("a state");
        let mut framed = shot.scene().framed;
        // Ai's face looks at the pointer by itself, a step at a time.
        neue_pages::ai::face::hold_still(&mut framed.app, true);
        // The World's taskbar says the time, and a minute that turns between two moves is no move's doing.
        if page == "world" {
            framed.app.with(|worlds: &mut Worlds, _| (worlds.clock, worlds.desk.clock) = (stood, stood));
        }
        let (size, kit) = (framed.size, framed.kit());
        let mut placed = laid(&mut framed, &kit);
        let mut shown = common::window::painted(size, |canvas| placed.paint(canvas));
        for i in 0..24 {
            let at = (size.0 as f32 * (0.03 + 0.04 * i as f32), size.1 as f32 * (0.1 + (i * 7 % 24) as f32 * 0.036));
            let drawn = Drawn { placed: &placed, size, density: kit.density };
            let time = 1_000_000 + i64::from(i) * 400;
            let outcome = framed.shell.input(&mut framed.app, &drawn, Input::Moved(at.0, at.1), time);
            let lit = framed.app.faces.lights().take_repaint();
            if outcome.redraw || lit {
                placed = laid(&mut framed, &kit);
                shown = common::window::painted(size, |canvas| placed.paint(canvas));
                continue;
            }
            tried += 1;
            spared += i32::from(outcome.repaint);
            let mut afresh = framed.shell.lay_out(&kit, &framed.app, size.0, size.1);
            let afresh = common::window::painted(size, |canvas| afresh.paint(canvas));
            assert!(shown == afresh, "{page}/{}, the pointer at {at:?}: {outcome:?}", shot.name);
        }
    }
    assert!(spared > 30, "{spared} layouts spared of {tried} moves");
}
