//! `OperatorIconsTest`, by name.

use neue_operator::icons::{self, ICONS};

#[test]
fn the_icons_are_the_marks_pngs_at_their_sizes() {
    for (side, png) in ICONS {
        assert_eq!(png[..8], *b"\x89PNG\r\n\x1a\n");
        let read = |at: usize| u32::from_be_bytes([png[at], png[at + 1], png[at + 2], png[at + 3]]);
        assert_eq!((read(16), read(20)), (side, side));
    }
    let sizes: Vec<String> = icons::all().into_iter().flat_map(|i| i.sizes).collect();
    assert_eq!(sizes, ["48x48", "96x96", "192x192", "512x512"]);
}
