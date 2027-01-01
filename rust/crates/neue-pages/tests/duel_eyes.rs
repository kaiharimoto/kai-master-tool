//! What each seat sees at one screen: with only the acting seat's eyes, nothing on the page, in a menu, by the pointer, in the
//! log, in a note or read aloud names a card that seat has not seen.

use neue_pages_common as common;

use common::ear::Ear;
use common::shortcut;
use common::table::{NAMES, Table, onto, zone};
use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{DuelAction, Move, Pile, Place, Under};
use neue_core::duel::effects::fx_samples::{self, uid};
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::DuelVerb;
use neue_core::layout::duel_focus::FocusSlot;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::{Aim, Drawer, Duels};
use neue_pages::pages::duel::shortcuts::Choosing;
use neue_pages::pages::duel::voice::Heard;
use skia_safe::{Color, surfaces};

/// A table whose two seats have not one card in common, seen by the near seat alone: the name in every place of the far
/// seat's, and the name in every place of the near seat's.
fn apart(form: Form, size: (i32, i32), density: f32) -> (Table, String, String) {
    let mut t = Table::bare(form, size, density);
    let cards = t.window.hands.app.builder.cards.cards();
    let monsters: Vec<_> = cards.iter().filter(|c| c.type_name == "Effect Monster").collect();
    let (ours, theirs) = (monsters[0].clone(), monsters[1].clone());
    let seat = |i: usize, code: i32| SeatSetup { name: NAMES[i].into(), main: vec![code; 40], ..SeatSetup::default() };
    let seats = vec![seat(0, ours.id.0), seat(1, theirs.id.0)];
    let header = DuelHeader { id: "apart".into(), seed: 7, seats, ..DuelHeader::default() };
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.duels(|d, app| d.start(app, &header));
    // Nobody is named as it is dealt, and the near seat then takes the cover off.
    assert!(t.duel().covered && t.bottom() == 0);
    for name in [&ours.name, &theirs.name] {
        silent(&t, name, "under the cover");
    }
    t.key("enter");
    assert!(!t.duel().covered);
    (t, theirs.name, ours.name)
}

fn silent(t: &Table, name: &str, when: &str) {
    let said = t.everything();
    let leaks: Vec<&String> = said.iter().filter(|w| w.contains(name)).collect();
    assert!(leaks.is_empty(), "{when}: {leaks:?}");
}

/// The near seat hides nothing of its own from itself, and the far seat's cards are looked at in every way there is.
fn nothing_named(mut t: Table, theirs: &str, ours: &str) {
    let touch = t.window.hands.app.builder.form.touch();
    let press = |t: &mut Table, at: (f32, f32)| if touch { t.tap_at(at) } else { t.click_at(at, Button::Primary) };
    assert!(t.everything().iter().any(|w| w.contains(ours)) || t.window.hands.app.builder.form.phone());
    silent(&t, theirs, "dealt");
    // Their set monster, their set card behind it, one banished face-down and one drawn.
    let hand = t.hand(1);
    for (uid, kind) in [(hand[0], ZoneKind::Monster), (hand[1], ZoneKind::Spell)] {
        t.duels(|d, app| {
            let to = zone(1, kind, 2);
            let at = match to {
                Place::Zone(z) => Some(z),
                _ => None,
            };
            d.verb(app, uid, DuelVerb::Set, Aim { zone: at, seat: Some(1), ..Aim::default() })
        });
    }
    t.duels(|d, app| d.verb(app, hand[2], DuelVerb::BanishDown, Aim { seat: Some(1), ..Aim::default() }));
    t.duels(|d, app| {
        let draw = neue_core::duel::action::Draw { seat: 1, n: 1 };
        d.act(app, &[DuelAction::Draw(draw)], Some(1))
    });
    assert_eq!(t.zone(1, ZoneKind::Monster, 2), Some(hand[0]));
    silent(&t, theirs, "set, banished and drawn");
    // Each looked at: under the pointer, read, its verbs beside it, in the drawer, and pointed at.
    let looked = [hand[0], hand[1], hand[3], hand[4]];
    for uid in looked.into_iter().filter(|u| t.has_card(*u)).collect::<Vec<_>>() {
        if !touch {
            t.window.point(t.card(uid));
            silent(&t, theirs, "under the pointer");
        }
        let at = t.card(uid);
        press(&mut t, at);
        assert_eq!(t.duel().inspected, Some(uid));
        silent(&t, theirs, "read, with its verbs");
        t.duels(|d, app| d.verb(app, uid, DuelVerb::Target, Aim { seat: Some(0), ..Aim::default() }));
        silent(&t, theirs, "targeted");
        t.duels(|d, _| d.drawer = Some(Drawer::Card));
        silent(&t, theirs, "in the drawer");
        t.duels(|d, _| d.drawer = Some(Drawer::Log));
        silent(&t, theirs, "the log out");
        t.duels(|d, _| d.drawer = None);
    }
    // Several of them picked, and put in order for a Deck.
    t.duels(|d, _| {
        d.clear_selection();
        d.toggle_select(looked[0]);
        d.toggle_select(looked[1]);
    });
    silent(&t, theirs, "picked");
    let ordering = neue_pages::pages::duel::duels::Ordering { order: looked[..2].to_vec(), bottom: false, cursor: 1 };
    t.duels(|d, _| d.ordering = Some(ordering));
    silent(&t, theirs, "in the ordering strip");
    t.duels(|d, _| d.ordering = None);
    // Their Deck and their banished cards laid open, from this side.
    for kind in [PileKind::Deck, PileKind::Banished] {
        t.duels(|d, _| d.open_pile(1, kind));
        silent(&t, theirs, "their pile open");
        t.duels(|d, _| d.close_strip());
    }
    // An attack by their set monster, an attach and an aim waiting, a link of it on the chain, and its menu.
    t.duels(|d, _| d.attacking = Some(hand[0]));
    silent(&t, theirs, "an attack waiting");
    t.duels(|d, _| (d.attacking, d.attaching, d.inspected) = (None, Some(hand[0]), Some(hand[0])));
    silent(&t, theirs, "an attach waiting");
    let link = neue_core::duel::action::ChainAdd { seat: 1, uid: Some(hand[1]), note: "".into(), targets: Vec::new() };
    t.duels(|d, app| {
        d.attaching = None;
        d.act(app, &[DuelAction::ChainAdd(link)], Some(1))
    });
    t.duels(|d, _| (d.chain_menu, d.link_target) = (Some(0), Some(hand[1])));
    silent(&t, theirs, "on the chain, its menu open");
    t.duels(|d, _| (d.chain_menu, d.link_target) = (None, None));
    // Undone, put back and asked about.
    for _ in 0..3 {
        t.duels(|d, app| d.undo(app));
        silent(&t, theirs, "taken back");
    }
    t.duels(|d, app| d.redo(app));
    for line in ["see om2", "read os2", "s o1", "a o1", "?hand"] {
        t.duels(|d, app| d.run_line(app, line));
        silent(&t, theirs, line);
    }
    with_the_dice(&mut t, theirs);
    in_the_spotlight(&mut t, theirs);
    // From the other chair it is the near seat that is hidden, in the log's old lines too.
    t.duels(|d, app| d.swap(app));
    t.key("enter");
    t.window.hands.app.notes = neue_pages::shell::Notes::default();
    t.duels(|d, _| {
        d.clear_selection();
        d.inspected = None;
    });
    assert!(t.everything().iter().any(|w| w.contains(theirs)) || t.window.hands.app.builder.form.phone());
    silent(&t, ours, "from the other chair");
}

/// The dice and the coin thrown over it all, in the air, lying on the far seat's cards and carried off them.
fn with_the_dice(t: &mut Table, theirs: &str) {
    for (seat, coin) in [(0, false), (0, true), (1, false), (1, true)] {
        t.window.hands.app.with(|d: &mut Duels, app| d.throw_chance(app, seat, coin, None));
        for _ in 0..4 {
            t.window.hands.wait(120);
            t.window.hands.lay_out();
            silent(t, theirs, "a die or a coin in the air");
        }
        t.still();
        t.still();
        silent(t, theirs, "a die or a coin lying out");
    }
    for seat in 0..2 {
        t.duels(|d, app| d.stow_chance(app, seat, None));
    }
    silent(t, theirs, "all put back");
}

/// The Spotlight over it all: lines that point at the far seat's cards by their places and by the start of their name, each
/// row chosen by the keys, taken and made, and the lines made before.
fn in_the_spotlight(t: &mut Table, theirs: &str) {
    t.duels(|d, app| d.run_line(app, "bp"));
    let begun: String = theirs.chars().take(theirs.chars().count() - 2).collect();
    let lines = [
        "",
        "a",
        "s",
        "see ",
        "see om2",
        "read os2",
        "a om2",
        "a m1 om2",
        "g om2",
        "s o1",
        "t om2",
        "t om2 with os2",
        "their hand",
        "their field",
        "their banished",
        "what is om2",
        "om2",
        "os2",
        "o1",
        "chain ",
        "their ",
        "their m",
        "ban o",
    ];
    for line in lines.into_iter().chain([begun.as_str(), &format!("a {begun}"), &format!("their {begun}")]) {
        t.duels(|d, _| d.open_spotlight(line, Mode::Typing));
        silent(t, theirs, &format!("{line:?} in the Spotlight"));
        for _ in 0..6 {
            t.key("down");
            silent(t, theirs, &format!("{line:?}, its rows walked"));
        }
        t.key("tab");
        silent(t, theirs, &format!("{line:?}, a row taken"));
        t.duels(|d, _| {
            d.close_spotlight();
            d.open_spotlight(line, Mode::Typing);
        });
        // The table is put back as it was, so the next line finds the same one.
        let table = t.duel().game.clone();
        t.key("enter");
        silent(t, theirs, &format!("{line:?}, Enter pressed"));
        t.duels(|d, _| {
            d.close_spotlight();
            d.game = table;
            d.clear_selection();
        });
    }
}

#[test]
fn at_a_seats_own_eyes_no_card_it_has_not_seen_is_named_on_the_desk() {
    let (t, theirs, ours) = apart(Form::Desk, (1920, 1080), 1.0);
    nothing_named(t, &theirs, &ours);
}

#[test]
fn nor_in_a_narrow_window() {
    let (t, theirs, ours) = apart(Form::Desk, (1280, 800), 1.0);
    nothing_named(t, &theirs, &ours);
}

#[test]
fn nor_on_a_tablet() {
    let (t, theirs, ours) = apart(Form::Tablet, (2560, 1600), 2.0);
    nothing_named(t, &theirs, &ours);
}

#[test]
fn nor_on_a_phone() {
    let (t, theirs, ours) = apart(Form::Phone { tall: true }, (1080, 2400), 2.625);
    nothing_named(t, &theirs, &ours);
}

#[test]
fn a_card_carried_from_a_hidden_hand_says_nothing_of_what_it_is() {
    let (mut t, theirs, _) = apart(Form::Desk, (1920, 1080), 1.0);
    let uid = t.hand(1)[0];
    let from = t.card(uid);
    for to in [t.at_zone(1, ZoneKind::Monster, 2), t.at_pile(1, PileKind::Gy), t.at_pile(1, PileKind::Deck)] {
        t.lift(from, to);
        t.window.hands.lay_out();
        assert!(t.duel().carrying);
        silent(&t, &theirs, "carried");
        t.window.hands.dispatch(Input::Left);
        t.window.hands.dispatch(Input::Released(-50.0, -50.0, Button::Primary));
        t.still();
    }
}

/// One's own Deck laid open is read card by card, by the pointer and by the keys, as its faces are drawn there; closed, the
/// same card says nothing. The other seat's Deck laid open says nothing at all, nor does a card never told to this table (B920).
#[test]
fn ones_own_open_deck_is_read_and_nobody_elses() {
    let (mut t, theirs, ours) = apart(Form::Desk, (1920, 1080), 1.0);
    // Nothing of the near seat's stands on the table to be named by: its hand goes back on top, where it is remembered.
    for uid in t.hand(0) {
        t.put(uid, onto(0, PileKind::Deck));
    }
    let read = |t: &mut Table, uid: i32| {
        t.duels(|d, _| d.inspected = Some(uid));
        t.window.hands.lay_out();
    };
    let (mine, other) = (t.pile(0, PileKind::Deck)[20], t.pile(1, PileKind::Deck)[20]);
    t.duels(|d, _| d.open_pile(0, PileKind::Deck));
    read(&mut t, mine);
    assert!(t.window.says(&ours) && !t.window.says("A face-down card"), "{:?}", t.window.said());
    let slot = FocusSlot::PileCard(0, PileKind::Deck, 20);
    t.duels(|d, app| d.focus_on(app, Some(slot)));
    t.window.hands.lay_out();
    assert!(!t.window.mentions("face-down"), "the keys' tag names it too: {:?}", t.window.said());
    // Theirs, read while one's own lies open.
    t.duels(|d, _| d.clear_focus());
    read(&mut t, other);
    assert!(t.window.says("A face-down card"));
    silent(&t, &theirs, "theirs read, one's own open");
    t.duels(|d, _| d.close_strip());
    read(&mut t, mine);
    assert!(t.window.says("A face-down card") && !t.window.says(&ours), "closed: {:?}", t.window.said());
    t.duels(|d, _| d.open_pile(1, PileKind::Deck));
    read(&mut t, other);
    assert!(t.window.says("A face-down card"));
    silent(&t, &theirs, "their Deck open and read");
}

/// A material is on the table for both to read, as Kotlin's `DuelSight` has it, its monster set or not.
#[test]
fn a_material_is_everyones_and_its_set_monster_is_not() {
    let (mut t, theirs, _) = apart(Form::Desk, (1920, 1080), 1.0);
    let hand = t.hand(1);
    t.duels(|d, app| d.verb(app, hand[0], DuelVerb::Set, Aim { seat: Some(1), ..Aim::default() }));
    let to = Place::Under(Under { host: hand[0], index: -1 });
    let under = Move { uid: hand[1], to, pos: None, how: None, over: false };
    t.duels(|d, app| d.act(app, &[DuelAction::Move(under)], Some(1)));
    t.click_at(t.card(hand[0]), Button::Primary);
    assert!(t.window.says("A face-down card") && t.window.says("Materials \u{b7} 1"), "{:?}", t.window.said());
    assert!(t.window.says(&theirs), "its material is named");
}

#[test]
fn a_card_sent_to_the_graveyard_is_everyones_to_read() {
    let (mut t, theirs, _) = apart(Form::Desk, (1920, 1080), 1.0);
    let uid = t.hand(1)[0];
    t.put(uid, onto(1, PileKind::Gy));
    assert!(t.everything().iter().any(|w| w.contains(&theirs)), "seen now, and named");
}

/// A review of the replay whose every word on the far seat's decisions names what that seat held, its own mistakes Ai's to learn
/// from.
fn reviewed(t: &Table, id: &str, theirs: &str) {
    let one = |at: usize| {
        format!(
            r#"{{"at": {at}, "seat": 1, "by": "ai", "knows": "self", "mark": "BLUNDER", "drop": 20.0, "worlds": 8, "turn": 1,
                "phase": "Main 1", "played": "Set {theirs}", "best": "Summon {theirs}", "line": ["Summon {theirs}"]}}"#
        )
    };
    let decisions: Vec<String> = (0..30).map(one).collect();
    let folder = t.window.dir.path().join("data").join("duel").join("coach");
    std::fs::create_dir_all(&folder).expect("a folder");
    let text = format!(r#"{{"replay": "{id}", "decisions": [{}]}}"#, decisions.join(", "));
    std::fs::write(folder.join(format!("{id}.json")), text).expect("written");
}

/// A duel of cards the near seat has not seen, kept and watched again, a review of it beside it: the replay's bar, its log at every step, a move put
/// into it and the library say no more than the table did.
fn replayed(form: Form, size: (i32, i32), density: f32) {
    let (mut t, theirs, _) = apart(form, size, density);
    let hand = t.hand(1);
    for (uid, verb) in [(hand[0], DuelVerb::Set), (hand[1], DuelVerb::BanishDown), (hand[2], DuelVerb::DeckTop)] {
        t.duels(|d, app| d.verb(app, uid, verb, Aim { seat: Some(1), ..Aim::default() }));
    }
    let id = t.duels(|d, app| {
        d.save_replay(app, "");
        format!("r{}", d.now())
    });
    reviewed(&t, &id, &theirs);
    t.window.hands.app.go(neue_pages::shell::PageId::Duel, Some("replays".into()));
    t.window.settled();
    silent(&t, &theirs, "in the library");
    t.key("escape");
    t.duels(|d, _| assert!(d.open_replay(&id, Some(0))));
    for drawer in [None, Some(Drawer::Log), Some(Drawer::Card)] {
        t.duels(|d, _| {
            d.drawer = drawer;
            d.seek(0);
        });
        for _ in 0..12 {
            t.duels(|d, _| d.step(neue_core::duel::replay::replays::ReplayUnit::Group, true));
            silent(&t, &theirs, "a step on");
        }
    }
    assert!(t.window.says("20 points of win chance given up"), "the review is on the bar: {:?}", t.window.said());
    assert!(!t.window.mentions("Teach"));
    t.duels(|d, _| (d.drawer, d.inspected) = (None, Some(hand[0])));
    silent(&t, &theirs, "read in the replay");
    t.duels(|d, app| d.verb(app, hand[3], DuelVerb::Set, Aim { seat: Some(1), ..Aim::default() }));
    silent(&t, &theirs, "a move put into it");
    t.duels(|d, _| d.delete_step());
    t.duels(|d, _| d.annotate("a word here"));
    silent(&t, &theirs, "a step cut and a note written");
    t.duels(|d, app| d.branch(app));
    silent(&t, &theirs, "played on from");
}

/// A replay opened as the table waits for its next player is there to be watched, and the table under it is covered still.
#[test]
fn a_replay_is_watched_over_a_covered_table() {
    let (mut t, theirs, ours) = apart(Form::Desk, (1920, 1080), 1.0);
    let id = t.duels(|d, app| {
        d.save_replay(app, "");
        format!("r{}", d.now())
    });
    t.duels(|d, app| d.swap(app));
    let waits = "turn to look.";
    assert!(t.window.mentions(waits));
    t.duels(|d, _| assert!(d.open_replay(&id, None)));
    // By the eyes of the one at the bottom, as any replay is.
    t.duels(|d, _| d.seek(usize::MAX));
    assert!(!t.window.mentions(waits) && t.everything().iter().any(|w| w.contains(&theirs)), "{:?}", t.window.said());
    silent(&t, &ours, "watched");
    t.duels(|d, _| d.close_replay());
    assert!(t.window.mentions(waits), "{:?}", t.window.said());
    for name in [&ours, &theirs] {
        silent(&t, name, "the table again");
    }
}

#[test]
fn a_replay_names_no_card_its_seat_has_not_seen() {
    replayed(Form::Desk, (1920, 1080), 1.0);
    replayed(Form::Phone { tall: true }, (1080, 2400), 2.625);
}

/// A guest's table, the host's settings and the guest's own showing both hands to whoever asks: it is drawn from the view the
/// guest's seat was sent, so nothing on it can name what the host holds.
#[test]
fn a_guests_table_names_nothing_the_host_has_not_shown() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, theirs, hosts) = apart(form, size, density);
        t.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
        let hand = t.hand(0);
        for (uid, verb) in [(hand[0], DuelVerb::Set), (hand[1], DuelVerb::BanishDown), (hand[2], DuelVerb::DeckTop)] {
            assert!(t.duels(|d, app| d.verb(app, uid, verb, Aim::default())));
        }
        t.duels(|d, app| common::duel::guested(app, d));
        assert_eq!(t.bottom(), 1);
        silent(&t, &hosts, "sat down");
        assert!(t.everything().iter().any(|w| w.contains(&theirs)) || form.phone(), "its own cards it reads");
        let s = t.state();
        let shown: Vec<i32> = s.cards.values().map(|c| c.uid).filter(|uid| t.has_card(*uid)).collect();
        for uid in shown {
            if !form.touch() {
                t.window.point(t.card(uid));
                silent(&t, &hosts, "under the pointer");
            }
            t.duels(|d, _| d.inspected = Some(uid));
            silent(&t, &hosts, "read");
        }
        for drawer in [Drawer::Log, Drawer::Card] {
            t.duels(|d, _| d.drawer = Some(drawer));
            silent(&t, &hosts, "in a drawer");
        }
        for kind in [PileKind::Banished, PileKind::Deck, PileKind::Extra] {
            t.duels(|d, _| d.open_pile(0, kind));
            silent(&t, &hosts, "a pile of theirs open");
        }
        // Its own Deck open: the host never told it what lies there, so each card is a face-down one and no unknown one.
        t.window.hands.dispatch(Input::Left);
        t.duels(|d, _| d.open_pile(1, PileKind::Deck));
        let deck = t.pile(1, PileKind::Deck);
        assert!(!deck.is_empty() && t.state().card(deck[0]).is_some_and(|c| c.code == 0));
        for uid in deck.into_iter().take(3) {
            t.duels(|d, _| d.inspected = Some(uid));
            assert!(t.window.says("A face-down card"), "{:?}", t.window.said());
        }
        t.window.hands.app.update_settings(|s| s.duel.two_sided = false);
        t.duels(|_, _| ());
        silent(&t, &hosts, "one side of the table");
    }
}

/// A card read in one's own open Deck is the other seat's to read neither as the table is turned nor as their own is open.
#[test]
fn a_card_read_in_an_open_deck_is_shut_as_the_table_is_turned() {
    let (mut t, theirs, ours) = apart(Form::Desk, (1920, 1080), 1.0);
    let top = t.pile(0, PileKind::Deck)[0];
    t.duels(|d, _| {
        d.open_pile(0, PileKind::Deck);
        d.inspected = Some(top);
    });
    let panel = |t: &Table| t.window.said().iter().filter(|w| **w == "A face-down card").count();
    assert_eq!(panel(&t), 0, "it is read");
    t.duels(|d, app| d.swap(app));
    assert!(t.duel().covered && t.bottom() == 1);
    silent(&t, &ours, "covered");
    silent(&t, &theirs, "covered");
    t.key("enter");
    assert!(!t.duel().covered && t.duel().inspected.is_none(), "nothing is read there now");
    silent(&t, &ours, "the table turned");
    t.duels(|d, _| d.open_pile(1, PileKind::Deck));
    silent(&t, &ours, "their own Deck open");
    assert!(t.everything().iter().any(|w| w.contains(&theirs)));
    t.duels(|d, app| d.swap(app));
    t.key("enter");
    silent(&t, &theirs, "turned back");
}

/// What the near seat does to cards it has not seen, kept as a combo from the dialog and from the log's own lines, and played
/// again: the file, the dialog and what is said of the run call them by where they stand.
#[test]
fn a_combo_names_no_card_its_seat_has_not_seen() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, theirs, ours) = apart(form, size, density);
        let sets = |t: &mut Table| {
            let hand = t.hand(1);
            for (uid, kind) in [(hand[0], ZoneKind::Monster), (hand[1], ZoneKind::Spell)] {
                let Place::Zone(at) = zone(1, kind, 2) else { unreachable!() };
                let aim = Aim { zone: Some(at), seat: Some(1), ..Aim::default() };
                t.duels(|d, app| d.verb(app, uid, DuelVerb::Set, aim));
            }
        };
        t.duels(|d, _| d.game.as_mut().expect("a duel").header.seats[0].deck_id = Some("near".into()));
        sets(&mut t);
        let first = t.entries();
        for line in ["main1", "s h1 m1", "t om3", "h om3", "h os3"] {
            t.played(line);
        }
        t.duels(|d, app| {
            let last = d.game.as_ref().map_or(0, |g| i32::try_from(g.cursor).expect("few")) - 1;
            d.log_pick = vec![i32::try_from(first).expect("few"), last];
            d.drawer = app.builder.form.phone().then_some(Drawer::Log);
        });
        t.click("duel:log:combo");
        assert!(t.note().starts_with("Kept"), "{}", t.note());
        silent(&t, &theirs, "the lines picked kept");
        t.click("duel:combos");
        t.reach("duel:combo:record");
        t.click("duel:combo:record");
        assert!(t.note().starts_with("Kept"), "{}", t.note());
        silent(&t, &theirs, "the turn kept");
        let file = t.window.dir.path().join("data/duel/combos/near.json");
        let kept = std::fs::read_to_string(&file).expect("the combos");
        assert!(kept.contains(&ours) && kept.contains("om3") && !kept.contains(&theirs), "{kept}");
        // Played again where nothing stands in the places it names, and where others do.
        for again in [false, true] {
            if again {
                sets(&mut t);
            }
            t.duels(|d, _| d.log_pick = Vec::new());
            t.click("duel:combo:run:1");
            silent(&t, &theirs, "a combo run");
            t.pass(3_000);
            silent(&t, &theirs, "a combo played out");
            t.click("duel:combos");
        }
    }
}

/// What is said at the table and what it says back, in words and aloud: the words likely to be said are of cards the near seat
/// has seen or plays, and a far card is called by where it stands.
#[test]
fn a_voice_names_no_card_its_seat_has_not_seen() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let (mut t, theirs, ours) = apart(form, size, density);
        let ear = Ear::given(&mut t);
        t.window.hands.app.update_settings(|s| s.duel.speak = true);
        let hand = t.hand(1);
        for (uid, kind) in [(hand[0], ZoneKind::Monster), (hand[1], ZoneKind::Spell)] {
            let Place::Zone(at) = zone(1, kind, 2) else { unreachable!() };
            let aim = Aim { zone: Some(at), seat: Some(1), ..Aim::default() };
            t.duels(|d, app| d.verb(app, uid, DuelVerb::Set, aim));
        }
        for line in ["main1", "summon h1 to m1", "bp"] {
            t.played(line);
        }
        let mut read = Vec::new();
        for said in [
            "attack their monster three with monster one",
            "target their monster three",
            "destroy the back row three of my opponent",
            "read their monster three",
            "how many cards in their hand",
            "flip their spell three",
            "banish the first card in their hand",
            "attack om3 with m1",
        ] {
            t.key("m");
            ear.tells(&mut t, Heard::Partial(said.into()));
            silent(&t, &theirs, "listening");
            assert!(ear.told().hints.contains(&ours) && !ear.told().hints.contains(&theirs));
            ear.tells(&mut t, Heard::Words(said.into()));
            silent(&t, &theirs, said);
            read.extend(ear.aloud());
        }
        t.key("m");
        ear.tells(&mut t, Heard::Words("yes".into()));
        silent(&t, &theirs, "made");
        read.extend(ear.aloud());
        assert!(read.len() >= 8 && read.iter().all(|words| !words.contains(&theirs)), "{read:?}");
        assert!(read.iter().any(|words| words.contains(&ours) && words.contains("face-down")), "{read:?}");
    }
}

/// Cards of the samples' first seat nobody across the table has seen a copy of.
const UNSEEN: [&str; 5] =
    ["Gatekeeper Echo", "Gatekeeper Toll", "Gatekeeper Gate", "Gatekeeper Oath", "Gatekeeper Colossus"];

fn unnamed(t: &Table, when: &str) {
    for name in UNSEEN {
        silent(t, name, when);
    }
}

/// The samples' table from the second seat's chair, with its eyes alone. `at_once`: a link resolves as it is made, and else its
/// questions come when it does.
fn across((form, size, density): (Form, (i32, i32), f32), at_once: bool) -> Table {
    let mut t = Table::bare(form, size, density);
    // The cards' own faces are there to be drawn, as in the app.
    t.window.hands.app.builder.cards = CardIndex::build(fx_samples::cards()).into();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.duels(|d, app| {
        shortcut::dealt(app, d, false);
        shortcut::resolves(d, at_once);
        d.swap(app);
        d.covered = false;
    });
    assert_eq!(t.bottom(), 1);
    t
}

/// The link just made resolved as written, where it waits for that.
fn goes_on(t: &mut Table) {
    if t.duel().choosing().is_none() {
        t.duels(|d, app| assert!(d.resolve_by_shortcut(app, false), "{:?}", d.problem));
    }
}

/// Every candidate, row and zone of the question standing pointed at, walked to, and what it says typed at it.
fn looked_over(t: &mut Table, when: &str) {
    unnamed(t, when);
    let touch = t.window.hands.app.builder.form.touch();
    if !touch {
        let presses = t.window.hands.page.presses();
        let of_it = |(p, at): &(&neue_kit::press::Press, [f32; 4])| {
            p.name.starts_with("duel:shortcut:").then(|| (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])))
        };
        let spots: Vec<(f32, f32)> = presses.iter().filter_map(of_it).collect();
        let among = t.duel().choosing().and_then(|c| c.cards()).map(|q| q.among.clone()).unwrap_or_default();
        let cards = among.into_iter().filter(|u| t.has_card(*u)).map(|u| t.card(u)).collect::<Vec<_>>();
        let zones = (0..5).map(|i| t.at_zone(0, ZoneKind::Monster, i));
        for at in spots.into_iter().chain(cards).chain(zones).collect::<Vec<_>>() {
            t.window.point(at);
            assert!(t.duel().choosing().is_some(), "{when}, pointed at {at:?}: it still asks");
            unnamed(t, &format!("{when}, pointed at {at:?}"));
        }
    }
    for _ in 0..t.duel().choosing().map_or(0, |c| c.cards().map_or(6, |q| q.among.len())) {
        t.key("right");
        assert!(t.duel().choosing().is_some(), "{when}, its keys walked: it still asks, {}", t.note());
        unnamed(t, &format!("{when}, its keys walked"));
    }
    // A name typed that is there and one that is not are told the same.
    let mut told = Vec::new();
    for name in ["Gatekeeper Echo", "Gatekeeper Nobody"] {
        if t.duel().choosing().is_some_and(Choosing::declares) {
            t.duels(|d, _| d.write_in_choice(name));
            told.push(t.duels(|d, app| d.declared(app).len()).to_string());
            t.duels(|d, _| d.write_in_choice(""));
            continue;
        }
        t.duels(|d, app| assert!(!d.typed_answer(app, name), "{when}: {name} is not one it can be told of"));
        let hint = t
            .duel()
            .choosing()
            .and_then(|c| c.hint.clone())
            .unwrap_or_else(|| panic!("{when}: no hint, {:?}, {}", t.duel().choosing(), t.note()));
        told.push(hint.replace(name, "it"));
    }
    assert_eq!(told[0], told[1], "{when}");
}

/// The other seat uses its effects at this seat's screen: each question they come to, with none of its cards named.
fn asked_across(screen: (Form, (i32, i32), f32), at_once: bool) {
    let on = |t: &mut Table, uids: &[i32]| {
        t.duels(|d, _| shortcut::take(d, uids));
        unnamed(t, "picked");
    };
    for (effect, uids) in [
        ("call", vec![uid::ECHO_HAND]),
        ("call", vec![uid::ECHO_DECK[0]]),
        ("rally", vec![uid::ECHO_HAND, uid::VELL_HAND]),
        ("sweep", vec![uid::SENTRY]),
    ] {
        let mut t = across(screen, at_once);
        t.duels(|d, app| d.use_shortcut(app, uid::HERALD, None));
        looked_over(&mut t, "which effect");
        t.duels(|d, app| assert!(d.typed_answer(app, effect), "{:?}", d.problem));
        goes_on(&mut t);
        looked_over(&mut t, effect);
        on(&mut t, &uids);
        if effect == "sweep" {
            continue;
        }
        t.duels(|d, app| assert!(d.confirm_choice(app), "{:?}", d.problem));
        assert!(t.duel().choosing().is_some());
        looked_over(&mut t, &format!("{effect}, where it goes"));
        t.duels(|d, app| d.choice_back(app));
        unnamed(&t, "a choice back");
    }
    // Toll and Oath, laid face-up first, so that they may be used and what they look for may not be told.
    for (spell, name) in [(uid::TOLL, "Gatekeeper Toll"), (uid::OATH, "Gatekeeper Oath")] {
        let mut t = across(screen, at_once);
        // By way of the GY, where both see it: Set from there it is still known.
        let gy = Place::Pile(Pile { seat: 0, kind: PileKind::Gy, at: None });
        let to = |to, pos| DuelAction::Move(Move { uid: spell, to, pos, how: None, over: false });
        let set = to(zone(0, ZoneKind::Spell, 2), Some(CardPosition::FaceDownAtk));
        t.duels(|d, app| assert!(d.act(app, &[to(gy, None), set], Some(0)), "{:?}", d.problem));
        t.window.hands.app.notes = neue_pages::shell::Notes::default();
        // A card that reached the GY is in the open: from then on its name may be said.
        let others = |t: &Table, when: &str| {
            let s = t.state();
            let gy = t.pile(0, PileKind::Gy);
            let open: Vec<String> = gy.iter().filter_map(|u| s.card(*u)).map(|c| shortcut::name_of(c.code)).collect();
            let hidden = UNSEEN.iter().filter(|n| **n != name && !open.iter().any(|o| o == *n));
            hidden.for_each(|name| silent(t, name, when));
        };
        t.duels(|d, app| assert!(d.use_shortcut(app, spell, None), "{:?}", d.problem));
        for step in 0..8 {
            if step == 1 {
                goes_on(&mut t);
            }
            others(&t, &format!("{name}, question {step}"));
            let Some(c) = t.duel().choosing() else { break };
            if c.declares() {
                for typed in ["", "Gate", "Echo"] {
                    t.duels(|d, _| d.write_in_choice(typed));
                    let rows = t.duels(|d, app| d.declared(app));
                    let seen = rows.iter().filter(|r| r.index.is_some());
                    seen.for_each(|r| assert!(!UNSEEN.contains(&r.name.as_str()) || r.name == name, "{r:?}"));
                }
                break;
            }
            t.duels(|d, _| shortcut::take(d, &uid::ECHO_DECK));
            others(&t, &format!("{name}, question {step}, picked"));
            t.duels(|d, app| assert!(d.confirm_choice(app)));
        }
    }
}

#[test]
fn a_shortcut_of_the_other_seats_names_nothing_this_one_has_not_seen_on_the_desk() {
    let desk = (Form::Desk, (1920, 1080), 1.0);
    asked_across(desk, true);
    asked_across(desk, false);
}

/// A card this seat cannot see is its back in the window, the same whichever it is, and its face once it may be seen.
#[test]
fn a_card_not_seen_is_drawn_as_its_back_among_the_candidates() {
    let screens = [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)];
    for (form, size, density) in screens {
        let drawn = |code: i32, pos: CardPosition| {
            let mut t = across((form, size, density), true);
            // Art told apart at any size.
            for (code, colour) in [(fx_samples::SENTRY, Color::GREEN), (fx_samples::WARDEN, Color::BLUE)] {
                let mut art = surfaces::raster_n32_premul((60, 88)).expect("a surface");
                art.canvas().clear(colour);
                t.window.hands.app.faces.put(code, art.image_snapshot());
            }
            t.duels(|d, app| {
                d.swap(app);
                d.covered = false;
                // Theirs, laid by hand from where nobody saw it.
                let theirs = |c: &&i32| d.state().and_then(|s| s.card(**c)).is_some_and(|i| i.code == code);
                let s = d.state().expect("a duel").clone();
                let deck = s.seats[1].deck.clone();
                let card = *deck.iter().find(theirs).expect("one of theirs");
                let to = zone(1, ZoneKind::Monster, 3);
                let lay = DuelAction::Move(Move { uid: card, to, pos: Some(pos), how: None, over: false });
                assert!(d.act(app, &[lay], Some(1)), "{:?}", d.problem);
                assert!(d.use_shortcut(app, uid::HERALD, Some("sweep")), "{:?}", d.problem);
            });
            t.window.hands.lay_out();
            let card = t.zone(1, ZoneKind::Monster, 3).expect("laid");
            let among = t.duel().choosing().and_then(|c| c.cards()).map(|q| q.among.clone()).expect("which to destroy");
            let at = among.iter().position(|u| *u == card).expect("a candidate");
            let [l, top, r, bottom] =
                t.window.hands.page.press_at(&format!("duel:shortcut:pick:{at}")).expect("its cell");
            t.window.cut([l, top, r, bottom].map(|v| v.round() as i32))
        };
        let (sentry, warden) = (fx_samples::SENTRY, fx_samples::WARDEN);
        let (down, up) = (CardPosition::FaceDownDef, CardPosition::FaceUpAtk);
        assert!(drawn(sentry, down) == drawn(warden, down), "{form:?}: which it is can be seen");
        assert!(drawn(sentry, up) != drawn(warden, up) && drawn(sentry, up) != drawn(sentry, down), "{form:?}");
    }
}

#[test]
fn nor_on_a_phone_where_the_faces_name_the_cells() {
    let phone = (Form::Phone { tall: true }, (1080, 2400), 2.625);
    asked_across(phone, true);
    asked_across(phone, false);
}

#[test]
fn a_shortcut_typed_for_a_card_not_seen_says_no_more_than_for_any_other() {
    let mut t = across((Form::Desk, (1920, 1080), 1.0), true);
    // Two of theirs set where this seat cannot see them: Echo and Vell have an effect written, or none.
    for (i, u) in [uid::ECHO_HAND, uid::VELL_HAND].into_iter().enumerate() {
        let at = i32::try_from(i).expect("a few") + 1;
        t.duels(|d, app| shortcut::face_down(app, d, u, zone(0, ZoneKind::Monster, at)));
    }
    t.window.hands.app.notes = neue_pages::shell::Notes::default();
    let mut said = Vec::new();
    for line in [
        "u om2",
        "u om3",
        "use om2 draw",
        "use om3 draw",
        "u o1",
        "u om1 call pick=gatekeeper echo",
        "u om1 call pick=nobody",
    ] {
        t.duels(|d, app| d.run_line(app, line));
        unnamed(&t, line);
        said.push(t.note().replace("om3", "om2").replace("gatekeeper echo", "it").replace("nobody", "it"));
        t.duels(|d, _| {
            d.close_choice();
            d.open_spotlight(line, Mode::Typing);
        });
        unnamed(&t, &format!("{line} in the Spotlight"));
        for _ in 0..4 {
            t.key("down");
            unnamed(&t, &format!("{line}, its rows walked"));
        }
        t.duels(|d, _| d.close_spotlight());
    }
    assert_eq!((&said[0], &said[2]), (&said[1], &said[3]), "{said:?}");
    assert_eq!(said[5], said[6], "{said:?}");
}
/// The app's own search playing the far seat: neither its moves, its thinking nor its notes name what that seat holds.
#[test]
fn the_search_across_the_table_names_nothing_of_its_hand() {
    let (mut t, theirs, _) = apart(Form::Desk, (1920, 1080), 1.0);
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        (s.duel.ai_player, s.duel.ai_plays) = ("search".into(), true);
        (s.duel.ai_strength, s.duel.ai_pace) = ("fast".into(), 0);
    });
    t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    let begun = std::time::Instant::now();
    while t.state().turn == 2 {
        assert!(begun.elapsed().as_secs() < 60, "its turn has no end");
        t.window.hands.dispatch(Input::Tick);
        t.window.hands.lay_out();
        // What it puts face-up on the table is everyone's to read.
        let s = t.state();
        if s.on_field().iter().all(|uid| s.card(*uid).is_some_and(|c| c.controller == 0 || !c.face_up())) {
            silent(&t, &theirs, "while it plays");
        } else {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

/// The person never looks out of the seat Ai plays: a new duel seats them across from it, and so does one read from its file,
/// one played on from a replay, and Ai's sitting down to it. The table is not turned to Ai's seat, and one for two people is.
#[test]
fn the_person_sits_across_from_ai() {
    let (mut t, _, its) = apart(Form::Desk, (1920, 1080), 1.0);
    let header = t.duel().game.as_ref().expect("a duel").header.clone();
    let eyes = |t: &Table| t.duel().viewers(&t.window.hands.app);
    let plays = |t: &mut Table, seat: Option<i32>| {
        t.window.hands.app.update_settings(|s| {
            (s.ai.enabled, s.duel.ai_plays) = (true, seat.is_some());
            s.duel.ai_seat = seat.unwrap_or(s.duel.ai_seat);
        });
        t.window.hands.dispatch(Input::Tick);
    };
    plays(&mut t, Some(0));
    assert_eq!((t.bottom(), eyes(&t)), (1, vec![1]), "it sat down where they were");
    silent(&t, &its, "Ai's hand");
    t.duels(|d, app| d.swap(app));
    assert_eq!(t.bottom(), 1);
    assert!(t.note().starts_with("Ai plays the other seat"), "{}", t.note());
    t.duels(|d, app| {
        d.start(app, &DuelHeader { id: "another".into(), ..header.clone() });
        assert_eq!(d.bottom, 1, "at once");
    });
    let game = t.duel().game.clone().expect("a duel");
    t.duels(|d, app| {
        d.open_game("An old one", &game);
        d.branch(app);
    });
    t.window.hands.dispatch(Input::Tick);
    assert_eq!((t.bottom(), eyes(&t)), (1, vec![1]));
    t.opened_again();
    t.window.hands.dispatch(Input::Tick);
    assert_eq!(t.bottom(), 1, "read from its file");
    // Two people at one screen: a new duel begins at the first seat, and the table is turned as they like.
    plays(&mut t, None);
    t.duels(|d, app| {
        d.start(app, &header);
        assert_eq!(d.bottom, 0);
        d.swap(app);
        assert_eq!(d.bottom, 1);
        d.swap(app);
        assert_eq!(d.bottom, 0);
    });
    plays(&mut t, Some(1));
    assert_eq!(t.bottom(), 0);
}
