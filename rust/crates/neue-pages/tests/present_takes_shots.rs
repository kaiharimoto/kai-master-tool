//! Recording a take against the studio's (`fixtures/ui/takes/`): the bar over a show, the takes and the devices, each shot's whole
//! window and every word of it. Linux only: the references are Linux's text.
#![cfg(target_os = "linux")]

mod common;

use common::compare;
use common::decks::shots_of;

#[test]
fn every_window_drawn_is_as_the_studio_draws_it() {
    let wrong: Vec<String> =
        shots_of("takes").iter().filter(|s| s.name != "rendering").flat_map(compare::window).collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.join("\n"));
}
