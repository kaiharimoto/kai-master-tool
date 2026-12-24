//! What each seat sees at one screen: with only the acting seat's eyes, nothing on the page, in a menu, by the pointer, in the
//! log, in a note or read aloud names a card that seat has not seen.

mod common;

use common::table::{NAMES, Table, onto, zone};
use neue_core::duel::action::{DuelAction, Move, Place, Under};
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::pages::duel::duels::{Aim, Drawer};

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
        t.duels(|d, app| d.open_pile(app, 1, kind));
        silent(&t, theirs, "their pile open");
        t.duels(|d, app| d.close_strip(app));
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
    t.duels(|d, _| d.redo());
    for line in ["see om2", "read os2", "s o1", "a o1", "?hand"] {
        t.duels(|d, app| d.run_line(app, line));
        silent(&t, theirs, line);
    }
    // From the other chair it is the near seat that is hidden, in the log's old lines too.
    t.duels(|d, app| d.swap(app));
    t.window.hands.app.notes = neue_pages::shell::Notes::default();
    t.duels(|d, _| {
        d.clear_selection();
        d.inspected = None;
    });
    assert!(t.everything().iter().any(|w| w.contains(theirs)) || t.window.hands.app.builder.form.phone());
    silent(&t, ours, "from the other chair");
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
    t.duels(|d, app| assert!(d.open_replay(app, &id, Some(0))));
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
    t.duels(|d, _| d.branch());
    silent(&t, &theirs, "played on from");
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
            t.duels(|d, app| d.open_pile(app, 0, kind));
            silent(&t, &hosts, "a pile of theirs open");
        }
        t.window.hands.app.update_settings(|s| s.duel.two_sided = false);
        t.duels(|_, _| ());
        silent(&t, &hosts, "one side of the table");
    }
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
