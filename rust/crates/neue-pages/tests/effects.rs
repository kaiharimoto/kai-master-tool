//! The Effects app pressed as a window presses it (`EffectsApp.kt`, `EffectsViews.kt`): what of the open deck there is to write,
//! the library's warnings accepted and taken back, a file that does not read left as it is, and nothing asked for by a press.

mod common;

use std::fs;
use std::path::PathBuf;

use common::effects::{connection, stock};
use common::mapper::{app, never, says, until};
use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::duel::effects::fx_library::FxReview;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_pages::builder::{Form, Selection};
use neue_pages::effects::Effects;
use neue_pages::shell::PageId;

const LANTERN: i32 = 900_000_001;
const HERON: i32 = 900_000_002;
const KETTLE: i32 = 900_000_003;

const LOOSE: &str = "900000001";

fn files(w: &Window) -> PathBuf {
    w.dir.path().join("data").join("effects")
}

/// The app over the studio's three scripts, and over what `change` makes of their files first.
fn over(form: Form, size: (i32, i32), density: f32, change: impl FnOnce(&mut Window)) -> Window {
    let mut w = Window::bare(form, size, density);
    stock(app(&mut w), "library");
    app(&mut w).builder.deck_id = Some("demo".into());
    change(&mut w);
    w.go(PageId::World);
    until(&mut w, "the library", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    w.settled();
    w
}

fn desk() -> Window {
    over(Form::Desk, (1920, 1080), 1.0, |_| ())
}

fn review(w: &Window, card: i32) -> Option<FxReview> {
    FxReview::decode(fs::read_to_string(files(w).join(format!("{card}.review.json"))).ok().as_deref())
}

/// The key of the lantern's one open warning, as its Accept is called.
fn warning(w: &Window) -> String {
    let e = w.hands.app.held::<Effects>().expect("read");
    let entry = e.shelf().entry(&w.hands.app.builder.cards, LANTERN).expect("written");
    entry.open().first().expect("a warning").key()
}

// ---- the open deck --------------------------------------------------------------------------------------------------

#[test]
fn what_there_is_to_write_is_said_with_what_it_takes() {
    let mut w = desk();
    says(&w, "2 of 33 cards play in the goldfish \u{b7} 2 to repair");
    says(&w, "12 cards to write, about 30,000 tokens each (assumed: none written on this connection yet)");
    app(&mut w).update_settings(|s| s.ai.connections = vec![connection()]);
    w.settled();
    says(&w, "12 cards to write, about 35,100 tokens each (measured on this connection over 3 cards), \u{2248} $1.18");
    // One left out is not counted, and is put back alone or with the rest.
    let first = w.hands.app.builder.deck.main[0].0;
    let out = w.hands.page.presses().into_iter().map(|(press, _)| press.name.clone());
    let out: Vec<String> = out.filter(|p| p.starts_with("effects:out:")).collect();
    assert_eq!(out.len(), 12);
    assert!(!out.contains(&format!("effects:out:{first}")), "the first is written: it is not offered");
    w.click(&out[0]);
    says(&w, "left out");
    says(&w, "11 cards to write");
    says(&w, "Write these 11");
    w.click(&out[1]);
    says(&w, "Write these 10");
    w.click(&out[1]);
    says(&w, "Write these 11");
    w.click("effects:back");
    says(&w, "Write these 12");
    assert!(!w.has("effects:back"));
    never(&w, "left out");
}

#[test]
fn the_cards_to_write_are_chosen_by_what_they_are() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, |w| {
        let b = &mut app(w).builder;
        let group = |id: &str, name: &str, order| DeckGroup { id: id.into(), name: name.into(), color: 0, order };
        let groups = &mut b.groups.groups;
        groups.groups = vec![group("b", "Rest", 1), group("a", "Starters", 0), group("c", "Nothing", 2)];
        groups.assignments =
            vec![(CardId(HERON), "a".into()), (CardId(LANTERN), "a".into()), (CardId(KETTLE), "b".into())];
        let folder = w.dir.path().join("data").join("duel").join("combos");
        fs::create_dir_all(&folder).expect("a folder");
        let book = r#"{"combos":[{"id":"1","name":"The long one","needs":["Made-up Kettle"],"steps":["activate Made-up Heron"]},{"id":"2","name":"Of nothing","needs":["zzzzzz"]}],"version":1}"#;
        fs::write(folder.join("demo.json"), book).expect("written");
    });
    w.click("effects:scope");
    let menu = w.menu();
    let expect = [
        "What to write first",
        "The engine",
        "Group \u{b7} Starters",
        "Group \u{b7} Rest",
        "Combo \u{b7} The long one",
        "The whole deck",
        "The Side Deck",
        "Everything, Side Deck too",
    ];
    assert_eq!(menu, expect);
    w.click("menu:effectsscope:2");
    // Both are written, in the deck's order: nothing to press but what opens them.
    assert!(w.has(&format!("effects:card:{HERON}")) && w.has(&format!("effects:card:{LANTERN}")));
    says(&w, "1 card to write");
    says(&w, "to repair");
    says(&w, "1 already written: every deck reads the one script, at no cost.");
    w.click("effects:scope");
    w.click("menu:effectsscope:4");
    assert!(w.has(&format!("effects:out:{KETTLE}")), "{:?}", w.said());
    // Another choice forgets what was left out of the last.
    w.click(&format!("effects:out:{KETTLE}"));
    assert!(w.has("effects:back"));
    w.click("effects:scope");
    w.click("menu:effectsscope:5");
    assert!(!w.has("effects:back"));
    w.click("effects:scope");
    w.click("menu:effectsscope:6");
    says(&w, "to write");
}

#[test]
fn asking_for_an_effect_says_it_is_not_here_and_changes_nothing() {
    let mut w = desk();
    let before = fs::read(files(&w).join("asked.json")).expect("the asks");
    for press in ["effects:write".to_string(), format!("effects:repair:{LANTERN}")] {
        w.click(&press);
        says(&w, "Having an effect written is not in this version yet");
        assert_eq!(fs::read(files(&w).join("asked.json")).expect("the asks"), before);
    }
    w.click(&format!("effects:about:{LANTERN}"));
    says(&w, "Asking Ai about an effect is not in this version yet");
    // Ai off, nothing can be asked for, and it is said why.
    app(&mut w).update_settings(|s| s.ai.enabled = false);
    w.settled();
    says(&w, "Ai is off: the library below is read, and nothing new can be asked for.");
    assert_eq!(
        w.why_not("effects:write").as_deref(),
        Some("Ai is off: turn it on in Settings to have effects written")
    );
    assert!(!w.has(&format!("effects:about:{LANTERN}")) && !w.has(&format!("effects:repair:{LANTERN}")));
}

// ---- the library ----------------------------------------------------------------------------------------------------

#[test]
fn a_warning_is_accepted_with_why_and_taken_back() {
    let mut w = over(Form::Desk, (1920, 1600), 1.0, |_| ());
    says(
        &w,
        "3 cards: 1 written, not yet tested \u{b7} 1 written, with warnings open \u{b7} 1 broken: it does not compile or check",
    );
    let of = format!("{LOOSE}:{}", warning(&w));
    w.click(&format!("effects:accept:{of}"));
    assert_eq!(w.why_not(&format!("effects:accepted:{of}")).as_deref(), Some("Say why first"));
    w.click(&format!("effects:in:why:{of}"));
    w.typed("  ");
    w.key("enter");
    assert!(review(&w, LANTERN).is_none(), "a reason of nothing is none");
    w.typed("The text says so ");
    w.click(&format!("effects:accepted:{of}"));
    let kept = review(&w, LANTERN).expect("kept");
    assert_eq!((kept.card, kept.accepted.len()), (LANTERN, 1));
    assert_eq!((kept.accepted[0].key.as_str(), kept.accepted[0].why.as_str()), (&of[10..], "The text says so"));
    assert!(kept.accepted[0].at > 1_700_000_000_000);
    says(&w, "2 written, not yet tested \u{b7} 1 broken");
    says(&w, &format!("Accepted {}: The text says so", &of[10..]));
    says(&w, "2 of 33 cards play in the goldfish \u{b7} 1 to repair");
    assert!(!w.has(&format!("effects:accept:{of}")) && !w.has(&format!("effects:repair:{LANTERN}")));
    w.click(&format!("effects:withdraw:{of}"));
    assert_eq!(review(&w, LANTERN).expect("still there").accepted.len(), 0);
    says(&w, "1 written, with warnings open");
    // Enter keeps it as the press does; Cancel and Esc keep nothing.
    w.click(&format!("effects:accept:{of}"));
    w.click(&format!("effects:in:why:{of}"));
    w.typed("It is right");
    w.key("escape");
    assert!(w.has(&format!("effects:cancel:{of}")), "Esc lets the field go and no more");
    w.click(&format!("effects:cancel:{of}"));
    assert!(w.has(&format!("effects:accept:{of}")));
    w.click(&format!("effects:accept:{of}"));
    never(&w, "It is right");
    w.click(&format!("effects:in:why:{of}"));
    w.typed("It is right");
    w.key("enter");
    assert_eq!(review(&w, LANTERN).expect("kept").accepted[0].why, "It is right");
    // It is there when the library is read again.
    app(&mut w).with(|e: &mut Effects, app| e.load(app));
    until(&mut w, "the library again", |w| w.hands.app.held::<Effects>().is_some_and(|e| e.revision > 4));
    says(&w, "Accepted ");
}

#[test]
fn a_file_that_does_not_read_is_said_and_left() {
    let broken = b"{\"version\":1,\"card\":";
    let mut w = over(Form::Desk, (1920, 1080), 1.0, |w| {
        for name in ["900000001.review.json", "asked.json", "played.json"] {
            fs::write(files(w).join(name), broken).expect("written");
        }
        let combos = w.dir.path().join("data").join("duel").join("combos");
        fs::create_dir_all(&combos).expect("a folder");
        fs::write(combos.join("demo.json"), broken).expect("written");
    });
    says(&w, "This deck's combos could not be read. Their file is left as it is.");
    for name in ["900000001.review.json", "asked.json", "played.json"] {
        says(&w, &format!("{name} could not be read. It is left as it is, and nothing is written over it."));
    }
    let of = format!("{LOOSE}:{}", warning(&w));
    w.click(&format!("effects:accept:{of}"));
    w.click(&format!("effects:in:why:{of}"));
    w.typed("It is right");
    w.key("enter");
    says(&w, "900000001.review.json could not be read, so it is left as it is and nothing was changed.");
    assert!(w.has(&format!("effects:accepted:{of}")), "what was typed is still there");
    assert_eq!(fs::read(files(&w).join("900000001.review.json")).expect("there"), broken);
}

#[test]
fn a_card_opens_and_an_empty_library_says_how_one_begins() {
    let mut w = desk();
    w.click(&format!("effects:card:{KETTLE}"));
    assert_eq!(w.hands.app.desk.viewing, Some(CardId(KETTLE)));
    let w = over(Form::Desk, (1280, 800), 1.0, |w| {
        fs::remove_dir_all(files(w)).expect("gone");
        app(w).builder.deck = neue_core::model::deck::Deck::default();
    });
    says(&w, "No card's effect is written yet. Ask for one above, from a card's Write its effect, or in the chat.");
    never(&w, "The open deck");
    says(&w, "No effects written yet");
}

#[test]
fn the_app_opens_from_the_palette_s_rows() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.hands.app.run(DeskAction::WorldAppEffects);
    w.settled();
    assert!(w.has("effects:tab:0"));
}

// ---- beside a card --------------------------------------------------------------------------------------------------

#[test]
fn the_card_read_beside_the_deck_says_what_is_written_of_it() {
    let mut w = over(Form::Desk, (1920, 2000), 1.0, |_| ());
    w.go(PageId::Builder);
    let read = |w: &mut Window, card: i32| {
        app(w).builder.selection = Some(Selection::InPool(CardId(card), 0));
        w.settled();
    };
    read(&mut w, HERON);
    says(&w, "Effect as code");
    says(&w, "Effect \u{b7} written, not yet tested");
    says(&w, "unverified until it has been tested against your duels.");
    assert!(!w.has("coverage:write"));
    read(&mut w, LANTERN);
    says(&w, "Repair its effect");
    says(&w, "Asked from the card viewer");
    read(&mut w, 900_000_005);
    says(&w, "Write its effect");
    says(&w, "1 card to write, about 30,000 tokens (assumed");
    w.click("coverage:write");
    says(&w, "Having an effect written is not in this version yet");
    app(&mut w).update_settings(|s| s.ai.enabled = false);
    w.settled();
    never(&w, "Effect as code");
}
