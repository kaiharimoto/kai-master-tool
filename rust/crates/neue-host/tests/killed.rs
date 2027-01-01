//! What a phone's system ends out of sight, and opens again (`MainActivity.onStop`, `flushOutOfSight`): it says that nobody looks,
//! and nothing after it, so whatever was done a moment before is in its file by then. A desk's window that closes owes the same.

use std::path::PathBuf;

use neue_core::duel::log::DuelHeader;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::{PrepEvent, TestGame};
use neue_core::web::deck_web::entry_of;
use neue_core::ydk::ydk_codec::YdkDocument;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::{face::hold_still, hands};
use neue_pages::pages::duel::Duels;
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::{App, Dialog};
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_profile::DataRoot;
use neue_store::decks;

fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(1080, 2400, 2.625);
    host
}

#[test]
fn what_was_done_a_moment_before_the_app_was_killed_is_there_when_it_opens_again() {
    is_there_again_after(Host::out_of_sight, true);
}

#[test]
fn what_was_done_a_moment_before_the_window_closed_is_there_when_it_opens_again() {
    is_there_again_after(Host::closing, true);
}

/// Android's own prompt for an update stands over the app, which hears of no leaving, and its yes ends it: with Auto save off the
/// deck's last edits were lost.
#[test]
fn what_was_done_a_moment_before_an_update_was_said_yes_to_is_there_in_the_new_app() {
    is_there_again_after(Host::before_the_installer, false);
}

/// A moment's work of every kind that waits to be written, the app gone by way of `leaves`, and all of it there when it opens again.
fn is_there_again_after(leaves: fn(&mut Host), auto_save: bool) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let mut host = open(&root);
    let app = &mut host.app;
    app.update_settings(|s| s.auto_save_on = auto_save);
    app.builder.deck.main.pop().expect("a card");
    app.builder.dirty = true;
    let deck = app.builder.deck.clone();
    app.update_settings(|s| s.scale = 1.1);
    let web = app.with(|webs: &mut Webs, app| {
        let web = webs.create(app, "Lamps");
        webs.set_notes(app, &web, "Half a note");
        web
    });
    app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let mut event = prep.active().expect("an event").clone();
        event.name = "The Lantern Op".into();
        prep.put_event(app, event, true, true);
    });
    app.with(|w: &mut Worlds, app| {
        w.create(app, "Lamps", None, "user");
        w.write(app, "lamps.js", "print(1);", "user").expect("a file");
        w.open_in_editor(app, "lamps.js");
        w.person_edited("print(2);".to_string());
    });
    app.with(|duels: &mut Duels, app| {
        duels.start(app, &DuelHeader::default());
        duels.say(app, "Good luck");
    });
    app.update_settings(|s| {
        s.ai.connections = vec![neue_core::kotlinx::constant(
            r#"{"id":"one","provider":"compatible","label":"Paper Lamp","model":"lamp"}"#,
        )];
        s.ai.active = Some("one".into());
    });
    hands::set_open(app, true);
    hands::drafts(app, "Half a question");
    leaves(&mut host);
    // Nothing of it runs again: not what closes a window, nor what anything of it does as it goes.
    std::mem::forget(host);

    let mut host = open(&root);
    let app = &mut host.app;
    assert_eq!(app.builder.deck, deck, "the deck");
    assert!((app.settings().scale - 1.1).abs() < 0.001, "the settings");
    app.with(|webs: &mut Webs, app| {
        webs.reread(app);
        let kept = webs.library().webs.iter().find(|w| w.id == web).expect("the web");
        assert_eq!(kept.notes, "Half a note");
    });
    app.with(|prep: &mut Prep, _| assert_eq!(prep.active().expect("the event").name, "The Lantern Op"));
    app.with(|w: &mut Worlds, _| assert_eq!(w.peek("lamps.js").as_deref(), Some("print(2);")));
    app.with(|duels: &mut Duels, app| {
        duels.reload(app);
        let said =
            duels.shown().expect("the duel").played().iter().any(|e| format!("{:?}", e.action).contains("Good luck"));
        assert!(said, "the duel's last word");
    });
    let unsent = root.read("ai/run/unsent.json").expect("what was half written to Ai");
    assert!(String::from_utf8_lossy(&unsent).contains("Half a question"));
}

/// An event's day on a phone that ends the app between two rounds: the rounds written are there, and it opens on the day.
#[test]
fn a_round_written_is_there_when_the_app_was_killed_in_the_middle_of_an_event() {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut host = open(&root);
    host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let event = prep.active().expect("an event").clone();
        prep.put_event(app, PrepEvent { date: prep.today(), ..event }, true, false);
        let event = prep.active().map(|event| event.id.clone());
        let round =
            r#"{"id":"r-1","at":1,"deckId":null,"opponent":"","opponentName":"Paper Comet","turn":"","result":"W"}"#;
        let round: TestGame = neue_core::kotlinx::constant(round);
        prep.log(app, TestGame { event_id: event, round: Some(1), ..round });
    });
    host.out_of_sight();
    std::mem::forget(host);

    let mut host = open(&root);
    host.app.with(|prep: &mut Prep, _| {
        assert_eq!(prep.doc().games.first().and_then(|game| game.round), Some(1), "the round");
        assert_eq!(prep.tab, Tab::Day);
    });
    // An event of another day opens on its plan.
    host.app.with(|prep: &mut Prep, app| {
        let event = prep.active().expect("the event").clone();
        prep.put_event(app, PrepEvent { date: "2031-05-04".into(), ..event }, true, false);
    });
    host.out_of_sight();
    drop(host);
    open(&root).app.with(|prep: &mut Prep, _| assert_eq!(prep.tab, Tab::Plan));
}

/// Who the round is against was chosen before it, and the phone ended the app while it was played (B1665). Written down, or its event
/// gone, it is nowhere.
#[test]
fn who_the_round_is_against_is_there_when_the_app_was_killed_while_it_was_played() {
    const KEPT: &str = "prep/next-round.json";
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let ended = |mut host: Host| {
        host.out_of_sight();
        std::mem::forget(host);
        open(&root)
    };
    let against = |host: &mut Host| host.app.with(|prep: &mut Prep, _| prep.against().to_string());
    let mut host = open(&root);
    host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let event = prep.active().expect("an event").clone();
        prep.put_event(app, PrepEvent { date: prep.today(), ..event }, true, false);
        prep.set_against("Glass Heron");
    });
    let mut host = ended(host);
    assert_eq!(against(&mut host), "Glass Heron");
    // Ended once more with nothing done, it is still there.
    let mut host = ended(host);
    assert_eq!(against(&mut host), "Glass Heron");
    host.app.with(|prep: &mut Prep, _| prep.set_against(""));
    let mut host = ended(host);
    assert_eq!(against(&mut host), "");
    assert!(root.is_none(KEPT), "nothing is left of it");

    // An event that is over has no next round, and the file goes with it.
    host.app.with(|prep: &mut Prep, app| {
        prep.set_against("Glass Heron");
        let event = prep.active().expect("the event").clone();
        prep.put_event(app, PrepEvent { date: "2020-05-04".into(), ..event }, true, false);
    });
    let mut host = ended(host);
    assert_eq!(against(&mut host), "");
    let mut host = ended(host);
    assert!(root.is_none(KEPT), "taken away");

    // A deck of the event's web is the next opponent while it is in that web.
    let (web, deck) = host.app.with(|webs: &mut Webs, app| {
        let web = webs.create(app, "Lamps");
        let deck = webs.add(app, &web, "Glass Heron", &YdkDocument::default(), "").expect("a deck in it");
        (web, deck)
    });
    host.app.with(|prep: &mut Prep, app| {
        let event = prep.active().expect("the event").clone();
        prep.put_event(app, PrepEvent { date: prep.today(), web_id: Some(web.clone()), ..event }, true, false);
        prep.set_against("Glass Heron");
    });
    let mut host = ended(host);
    assert!(String::from_utf8_lossy(&root.read(KEPT).expect("kept")).contains(&deck));
    assert_eq!(against(&mut host), "Glass Heron");
    // One the page has not read yet, where the disk is slow, is kept as the deck it is too (Checks 53125478574, on Windows).
    let late = "a-deck-that-came-late";
    let library = host.app.library.as_deref().expect("a library");
    decks::save(library, late, "Marsh Choir", &Deck::default(), None, "", 1).expect("saved");
    host.app.with(|webs: &mut Webs, app| {
        let field = webs.library().by_id(Some(&web)).expect("the web").clone();
        webs.adopt(app, field.with(entry_of(late, false, None)));
        assert!(webs.deck(late).is_none(), "the page has it already");
    });
    host.app.with(|prep: &mut Prep, _| prep.set_against("Marsh Choir"));
    let mut host = ended(host);
    assert!(String::from_utf8_lossy(&root.read(KEPT).expect("kept")).contains(late));
    host.app.with(|prep: &mut Prep, _| prep.set_against("Glass Heron"));
    let host = ended(host);
    // By another name meanwhile, it is the same deck.
    let library = host.app.library.as_deref().expect("a library");
    let mut named = decks::by_id(library, &deck).expect("read").expect("the deck");
    named.entry.name = "Glass Crane".into();
    decks::put(library, &named).expect("renamed");
    let mut host = ended(host);
    assert_eq!(against(&mut host), "Glass Crane");
    host.app.with(|webs: &mut Webs, app| webs.remove(app, &web, &deck)).expect("taken out");
    let mut host = ended(host);
    assert_eq!(against(&mut host), "");

    // What a later build wrote is not written over.
    root.write(KEPT, b"[1, 2").expect("written");
    host.app.with(|prep: &mut Prep, _| prep.set_against("Glass Heron"));
    drop(ended(host));
    assert_eq!(root.read(KEPT).expect("there"), b"[1, 2");

    // Ended in the middle of a write, the app leaves a half beside the file, which nobody reads and a start takes away in time.
    root.write(KEPT, br#"{"event":"gone","against":"Nobody"}"#).expect("an old one");
    root.write(&format!("{KEPT}.writing-1-0.tmp"), br#"{"event":"#).expect("a half");
    let mut host = open(&root);
    assert_eq!(against(&mut host), "");
    host.app.with(|prep: &mut Prep, _| prep.set_against("Glass Heron"));
    let mut host = ended(host);
    assert_eq!(against(&mut host), "Glass Heron");
}

/// A dialog is told that the app is out of sight, each there is, and stays as it is: Ai's memory is saved so (`ai_memory.rs`).
#[test]
fn a_dialog_is_told_that_the_app_is_out_of_sight() {
    struct Told(&'static str);
    impl Dialog for Told {
        fn title(&self, _: &App) -> String {
            self.0.to_string()
        }

        fn out_of_sight(&mut self, app: &mut App) {
            app.folder.as_ref().expect("a folder").write(self.0, b"told").expect("written");
        }
    }
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut host = open(&root);
    host.app.open_dialog(Told("under"));
    host.app.open_dialog(Told("over"));
    host.out_of_sight();
    assert!(!root.is_none("under") && !root.is_none("over"));
    assert!(host.app.close_dialog() && host.app.close_dialog(), "both are open still");
}

/// A phone with no room left refuses the last move's file, and has room again before the app leaves: the move is kept.
#[test]
fn a_duel_the_disk_refused_is_written_as_the_app_leaves() {
    let dir = tempfile::tempdir().expect("a folder");
    let data = dir.path().join("data");
    let root = DataRoot::open_at(&data).expect("a data folder");
    let mut host = open(&root);
    host.app.with(|duels: &mut Duels, app| duels.start(app, &DuelHeader::default()));
    // Nothing is put in the place of a folder with something in it.
    let file = data.join("duel/current.json");
    std::fs::remove_file(&file).expect("the duel's file");
    std::fs::create_dir_all(file.join("full")).expect("in its way");
    host.app.with(|duels: &mut Duels, app| duels.say(app, "Good luck"));
    assert!(host.app.with(|duels: &mut Duels, _| duels.unsaid.iter().any(|said| said.contains("could not be kept"))));
    std::fs::remove_dir_all(&file).expect("out of its way");
    host.out_of_sight();
    let kept = std::fs::read_to_string(&file).expect("written");
    assert!(kept.contains("Good luck"), "{kept}");
}

/// A deck the library will not take, as the app is left and the system ends it (B1815): a copy lies beside the library and the next start
/// offers it, one alone however often the app is left, and it goes once the library has the deck.
#[test]
fn a_deck_the_library_refused_is_there_when_the_system_ends_the_app() {
    for auto_save in [true, false] {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let copies = || {
            let all = root.files("recovered").unwrap_or_default().into_iter();
            all.filter(|name| name.ends_with(".ydkx")).collect::<Vec<_>>()
        };
        let mut host = open(&root);
        host.app.builder.prefs.auto_save = auto_save;
        host.out_of_sight();
        assert!(copies().is_empty(), "nothing is owed");
        let refuses = "CREATE TRIGGER full BEFORE INSERT ON deckEntity BEGIN SELECT RAISE(ABORT, 'no room'); END; \
                       CREATE TRIGGER fuller BEFORE UPDATE ON deckEntity BEGIN SELECT RAISE(ABORT, 'no room'); END";
        host.app.library.as_deref().expect("a library").execute_batch(refuses).expect("made so");
        for card in [900_000_001, 900_000_002] {
            host.app.builder.deck.main.push(neue_core::model::card::CardId(card));
            host.app.builder.dirty = true;
            host.out_of_sight();
            host.out_of_sight();
            let [copy] = &copies()[..] else { panic!("auto save {auto_save}: {:?}", copies()) };
            let text = String::from_utf8(root.read(copy).expect("read")).expect("words");
            assert!(text.contains(&card.to_string()), "auto save {auto_save}: as it stands");
        }
        let offered = String::from_utf8(root.read("operator/guard-restart.txt").expect("a word of it")).expect("words");
        let name = copies()[0].rsplit_once('/').expect("a folder").1.to_string();
        assert!(offered.contains(&name), "auto save {auto_save}: {offered}");
        std::mem::forget(host);
        let mut host = open(&root);
        assert_eq!(copies().len(), 1, "auto save {auto_save}: it is there at the next start");
        // The library takes it again, and the copy made then goes.
        let library = host.app.library.as_deref().expect("a library");
        library.execute_batch("DROP TRIGGER full; DROP TRIGGER fuller").expect("as it was");
        let before = copies();
        host.app.builder.prefs.auto_save = auto_save;
        host.app.builder.deck.main.push(neue_core::model::card::CardId(900_000_003));
        host.app.builder.dirty = true;
        host.save();
        host.out_of_sight();
        assert_eq!(copies(), before, "auto save {auto_save}: none of what the library has");
    }
}
