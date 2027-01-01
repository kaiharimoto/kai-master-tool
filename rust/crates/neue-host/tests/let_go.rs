//! What the memory guard lets go of, alone in its process: what Skia keeps is the whole process's.

use std::sync::Arc;

use neue_host::guard::Guard;
use neue_host::health::Memory;
use neue_host::log::Log;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_profile::DataRoot;
use skia_safe::graphics;

#[test]
fn past_the_warning_what_skia_keeps_is_let_go() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    let mut surface = skia_safe::surfaces::raster_n32_premul((1600, 900)).expect("a canvas");
    host.lay_out().expect("a page");
    host.paint(surface.canvas());
    let mut guard = Guard::new(Log::started(root, "one", |_| 0), "1.2.3", "here");
    let memory = |own| Memory { own: Some(own), total: Some(16_384), ..Memory::default() };
    let kept = graphics::font_cache_used();
    assert!(kept > 0, "a page's letters are kept once drawn");
    assert!(!host.guard(&mut guard, &memory(4_095)));
    assert_eq!(graphics::font_cache_used(), kept, "nothing is wrong, and nothing is let go");
    assert!(!host.guard(&mut guard, &memory(4_096)));
    assert!(graphics::font_cache_used() < kept, "{kept} bytes of letters are still held");
}
