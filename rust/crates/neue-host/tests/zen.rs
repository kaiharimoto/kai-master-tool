//! Deep zen in a window: the screen stays on for it, and a window that is left holds no card.

use std::path::PathBuf;

use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::net::Role;

/// The made-up scene filling a desk's screen, drawn.
fn scene() -> Host {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    host.set_focused(true);
    host.dispatch(Input::Key("f11", false, false, false));
    paint(&mut host);
    host
}

fn paint(host: &mut Host) {
    host.lay_out();
    let info = skia_safe::ImageInfo::new_n32_premul((1600, 900), None);
    host.paint(skia_safe::surfaces::raster(&info, None, None).expect("a surface").canvas());
    host.take_redraw();
}

#[test]
fn deep_zen_keeps_the_screen_on_and_floats_only_while_it_is_looked_at() {
    let mut host = scene();
    assert!(!host.keeps_screen_on() && !host.is_calm());
    host.dispatch(Input::Key("z", false, false, false));
    host.tick();
    assert!(host.app.zen.deep() && host.keeps_screen_on());
    assert!(host.is_calm(), "60 frames a second are enough for it");
    std::thread::sleep(std::time::Duration::from_millis(40));
    host.tick();
    assert!(host.take_redraw(), "a frame, with nothing laid out");
    // Until the deck has come to the middle.
    for _ in 0..28 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        host.tick();
    }
    // A card in the hand as the window is left: it lies where it was, and nothing is asked for from there on.
    let from = (0..900).step_by(10).map(|y| (500.0, y as f32)).find(|at| host.app.zen.layer.pick(*at).is_some());
    let from = from.expect("a card of the deck");
    host.dispatch(Input::Moved(from.0, from.1));
    host.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    host.dispatch(Input::Moved(from.0 - 300.0, from.1));
    assert!(host.app.zen.held() && !host.app.zen.layer.carrying().is_empty());
    host.set_focused(false);
    assert!(!host.app.zen.held() && host.app.zen.layer.carrying().is_empty());
    host.dispatch(Input::Key("escape", false, false, false));
    assert!(!host.is_calm());
    assert!(!host.app.zen.deep() && !host.keeps_screen_on(), "a key ends it, wherever it came from");
}

/// B1340: whatever page is on show, since the other player is at the table all the same.
#[test]
fn a_table_with_another_device_keeps_the_screen_on() {
    let mut host = scene();
    host.app.with(|duels: &mut Duels, _| duels.net.role = Some(Role::Host));
    assert!(host.keeps_screen_on());
    host.app.with(|duels: &mut Duels, _| duels.leave_table());
    assert!(!host.keeps_screen_on());
}
