//! The kit's own page laid out where the studio laid it out: every element of `fixtures/ui/kit/bounds.json` at the same
//! pixels (`docs/rust/R3.md`). Layout only; the pixels are judged by the page's example in CI.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::kit_page::page;
use neue_kit::layout::{Constraints, measure};
use neue_kit::tokens::{Look, tokens};

#[test]
fn every_element_stands_where_the_studio_laid_it_out() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/kit/bounds.json");
    let reference: BTreeMap<String, [f32; 4]> =
        serde_json::from_str(&fs::read_to_string(file).expect("the studio's bounds")).expect("JSON");
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
    let placed = measure(&page(&kit), Constraints::fixed(1920, 1080));
    let mut named = Vec::new();
    placed.named(&mut named);
    let ours: BTreeMap<String, [i32; 4]> =
        named.into_iter().map(|(name, r)| (name, [r.x, r.y, r.x + r.width, r.y + r.height])).collect();
    let mut wrong = Vec::new();
    for (name, theirs) in &reference {
        // The studio lays out in whole pixels at density 1; a fraction would itself be a difference.
        if theirs.iter().any(|v| v.fract() != 0.0) {
            wrong.push(format!("{name}: the studio's bounds {theirs:?} are not whole pixels"));
            continue;
        }
        let theirs = theirs.map(|v| v as i32);
        match ours.get(name) {
            None => wrong.push(format!("{name}: not on the page")),
            Some(mine) if *mine != theirs => wrong.push(format!("{name}: {mine:?}, and the studio's {theirs:?}")),
            Some(_) => {}
        }
    }
    for name in ours.keys().filter(|name| !reference.contains_key(*name)) {
        wrong.push(format!("{name}: not the studio's"));
    }
    assert!(wrong.is_empty(), "{} of {} elements differ:\n  {}", wrong.len(), reference.len(), wrong.join("\n  "));
}
