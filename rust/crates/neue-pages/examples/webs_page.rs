//! Draws the Format and Siding pages and the rules a deck is judged by on the made-up scene, one picture a shot of `fixtures/ui/format/shots.json`,
//! `fixtures/ui/siding/shots.json` and `fixtures/ui/rules/shots.json`: `cargo run -p neue-pages --example webs_page -- <folder> [<name> ...]` writes
//! `<folder>/<name>.png`.

use std::fs;
use std::path::Path;

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("webs_page: the folder to write into");
    let out = Path::new(&out);
    let only: Vec<String> = args.collect();
    fs::create_dir_all(out).expect("the folder");
    let shots = ["format", "siding", "rules"].into_iter().flat_map(common::decks::shots_of);
    for shot in shots.filter(|shot| only.is_empty() || only.contains(&shot.name)) {
        let picture = shot.scene().framed.drawn();
        fs::write(out.join(format!("{}.png", shot.name)), picture.encode().expect("a PNG")).expect("written");
        println!("{}", shot.name);
    }
}
