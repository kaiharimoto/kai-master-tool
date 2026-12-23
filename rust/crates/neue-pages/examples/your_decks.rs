//! The builder's bar with a library behind it, as it stands at five widths, and what its title and Decks open:
//! `cargo run -p neue-pages --example your_decks -- <folder>`. Made-up cards and decks only (`docs/improve/your-decks.md`).

use std::fs;
use std::path::Path;

use neue_core::model::deck::{Deck, DeckEntry};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::library::{self, Library};
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};
use skia_safe::{AlphaType, ColorType, EncodedImageFormat, ImageInfo, surfaces};

#[path = "../tests/common/mod.rs"]
mod common;

use common::hands::Hands;

const NOW: i64 = 1_790_000_000_000;
const MINUTE: i64 = 60_000;

/// Made-up decks, and how many minutes ago each was last changed.
const DECKS: [(&str, i64); 10] = [
    ("Lantern Parade", 0),
    ("Marsh Choir", 55),
    ("Tin Orchard", 60 * 26),
    ("Paper Harbour going second", 60 * 24 * 3),
    ("Kettle Guard", 60 * 24 * 5),
    ("Glass Heron", 60 * 24 * 9),
    ("Salt Clock", 60 * 24 * 20),
    ("Old Lantern Parade", 60 * 24 * 40),
    ("Quiet Anchors", 60 * 24 * 60),
    ("Bramble Post", 60 * 24 * 90),
];

fn window(folder: &Path, size: (i32, i32), density: f32) -> Hands {
    let root = DataRoot::open_at(folder).expect("a data folder");
    let db = neue_store::open(&root).expect("the database");
    let mut hands = Hands::new(Form::Desk, size.0, size.1, density);
    let deck = hands.app.builder.deck.clone();
    for (i, (name, ago)) in DECKS.iter().enumerate() {
        let entry = DeckEntry {
            id: format!("d{i}"),
            name: (*name).into(),
            deck: Deck { main: deck.main.clone(), ..Deck::default() },
            created_at: 1,
            updated_at: NOW - ago * MINUTE,
            notes: String::new(),
        };
        decks::put(&db, &StoredDeck { entry, extended: None }).expect("a deck kept");
    }
    hands.app.library = Some(db);
    hands.app.folder = Some(root);
    neue_pages::webs::start(&mut hands.app);
    hands.app.with(|library: &mut Library, _| library.clock = || NOW);
    library::load(&mut hands.app, "d0");
    hands.app.builder.deck = deck;
    hands.app.builder.dirty = false;
    hands.dispatch(Input::Tick);
    hands.lay_out();
    hands
}

fn write(hands: &mut Hands, file: &Path) {
    let info = ImageInfo::new(hands.size, ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    neue_kit::grounds::page(surface.canvas(), hands.kit.colors.paper, None);
    hands.page.paint(surface.canvas());
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a PNG");
    fs::write(file, png.as_bytes()).expect("written");
}

/// A press on what is called `name`; nothing where there is no such thing.
fn press(hands: &mut Hands, name: &str) -> bool {
    let Some(at) = hands.page.press_at(name) else { return false };
    let at = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    hands.dispatch(Input::Moved(at.0, at.1));
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    hands.lay_out();
    true
}

fn main() {
    let out = std::env::args().nth(1).expect("your_decks: the folder to write into");
    let out = Path::new(&out);
    fs::create_dir_all(out).expect("the folder");
    let kept = tempfile::tempdir().expect("a folder");
    for (i, width) in [1920, 1600, 1440, 1280, 1024].into_iter().enumerate() {
        let mut hands = window(&kept.path().join(i.to_string()), (width, 900), 1.0);
        write(&mut hands, &out.join(format!("bar-{width}.png")));
        // The most the bar says: a long name, and a deck with everything still to come.
        let (name, main) = (hands.app.builder.name.clone(), std::mem::take(&mut hands.app.builder.deck.main));
        hands.app.builder.name = "Paper Harbour going second".into();
        hands.lay_out();
        write(&mut hands, &out.join(format!("short-{width}.png")));
        (hands.app.builder.name, hands.app.builder.deck.main) = (name, main);
        hands.lay_out();
        for (does, name) in [("shell:place", "index"), ("action:decks", "decks")] {
            if press(&mut hands, does) {
                write(&mut hands, &out.join(format!("{name}-{width}.png")));
                press(&mut hands, does);
            }
        }
    }
}
