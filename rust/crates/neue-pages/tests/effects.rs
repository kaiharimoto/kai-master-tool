//! The Effects app pressed as a window presses it (`EffectsApp.kt`, `EffectsViews.kt`): what of the open deck there is to write,
//! the library's warnings accepted and taken back, a file that does not read left as it is, and nothing asked for by a press.

mod common;

use std::fs;
use std::path::PathBuf;

use common::effects::{connection, open, stock};
use common::mapper::{app, never, says, until};
use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::duel::effects::fx_library::{self, FxReview, FxStatus};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::effects::{Effects, Shelf, Tab};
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
    open(&mut w);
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
    let mut w = over(Form::Desk, (1920, 1400), 1.0, |w| {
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
}

/// A phone's one line about the app, in the list of what is open.
#[test]
fn a_phone_says_how_many_are_written() {
    let mut w = over(Form::Phone { tall: true }, (1080, 2400), 2.625, |_| ());
    w.tap("world:dock:switch");
    says(&w, "3 cards written as code");
}

#[test]
fn the_app_opens_from_the_palette_s_rows() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.go(PageId::World);
    w.hands.app.run(DeskAction::WorldAppEffects);
    w.settled();
    assert!(w.has("effects:tab:0"));
    w.go(PageId::Builder);
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.typed("Goldfish: how often");
    w.key("enter");
    w.settled();
    assert_eq!(w.hands.shell.page(), PageId::World);
    assert_eq!(w.hands.app.held::<Effects>().expect("held").pane.tab, Tab::Goldfish);
}

/// Each file of a card's stands for itself: a source nobody compiled, a script of an older source, one that is no script, and a
/// review with nothing beside it. Only so many cards are read, and the rest are said.
#[test]
fn a_card_is_what_its_files_say_it_is() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    stock(app(&mut w), "library");
    let folder = files(&w);
    let read = |w: &Window| Shelf::read(w.hands.app.folder.as_ref(), &w.hands.app.builder.cards);
    let status = |w: &Window, card: i32| read(w).status(&w.hands.app.builder.cards, card);
    let pool = w.hands.app.builder.cards.clone();
    assert_eq!(status(&w, HERON), FxStatus::Untested);
    let source = fs::read_to_string(folder.join("900000002.js")).expect("a source");
    fs::write(folder.join("900000002.js"), format!("{source}\n")).expect("written");
    let entry = read(&w).entry(&pool, HERON).cloned().expect("one");
    assert_eq!(status(&w, HERON), FxStatus::Broken, "its source has changed since");
    assert!(entry.compile_error.as_deref().is_some_and(|why| why.contains("source has changed")), "{entry:?}");
    fs::remove_file(folder.join("900000002.js")).expect("gone");
    assert_eq!(status(&w, HERON), FxStatus::Untested, "a script stands without its source");
    fs::write(folder.join("900000002.json"), [0xff, 0xfe]).expect("written");
    assert_eq!(status(&w, HERON), FxStatus::Broken);
    fs::write(folder.join("900000005.js"), "a source alone").expect("written");
    assert_eq!(status(&w, 900_000_005), FxStatus::Broken);
    let review = FxReview::new(900_000_006).accept("k", "why", "person", 5).expect("a review");
    fs::write(folder.join("900000006.review.json"), review.encode()).expect("written");
    let shelf = read(&w);
    assert_eq!(shelf.entry(&pool, 900_000_006).and_then(|e| e.review.clone()), Some(review));
    assert_eq!(shelf.status(&pool, 900_000_006), FxStatus::Missing, "a review is no script");
    let cards: Vec<i32> = shelf.entries().iter().map(|(card, _)| *card).collect();
    assert_eq!(cards, [LANTERN, HERON, KETTLE, 900_000_005, 900_000_006]);
    assert!(shelf.over.is_empty() && shelf.unread.is_empty(), "{:?}", shelf.unread);
    let most = i32::try_from(fx_library::MOST_SCRIPTS).expect("a number");
    for k in 0..most {
        fs::write(folder.join(format!("{}.js", 910_000_000 + k)), "").expect("written");
    }
    let shelf = read(&w);
    assert_eq!((shelf.entries().len(), shelf.over.len()), (fx_library::MOST_SCRIPTS, 5));
    app(&mut w).with(|e: &mut Effects, _| e.give(shelf));
    open(&mut w);
    says(&w, "5 more are past the most the library holds, and are not read.");
}

/// The library is checked against the pool there is: another pool, and it is read again, once.
#[test]
fn another_pool_has_the_library_read_again() {
    let mut w = desk();
    let revision = |w: &Window| w.hands.app.held::<Effects>().expect("read").revision;
    let was = revision(&w);
    w.settled();
    assert_eq!(revision(&w), was);
    let kit = |w: &Window| w.hands.app.held::<Effects>().expect("read").kit(&w.hands.app);
    let first = kit(&w);
    assert!(std::rc::Rc::ptr_eq(&first, &kit(&w)), "one library and one pool have one kit");
    let mut cards = w.hands.app.builder.cards.cards().to_vec();
    cards.iter_mut().find(|card| card.id.0 == HERON).expect("one").alternate_ids.push(CardId(900_009_999));
    app(&mut w).builder.cards = std::sync::Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    until(&mut w, "the library again", |w| revision(w) == was + 1);
    assert_eq!(kit(&w).canonical(900_009_999), HERON);
    assert_eq!(first.canonical(900_009_999), 900_009_999);
    let e = w.hands.app.held::<Effects>().expect("read");
    assert_eq!(e.status(&w.hands.app, 900_009_999), FxStatus::Untested, "by any of its printings");
    std::thread::sleep(std::time::Duration::from_millis(50));
    w.settled();
    assert_eq!(revision(&w), was + 1);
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
    // What it takes is said again as the connection changes, and Ai turned off and on takes it away and brings it back.
    app(&mut w).update_settings(|s| s.ai.connections = vec![connection()]);
    w.settled();
    says(&w, "1 card to write, about 35,100 tokens (measured");
    app(&mut w).update_settings(|s| s.ai.enabled = false);
    w.settled();
    never(&w, "Effect as code");
    app(&mut w).update_settings(|s| s.ai.enabled = true);
    w.settled();
    says(&w, "Effect as code");
    // A script's own words, a line each, for one that plays and one that does not.
    let lines = |w: &Window, card: i32| {
        let e = w.hands.app.held::<Effects>().expect("read");
        let words = e.shelf().words(&w.hands.app.builder.cards, card);
        words.iter().map(|line| format!("{} \u{2014} {}", line.head, line.text)).collect::<Vec<_>>()
    };
    for (card, status, unverified) in [
        (HERON, "Effect \u{b7} written, not yet tested", true),
        (LANTERN, "Effect \u{b7} written, with warnings open", true),
        (KETTLE, "Effect \u{b7} broken: it does not compile or check", false),
    ] {
        read(&mut w, card);
        says(&w, status);
        let words = lines(&w, card);
        assert!(!words.is_empty());
        for line in &words {
            says(&w, line);
        }
        assert_eq!(w.mentions("unverified until it has been tested"), unverified, "{card}");
        assert_eq!(w.mentions("Repair its effect"), card != HERON, "{card}");
    }
    // One whose warning is accepted is read so at once.
    let of = warning(&w);
    read(&mut w, LANTERN);
    app(&mut w).with(|e: &mut Effects, app| assert!(e.accept(app, LANTERN, &of, "The text says so")));
    w.settled();
    says(&w, "Effect \u{b7} written, not yet tested");
    assert!(!w.has("coverage:write"));
}

// ---- what the engine can play -------------------------------------------------------------------------------------------

/// The line above the goldfish over a deck of `main`.
fn covered(form: Form, main: &[i32]) -> Window {
    let size = if form.phone() { (1080, 2400) } else { (1920, 1600) };
    let mut w = over(form, size, if form.phone() { 2.625 } else { 1.0 }, |w| {
        let deck = main.iter().map(|card| CardId(*card)).collect();
        app(w).builder.deck = neue_core::model::deck::Deck { main: deck, ..Default::default() };
    });
    w.click("effects:tab:1");
    until(&mut w, "the deck's file", |w| w.says("The goldfish"));
    w.settled();
    w
}

#[test]
fn the_cards_that_do_nothing_are_named_and_shown_and_folded_away() {
    let name = |w: &Window, card: i32| w.hands.app.builder.cards.by_id(CardId(card)).expect("one").name.clone();
    let w = covered(Form::Desk, &[HERON, HERON, LANTERN]);
    says(&w, "Every card of the deck plays.");
    assert!(!w.has("coverage:which"));
    // One: its copies, and "it".
    let mut w = covered(Form::Desk, &[HERON, KETTLE, KETTLE]);
    says(&w, "1 of 2 cards play: 1 is played as inert, so every share is at least what it says.");
    says(&w, "Which");
    assert!(!w.has(&format!("coverage:card:{KETTLE}")) && !w.has("coverage:write"));
    w.click("coverage:which");
    says(&w, "Fold");
    says(&w, "The deck, the inert cards dimmed");
    assert!(w.says(&format!("Most copies first: {} \u{d7}2", name(&w, KETTLE))), "{:?}", w.said());
    says(&w, "Write it");
    let at = |w: &Window, card: i32| w.at(&format!("coverage:card:{card}"));
    assert!((at(&w, KETTLE).0 - at(&w, HERON).0 - 40.0).abs() < 1.0, "36 wide and 4 between");
    w.click(&format!("coverage:card:{HERON}"));
    assert_eq!(w.hands.app.desk.viewing, Some(CardId(HERON)));
    app(&mut w).desk.viewing = None;
    w.settled();
    w.click("coverage:write");
    says(&w, "Having an effect written is not in this version yet");
    assert!(w.has("coverage:write"), "it stays unfolded");
    w.click("coverage:which");
    assert!(!w.has("coverage:write"));
    // Six are named, and a seventh is more.
    let six: Vec<i32> = (900_000_011..900_000_017).collect();
    let mut w = covered(Form::Desk, &six);
    w.click("coverage:which");
    says(&w, "0 of 6 cards play: 6 are played as inert");
    let named: Vec<String> = six.iter().map(|card| format!("{} \u{d7}1", name(&w, *card))).collect();
    assert!(w.says(&format!("Most copies first: {}", named.join(", "))), "{:?}", w.said());
    says(&w, "Write these 6");
    let mut w = covered(Form::Phone { tall: true }, &[&six[..], &[900_000_005]].concat());
    w.tap("coverage:which");
    let named = [&[format!("{} \u{d7}1", name(&w, 900_000_005))], &named[..5]].concat();
    assert!(w.says(&format!("Most copies first: {}, \u{2026}", named.join(", "))), "{:?}", w.said());
    let apart = w.at("coverage:card:900000012").0 - w.at("coverage:card:900000011").0;
    assert!((apart - 34.0 * 2.625).abs() < 2.0, "30 wide and 4 between: {apart}");
}
