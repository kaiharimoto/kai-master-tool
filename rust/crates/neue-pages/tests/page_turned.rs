//! What a page turned costs, by its parts, measured and never held to a number: the page laid out, and all of it painted. It calls nothing
//! that came with painting in part, so that it can be laid on an older commit and run there too.
//! `cargo test --release -p neue-pages --test page_turned -- --ignored --nocapture`.

use neue_pages_common as common;

use std::time::Instant;

use common::window::Window;
use neue_pages::shell::PageId;
use skia_safe::surfaces;

#[test]
#[ignore = "a measurement"]
fn what_a_page_turned_costs() {
    let mut w = Window::desk(PageId::Builder);
    w.hands.app.update_settings(|s| s.foil = "holo".into());
    let ids: Vec<i32> = w.hands.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
    let mut picture = surfaces::raster_n32_premul((168, 246)).expect("a surface");
    picture.canvas().clear(skia_safe::Color::from_rgb(90, 140, 60));
    let picture = picture.image_snapshot();
    for id in ids {
        w.hands.app.faces.put(id, picture.clone());
    }
    let mut surface = surfaces::raster_n32_premul(w.hands.size).expect("a surface");
    let pages = [PageId::Decks, PageId::World, PageId::Shootout, PageId::Mapper, PageId::Builder];
    let mut took = vec![[const { Vec::new() }; 3]; pages.len()];
    for _ in 0..60 {
        for (at, page) in pages.into_iter().enumerate() {
            w.hands.app.faces.lights().paints(surface.canvas());
            let mut lap = Instant::now();
            let mut laps = |of: usize| {
                took[at][of].push(std::mem::replace(&mut lap, Instant::now()).elapsed().as_secs_f64() * 1e3);
            };
            w.go(page);
            laps(0);
            w.hands.lay_out();
            laps(1);
            w.hands.page.paint(surface.canvas());
            laps(2);
            w.hands.app.faces.lights().settle();
        }
    }
    for (page, took) in pages.iter().zip(&mut took) {
        let middle = took.each_mut().map(|of| {
            of.sort_by(f64::total_cmp);
            of[of.len() / 2]
        });
        println!(
            "TURNED {page:?}: gone to {:.2}, laid out once more {:.2}, painted {:.2}",
            middle[0], middle[1], middle[2]
        );
    }
}
