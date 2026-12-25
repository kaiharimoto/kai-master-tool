//! Material's ground in a window: it moves while somebody is there, and *Motion* off, the device's own switch and a window
//! nobody looks at each hold it still.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::Input;

fn material() -> Host {
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let loaded =
        builder::load(&builder::Source::Scene(folder.display().to_string())).unwrap_or_else(|why| panic!("{why}"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), loaded, None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(800, 600, 1.0);
    host.set_focused(true);
    host.app.update_settings(|s| s.look = Some("material".to_string()));
    host.invalidate();
    host.lay_out();
    let info = skia_safe::ImageInfo::new_n32_premul((800, 600), None);
    host.paint(skia_safe::surfaces::raster(&info, None, None).expect("a surface").canvas());
    host.take_redraw();
    host
}

/// How many frames it asks for in 400 ms. A machine that wakes over 330 ms late once can still count one where two are
/// asked for: a false red, never a false green.
fn frames(host: &mut Host) -> usize {
    let end = Instant::now() + Duration::from_millis(400);
    let mut count = 0;
    loop {
        let wakes = host.tick().map_or(end, |at| at.min(end));
        count += usize::from(host.take_redraw());
        std::thread::sleep(wakes.saturating_duration_since(Instant::now()));
        // A moment it named inside this time is given to it, however late a busy machine wakes for it.
        if wakes >= end {
            return count;
        }
    }
}

#[test]
fn the_ground_moves_while_somebody_is_there_and_lets_it() {
    let mut host = material();
    // Over the bar: over the deck its cards would lean, a frame at a time.
    host.dispatch(Input::Moved(400.0, 10.0));
    frames(&mut host);
    let moving = frames(&mut host);
    assert!((2..=7).contains(&moving), "fifteen a second at most: {moving} in 400 ms");
    host.set_focused(false);
    frames(&mut host);
    assert_eq!(frames(&mut host), 0, "nobody looks");
    host.set_focused(true);
    assert!(frames(&mut host) > 0);
    host.keep_still(true);
    frames(&mut host);
    assert_eq!(frames(&mut host), 0, "the device moves nothing");
    host.keep_still(false);
    assert!(frames(&mut host) > 0);
    host.app.update_settings(|s| s.material_motion = false);
    frames(&mut host);
    assert_eq!(frames(&mut host), 0, "Motion is off");
}
