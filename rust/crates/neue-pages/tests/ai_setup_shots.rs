//! Ai's setup against the studio's (`fixtures/ui/setup/`), a step at a time: the first over the whole window, and one in the
//! panel. Ai's live faces are set aside: they move by themselves. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::compare;
use common::decks::shots_of;

#[test]
fn the_studio_has_drawn_every_shot() {
    let undrawn = shots_of("setup").into_iter().filter(|s| s.studio(&s.name).is_none());
    assert_eq!(undrawn.map(|s| s.name).collect::<Vec<_>>(), Vec::<String>::new());
}

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> = shots_of("setup").iter().flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
