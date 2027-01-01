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

/// How many frames it asks for in 400 ms, a late wake left out of them: of one wait no more counts than was asked for, or than the
/// ground's own step, a fifteenth of a second. A busy machine then takes none of its frames away, and gives it none.
fn frames(host: &mut Host) -> usize {
    let (whole, step) = (Duration::from_millis(400), Duration::from_secs(1) / 15);
    let (mut waited, mut count) = (Duration::ZERO, 0);
    while waited < whole {
        let next = host.tick();
        count += usize::from(host.take_redraw());
        let (began, left) = (Instant::now(), whole.saturating_sub(waited));
        let wait = next.map_or(left, |at| at.saturating_duration_since(began).min(left));
        std::thread::sleep(wait.max(Duration::from_millis(1)));
        waited += began.elapsed().min(wait.max(step));
    }
    count
}

/// Whether the ground comes to rest. A step that was under way as it was told to is shown once it is done, however long a busy machine is at
/// it, and it alone: of a ground that moves each of these three looks would bring some.
fn rests(host: &mut Host) -> bool {
    frames(host);
    (0..3).map(|_| frames(host)).sum::<usize>() <= 1
}

/// Until the ground's thread has made its first step, however long it takes to begin.
fn begins(host: &mut Host) {
    let given_up = Instant::now() + Duration::from_mins(3);
    loop {
        host.tick();
        if host.take_redraw() {
            return;
        }
        assert!(Instant::now() < given_up, "the ground never moves");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn the_ground_moves_while_somebody_is_there_and_lets_it() {
    let mut host = material();
    // Over the bar: over the deck its cards would lean, a frame at a time.
    host.dispatch(Input::Moved(400.0, 10.0));
    frames(&mut host);
    begins(&mut host);
    let moving = frames(&mut host);
    assert!((2..=7).contains(&moving), "fifteen a second at most: {moving} in 400 ms");
    host.set_focused(false);
    assert!(rests(&mut host), "nobody looks");
    host.set_focused(true);
    assert!(frames(&mut host) > 0);
    host.keep_still(true);
    assert!(rests(&mut host), "the device moves nothing");
    host.keep_still(false);
    assert!(frames(&mut host) > 0);
    host.app.update_settings(|s| s.material_motion = false);
    assert!(rests(&mut host), "Motion is off");
}
