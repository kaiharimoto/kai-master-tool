//! The duel page round its table: setting a duel up, the roll for who goes first, what is kept in the folder, life points, the
//! log, the chain, house rulings, the menus, conceding, and that nothing asks for a frame while nothing moves.

mod common;

use common::table::{NAMES, Table, header, onto, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{Draw, DuelAction, OpeningRoll};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::layout::duel_layout::{Asked, DuelLayout, DuelSpot, solve};
use neue_core::layout::form_factor::FormFactor;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::{Aim, Drawer, Duels};
use neue_pages::shell::PageId;

const NOT_YET: &str = "not in this version yet";

fn file(t: &Table, name: &str) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel").join(name)
}

/// The app closed and opened again over the same folder: the page finds what it kept.
fn again(t: &mut Table) {
    let root = t.window.hands.app.folder.clone();
    let settings = t.window.hands.app.settings().clone();
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = root;
    hands.app.update_settings(|s| *s = settings);
    t.window.hands = hands;
    t.window.go(PageId::Duel);
    t.still();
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
    // The deck by its own name, and not as the dialog told it from the library's: a game is logged under it.
    let seat = &t.duel().game.as_ref().expect("a hand").header.seats[0];
    assert_eq!(seat.deck_name, t.window.hands.app.builder.name);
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
    t.click("duel:setup:who:2");
    assert!(t.window.says("Open a table here") && t.window.says("Join their table"));
    assert!(!t.window.says("Shuffle and draw"));
}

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
        let draw = Draw { seat: 0, n: 1 };
        t.duels(|d, app| assert!(d.act(app, &[DuelAction::Draw(draw)], Some(0))));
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

#[test]
fn a_duel_begun_from_a_dialog_is_drawn_again_where_its_cards_are() {
    use neue_pages::shell::Drawn;
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.click("duel:test");
    t.still();
    let dealt = header(&t.window);
    // As a dialog does it: behind the page's back.
    t.window.hands.app.with(|d: &mut Duels, app| d.start(app, &dealt));
    let hands = &mut t.window.hands;
    let page = hands.shell.lay_out(&hands.kit, &hands.app, 1920, 1080);
    let drawn = Drawn { placed: &page, size: hands.size, density: 1.0 };
    assert!(hands.shell.settle(&mut hands.app, &drawn), "the cards still stand where the last duel's were");
}

#[test]
fn a_phone_has_the_other_hands_on_the_page_and_new_duel_under_table() {
    let mut t = Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    assert!(t.window.mentions("Tap a card for what it can do") && !t.window.mentions("right-click"));
    t.click("duel:test");
    let first = t.hand(0);
    t.pass(50);
    t.click("duel:bar:hand");
    assert!(!t.window.has("duel:bar:new"));
    assert!(t.window.says("Hand 2 of 2") && t.window.why_not("duel:bar:hand:after").is_some());
    t.click("duel:bar:table");
    assert_eq!(t.window.menu()[0], "New duel\u{2026}");
    t.key("escape");
    t.tap("duel:bar:hand:before");
    assert_eq!(t.hand(0), first);
}

#[test]
fn a_test_hand_is_two_presses_from_a_phones_deck() {
    let mut t = Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    t.window.go(PageId::Builder);
    t.click("action:more");
    t.choose("Test hand");
    assert_eq!((t.window.hands.shell.page(), t.hand(0).len(), t.state().solo), (PageId::Duel, 5, true));
    t.click("action:more");
    assert!(!t.window.menu().iter().any(|row| row == "Test hand"), "New hand is on the page itself");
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

#[test]
fn a_throw_pressed_is_two_dice() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut dealt = header(&t.window);
    dealt.opening_roll = true;
    t.duels(|d, app| d.start(app, &dealt));
    t.click("duel:opening:throw:0");
    let dice = t.state().opening.clone().expect("a roll").dice[0].clone();
    assert!(dice.len() == 2 && dice.iter().all(|d| (1..=6).contains(d)), "{dice:?}");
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
    again(&mut t);
    assert_eq!(t.log(), log);
    assert_eq!(t.zone(0, ZoneKind::Monster, 3), Some(uid));
    t.key("ctrl shift z");
    assert_eq!(t.state().seats[0].lp, 7300, "what was taken back can still be put back");
}

#[test]
fn a_duel_it_cannot_read_is_left_alone_and_said() {
    let mut t = Table::desk();
    let path = file(&t, "current.json");
    let odd = "{\"not\": \"a duel this version knows\"";
    std::fs::write(&path, odd).expect("written");
    again(&mut t);
    assert!(t.duel().game.is_none());
    assert!(t.note().contains("The duel left in play cannot be read by this version."), "{}", t.note());
    // A new duel is played all the same, and that file is never written over.
    let dealt = header(&t.window);
    t.duels(|d, app| d.start(app, &dealt));
    t.key("d");
    assert_eq!(t.hand(0).len(), 6);
    assert_eq!(std::fs::read_to_string(&path).expect("there"), odd);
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
    again(&mut t);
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
fn every_row_of_the_table_menu_does_what_it_says_or_that_it_is_not_here_yet() {
    let mut t = Table::desk();
    t.click("duel:bar:table");
    let rows = t.window.hands.app.menu.as_ref().expect("the menu").rows.len();
    assert!(rows > 14, "{:?}", t.window.menu());
    for i in 0..rows {
        let mut t = Table::desk();
        t.click("duel:bar:table");
        let entry = t.window.hands.app.menu.as_ref().expect("the menu").rows[i].entry.clone();
        let before = (t.window.hands.app.settings().duel.clone(), t.bottom(), t.state().conceded, t.duel().drawer);
        t.choose(&entry.label);
        let after = (t.window.hands.app.settings().duel.clone(), t.bottom(), t.state().conceded, t.duel().drawer);
        let opened = t.window.hands.app.top_dialog().is_some();
        assert!(
            before != after || opened || t.note().contains(NOT_YET),
            "{:?} did nothing and said nothing",
            entry.label
        );
        assert!(t.window.hands.app.menu.is_none(), "{:?} leaves the menu open", entry.label);
    }
}

#[test]
fn what_opens_a_window_still_to_come_says_so() {
    let mut t = Table::desk();
    for name in ["duel:bar:command", "duel:bar:speak", "duel:combos"] {
        t.window.hands.app.notes = neue_pages::shell::Notes::default();
        t.click(name);
        assert!(t.note().contains(NOT_YET), "{name}: {:?}", t.note());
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

#[test]
fn a_phones_log_and_card_are_drawers_that_shut() {
    let mut t = Table::phone();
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
    // The rest behind it is its way out, and presses nothing there.
    let had = t.log();
    t.tap_at((20.0, 900.0));
    assert_eq!(t.duel().drawer, None);
    assert_eq!(t.log(), had);
}

#[test]
fn a_cards_words_are_read_to_their_end_on_a_phone_and_nothing_behind_them_moves() {
    // A short phone, so that the words are more than it is tall.
    let mut t = Table::new(Form::Phone { tall: true }, (1080, 1300), 2.625);
    let uid = t.held(0, true, 0);
    let (read, verbs) = ("scroll:duel:card", "scroll:duel:verbs");
    t.tap_at(t.card(uid));
    let (_, most) = t.window.hands.page.scroll(verbs).expect("its verbs");
    assert!(most > 0, "more verbs than the table is tall");
    t.window.hands.app.scrolls.insert(verbs.into(), 40.0);
    t.tap("duel:verb:read");
    assert!(t.window.hands.page.scroll(verbs).is_none(), "the verbs are put away");
    let (at, most) = t.window.hands.page.scroll(read).expect("the words scroll");
    assert!(at == 0 && most > 0);
    t.window.hands.drag((700.0, 1000.0), (700.0, 200.0), 12);
    t.still();
    assert_eq!(t.window.hands.page.scroll(read), Some((most, most)), "to their end");
    t.tap("duel:drawer:close");
    t.tap_at(t.card(uid));
    t.tap_at(t.card(uid));
    if t.window.hands.page.scroll(verbs).is_none() {
        t.tap_at(t.card(uid));
    }
    assert_eq!(t.window.hands.page.scroll(verbs).expect("its verbs").0, 0, "and they begin at the first");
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

#[test]
fn a_test_hand_says_which_deck_it_is() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let mut t = Table::bare(form, size, density);
        t.click("duel:test");
        let name = t.window.hands.app.builder.name.clone();
        assert!(t.window.says(&name) && !t.window.says("Player 1"), "{name}: {:?}", t.window.said());
    }
}

#[test]
fn a_phones_hand_stands_whole_over_the_windows_edge() {
    for (width, height, two_sided) in
        [(390.0, 600.0, false), (390.0, 640.0, true), (700.0, 280.0, false), (700.0, 280.0, true)]
    {
        let ask = |whole_hand| {
            let form = FormFactor::Phone;
            solve(&Asked { width, height, two_sided, form, bottom: 0, want_rails: true, whole_hand })
        };
        let (was, now) = (ask(false), ask(true));
        let hand = |l: &DuelLayout| l.get(DuelSpot::Hand(0)).expect("a hand");
        assert!(hand(&was).bottom() > height, "Kotlin's fifth");
        if now.get(DuelSpot::Hand(1)).is_none() {
            assert!(hand(&now).bottom() <= height + 0.01, "{} of {height}", hand(&now).bottom());
            assert!(now.card >= was.card * 0.93, "{} for {}", now.card, was.card);
            // Upright there is height to spare, and the hand is the larger for it.
            assert!(height < width || now.hand_card > was.hand_card * 1.2, "{} for {}", now.hand_card, was.hand_card);
        }
        assert!(now.field.top >= 0.0 && now.field.bottom() <= hand(&now).top);
    }
}

#[test]
fn a_phone_lying_down_gives_its_height_to_the_cards() {
    let mut t = Table::bare(Form::Phone { tall: false }, (2048, 1024), 2.625);
    t.click("duel:test");
    t.pass(50);
    t.click("duel:bar:hand");
    t.pass(50);
    // One row, with the other hands on it, and no list of keys.
    let row = |name: &str| t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    let first = row("duel:bar:hand");
    for name in ["duel:bar:hand:before", "duel:bar:table", "duel:bar:log", "duel:bar:command"] {
        assert!((row(name)[1] - first[1]).abs() < 60.0 && row(name)[2] <= 2_048.0, "{name}");
    }
    assert!(!t.window.says("Keys"));
    let foot =
        t.duel().layout.borrow().as_ref().map(|l| (l.get(DuelSpot::Hand(0)).expect("a hand").bottom(), l.height));
    let (foot, height) = foot.expect("a table");
    assert!(foot <= height + 0.01, "{foot} of {height}");
}

#[test]
fn what_is_said_in_the_log_is_typed_over_a_phones_keyboard() {
    let mut t = Table::phone();
    let card = t.duel().layout.borrow().as_ref().expect("a table").card;
    t.tap("duel:bar:log");
    t.tap("duel:say");
    t.window.hands.app.ime = 900;
    t.window.settled();
    let foot = t.window.hands.page.press_at("duel:say").expect("the field")[3];
    assert!(foot <= 1_500.0, "it ends at {foot}");
    t.window.typed("hello");
    t.key("enter");
    t.key("escape");
    t.window.hands.app.ime = 0;
    t.tap("duel:drawer:close");
    assert!((t.duel().layout.borrow().as_ref().expect("a table").card - card).abs() < 0.01, "the table as it was");
}

#[test]
fn a_phones_zones_have_no_numbers_after_a_card_is_placed() {
    for (form, size, density, numbered) in
        [(Form::Desk, (1920, 1080), 1.0, true), (Form::Phone { tall: true }, (1080, 2400), 2.625, false)]
    {
        let mut t = Table::bare(form, size, density);
        t.click("duel:test");
        t.pass(50);
        let uid = t.hand(0)[0];
        t.duels(|d, app| d.verb(app, uid, DuelVerb::Set, Aim::default()));
        t.pass(5);
        assert_eq!(t.window.says("2") || t.window.says("Shift 2"), numbered, "{:?}", t.window.said());
    }
}
