//! The window changed under what is being done in it, as Android changes it: turned, halved by another app beside it, made a small
//! window of its own, folded and unfolded. The activity is never made again for it, so the page is laid out anew with whatever was
//! under way.

use std::path::PathBuf;

use neue_core::ydk::ydk_codec::YdkDocument;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::qr_dialog::QrDialog;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

/// The windows one after another, in dp: a phone, turned, halved upright and lying down; a tablet, halved, a third of it, a small
/// window over others; a phone that folds, shut and open; and back.
const SHAPES: [(u32, u32); 13] = [
    (411, 890),
    (890, 411),
    (411, 440),
    (440, 411),
    (1280, 800),
    (800, 1280),
    (630, 800),
    (420, 800),
    (386, 286),
    (220, 220),
    (344, 882),
    (841, 701),
    (411, 890),
];

fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.app.android = true;
    host
}

/// As `neue-android`'s shell measures it.
fn shaped(host: &mut Host, (width, height): (u32, u32)) {
    const DENSITY: f32 = 2.0;
    let form = Form::of(width as f32, height as f32, true);
    if form != host.app.builder.form {
        host.app.builder.form = form;
        host.invalidate();
    }
    host.set_window(width * 2, height * 2, DENSITY);
    host.lay_out().expect("a page");
    let mut canvas = skia_safe::surfaces::raster_n32_premul((64, 64)).expect("a canvas");
    host.paint(canvas.canvas());
    host.tick();
}

fn seeded() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    (dir, root)
}

#[test]
fn every_page_is_laid_out_in_every_window_with_a_dialog_open_and_without() {
    let (_dir, root) = seeded();
    for page in PageId::ALL {
        let mut host = open(&root);
        shaped(&mut host, SHAPES[0]);
        host.app.go(page, None);
        for dialog in [false, true] {
            if dialog {
                let document = YdkDocument { deck: host.app.builder.deck.clone(), ..YdkDocument::default() };
                host.app.open_dialog(QrDialog::of("Lamps", &document, &[]).expect("its codes"));
            }
            for shape in SHAPES {
                shaped(&mut host, shape);
                assert_eq!(host.app.dialog_open(), dialog, "{page:?} {shape:?}");
            }
        }
    }
}

#[test]
fn a_card_in_the_hand_as_the_window_changes_is_never_lost() {
    let (_dir, root) = seeded();
    for next in SHAPES {
        for ends in [FingerPhase::Up, FingerPhase::Cancelled] {
            let mut host = open(&root);
            shaped(&mut host, SHAPES[0]);
            let deck = host.app.builder.deck.clone();
            let from = host.laid().expect("a page").placed.targets("card:main:");
            let (_, [left, top, right, foot]) = from.first().expect("a card").clone();
            let (x, y) = (f32::midpoint(left, right), f32::midpoint(top, foot));
            let mut finger = |phase, (x, y), time| host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time }));
            finger(FingerPhase::Down, (x, y), 0);
            finger(FingerPhase::Moved, (x + 60.0, y + 8.0), 30);
            finger(FingerPhase::Moved, (x + 120.0, y + 12.0), 60);
            assert!(host.app.builder.carry.is_some(), "it is in the hand");
            shaped(&mut host, next);
            // Where the finger is may be no place at all by now.
            host.dispatch(Input::Finger(Finger {
                id: 0,
                phase: FingerPhase::Moved,
                x: x + 130.0,
                y: y + 14.0,
                time: 90,
            }));
            shaped(&mut host, next);
            host.dispatch(Input::Finger(Finger { id: 0, phase: ends, x: x + 130.0, y: y + 14.0, time: 120 }));
            shaped(&mut host, next);
            assert!(host.app.builder.carry.is_none(), "{next:?} {ends:?}: it is put down");
            let now = &host.app.builder.deck;
            let sorted = |of: &neue_core::model::deck::Deck| {
                let mut all: Vec<_> = of.main.iter().chain(&of.extra).chain(&of.side).map(|c| c.0).collect();
                all.sort_unstable();
                all
            };
            let (had, has) = (sorted(&deck), sorted(now));
            // Let go of outside the deck a card is taken out of it, as on any window: one, and no other.
            assert!(had == has || had.len() == has.len() + 1, "{next:?} {ends:?}: {} to {}", had.len(), has.len());
            if ends == FingerPhase::Cancelled {
                assert_eq!(*now, deck, "{next:?}: taken away by the system, it goes back");
            }
        }
    }
}
