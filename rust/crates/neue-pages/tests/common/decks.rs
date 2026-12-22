//! The Decks page and what the builder's bar opens, in each of the states the studio shoots (`fixtures/ui/decks/shots.json`),
//! over the builder's made-up scene with its deck saved in a library of its own.

use std::fs;
use std::path::PathBuf;

use neue_core::stored::generated::NeueTheme;
use neue_kit::fonts::Fonts;
use neue_pages::art_crop::ArtCrop;
use neue_pages::builder::{Arrangement, Form};
use neue_pages::deck_files::{self, Format, Which};
use neue_pages::desk::Input;
use neue_pages::faces::whole;
use neue_pages::library;
use neue_pages::menus;
use neue_pages::shell::{Drawn, PageId, Shell};
use neue_pages::shot::{self, Model, Style};
use neue_pages::versions::Versions;
use neue_profile::DataRoot;
use neue_specimen::picture::Picture;
use tempfile::TempDir;

use super::frame::Framed;

/// The day the pictures are said to be of; the studio's say the day they are shot.
pub const DAY: i64 = 1_797_300_000_000;

/// One shot: what the studio is asked for, read from the list itself so the two cannot part.
pub struct Shot {
    pub name: String,
    pub args: Vec<String>,
}

/// The window in a shot's state, and the folder its library is in.
pub struct Scene {
    pub framed: Framed,
    _dir: TempDir,
}

pub fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/decks")
}

/// Every shot, in the list's order.
pub fn shots() -> Vec<Shot> {
    let list = fs::read_to_string(folder().join("shots.json")).expect("the list");
    let list: serde_json::Value = serde_json::from_str(&list).expect("a list");
    let words = |v: &serde_json::Value| v.as_str().expect("words").to_string();
    let one = |shot: &serde_json::Value| Shot {
        name: words(&shot["name"]),
        args: shot["args"].as_array().expect("arguments").iter().map(words).collect(),
    };
    list.as_array().expect("a list").iter().map(one).collect()
}

impl Shot {
    /// What `--name=` says, if it is said.
    pub fn arg(&self, name: &str) -> Option<&str> {
        self.args.iter().find_map(|arg| arg.strip_prefix("--")?.strip_prefix(name)?.strip_prefix('='))
    }

    fn says(&self, name: &str, value: &str) -> bool {
        self.arg(name) == Some(value)
    }

    fn number(&self, name: &str, or: f32) -> f32 {
        self.arg(name).map_or(or, |v| v.parse().expect("a number"))
    }

    /// Whether what is judged is the picture of the deck, in both its shapes, and not the window.
    pub fn of_the_deck(&self) -> bool {
        self.arg("deckshot").is_some()
    }

    /// The only parts of the window that are judged, when it is not the whole of it. Behind a dialog on an upright phone
    /// stands the phone's builder, whose dock is not the studio's yet (R7.11), and the dialogs are as wide as the window.
    /// zlib is the platform's, so a code's modules are not the studio's: what is above and below it is judged.
    pub fn parts(&self) -> Option<Vec<[i32; 4]>> {
        match self.name.as_str() {
            "qr-phone" => Some(vec![[0, 454, 1080, 780], [0, 1600, 1080, 1946]]),
            "crop-phone" => Some(vec![[0, 95, 1080, 2305]]),
            _ => None,
        }
    }

    /// The window in the shot's state.
    pub fn scene(&self) -> Scene {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let size = (self.number("width", 1920.0) as i32, self.number("height", 1080.0) as i32);
        let density = self.number("density", 1.0);
        let mut app = super::scene();
        app.builder.form = Form::of(size.0 as f32 / density, size.1 as f32 / density, self.says("touch", "true"));
        app.version = "studio".to_string();
        app.library = Some(neue_store::open(&root).expect("the database"));
        app.folder = Some(root);
        let mut framed = Framed { app, shell: Shell::new(), size, density };
        drop(framed.lay_out());
        framed.app.update_settings(|s| {
            s.foil = "off".to_string();
            if self.says("theme", "ink") || self.says("look", "material") {
                s.theme = NeueTheme::Ink;
            }
            if self.says("look", "material") {
                (s.look, s.material_motion) = (Some("material".to_string()), false);
            }
        });
        if self.says("save", "true") {
            library::save_builder(&mut framed.app).expect("the deck is saved");
            let id = framed.app.builder.deck_id.clone().expect("a deck of the library's");
            let main = framed.app.builder.deck.main.clone();
            let covers =
                self.arg("covers").map(|at| at.split(',').map(|at| main[at.parse::<usize>().expect("a place")].0));
            library::set_covers(&mut framed.app, &id, covers.map(Iterator::collect));
            framed.app.update_settings(|s| s.default_deck_id = Some(id));
            // The studio says so, and what is opened over the page comes once the note has gone.
            framed.app.builder.toast = None;
            if self.arg("open").is_none() {
                framed.app.builder.say("Saved \"deck\".");
            }
        }
        if self.says("page", "decks") {
            framed.app.go(PageId::Decks, None);
            framed.dispatch(Input::Tick);
        }
        self.set(&mut framed);
        settle(&mut framed);
        Scene { framed, _dir: dir }
    }

    /// What stands over the page, or how the deck stands on it.
    fn set(&self, framed: &mut Framed) {
        let (width, height) = (framed.size.0 as f32, framed.size.1 as f32);
        let app = &mut framed.app;
        match self.arg("open") {
            Some("versions") => {
                let id = app.builder.deck_id.clone().expect("a saved deck");
                let dialog = Versions::open(app, &id, &app.builder.name);
                app.open_dialog(dialog);
            }
            Some("qr") => deck_files::export(app, &Which::Builder, Format::Qr),
            Some("menu") => {
                let at = (width * 0.45, height * 0.3);
                app.menu = Some(deck_files::export_menu(app, &Which::Builder, &Which::Builder, at));
            }
            _ => {}
        }
        if self.says("history", "true") {
            let of = |id| app.builder.cards.by_id(id).cloned().expect("a card");
            let (first, side) = (of(app.builder.deck.main[0]), of(app.builder.deck.side[0]));
            app.builder.add_card(&first, neue_core::model::deck::DeckSection::Main);
            app.builder.remove_at(&side, neue_core::model::deck::DeckSection::Side, 0);
            // Auto save has written the deck by the time the menu is open.
            app.builder.dirty = false;
            app.menu = Some(menus::history_menu(app, (width * 0.5, 48.0)));
        }
        if let Some(at) = self.arg("crop") {
            let id = app.builder.deck.main[at.parse::<usize>().expect("a place")];
            let card = app.builder.cards.by_id(id).cloned().expect("a card");
            let picture = self.arg("crop-picture").map(|file| {
                let file = file.replace("<repo>", concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
                fs::read(file).expect("the picture")
            });
            // The made-up cards have no original to fetch, in the studio as here.
            ArtCrop::open(app, &card, picture);
            app.faces.fail(whole(id.0));
        }
        if self.says("groups", "true") {
            app.builder.groups_on = true;
            app.builder.prefs.arrangement =
                if self.says("arrange", "as_is") { Arrangement::AsIs } else { Arrangement::Fitted };
        }
    }

    /// The deck's own picture in each of its shapes, by the end of its file's name.
    pub fn pictures(&self) -> Vec<(&'static str, Vec<u8>)> {
        let scene = self.scene();
        let fonts = Fonts::new().expect("the fonts");
        let drawn = |(name, style)| {
            let model = Model { style, ..Model::of(&scene.framed.app, DAY) };
            let (png, missing) = shot::draw(&fonts, &model, &scene.framed.app.faces).expect("a picture");
            assert_eq!(missing, 0, "every card has its picture");
            (name, png)
        };
        [("picture", Style::Picture), ("list", Style::List)].map(drawn).into()
    }
}

/// The window laid out until nothing of it asks to be laid out again, as its first frames settle it.
fn settle(framed: &mut Framed) {
    for _ in 0..3 {
        let placed = framed.lay_out();
        let drawn = Drawn { placed: &placed, size: framed.size, density: framed.density };
        framed.shell.settle(&mut framed.app, &drawn);
    }
}

/// The studio's picture of `name`, once the lead has drawn it.
pub fn studio(name: &str) -> Option<Picture> {
    let png = fs::read(folder().join(format!("{name}.png"))).ok()?;
    Some(Picture::decode(&png).expect("a picture"))
}
