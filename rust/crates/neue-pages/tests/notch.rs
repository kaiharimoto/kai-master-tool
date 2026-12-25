//! A notch of the wheel over the pool, the commonest thing done on the builder, lays the page out once: the card that comes under
//! a pointer that stands still is read in that one, and the caption is painted over it.

mod common;

use common::hands::Hands;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::shell::Drawn;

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
