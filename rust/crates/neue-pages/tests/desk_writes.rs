//! `swarmWritesOnDesk`: on a phone, a guide the person's desk writes in a Heavy Swarm campaign is read and not written.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::far_desk::{FarDesk, says};
use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::remote;

const PHONE: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 2400), 2.625);

fn phone() -> Window {
    Window::bare(PHONE.0, PHONE.1, PHONE.2)
}

/// A sync ends, and the window ticks until `writes` is what the phone knows of the deck "d".
fn after_a_sync(w: &mut Window, writes: bool) {
    remote::synced(&mut w.hands.app);
    let since = Instant::now();
    while remote::desk_writes(&w.hands.app, "d") != writes {
        assert!(since.elapsed() < Duration::from_secs(20), "never {writes}");
        remote::owes_a_sync(&mut w.hands.app);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn the_desk_writes_a_book_while_a_campaign_on_its_deck_runs() {
    let mut w = phone();
    assert!(!remote::desk_writes(&w.hands.app, "d"), "no desk");
    let desk = FarDesk::of(&mut w.hands.app);
    assert!(!remote::desk_writes(&w.hands.app, "d"), "nothing said");
    for (deck, state, writes) in
        [("d", "running", true), ("d", "paused", false), ("d", "stopped", false), ("e", "running", false)]
    {
        desk.shows(Some(says(deck, state, 0)));
        assert_eq!(remote::desk_writes(&w.hands.app, "d"), writes, "{deck} {state}");
    }
    // By the line to it, it is believed whenever it was written.
    desk.shows(Some(says("d", "running", 86_400_000)));
    assert!(remote::desk_writes(&w.hands.app, "d"));
}

#[test]
fn with_no_line_to_the_desk_what_sync_brought_is_believed_for_half_an_hour() {
    let mut w = phone();
    let desk = FarDesk::of(&mut w.hands.app);
    desk.writes(Some(says("d", "running", 60_000)));
    after_a_sync(&mut w, true);
    // What the line shows goes before what a sync brought.
    desk.shows(Some(says("d", "paused", 0)));
    assert!(!remote::desk_writes(&w.hands.app, "d"));
    desk.shows(None);
    desk.writes(Some(says("d", "running", 31 * 60_000)));
    after_a_sync(&mut w, false);
    desk.writes(Some(says("d", "running", 29 * 60_000)));
    after_a_sync(&mut w, true);
    // Two syncs, one ending as the other's is read: the last is what is known.
    remote::synced(&mut w.hands.app);
    desk.writes(Some(says("d", "stopped", 0)));
    after_a_sync(&mut w, false);
}
