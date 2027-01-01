//! The pictures of `docs/help/`, drawn from the app itself: `cargo run -p neue-pages --example help_pictures`, from `rust/`.
//!
//! Each is drawn as its page tells a reader to come to it, press by press, so a step that no longer works stops here and names
//! itself. What moved since the last time is said, and `<target>/help/<name>.png` has the one before beside the one now, for a
//! person to look at. With names after it, those alone are drawn. The cards, decks and names are made up.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use neue_pages_common as common;

use common::browser;
use common::table::Table;
use common::window::Window;
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::ai::report::book::guide_book;
use neue_core::duel::log::{DuelGame, DuelHeader};
use neue_core::kotlinx::constant;
use neue_core::model::card::BanStatus;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::ai::{AiState, hands};
use neue_pages::builder::{Form, SEARCH};
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::prep::{Prep, Tab};
use neue_pages::reader::{page as reader, shelf};
use neue_pages::shell::PageId;
use neue_pages::site::{self, Reach};
use neue_pages::{backups, start, sync, webs};
use neue_specimen::picture::{Picture, distance};
use neue_store::decks;
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

/// A picture's name, and how it is come to.
type Drawn = (&'static str, fn() -> Picture);

/// The desk of the pictures, which GitHub shows at two thirds.
const DESK: (i32, i32) = (1440, 880);
const PHONE: (i32, i32) = (720, 1600);
const PHONE_DENSITY: f32 = 2.0;
/// The wheel turned once, down the page.
const DOWN: Wheel = Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
/// When the deck of the pictures was last changed.
const CHANGED: i64 = 1_780_300_800_000;
/// The clock of every picture with a day in it.
const NOW: i64 = 1_798_632_000_000;

/// The version of the app in them.
const VERSION: &str = "2.0.0";

const PICTURES: [Drawn; 45] = [
    ("nothing-builder", || part(&mut empty(Form::Desk, DESK, 1.0), [0, 0, 1440, 700])),
    ("nothing-first-card", || {
        let mut w = empty(Form::Desk, DESK, 1.0);
        w.click(SEARCH);
        w.typed("lantern");
        w.until("it is found", |w| found(w).is_some() && w.hands.page.whole("card:pool:3").is_none());
        for _ in 0..3 {
            let at = found(&w).expect("the card");
            w.click_at(at, Button::Secondary);
        }
        part(&mut w, [0, 0, 1080, 420])
    }),
    ("nothing-legal", || part(&mut desk("My first deck"), [0, 0, 1440, 700])),
    ("nothing-turn", || {
        let mut t = table(false);
        hand(&mut t, "duel:test", 11);
        t.zone_card();
        t.click("duel:phase:end");
        t.still();
        whole(&mut t.window)
    }),
    ("nothing-decks", || {
        let mut w = desk("My first deck");
        w.go(PageId::Decks);
        part(&mut w, [0, 0, 1440, 260])
    }),
    ("nothing-phone-add", || {
        let mut searched = empty(POCKET, IN_POCKET, 1.0);
        searched.click("dock:FULL");
        searched.settled();
        searched.click(SEARCH);
        searched.typed("lantern");
        searched.until("it is found", |w| found(w).is_some() && w.hands.page.whole("card:pool:3").is_none());
        let lantern = searched.hands.app.builder.cards.cards()[0].id;
        searched.hands.app.builder.deck.main = vec![lantern; 3];
        searched.settled();
        let mut full = built(Window::bare(POCKET, IN_POCKET, 1.0), "Untitled Deck");
        full.click("dock:FULL");
        let mut named = built(Window::bare(POCKET, IN_POCKET, 1.0), "My first deck");
        named.click("dock:PEEK");
        together(&[whole(&mut searched), whole(&mut full), whole(&mut named)])
    }),
    ("nothing-phone-check", || {
        let mut w = empty(POCKET, IN_POCKET, 1.0);
        let state = &mut w.hands.app.builder;
        // The last of these is forbidden.
        let mut cards = state.cards.cards().to_vec();
        let mut ids = Vec::new();
        for card in cards.iter_mut().filter(|c| c.is_playable() && !c.is_extra_deck()).take(3) {
            ids.push(card.id);
            card.tcg_ban_status = if ids.len() == 3 { BanStatus::Forbidden } else { card.tcg_ban_status };
        }
        state.cards = Arc::new(CardIndex::build(cards));
        state.deck.main = ids.into_iter().flat_map(|id| [id; 3]).collect();
        w.go(PageId::Builder);
        w.click("dock:PEEK");
        let deck = whole(&mut w);
        w.click("action:legality");
        together(&[deck, whole(&mut w)])
    }),
    ("nothing-phone-play", || {
        let pocket = || Table::over(built(Window::bare(POCKET, IN_POCKET, 1.0), "My first deck"));
        let mut before = pocket();
        let mut card = pocket();
        hand(&mut card, "duel:test", 11);
        let uid = card.hand(0)[1];
        card.tap_at(card.card(uid));
        card.pass(1_000);
        let mut next = pocket();
        hand(&mut next, "duel:test", 11);
        next.zone_card();
        next.tap("duel:phase:end");
        next.still();
        together(&[whole(&mut before.window), whole(&mut card.window), whole(&mut next.window)])
    }),
    ("nothing-phone-chain", || {
        let mut t = table(true);
        hand(&mut t, "duel:test", 11);
        let uid = t.held(0, false, 0);
        t.tap_at(t.card(uid));
        t.pass(1_000);
        let activate = t.verb("Activate");
        t.tap(&activate);
        t.still();
        let [left, top, right, bottom] = t.felt().map(|side| side as i32);
        part(&mut t.window, [left, top, right, bottom])
    }),
    ("nothing-phone-decks", || {
        let mut w = built(Window::bare(Form::Phone { tall: true }, PHONE, PHONE_DENSITY), "My first deck");
        w.go(PageId::Decks);
        part(&mut w, [0, 0, 720, 760])
    }),
    ("phone-siding", || {
        let mut w = sided(built(Window::bare(Form::Phone { tall: true }, PHONE, PHONE_DENSITY), "Lantern Works"));
        w.point((360.0, 900.0));
        for _ in 0..8 {
            w.hands.dispatch(Input::Wheel(DOWN));
            w.settled();
        }
        for press in ["siding:card:main:0", "siding:card:side:0"] {
            w.tap(press);
        }
        whole(&mut w)
    }),
    ("today-attack", || {
        let mut t = table(false).begun();
        t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
        let mine = t.zone_card();
        t.played("bp");
        t.duels(|d, app| {
            d.attacking = Some(mine);
            assert!(d.attack(app, None));
        });
        t.still();
        whole(&mut t.window)
    }),
    ("today-setup", || whole(&mut welcome())),
    ("today-play", || {
        let mut w = welcome();
        w.click("start:next");
        whole(&mut w)
    }),
    ("pages", || {
        let mut w = desk("Lantern Works");
        w.click("shell:place");
        part(&mut w, [0, 0, 960, 589])
    }),
    ("site-settings", || {
        let mut w = sited(guided(Form::Desk, DESK, 1.0));
        part(&mut w, [0, 0, 1440, 640])
    }),
    ("site-publish", || {
        let mut w = sited(guided(Form::Desk, DESK, 1.0));
        site::ask(&mut w.hands.app, "d1");
        for _ in 0..12_000 {
            site::follow(&mut w.hands.app);
            w.settled();
            if w.why_not("site:publish").is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        part(&mut w, [380, 240, 1060, 640])
    }),
    ("guide-none", || {
        let mut w = desk("Lantern Works");
        reader::open(&mut w.hands.app, Some("d1"));
        w.settled();
        part(&mut w, [0, 0, 1440, 640])
    }),
    ("guide-read", || whole(&mut guided(Form::Desk, DESK, 1.0))),
    ("guide-edit", || {
        let mut w = guided(Form::Desk, DESK, 1.0);
        w.click("reader:edit");
        w.click("reader:words:what/does/1/0");
        part(&mut w, [300, 180, 1140, 700])
    }),
    ("guide-add", || {
        let mut w = guided(Form::Desk, DESK, 1.0);
        w.click("reader:edit");
        w.point((700.0, 600.0));
        for _ in 0..4 {
            w.hands.dispatch(Input::Wheel(Wheel {
                notches: 1.0,
                shift: false,
                system: WheelSystem::Linux,
                lines: 3.0,
            }));
            w.settled();
        }
        part(&mut w, [300, 0, 1440, 640])
    }),
    ("guide-note", || {
        let mut w = guided(Form::Desk, DESK, 1.0);
        let marks = w.hands.page.whole("reader:marks:what/does/1").expect("the marks' room");
        w.point((marks[0] + 40.0, marks[1] + 6.0));
        w.click("reader:note:what/does/1");
        w.typed("Get the sleeves back from Sam");
        part(&mut w, [300, 360, 1140, 860])
    }),
    ("guide-share", || {
        let mut w = guided(Form::Desk, DESK, 1.0);
        w.click("reader:share");
        part(&mut w, [380, 200, 1060, 720])
    }),
    ("phone-guide", || whole(&mut guided(Form::Phone { tall: true }, PHONE, PHONE_DENSITY))),
    ("ai-who", || part(&mut setting_up(SetupStep::Name, None), [0, 0, 1440, 580])),
    ("ai-google", || part(&mut setting_up(SetupStep::Key, Some("gemini")), [0, 0, 1440, 560])),
    ("ai-change", || whole(&mut asked(Form::Desk, DESK, 1.0))),
    ("phone-ai", || whole(&mut asked(Form::Phone { tall: true }, PHONE, PHONE_DENSITY))),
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
        t.click_at(t.card(uid), Button::Primary);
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
    ("today-restore", || {
        let mut w = desk("Lantern Works");
        for name in ["River Clock", "Kettle and Hinge"] {
            w.keep(name, name, &[0, 1, 2], None);
        }
        let mut w = settings(w, SettingsTopic::Backups);
        (w.hands.app.zone, w.hands.app.version) = (|_| 0, VERSION.into());
        // One of each: of its own accord a week ago, and by hand now.
        for (clock, press) in [((|| NOW - 7 * 86_400_000) as fn() -> i64, None), (|| NOW, Some("settings:backup"))] {
            backups::at_once(&mut w.hands.app, clock);
            match press {
                Some(press) => w.click(press),
                None => backups::opened(&mut w.hands.app),
            }
            w.settled();
        }
        w.click("settings:backup:restore");
        part(&mut w, [0, 0, 1440, 640])
    }),
    ("today-sync", || {
        let shared = std::env::temp_dir().join(format!("neue-help-{}", std::process::id()));
        fs::create_dir_all(&shared).expect("the folder both sync with");
        let mut devices = [("Desk", "Lantern Works"), ("Laptop", "Untitled Deck")].map(|(called, deck)| {
            let mut w = if called == "Desk" { desk(deck) } else { empty(Form::Desk, DESK, 1.0) };
            (w.hands.app.device, w.hands.app.zone, w.hands.app.version) = (called.into(), |_| 0, VERSION.into());
            sync::timed(&mut w.hands.app, || NOW);
            let secrets = Secrets::new(w.hands.app.folder.clone().expect("a folder"), None);
            sync::reached_by(&mut w.hands.app, Arc::new(Shared), secrets);
            sync::folder_chosen(&mut w.hands.app, shared.to_str().expect("its name"));
            while sync::running(&w.hands.app) {
                sync::follow(&mut w.hands.app);
                std::thread::sleep(Duration::from_millis(2));
            }
            settings(w, SettingsTopic::Sync)
        });
        fs::remove_dir_all(&shared).expect("taken away");
        part(&mut devices[1], [0, 0, 1440, 480])
    }),
    ("today-lounge-friend", || {
        let (mut t, door) = browser::opened();
        let mut b = browser::come_in(&mut t, &door, (Form::Desk, DESK, 1.0));
        for (press, words) in [("lounge:name", "Sam's table"), ("lounge:make", ""), ("lounge:sit:0", "")] {
            t.click(press);
            t.window.hands.dispatch(Input::Typed(words));
            b.runs(&mut t);
        }
        seen(b, [0, 0, 1440, 420])
    }),
    ("today-lounge-table", || {
        let (mut t, _door, mut b, host) = browser::dealt((Form::Desk, DESK, 1.0));
        // Its door hands out no pictures.
        b.hands.app.faces = common::scene().faces;
        browser::roll(&mut t, &mut b, &host);
        for line in ["mp1", "s h1 m3"] {
            b.hands.app.with(|d: &mut Duels, app| assert!(d.run_line(app, line).ok(), "{line}"));
            b.runs(&mut t);
        }
        seen(b, [0, 0, 1440, 880])
    }),
    ("siding-plan", || whole(&mut sided(desk("Lantern Works")))),
];

/// A phone as small as they are, three of which stand beside each other in one picture.
const POCKET: Form = Form::Phone { tall: true };
const IN_POCKET: (i32, i32) = (360, 740);

/// The Builder with nothing in it yet.
fn empty(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    let state = &mut w.hands.app.builder;
    (state.deck, state.name, state.deck_id) = (Deck::default(), "Untitled Deck".into(), None);
    w.go(PageId::Builder);
    w
}

/// Where the first card found in the pool stands.
fn found(w: &Window) -> Option<(f32, f32)> {
    w.hands.page.whole("card:pool:0").map(|r| (r[0].midpoint(r[2]), r[1].midpoint(r[3])))
}

/// Several beside each other, a line between them.
fn together(all: &[Picture]) -> Picture {
    const GAP: u32 = 12;
    let count = u32::try_from(all.len()).expect("a few");
    let (wide, high) = (all[0].width(), all[0].height());
    let width = (wide + GAP) * count - GAP;
    let mut whole =
        Picture::new(width, high, [220, 220, 220, 255].repeat((width * high) as usize)).expect("its pixels");
    for (i, one) in (0_u32..).zip(all) {
        for (x, y) in (0..high).flat_map(|y| (0..wide).map(move |x| (x, y))) {
            whole.set_rgb(i * (wide + GAP) + x, y, one.rgb(x, y));
        }
    }
    whole
}

/// The app as it opens for the first time.
fn welcome() -> Window {
    let mut w = Window::bare(Form::Desk, DESK, 1.0);
    start::offer(&mut w.hands.app, true);
    w.settled();
    w
}

/// A short guide to the deck in the Builder, open.
const GUIDE: &str = r#"{"title":"Lantern Works","updatedAt":5,"chapters":[
    {"id":"what","title":"What the deck does","summary":"It opens slowly and keeps what it has.","sections":[
        {"id":"what/does","title":"","blocks":[
            {"type":"text","id":"what/does/1","text":"Made-up Lantern goes first. Most hands hold it, and whatever stands behind it is what the other player has to answer."},
            {"type":"text","id":"what/does/2","text":"Keep Made-up Kettle for the second turn, when you have seen what they are up to."}]}]},
    {"id":"first","title":"The first turn","summary":"Set two cards, and stop.","sections":[
        {"id":"first/turn","title":"","blocks":[
            {"type":"text","id":"first/turn/1","text":"Play Made-up Lantern, set two cards and end the turn. More than that gives away what you hold."}]}]}]}"#;

fn guided(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = built(Window::bare(form, size, density), "Lantern Works");
    shelf::write(&w.hands.app, &guide_book::path("d1"), GUIDE).expect("the guide");
    reader::open(&mut w.hands.app, Some("d1"));
    w.settled();
    w
}

/// A repository with nothing in it, and no pictures.
struct Empty;

impl Http for Empty {
    fn send(&self, _: &Request) -> Result<Answer, Unreached> {
        Ok(Answer { status: 404, body: b"{}".to_vec(), retry_after: None, on: None })
    }
}

impl Reach for Empty {
    fn github(&self) -> Box<dyn Http + Send> {
        Box::new(Empty)
    }
    fn picture(&self, _: &str) -> Option<Vec<u8>> {
        None
    }
}

/// Settings, at `topic`.
fn settings(mut w: Window, topic: SettingsTopic) -> Window {
    w.go(PageId::Settings);
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:topic:{place}"));
    w
}

/// The folder two devices share, and no other way to sync.
struct Shared;

impl sync::Ways for Shared {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(FolderPlace::new(Path::new(folder)).of(device)))
    }
    fn folder_label(&self, _: &str) -> String {
        "~/Neue decks".into()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Err("There is no server here.".into())
    }
    fn drive(&self) -> Option<sync::Drive> {
        None
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody came back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

/// A part of what a friend's browser shows.
fn seen(b: browser::Browser, area: [i32; 4]) -> Picture {
    let mut w = Window { hands: b.hands, dir: tempfile::tempdir().expect("a folder") };
    w.point((w.hands.size.0 as f32 - 2.0, w.hands.size.1 as f32 - 2.0));
    for _ in 0..40 {
        w.hands.clock += 100;
        browser::pass(100);
        w.settled();
    }
    let side = |from: i32, to: i32| u32::try_from(to - from).expect("a side");
    Picture::new(side(area[0], area[2]), side(area[1], area[3]), w.cut(area)).expect("its pixels")
}

/// Settings where the page on the web is set up, with a repository and a token.
fn sited(mut w: Window) -> Window {
    let secrets = Secrets::new(w.hands.app.folder.clone().expect("a folder"), None);
    site::reached_by(&mut w.hands.app, Arc::new(Empty), secrets);
    w = settings(w, SettingsTopic::Site);
    w.click("settings:site:repo");
    w.typed("rowan-example/rowan-example.github.io");
    w.click("settings:site:token");
    w.typed("github_pat_made_up");
    w.click("settings:site:save");
    w
}

/// Ai's setup beside that deck, at `step`.
fn setting_up(step: SetupStep, provider: Option<&str>) -> Window {
    let mut w = desk("Lantern Works");
    hands::set_up(&mut w.hands.app, false);
    w.hands.app.with(|ai: &mut AiState, _| ai.stand_at(step, provider));
    w.settled();
    w
}

/// Ai asked for a change of the deck, and the change made.
fn asked(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = built(Window::bare(form, size, density), "Lantern Works");
    common::ai::connected(&mut w.hands.app);
    hands::set_open(&mut w.hands.app, true);
    w.settled();
    common::ai::show(&mut w, constant(TALK));
    w
}

/// What was said, in the shape it is kept in.
const TALK: &str = r#"{"id":"a","createdAt":0,"updatedAt":0,"connection":"one","turns":[
    {"role":"USER","at":0,"parts":[{"type":"text","text":"Swap one Made-up Lantern for a Made-up Hinge."}]},
    {"role":"ASSISTANT","at":0,"parts":[{"type":"tool_use","id":"t","name":"edit_deck","input":{}}]},
    {"role":"USER","at":0,"parts":[{"type":"tool_result","id":"t","name":"edit_deck","content":"{}","summary":"\u22121 Made-up Lantern, +1 Made-up Hinge"}]},
    {"role":"ASSISTANT","at":0,"parts":[{"type":"text","text":"Done: one [[Made-up Lantern]] out, one [[Made-up Hinge]] in. You keep two Lanterns, so most hands still open with one."}]}]}"#;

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
    w.hands.dispatch(Input::Key("a", true, false, false));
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
    decks::save(library, "d1", name, &w.hands.app.builder.deck, None, "", CHANGED).expect("kept");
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
