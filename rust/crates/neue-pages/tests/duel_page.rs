//! The duel page round its table: setting a duel up, the roll for who goes first, what is kept in the folder, life points, the
//! log, the chain, house rulings, the menus, conceding, and that nothing asks for a frame while nothing moves.

use neue_pages_common as common;

use common::table::{NAMES, Table, header, onto, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{Concede, DuelAction, Lp, OpeningRoll, Ping, Propose};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::layout::duel_layout::{Asked, DuelLayout, DuelSpot, HAND_CUT, LogPlace, solve};
use neue_core::layout::form_factor::FormFactor;
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::{Drawer, Duels};
use neue_pages::shell::PageId;

fn file(t: &Table, name: &str) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel").join(name)
}

// ---- setting up

#[test]
fn a_test_hand_deals_the_builders_deck_to_one_player() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    assert!(t.window.says("No duel yet."));
    t.click("duel:test");
    let s = t.state();
    assert!(s.solo);
    let main = t.window.hands.app.builder.deck.main.len();
    assert_eq!((t.hand(0).len(), t.pile(0, PileKind::Deck).len()), (5, main - 5));
    assert!(!t.window.says("No duel yet."));
}

#[test]
fn a_test_hand_of_an_empty_deck_says_so_and_deals_nothing() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.hands.app.builder.deck.main.clear();
    t.click("duel:test");
    assert!(t.note().starts_with("The builder's deck is empty."), "{}", t.note());
    assert!(t.duel().game.is_none());
}

#[test]
fn a_duel_is_set_up_with_two_decks_and_two_names() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.keep("a", "Made-up One", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], None);
    t.window.keep("b", "Made-up Two", &[10, 11, 12, 13, 14, 15, 16, 17, 18, 19], None);
    t.click("duel:bar:new");
    assert!(t.window.says("New duel") && t.window.says("Shuffle and draw"));
    // Each seat's deck is chosen from the library's; the second dialog is the first.
    t.key("ctrl shift n");
    assert!(!t.window.says("Across the table"), "a test hand first, and no one across from it");
    t.click("duel:setup:who:1");
    t.click("duel:setup:mine");
    assert!(t.window.menu().iter().any(|row| row == "Made-up One"), "{:?}", t.window.menu());
    t.choose("Made-up One");
    t.click("duel:setup:theirs");
    t.choose("Made-up Two");
    t.click("duel:setup:deal");
    let s = t.state();
    assert!(!s.solo);
    let game = t.duel().game.as_ref().expect("a duel");
    let decks: Vec<&str> = game.header.seats.iter().map(|s| s.deck_name.as_str()).collect();
    assert_eq!(decks, ["Made-up One", "Made-up Two"]);
    assert_eq!((t.hand(0).len(), t.hand(1).len()), (5, 5));
    assert!(s.opening.is_some(), "and the roll for who goes first waits");
    let prefs = t.window.hands.app.settings().duel.clone();
    assert_eq!((prefs.deck_id.as_deref(), prefs.opponent_deck_id.as_deref()), (Some("a"), Some("b")));
}

#[test]
fn the_old_you_and_opponent_are_never_a_seat_s_names() {
    for (kept, named) in [(["You", "OPPONENT"], ["Player 1", "Player 2"]), (["Ash", " "], ["Ash", "Player 2"])] {
        let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
        t.window.keep("a", "Made-up One", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], None);
        t.window.hands.app.update_settings(|s| s.duel.names = kept.map(String::from).into());
        t.click("duel:bar:new");
        t.click("duel:setup:who:1");
        for seat in ["duel:setup:mine", "duel:setup:theirs"] {
            t.click(seat);
            t.choose("Made-up One");
        }
        t.click("duel:setup:deal");
        let game = t.duel().game.as_ref().expect("a duel");
        let names: Vec<&str> = game.header.seats.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, named);
    }
}

/// Another duel dealt over one for two stands where it was dealt at once, with nobody's hand on the mouse to have it drawn.
#[test]
fn a_duel_dealt_over_another_is_drawn_where_it_lies() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.keep("a", "Made-up One", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], None);
    let mut hands = Vec::new();
    for deal in 0..4 {
        t.click("duel:bar:new");
        t.click("duel:setup:who:1");
        for seat in ["duel:setup:mine", "duel:setup:theirs"] {
            t.click(seat);
            t.choose("Made-up One");
        }
        // Pressed with a finger: no pointer is left over the table for it to be drawn again under.
        t.window.tap("duel:setup:deal");
        let hand = t.duel().game.as_ref().expect("a duel").state.seats[0].hand.clone();
        assert!(!hands.contains(&hand), "another hand each time");
        hands.push(hand.clone());
        let places = |t: &Table| -> Vec<[f32; 4]> {
            let of = |uid: &i32| t.window.hands.page.whole(&format!("duel:card:{uid}")).expect("the card");
            hand.iter().map(of).collect()
        };
        let drawn = places(&t);
        t.pass(1_000);
        t.window.hands.lay_out();
        assert_eq!(drawn, places(&t), "deal {deal}: it was not where it lies");
    }
}

/// Another hand, and another: `docs/usability/test-hand.md`.
#[test]
fn a_new_hand_is_one_press_and_the_ones_before_it_are_kept_as_they_were_left() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.click("duel:test");
    assert!(!t.window.says("Previous hand"), "nothing to go back to yet");
    let mut left = Vec::new();
    for i in 0..4 {
        if i > 0 {
            t.pass(50);
            t.click("duel:bar:hand");
        }
        t.played("draw");
        left.push((t.hand(0), t.log()));
        assert_eq!((left[i].0.len(), t.state().solo), (6, true));
    }
    let why = |t: &Table, name: &str| t.window.why_not(name);
    assert_eq!(why(&t, "duel:bar:hand:after").as_deref(), Some("This is the last hand drawn"));
    let place = t.window.at("duel:bar:hand:before");
    for i in [2, 1, 0] {
        t.click("duel:bar:hand:before");
        assert!(t.window.says(&format!("Hand {} of 4", i + 1)));
        assert_eq!(t.window.at("duel:bar:hand:before"), place, "pressed twice in one place, it does one thing");
        assert_eq!((t.hand(0), t.log()), left[i]);
    }
    assert_eq!(why(&t, "duel:bar:hand:before").as_deref(), Some("This is the first hand"));
    t.click("duel:bar:hand:after");
    assert_eq!((t.hand(0), t.log()), left[1]);
    // A new one from the middle loses none of the others.
    t.click("duel:bar:hand");
    for i in [3, 2, 1, 0] {
        t.click("duel:bar:hand:before");
        assert_eq!((t.hand(0), t.log()), left[i]);
    }
    // Another duel is another matter.
    t.click("duel:bar:new");
    t.click("duel:setup:deal");
    assert!(!t.window.says("Previous hand") && !t.window.says("Next hand"));
}

/// However often a hand is gone back to, it is one replay, as it was left last; and each that was played is one (B1705).
#[test]
fn a_test_hand_is_one_replay_however_often_it_is_gone_back_to() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let steps = |t: &mut Table| {
        t.duels(|d, _| d.load_replays());
        let mut all: Vec<usize> = t.duel().library.replays.iter().map(|r| r.entries).collect();
        all.sort_unstable();
        all
    };
    t.click("duel:test");
    t.played("lp -100");
    t.pass(50);
    t.click("duel:bar:hand");
    assert_eq!(steps(&mut t), [1]);
    for played in 2..5 {
        t.pass(50);
        t.click("duel:bar:hand:before");
        t.played("lp -100");
        t.pass(50);
        t.click("duel:bar:hand:after");
        assert_eq!(steps(&mut t), [played], "the hand as it was left last, and the one not played is none");
    }
    // The second hand, played and turned away from, is kept though another duel lets go of it.
    t.played("lp -100");
    t.played("lp -100");
    t.pass(50);
    t.click("duel:bar:hand:before");
    assert_eq!(steps(&mut t), [2, 4]);
    // What the person has made theirs is not written over: the hand is another replay beside it.
    let first = t.duel().library.replays.iter().find(|r| r.entries == 4).expect("the first hand").id.clone();
    t.duels(|d, _| {
        assert!(d.open_replay(&first, None));
        d.annotate("Here it was lost");
        d.close_replay();
    });
    t.played("lp -100");
    t.pass(50);
    t.click("duel:bar:hand:after");
    assert_eq!(steps(&mut t), [2, 5, 5]);
    t.duels(|d, _| assert!(d.open_replay(&first, None)));
    let kept = format!("{:?}", t.duel().replay.as_ref().expect("a replay").record.entries);
    assert!(kept.contains("Here it was lost"), "{kept}");
}

#[test]
fn a_new_hand_is_dealt_from_the_deck_as_the_builder_has_it_now() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.click("duel:test");
    t.window.hands.app.builder.deck.main.truncate(12);
    t.click("duel:bar:hand");
    assert_eq!(t.pile(0, PileKind::Deck).len(), 7);
}

#[test]
fn two_at_the_table_have_no_new_hand() {
    let mut t = Table::desk();
    assert!(!t.window.says("New hand"));
    t.duels(|d, _| assert!(!d.state().expect("a duel").solo));
}

#[test]
fn a_phone_has_the_other_hands_on_the_page_and_new_duel_under_table() {
    for (tall, size) in [(true, (1080, 2400)), (false, (2400, 1080))] {
        let mut t = Table::bare(Form::Phone { tall }, size, 2.625);
        t.click("duel:test");
        let first = t.hand(0);
        t.pass(50);
        t.click("duel:bar:hand");
        assert!(!t.window.has("duel:bar:new"));
        t.click("duel:bar:table");
        assert!(t.window.menu().iter().any(|row| row.starts_with("New duel")), "{:?}", t.window.menu());
        t.key("escape");
        let line = |name: &str| t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
        assert!((line("duel:bar:hand")[1] - line("duel:bar:log")[1]).abs() < 40.0, "the bar is one line");
        assert!(t.window.why_not("duel:bar:hand:after").is_some());
        if tall {
            assert!(t.window.says("Hand 2 of 2"));
        } else {
            let (new, before, after) =
                (line("duel:bar:hand"), line("duel:bar:hand:before"), line("duel:bar:hand:after"));
            assert!((new[1] - before[1]).abs() < 2.0 && new[2] <= before[0] && after[2] <= size.0 as f32);
        }
        t.tap("duel:bar:hand:before");
        assert_eq!(t.hand(0), first, "upright: {tall}");
    }
}

#[test]
fn a_new_duel_is_a_test_hand_of_the_builders_deck_until_something_else_is_asked() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.keep("a", "Made-up One", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9], None);
    // The deck last played is not the one being worked on.
    t.window.hands.app.update_settings(|s| s.duel.deck_id = Some("a".into()));
    t.click("duel:bar:new");
    assert!(t.window.says("Your deck, shuffled, and five cards drawn. No one is across the table."));
    t.click("duel:setup:deal");
    assert!(t.state().solo);
    let main = t.window.hands.app.builder.deck.main.len();
    assert_eq!((t.hand(0).len(), t.pile(0, PileKind::Deck).len()), (5, main - 5));
}

#[test]
fn both_sides_are_remembered_and_a_friend_is_on_another_device() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.keep("b", "Made-up Two", &[10, 11, 12, 13, 14, 15, 16, 17, 18, 19], None);
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    t.click("duel:setup:theirs");
    t.choose("Made-up Two");
    // Looked at a test hand and came back: the deck across the table is the one chosen.
    t.click("duel:setup:who:0");
    t.click("duel:setup:who:1");
    assert!(t.window.says("Made-up Two\u{2026}"));
    t.click("duel:setup:deal");
    t.click("duel:bar:new");
    assert!(t.window.says("Across the table") && t.window.says("Made-up Two\u{2026}"));
    t.click("duel:setup:who:3");
    assert!(t.window.says("Open a table here") && t.window.says("Join their table"));
    assert!(!t.window.says("Shuffle and draw"));
}

#[test]
fn cancel_and_esc_leave_the_table_as_it_was() {
    let mut t = Table::desk();
    let log = t.log();
    t.key("ctrl shift n");
    t.click("duel:setup:cancel");
    t.key("ctrl shift n");
    t.key("escape");
    assert!(!t.window.says("Shuffle and draw"));
    assert_eq!(t.log(), log);
}

#[test]
fn a_roll_is_thrown_by_each_seat_and_its_winner_chooses() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut dealt = header(&t.window);
    dealt.opening_roll = true;
    t.duels(|d, app| d.start(app, &dealt));
    assert!(t.window.says("Opening roll"), "{:?}", t.window.said());
    let throw =
        |seat: i32, a: i32, b: i32| DuelAction::OpeningRoll(OpeningRoll { seat, values: vec![a, b], toss: None });
    t.duels(|d, app| d.act(app, &[throw(0, 2, 3), throw(1, 1, 4)], None));
    assert!(t.window.mentions("A tie at 5"), "{:?}", t.window.said());
    t.duels(|d, app| d.act(app, &[throw(0, 2, 3), throw(1, 6, 4)], None));
    assert!(t.window.says("Sam wins the roll: first or second?"), "{:?}", t.window.said());
    t.click("duel:opening:first");
    assert_eq!((t.state().active, t.state().turn), (1, 1));
    assert!(!t.window.mentions("Opening roll"), "the panel goes with the choice");
}

// ---- what is kept

#[test]
fn the_duel_in_play_is_kept_as_it_goes_and_read_back() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.put(uid, zone(0, ZoneKind::Monster, 3));
    t.played("lp -700");
    t.key("ctrl z");
    let log = t.log();
    assert_eq!(std::fs::read_to_string(file(&t, "current.json")).expect("kept"), log, "the file is the log");
    t.opened_again();
    assert_eq!(t.log(), log);
    assert_eq!(t.zone(0, ZoneKind::Monster, 3), Some(uid));
    t.key("ctrl shift z");
    assert_eq!(t.state().seats[0].lp, 7300, "what was taken back can still be put back");
}

/// `HeldDuelFilesTest.aRulingIsNeverWrittenOverRulingsThatCannotBeRead`.
#[test]
fn a_ruling_is_never_written_over_rulings_that_cannot_be_read() {
    let mut t = Table::desk();
    t.line("/ruling the dice pick who starts");
    let kept = std::fs::read(file(&t, "rulings.json")).expect("kept");
    std::fs::write(file(&t, "rulings.json"), [0xff, 0xfe]).expect("spoilt");
    t.opened_again();
    let entries = t.entries();
    t.key("ctrl enter");
    t.window.typed("/ruling best of three");
    t.window.key("enter");
    assert!(t.window.mentions("nothing was written and they are as they were"), "{:?}", t.window.said());
    assert_eq!(std::fs::read(file(&t, "rulings.json")).expect("there"), [0xff, 0xfe]);
    assert!(t.duel().rulings.rulings.is_empty() && t.entries() == entries, "nor is it said as agreed");
    std::fs::write(file(&t, "rulings.json"), kept).expect("back");
    // The line is still in its box: Enter again.
    t.window.key("enter");
    t.still();
    let texts: Vec<_> = t.duel().rulings.rulings.iter().map(|r| r.text.clone()).collect();
    assert_eq!(texts, ["the dice pick who starts", "best of three"]);
    let kept = std::fs::read_to_string(file(&t, "rulings.json")).expect("kept");
    assert!(kept.contains("the dice") && kept.contains("best of three"), "{kept}");
}

/// `HeldDuelFilesTest.aRulingThatCannotBeWrittenIsNotShownAsKept`.
#[test]
fn a_ruling_that_cannot_be_written_is_not_shown_as_kept() {
    let mut t = Table::desk();
    t.line("/ruling the dice pick who starts");
    // What it is written through first cannot be made: a folder stands at each name it could have.
    let beside = |n: u32| file(&t, &format!("rulings.json.writing-{}-{n}.tmp", std::process::id()));
    let in_the_way: Vec<_> = (0..4_000).map(beside).collect();
    for at in &in_the_way {
        std::fs::create_dir(at).expect("made");
    }
    let entries = t.entries();
    t.key("ctrl enter");
    t.window.typed("/ruling best of three");
    t.window.key("enter");
    assert!(t.window.mentions("could not be written just now"), "{:?}", t.window.said());
    let texts = |t: &Table| t.duel().rulings.rulings.iter().map(|r| r.text.clone()).collect::<Vec<_>>();
    assert!(texts(&t) == ["the dice pick who starts"] && t.entries() == entries, "nor is it said as agreed");
    let id = t.duel().rulings.rulings[0].id.clone();
    assert!(!t.duels(|d, _| d.forget_ruling(&id)), "one that cannot be forgotten stays");
    assert_eq!(texts(&t), ["the dice pick who starts"]);
    for at in &in_the_way {
        std::fs::remove_dir(at).expect("gone");
    }
    t.window.key("enter");
    t.still();
    assert_eq!(texts(&t), ["the dice pick who starts", "best of three"]);
}

#[test]
fn a_duel_it_cannot_read_is_set_aside_whole_and_the_next_is_kept() {
    let mut t = Table::desk();
    let path = file(&t, "current.json");
    let aside = path.parent().and_then(std::path::Path::parent).expect("the folder").join("backups/unread");
    for odd in [&b"{\"not\": \"a duel this version knows\""[..], b"[]", b"{\xff\xfe"] {
        std::fs::write(&path, odd).expect("written");
        t.opened_again();
        assert!(t.duel().game.is_none());
        assert!(t.note().contains("it is kept in backups/unread"), "{}", t.note());
        let kept = |file: std::io::Result<std::fs::DirEntry>| {
            let file = file.expect("a file").path();
            // Sync goes by the documents there, whose names end so.
            assert!(file.extension().is_some_and(|ends| ends == "txt"), "{file:?}");
            std::fs::read(file).expect("read")
        };
        assert!(std::fs::read_dir(&aside).expect("there").map(kept).any(|bytes| bytes == odd), "byte for byte");
        let dealt = header(&t.window);
        t.duels(|d, app| d.start(app, &dealt));
        t.key("d");
        t.opened_again();
        assert_eq!(t.hand(0).len(), 6, "the next duel is kept");
    }
}

#[test]
fn a_duel_that_cannot_be_set_aside_is_left_alone_and_said() {
    let mut t = Table::desk();
    let path = file(&t, "current.json");
    let odd = "{\"not\": \"a duel this version knows\"";
    std::fs::write(&path, odd).expect("written");
    // As with no room for it.
    let backups = path.parent().and_then(std::path::Path::parent).expect("the folder").join("backups");
    let _ = std::fs::remove_dir_all(&backups);
    std::fs::write(&backups, "in the way").expect("written");
    t.opened_again();
    assert!(t.duel().game.is_none());
    assert!(t.note().contains("The duel left in play cannot be read by this version."), "{}", t.note());
    // A new duel is played all the same, and that file is never written over.
    let dealt = header(&t.window);
    t.duels(|d, app| d.start(app, &dealt));
    t.key("d");
    assert_eq!(t.hand(0).len(), 6);
    assert_eq!(std::fs::read_to_string(&path).expect("there"), odd);
}

/// What a power cut can leave: there is nothing in it to lose, and it keeps no duel from being kept.
#[test]
fn a_duel_s_file_of_nothing_is_none() {
    for nothing in ["", " \n", "\0\0\0"] {
        let mut t = Table::desk();
        let path = file(&t, "current.json");
        std::fs::write(&path, nothing).expect("written");
        t.opened_again();
        assert!(t.duel().game.is_none());
        assert!(!t.note().contains("cannot be read"), "{}", t.note());
        let dealt = header(&t.window);
        t.duels(|d, app| d.start(app, &dealt));
        t.key("d");
        t.still();
        assert!(std::fs::read_to_string(&path).expect("there").contains("entries"), "{nothing:?}");
    }
}

#[test]
fn a_ruling_agreed_is_kept_read_beside_its_card_and_forgotten() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.put(uid, zone(0, ZoneKind::Monster, 2));
    let name = t.name(uid);
    t.line(&format!("/ruling {name}: it stays face-up"));
    t.click_at(t.card(uid), Button::Primary);
    assert!(t.window.says("Ruling") && t.window.says("it stays face-up"), "{:?}", t.window.said());
    let kept = std::fs::read_to_string(file(&t, "rulings.json")).expect("kept");
    assert!(kept.contains("it stays face-up"));
    let id = t.duel().rulings.rulings[0].id.clone();
    t.opened_again();
    t.click_at(t.card(uid), Button::Primary);
    assert!(t.window.says("it stays face-up"));
    t.click(&format!("duel:ruling:{id}"));
    assert!(!t.window.says("Ruling"));
    assert!(!std::fs::read_to_string(file(&t, "rulings.json")).expect("kept").contains("it stays face-up"));
}

// ---- life points, conceding, the end

#[test]
fn life_points_change_by_a_chip_and_by_what_is_typed() {
    let mut t = Table::desk();
    t.click("duel:score:1");
    assert_eq!(t.duel().lp_pad, Some(1));
    assert_eq!(t.duel_writing().as_deref(), Some(""), "its field has the keys");
    t.window.typed("-800");
    t.key("enter");
    assert_eq!((t.state().seats[1].lp, t.state().seats[0].lp), (7200, 8000), "the seat whose pad it was");
    assert_eq!(t.duel().lp_pad, None);
    t.click("duel:score:0");
    let chips: Vec<String> = t.window.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
    let chip = chips.iter().find(|n| n.starts_with("duel:lp:-")).expect("a chip that takes some").clone();
    let less: i32 = chip.trim_start_matches("duel:lp:").parse().expect("a number");
    t.click(&chip);
    assert_eq!(t.state().seats[0].lp, 8000 + less);
}

#[test]
fn conceding_is_asked_first_and_ends_the_duel() {
    let mut t = Table::desk();
    t.click("duel:score:0");
    t.click("duel:concede");
    assert_eq!(t.state().conceded, None, "asked first");
    t.click("duel:concede:no");
    assert!(t.state().conceded.is_none() && !t.window.has("duel:concede:yes"));
    // Asked again by a pad opened again, with nothing typed left in it.
    t.click("duel:concede");
    t.click("duel:lp:field");
    t.window.typed("12");
    t.click("duel:score:0");
    assert_eq!(t.duel().lp_pad, None, "the score that opened it shuts it");
    t.click("duel:score:0");
    assert!(!t.window.has("duel:concede:yes") && t.duel_writing().as_deref() == Some(""));
    t.click("duel:concede");
    t.click("duel:concede:yes");
    assert_eq!(t.state().conceded, Some(0));
    assert!(t.window.mentions("Sam wins"), "{:?}", t.window.said());
    assert!(t.window.says("New duel starts another; Undo takes it back."));
    t.click("duel:bar:undo");
    assert!(t.state().conceded.is_none() && !t.window.mentions("Sam wins"));
}

/// Who won, and what comes after, stand over the table's top edge and leave the table in sight, however narrow it is.
#[test]
fn a_duel_that_has_ended_leaves_its_table_in_sight_on_a_phone() {
    for wide in [720, 822, 960] {
        let mut t = Table::new(Form::Phone { tall: true }, (wide, 1600), 2.0);
        t.duels(|d, app| d.do_one(app, DuelAction::Concede(Concede { seat: 0 })));
        t.window.settled();
        let page = t.window.hands.page.said();
        let tall = |words: &str| {
            let all = page.all();
            let said =
                all.iter().find(|said| said.name.contains(words)).unwrap_or_else(|| panic!("{:?}", t.window.said()));
            said.at[3] - said.at[1]
        };
        // Two lines of twenty at the most.
        let both = [tall("wins the duel"), tall("New duel starts another")];
        assert!(both.iter().all(|tall| *tall <= 80.0), "{wide}: {both:?}");
    }
}

// ---- the log

#[test]
fn the_log_says_each_move_and_follows_the_last() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let name = t.name(uid);
    t.put(uid, zone(0, ZoneKind::Monster, 2));
    assert!(t.window.says(&format!("Robin Special Summons {name} from the hand to M3")), "{:?}", t.window.said());
    for _ in 0..40 {
        t.duels(|d, app| d.say(app, "still here"));
    }
    t.key("d");
    let last = t.window.said().iter().rev().find(|w| w.contains("draws")).cloned();
    assert!(last.is_some(), "the newest line is in sight");
    // Scrolled up it stays where it is read.
    let lines = t.window.hands.page.whole("scroll:duel:log").expect("the list");
    let at = (f32::midpoint(lines[0], lines[2]), lines[1] + 60.0);
    t.wheel(at, -30.0);
    let first = format!("Robin Special Summons {name} from the hand to M3");
    assert!(t.window.says(&first), "{:?}", t.window.said());
    let cards = t.hand(0).len();
    t.key("d");
    assert_eq!(t.hand(0).len(), cards + 1);
    assert!(t.window.says(&first), "and a move made since does not take the reader away");
}

/// A move at the end of the log lays the page out once, where it took a second time to go on to the new line; and what is
/// drawn is, pixel for pixel, the page laid out afresh.
#[test]
fn a_move_lays_the_page_out_once_and_as_afresh() {
    let mut t = Table::desk();
    let moves = 60;
    let mut again = 0;
    for i in 0..moves {
        t.duels(|d, app| d.say(app, &format!("line {i}{}", " and more of it".repeat(i % 9))));
        let hands = &mut t.window.hands;
        let (width, height) = hands.size;
        let mut page = hands.shell.lay_out(&hands.kit, &hands.app, width, height);
        let drawn = neue_pages::shell::Drawn { placed: &page, size: hands.size, density: hands.kit.density };
        again += i32::from(hands.shell.settle(&mut hands.app, &drawn));
        let (at, most) = page.scroll("scroll:duel:log").expect("the log");
        assert_eq!(at, most, "line {i} is in sight");
        hands.lay_out();
        let once = common::window::painted((width, height), |canvas| page.paint(canvas));
        let afresh = common::window::painted((width, height), |canvas| hands.page.paint(canvas));
        assert!(once == afresh, "line {i} is drawn as it is afresh");
        t.window.settled();
    }
    assert_eq!(again, 0, "of {moves} moves, those the page was laid out again for");
}

/// The log of a window made wider and narrower stands as the log of one that was always as wide: how tall a line is, is kept
/// for the widths it is as tall at.
#[test]
fn a_log_whose_window_is_resized_stands_as_one_that_never_was() {
    let sized = |width: i32| {
        let mut t = Table::new(Form::Desk, (width, 700), 1.0);
        t.duels(|d, app| {
            for n in 1..=90_i32 {
                if n % 3 == 0 {
                    d.say(app, &"still here at the table ".repeat(usize::try_from(n % 7).expect("a few") + 1));
                } else {
                    let lp = Lp { seat: n % 2, delta: 0, set: Some(n * n * n) };
                    assert!(d.act(app, &[DuelAction::Lp(lp)], Some(0)));
                }
            }
        });
        t
    };
    let shown = |t: &mut Table, by: i32| {
        t.window.hands.app.scrolls.insert("scroll:duel:log".into(), by as f32);
        t.window.settled();
        let size = t.window.hands.size;
        let list = t.window.hands.page.whole("scroll:duel:log").expect("the list");
        // The log alone, from where its words begin: the cards beside it had further to come.
        let drawn = common::window::painted(size, |canvas| {
            canvas.clip_rect(skia_safe::Rect::new(list[0] + 12.0, list[1], list[2], list[3]), None, false);
            t.window.hands.page.paint(canvas);
        });
        (t.window.hands.page.scroll("scroll:duel:log").expect("it scrolls"), drawn)
    };
    let mut t = sized(1366);
    let mut rails = std::collections::BTreeSet::new();
    for width in [1352, 1300, 1160, 1161, 1240, 1500, 1920, 1100, 1366] {
        t.window.hands.size.0 = width;
        t.window.settled();
        t.still();
        let mut fresh = sized(width);
        let list = fresh.window.hands.page.whole("scroll:duel:log").expect("the list");
        rails.insert((list[2] - list[0]) as i32);
        for by in [0, 400, 1_100, 9_000] {
            let (was, now) = (shown(&mut fresh, by), shown(&mut t, by));
            assert_eq!(was.0, now.0, "{width} wide, scrolled by {by}");
            assert!(was.1 == now.1, "{width} wide, scrolled by {by}: drawn as in a window that was always so");
        }
    }
    assert!(rails.len() > 3, "the rail is as wide as its window lets it be: {rails:?}");
}

/// A frame lays out the lines in view and few more, wherever a log of 300 entries is scrolled to, and every one of them can
/// be scrolled to and stands under the one before it.
#[test]
fn of_a_long_log_only_the_lines_in_view_are_laid_out() {
    let mut t = Table::desk();
    t.duels(|d, app| {
        for n in 1..=300 {
            // Some of it said, in words long enough to be broken into lines.
            if n % 7 == 0 {
                d.say(app, &"still here ".repeat(12));
            } else {
                assert!(d.act(app, &[DuelAction::Lp(Lp { seat: n % 2, delta: 0, set: Some(n) })], Some(0)));
            }
        }
    });
    let entries = t.entries();
    assert!(entries >= 300, "{entries}");
    let list = t.window.hands.page.whole("scroll:duel:log").expect("the list");
    let laid = |t: &Table| -> Vec<(usize, [f32; 4])> {
        (0..entries).filter_map(|i| Some((i, t.window.hands.page.whole(&format!("duel:line:{i}"))?))).collect()
    };
    let (_, most) = t.window.hands.page.scroll("scroll:duel:log").expect("it scrolls");
    assert!(most as f32 > 5.0 * (list[3] - list[1]), "{most}");
    let mut seen = vec![None; entries];
    for by in (0..=most).step_by(97).chain([most, most * 2]) {
        t.window.hands.app.scrolls.insert("scroll:duel:log".into(), by as f32);
        t.window.settled();
        let laid = laid(&t);
        assert!((10..120).contains(&laid.len()), "{} lines laid out at {by}", laid.len());
        for (i, at) in laid {
            // Where it stands in the list, whatever that is scrolled by.
            let top = at[1] + by.min(most) as f32;
            assert!(seen[i].is_none_or(|was: (f32, f32)| was == (top, at[3] - at[1])), "line {i} moved at {by}");
            seen[i] = Some((top, at[3] - at[1]));
        }
    }
    // Whoever reads near its beginning is left there as more is said: the lines far below are not laid out, and count.
    t.window.hands.app.scrolls.insert("scroll:duel:log".into(), 0.0);
    t.window.settled();
    t.duels(|d, app| d.say(app, "one more"));
    assert_eq!(t.window.hands.page.scroll("scroll:duel:log").expect("it scrolls").0, 0);
    let stands: Vec<(f32, f32)> = seen.into_iter().flatten().collect();
    assert!(stands.len() >= 300 - 300 / 7, "every move was in view somewhere: {}", stands.len());
    let between: Vec<f32> = stands.windows(2).map(|two| two[1].0 - two[0].0 - two[0].1).collect();
    assert!(between.iter().all(|room| *room >= 0.0), "one under another");
    assert!(between.iter().any(|room| *room > 1.5 * stands[0].1), "what was said takes the lines it takes");
}

#[test]
fn a_log_told_a_few_lines_at_once_goes_on_to_the_last_and_told_many_stays_where_it_was() {
    let told = |lines: i32| {
        let mut t = Table::desk();
        for i in 0..40 {
            t.duels(|d, app| d.say(app, &format!("line {i}")));
        }
        assert!(t.window.mentions("line 39"));
        t.duels(|d, app| {
            for i in 40..40 + lines {
                d.say(app, &format!("line {i}"));
            }
        });
        t.window.mentions(&format!("line {}", 39 + lines))
    };
    assert!(told(3));
    assert!(!told(4));
}

#[test]
fn a_line_picked_takes_the_next_move_into_the_past() {
    let mut t = Table::desk();
    let (first, second) = (t.held(0, true, 0), t.held(0, true, 1));
    t.put(first, zone(0, ZoneKind::Monster, 0));
    t.played("lp -100");
    let at = t.entries() - 2;
    t.click(&format!("duel:line:{at}"));
    assert_eq!(t.duel().log_pick, vec![i32::try_from(at).expect("a line")]);
    t.click("duel:log:insert");
    assert!(t.window.mentions("Your next move goes in after line"), "{:?}", t.window.said());
    t.put(second, zone(0, ZoneKind::Monster, 1));
    let game = t.duel().game.clone().expect("a duel");
    let put = matches!(&game.entries[at + 1].action, DuelAction::Move(m) if m.uid == second);
    assert!(put, "it went in behind the line picked");
    assert_eq!(t.state().seats[0].lp, 7900, "and what came after still stands");
    assert_eq!(t.duel().insert_after, None, "once");
    // Cleared, nothing waits to go into the past.
    t.click("duel:log:insert");
    t.click("duel:log:clear");
    assert_eq!((t.duel().insert_after, t.duel().log_pick.len()), (None, 0));
}

#[test]
fn a_move_that_no_longer_fits_stays_in_the_log_and_says_so() {
    let mut t = Table::desk();
    let (first, second) = (t.held(0, true, 0), t.held(0, true, 1));
    t.played("lp -100");
    t.put(first, zone(0, ZoneKind::Monster, 0));
    let at = t.entries() - 2;
    t.click(&format!("duel:line:{at}"));
    t.click("duel:log:insert");
    t.put(second, zone(0, ZoneKind::Monster, 0));
    assert_eq!(t.zone(0, ZoneKind::Monster, 0), Some(second));
    assert!(t.window.mentions(", no longer fits"), "{:?}", t.window.said());
    assert!(t.hand(0).contains(&first));
}

#[test]
fn a_line_that_cannot_be_read_whole_moves_nothing_and_stays_to_be_put_right() {
    let mut t = Table::desk();
    let log = t.log();
    t.key("ctrl enter");
    t.window.typed("/send h1 gy; send h9 gy");
    t.key("enter");
    assert_eq!(t.log(), log);
    assert!(t.note().starts_with("Move 2"), "{}", t.note());
    assert_eq!(t.duel_writing().as_deref(), Some("/send h1 gy; send h9 gy"));
}

#[test]
fn undo_and_redo_say_why_they_cannot() {
    let mut t = Table::desk();
    assert_eq!(t.window.why_not("duel:bar:undo").as_deref(), Some("Nothing to take back"));
    t.key("d");
    assert_eq!(t.window.why_not("duel:bar:undo"), None);
    assert_eq!(t.window.why_not("duel:bar:redo").as_deref(), Some("Nothing to put back"));
    t.click("duel:bar:undo");
    assert_eq!(t.hand(0).len(), 5);
    t.click("duel:bar:redo");
    assert_eq!(t.hand(0).len(), 6);
}

// ---- turns, the chain

#[test]
fn a_turn_ended_draws_for_the_next_and_the_setting_stops_it() {
    let mut t = Table::desk();
    t.click("duel:phase:end");
    assert_eq!((t.state().turn, t.state().active, t.state().phase), (2, 1, DuelPhase::Draw));
    assert_eq!(t.hand(1).len(), 6, "its draw is done");
    t.key("ctrl z");
    assert_eq!((t.hand(1).len(), t.state().turn), (5, 2), "the draw is a step of its own");
    t.key("ctrl z");
    assert_eq!((t.hand(1).len(), t.state().turn), (5, 1));
    t.window.hands.app.update_settings(|s| s.duel.auto_draw = false);
    t.click("duel:phase:end");
    assert_eq!((t.hand(1).len(), t.state().turn), (5, 2));
}

#[test]
fn a_chain_is_built_resolved_newest_first_and_cleared() {
    let mut t = Table::desk();
    let trap = t.held(0, false, 0);
    let other = t.held(1, false, 0);
    for (uid, seat) in [(trap, 0), (other, 1)] {
        t.put(uid, zone(seat, ZoneKind::Spell, 1));
        t.duels(|d, app| {
            let link = neue_core::duel::action::ChainAdd { seat, uid: Some(uid), note: "".into(), targets: Vec::new() };
            d.act(app, &[DuelAction::ChainAdd(link)], Some(seat))
        });
    }
    assert_eq!(t.state().chain.len(), 2);
    assert!(t.window.mentions(&format!("2  {}", t.name(other))), "{:?}", t.window.said());
    t.click_at(t.spot(DuelSpot::Chain), Button::Primary);
    assert_eq!(t.state().chain.iter().map(|l| l.uid).collect::<Vec<_>>(), [Some(trap)]);
    t.click_at(t.spot(DuelSpot::Chain), Button::Secondary);
    assert!(t.state().chain.is_empty());
}

#[test]
fn a_links_menu_is_walked_and_done_by_the_keys() {
    let mut t = Table::desk();
    let trap = t.held(0, false, 0);
    t.duels(|d, app| {
        let link = neue_core::duel::action::ChainAdd { seat: 0, uid: Some(trap), note: "".into(), targets: Vec::new() };
        d.act(app, &[DuelAction::ChainAdd(link)], Some(0))
    });
    t.walk(|t| matches!(t.duel().focus(), Some(neue_core::layout::duel_focus::FocusSlot::Link(0))), "the chain");
    t.key("enter");
    assert_eq!(t.duel().chain_menu, Some(0));
    assert!(t.window.says("Negate") && t.window.says("Target with it"));
    t.key("down");
    assert_eq!(t.duel().chain_cursor, 1);
    t.key("enter");
    assert!(t.state().chain[0].negated, "the second is Negate");
    let well = t.window.said().iter().any(|w| w.starts_with("1  ") && w.ends_with(" \u{b7} negated"));
    assert!(well, "{:?}", t.window.said());
    assert_eq!(t.duel().chain_menu, None);
    t.key("enter");
    assert!(t.window.says("Resolve") && !t.window.says("Negate"), "never twice");
}

// ---- the menus and the bar

#[test]
fn every_row_of_the_table_menu_does_what_it_says() {
    let mut t = Table::desk();
    t.click("duel:bar:table");
    let rows = t.window.hands.app.menu.as_ref().expect("the menu").rows.len();
    assert!(rows > 14, "{:?}", t.window.menu());
    let read = |t: &Table| {
        t.window.menu().iter().filter(|row| row.starts_with("The card") || row.starts_with("Log and")).count()
    };
    assert_eq!(read(&t), 0, "both stand beside the table: {:?}", t.window.menu());
    for i in 0..rows {
        let mut t = Table::desk();
        t.click("duel:bar:table");
        let entry = t.window.hands.app.menu.as_ref().expect("the menu").rows[i].entry.clone();
        let before = (t.window.hands.app.settings().duel.clone(), t.bottom(), t.state().conceded, t.duel().drawer);
        t.choose(&entry.label);
        let after = (t.window.hands.app.settings().duel.clone(), t.bottom(), t.state().conceded, t.duel().drawer);
        let opened = t.window.hands.app.top_dialog().is_some();
        assert!(before != after || opened, "{:?} did nothing and said nothing", entry.label);
        assert!(t.window.hands.app.menu.is_none(), "{:?} leaves the menu open", entry.label);
    }
}

#[test]
fn the_seat_the_sides_and_the_eyes_change_what_is_shown() {
    let mut t = Table::desk();
    let theirs = t.name(t.hand(1)[0]);
    assert!(t.window.says(&theirs), "both hands are face-up to begin with");
    t.click("duel:bar:seat");
    assert_eq!(t.bottom(), 1);
    assert!(t.window.says("Seat: Sam"));
    t.click("duel:bar:seat");
    t.key("v");
    assert!(!t.window.says(NAMES[1]), "one player's table");
}

#[test]
fn a_phase_is_pressed_and_the_other_seat_asks() {
    let mut t = Table::desk();
    let log = t.log();
    t.click("duel:phase:0");
    assert_eq!(t.log(), log, "the phase now is not gone to");
    t.click("duel:phase:1");
    assert_eq!(t.state().phase, DuelPhase::Standby);
    // Typed from the other chair a phase is asked for, and the turn player answers.
    t.key("tab");
    t.line("/m1");
    assert_eq!(t.state().phase, DuelPhase::Standby, "asked, not moved");
    assert!(t.window.says("Sam asks to go to the Main 1 Phase"), "{:?}", t.window.said());
    t.click("duel:ask:no");
    assert!(t.state().proposal.is_none() && t.state().phase == DuelPhase::Standby);
    t.line("/m1");
    t.click("duel:ask:yes");
    assert!(t.state().proposal.is_none() && t.state().phase == DuelPhase::Main1);
    t.line("/end");
    assert!(t.window.says("Sam asks to end the turn"));
    t.click("duel:ask:yes");
    assert_eq!((t.state().turn, t.state().active), (2, 1));
}

// ---- a finger's own

#[test]
fn a_narrow_tables_next_steps_through_the_turn_and_out_of_it() {
    let mut t = Table::phone();
    for phase in &DuelPhase::ENTRIES[1..] {
        t.tap("duel:phase:next");
        assert_eq!(t.state().phase, *phase);
    }
    assert_eq!(t.state().turn, 1);
    t.tap("duel:phase:next");
    assert_eq!((t.state().turn, t.state().active), (2, 1));
}

/// A hand's cards are small on a phone, and which one it is was three presses to learn. A card face down across the table is
/// nobody's to name.
#[test]
fn what_a_card_can_do_is_headed_by_its_name_on_a_phone() {
    let mut t = Table::phone();
    let uid = t.held(0, true, 0);
    let name = t.name(uid);
    let headed = |t: &Table| t.window.hands.page.whole("duel:verb:name");
    let times = |t: &Table| t.window.said().iter().filter(|said| **said == name).count();
    let before = times(&t);
    assert!(headed(&t).is_none());
    t.tap_at(t.card(uid));
    let head = headed(&t).expect("a name over what it can do");
    assert_eq!(times(&t), before + 1, "{:?}", t.window.said());
    // It is no way to do anything, and lets nothing under it be pressed.
    let logged = t.log();
    t.tap_at((f32::midpoint(head[0], head[2]), f32::midpoint(head[1], head[3])));
    assert!(t.log() == logged && t.duel().verbs_shown());
    let far = t.state().seat(1).expect("a seat").pile(PileKind::Hand)[0];
    let set = neue_core::duel::action::Move {
        uid: far,
        to: zone(1, ZoneKind::Monster, 2),
        pos: Some(neue_core::board::board_card::CardPosition::FaceDownDef),
        how: None,
        over: false,
    };
    t.duels(|d, app| {
        d.clear_selection();
        d.act(app, &[DuelAction::Move(set)], Some(1));
        d.clear_selection();
    });
    t.pass(10_000);
    t.tap_at(t.card(far));
    assert!(t.duel().inspected == Some(far) && t.window.says("Target"), "{:?}", t.window.said());
    // Both hands lie open at this table until it is set to show each player their own.
    assert!(headed(&t).is_some());
    t.duels(|d, _| d.clear_selection());
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.pass(1_000);
    t.tap_at(t.card(far));
    assert!(t.duel().inspected == Some(far) && t.window.says("Target"), "{:?}", t.window.said());
    assert!(headed(&t).is_none(), "{:?}", t.window.said());
}

/// Lying down the card is read beside the table, and its name was under the picture and out of sight.
#[test]
fn a_card_read_on_a_phone_lying_down_begins_with_its_name() {
    let mut t = Table::new(Form::Phone { tall: false }, (1600, 720), 2.0);
    let uid = t.held(0, true, 0);
    let name = t.name(uid);
    t.tap_at(t.card(uid));
    let rail = t.window.hands.rect("scroll:duel:card");
    let page = t.window.hands.page.said();
    let said = page.all().into_iter().filter(|said| said.name == name).map(|said| said.at).collect::<Vec<_>>();
    let within = |at: &[f32; 4]| at[0] >= rail[0] && at[2] <= rail[2] && at[1] >= rail[1] && at[3] <= rail[3];
    assert!(said.iter().any(within), "{said:?} in {rail:?}");
    // Scrolled to its end, the next one begins with its name again; the same one stays where it was.
    t.window.hands.app.scrolls.insert("scroll:duel:card".into(), 90.0);
    t.window.settled();
    assert!(t.window.hands.page.scroll("scroll:duel:card").expect("it scrolls").0 > 0);
    let other = t.held(0, true, 1);
    t.tap_at(t.card(other));
    t.window.settled();
    assert_eq!(t.window.hands.page.scroll("scroll:duel:card").expect("it scrolls").0, 0);
}

/// A card's text on a phone runs past the drawer's foot, and is read to its end (B1033). Its figures, which the table has no
/// room for there, stand over it.
#[test]
fn a_long_card_is_read_to_its_end_in_a_phones_drawer() {
    let mut t = Table::phone();
    let uid = t.held(0, true, 0);
    let code = t.state().card(uid).expect("a card").code;
    let mut cards = t.window.hands.app.builder.cards.cards().to_vec();
    let card = cards.iter_mut().find(|c| c.id.0 == code).expect("in the pool");
    card.description = "One more sentence of a long card. ".repeat(40) + "The end.";
    (card.atk, card.def, card.level, card.link_value) = (Some(1_000), Some(1_900), Some(4), None);
    card.frame_type = "effect".into();
    t.window.hands.app.builder.cards = std::sync::Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    t.tap_at(t.card(uid));
    t.tap("duel:verb:read");
    assert!(t.window.says("Level 4 \u{b7} ATK 1000 / DEF 1900"), "{:?}", t.window.said());
    let (at, most) = t.window.hands.page.scroll("scroll:duel:card").expect("it scrolls");
    assert!(at == 0 && most > 0);
    let r = t.window.hands.rect("scroll:duel:card");
    let x = f32::midpoint(r[0], r[2]);
    for _ in 0..8 {
        t.slide((x, r[3] - 40.0), (x, r[1] + 40.0));
    }
    assert_eq!(t.window.hands.page.scroll("scroll:duel:card"), Some((most, most)));
    // Opened again it begins at the top, by the table's menu and by the card's own.
    t.tap("duel:drawer:close");
    t.tap("duel:bar:table");
    let menu = t.window.hands.app.menu.as_ref().expect("the menu").name.clone();
    t.reach(&format!("menu:{menu}:card"));
    t.choose("The card");
    assert_eq!(t.window.hands.page.scroll("scroll:duel:card"), Some((0, most)));
    t.slide((x, r[3] - 40.0), (x, r[1] + 40.0));
    assert!(t.window.hands.page.scroll("scroll:duel:card").is_some_and(|(at, _)| at > 0));
    t.tap("duel:drawer:close");
    t.tap_at(t.card(uid));
    t.tap("duel:verb:read");
    assert_eq!(t.window.hands.page.scroll("scroll:duel:card"), Some((0, most)));
}

#[test]
fn a_phones_log_and_card_are_drawers_that_shut() {
    let mut t = Table::phone();
    // Words in the log are Ai's where it sits here.
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    t.tap("duel:bar:log");
    assert_eq!(t.duel().drawer, Some(Drawer::Log));
    assert!(t.window.says("Turn 1"));
    let had = t.entries();
    t.tap("duel:say");
    t.window.typed("hello");
    t.key("enter");
    assert_eq!(t.entries(), had + 1);
    t.tap("duel:drawer:close");
    assert_eq!(t.duel().drawer, None);
    let uid = t.held(0, true, 0);
    t.tap_at(t.card(uid));
    t.tap("duel:verb:read");
    assert_eq!(t.duel().drawer, Some(Drawer::Card));
    assert!(t.window.says(&t.name(uid)));
    assert!(!t.duel().verbs_shown(), "nothing is left open behind it for the next tap to press");
    // The rest behind it is its way out, and presses nothing there.
    let had = t.log();
    t.tap_at((20.0, 900.0));
    assert_eq!(t.duel().drawer, None);
    assert_eq!(t.log(), had);
}

/// The page's two rows took a third of the height, and a card on the table was 22 dp wide. They stand over the card read now.
#[test]
fn a_table_for_two_on_a_phone_lying_down_has_the_height_of_the_page() {
    for (size, density) in [((1600, 720), 2.0), ((2400, 1080), 2.625)] {
        let mut t = Table::new(Form::Phone { tall: false }, size, density);
        let page = |t: &Table, name: &str| t.window.hands.page.whole(name).unwrap_or_else(|| panic!("no {name}"));
        let (table, first) = (page(&t, "duel:table"), page(&t, &format!("duel:card:{}", t.held(0, true, 0))));
        assert!((first[2] - first[0]) / density >= 38.0, "{size:?}: a card in the hand is {first:?}");
        assert!(first[3] <= size.1 as f32 + 1.0, "{size:?}: and it is whole: {first:?}");
        let field = t.duel().layout.borrow().as_ref().expect("a table").field.left * density + table[0];
        let foot = page(&t, "duel:bar:command")[3];
        for name in
            ["duel:bar:new", "duel:bar:table", "duel:bar:undo", "duel:bar:redo", "duel:bar:log", "hold:duel:speak"]
        {
            let r = t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
            assert!(r[0] >= table[0] && r[2] <= field && r[1] >= table[1], "{size:?}, {name}: {r:?} by {field}");
            assert!((r[3] - r[1]) / density >= 36.0, "{size:?}, {name}: {r:?} for a finger");
        }
        // The other player's die and coin lie beside the table, and not over a pile of theirs.
        let l = t.duel().layout.borrow().clone().expect("a table");
        let home = neue_core::duel::dice::stage::DiceStage::new(&l).home(1).expect("a home");
        let extra = l.pile(1, PileKind::Extra).expect("their Extra Deck");
        for (x, _) in [home.die, home.coin] {
            assert!(x - home.size / 2.0 > extra.right() && x + home.size <= l.width, "{size:?}: {home:?} {extra:?}");
        }
        // What is read begins under them, and they work where they stand.
        t.tap_at(t.card(t.held(0, true, 0)));
        assert!(t.window.hands.rect("scroll:duel:card")[1] >= foot, "{size:?}");
        t.duels(|d, _| d.clear_selection());
        t.tap("duel:bar:log");
        assert!(t.duel().log_tab && t.window.has("duel:say"), "{:?}", t.window.said());
        // Its lines are what it is for: a stranger met its head and Ai's buttons there, and no line between them.
        let r = t.window.hands.rect("scroll:duel:log");
        assert!((r[3] - r[1]) / density >= 80.0, "{size:?}: {r:?} of the log");
        t.tap("duel:bar:table");
        assert!(!t.window.menu().is_empty());
        // One player's table has them in a row of its own, as it was.
        t.key("escape");
    }
}

/// Enter with nothing in focus, and Ctrl Enter, write to the others wherever the log is (B1736): behind its tab, in its drawer, or put away with
/// the card. Escape brings back what stood there, and what was said stays to be read.
#[test]
fn the_keys_write_in_a_log_that_is_out_of_sight() {
    let forms = [
        (Form::Desk, (1024, 700), 1.0, LogPlace::Tab),
        (Form::Phone { tall: false }, (2100, 1024), 2.625, LogPlace::Tab),
        (Form::Phone { tall: true }, (1080, 2400), 2.625, LogPlace::Drawer),
        (Form::Desk, (1920, 1080), 1.0, LogPlace::Drawer),
    ];
    for (form, size, density, place) in forms {
        let mut t = Table::new(form, size, density);
        t.window.hands.app.update_settings(|s| {
            s.ai.enabled = false;
            s.duel.log_shown = size.0 != 1920;
        });
        t.window.settled();
        let writes = |t: &Table| t.window.hands.shell.field(&t.window.hands.app).map(str::to_string);
        let out = |t: &Table| !t.window.has("duel:say");
        for ctrl in [false, true] {
            assert!(out(&t) && writes(&t).is_none(), "{size:?} {:?}", t.window.said());
            t.window.hands.dispatch(Input::Key("enter", ctrl, false, false));
            t.window.settled();
            assert_eq!(t.duel().layout.borrow().as_ref().map(|l| l.log_place()), Some(place), "{size:?}");
            assert_eq!(writes(&t).as_deref(), Some(""), "{size:?} {ctrl}");
            assert!(t.window.has("duel:say"), "{size:?} {ctrl}");
            t.key("escape");
            t.window.settled();
        }
        assert!(out(&t) && writes(&t).is_none(), "{size:?}");
        t.key("enter");
        t.window.typed("Good game");
        t.key("enter");
        t.window.settled();
        assert_eq!(writes(&t).as_deref(), Some(""), "{size:?}: more can be said");
        assert!(t.window.mentions("Good game"), "{size:?} {:?}", t.window.said());
        t.key("escape");
        t.window.settled();
        assert!(out(&t) && writes(&t).is_none(), "{size:?}");
    }
}

/// Lying down there is no drawer: the log is a tab of the card's rail, which the bar's word turns to and back, or it
/// stands beside the table and there is no word for it.
#[test]
fn a_phone_lying_down_turns_to_its_log_where_it_is() {
    let mut t = Table::new(Form::Phone { tall: false }, (2100, 1024), 2.625);
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    assert!(!t.window.has("duel:say"), "{:?}", t.window.said());
    t.tap("duel:bar:log");
    assert_eq!((t.duel().log_tab, t.duel().drawer), (true, None));
    assert!(t.window.has("duel:say"), "{:?}", t.window.said());
    t.tap("duel:bar:log");
    assert!(!t.duel().log_tab && !t.window.has("duel:say"));
    for (row, log) in [("Log and chat", true), ("The card", false)] {
        t.tap("duel:bar:table");
        let menu = t.window.hands.app.menu.as_ref().expect("the menu");
        let key = &menu.rows.iter().find(|r| r.entry.label == row).expect("a row").key;
        let name = format!("menu:{}:{key}", menu.name);
        t.reach(&name);
        t.choose(row);
        assert_eq!((t.duel().log_tab, t.duel().drawer), (log, None), "{row}");
    }
    // Where larger letters keep the page's rows across, the cards are smaller and a wide phone has the log beside them.
    let mut t = Table::new(Form::Phone { tall: false }, (2400, 1080), 2.625);
    assert!(!t.window.has("duel:say") && t.window.has("duel:bar:log"), "{:?}", t.window.said());
    t.window.hands.app.font_scale = 1.1;
    t.window.hands.lay_out();
    t.window.settled();
    assert!(t.window.has("duel:say") && !t.window.has("duel:bar:log"), "{:?}", t.window.said());
}

/// What the table waits on lies under an open drawer, whose Close is always there to press, and is there again after it.
#[test]
fn a_drawer_stands_over_what_the_table_waits_on() {
    for over in [false, true] {
        let mut t = Table::phone();
        let asked = if over {
            DuelAction::Concede(Concede { seat: 1 })
        } else {
            DuelAction::Propose(Propose { seat: 1, phase: Some(DuelPhase::Battle), end: false })
        };
        t.duels(|d, app| assert!(d.act(app, &[asked], Some(1)), "{:?}", d.problem));
        let words = if over { "Sam conceded: Robin wins the duel." } else { "Go on" };
        assert!(t.window.says(words), "{:?}", t.window.said());
        for drawer in [Drawer::Card, Drawer::Log] {
            t.duels(|d, _| d.drawer = Some(drawer));
            let at = t.window.at("duel:drawer:close");
            let press = t.window.hands.page.pressed(at.0, at.1).map(|(p, _)| p.name.clone());
            assert_eq!(press.as_deref(), Some("duel:drawer:close"), "{words}, {drawer:?}");
            t.tap("duel:drawer:close");
            assert_eq!(t.duel().drawer, None, "{words}, {drawer:?}");
            assert!(t.window.says(words));
        }
    }
}

#[test]
fn on_every_screen_the_chrome_is_inside_the_window() {
    for (form, size, density) in [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1280, 720), 1.0),
        (Form::Desk, (3840, 2160), 2.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: true }, (720, 1280), 2.0),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ] {
        let t = Table::new(form, size, density);
        for (press, r) in t.window.hands.page.presses().into_iter().filter(|(p, _)| p.name.starts_with("duel:")) {
            if press.name.starts_with("duel:line:") {
                continue;
            }
            let inside = r[0] >= -0.5 && r[1] >= -0.5 && r[2] <= size.0 as f32 + 0.5 && r[3] <= size.1 as f32 + 0.5;
            assert!(inside && r[2] - r[0] >= 8.0 && r[3] - r[1] >= 8.0, "{form:?} {size:?}: {} at {r:?}", press.name);
        }
        for seat in 0..2 {
            assert!(t.window.has(&format!("duel:score:{seat}")), "{form:?} {size:?}: the score of seat {seat}");
        }
    }
}

// ---- time

#[test]
fn nothing_asks_for_a_frame_while_nothing_moves() {
    for opened in [Table::desk, Table::tablet, Table::phone] {
        let mut t = opened();
        let wakes = |t: &Table| t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock);
        t.pass(10_000);
        assert_eq!(wakes(&t), None, "a dealt table rests");
        let uid = t.held(0, true, 0);
        t.duels(|d, _| d.clear_selection());
        let put = neue_core::duel::action::Move { uid, to: onto(0, PileKind::Gy), pos: None, how: None, over: false };
        t.window
            .hands
            .app
            .with(|d: &mut neue_pages::pages::duel::duels::Duels, app| d.act(app, &[DuelAction::Move(put)], Some(0)));
        t.window.hands.lay_out();
        assert!(wakes(&t).is_some(), "a card on its way asks for frames");
        t.pass(10_000);
        assert_eq!(wakes(&t), None, "and the table rests again");
    }
}

#[test]
fn a_cards_glide_ends_where_the_layout_has_it() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let from = t.card(uid);
    let to = t.at_zone(0, ZoneKind::Monster, 4);
    let put = neue_core::duel::action::Move {
        uid,
        to: zone(0, ZoneKind::Monster, 4),
        pos: Some(neue_core::board::board_card::CardPosition::FaceUpAtk),
        how: None,
        over: false,
    };
    t.window
        .hands
        .app
        .with(|d: &mut neue_pages::pages::duel::duels::Duels, app| d.act(app, &[DuelAction::Move(put)], Some(0)));
    t.window.hands.lay_out();
    let centre = |t: &Table| {
        let r = t.window.hands.page.whole(&format!("duel:card:{uid}")).expect("the card");
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]), (r[3] - r[1]) / (r[2] - r[0]))
    };
    let mut ratios = Vec::new();
    let mut last = f32::INFINITY;
    for _ in 0..80 {
        t.window.hands.clock += 16;
        t.window.hands.dispatch(Input::Tick);
        t.window.hands.lay_out();
        let (x, y, ratio) = centre(&t);
        ratios.push(ratio);
        let far = (x - to.0).hypot(y - to.1);
        assert!(far <= last + 1.0, "it only ever comes nearer");
        last = far;
    }
    assert!(last < 1.5, "there in the end: {last}");
    assert!((from.0 - to.0).hypot(from.1 - to.1) > 100.0, "and it had some way to go");
    let (narrowest, widest) = ratios.iter().fold((f32::MAX, 0.0_f32), |(a, b), r| (a.min(*r), b.max(*r)));
    assert!(widest - narrowest < 0.03, "never squashed on the way: {narrowest} to {widest}");
}

/// The box the log is typed into rises over a soft keyboard (`DuelLog.kt`, `imePadding`), wherever the log stands, and the
/// table under it keeps its size.
#[test]
fn the_box_under_the_log_stands_over_a_soft_keyboard() {
    let forms = [
        (Form::Phone { tall: true }, (1080, 2400), 2.625, 950),
        (Form::Phone { tall: false }, (2400, 1080), 2.625, 560),
        (Form::Tablet, (2560, 1600), 2.0, 700),
    ];
    for (form, size, density, keyboard) in forms {
        let mut t = Table::new(form, size, density);
        t.duels(|d, _| (d.drawer, d.log_tab) = (Some(Drawer::Log), true));
        t.window.settled();
        t.window.tap("duel:say");
        assert!(t.window.hands.shell.field(&t.window.hands.app).is_some(), "{form:?}");
        t.window.settled();
        let cards = t.window.hands.page.targets("duel:card:");
        t.window.hands.app.ime = keyboard;
        t.window.settled();
        let [_, top, _, foot] = t.window.hands.page.whole("duel:say").expect("the box");
        assert!(top > 0.0 && foot <= (size.1 - keyboard) as f32, "{form:?}: {top} to {foot}");
        let now = t.window.hands.page.targets("duel:card:");
        let moved: Vec<_> = cards.iter().zip(&now).filter(|(was, is)| was != is).collect();
        assert!(moved.is_empty() && cards.len() == now.len(), "{form:?}: the table stays: {moved:?}");
        t.window.typed("Good luck");
        t.window.key("enter");
        t.window.hands.app.ime = 0;
        t.window.settled();
        assert!(t.window.mentions("Good luck"), "{form:?}");
    }
}

/// B121: a log opened part way through a duel stands at its last line, and so does another duel's put in its place.
#[test]
fn a_log_opened_part_way_stands_at_its_end() {
    let mut t = Table::desk();
    let say = |t: &mut Table, words: &str| {
        (0..60).for_each(|n| t.duels(|d, app| d.say(app, &format!("{words} {n}"))));
    };
    say(&mut t, "one");
    let end = |t: &Table| {
        let (at, most) = t.window.hands.page.scroll("scroll:duel:log").expect("the log");
        assert!(at == most && most > 0, "{at} of {most}");
    };
    end(&t);
    t.window.go(PageId::Builder);
    t.window.go(PageId::Duel);
    end(&t);
    // One read back stays where it is, until another duel's stands there.
    t.window.hands.app.scrolls.insert("scroll:duel:log".into(), 0.0);
    t.window.settled();
    assert_eq!(t.window.hands.page.scroll("scroll:duel:log").expect("the log").0, 0);
    let mut header = t.duel().game.as_ref().expect("a duel").header.clone();
    header.id = "another".into();
    t.window.hands.app.with(|d: &mut Duels, app| {
        d.start(app, &header);
        (0..60).for_each(|n| d.say(app, &format!("two {n}")));
    });
    t.window.settled();
    end(&t);
}

/// B123: where there is no key to press, nothing says what keys do.
#[test]
fn the_keys_are_listed_only_where_there_are_keys() {
    assert!(Table::desk().window.says("Walk the table"));
    let mut t = Table::tablet();
    assert!(!t.window.says("Walk the table") && !t.window.has("duel:keys"));
    t.window.hands.app.keyboard = true;
    t.window.settled();
    assert!(t.window.says("Walk the table") && t.window.has("duel:keys"));
}

/// B124: the word under a card pointed at in the near hand is in the window.
#[test]
fn a_word_under_the_near_hand_is_in_sight() {
    let mut t = Table::desk();
    let uid = t.hand(0)[0];
    t.duels(|d, app| {
        let ping = Ping { seat: 0, kind: "look".into(), uid: Some(uid), place: None };
        assert!(d.act(app, &[DuelAction::Ping(ping)], Some(0)));
    });
    let word = t.window.hands.page.readings().into_iter().find(|r| r.value == "Look").expect("the word").exact;
    assert!(word[3] <= 1080.0 && word[3] - word[1] > 10.0, "{word:?}");
}

/// The table's own bar has a place for each of its words in every window, on a desk and on a tablet stood up or laid down, the
/// letters their own size and a third larger; what is typed is under it where one row does not hold it (B238).
#[test]
fn every_word_of_the_tables_bar_has_its_room() {
    let bar = |form: Form, wide: i32, letters: f32, net: bool| -> Vec<(String, f32, f32)> {
        let mut t = Table::new(form, (wide, 900), 1.0);
        t.duels(|d, app| {
            app.font_scale = letters;
            if net {
                common::duel::guested(app, d);
            }
        });
        t.still();
        let presses = t.window.hands.page.presses();
        let of_bar =
            presses.into_iter().filter(|(p, _)| p.name.starts_with("duel:bar:") || p.name == "hold:duel:speak");
        of_bar.map(|(p, at)| (p.name.clone(), at[2] - at[0], at[2])).collect()
    };
    let widths =
        [(Form::Desk, vec![1_000, 1_040, 1_100, 1_200, 1_300, 1_400, 1_500, 1_700]), (Form::Tablet, vec![800, 1_280])];
    for ((form, widths), net) in widths.iter().flat_map(|of| [(of, false), (of, true)]) {
        for letters in [1.0, 1.3] {
            let large = bar(*form, 2_600, letters, net);
            // At another's table there is no other seat to sit at, and nothing is put back.
            assert_eq!(large.len(), if net { 8 } else { 10 }, "{large:?}");
            for wide in widths {
                let now = bar(*form, *wide, letters, net);
                for word in ["new", "table", "undo", "redo", "command", "log", "full"] {
                    assert!(
                        (net && word == "redo") || now.iter().any(|(n, ..)| *n == format!("duel:bar:{word}")),
                        "{wide}, {letters}: no {word}"
                    );
                }
                for (name, across, right) in &now {
                    let whole = large.iter().find(|(n, ..)| n == name).expect("in a large one").1;
                    // New duel is New there, and the command line has room for its words.
                    let least = match name.as_str() {
                        "duel:bar:new" => 28.0,
                        "duel:bar:command" => 110.0 * letters,
                        _ => whole - 1.0,
                    };
                    assert!(
                        *across >= least && *right <= *wide as f32,
                        "{wide}, {letters}: {name} {across} of {whole}"
                    );
                }
            }
        }
    }
}

/// The life points' changes and a phone's Log are whole with letters a third larger, in the smallest windows (B238).
#[test]
fn life_points_changes_and_a_phones_log_have_their_room() {
    let phone = Form::Phone { tall: true };
    let windows = [(Form::Desk, (1_000, 720), 1.0), (Form::Tablet, (800, 1_280), 1.0), (phone, (720, 1_600), 2.0)];
    for ((form, size, density), letters) in windows.into_iter().flat_map(|w| [(w, 1.0), (w, 1.3)]) {
        let mut t = Table::new(form, size, density);
        t.duels(|_, app| app.font_scale = letters);
        t.still();
        assert!(t.whole("Log", Role::Text) || t.whole("Log", Role::TextMedium), "{form:?}, {letters}: Log");
        for seat in [0, 1] {
            t.duels(|d, _| d.lp_pad = Some(seat));
            t.still();
            for words in ["-1000", "-500", "-100", "+500", "+1000", "Half"] {
                assert!(t.whole(words, Role::Text), "{form:?}, {letters}, seat {seat}: {words}");
            }
            // The chips and Concede stay on their ground.
            let presses = t.window.hands.page.presses();
            let ground = t.window.hands.rect("duel:lp");
            for (p, at) in presses.iter().filter(|(p, _)| p.name.starts_with("duel:lp:") || p.name.contains("concede"))
            {
                assert!(
                    at[3] <= ground[3] + 1.0 && at[2] <= ground[2] + 1.0,
                    "{form:?}, {letters}: {} {at:?} {ground:?}",
                    p.name
                );
            }
        }
    }
}

/// What the bar has no room for is in the Table menu: the other seat, and the replays.
#[test]
fn a_crowded_bars_seat_and_replays_are_in_its_menu() {
    for (wide, there) in [(1_920, false), (800, true)] {
        let mut t = Table::new(Form::Tablet, (wide, 1_200), 1.0);
        assert_eq!(t.window.has("duel:bar:replays"), !there);
        assert_eq!(t.window.has("duel:bar:seat"), !there);
        t.click("duel:bar:table");
        let menu = t.window.menu();
        assert!(menu.iter().any(|row| row.contains("Sit at the other seat")), "{menu:?}");
        assert_eq!(menu.iter().any(|row| row.contains("Replays")), there, "{menu:?}");
    }
}

/// B1250: a phone has no right-click to be told of.
#[test]
fn a_table_with_no_duel_says_the_gestures_its_screen_has() {
    for (form, size, density, touch) in [
        (Form::Desk, (1920, 1080), 1.0, false),
        (Form::Phone { tall: true }, (1080, 2400), 2.625, true),
        (Form::Phone { tall: false }, (2400, 1080), 2.625, true),
    ] {
        let t = Table::bare(form, size, density);
        let said = |words: &str| t.window.mentions(words);
        assert!(said("No duel yet."));
        assert_eq!((said("tap it for what it can do"), said("right-click it")), (touch, !touch), "{form:?}");
    }
}

/// The line typed and a seat's life points stand over the table, where nothing scrolls: the page is raised until they are clear
/// of a soft keyboard, and is back where it stood once it goes (B1298).
#[test]
fn what_is_typed_over_the_table_stands_over_a_soft_keyboard() {
    let forms = [
        (Form::Phone { tall: true }, (1080, 2400), 790),
        (Form::Phone { tall: false }, (2100, 945), 525),
        (Form::Tablet, (3360, 2100), 920),
    ];
    for (form, size, keyboard) in forms {
        for (seat, field) in [(None, "duel:spot:field"), (Some(0), "duel:lp:field"), (Some(1), "duel:lp:field")] {
            let mut t = Table::new(form, size, 2.625);
            t.duels(|d, _| match seat {
                None => d.open_spotlight("", neue_core::duel::text::spotlight::Mode::Typing),
                seat => d.lp_pad = seat,
            });
            t.window.settled();
            t.window.settled();
            let cards = t.window.hands.page.targets("duel:card:");
            for (ime, what) in [(keyboard, "up"), (0, "gone")] {
                t.window.hands.app.ime = ime;
                (0..3).for_each(|_| t.window.settled());
                let [_, top, _, foot] = t.window.hands.page.press_at(field).expect("the field");
                assert!(
                    foot - top > 60.0 && foot <= (size.1 - ime) as f32,
                    "{form:?} {seat:?} {what}: {top} to {foot}"
                );
            }
            assert_eq!(t.window.hands.page.targets("duel:card:"), cards, "{form:?} {seat:?}");
        }
    }
}

/// A tap on a card while life points are typed puts the pad away and does nothing else: the page, raised over the keyboard, does
/// not fall under the finger, which was read as a drag of the card (B1298).
#[test]
fn a_tap_beside_the_life_points_moves_no_card_as_the_page_comes_down() {
    use neue_pages::fingers::FingerPhase as Phase;
    for (form, size, keyboard) in [(Form::Tablet, (3360, 2100), 920), (Form::Phone { tall: false }, (2100, 945), 525)] {
        let mut t = Table::new(form, size, 2.625);
        let settle = |t: &mut Table| (0..3).for_each(|_| t.window.settled());
        settle(&mut t);
        let (log, stood) =
            (t.duel().game.as_ref().expect("a duel").played().len(), t.window.hands.page.targets("duel:card:"));
        t.click("duel:score:0");
        settle(&mut t);
        t.window.hands.app.ime = keyboard;
        settle(&mut t);
        let raised = t.window.hands.page.targets("duel:card:");
        assert_ne!(raised, stood, "{form:?}: the page is raised");
        // The top of a card that the eye sees and nothing of the pad stands over: its paper holds what is pressed on it.
        let clear = (size.1 - keyboard) as f32;
        let over = t.window.hands.page.presses();
        let over: Vec<_> =
            over.into_iter().filter(|(p, _)| p.holds() || p.name.starts_with("duel:lp:")).map(|(_, r)| r).collect();
        let free = |(x, y): &(f32, f32)| {
            *y > 150.0 && *y < clear && !over.iter().any(|r| *x > r[0] && *x < r[2] && *y > r[1] && *y < r[3])
        };
        let tops = raised.iter().filter(|(_, r)| r[3] > 170.0);
        let tops = tops.map(|(_, r)| (f32::midpoint(r[0], r[2]), r[1].max(150.0) + 8.0));
        let at = tops
            .clone()
            .find(free)
            .unwrap_or_else(|| panic!("{form:?}: no card in sight of {raised:?} under {over:?}"));
        t.window.hands.finger(0, Phase::Down, at);
        settle(&mut t);
        t.window.hands.finger(0, Phase::Moved, (at.0 + 2.0, at.1));
        settle(&mut t);
        t.window.hands.finger(0, Phase::Up, (at.0 + 2.0, at.1));
        t.window.hands.app.ime = 0;
        settle(&mut t);
        assert!(t.duel().lp_pad.is_none(), "{form:?}: the pad is shut");
        assert_eq!(t.duel().game.as_ref().expect("a duel").played().len(), log, "{form:?}: nothing was played");
        // The tap may have opened the pile it was on: what stood there still does.
        let now = t.window.hands.page.targets("duel:card:");
        let gone: Vec<_> = stood.iter().filter(|card| !now.contains(card)).collect();
        assert!(gone.is_empty(), "{form:?}: the felt is back where it stood, but for {gone:?}");
    }
}

/// On a phone the near hand is read whole, unless the other's is drawn across from it (`docs/usability/phone.md`).
#[test]
fn a_phones_hand_stands_whole_over_the_windows_edge() {
    for (width, height, two_sided) in
        [(390.0, 600.0, false), (390.0, 640.0, true), (390.0, 760.0, true), (700.0, 280.0, false), (700.0, 280.0, true)]
    {
        let ask = |cut| {
            let form = FormFactor::Phone;
            solve(&Asked { width, height, two_sided, form, bottom: 0, want_rails: true, column: false, cut })
        };
        let (was, now) = (ask(HAND_CUT), ask(0.0));
        let hand = |l: &DuelLayout| l.get(DuelSpot::Hand(0)).expect("a hand");
        assert!(hand(&was).bottom() > height, "Kotlin's fifth");
        if now.get(DuelSpot::Hand(1)).is_none() {
            assert!(hand(&now).bottom() <= height + 0.01, "{} of {height}", hand(&now).bottom());
            assert!(now.card >= was.card * 0.88, "{} for {}", now.card, was.card);
            // One player's is the larger for it, by the height to spare upright and by its own size lying down.
            assert!(two_sided || now.hand_card > was.hand_card * 1.08, "{} for {}", now.hand_card, was.hand_card);
        } else {
            // Across from another it costs no card its size, and nothing is past the edge while there is height over.
            let (past, over) = (hand(&now).bottom() - height, now.field.top);
            assert!((now.card - was.card).abs() < 0.01 && past < hand(&was).bottom() - height + 0.01);
            assert!(past < 0.01 || over < hand(&now).height, "{past} past the edge with {over} over the field");
            // What the near hand took is not given a second time: the field is as far from their hand as from yours.
            let theirs = now.get(DuelSpot::Hand(1)).expect("their hand").bottom();
            let (above, below) = (now.field.top - theirs, hand(&now).top - now.field.bottom());
            assert!((above - below).abs() < 0.5, "{height}: {above} over the field, {below} under it");
        }
        assert!(now.field.top >= 0.0 && now.field.bottom() <= hand(&now).top);
    }
    let mut t = Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    t.click("duel:test");
    let layout = t.duel().layout.borrow();
    let l = layout.as_ref().expect("a table");
    assert!(l.get(DuelSpot::Hand(0)).expect("a hand").bottom() <= l.height + 0.01);
}

/// A phone lying down has its two rows in one, and one player's cards are large enough to tell apart.
#[test]
fn a_phone_lying_down_gives_its_height_to_the_cards() {
    let mut t = Table::bare(Form::Phone { tall: false }, (2100, 945), 2.625);
    t.click("duel:test");
    let row = |name: &str| t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    let first = row("duel:bar:table");
    for name in ["duel:bar:command", "hold:duel:speak"] {
        assert!((row(name)[1] - first[1]).abs() < 40.0 && row(name)[2] <= 2_100.0, "{name}: {:?}", row(name));
    }
    let layout = t.duel().layout.borrow();
    let l = layout.as_ref().expect("a table");
    let hand = l.get(DuelSpot::Hand(0)).expect("a hand");
    assert!(l.hand_card >= 48.0 && hand.bottom() <= l.height + 0.01, "{} wide, to {}", l.hand_card, hand.bottom());
}

/// A press let go over the life points' pad reads out no card that lies under it.
#[test]
fn a_press_let_go_over_the_pad_reads_nothing_under_it() {
    let mut t = Table::desk();
    t.click("duel:score:0");
    t.window.settled();
    let presses = t.window.hands.page.presses();
    let [left, top, right, foot] =
        presses.iter().find(|(p, _)| p.name == "duel:lp:close").map(|(_, at)| *at).expect("the pad");
    let from = (f32::midpoint(left, right), f32::midpoint(top, foot));
    let pads: Vec<_> = presses.iter().filter(|(p, _)| p.holds()).map(|(_, at)| *at).collect();
    let pad = pads
        .into_iter()
        .rfind(|at| at[0] <= from.0 && from.0 <= at[2] && at[1] <= from.1 && from.1 <= at[3])
        .expect("its box");
    let mut met = 0;
    for i in 0..600 {
        let to = (
            pad[0] + 2.0 + (i % 30) as f32 * (pad[2] - pad[0] - 4.0) / 29.0,
            pad[1] + 2.0 + (i / 30) as f32 * (pad[3] - pad[1] - 4.0) / 19.0,
        );
        if !t.window.hands.page.pressed(to.0, to.1).is_some_and(|(p, _)| p.holds()) {
            continue;
        }
        met += 1;
        t.window.hands.dispatch(Input::Moved(from.0, from.1));
        t.window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        t.window.hands.dispatch(Input::Moved(to.0, to.1));
        t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        let said = t.window.hands.app.desk.caption.as_ref().map(|c| c.words.clone());
        assert_eq!(said, None, "at {to:?}");
    }
    assert!(met > 20, "{met}");
}

/// The pointer on a button that stands over the table is on the button alone: the card or the die under it is neither told of nor lit.
#[test]
fn a_button_over_the_table_says_nothing_of_what_lies_under_it() {
    let mut t = Table::desk();
    t.click("duel:score:0");
    t.window.settled();
    let presses = t.window.hands.page.presses();
    let pad = |name: &str| name.starts_with("duel:lp:") || name.starts_with("duel:concede");
    let boxes: Vec<_> = presses.iter().filter(|(p, _)| pad(&p.name)).map(|(p, at)| (p.name.clone(), *at)).collect();
    let mut met = 0;
    for (name, [left, top, right, foot]) in boxes {
        for i in 1..20 {
            let to = (left + (right - left) * i as f32 / 20.0, f32::midpoint(top, foot));
            t.window.hands.dispatch(Input::Moved(to.0, to.1));
            let said = t.window.hands.app.desk.caption.as_ref().map(|c| c.words.clone());
            assert_eq!((said, t.duel().hovered), (None, None), "{name} at {to:?}");
            met += 1;
        }
    }
    assert!(met > 100, "{met}");
}
