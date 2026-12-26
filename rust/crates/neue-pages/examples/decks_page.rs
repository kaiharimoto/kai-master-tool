//! Draws the Decks page, what the builder's bar opens and the deck's own picture on the made-up scene, one picture a shot of
//! `fixtures/ui/decks/shots.json`: `cargo run -p neue-pages --example decks_page -- <folder> [<name> ...]` writes
//! `<folder>/<name>.png`, and `<name>-deckshot-picture.png` and `-list.png` for a deck's picture, as the studio names them.

use std::fs;
use std::path::Path;

#[path = "../tests/common/mod.rs"]
mod common;

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("decks_page: the folder to write into");
    let out = Path::new(&out);
    let only: Vec<String> = args.collect();
    fs::create_dir_all(out).expect("the folder");
    for shot in common::decks::shots().iter().filter(|shot| only.is_empty() || only.contains(&shot.name)) {
        if shot.of_the_deck() {
            for (shape, png) in shot.pictures() {
                fs::write(out.join(format!("{}-deckshot-{shape}.png", shot.name)), png).expect("written");
            }
        } else {
            let picture = shot.scene().framed.drawn();
            fs::write(out.join(format!("{}.png", shot.name)), picture.encode().expect("a PNG")).expect("written");
        }
        println!("{}", shot.name);
    }
}
