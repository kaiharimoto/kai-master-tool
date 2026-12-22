//! Material's ground draws `material.js`'s pixels (`MATERIAL.md` §9): every golden case of
//! `docs/neue-ui/material/golden/cases.json`, step by step, the same file Kotlin's `MaterialGoldenTest` reads.

use std::path::Path;

use neue_core::json::{self, Element, Object};
use neue_core::look::material::tables::fnv;
use neue_core::look::material::tile::{Hold, MaterialTile, Window, flat};
use neue_core::stored::documents::default_preferences;

fn object(element: &Element) -> &Object {
    element.as_object().expect("an object")
}

fn number(object: &Object, key: &str) -> f64 {
    object.get(key).and_then(Element::content).and_then(|text| text.parse().ok()).unwrap_or_else(|| panic!("no {key}"))
}

fn holds(case: &Object, key: &str) -> bool {
    case.get(key).and_then(Element::content) == Some("true")
}

fn list<'a>(object: &'a Object, key: &str) -> &'a [Element] {
    match object.get(key) {
        Some(Element::Array(items)) => items,
        _ => &[],
    }
}

/// The canvas of a window of the goldens: `Math.round(W·k)`, whole for every one of them but by a half.
fn window(case: &Object) -> Window {
    let (w, h, k) = (number(case, "W"), number(case, "H"), number(case, "k"));
    let whole = |v: f64| format!("{}", (v + 0.5).floor()).parse().expect("a whole number");
    Window { w, h, k, cw: whole(w * k), ch: whole(h * k) }
}

#[test]
fn every_golden_case_is_drawn_step_by_step() {
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/neue-ui/material/golden/cases.json");
    let index = json::parse(&std::fs::read_to_string(golden).expect("the goldens")).expect("JSON");
    let cases = list(object(&index), "cases");
    assert_eq!(cases.len(), 5);
    for case in cases.iter().map(object) {
        let name = case.get("name").and_then(Element::content).expect("a name");
        let held: Vec<Hold> = list(case, "hold")
            .iter()
            .map(object)
            .map(|r| Hold { x: number(r, "x"), y: number(r, "y"), w: number(r, "w"), h: number(r, "h") })
            .collect();
        // Held and receded once it is built, as the app gives them.
        let mut tile = MaterialTile::new(window(case), default_preferences().material, Vec::new(), false);
        tile.set_holds(&held);
        tile.set_recede(holds(case, "recede"));
        assert_eq!(f64::from(tile.pp).to_bits(), number(case, "pp").to_bits(), "{name}: the tile's pixel");
        let hashes: Vec<&str> = list(case, "hashes").iter().filter_map(Element::content).collect();
        assert_eq!(fnv(tile.step(0.0, 0.0)), hashes[0], "{name}: the first step");
        for (i, input) in list(case, "inputs").iter().map(object).enumerate() {
            let now = number(input, "now");
            if let Some(at) = input.get("ptr").and_then(Element::as_object) {
                let inside = holds(at, "inside");
                tile.pointer((number(at, "x"), number(at, "y")), inside, (number(at, "nx"), number(at, "ny")), now);
            }
            if holds(input, "leave") {
                tile.leave();
            }
            tile.ease(1.0 / 15.0, now);
            assert_eq!(fnv(tile.step(number(input, "dt"), now)), hashes[i + 1], "{name}: step {}", i + 1);
        }
    }
}

/// `MaterialLook.paper` and its receded twin, which the design tokens give the kit as Material's paper and veil.
#[test]
fn the_flat_ground_is_the_looks_paper() {
    let kai = default_preferences().material;
    assert_eq!(flat(&kai, false).to_le_bytes()[3], 255);
    assert_ne!(flat(&kai, false), flat(&kai, true));
}
