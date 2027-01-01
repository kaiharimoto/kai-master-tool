//! The pictures of `docs/help/a-night.md`, drawn from the app itself as that page tells a reader to come to each, press by press:
//! `cargo test -p neue-runs --lib draws_the_help_page -- --ignored`. The cards, the deck and the words are made up.

use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::questions::asking::{self, Ask, Held};
use neue_core::ai::questions::tray::Asker;
use neue_pages::ai::AiState;
use neue_pages::desk::Input;

use super::*;

/// The desk of the other help pages' pictures.
const SIZE: (i32, i32) = (1440, 880);

/// What the model says to begin with: what would prove the goal done, and then that.
const PROOF: &str = r#"{"action":"suggest","deck_id":"deck-1","why":"The first turn decides most games.","proves":[{"kind":"chapter","about":"guide","count":1}]}"#;
const CHAPTER: &str = r#"{"action":"write_chapter","chapter":{"title":"How it opens","summary":"The first turn.","sections":[{"title":"The Harbour first","blocks":[{"type":"text","text":"Play the Harbour before anything else: it draws."}]}]}}"#;

/// A dialog, and Ai's panel.
const DIALOG: [i32; 4] = [400, 1040, 90, 800];
const PANEL: [i32; 4] = [940, 1440, 300, 880];

/// What is between `area`'s sides, left and right, its top and its bottom, as `name`.
fn draws(room: &mut Room, name: &str, area: [i32; 4]) {
    room.ticks(30);
    room.host.dispatch(Input::Moved(SIZE.0 as f32 - 2.0, SIZE.1 as f32 - 2.0));
    room.ticks(3);
    room.host.lay_out().expect("drawn");
    let mut surface = skia_safe::surfaces::raster_n32_premul(SIZE).expect("a surface");
    room.host.paint(surface.canvas());
    let data = surface
        .image_snapshot_with_bounds(skia_safe::IRect::new(area[0], area[2], area[1], area[3]))
        .expect("a part")
        .encode(None, skia_safe::EncodedImageFormat::PNG, None)
        .expect("a picture");
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../docs/help/pictures/");
    std::fs::write(format!("{file}{name}.png"), data.as_bytes()).expect("kept");
}

/// Opened from Ai's More, found by typing.
fn from_more(room: &mut Room, words: &str) {
    press(room, "ai:more");
    press(room, "ai:directory:find");
    room.host.dispatch(Input::Typed(words));
    press(room, "ai:directory:row:");
}

fn deck(room: &mut Room) {
    let long =
        ["Draw 1 card.", "Add 1 Lantern from your Deck to your hand.", "Banish the top card of your Deck."].join("\n");
    let names = [
        "Harbour", "Moth", "Lantern", "Hinge", "Heron", "River", "Clock", "Bridge", "Orchard", "Ladder", "Kite",
        "Anvil", "Comet", "Well",
    ];
    let text = |id| if id == 1 { long.as_str() } else { "Draw 1 card." };
    let cards = (1..).zip(names).map(|(id, name)| card(id, &format!("Made-up {name}"), text(id))).collect();
    opens(room, 3);
    let app = &mut room.host.app;
    app.builder.cards = Arc::new(CardIndex::build(cards));
    app.builder.name = "Lantern Works".into();
    let main: Vec<CardId> = (0..40).map(|n| CardId(1 + n / 3)).collect();
    app.builder.deck.main = main;
    let entry = DeckEntry {
        id: DECK.into(),
        name: "Lantern Works".into(),
        deck: app.builder.deck.clone(),
        created_at: 1,
        updated_at: 1,
        notes: String::new(),
    };
    decks::put(app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: None }).expect("saved");
}

#[test]
#[ignore = "it writes the pictures of docs/help"]
fn draws_the_help_page_of_a_night() {
    let open = Arc::new(AtomicBool::new(false));
    let gate = open.clone();
    let asked = AtomicUsize::new(0);
    let (mut room, _) = Room::new(move |body| {
        // Which models there are is asked with no body.
        let turn = if body.is_empty() { 9 } else { asked.fetch_add(1, Ordering::SeqCst) };
        if turn == 2 {
            let until = Instant::now() + Duration::from_mins(2);
            while !gate.load(Ordering::SeqCst) && Instant::now() < until {
                thread::sleep(Duration::from_millis(3));
            }
        }
        match turn {
            0 => Says::Calls("goal", PROOF),
            1 => Says::Calls("reader_guide", CHAPTER),
            _ => Says::Words("The Harbour is the card this deck turns on. Three things are yours to say."),
        }
    });
    room.host.set_window(SIZE.0.unsigned_abs(), SIZE.1.unsigned_abs(), 1.0);
    // Its show has been seen: it would break in by the clock.
    room.host.app.update_settings(|s| s.ai.takeover = "seen".into());
    deck(&mut room);
    room.runs.launch(false);
    // Evening.
    from_more(&mut room, "swarm");
    press(&mut room, "ai:start:brief");
    room.host.dispatch(Input::Typed("Learn how this deck opens, and write it into its guide"));
    press(&mut room, "ai:start:preset:3");
    draws(&mut room, "night-start", [400, 1040, 0, 880]);
    press(&mut room, "ai:start:start");
    let id = room.until("it works", |room| {
        let ai = room.host.app.held::<AiState>()?;
        ai.session().filter(|_| ai.running()).map(|s| s.id.clone())
    });
    let run: &'static str = Box::leak(id.into_boxed_str());
    room.until("its chapter", |room| (!room.runs.crews().reviews().of(run).is_empty()).then_some(()));
    // Night. What an agent's tools put down, as they put it down.
    let outside = room.runs.crews().reviews().outside();
    let quote = |line: &str| format!("Made-up Harbour: \u{201c}{line}\u{201d}");
    let quotes = [quote("Draw 1 card."), quote("Add 1 Lantern from your Deck to your hand.")];
    let words = "Going second, keep the Harbour for the turn after.";
    outside.taint(run, "t1", &["web_fetch a page".to_string()]).expect("kept");
    writes(&room, run, &[&quotes[0], &quotes[1], words]);
    writes(&room, run, &["The Moth is a card to side out against slow decks."]);
    holds(&room, run);
    open.store(true, Ordering::SeqCst);
    room.until("it is over", |room| room.runs.crews().budgeted(run).is_none().then_some(()));
    room.until("its report", |room| room.root.files("ai/nights").ok().filter(|made| !made.is_empty()));
    // Morning.
    draws(&mut room, "night-morning", PANEL);
    press(&mut room, "ai:nights");
    for _ in 0..40 {
        room.ticks(3);
        thread::sleep(Duration::from_millis(100));
    }
    draws(&mut room, "night-report", DIALOG);
    press(&mut room, "nights:see:waits:");
    draws(&mut room, "night-ask", DIALOG);
    press(&mut room, "tray:yes:");
    draws(&mut room, "night-answered", DIALOG);
    press(&mut room, "tray:next");
    draws(&mut room, "night-wrote", DIALOG);
    press(&mut room, "tray:close");
    press(&mut room, "nights:show:changed:");
    press(&mut room, "nights:undo:changed:crew:1:");
    draws(&mut room, "night-undo", DIALOG);
}

/// A question of Ai's own.
fn holds(room: &Room, run: &str) {
    let ask = Ask {
        claim: "A third Lantern is better than the second Well".into(),
        why: "Most hands that did nothing held a Well.".into(),
        pro: Vec::new(),
        con: Vec::new(),
        changes: "I build on it from now on.".into(),
        does: None,
        by: Asker { who: "crew".into(), run: run.into(), task: "t1".into() },
        outside: Vec::new(),
        unlike: String::new(),
    };
    let Held::New(next, _) = asking::hold(&trays(room), &ask, crate::talk::now()) else { panic!("it is held") };
    put(room, &tray_file(), &tray::encode(&next).expect("written"));
}
