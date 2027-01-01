//! Ai's face on its desktop, which no picture holds.

use neue_pages_common as common;

use common::decks::shots_of;

/// A face is left out of what is compared, for it is alive. That it has eyes is held here: they are the only yellow of it.
#[test]
fn ai_has_eyes_wherever_it_says_what_it_does() {
    let all = shots_of("world");
    let faces: Vec<_> =
        all.iter().filter_map(|s| Some((s, s.face()?))).filter(|(s, _)| s.name.starts_with("status-")).collect();
    assert!(faces.len() > 5, "{} faces", faces.len());
    for (shot, [left, top, right, bottom]) in faces {
        let drawn = shot.scene().framed.drawn();
        let yellow = |x: i32, y: i32| {
            let [r, g, b] = drawn.rgb(x as u32, y as u32);
            r > 200 && g > 190 && b < 130
        };
        let eyes =
            (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y))).filter(|(x, y)| yellow(*x, *y)).count();
        assert!(eyes > 10, "{}: {eyes} of yellow", shot.name);
    }
}
