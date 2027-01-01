//! The pictures of `docs/help/`, drawn from the app itself: `cargo run -p neue-pages --example help_pictures`, from `rust/`.
//!
//! Each is drawn as its page tells a reader to come to it, press by press, so a step that no longer works stops here and names
//! itself. What moved since the last time is said, and `<target>/help/<name>.png` has the one before beside the one now, for a
//! person to look at. With names after it, those alone are drawn. The cards, decks and names are made up.

use std::fs;
use std::path::{Path, PathBuf};

use neue_pages_common as common;

use common::table::Table;
use common::window::Window;
use neue_core::duel::log::{DuelGame, DuelHeader};
use neue_core::model::deck::Deck;
use neue_pages::builder::Form;
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
use neue_pages::webs;
use neue_specimen::picture::{Picture, distance};
use neue_store::decks;

/// A picture's name, and how it is come to.
type Drawn = (&'static str, fn() -> Picture);

/// The desk of the pictures, which GitHub shows at two thirds.
const DESK: (i32, i32) = (1440, 880);
const PHONE: (i32, i32) = (720, 1600);
const PHONE_DENSITY: f32 = 2.0;
/// The clock of every picture with a day in it.
const NOW: i64 = 1_798_632_000_000;

const PICTURES: [Drawn; 13] = [
    ("import", || {
        let mut w = desk("Lantern Works");
        w.click("action:import");
        part(&mut w, [620, 0, 1440, 180])
    }),
    ("today-imported", || whole(&mut desk("Lantern Works"))),
    ("duel-empty", || whole(&mut table(false).window)),
    ("new-hand", || {
        let mut t = table(false);
        hand(&mut t, "duel:test", 11);
        hand(&mut t, "duel:bar:hand", 12);
        hand(&mut t, "duel:bar:hand", 13);
        t.click("duel:bar:hand:before");
        t.still();
        whole(&mut t.window)
    }),
    ("card-menu", || {
        let mut t = table(false);
        hand(&mut t, "duel:test", 11);
        let uid = t.hand(0)[1];
        t.click_at(t.card(uid), neue_pages::desk::Button::Primary);
        t.still();
        whole(&mut t.window)
    }),
    ("today-new-duel", || {
        let mut t = table(false);
        t.click("duel:bar:new");
        t.click("duel:setup:who:1");
        t.still();
        whole(&mut t.window)
    }),
    ("phone-test-hand", || {
        let mut t = table(true);
        hand(&mut t, "duel:test", 11);
        hand(&mut t, "duel:bar:hand", 12);
        whole(&mut t.window)
    }),
    ("event-plan", || whole(&mut event(Form::Desk, DESK, 1.0))),
    ("phone-event", || whole(&mut event(Form::Phone { tall: true }, PHONE, PHONE_DENSITY))),
    ("event-practice", || {
        let mut w = event(Form::Desk, DESK, 1.0);
        w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Practice);
        w.go(PageId::Prep);
        for press in ["prep:foe:0", "prep:turn:0", "prep:game:0", "prep:result:0"] {
            w.click(press);
        }
        whole(&mut w)
    }),
    ("today-decklist", || {
        let mut w = event(Form::Desk, DESK, 1.0);
        w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Decklist);
        w.go(PageId::Prep);
        for (field, words) in
            [("prep:in:player", "Robin Example"), ("prep:in:game-id", "0412345678"), ("prep:in:country", "Exampleland")]
        {
            writes(&mut w, field, words);
        }
        whole(&mut w)
    }),
    ("siding-new", || {
        let mut w = desk("Lantern Works");
        w.go(PageId::Siding);
        w.click("siding:new");
        w.click("opponent:name");
        w.typed("Made-up Heron");
        whole(&mut w)
    }),
    ("siding-plan", || whole(&mut sided(desk("Lantern Works")))),
];

/// A plan of two cards against somebody new, on the Siding page.
fn sided(mut w: Window) -> Window {
    w.go(PageId::Siding);
    w.click("siding:new");
    w.click("opponent:name");
    w.typed("Heron");
    w.key("enter");
    w.settled();
    for press in ["siding:card:main:0", "siding:card:main:3", "siding:card:side:0", "siding:card:side:3"] {
        w.click(press);
    }
    w
}

/// `words` written in place of what a field says.
fn writes(w: &mut Window, field: &str, words: &str) {
    w.click(field);
    w.hands.dispatch(neue_pages::desk::Input::Key("a", true, false, false));
    w.typed(words);
    w.key("enter");
}

/// The Builder at a desk with a legal deck called `name`, kept.
fn desk(name: &str) -> Window {
    built(Window::bare(Form::Desk, DESK, 1.0), name)
}

fn built(mut w: Window, name: &str) -> Window {
    let state = &mut w.hands.app.builder;
    let ids = |extra: bool| {
        let all = state.cards.cards().iter();
        all.filter(|c| c.is_playable() && c.is_extra_deck() == extra).map(|c| c.id).collect::<Vec<_>>()
    };
    let (main, extra) = (ids(false), ids(true));
    // Monsters, Spells and Traps by turns, and in the Side Deck others of each.
    let turns = |from: usize| main.iter().skip(from).step_by(3).copied().collect::<Vec<_>>();
    let of = |ids: &[_], n: usize| ids.iter().flat_map(|id| [*id; 3]).take(n).collect::<Vec<_>>();
    state.deck = Deck { main: of(&turns(0), 40), extra: of(&extra, 12), side: of(&turns(1), 15) };
    state.name = name.into();
    state.deck_id = Some("d1".into());
    let library = w.hands.app.library.as_deref().expect("a library");
    decks::save(library, "d1", name, &w.hands.app.builder.deck, None, "", 1).expect("kept");
    webs::reread(&mut w.hands.app);
    w.go(PageId::Builder);
    w
}

/// The Duel page with that deck in the Builder.
fn table(phone: bool) -> Table {
    let (form, size, density) =
        if phone { (Form::Phone { tall: true }, PHONE, PHONE_DENSITY) } else { (Form::Desk, DESK, 1.0) };
    Table::over(built(Window::bare(form, size, density), "Lantern Works"))
}

/// A test hand dealt by pressing `press`, and the cards of the one numbered `seed` put in it: a hand is another each time, and a
/// picture is not.
fn hand(t: &mut Table, press: &str, seed: i64) {
    t.pass(50);
    t.click(press);
    t.duels(|d, _| {
        let header = DuelHeader { seed, ..d.game.as_ref().expect("a hand").header.clone() };
        d.game = Some(DuelGame::start(&header, NOW).unwrap_or_else(|why| panic!("{}", why.what)));
    });
    t.still();
}

/// An event written as the page says: its name, its day, its size, and three decks with their shares.
fn event(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = built(Window::bare(form, size, density), "Lantern Works");
    w.hands.app.with(|prep: &mut Prep, _| (prep.clock, prep.tab) = (|| NOW, Tab::Plan));
    w.go(PageId::Prep);
    w.click("prep:new");
    writes(&mut w, "prep:in:name", "Spring Regional");
    w.click("prep:tier:1");
    writes(&mut w, "prep:in:players", "120");
    for (name, share) in [("Heron", "25"), ("Moth", "15"), ("River Clock", "10")] {
        w.click("prep:in:foe");
        w.typed(name);
        w.key("enter");
        w.typed(share);
        w.key("enter");
    }
    w.key("escape");
    w.settled();
    w
}

fn whole(w: &mut Window) -> Picture {
    let (width, height) = w.hands.size;
    part(w, [0, 0, width, height])
}

fn part(w: &mut Window, area: [i32; 4]) -> Picture {
    // Ai's face has its eyes once it has been stepped.
    w.point((w.hands.size.0 as f32 - 2.0, w.hands.size.1 as f32 - 2.0));
    neue_pages::ai::face::hold_still(&mut w.hands.app, false);
    for _ in 0..10 {
        w.hands.clock += 100;
        w.settled();
    }
    let side = |from: i32, to: i32| u32::try_from(to - from).expect("a side");
    Picture::new(side(area[0], area[2]), side(area[1], area[3]), w.cut(area)).expect("its pixels")
}

/// How much of a picture is another than it was, in a thousand; all of it where its size is another.
fn moved(was: &Picture, now: &Picture) -> u32 {
    if (was.width(), was.height()) != (now.width(), now.height()) {
        return 1_000;
    }
    let at = |i: u32| (i % now.width(), i / now.width());
    let all = now.width() * now.height();
    let other = (0..all).filter(|i| distance(was.rgb(at(*i).0, at(*i).1), now.rgb(at(*i).0, at(*i).1)) > 24).count();
    u32::try_from(other as u64 * 1_000 / u64::from(all)).unwrap_or(1_000).max(u32::from(other > 0))
}

/// The one before at the left, the one now at the right.
fn beside(was: &Picture, now: &Picture) -> Picture {
    const GAP: u32 = 16;
    let (width, height) = (was.width() + GAP + now.width(), was.height().max(now.height()));
    let mut both = Picture::new(width, height, vec![255; (width * height * 4) as usize]).expect("its pixels");
    for (from, of) in [(0, was), (was.width() + GAP, now)] {
        for (x, y) in (0..of.height()).flat_map(|y| (0..of.width()).map(move |x| (x, y))) {
            both.set_rgb(from + x, y, of.rgb(x, y));
        }
    }
    both
}

fn write(file: &Path, picture: &Picture) {
    fs::write(file, picture.encode().expect("a PNG")).unwrap_or_else(|why| panic!("{}: {why}", file.display()));
}

fn main() {
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let home = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/help/pictures");
    let target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| PathBuf::from("target"), PathBuf::from).join("help");
    fs::create_dir_all(&target).expect("the folder for what moved");
    let mut same = 0;
    for (name, draw) in PICTURES.iter().filter(|(name, _)| asked.is_empty() || asked.iter().any(|a| a == name)) {
        let (file, now) = (home.join(format!("{name}.png")), draw());
        let was = fs::read(&file).ok().and_then(|bytes| Picture::decode(&bytes).ok());
        let much = was.as_ref().map(|was| moved(was, &now));
        match (&was, much) {
            (Some(_), Some(0)) => same += 1,
            (Some(was), Some(much)) => {
                println!("{name}: {}.{} % moved", much / 10, much % 10);
                write(&target.join(format!("{name}.png")), &beside(was, &now));
                write(&file, &now);
            }
            _ => {
                println!("{name}: new");
                write(&file, &now);
            }
        }
    }
    println!("{same} as they were. What moved, before and now: {}", target.display());
}
