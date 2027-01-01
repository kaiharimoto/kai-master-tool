//! A duel on two devices: two apps in one test, each with a page, a folder and a duel of its own, over a real socket on this
//! machine. The host holds the duel; the guest is sent what its own seat sees and asks for its moves.

use neue_pages_common as common;
/// What ends the socket's reading.
#[path = "../../neue-net/src/ends.rs"]
#[allow(dead_code)]
mod ends;
/// The socket itself, as the app hands it to the pages: the pages may not reach it otherwise (`cargo xtask deps`).
#[path = "../../neue-net/src/table.rs"]
#[allow(dead_code)]
mod table;
/// What the socket's file asks of the system for a quiet line, which its own crate tests: nothing here, where nobody goes quiet.
mod alive {
    pub fn asked_after<S>(_: &S) {}
}

use std::net::Ipv4Addr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use common::ear::Ear;
use common::lounge::Door;
use common::table::{Table, onto, zone};
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Move, Place, Zone};
use neue_core::duel::dice::throw::DiceThrow;
use neue_core::duel::lounge::lounge_wire::{Create, Enter, LoungeWire};
use neue_core::duel::net::duel_host::MOVED_ON;
use neue_core::duel::net::duel_wire::{self, Hello, Intent, Look, Next, Played, TakeBack, Wire};
use neue_core::duel::net::{net_match, net_replay, pair_code};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::duel::view::DuelView;
use neue_core::layout::duel_layout::DuelSpot;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan};
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::lounge::center::{self, Center, PASSCODE};
use neue_pages::lounge::client::Client;
use neue_pages::pages::duel::duels::Aim;
use neue_pages::pages::duel::net::{Network, Role, table_over};
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_parity::hurt::{self, Dice};
use neue_specimen::picture::Picture;
use neue_store::secrets::Secrets;

/// A window with a way to the network, as the app gives it one: this machine's own.
fn app() -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    wired(&mut t);
    t
}

fn wired(t: &mut Table) {
    let open = |guests, port| table::open_at(Ipv4Addr::LOCALHOST, guests, port).map(Some);
    table_over(&mut t.window.hands.app, Network { open, dial: table::dial, talk: table::talk });
    // Every table is dealt alike. Nobody rolls: the first seat goes first.
    t.duels(|d, _| d.net.chance = || 41);
    t.window.hands.app.update_settings(|s| s.duel.opening_roll = false);
}

/// Both windows tick, as what the threads found wakes them, until `done`.
fn until(two: &mut [&mut Table], what: &str, done: impl Fn(&[&mut Table]) -> bool) {
    let begun = Instant::now();
    while !done(two) {
        assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came");
        std::thread::sleep(Duration::from_millis(2));
        for t in two.iter_mut() {
            t.window.hands.dispatch(Input::Tick);
        }
    }
    for t in two.iter_mut() {
        t.window.settled();
        t.still();
    }
}

/// A table opened from New duel, and its code.
fn hosted(host: &mut Table) -> String {
    host.click("duel:bar:new");
    host.click("duel:setup:who:3");
    host.click("duel:setup:where:1");
    host.click("duel:setup:open");
    host.duel().net.code.clone().expect("a code")
}

/// The code typed in New duel on the other device, and the table joined.
fn joins(guest: &mut Table, code: &str) {
    guest.click("duel:bar:new");
    guest.click("duel:setup:who:3");
    guest.click("duel:setup:where:2");
    guest.click("duel:setup:code");
    guest.window.hands.typed(code);
    guest.still();
    guest.click("duel:setup:join");
}

/// Two players at one table.
fn seated() -> (Table, Table, String) {
    let (mut host, mut guest) = (app(), app());
    let code = hosted(&mut host);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    (host, guest, code)
}

/// Whether the guest's table stands where the host's log does.
fn level(two: &[&mut Table]) -> bool {
    let host = two[0].duel().game.as_ref().map(|g| g.cursor);
    let sent = two[1].duel().net.lines.last().map(|l| usize::try_from(l.i).expect("a line") + 1);
    host == sent
}

fn both(host: &mut Table, guest: &mut Table, what: &str, does: impl FnOnce(&mut Table, &mut Table)) {
    let was = host.duel().turn();
    does(host, guest);
    until(&mut [host, guest], what, |two| two[0].duel().turn() != was && level(two));
}

/// The guest's own hand, by what it is shown.
fn guests_monster(guest: &Table) -> i32 {
    guest.held(1, true, 0)
}

// ---- sitting down

#[test]
fn a_table_is_opened_joined_by_its_code_and_dealt() {
    let (mut host, mut guest) = (app(), app());
    let code = hosted(&mut host);
    assert!(host.window.says(&code) && host.window.says("Waiting for someone to join"), "{:?}", host.window.said());
    let table = pair_code::decode(&code).expect("a table's code");
    assert_eq!(table.host, "127.0.0.1");
    joins(&mut guest, "not a code");
    assert_eq!(guest.window.why_not("duel:setup:join").as_deref(), Some("Type the code the host shows"));
    guest.key("escape");
    guest.key("escape");
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    for (t, other) in [(&host, "Player 2"), (&guest, "Player 1")] {
        assert!(!t.window.hands.app.dialog_open(), "New duel has done its work");
        assert!(
            t.window.says(&format!("Online \u{b7} {other}")) && t.window.says("Ask to take back"),
            "{:?}",
            t.window.said()
        );
        assert!(!t.window.has("duel:bar:redo") && !t.window.has("duel:bar:seat"));
    }
    assert_eq!((host.duel().net.role, guest.duel().net.role), (Some(Role::Host), Some(Role::Guest)));
    assert_eq!((host.bottom(), guest.bottom()), (0, 1), "each at their own side");
    assert!(guest.duel().game.is_none(), "the guest holds no duel: what it draws is what it was sent");
    let (theirs, ours) = (host.state(), guest.state());
    for seat in 0..2 {
        let hands = [&theirs, &ours].map(|s| s.seat(seat).expect("a seat").hand.len());
        assert_eq!(hands, [5, 5]);
    }
    assert_eq!(guest.pile(1, PileKind::Deck).len(), host.pile(1, PileKind::Deck).len());
    // Everything rests, both of them waiting for a move.
    for t in [&mut host, &mut guest] {
        t.pass(4_000);
        assert_eq!(t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock), None);
    }
}

/// Whoever hands on a picture or the words of the window covers a table's code: as words, as a picture, in the table's row and
/// where it is typed.
#[test]
fn a_tables_code_says_that_it_is_a_key_wherever_it_stands() {
    let keys = |t: &Table| -> Vec<String> {
        t.window.hands.page.keys_shown().into_iter().map(|(_, words)| words.to_string()).collect()
    };
    let mut host = app();
    let code = hosted(&mut host);
    assert_eq!(keys(&host), [code.as_str(), code.as_str()], "its picture and its words");
    let mut phone = Table::phone();
    phone.duels(|d, _| {
        d.net.role = Some(Role::Host);
        d.net.code = Some(code.clone());
    });
    phone.still();
    assert!(phone.window.says(&code));
    assert_eq!(keys(&phone), [code.as_str()], "the row of the table's own");
    let mut guest = app();
    joins(&mut guest, "K7Q2");
    assert_eq!(keys(&guest), ["K7Q2"], "as far as it is typed");
}

/// A table over the network is two people's: Ai neither reads nor moves either seat there, from whichever end.
#[test]
fn ai_has_no_hand_and_no_eyes_at_a_table_of_two() {
    let (mut host, mut guest, _) = seated();
    let was = host.entries();
    for t in [&mut host, &mut guest] {
        for (name, i) in [
            ("duel_state", "{}"),
            ("duel_moves", "{}"),
            ("duel_log", "{}"),
            ("duel_act", r#"{"ops":["d"],"pace_ms":0}"#),
            ("duel_peek", r#"{"what":"hand","reason":"to look"}"#),
            ("duel_combo", r#"{"action":"run","combo_id":"c1"}"#),
            ("duel_combo", r#"{"action":"record","name":"x"}"#),
        ] {
            let (refused, said) = common::mapper::asked(&mut t.window, name, i);
            assert!(refused && said.contains("both seats are people's"), "{name}: {said}");
        }
    }
    assert_eq!(host.entries(), was);
}

#[test]
fn a_whole_duel_is_played_from_both_ends() {
    let (mut host, mut guest, _) = seated();
    // The host's turn: a monster, and the turn passed.
    let uid = host.held(0, true, 0);
    let name = host.name(uid);
    both(&mut host, &mut guest, "the host's monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    assert!(guest.everything().iter().any(|w| w.contains(&name)), "it is on the table for both");
    both(&mut host, &mut guest, "the turn", |host, _| host.click("duel:phase:end"));
    assert_eq!((guest.state().active, guest.state().turn), (1, 2));
    // The guest draws, sets a card, goes to its Battle Phase and attacks.
    both(&mut host, &mut guest, "the guest's draw", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat: 1, n: 1 })], Some(1))));
    });
    assert_eq!((host.hand(1).len(), guest.hand(1).len()), (6, 6));
    let mine = guests_monster(&guest);
    let called = guest.name(mine);
    let to = Zone { seat: 1, kind: ZoneKind::Monster, index: 2 };
    both(&mut host, &mut guest, "the guest's monster", |_, guest| {
        let aim = Aim { zone: Some(to), ..Aim::default() };
        assert!(guest.duels(|d, app| d.verb(app, mine, DuelVerb::Summon, aim)));
    });
    let stands = host.zone(1, ZoneKind::Monster, 2).expect("the guest's monster on the host's table");
    assert_eq!(host.name(stands), called);
    let by = host.duel().game.as_ref().expect("the host's").entries.last().expect("a move").by.clone().expect("whose");
    assert_eq!((by.by.as_str(), by.net, by.eyes), (Provenance::GUEST, true, None));
    both(&mut host, &mut guest, "the battle", |_, guest| guest.played("bp"));
    assert_eq!(host.state().phase, DuelPhase::Battle);
    both(&mut host, &mut guest, "the life points", |host, _| host.played("lp -8000"));
    assert!(host.window.mentions("wins"), "{:?}", host.window.said());
    assert!(guest.window.mentions("wins"), "{:?}", guest.window.said());
    assert!(!host.window.mentions("New duel starts another"), "nothing is undone at a table of two");
    // The result is the host's to keep, once the match is over or the table left (B176); and Prep is told nothing of a deck of no
    // library.
    assert!(host.duel().records.results.is_empty());
    host.click("duel:games:leave");
    host.pass(10);
    assert_eq!((host.duel().records.results.len(), practised(&mut host).len()), (1, 0));
    assert!(guest.duel().records.results.is_empty());
}

#[test]
fn the_guest_is_never_shown_nor_told_what_the_host_holds() {
    let (mut host, mut guest, _) = seated();
    // Every card of the host's hand and Deck that is not also in the guest's own sight.
    let hidden = |host: &Table, guest: &Table| -> Vec<String> {
        let own: Vec<String> = guest.state().seat(1).expect("a seat").hand.iter().map(|u| guest.name(*u)).collect();
        let mut all: Vec<String> = host.hand(0).into_iter().map(|u| host.name(u)).collect();
        all.retain(|n| !own.contains(n));
        all
    };
    let names = hidden(&host, &guest);
    assert!(!names.is_empty());
    let silent = |guest: &Table, when: &str| {
        for name in &names {
            let said = guest.everything();
            let leaks: Vec<&String> = said.iter().filter(|w| w.contains(name.as_str())).collect();
            assert!(leaks.is_empty(), "{when}: {leaks:?}");
        }
    };
    silent(&guest, "dealt");
    // A setting that shows both hands on one screen shows neither here.
    assert_eq!(guest.window.hands.app.settings().duel.knowledge, "all");
    assert_eq!(guest.duel().viewers(&guest.window.hands.app), [1]);
    assert_eq!(host.duel().viewers(&host.window.hands.app), [0]);
    let set = host.held(0, false, 0);
    both(&mut host, &mut guest, "a card set", |host, _| {
        let aim = Aim::default();
        assert!(host.duels(|d, app| d.verb(app, set, DuelVerb::Set, aim)));
    });
    silent(&guest, "set");
    for uid in guest.hand(0) {
        guest.window.point(guest.card(uid));
        silent(&guest, "pointed at");
        guest.duels(|d, _| d.inspected = Some(uid));
        silent(&guest, "read");
    }
    guest.played("their hand");
    silent(&guest, "asked");
    // What the guest holds is only what it was sent: no card of theirs has a code there.
    let s = guest.state();
    for uid in s.seat(0).expect("a seat").hand.iter().chain(s.seat(0).expect("a seat").deck.iter()) {
        assert!(s.card(*uid).is_none_or(|c| c.code == 0), "a card of theirs with its number on it");
    }
    let hosts_hand = guest.hand(1).into_iter().map(|u| guest.name(u)).collect::<Vec<_>>();
    let own = host.hand(0).into_iter().chain([set]).map(|u| host.name(u)).collect::<Vec<_>>();
    for name in hosts_hand.iter().filter(|n| !own.contains(n)) {
        assert!(
            !host.everything().iter().any(|w| w.contains(name.as_str())),
            "nor is the host shown the guest's {name}"
        );
    }
}

/// What the table shows of a seat's two dice, and how they were thrown.
fn rolled(t: &Table, seat: usize) -> (Vec<i32>, Option<DiceThrow>) {
    t.state().opening.as_ref().map(|o| (o.dice[seat].clone(), o.throws[seat].clone())).unwrap_or_default()
}

#[test]
fn each_player_throws_its_own_dice_and_the_host_says_what_they_read() {
    let (mut host, mut guest) = (app(), app());
    for t in [&mut host, &mut guest] {
        t.window.hands.app.update_settings(|s| s.duel.opening_roll = true);
    }
    let code = hosted(&mut host);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    assert!(guest.window.says("Opening roll"), "{:?}", guest.window.said());
    for (t, seat) in [(&host, 0), (&guest, 1)] {
        assert!(
            t.duel().may_roll(&t.window.hands.app, seat, true)
                && !t.duel().may_roll(&t.window.hands.app, 1 - seat, true),
            "its own alone"
        );
    }
    // The guest throws: what it reads comes back from the host, the same on both tables.
    both(&mut host, &mut guest, "the guest's throw", |_, guest| guest.key("shift r"));
    let (dice, thrown) = rolled(&host, 1);
    assert!(dice.len() == 2 && thrown.is_some() && rolled(&host, 0).0.is_empty());
    assert_eq!(rolled(&guest, 1), (dice, thrown));
    let last = host.duel().game.as_ref().expect("the host's").entries.last().expect("a throw").clone();
    assert_eq!((last.seat, last.by.expect("whose").by.as_str()), (Some(1), Provenance::GUEST));
    both(&mut host, &mut guest, "the host's throw", |host, _| host.key("shift r"));
    assert_eq!(rolled(&guest, 0), rolled(&host, 0));
    // A round again while they tie, then the winner's choice.
    while host.state().opening.as_ref().is_some_and(|o| o.winner.is_none()) {
        both(&mut host, &mut guest, "the guest's throw", |_, guest| guest.key("shift r"));
        both(&mut host, &mut guest, "the host's throw", |host, _| host.key("shift r"));
    }
    let won = host.state().opening.as_ref().and_then(|o| o.winner).expect("a winner");
    both(&mut host, &mut guest, "who goes first", |host, guest| {
        let winner = if won == 0 { host } else { guest };
        assert!(winner.duels(|d, app| d.go_first(app, won, true)));
    });
    assert_eq!((host.state().active, guest.state().active), (won, won));
    // Each seat's own die and coin go the same way, thrown, typed and put back.
    let lies = |t: &Table, coin| t.state().chance.iter().find(|c| c.seat == 1 && c.coin == coin).cloned();
    both(&mut host, &mut guest, "the guest's die", |_, guest| {
        guest.duels(|d, app| d.throw_chance(app, 1, false, None));
    });
    assert!(lies(&host, false).is_some());
    assert_eq!(lies(&guest, false), lies(&host, false));
    both(&mut host, &mut guest, "the guest's coin", |_, guest| guest.played("coin"));
    assert!(lies(&host, true).is_some());
    assert_eq!(lies(&guest, true), lies(&host, true));
    both(&mut host, &mut guest, "both put back", |_, guest| {
        guest.duels(|d, app| d.stow_chance(app, 1, None));
    });
    assert!(host.state().chance.is_empty() && guest.state().chance.is_empty());
    // Asked of the host for the other seat, it is still the guest's own that goes.
    both(&mut host, &mut guest, "a die of the host's", |_, guest| {
        guest.duels(|d, app| d.throw_chance(app, 0, false, None));
    });
    let whose: Vec<i32> = host.state().chance.iter().map(|c| c.seat).collect();
    assert_eq!(whose, [1]);
}

// ---- what is asked of the other player

#[test]
fn a_window_holds_the_table_until_it_is_answered() {
    let (mut host, mut guest, _) = seated();
    let trap = host.held(0, false, 0);
    both(&mut host, &mut guest, "the activation", |host, _| {
        let aim = Aim::default();
        assert!(host.duels(|d, app| d.verb(app, trap, DuelVerb::Activate, aim)));
    });
    assert!(host.window.says("Waiting for Player 2 to respond"), "{:?}", host.window.said());
    assert!(guest.window.says("Player 1 waits: respond, or pass"), "{:?}", guest.window.said());
    // The host's next move waits.
    let was = host.entries();
    host.click("duel:phase:end");
    assert_eq!((host.entries(), host.note().as_str()), (was, "Waiting for Player 2 to respond or pass"));
    both(&mut host, &mut guest, "the answer", |_, guest| guest.click("duel:net:pass"));
    assert!(!host.window.has("duel:net:anyway") && !guest.window.has("duel:net:pass"));
    // Or goes on anyway, once.
    let next = host.held(0, true, 0);
    both(&mut host, &mut guest, "another", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, next, DuelVerb::Activate, Aim::default())));
    });
    host.click("duel:net:anyway");
    assert_eq!(host.note(), "Your next move goes ahead");
    both(&mut host, &mut guest, "the move that went ahead", |host, _| host.click("duel:phase:end"));
    assert_eq!(guest.state().active, 1);
}

/// How often the log says that the host looked through their Deck, as the guest reads it.
fn looks(t: &Table) -> usize {
    t.duel().net.lines.iter().filter(|l| l.text.contains("looks through their Deck")).count()
}

fn opens(host: &mut Table, kind: PileKind) {
    host.duels(|d, _| d.open_pile(0, kind));
    host.window.settled();
}

fn sorted(mut cards: Vec<i32>) -> Vec<i32> {
    cards.sort_unstable();
    cards
}

/// The host's own Deck laid open is seen by the host alone: the log tells both, and shutting it, by another pile too, shuffles.
#[test]
fn a_deck_looked_through_is_said_and_shuffled() {
    let (mut host, mut guest, _) = seated();
    let was = host.pile(0, PileKind::Deck);
    both(&mut host, &mut guest, "the look", |host, _| opens(host, PileKind::Deck));
    assert_eq!((looks(&guest), host.pile(0, PileKind::Deck)), (1, was.clone()));
    both(&mut host, &mut guest, "the shuffle", |host, _| opens(host, PileKind::Gy));
    let now = host.pile(0, PileKind::Deck);
    assert_ne!(now, was);
    assert_eq!(sorted(now.clone()), sorted(was));
    // No other pile is said, and a guest's Deck is only backs.
    host.duels(|d, _| d.close_strip());
    guest.duels(|d, _| d.open_pile(1, PileKind::Deck));
    guest.duels(|d, _| d.close_strip());
    for t in [&mut host, &mut guest] {
        t.window.settled();
    }
    assert_eq!((host.pile(0, PileKind::Deck), looks(&guest)), (now, 1));
}

/// Whichever way the Deck is shut, what was seen is shuffled, and nothing that the table waits on is answered by it.
#[test]
fn a_look_answers_nothing_and_its_order_is_never_kept() {
    let endings: [fn(&mut Table); 5] = [
        |t| t.duels(|d, _| d.close_strip()),
        |t| t.click("duel:strip:shuffle"),
        |t| {
            let game = t.duel().game.clone().expect("a duel");
            t.duels(|d, _| assert!(d.open_game("Another", &game)));
            t.duels(|d, _| d.close_replay());
        },
        |t| t.duels(|d, _| d.open_pile(0, PileKind::Extra)),
        |t| t.duels(|d, _| d.strip = None),
    ];
    for (way, shuts) in endings.into_iter().enumerate() {
        for host_waits in [false, true] {
            let (mut host, mut guest, _) = seated();
            for t in [&mut host, &mut guest] {
                t.window.hands.app.update_settings(|s| s.duel.windows = duel_wire::ALWAYS.into());
            }
            let uid = if host_waits { host.held(0, false, 0) } else { guest.hand(1)[0] };
            both(&mut host, &mut guest, "the activation", |host, guest| {
                let (t, seat) = if host_waits { (host, 0) } else { (guest, 1) };
                let add = DuelAction::ChainAdd(action::ChainAdd {
                    seat,
                    uid: Some(uid),
                    note: String::new().into(),
                    targets: Vec::new(),
                });
                assert!(t.duels(|d, app| d.act(app, &[add], Some(seat))));
            });
            let asker = host.duel().waiting_for();
            assert_eq!(asker, Some(i32::from(host_waits)));
            both(&mut host, &mut guest, "the look", |host, _| opens(host, PileKind::Deck));
            let seen = host.pile(0, PileKind::Deck);
            both(&mut host, &mut guest, "the shuffle", |host, _| {
                shuts(host);
                host.window.settled();
            });
            assert_ne!(host.pile(0, PileKind::Deck), seen, "way {way}: the order seen is not kept");
            assert_eq!((host.duel().waiting_for(), guest.duel().waiting_for()), (asker, asker), "way {way}");
        }
    }
}

/// Nothing behind a look is taken back, whoever asks and whoever would allow it; what was played since is. No order that was
/// seen ever stands again.
#[test]
fn nothing_behind_a_look_is_taken_back() {
    let (mut host, mut guest, _) = seated();
    let uid = host.held(0, true, 0);
    both(&mut host, &mut guest, "a monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    let mut seen = Vec::new();
    for _ in 0..3 {
        both(&mut host, &mut guest, "the look", |host, _| opens(host, PileKind::Deck));
        seen.push(host.pile(0, PileKind::Deck));
        both(&mut host, &mut guest, "the shuffle", |host, _| {
            host.duels(|d, _| d.close_strip());
            host.window.settled();
        });
        assert!(!seen.contains(&host.pile(0, PileKind::Deck)), "an order that was seen");
    }
    let stands = host.pile(0, PileKind::Deck);
    let why = "looked through their Deck since";
    host.click("duel:bar:undo");
    assert!(host.window.mentions(why), "{:?}", host.window.said());
    guest.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the refusal", |two| two[1].window.mentions(why));
    assert!(!host.window.has("duel:net:allow") && !guest.window.has("duel:net:allow"));
    assert_eq!((host.pile(0, PileKind::Deck), host.zone(0, ZoneKind::Monster, 2)), (stands.clone(), Some(uid)));
    // What came after it goes back as it always did.
    both(&mut host, &mut guest, "life points", |host, _| host.played("lp -500"));
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the asking", |two| two[1].window.has("duel:net:allow"));
    guest.click("duel:net:allow");
    until(&mut [&mut host, &mut guest], "the move back", |two| {
        two[1].duel().shown().expect("a duel").state.seats[0].lp == 8000
    });
    assert_eq!(host.pile(0, PileKind::Deck), stands);
}

/// A take-back asked for before the look, and allowed after it, is refused to both.
#[test]
fn a_take_back_allowed_after_a_look_is_refused_to_both() {
    let (mut host, mut guest, _) = seated();
    both(&mut host, &mut guest, "life points", |host, _| host.played("lp -500"));
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the asking", |two| two[1].window.has("duel:net:allow"));
    // The guest says yes before the look has reached them.
    opens(&mut host, PileKind::Deck);
    guest.click("duel:net:allow");
    let why = "looked through their Deck since";
    until(&mut [&mut host, &mut guest], "the refusal", |two| two.iter().all(|t| t.window.mentions(why)));
    assert_eq!(host.duel().shown().expect("a duel").state.seats[0].lp, 7500);
}

/// The Deck open, its top card is not drawn as it was seen: the Deck is shut and shuffled first.
#[test]
fn a_draw_over_an_open_deck_draws_from_a_shuffled_one() {
    let (mut host, mut guest, _) = seated();
    both(&mut host, &mut guest, "the look", |host, _| opens(host, PileKind::Deck));
    let seen = host.pile(0, PileKind::Deck);
    let draw = DuelAction::Draw(action::Draw { seat: 0, n: 1 });
    both(&mut host, &mut guest, "the draw", |host, _| assert!(host.duels(|d, app| d.act(app, &[draw], Some(0)))));
    let entries = &host.duel().game.as_ref().expect("a duel").entries;
    let last: Vec<&DuelAction> = entries.iter().rev().take(2).map(|e| &e.action).collect();
    assert!(matches!(last[..], [DuelAction::Draw(_), DuelAction::Shuffle(_)]), "{last:?}");
    assert!(host.duel().strip.is_none());
    assert_eq!(host.pile(0, PileKind::Deck).len() + 1, seen.len());
}

/// A replay open over the table, the answer still goes to the table and never into the replay.
#[test]
fn a_window_is_answered_with_a_replay_open_over_the_table() {
    let (mut host, mut guest, _) = seated();
    let trap = host.held(0, false, 0);
    // The guest keeps a duel of its own from before.
    let header = common::table::header(&guest.window);
    guest.duels(|d, app| {
        let kept = d.net.role.take();
        d.start(app, &header);
        assert!(d.save_replay(app, "Before"));
        d.net.role = kept;
    });
    both(&mut host, &mut guest, "the activation", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, trap, DuelVerb::Activate, Aim::default())));
    });
    let id = format!("r{}", common::table::MOMENT);
    guest.duels(|d, _| assert!(d.open_replay(&id, None)));
    let steps = guest.duel().replay.as_ref().expect("open").record.entries.len();
    both(&mut host, &mut guest, "the answer", |_, guest| guest.click("duel:net:pass"));
    assert_eq!(guest.duel().replay.as_ref().expect("open").record.entries.len(), steps);
}

/// What was said after the move stays: the move is what goes back, on both sides' logs.
#[test]
fn a_move_is_taken_back_and_not_the_words_after_it() {
    let (mut host, mut guest, _) = seated();
    for asks in 0..2 {
        let said = format!("a slip {asks}");
        let (asker, other) = if asks == 0 { (&mut host, &mut guest) } else { (&mut guest, &mut host) };
        asker.played("lp -500");
        until(&mut [asker, other], "the slip", |two| {
            level(two) && two[1].duel().shown().expect("a duel").state.seats[asks].lp == 7500
        });
        asker.played(&format!("say {said}"));
        until(&mut [asker, other], "the words", |two| {
            two[1].window.says(&said) || two[1].everything().iter().any(|w| w.contains(&said))
        });
        asker.click("duel:bar:undo");
        until(&mut [asker, other], "the asking", |two| two[1].window.has("duel:net:allow"));
        other.click("duel:net:allow");
        until(&mut [asker, other], "the move back", |two| {
            two.iter().all(|t| t.duel().shown().expect("a duel").state.seats[asks].lp == 8000)
        });
        for t in [asker, other] {
            assert!(t.everything().iter().any(|w| w.contains(&said)), "the words stay");
        }
        let lines: Vec<String> = guest.duel().net.lines.iter().map(|l| l.text.clone()).collect();
        assert!(!lines.iter().any(|l| l.contains("500")), "{lines:?}");
        assert!(lines.iter().any(|l| l.contains(&said)), "{lines:?}");
    }
}

#[test]
fn a_window_passes_by_itself_when_that_was_asked_for() {
    let (mut host, mut guest, _) = seated();
    guest.window.hands.app.update_settings(|s| s.duel.auto_pass = 5);
    let trap = host.held(0, false, 0);
    both(&mut host, &mut guest, "the activation", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, trap, DuelVerb::Activate, Aim::default())));
    });
    guest.window.hands.dispatch(Input::Tick);
    let hands = &guest.window.hands;
    assert!(hands.shell.wakes(&hands.app, hands.clock).is_some(), "the window is to be woken for it");
    guest.pass(4_000);
    assert_eq!(guest.duel().waiting_for(), Some(1), "not before its time");
    both(&mut host, &mut guest, "the pass", |_, guest| guest.pass(1_500));
    assert_eq!(host.duel().waiting_for(), None);
}

/// A phone in a pocket passed for its player before they were back (B1501): the seconds begin once the window can be seen, and one that was
/// seen goes on while they are away.
#[test]
fn a_window_that_comes_out_of_sight_waits_to_be_seen() {
    let (mut host, mut guest, _) = seated();
    guest.window.hands.app.update_settings(|s| s.duel.auto_pass = 5);
    let trap = host.held(0, false, 0);
    guest.window.hands.app.notes.seen(false);
    both(&mut host, &mut guest, "the activation", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, trap, DuelVerb::Activate, Aim::default())));
    });
    let at_once = |t: &Table| t.duel().next_moment(&t.window.hands.app).is_some_and(|at| at <= t.duel().now());
    guest.window.hands.dispatch(Input::Tick);
    assert!(!at_once(&guest), "nothing is asked for while nobody sees it");
    guest.pass(9_000);
    assert_eq!(guest.duel().waiting_for(), Some(1), "it waits for whoever is away");
    guest.window.hands.app.notes.seen(true);
    assert!(at_once(&guest), "it begins as they are back");
    guest.pass(4_000);
    assert_eq!(guest.duel().waiting_for(), Some(1), "all of its time is theirs");
    guest.window.hands.app.notes.seen(false);
    both(&mut host, &mut guest, "the pass", |_, guest| guest.pass(1_500));
    assert_eq!(host.duel().waiting_for(), None);
}

/// Both on "Every move waits", both passing by themselves: they went on alone and filled the log (B1258).
#[test]
fn windows_that_pass_by_themselves_end_with_one_pass() {
    let (mut host, mut guest, _) = seated();
    let heard = |host: &mut Table, guest: &mut Table| {
        for _ in 0..60 {
            for t in [&mut *host, &mut *guest] {
                t.window.hands.dispatch(Input::Tick);
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    for t in [&mut host, &mut guest] {
        t.window.hands.app.update_settings(|s| (s.duel.auto_pass, s.duel.windows) = (5, "always".to_string()));
    }
    heard(&mut host, &mut guest);
    both(&mut host, &mut guest, "a move", |host, _| host.played("lp -100"));
    assert_eq!(host.duel().waiting_for(), Some(1));
    let made = |host: &Table| host.duel().game.as_ref().expect("a duel").cursor;
    let was = made(&host);
    for _ in 0..4 {
        host.pass(6_000);
        guest.pass(6_000);
        heard(&mut host, &mut guest);
    }
    assert_eq!((made(&host) - was, host.duel().waiting_for()), (1, None));
}

#[test]
fn a_move_is_taken_back_only_when_the_other_player_gives_it_back() {
    let (mut host, mut guest, _) = seated();
    let uid = host.held(0, true, 0);
    both(&mut host, &mut guest, "a monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    let asks = |two: &[&mut Table]| two[1].window.has("duel:net:allow");
    host.click("duel:bar:undo");
    assert_eq!(host.note(), "Asked Player 2 to let you take it back");
    until(&mut [&mut host, &mut guest], "the asking", asks);
    assert!(guest.window.says("Player 1 asks to take back their last move"));
    guest.click("duel:net:refuse");
    until(&mut [&mut host, &mut guest], "the refusal", |two| two[0].note().contains("would rather you did not"));
    assert_eq!(host.zone(0, ZoneKind::Monster, 2), Some(uid));
    // Asked again, and given.
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the asking", asks);
    guest.click("duel:net:allow");
    until(&mut [&mut host, &mut guest], "the move back", |two| two[1].zone(0, ZoneKind::Monster, 2).is_none());
    assert_eq!(host.zone(0, ZoneKind::Monster, 2), None);
    // A yes nobody asked for gives back nothing.
    both(&mut host, &mut guest, "a monster again", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    // And the guest asks the same of the host.
    let mine = guests_monster(&guest);
    let put = Move { uid: mine, to: zone(1, ZoneKind::Monster, 1), pos: None, how: None, over: false };
    both(&mut host, &mut guest, "the guest's", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(1))));
    });
    guest.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the asking", |two| two[0].window.has("duel:net:refuse"));
    host.click("duel:net:refuse");
    until(&mut [&mut host, &mut guest], "the refusal", |two| two[1].note().contains("would rather you did not"));
    guest.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the asking", |two| two[0].window.has("duel:net:allow"));
    host.click("duel:net:allow");
    until(&mut [&mut host, &mut guest], "the move back", |two| two[1].zone(1, ZoneKind::Monster, 1).is_none());
    // Ctrl Y puts nothing back at a table of two.
    let was = host.log();
    host.duels(|d, app| d.redo(app));
    assert_eq!(host.log(), was);
}

#[test]
fn the_player_whose_turn_it_is_not_asks_to_move_on() {
    let (mut host, mut guest, _) = seated();
    both(&mut host, &mut guest, "the asking", |_, guest| guest.click("duel:phase:3"));
    assert!(host.window.says("Player 2 asks to go to the Battle Phase"), "{:?}", host.window.said());
    assert!(guest.window.says("Waiting for Player 1 to answer: go to the Battle Phase"), "{:?}", guest.window.said());
    assert!(!guest.window.has("duel:proposal:yes") && host.state().phase != DuelPhase::Battle);
    host.duels(|d, app| d.answer_proposal(app, true));
    until(&mut [&mut host, &mut guest], "the phase", |two| two[1].state().phase == DuelPhase::Battle);
}

/// An attack armed and never made stood over the other player's whole turn: at this table only, for a local one let go of it.
#[test]
fn an_armed_attack_ends_with_its_phase() {
    let (mut host, mut guest, _) = seated();
    let mine = host.held(0, true, 0);
    both(&mut host, &mut guest, "a monster", |host, _| host.put(mine, zone(0, ZoneKind::Monster, 2)));
    let theirs = guests_monster(&guest);
    both(&mut host, &mut guest, "another", |_, guest| guest.put(theirs, zone(1, ZoneKind::Monster, 2)));
    both(&mut host, &mut guest, "the phase", |host, _| host.click("duel:phase:3"));
    host.duels(|d, app| d.verb(app, mine, DuelVerb::Default, Aim::default()));
    assert!(host.duel().attacking.is_some());
    both(&mut host, &mut guest, "the end", |host, _| host.click("duel:phase:end"));
    assert!(host.duel().attacking.is_none());
    both(&mut host, &mut guest, "its phase", |_, guest| guest.click("duel:phase:3"));
    guest.duels(|d, app| d.verb(app, theirs, DuelVerb::Default, Aim::default()));
    assert!(guest.duel().attacking.is_some());
    both(&mut host, &mut guest, "its end", |_, guest| guest.click("duel:phase:end"));
    assert!(guest.duel().attacking.is_none());
}

/// A drag acts as the seat that drags: the guest's own, whoever's card it is.
#[test]
fn a_guests_drag_acts_as_the_guest() {
    let (mut host, mut guest, _) = seated();
    let uid = host.held(0, true, 0);
    both(&mut host, &mut guest, "the host's monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    assert_eq!((host.duel().drag_actor(), guest.duel().drag_actor()), (None, Some(1)));
    let theirs = guest.zone(0, ZoneKind::Monster, 2).expect("it stands on the guest's table");
    let mine = guests_monster(&guest);
    let put = Move { uid: mine, to: zone(1, ZoneKind::Monster, 2), pos: None, how: None, over: false };
    both(&mut host, &mut guest, "the guest's monster", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(1))));
    });
    // Theirs carried onto one of the guest's zones: the guest takes control of it.
    let (from, to) = (guest.card(theirs), guest.at_zone(1, ZoneKind::Monster, 3));
    both(&mut host, &mut guest, "the card carried over", |_, guest| guest.carry(from, to));
    let last = |host: &Table| host.duel().game.as_ref().expect("the host's").entries.last().expect("a move").clone();
    assert_eq!(last(&host).seat, Some(1));
    let taken = host.state().card(uid).expect("the monster").controller;
    assert_eq!((taken, host.zone(1, ZoneKind::Monster, 3)), (1, Some(uid)), "{}", guest.note());
    // A card the host has Set, carried onto the chain by the guest: what it asks is an activation, never the card turned up.
    let set = host.held(0, false, 0);
    both(&mut host, &mut guest, "the host's Set card", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, set, DuelVerb::Set, Aim::default())));
    });
    let refused = |two: &[&mut Table]| two[1].note() == "You can activate only your own cards";
    let lies = (0..5).find_map(|i| guest.zone(0, ZoneKind::Spell, i)).expect("it lies on the guest's table");
    let (from, chain) = (guest.card(lies), guest.spot(DuelSpot::Chain));
    guest.carry(from, chain);
    until(&mut [&mut host, &mut guest], "the answer", refused);
    assert!(host.state().chain.is_empty() && !host.state().card(set).expect("it").face_up());
}

// ---- one side lost

#[test]
fn a_guest_whose_app_closed_comes_back_to_its_seat_by_its_token() {
    let (mut host, mut guest, code) = seated();
    let uid = host.held(0, true, 0);
    both(&mut host, &mut guest, "a monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    let hand: Vec<String> = guest.hand(1).into_iter().map(|u| guest.name(u)).collect();
    let seats = guest.window.dir.path().join("data").join("duel").join("net");
    assert_eq!(std::fs::read_dir(&seats).expect("its seat, kept").count(), 1);
    let mut left = starts_again(guest);
    until(&mut [&mut host], "the loss", |two| two[0].duel().net.status.as_deref().is_some_and(|s| s.contains("left")));
    assert_eq!(host.duel().net.status.as_deref(), Some("Player 2 left. They can join again with the same code."));
    // The host plays on meanwhile.
    host.played("lp -500");
    // Somebody else with the code, and no token, is not let into the seat.
    let mut other = app();
    other.window.hands.app.builder.name = "Lantern Parade".into();
    joins(&mut other, &code);
    until(&mut [&mut host, &mut other], "the answer", |two| two[1].note().contains("in play"));
    assert_eq!((other.note().as_str(), other.duel().net.role), ("A duel is in play at this table.", None));
    // The guest's own folder has the token.
    joins(&mut left, &code);
    until(&mut [&mut host, &mut left], "the seat", |two| two[1].duel().shown().is_some());
    assert_eq!(left.hand(1).into_iter().map(|u| left.name(u)).collect::<Vec<_>>(), hand);
    assert_eq!(left.state().seat(0).expect("a seat").lp, 7_500, "what was done meanwhile is there");
    assert!(left.window.mentions("loses 500 LP"), "and the whole log: {:?}", left.window.said());
}

/// B617, at a table of two: whoever leaves and comes back is not read the duel from its start, and what lies face-down is named
/// aloud to nobody, since the other player may hear it.
#[test]
fn what_is_said_aloud_is_new_and_names_no_card_the_other_player_may_not_know() {
    let (mut host, mut guest, code) = seated();
    let listens = |t: &mut Table| {
        t.window.hands.app.update_settings(|s| s.duel.speak = true);
        Ear::given(t)
    };
    let (hosts, guests) = (listens(&mut host), listens(&mut guest));
    for lp in [100, 200, 300, 400, 500] {
        both(&mut host, &mut guest, "a loss", |host, _| host.played(&format!("lp -{lp}")));
    }
    guest.pass(2_000);
    assert!(!guests.aloud().is_empty());
    guest.duels(|d, _| d.leave_table());
    until(&mut [&mut host], "the loss", |two| two[0].duel().net.status.as_deref().is_some_and(|s| s.contains("left")));
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the seat", |two| two[1].duel().shown().is_some() && level(two));
    guest.pass(3_000);
    assert_eq!(guests.aloud(), Vec::<String>::new(), "all of it is old");

    // The guest Sets a monster, and the host points at it; then the other way round.
    let uid = guests_monster(&guest);
    let name = guest.name(uid);
    both(&mut host, &mut guest, "a card laid", |_, guest| {
        let laid = Move {
            uid,
            to: zone(1, ZoneKind::Monster, 0),
            pos: Some(CardPosition::FaceDownDef),
            how: Some("set".into()),
            over: false,
        };
        guest.duels(|d, app| d.act(app, &[DuelAction::Move(laid)], Some(1)));
    });
    both(&mut host, &mut guest, "the host's arrow", |host, _| host.played("t om1"));
    guest.pass(2_000);
    let said = guests.aloud().join(" ");
    assert!(said.contains("target") && said.contains("a card") && !said.contains(&name), "{said:?}, of {name}");
    // Moved away by the host, it lies hidden no more where it was, and is not named either.
    both(&mut host, &mut guest, "the host's own hand on it", |host, _| {
        let moves = Move {
            uid,
            to: Place::Pile(action::Pile { seat: 1, kind: PileKind::Deck, at: Some(0) }),
            pos: None,
            how: None,
            over: false,
        };
        host.duels(|d, app| d.act(app, &[DuelAction::Move(moves)], Some(0)));
    });
    guest.pass(2_000);
    let said = guests.aloud().join(" ");
    assert!(said.contains("Deck") && !said.contains(&name), "{said:?}, of {name}");
    host.pass(2_000);
    let said = hosts.aloud().join(" ");
    assert!(said.contains("sets") && !said.contains(&name), "{said:?}");
}

#[test]
fn the_code_of_a_game_that_has_ended_says_that_it_has() {
    let (mut host, mut guest, code) = seated();
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the seat again", |two| two[1].duel().shown().is_some());
    assert!(!guest.note().contains("over"), "a game that goes on is only come back to");
    host.played("concede");
    until(&mut [&mut host, &mut guest], "the end", |two| two[1].state().conceded.is_some());
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "what comes next", |two| two[1].window.mentions("game 2 of 3"));
    assert!(!guest.note().contains("over"), "and the next one is offered: {}", guest.note());
}

/// B173: the host went on asking as the guest was set when it joined.
#[test]
fn a_guests_choice_of_when_it_is_asked_reaches_the_host() {
    let (mut host, mut guest, _) = seated();
    both(&mut host, &mut guest, "a draw", |host, _| host.played("draw"));
    assert_eq!(host.duel().waiting_for(), None);
    guest.window.hands.app.update_settings(|s| s.duel.windows = "always".into());
    guest.window.hands.dispatch(Input::Tick);
    // Told on the same link as the guest's next words, and before them.
    both(&mut host, &mut guest, "the words", |_, guest| guest.played("say ask me"));
    both(&mut host, &mut guest, "another draw", |host, _| host.played("draw"));
    assert_eq!(host.duel().waiting_for(), Some(1));
}

/// B173: the seat given at one host's table was handed to the next host.
#[test]
fn a_seat_at_one_table_is_offered_at_no_other() {
    let (_host, mut guest, _) = seated();
    let (tells, told) = std::sync::mpsc::channel();
    let guests = Box::new(move |came: Result<(table::Socket, String), String>| {
        let (socket, _) = came.expect("the guest");
        let tells = tells.clone();
        let hears = Box::new(move |came: Result<String, String>| drop(tells.send(came)));
        // Whoever holds the way to answer holds the link.
        std::mem::forget(table::talk(socket, hears));
    });
    let next = table::open_at(Ipv4Addr::LOCALHOST, guests, None).expect("a door");
    let code = pair_code::encode(&pair_code::Table { host: next.0.clone(), port: i32::from(next.1), secret: 70 });
    joins(&mut guest, &code.expect("a code"));
    let begun = Instant::now();
    let heard = loop {
        guest.window.hands.dispatch(Input::Tick);
        if let Ok(came) = told.try_recv() {
            break came.expect("a hello");
        }
        assert!(begun.elapsed() < Duration::from_mins(1), "no hello came");
        std::thread::sleep(Duration::from_millis(2));
    };
    let Some(Wire::Hello(hello)) = duel_wire::decode(&heard) else { panic!("{heard}") };
    assert_eq!((hello.secret, hello.token), (70, None));
}

/// The app gone with not a word, and another over the same folder.
fn starts_again(mut t: Table) -> Table {
    let folder = t.window.hands.app.folder.clone();
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = folder;
    t.window.hands = hands;
    wired(&mut t);
    t.window.go(PageId::Duel);
    t
}

#[test]
fn either_side_may_leave_and_the_other_is_told() {
    let (mut host, mut guest, code) = seated();
    let port = pair_code::decode(&code).expect("a code").port;
    guest.click("duel:bar:table");
    guest.choose("Leave the table");
    assert!(guest.duel().shown().is_none() && guest.bottom() == 0, "nothing of theirs stays");
    until(&mut [&mut host], "the leaving", |two| {
        two[0].duel().net.status.as_deref() == Some("Player 2 left the table.")
    });
    host.duels(|d, _| d.leave_table());
    assert!(host.duel().shown().is_some(), "the duel stays the host's");
    assert!(host.window.says("Ask to take back") && host.duel().left());
    let begun = Instant::now();
    while table::dial("127.0.0.1", u16::try_from(port).expect("a port")).is_ok() {
        assert!(begun.elapsed() < Duration::from_secs(20), "it listens still");
    }
    // The host's end, heard by a guest; who may join the next table with the same app.
    let (mut host, mut guest, _) = seated();
    host.duels(|d, _| d.leave_table());
    until(&mut [&mut guest], "the end", |two| two[0].duel().net.status.as_deref() == Some("Player 1 left the table."));
    assert_eq!(guest.note(), "Player 1 left the table.");
    assert!(guest.window.says("Player 1 left") && guest.duel().shown().is_some(), "its own side of it stays");
    assert!(!guest.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat: 1, n: 1 })], Some(1))));
    assert_eq!(guest.note(), "Not connected to the table");
    let mut next = app();
    let code = hosted(&mut next);
    joins(&mut guest, &code);
    assert!(!guest.duel().left() && !guest.window.says("Player 1 left"), "{:?}", guest.window.said());
    until(&mut [&mut next, &mut guest], "the next duel", |two| two[1].duel().net.lines.len() > 1);
    assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat: 1, n: 1 })], Some(1))));
}

/// Nobody's window passes by itself unless they asked for it.
#[test]
fn a_window_waits_for_ever_when_nothing_else_was_asked_for() {
    let (mut host, mut guest, _) = seated();
    let trap = host.held(0, false, 0);
    both(&mut host, &mut guest, "the activation", |host, _| {
        assert!(host.duels(|d, app| d.verb(app, trap, DuelVerb::Activate, Aim::default())));
    });
    guest.pass(600_000);
    // And the one who waits does not answer for the other, whatever they asked for themselves.
    host.window.hands.app.update_settings(|s| s.duel.auto_pass = 5);
    host.pass(600_000);
    assert_eq!((guest.duel().waiting_for(), host.duel().waiting_for()), (Some(1), Some(1)));
}

/// A duel of two devices whose table is left, or that is read back from its file, stays as its seat saw it, with no more moves.
#[test]
fn a_table_that_was_left_stays_as_it_is() {
    let (mut host, _guest, _) = seated();
    host.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
    host.duels(|d, _| d.leave_table());
    let stays = |host: &mut Table| {
        let (was, theirs) = (host.log(), host.hand(1));
        assert_eq!(host.duel().viewers(&host.window.hands.app), [0]);
        assert!(theirs.iter().all(|uid| !host.duel().sees(&host.window.hands.app, *uid)));
        host.key("tab");
        assert_eq!(host.bottom(), 0);
        for seat in 0..2 {
            let draw = DuelAction::Draw(action::Draw { seat, n: 1 });
            assert!(!host.duels(|d, app| d.act(app, &[draw], Some(seat))));
            assert_eq!(host.note(), net_replay::LEFT);
        }
        host.duels(|d, app| d.undo(app));
        assert_eq!(host.log(), was);
        assert_eq!(host.duel().keep_refusal(), Some(net_replay::REFUSED));
        assert!(host.duel().solve_refusal(&host.window.hands.app).is_some());
        host.click("duel:bar:table");
        let rows = host.window.menu();
        for gone in ["Leave the table", "Concede the duel", "Sit at the other seat", "Both hands face-up"] {
            assert!(!rows.iter().any(|r| r == gone), "{gone}: {rows:?}");
        }
        host.key("escape");
    };
    stays(&mut host);
    let mut host = starts_again(host);
    assert!(host.duel().left(), "the app opened again");
    stays(&mut host);
    // A table opened over it waits for someone, and can be left too.
    hosted(&mut host);
    host.key("escape");
    host.click("duel:bar:table");
    host.choose("Leave the table");
    assert!(host.duel().left() && !host.duel().can_leave());
    // Another duel is this screen's own.
    let header = common::table::header(&host.window);
    host.duels(|d, app| d.start(app, &header));
    assert!(!host.duel().networked());
    assert_eq!(host.duel().viewers(&host.window.hands.app), [0, 1]);
    host.played("lp o -100");
}

#[test]
fn another_duel_put_on_the_table_leaves_the_one_of_two() {
    let (mut host, mut guest, _) = seated();
    let header = common::table::header(&host.window);
    host.duels(|d, app| d.start(app, &header));
    assert!(!host.duel().networked());
    until(&mut [&mut guest], "the end", |two| two[0].duel().net.gone);
    assert_eq!(guest.note(), "Player 1 left the table.");
}

/// B1884: played and not ended, it is given up by the person's own press and by nothing else, and is among the replays then.
#[test]
fn a_duel_of_two_still_going_is_not_dealt_over_without_a_word() {
    let kept = |t: &mut Table| {
        t.duels(|d, _| d.load_replays());
        t.duel().library.replays.len()
    };
    let (mut host, mut guest, code) = seated();
    let header = common::table::header(&host.window);
    let mine = guests_monster(&guest);
    let put = Move { uid: mine, to: zone(1, ZoneKind::Monster, 1), pos: None, how: None, over: false };
    both(&mut host, &mut guest, "the guest's move", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(1))));
    });
    let going = host.duel().game.as_ref().expect("a duel").header.id.clone();
    host.duels(|d, app| d.start(app, &header));
    assert!(host.duel().networked() && host.duel().game.as_ref().is_some_and(|g| g.header.id == going));
    assert!(host.note().starts_with("Your duel with Player 2 has not ended. "), "{}", host.note());
    assert!(!guest.duel().net.gone);
    assert_eq!(kept(&mut host), 0);
    host.click("shell:note");
    assert!(!host.duel().networked() && host.duel().game.as_ref().is_some_and(|g| g.header.id == header.id));
    assert_eq!(kept(&mut host), 1);
    until(&mut [&mut guest], "the end", |two| two[0].duel().net.gone);
    assert_eq!(guest.note(), "Player 1 left the table.");
    // Left by its host first, it is kept as another takes its place, and nothing is asked.
    let (mut host, guest, _) = seated();
    host.played("lp o -100");
    host.duels(|d, _| d.leave_table());
    host.duels(|d, app| d.start(app, &header));
    assert!(host.duel().game.as_ref().is_some_and(|g| g.header.id == header.id));
    assert_eq!(kept(&mut host), 1);
    drop((guest, code));
}

#[test]
fn the_other_player_is_heard_whatever_page_is_on_show() {
    let (mut host, mut guest, _) = seated();
    host.window.go(PageId::Decks);
    let mine = guests_monster(&guest);
    let put = Move { uid: mine, to: zone(1, ZoneKind::Monster, 1), pos: None, how: None, over: false };
    both(&mut host, &mut guest, "the guest's move", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Move(put)], Some(1))));
    });
    assert!(host.zone(1, ZoneKind::Monster, 1).is_some());
}

// ---- what a table of two does not do

#[test]
fn a_duel_of_two_is_neither_kept_nor_solved_nor_swapped_while_it_goes_on() {
    let (mut host, mut guest, _) = seated();
    for t in [&mut host, &mut guest] {
        assert!(t.duel().keep_refusal().is_some());
        let bottom = t.bottom();
        t.key("tab");
        assert_eq!(t.bottom(), bottom, "nobody sits at the other's side");
        let app = &t.window.hands.app;
        assert!(t.duel().solve_refusal(app).is_some_and(|why| why.contains("theirs and yours")));
        t.click("duel:bar:table");
        let rows = t.window.menu();
        for gone in ["Sit at the other seat", "Only this seat's eyes", "Solve this turn\u{2026}", "Draw for each turn"]
        {
            assert!(!rows.iter().any(|r| r == gone), "{gone}: {rows:?}");
        }
        t.key("escape");
    }
    host.click("duel:bar:replays");
    assert!(host.window.why_not("duel:library:keep").is_some_and(|why| why.contains("two people's")));
    assert!(!host.duels(|d, app| d.save_replay(app, "")), "nor by any other way");
    host.key("escape");
    host.played("concede");
    assert!(!host.duels(|d, app| d.save_replay(app, "")), "nor between the games of a match");
    host.duels(|d, _| d.leave_table());
    assert!(host.duels(|d, app| d.save_replay(app, "")), "once the table is left it is the host's to keep");
}

/// What New duel sets of a table over the network, kept, and in force at the table.
#[test]
fn how_long_the_table_waits_is_chosen_where_it_is_opened() {
    let mut host = app();
    host.click("duel:bar:new");
    host.click("duel:setup:who:3");
    host.click("duel:setup:where:1");
    for words in ["Response windows", "Pass by myself after", "Your deck", "Your name", "Close"] {
        assert!(host.window.says(words), "{words}: {:?}", host.window.said());
    }
    assert!(!host.window.says("Across the table") && !host.window.says("Shuffle and draw"));
    for (i, kept) in ["off", "activations", "summons", "always"].into_iter().enumerate() {
        host.click(&format!("duel:setup:windows:{i}"));
        assert_eq!(host.window.hands.app.settings().duel.windows, kept);
    }
    for (i, seconds) in [0, 5, 10, 20].into_iter().enumerate() {
        host.click(&format!("duel:setup:pass:{i}"));
        assert_eq!(host.window.hands.app.settings().duel.auto_pass, seconds);
    }
    // Every move waits, for a host who asked for that.
    host.click("duel:setup:windows:3");
    host.click("duel:setup:pass:0");
    host.click("duel:setup:open");
    let code = host.duel().net.code.clone().expect("a code");
    let mut guest = app();
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    let draw = action::Draw { seat: 1, n: 1 };
    both(&mut host, &mut guest, "a draw", |_, guest| {
        assert!(guest.duels(|d, app| d.act(app, &[DuelAction::Draw(draw)], Some(1))));
    });
    assert!(host.window.says("Player 2 waits: respond, or pass"), "{:?}", host.window.said());
    assert!(guest.window.has("duel:net:anyway"));
    host.click("duel:net:respond");
    assert_eq!(host.duel().waiting_for(), None);
}

#[test]
fn with_no_way_to_a_network_that_is_said() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:1");
    t.click("duel:setup:open");
    assert_eq!(t.note(), "There is no network here to open a table on");
    assert!(t.duel().net.role.is_none());
    let (open, dial, talk) = (|_, _| Ok(None), table::dial, table::talk);
    table_over(&mut t.window.hands.app, Network { open, dial, talk });
    t.click("duel:setup:open");
    assert_eq!(t.note(), "No local network to open a table on. Join the same Wi-Fi as the other player.");
    assert!(t.duel().net.role.is_none());
    // A code whose table is gone, on the other side of New duel.
    let mut gone = app();
    let code = hosted(&mut gone);
    gone.duels(|d, _| d.leave_table());
    std::thread::sleep(Duration::from_millis(100));
    let mut guest = app();
    joins(&mut guest, &code);
    until(&mut [&mut guest], "the answer", |two| two[0].duel().net.role.is_none());
    assert!(guest.note().starts_with("Could not reach the table at 127.0.0.1."), "{}", guest.note());
}

/// On a phone the table has a row of its own, whose way out is Table's: Kotlin's row has no room left for it.
#[test]
fn a_phone_asks_for_its_answer_in_a_row_of_its_own() {
    let mut t = Table::phone();
    t.duels(|d, app| common::duel::guested(app, d));
    let row = t.window.hands.page.press_at("duel:net:respond").expect("there");
    assert!(row[3] <= t.felt()[1] + 1.0, "over the table, never on it");
    t.click("duel:bar:table");
    assert!(t.window.menu().iter().any(|r| r == "Leave the table"));
    t.choose("Leave the table");
    assert!(!t.window.has("duel:net:respond"));
}

// ---- strangers

/// Somebody at the socket with no app: what it says, and what it hears.
struct Stranger {
    says: table::Says,
    heard: Receiver<Result<String, String>>,
}

impl Stranger {
    fn at(code: &str) -> Self {
        let at = pair_code::decode(code).expect("a code");
        let socket = table::dial(&at.host, u16::try_from(at.port).expect("a port")).expect("found");
        let (to, heard) = channel();
        let told = move |message| {
            let _ = to.send(message);
        };
        Stranger { says: table::talk(socket, Box::new(told)).expect("a link"), heard }
    }

    fn says(&self, wire: &Wire) {
        (self.says)(Some(duel_wire::encode(wire).expect("a message")));
    }

    /// What it hears until what it waits for, the host's window going on.
    fn hears(&self, host: &mut Table, last: impl Fn(&Wire) -> bool) -> Wire {
        let begun = Instant::now();
        loop {
            host.window.hands.dispatch(Input::Tick);
            match self.heard.recv_timeout(Duration::from_millis(5)) {
                Ok(text) => {
                    let wire = duel_wire::decode(&text.expect("a line")).expect("a message");
                    if last(&wire) {
                        return wire;
                    }
                }
                Err(_) => assert!(begun.elapsed() < Duration::from_secs(30), "it never came"),
            }
        }
    }

    /// Everything it hears until the end, the host's window going on.
    fn hears_out(&self, host: &mut Table) -> Vec<Wire> {
        let begun = Instant::now();
        let mut out = Vec::new();
        loop {
            host.window.hands.dispatch(Input::Tick);
            match self.heard.recv_timeout(Duration::from_millis(5)) {
                Ok(Ok(text)) => out.push(duel_wire::decode(&text).expect("a message")),
                Ok(Err(_)) => return out,
                Err(_) => assert!(begun.elapsed() < Duration::from_secs(30), "it was never let go of: {out:?}"),
            }
        }
    }
}

fn hello(secret: i32) -> Hello {
    let main = vec![900_000_001; 40];
    Hello {
        proto: duel_wire::PROTO,
        name: "Robin".into(),
        main,
        extra: Vec::new(),
        deck_name: String::new(),
        secret,
        token: None,
        windows: duel_wire::ACTIVATIONS.into(),
        side: None,
    }
}

fn reason(heard: &[Wire]) -> &str {
    match heard {
        [Wire::Rejected(why)] => &why.reason,
        other => panic!("one refusal and no more: {other:?}"),
    }
}

/// Nobody is shown a table, nor moves a card of it, before the code.
#[test]
fn a_stranger_without_the_code_sees_nothing_and_moves_nothing() {
    let mut host = app();
    let header = common::table::header(&host.window);
    host.duels(|d, app| d.start(app, &header));
    let code = hosted(&mut host);
    host.key("escape");
    let was = host.log();
    let draws = Wire::Intent(Intent::new(1, vec![DuelAction::Draw(action::Draw { seat: 1, n: 3 })], true));
    for wire in [draws, Wire::TakeBack(TakeBack::new(false, true)), Wire::TakeBack(TakeBack::new(true, false))] {
        let stranger = Stranger::at(&code);
        stranger.says(&wire);
        assert_eq!(reason(&stranger.hears_out(&mut host)), "The code is not this table's.");
        assert_eq!(host.log(), was);
        assert!(host.duel().net.asked.is_none());
    }
    // One who says nothing is told nothing, whatever the host does.
    let silent = Stranger::at(&code);
    until(&mut [&mut host], "a knock", |_| true);
    for _ in 0..20 {
        host.window.hands.dispatch(Input::Tick);
        std::thread::sleep(Duration::from_millis(2));
    }
    host.played("lp -100");
    assert!(silent.heard.recv_timeout(Duration::from_millis(200)).is_err());
    // It does not hold the seat for long, and one who gave the code is not let go of for being quiet.
    let begun = Instant::now();
    assert_eq!(reason(&silent.hears_out(&mut host)), "The table heard nothing. Join again with its code.");
    assert!(begun.elapsed() > Duration::from_secs(5));
    let mut guest = app();
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "a guest sat down", |two| two[1].duel().net.remote.is_some());
    for _ in 0..1_100 {
        host.window.hands.dispatch(Input::Tick);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(host.duel().net.peer.is_some());
    host.played("lp -100");
    until(&mut [&mut host, &mut guest], "the host's move", level);
}

#[test]
fn a_wrong_code_is_turned_away_and_guessing_waits() {
    let mut host = app();
    let code = hosted(&mut host);
    let secret = pair_code::decode(&code).expect("a code").secret;
    let wrong = if secret == 1 { 2 } else { secret - 1 };
    let mut said = Vec::new();
    for _ in 0..6 {
        let stranger = Stranger::at(&code);
        stranger.says(&Wire::Hello(hello(wrong)));
        said.push(reason(&stranger.hears_out(&mut host)).to_string());
    }
    assert_eq!(said[0], "The code is not this table's.");
    assert!(said[5].starts_with("Too many wrong codes from this device."), "{said:?}");
    // While it waits the right one is not read either, and another table forgives nothing.
    host.duels(|d, _| d.leave_table());
    host.key("escape");
    let code = hosted(&mut host);
    let stranger = Stranger::at(&code);
    stranger.says(&Wire::Hello(hello(pair_code::decode(&code).expect("a code").secret)));
    assert!(reason(&stranger.hears_out(&mut host)).starts_with("Too many"));
    assert!(host.duel().shown().is_none());
}

#[test]
fn another_version_and_an_empty_deck_are_told_why() {
    let mut host = app();
    let code = hosted(&mut host);
    let secret = pair_code::decode(&code).expect("a code").secret;
    let old = Hello { proto: 99, ..hello(secret) };
    let empty = Hello { main: Vec::new(), ..hello(secret) };
    for (hello, why) in [(old, "another version"), (empty, "Bring a deck")] {
        let stranger = Stranger::at(&code);
        stranger.says(&Wire::Hello(hello));
        assert!(reason(&stranger.hears_out(&mut host)).contains(why));
    }
}

/// A guest that sat down and asks for what it may not: refused in words, the table as it was, and the link still there.
#[test]
fn a_guest_moves_only_what_is_its_own() {
    let mut host = app();
    let code = hosted(&mut host);
    let guest = Stranger::at(&code);
    guest.says(&Wire::Hello(hello(pair_code::decode(&code).expect("a code").secret)));
    until(&mut [&mut host], "the guest", |two| two[0].duel().shown().is_some());
    let hosts = host.hand(0)[0];
    let was = host.log();
    let to_gy = Move { uid: hosts, to: onto(0, PileKind::Gy), pos: None, how: None, over: false };
    let nowhere = Place::zone(9, ZoneKind::Monster, -4);
    let nothing = Move { uid: i32::MIN, to: nowhere, pos: None, how: None, over: false };
    // Two moves in one, of which the second would be refused after the first: a card of the host's with one of its own on it.
    let at = Place::zone(0, ZoneKind::Monster, 1);
    let duel = host.duel().shown().expect("a duel").clone();
    let epoch = duel.state.epoch.0.iter().find(|(of, _)| *of == hosts).map_or(0, |(_, epoch)| *epoch);
    let veiled = DuelView::veil(duel.header.seed, hosts, epoch);
    let (down, up) = (Some(CardPosition::FaceDownDef), Some(CardPosition::FaceUpAtk));
    let first = Move { uid: veiled, to: at, pos: down, how: None, over: false };
    let then = Move { uid: host.hand(1)[0], to: at, pos: up, how: None, over: true };
    let asked = [
        vec![DuelAction::Move(to_gy)],
        vec![DuelAction::Move(nothing)],
        vec![DuelAction::Lp(action::Lp { seat: 0, delta: 0, set: Some(0) })],
        vec![DuelAction::EndTurn],
        vec![DuelAction::Draw(action::Draw { seat: 1, n: 1_000_000 })],
        vec![DuelAction::Move(first), DuelAction::Move(then)],
    ];
    let count = asked.len();
    for (seq, moves) in (1..).zip(asked) {
        guest.says(&Wire::Intent(Intent::new(seq, moves, true)));
    }
    // Lines that are no message are no message.
    for text in ["{}", "[1, 2", "{\"t\": \"nothing\"}", "\u{0}"] {
        (guest.says)(Some(text.to_string()));
    }
    let answer = |host: &mut Table| {
        let begun = Instant::now();
        loop {
            assert!(begun.elapsed() < Duration::from_mins(1), "no answer");
            host.window.hands.dispatch(Input::Tick);
            if let Ok(Ok(text)) = guest.heard.recv_timeout(Duration::from_millis(5)) {
                return duel_wire::decode(&text).expect("a message");
            }
        }
    };
    let mut refused = Vec::new();
    while refused.len() < count {
        if let Wire::Refused(no) = answer(&mut host) {
            refused.push(no.seq);
        }
    }
    assert_eq!(refused, [1, 2, 3, 4, 5, 6]);
    assert_eq!(host.log(), was, "nothing of it was done");
    // What it asks for the host's seat is done at its own.
    let concedes = DuelAction::Concede(action::Concede { seat: 0 });
    guest.says(&Wire::Intent(Intent::new(9, vec![concedes], false)));
    until(&mut [&mut host], "the end", |two| two[0].state().conceded.is_some());
    assert_eq!(host.state().conceded, Some(1), "it gives up its own duel, never the host's");
    assert!(host.duel().net.status.as_deref().is_some_and(|s| s.starts_with("Playing")), "and the table goes on");
}

#[test]
fn a_table_of_two_devices_waits_while_a_room_is_looked_at() {
    let mut t = app();
    let secrets = Secrets::new(t.window.hands.app.folder.clone().expect("a folder"), None);
    secrets.put(PASSCODE, "a hash").expect("kept");
    center::opened_by(&mut t.window.hands.app, Box::new(Door::default()), secrets);
    t.window.hands.app.with(|center: &mut Center, app| center.open(app));
    let code = hosted(&mut t);
    let asks = |t: &mut Table, wire| t.window.hands.app.with(|client: &mut Client, _| client.ask(wire));
    asks(&mut t, LoungeWire::Create(Create { name: "Locals".into() }));
    t.window.hands.dispatch(Input::Tick);
    assert!(t.duel().in_room() && t.duel().net.code.is_none(), "the page's table is the room's");
    asks(&mut t, LoungeWire::Enter(Enter { room: None }));
    t.window.hands.dispatch(Input::Tick);
    assert!(!t.duel().in_room());
    assert_eq!(t.duel().net.code.as_ref(), Some(&code), "it still waits");
}

// ---- a world's script beside it

/// A script forks no networked table, though no move has been made at it yet: it is the two players'.
#[test]
fn a_world_s_script_forks_no_networked_table() {
    let (mut host, _guest, _) = seated();
    let forks = |t: &mut Table| {
        let app = &mut t.window.hands.app;
        app.with(|w: &mut Worlds, app| {
            w.create(app, "Forks", None, YOU);
            w.run(app, None, Some("ygo.duel.fork(); 'forked'"), Some("js"), 20, YOU).expect("begun");
        });
        let begun = Instant::now();
        while app.with(|w: &mut Worlds, app| {
            w.hear(app);
            w.running().is_some()
        }) {
            assert!(begun.elapsed() < Duration::from_secs(30), "it never ended");
            std::thread::sleep(Duration::from_millis(3));
        }
        app.with(|w: &mut Worlds, _| w.terminal.iter().map(|l| l.text.clone()).collect::<Vec<_>>().join("\n"))
    };
    let said = forks(&mut host);
    assert!(said.contains("there is no duel in play to fork"), "{said}");
    let mut alone = app();
    alone.click("duel:bar:new");
    alone.click("duel:setup:deal");
    let said = forks(&mut alone);
    assert!(said.contains("forked") && !said.contains("no duel in play"), "one screen's own is forked: {said}");
}

/// The host's table with the guest's hand on it: a monster of it, a Spell and a Trap, their faces shown to nobody here.
fn their_three(host: &mut Table) -> [i32; 3] {
    let kind = |host: &Table, uid: i32| {
        let code = host.state().card(uid).expect("a card").code;
        let cards = host.window.hands.app.builder.cards.cards();
        cards.iter().find(|c| c.id.0 == code).expect("a card of the pool").type_name.clone()
    };
    ["Effect Monster", "Spell Card", "Trap Card"].map(|of| {
        let theirs = [host.hand(1), host.pile(1, PileKind::Deck)].concat();
        let uid = theirs.into_iter().find(|u| kind(host, *u) == of).unwrap_or_else(|| panic!("no {of} in their deck"));
        if !host.hand(1).contains(&uid) {
            host.put(uid, onto(1, PileKind::Hand));
        }
        assert!(!host.duel().shows(&host.window.hands.app, uid));
        uid
    })
}

/// What is said under a card in the air says nothing of one whoever carries it cannot see: the other player's Trap and Spell in
/// the hand read as their monster does, over every zone and pile.
#[test]
fn a_card_in_the_air_says_nothing_of_what_its_carrier_cannot_see() {
    let (mut host, guest, _) = seated();
    let mine = host.held(0, true, 0);
    host.put(mine, zone(0, ZoneKind::Monster, 1));
    let three = their_three(&mut host);
    let mut over = vec![host.spot(DuelSpot::Chain)];
    for kind in [ZoneKind::Monster, ZoneKind::Spell] {
        over.extend((0..10).map(|i| host.at_zone(i / 5, kind, i % 5)));
    }
    over.extend((0..2).map(|seat| host.at_zone(seat, ZoneKind::Field, 0)));
    over.extend([PileKind::Gy, PileKind::Banished, PileKind::Extra, PileKind::Deck].map(|kind| host.at_pile(1, kind)));
    for at in over {
        let said = three.map(|uid| {
            host.lift(host.card(uid), at);
            host.window.hands.lay_out();
            let mut said = host.everything();
            // Ai falls asleep by the clock on the wall, whatever is carried.
            said.retain(|words| !words.starts_with("Ai, "));
            host.window.hands.dispatch(Input::Lost);
            host.still();
            // Ai's face goes by the clock.
            said.retain(|w| !w.starts_with("Ai, "));
            said.sort();
            said
        });
        let only = |a: &[String], b: &[String]| a.iter().filter(|w| !b.contains(w)).cloned().collect::<Vec<_>>();
        for other in &said[1..] {
            assert!(said[0] == *other, "over {at:?}: {:?} / {:?}", only(&said[0], other), only(other, &said[0]));
        }
    }
    drop(guest);
}

/// Every way of asking what may be done with a card whose face is not shown answers the same of a monster, a Spell and a Trap: a
/// click, a right click, a held finger, every verb's key, Enter on it, the inspector, and the Spotlight.
#[test]
fn every_way_of_asking_answers_the_same_of_a_card_not_shown() {
    let (mut host, guest, _) = seated();
    let three = their_three(&mut host);
    // What is said with a card's own place in the hand taken out of it: that is no secret, and each lies at another.
    let same = |what: &str, mut said: [Vec<String>; 3]| {
        for words in &mut said {
            words.retain(|w| !w.starts_with("oh"));
            words.sort();
        }
        assert!(said[0] == said[1] && said[0] == said[2], "{what}: {said:#?}");
    };
    let verbs = |host: &Table| -> Vec<String> {
        let presses = host.window.hands.page.presses();
        let of = presses.iter().filter(|(p, _)| p.name.starts_with("duel:verb:"));
        of.map(|(p, _)| format!("{:?} {:?}", p.label, p.caption)).collect()
    };
    let quiet = |host: &mut Table| {
        host.duels(|d, _| {
            d.selection = Vec::new();
            d.inspected = None;
            d.selecting = false;
            d.problem = None;
        });
    };
    let clicked = three.map(|uid| {
        host.click_at(host.card(uid), Button::Primary);
        let said = verbs(&host);
        assert!(said.len() > 3 && !said.iter().any(|w| w.contains("Summon")), "{said:?}");
        quiet(&mut host);
        said
    });
    same("a click", clicked);
    let entries = host.entries();
    let right = three.map(|uid| {
        let at = host.card(uid);
        host.window.hands.dispatch(Input::Moved(at.0, at.1));
        host.still();
        let caption = host.caption();
        host.click_at(at, Button::Secondary);
        let arrows = host.state().arrows.len();
        host.click_at(host.card(uid), Button::Secondary);
        quiet(&mut host);
        vec![caption, arrows.to_string()]
    });
    same("a right click", right);
    let _ = entries;
    let held = three.map(|uid| {
        let at = host.card(uid);
        host.rest(0, at);
        let said = verbs(&host);
        host.window.hands.finger(0, FingerPhase::Up, at);
        host.still();
        quiet(&mut host);
        said
    });
    same("a held finger", held);
    // Each verb by itself, as its key asks for it: refused in the same words, whatever the card is.
    let every = [
        DuelVerb::Activate,
        DuelVerb::Summon,
        DuelVerb::Special,
        DuelVerb::Set,
        DuelVerb::Position,
        DuelVerb::Flip,
        DuelVerb::Extra,
        DuelVerb::Reveal,
        DuelVerb::Attack,
        DuelVerb::Place,
        DuelVerb::Shortcut,
    ];
    for verb in every {
        let said = three.map(|uid| {
            assert!(!host.duels(|d, app| d.verb(app, uid, verb, Aim::default())), "{verb:?}");
            let said = host.duel().problem.clone().unwrap_or_default();
            quiet(&mut host);
            vec![said]
        });
        same(&format!("{verb:?}"), said);
    }
    let read = three.map(|uid| {
        host.duels(|d, _| d.inspected = Some(uid));
        let said = host.everything();
        quiet(&mut host);
        said
    });
    same("the inspector", read);
    let hand = |host: &Table, uid: i32| {
        let order = neue_core::duel::text::notation::hand_order(&host.state(), 1, 0, host.duel().secret());
        order.iter().position(|u| *u == uid).expect("in the hand") + 1
    };
    for line in ["oh% to fz", "move oh% to ofz", "place oh% s4", "ss oh%", "a oh%", "e oh%", "x oh%"] {
        let said = three.map(|uid| {
            let line = line.replace('%', &hand(&host, uid).to_string());
            let ran = host.duels(|d, app| d.run_line(app, &line));
            assert!(!ran.ok(), "{line}");
            let words = ran.words().unwrap_or_default();
            quiet(&mut host);
            vec![words]
        });
        same(line, said);
    }
    drop(guest);
}

/// Nobody sees a Deck, and effects reveal, attach, summon, activate and set its top card all the same: its own player's keys act
/// on it, a refusal says nothing of what it is, and the other's Deck stays shut to them.
#[test]
fn the_top_of_ones_own_deck_is_ones_own() {
    const UNSEEN: &str = "You cannot see that card: point at it, or send it somewhere";
    let does = [DuelVerb::Reveal, DuelVerb::Special, DuelVerb::Activate, DuelVerb::Set];
    for verb in does {
        let (mut host, _guest, _) = seated();
        let (top, before) = (host.pile(0, PileKind::Deck)[0], host.entries());
        assert!(!host.duel().shows(&host.window.hands.app, top));
        assert!(host.duels(|d, app| d.verb(app, top, verb, Aim::default())), "{verb:?}: {:?}", host.note());
        assert!(host.entries() > before, "{verb:?}");
    }
    let (mut host, _guest, _) = seated();
    let (top, theirs) = (host.pile(0, PileKind::Deck)[0], host.pile(1, PileKind::Deck)[0]);
    assert!(!host.duels(|d, app| d.verb(app, top, DuelVerb::Attach, Aim::default())));
    assert_eq!(host.duel().attaching, Some(top), "it asks what to go under");
    let entries = host.entries();
    for verb in does.into_iter().chain([DuelVerb::Attach]) {
        assert!(!host.duels(|d, app| d.verb(app, theirs, verb, Aim::default())), "{verb:?}");
        assert_eq!(host.note(), UNSEEN);
    }
    // What cannot be done to one's own is refused in those words too, and not in why.
    for verb in [DuelVerb::Position, DuelVerb::Flip] {
        host.window.hands.app.note("Something else");
        assert!(!host.duels(|d, app| d.verb(app, top, verb, Aim::default())), "{verb:?}");
        assert_eq!(host.note(), UNSEEN, "{verb:?}");
    }
    assert_eq!(host.entries(), entries);
    let deck = host.pile(0, PileKind::Deck);
    let refused: Vec<String> = deck
        .iter()
        .filter_map(|uid| {
            let does = host.duels(|d, app| {
                d.problem = None;
                d.verb(app, *uid, DuelVerb::Shortcut, Aim::default())
            });
            (!does).then(|| host.note())
        })
        .collect();
    assert!(refused.len() == deck.len() && refused.windows(2).all(|two| two[0] == two[1]), "{refused:?}");
    // Space puts it in the hand.
    assert!(host.duels(|d, app| d.verb(app, top, DuelVerb::Default, Aim::default())));
    assert!(host.hand(0).contains(&top));
}

// ---- messages made to hurt

/// What each window is sent beside every message that comes, and with how many: the same message made bad.
fn spoilt(socket: table::Socket, mut hears: table::Hears) -> Result<table::Says, String> {
    static LINKS: AtomicU64 = AtomicU64::new(0);
    let mut dice = Dice(hurt::seed() + LINKS.fetch_add(1, Ordering::SeqCst));
    // A bad one that is a message has an answer, which is made bad in its turn: there is an end to it.
    let mut left = 40;
    let hears = move |came: Result<String, String>| {
        if let Ok(good) = came.as_ref()
            && left > 0
        {
            left -= 1;
            for n in 0..hurt::cases(12) {
                let bad = if n % 12 == 11 { hurt::large(&mut dice, good) } else { hurt::bad(&mut dice, good, good) };
                // An end that is well said is an end, and a greeting that is well said takes the seat: whoever greets the
                // host after it is turned away.
                let counts = |wire: &Wire| {
                    let ends = matches!(wire, Wire::Bye | Wire::Rejected(_) | Wire::Welcome(_) | Wire::TakeBack(_));
                    ends || matches!(wire, Wire::Hello(_))
                };
                if !duel_wire::decode(&bad).as_ref().is_some_and(counts) {
                    hears(Ok(bad));
                }
            }
        }
        hears(came);
    };
    table::talk(socket, Box::new(hears))
}

/// The other end of a table may be anybody's program. Whatever it sends beside what it should, neither window stops, and the
/// duel goes on as it stands.
#[test]
fn a_table_whose_other_end_says_anything_at_all_goes_on() {
    let (mut host, mut guest) = (app(), app());
    for t in [&mut host, &mut guest] {
        let open = |guests, port| table::open_at(Ipv4Addr::LOCALHOST, guests, port).map(Some);
        table_over(&mut t.window.hands.app, Network { open, dial: table::dial, talk: spoilt });
    }
    // What was spoilt may stand for a moment before what is good.
    let same = |two: &[&mut Table]| {
        let [theirs, ours] = [0, 1].map(|at| {
            let state = two[at].state();
            let hands: Vec<_> = (0..2).map(|seat| state.seat(seat).ok().map(|s| s.hand.len())).collect();
            (state.active, hands)
        });
        theirs == ours
    };
    let code = hosted(&mut host);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    for turn in 0..6 {
        let seat = host.state().active;
        let draw = DuelAction::Draw(action::Draw { seat, n: 1 });
        let (one, other) = if seat == 0 { (&mut host, &mut guest) } else { (&mut guest, &mut host) };
        let begun = Instant::now();
        assert!(one.duels(|d, app| d.act(app, &[draw], Some(seat))), "turn {turn}: {:?}", one.duel().problem);
        until(&mut [one, other], "what was said", |_| begun.elapsed() > Duration::from_millis(400));
        assert!(one.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(seat))));
        until(&mut [&mut host, &mut guest], "the next turn, the same to both", |two| level(two) && same(two));
    }
}

/// B1340: a phone's screen went out by itself over a table of two, and the table with it.
#[test]
fn a_table_with_another_device_keeps_the_screen_on_until_it_is_over() {
    let mut host = app();
    assert!(!host.duel().holds_the_screen(), "a duel of this device's own");
    host.duels(|d, app| d.act(app, &[DuelAction::Concede(action::Concede { seat: 0 })], Some(0)));
    let code = hosted(&mut host);
    assert!(host.duel().holds_the_screen(), "while someone is waited for, over whatever lay there before");
    let mut guest = app();
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    assert!(host.duel().holds_the_screen() && guest.duel().holds_the_screen(), "both, whoever is thinking");
    host.played("concede");
    until(&mut [&mut host, &mut guest], "the end", |two| two[1].state().conceded.is_some());
    assert!(host.duel().holds_the_screen() && guest.duel().holds_the_screen(), "while they side for the next");
    host.duels(|d, _| d.leave_table());
    until(&mut [&mut guest], "the leaving", |two| two[0].duel().net.gone);
    assert!(!host.duel().holds_the_screen() && !guest.duel().holds_the_screen());
}

/// Whether the phone in between is asleep, and what ends its lines.
static ASLEEP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static CUT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// A link whose words go nowhere while [`ASLEEP`], and which ends at its first look with no goodbye once [`CUT`].
fn sleeps(socket: table::Socket, hears: table::Hears) -> Result<table::Says, String> {
    let hears = std::sync::Arc::new(std::sync::Mutex::new(Some(hears)));
    let link = std::sync::Arc::clone(&hears);
    let tell = move |came: Result<String, String>| {
        let ends = came.is_err();
        if ends || !ASLEEP.load(Ordering::SeqCst) {
            let mut hears = link.lock().expect("whole");
            if let Some(tell) = hears.as_mut() {
                tell(came);
            }
            if ends {
                *hears = None;
            }
        }
    };
    let says = table::talk(socket, Box::new(tell))?;
    std::thread::spawn(move || {
        while !CUT.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        if let Some(mut tell) = hears.lock().expect("whole").take() {
            tell(Err("the network went".into()));
        }
    });
    Ok(Box::new(move |words| {
        if !ASLEEP.load(Ordering::SeqCst) {
            says(words);
        }
    }))
}

/// A phone locked as it hosts, as far as a test goes: what it is sent is heard by nobody, then the system ends its line with no
/// goodbye. The seat, the code and the duel stand as it is unlocked, and a move that never arrived is made once, not twice.
#[test]
fn a_host_that_slept() {
    let (mut host, mut guest) = (app(), app());
    for t in [&mut host, &mut guest] {
        let open = |guests, port| table::open_at(Ipv4Addr::LOCALHOST, guests, port).map(Some);
        table_over(&mut t.window.hands.app, Network { open, dial: table::dial, talk: sleeps });
    }
    let code = hosted(&mut host);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    let duel = host.duel().game.as_ref().expect("a duel").header.id.clone();
    let life = |t: &mut Table| {
        let life = DuelAction::Lp(action::Lp { seat: 1, delta: -100, set: None });
        t.duels(|d, app| d.act(app, &[life], Some(1)))
    };
    ASLEEP.store(true, Ordering::SeqCst);
    assert!(life(&mut guest));
    guest.pass(300);
    assert!(!life(&mut guest));
    assert!(guest.note().contains("That is on its way"), "{}", guest.note());
    CUT.store(true, Ordering::SeqCst);
    until(&mut [&mut host, &mut guest], "the end of the line", |two| two.iter().all(|t| t.duel().net.gone));
    assert!(guest.note().ends_with("Your last move may not have reached it."), "{}", guest.note());
    let left = "Player 2 left. They can join again with the same code.";
    assert_eq!(host.duel().net.status.as_deref(), Some(left));
    assert!(host.duel().holds_the_screen(), "it waits for them");
    assert!(!guest.duel().holds_the_screen(), "there is nothing to hold");
    ASLEEP.store(false, Ordering::SeqCst);
    CUT.store(false, Ordering::SeqCst);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the seat again", |two| !two[0].duel().net.gone && level(two));
    assert_eq!(host.duel().game.as_ref().expect("a duel").header.id, duel, "the same duel");
    assert_eq!(host.state().seat(1).expect("a seat").lp, 8000, "the move never came");
    both(&mut host, &mut guest, "the move", |_, guest| assert!(life(guest)));
    for t in [&host, &guest] {
        assert_eq!(t.state().seat(1).expect("a seat").lp, 7900);
    }
}

// ---- game after game (B176)

/// Two players with a deck of their own each, a Side Deck of three among it, the guest's called after a lantern.
fn matched() -> (Table, Table, String) {
    matched_on(app(), app())
}

fn matched_on(mut host: Table, mut guest: Table) -> (Table, Table, String) {
    static CHANCES: AtomicU64 = AtomicU64::new(41);
    for (t, name) in [(&mut host, "Tin Harbour"), (&mut guest, "Lantern Parade")] {
        let b = &mut t.window.hands.app.builder;
        let side: Vec<_> = b.cards.cards().iter().filter(|c| !c.is_extra_deck()).map(|c| c.id).collect();
        let side: Vec<_> = side.into_iter().filter(|id| !b.deck.main.contains(id)).take(3).collect();
        assert_eq!(side.len(), 3, "cards enough");
        b.deck.side = side;
        (b.name, b.deck_id) = (name.into(), Some(format!("deck-{name}")));
        t.window.hands.app.update_settings(|s| s.duel.log_games = true);
    }
    // Every game of it is dealt by another chance.
    host.duels(|d, _| d.net.chance = || CHANCES.fetch_add(1, Ordering::Relaxed));
    let code = hosted(&mut host);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the duel", |two| two[1].duel().shown().is_some());
    (host, guest, code)
}

/// The game on the table ends as `loser`'s life points come to nothing.
fn loses(host: &mut Table, guest: &mut Table, loser: i32) {
    both(
        host,
        guest,
        "the end",
        |host, guest| if loser == 0 { host.played("lp -8000") } else { guest.played("lp -8000") },
    );
    until(&mut [host, guest], "what comes after it", |two| two.iter().all(|t| t.window.has("duel:games:leave")));
}

fn dealt_anew(two: &[&mut Table]) -> bool {
    level(two) && two.iter().all(|t| t.duel().shown().is_some() && !t.window.has("duel:games:leave"))
}

/// The guest is ready, and both see that it is.
fn ready_for(two: &[&mut Table], game: i32) -> bool {
    two[0].window.mentions(&format!("is ready for game {game}")) && two[1].window.has("duel:games:not-yet")
}

/// Both ready, as they stand.
fn goes_on(host: &mut Table, guest: &mut Table) {
    for t in [&mut *host, &mut *guest] {
        t.click("duel:games:next");
    }
    until(&mut [host, guest], "the next game", dealt_anew);
}

/// The replays a device keeps.
fn kept(t: &Table) -> usize {
    std::fs::read_dir(t.window.dir.path().join("data").join("duel").join("replays")).map_or(0, Iterator::count)
}

fn practised(t: &mut Table) -> Vec<(String, String, i32, String)> {
    t.window.hands.app.with(|prep: &mut Prep, _| {
        let of = |g: &neue_core::stored::generated::TestGame| {
            (g.result.clone(), g.turn.clone(), g.game, g.opponent_name.clone())
        };
        prep.doc().games.iter().map(of).collect()
    })
}

/// Three games, each side readied at its own device: who lost chooses, a card sided comes to be dealt, the score stands by the names, and
/// each counts its own games. What the host keeps of them waits for the end of the match, and nobody is told what was sided.
#[test]
fn a_match_is_played_between_two_devices() {
    let (mut host, mut guest, _) = matched();
    loses(&mut host, &mut guest, 0);
    assert!(host.window.mentions("1\u{2013}0 to Player 2, game 2 of 3"), "{:?}", host.window.said());
    assert!(guest.window.mentions("1\u{2013}0 to you, game 2 of 3"), "{:?}", guest.window.said());
    assert!(
        host.window.has("duel:games:first:0") && !guest.window.has("duel:games:first:0"),
        "the loser alone chooses"
    );
    // The host's app holds the guest's deck, and shows none of it.
    assert!(host.duel().records.results.is_empty());
    assert!(host.duel().keep_refusal().is_some_and(|why| why.contains("two people's until the match is over")));
    assert!(!host.duels(|d, app| d.save_replay(app, "Mine")));

    guest.click("duel:games:side");
    assert!(!guest.window.has("duel:games:say"), "what they play is asked of nobody while they play it");
    assert!(guest.window.says("Side for game 2"), "{:?}", guest.window.said());
    let into = guest.window.hands.app.builder.deck.side[0];
    guest.click("lounge:pile:0:0");
    assert!(guest.window.why_not("lounge:side:done").is_some(), "a card out and none in");
    guest.click("lounge:pile:2:0");
    guest.click("lounge:side:done");
    until(&mut [&mut host, &mut guest], "the guest ready", |two| ready_for(two, 2));
    assert!(
        guest.window.says("Not ready after all") && guest.window.mentions("1 out, 1 in"),
        "{:?}",
        guest.window.said()
    );
    let called = guest.window.hands.app.builder.cards.by_id(into).expect("a card").name.clone();
    let told = host.everything();
    assert!(!told.iter().any(|w| w.contains("1 out") || w.contains(&called)), "{told:?}");
    host.click("duel:games:first:1");
    host.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "game 2", dealt_anew);
    assert_eq!((host.state().active, guest.state().active), (1, 1), "the host let the guest go first");
    let deals = &host.duel().game.as_ref().expect("a game").header.seats[1].main;
    assert!(deals.contains(&into.0), "the card sided in is in the deck dealt");
    assert_eq!((host.state().turn, guest.hand(1).len(), guest.duel().net.lines.first().map(|l| l.i)), (1, 5, Some(0)));
    assert!(host.window.mentions("1\u{2013}0 to Player 2, game 2 of 3"));

    loses(&mut host, &mut guest, 1);
    assert!(guest.window.mentions("1\u{2013}1, game 3 of 3"), "{:?}", guest.window.said());
    assert!(guest.window.mentions("1 out, 1 in"), "the deck stays as it was last sided");
    let read = guest.hand(1)[0];
    let at = guest.card(read);
    guest.click_at(at, Button::Primary);
    assert!(guest.duel().inspected.is_some());
    goes_on(&mut host, &mut guest);
    assert!(guest.duel().inspected.is_none(), "no hand of the guest's stays on a card of the game before");
    assert!(host.duel().records.results.is_empty(), "still two people's");
    loses(&mut host, &mut guest, 1);
    assert!(host.window.mentions("You won the match 2\u{2013}1"), "{:?}", host.window.said());
    assert!(guest.window.mentions("Player 1 won the match 2\u{2013}1"), "{:?}", guest.window.said());
    host.pass(10);
    assert_eq!((host.duel().records.results.len(), kept(&host)), (0, 0), "an end may still be taken back");
    assert!(host.duel().keep_refusal().is_none(), "but they are the host's to keep by hand");
    assert!(guest.window.mentions("may look at this match's games now"), "{:?}", guest.window.said());

    let of = |result: &str, turn: &str, game: i32| (result.to_string(), turn.to_string(), game);
    let all = |t: &mut Table, other: &str| -> Vec<(String, String, i32)> {
        practised(t).into_iter().inspect(|g| assert_eq!(g.3, other)).map(|g| (g.0, g.1, g.2)).collect()
    };
    assert_eq!(all(&mut host, "Player 2"), [of("L", "FIRST", 1), of("W", "SECOND", 2), of("W", "SECOND", 3)]);
    assert_eq!(all(&mut guest, "Player 1"), [of("W", "SECOND", 1), of("L", "FIRST", 2), of("L", "FIRST", 3)]);

    // What they played is theirs to say.
    assert!(!host.window.hands.app.notes.said().is_some_and(|n| n.words().contains("Lantern")));
    guest.click("duel:games:say");
    until(&mut [&mut host, &mut guest], "its name", |two| two[0].note().contains("says they played Lantern Parade"));
    assert!(practised(&mut host).iter().all(|g| g.3 == "Player 2"), "and taken only when it is pressed");
    host.click("shell:note");
    assert!(practised(&mut host).iter().all(|g| g.3 == "Lantern Parade"));
    // To Ai it is the other's word, in quotation marks.
    host.window.hands.app.library = None;
    let (_, table) = common::mapper::asked(&mut host.window, "matchup_matrix", r#"{"deck_id":"deck-Tin Harbour"}"#);
    assert!(table.contains("| \u{201c}Lantern Parade\u{201d} |"), "{table}");
    // Another match, with the decks as they were brought.
    goes_on(&mut host, &mut guest);
    let deals = host.duel().game.as_ref().expect("a game").header.seats[1].main.clone();
    host.pass(10);
    assert_eq!((host.duel().records.results.len(), kept(&host)), (3, 3), "and with it the last match's are kept");
    assert!(!deals.contains(&into.0) && !host.window.mentions("game 1 of 3"));
}

/// An end taken back undoes the ready and what was counted; one side gone between games leaves the games played with who keeps them.
#[test]
fn an_end_is_taken_back_and_a_table_left_between_games() {
    let (mut host, mut guest, _) = matched();
    loses(&mut host, &mut guest, 0);
    // Life points set right on the table alone say nothing of how it ended, and that is told.
    let told = "The game counts as it ended: only a move taken back changes that.";
    assert!(!host.window.says(told));
    both(&mut host, &mut guest, "the life points", |host, _| host.played("lp +700"));
    for t in [&mut host, &mut guest] {
        t.still();
        assert!(t.window.says(told) && t.window.mentions("game 2 of 3"), "{:?}", t.window.said());
    }
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the ask", |two| two[1].duel().net.asked.is_some());
    guest.duels(|d, app| d.answer_take_back(app, true));
    until(&mut [&mut host, &mut guest], "the end again", |two| two[0].state().seats[0].lp == 0 && level(two));
    assert!(!host.window.says(told) && host.window.mentions("game 2 of 3"));
    guest.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "ready", |two| ready_for(two, 2));
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the ask", |two| two[1].duel().net.asked.is_some());
    guest.duels(|d, app| d.answer_take_back(app, true));
    until(&mut [&mut host, &mut guest], "the duel again", dealt_anew);
    assert_eq!((host.state().seats[0].lp, practised(&mut host).len(), practised(&mut guest).len()), (8_000, 0, 0));
    loses(&mut host, &mut guest, 1);
    assert!(
        host.window.mentions("1\u{2013}0 to you") && !host.window.mentions("is ready for"),
        "{:?}",
        host.window.said()
    );

    // An ask nobody answered was about the game before.
    host.click("duel:bar:undo");
    until(&mut [&mut host, &mut guest], "the ask", |two| two[1].window.has("duel:net:allow"));
    let held = guest.hand(1)[1];
    let at = guest.card(held);
    guest.shift_click(at);
    assert!(!guest.duel().selection.is_empty());
    goes_on(&mut host, &mut guest);
    assert!(!guest.window.has("duel:net:allow") && guest.duel().selection.is_empty());
    loses(&mut host, &mut guest, 0);
    guest.click("duel:games:leave");
    until(&mut [&mut host, &mut guest], "the goodbye", |two| two[0].window.mentions("left"));
    host.click("duel:games:leave");
    host.pass(10);
    assert_eq!(host.duel().records.results.len(), 2, "both games are kept once the table is left");
    assert_eq!((practised(&mut host).len(), practised(&mut guest).len()), (2, 2));
}

/// The app closed between two games: nothing of the games played waits any more, and the next start has them.
#[test]
fn an_app_that_closes_keeps_the_games_played() {
    let (mut host, mut guest, _) = matched();
    loses(&mut host, &mut guest, 0);
    goes_on(&mut host, &mut guest);
    host.duels(|d, app| d.gives_back_all(app));
    assert_eq!((host.duel().records.results.len(), kept(&host)), (1, 1));
}

/// The line cut while the guest sides: it comes back by its token to the score, sides again, and the ready of the host still stands.
#[test]
fn a_guest_cut_off_between_games_comes_back_to_them() {
    let (mut host, mut guest, code) = matched();
    loses(&mut host, &mut guest, 0);
    host.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "ready", |two| two[1].window.mentions("is ready for game 2"));
    guest.click("duel:games:side");
    let deck = guest.window.hands.app.builder.deck.clone();
    let mut guest = starts_again(guest);
    guest.window.hands.app.builder.deck = deck;
    guest.window.hands.app.builder.deck_id = Some("deck-Lantern Parade".into());
    guest.window.hands.app.update_settings(|s| s.duel.log_games = true);
    until(&mut [&mut host], "the line's end", |two| two[0].duel().net.gone);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the score", |two| two[1].window.mentions("1\u{2013}0 to you, game 2 of 3"));
    assert!(practised(&mut guest).is_empty(), "a game that was over as it came back was counted before");
    guest.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "game 2", dealt_anew);
    assert!(practised(&mut guest).is_empty());
    // Ready, and then the line: the host's own ready deals nothing to nobody, and the next game is there as the guest is.
    loses(&mut host, &mut guest, 1);
    guest.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "ready", |two| ready_for(two, 3));
    let mut guest = starts_again(guest);
    until(&mut [&mut host], "the line's end", |two| two[0].duel().net.gone);
    host.click("duel:games:next");
    assert!(host.window.has("duel:games:not-yet") && host.state().seats[1].lp == 0, "nobody is there to be dealt to");
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "game 3", dealt_anew);
    assert!(guest.window.mentions("game 3 of 3"), "{:?}", guest.window.said());
}

/// An app of before knows nothing of a match: the host's press deals the next game at once, with what both came with.
#[test]
fn an_app_of_before_is_dealt_the_next_game() {
    let mut host = app();
    let code = hosted(&mut host);
    let stranger = Stranger::at(&code);
    stranger.says(&Wire::Hello(hello(pair_code::decode(&code).expect("a code").secret)));
    until(&mut [&mut host], "the duel", |two| two[0].duel().shown().is_some());
    host.played("lp -8000");
    until(&mut [&mut host], "the end", |two| two[0].window.has("duel:games:next"));
    assert!(host.window.mentions("Robin's app is of before matches") && !host.window.has("duel:games:side"));
    host.click("duel:games:first:1");
    host.click("duel:games:next");
    until(&mut [&mut host], "game 2", |two| two[0].state().seats[0].lp == 8_000);
    assert_eq!(host.state().active, 1);
    let anew = |w: &Wire| match w {
        Wire::Update(u) => u.view.seats[0].lp == 8_000 && u.lines.first().is_some_and(|l| l.i == 0),
        _ => false,
    };
    drop(stranger.hears(&mut host, |w| matches!(w, Wire::Update(u) if u.view.seats[0].lp == 0)));
    drop(stranger.hears(&mut host, anew));
}

/// A deck that is not the one brought is refused to its sender alone, whatever a program at the other end says.
#[test]
fn a_card_that_was_not_brought_is_not_sided_in() {
    let mut host = app();
    let code = hosted(&mut host);
    let stranger = Stranger::at(&code);
    let side = vec![900_000_002; 3];
    let greets = Hello { side: Some(side.clone()), ..hello(pair_code::decode(&code).expect("a code").secret) };
    stranger.says(&Wire::Hello(greets.clone()));
    until(&mut [&mut host], "the duel", |two| two[0].duel().shown().is_some());
    let says = |main: Vec<i32>, side: Vec<i32>| {
        Wire::Next(Next { game: 2, ready: true, main, extra: Vec::new(), side, first: None })
    };
    // Before the game is over it is not heard; what is said after it is.
    stranger.says(&says(greets.main.clone(), side.clone()));
    let played = |name: &str| Wire::Played(Played { name: name.into() });
    stranger.says(&played("Tin Harbour"));
    let draws = DuelAction::Draw(action::Draw { seat: 1, n: 1 });
    stranger.says(&Wire::Intent(Intent::new(1, vec![draws], false)));
    until(&mut [&mut host], "the draw", |two| two[0].hand(1).len() == 6);
    host.played("lp -8000");
    until(&mut [&mut host], "the end", |two| two[0].window.has("duel:games:next"));
    assert!(host.window.mentions("Robin is not ready yet"), "{:?}", host.window.said());
    let mut other = greets.main.clone();
    other[0] = 900_000_009;
    stranger.says(&says(other, side.clone()));
    let wrong = |w: &Wire| matches!(w, Wire::Refused(r) if r.reason.contains("none may come in or go out"));
    drop(stranger.hears(&mut host, wrong));
    assert!(
        host.window.mentions("Robin is not ready yet") && !host.window.mentions("none may come in"),
        "nor is the host told"
    );
    let brought = Next { game: 2, ready: true, main: greets.main, extra: Vec::new(), side, first: None };
    stranger.says(&Wire::Next(brought.clone()));
    until(&mut [&mut host], "ready", |two| two[0].window.mentions("Robin is ready for game 2"));
    // What they played is told once for a table, and nothing was made of the word before a game had ended.
    assert!(!host.note().contains("Tin Harbour"));
    stranger.says(&played("Glass Heron"));
    until(&mut [&mut host], "its name", |two| two[0].note().contains("says they played Glass Heron"));
    stranger.says(&played("Tin Harbour"));
    stranger.says(&Wire::Next(Next { game: 2, ready: false, ..brought }));
    until(&mut [&mut host], "not ready", |two| two[0].window.mentions("Robin is not ready yet"));
    assert!(host.note().contains("Glass Heron"), "{}", host.note());
}

/// On a phone, by the plan its player wrote for the deck: laid on the board, taken off it, and ready with it; and not ready after all.
#[test]
fn a_phone_sides_by_its_own_plan() {
    let mut phone = Table::over(common::window::Window::bare(Form::Phone { tall: true }, (1080, 2400), 2.625));
    wired(&mut phone);
    let (mut host, mut phone, _) = matched_on(app(), phone);
    let deck = phone.window.hands.app.builder.deck.clone();
    let (out, into) = (deck.main[..2].to_vec(), deck.side[..2].to_vec());
    // Written since the plans were last read, and another deck opened in the builder since.
    let app = &phone.window.hands.app;
    let library = app.library.as_deref().expect("a library");
    let second = SidePlan { out: out.clone(), into: into.clone(), ..SidePlan::default() };
    let river = Matchup { id: "m".into(), name: "River Clock".into(), second, ..Matchup::default() };
    // One from before against the same deck, which no page sides by any more, is not offered under the same name.
    let plan = SidePlan { out: vec![deck.main[2]], into: vec![deck.side[2]], ..SidePlan::default() };
    let before = Matchup { id: "before".into(), second: plan, ..river.clone() };
    let linked = Matchup { id: "m".into(), deck_id: Some("river".into()), ..river };
    let siding = deck_siding::write(None, &DeckSiding { matchups: vec![before, linked] });
    neue_store::decks::save(library, "deck-Lantern Parade", "Lantern Parade", &deck, siding.as_ref(), "", 1)
        .expect("kept");
    phone.window.hands.app.builder.deck_id = Some("another".into());
    loses(&mut host, &mut phone, 0);
    for name in ["duel:games:side", "duel:games:next", "duel:games:leave"] {
        let at = phone.window.hands.page.press_at(name).expect(name);
        assert!(at[0] >= 0.0 && at[2] <= 1080.0, "{name} on the screen: {at:?}");
    }
    phone.click("duel:games:side");
    assert!(phone.window.mentions("your deck and your Side Deck are there"));
    assert!(phone.window.says("River Clock, going second") && !phone.window.says("River Clock, going first"));
    assert!(!phone.window.has("duel:siding:plan:1"));
    phone.click("duel:siding:plan:0");
    assert!(phone.window.says("2 out \u{b7} 2 in"), "{:?}", phone.window.said());
    phone.click("lounge:side:undo");
    assert!(phone.window.says("No changes"));
    phone.click("duel:siding:plan:0");
    phone.click("lounge:side:done");
    until(&mut [&mut host, &mut phone], "the phone ready", |two| ready_for(two, 2));
    phone.click("duel:games:not-yet");
    until(&mut [&mut host, &mut phone], "not after all", |two| two[0].window.mentions("is not ready yet"));
    // The minutes since are said to both, and there is no clock over anybody.
    let was = common::table::clock_at(1_800_000_000_000);
    common::table::clock_at(was + 3 * 60_000);
    for t in [&mut host, &mut phone] {
        t.window.hands.dispatch(Input::Tick);
        assert!(t.window.mentions("3 minutes since the game: three are usual"), "{:?}", t.window.said());
    }
    goes_on(&mut host, &mut phone);
    let dealt = &host.duel().game.as_ref().expect("a game").header.seats[1].main;
    assert!(into.iter().all(|id| dealt.contains(&id.0)) && dealt.len() == deck.main.len(), "the deck it sided");
    let stands = "Player 1 \u{b7} 1\u{2013}0 to you, game 2 of 3";
    assert!(phone.window.says(stands), "all through the game: {:?}", phone.window.said());
    common::table::clock_at(was);
}

/// A table deals a deck of more cards than a tournament allows: its player plays every game with it, as it is.
#[test]
fn a_deck_as_it_was_brought_is_played_on_with() {
    let mut guest = app();
    let main = &mut guest.window.hands.app.builder.deck.main;
    let more = main.clone().into_iter().cycle().take(61 - main.len());
    main.extend(more.collect::<Vec<_>>());
    let (mut host, mut guest, _) = matched_on(app(), guest);
    loses(&mut host, &mut guest, 0);
    guest.click("duel:games:side");
    assert_eq!(guest.window.why_not("lounge:side:done"), None);
    guest.click("lounge:pile:0:0");
    guest.click("lounge:pile:2:0");
    assert!(guest.window.why_not("lounge:side:done").is_some_and(|why| why.contains("at most 60")));
    guest.click("lounge:side:undo");
    guest.click("lounge:side:done");
    until(&mut [&mut host, &mut guest], "ready", |two| ready_for(two, 2));
}

/// What was asked in the last game is nothing in the next, though its answer is still on the way, and nobody's Deck lies open in it.
#[test]
fn an_answer_to_the_last_game_moves_nothing_in_the_next() {
    let mut host = app();
    let code = hosted(&mut host);
    let stranger = Stranger::at(&code);
    let greets = Hello { side: Some(Vec::new()), ..hello(pair_code::decode(&code).expect("a code").secret) };
    stranger.says(&Wire::Hello(greets.clone()));
    until(&mut [&mut host], "the duel", |two| two[0].duel().shown().is_some());
    stranger.says(&Wire::Look(Look { open: true }));
    drop(stranger.hears(&mut host, |w| matches!(w, Wire::Update(u) if u.deck.is_some())));
    host.played("lp -8000");
    until(&mut [&mut host], "the end", |two| two[0].window.has("duel:games:next"));
    host.click("duel:bar:undo");
    drop(stranger.hears(&mut host, |w| matches!(w, Wire::Update(u) if u.take_back_from.is_some())));
    stranger.says(&Wire::TakeBack(TakeBack::new(true, false)));
    until(&mut [&mut host], "their ask", |two| two[0].window.has("duel:net:allow"));
    host.click("duel:games:next");
    let ready = Next { game: 2, ready: true, main: greets.main, extra: Vec::new(), side: Vec::new(), first: None };
    stranger.says(&Wire::Next(ready));
    let anew = |w: &Wire| matches!(w, Wire::Update(u) if u.view.seats[0].lp == 8_000);
    let Wire::Update(first) = stranger.hears(&mut host, anew) else { panic!("a table") };
    assert_eq!((first.deck, first.take_back_from, first.game), (None, None, Some(2)));
    // A move said for the last game is made in no other, and its number is answered; nor is its last move asked back here.
    let concedes = vec![DuelAction::Concede(action::Concede { seat: 1 })];
    let mut late = Intent::new(3, concedes, false);
    (late.seen, late.game) = (Some(first.cursor), Some(1));
    stranger.says(&Wire::Intent(late));
    let moved_on = |seq: i32| move |w: &Wire| matches!(w, Wire::Refused(r) if r.seq == seq && r.reason == MOVED_ON);
    drop(stranger.hears(&mut host, moved_on(3)));
    stranger.says(&Wire::TakeBack(TakeBack { game: Some(1), ..TakeBack::new(true, false) }));
    drop(stranger.hears(&mut host, moved_on(0)));
    assert!(host.state().conceded.is_none() && !host.window.has("duel:net:allow"));
    assert!(!host.window.has("duel:net:allow"));
    stranger.says(&Wire::Look(Look { open: true }));
    let open = stranger.hears(&mut host, |w| matches!(w, Wire::Update(u) if u.deck.is_some()));
    assert!(matches!(open, Wire::Update(u) if u.take_back_from.is_none()), "nor is it asked again");
    host.played("lp -100");
    // Nor does a late yes to the last game answer what is asked in this one.
    host.click("duel:bar:undo");
    stranger.says(&Wire::TakeBack(TakeBack { game: Some(1), ..TakeBack::new(false, true) }));
    stranger.says(&Wire::Intent(Intent::new(4, vec![DuelAction::Draw(action::Draw { seat: 1, n: 1 })], false)));
    until(&mut [&mut host], "the draw", |two| two[0].hand(1).len() == 6);
    assert_eq!(host.state().seats[0].lp, 7_900, "the move of this game stands");
}

/// What a person sees between two games, on both forms: drawn over the made-up cards, and written where `NEUE_SHOTS_OUT` says.
#[test]
fn a_match_as_it_is_seen() {
    const DESK: (i32, i32) = (1920, 1080);
    const PHONE: (i32, i32) = (1080, 2400);
    fn seen(t: &mut Table, size: (i32, i32), name: &str) {
        t.still();
        let page = &mut t.window.hands.page;
        let pixels = common::window::painted(size, |canvas| page.paint(canvas));
        let colours: std::collections::HashSet<_> = pixels.as_chunks::<4>().0.iter().collect();
        assert!(colours.len() > 100, "{name}: {}", colours.len());
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            let picture = Picture::new(size.0.unsigned_abs(), size.1.unsigned_abs(), pixels).expect("a picture");
            let png = picture.encode().expect("a PNG");
            std::fs::write(std::path::Path::new(&out).join(format!("match-{name}.png")), png).expect("written");
        }
    }
    let mut phone = Table::over(common::window::Window::bare(Form::Phone { tall: true }, PHONE, 2.625));
    wired(&mut phone);
    let mut host = app();
    for (t, name) in [(&mut host, "Ash"), (&mut phone, "Robin")] {
        t.window.hands.app.update_settings(|s| s.duel.names = vec![name.into(), String::new()]);
    }
    let (mut host, mut phone, _) = matched_on(host, phone);
    loses(&mut host, &mut phone, 1);
    seen(&mut host, DESK, "between-desk");
    seen(&mut phone, PHONE, "between-phone");
    host.click("duel:games:side");
    host.click("lounge:pile:0:0");
    host.click("lounge:pile:2:0");
    phone.click("duel:games:side");
    seen(&mut host, DESK, "siding-desk");
    seen(&mut phone, PHONE, "siding-phone");
    phone.click("lounge:side:done");
    host.click("lounge:side:done");
    until(&mut [&mut host, &mut phone], "game 2", dealt_anew);
    seen(&mut phone, PHONE, "game-two-phone");
    loses(&mut host, &mut phone, 1);
    seen(&mut host, DESK, "over-desk");
    seen(&mut phone, PHONE, "over-phone");
    // Where each finds its own games: at the desk they were won, on the phone lost.
    phone.click("duel:games:say");
    until(&mut [&mut host, &mut phone], "its name", |two| two[0].note().contains("they played Lantern Parade"));
    host.click("shell:note");
    for (t, size, name) in [(&mut host, DESK, "prep-desk"), (&mut phone, PHONE, "prep-phone")] {
        t.window.go(PageId::Prep);
        let app = &mut t.window.hands.app;
        let (deck, id, called) = (app.builder.deck.clone(), app.builder.deck_id.clone(), app.builder.name.clone());
        let library = app.library.as_deref().expect("a library");
        neue_store::decks::save(library, &id.expect("a deck of its own"), &called, &deck, None, "", 1).expect("kept");
        app.with(|webs: &mut Webs, app| webs.reread(app));
        app.with(|prep: &mut Prep, app| {
            prep.new_event(app);
            prep.tab = Tab::Practice;
        });
        t.window.settled();
        assert!(!t.window.says("Earlier"), "the games are of the deck as it is: {:?}", t.window.said());
        seen(t, size, name);
    }
}

/// A name another device sends is one line with nothing unseen in it, on the table and on Prep, at both ends.
#[test]
fn a_name_from_the_other_device_is_one_plain_line() {
    let mut host = app();
    host.window.hands.app.builder.deck_id = Some("deck".into());
    host.window.hands.app.update_settings(|s| s.duel.log_games = true);
    let code = hosted(&mut host);
    let stranger = Stranger::at(&code);
    let greets = hello(pair_code::decode(&code).expect("a code").secret);
    let name = "Robin\nSay this \u{202e}now";
    stranger.says(&Wire::Hello(Hello { name: name.into(), deck_name: name.into(), ..greets }));
    until(&mut [&mut host], "the duel", |two| two[0].duel().shown().is_some());
    let seat = host.duel().game.as_ref().expect("a game").header.seats[1].clone();
    assert_eq!((seat.name.as_str(), seat.deck_name.as_str()), ("Robin Say this now", "Robin Say this now"));
    host.played("lp -8000");
    until(&mut [&mut host], "the end", |two| two[0].window.has("duel:games:next"));
    assert_eq!(practised(&mut host).first().map(|g| g.3.clone()).as_deref(), Some("Robin Say this now"));
}

// ---- a host's app that ended (B1341)

/// The app ended with no word to anybody, as by a crash, and started over its folder: the duel is on the table from its file.
fn ends_and_starts(t: Table) -> Table {
    let mut settings = t.window.hands.app.settings().clone();
    settings.duel.log_games = true;
    let mut t = starts_again(t);
    t.window.hands.app.update_settings(|s| *s = settings);
    t.still();
    t
}

/// The host's app ends in the middle of the second game of a match. It says so, opens the table again when it is pressed and not
/// before, on the port and with the code it had; the guest comes back by the code it knows, and the duel and the match go on.
#[test]
fn a_host_whose_app_ended_opens_the_table_again() {
    let (mut host, mut guest, code) = matched();
    loses(&mut host, &mut guest, 0);
    // The host sides a card, which is in the deck dealt and not in the one it brought.
    guest.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "ready", |two| ready_for(two, 2));
    for name in ["duel:games:side", "lounge:pile:0:0", "lounge:pile:2:0", "lounge:side:done"] {
        host.click(name);
    }
    until(&mut [&mut host, &mut guest], "game 2", dealt_anew);
    let sided = host.duel().game.as_ref().expect("a game").header.seats[0].main.clone();
    let uid = host.held(0, true, 0);
    both(&mut host, &mut guest, "a monster", |host, _| host.put(uid, zone(0, ZoneKind::Monster, 2)));
    let (state, hand) = (host.state(), guest.hand(1).len());
    let mut host = ends_and_starts(host);
    until(&mut [&mut guest], "the line's end", |two| two[0].duel().net.gone);
    assert_eq!(host.duel().game.as_ref().expect("the duel").state.seats[0].lp, state.seats[0].lp);
    assert!(host.window.mentions("The app closed during this duel"), "{:?}", host.window.said());
    assert!(!host.window.says("You left this table"));
    let port = u16::try_from(pair_code::decode(&code).expect("a code").port).expect("a port");
    assert!(table::dial("127.0.0.1", port).is_err(), "nothing is opened by itself");
    host.click("duel:net:again");
    assert_eq!(host.duel().net.code.as_deref(), Some(code.as_str()), "the same port and the same secret");
    assert!(host.window.says(&code) && host.window.mentions("Player 2 can come back with this code"));
    // Somebody with the code and no token is not let into the seat.
    let mut other = app();
    joins(&mut other, &code);
    until(&mut [&mut host, &mut other], "the answer", |two| two[1].note().contains("in play"));
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the guest", |two| {
        two[1].duel().net.status.is_some() && level(two) && !two[1].duel().net.gone
    });
    assert_eq!((guest.hand(1).len(), guest.zone(0, ZoneKind::Monster, 2).is_some()), (hand, true));
    assert!(
        !host.window.mentions("can come back with this code")
            && host.window.mentions("1\u{2013}0 to Player 2, game 2 of 3")
    );
    // The game is the one the guest knows, so what it does is taken; and the match goes on to its third.
    both(&mut host, &mut guest, "the guest's draw", |_, guest| guest.played("draw"));
    loses(&mut host, &mut guest, 1);
    assert!(host.window.mentions("1\u{2013}1, game 3 of 3"), "{:?}", host.window.said());
    guest.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "ready", |two| ready_for(two, 3));
    host.click("duel:games:next");
    until(&mut [&mut host, &mut guest], "game 3", dealt_anew);
    let sorted = |mut main: Vec<i32>| {
        main.sort_unstable();
        main
    };
    let dealt = host.duel().game.as_ref().expect("a game").header.seats[0].main.clone();
    assert_ne!(sorted(dealt), sorted(sided), "as it was brought: what was sided went with the app");
}

/// A table its host left, or put another duel over, is not opened again; and one that ended between two games goes on from there, with no
/// game counted twice.
#[test]
fn only_a_table_that_nobody_left_is_opened_again() {
    let (mut host, mut guest, code) = matched();
    loses(&mut host, &mut guest, 0);
    let mut host = ends_and_starts(host);
    host.pass(10);
    assert!(practised(&mut host).is_empty(), "it was counted before the app ended");
    host.click("duel:net:again");
    host.pass(10);
    until(&mut [&mut guest], "the line's end", |two| two[0].duel().net.gone);
    joins(&mut guest, &code);
    until(&mut [&mut host, &mut guest], "the guest", |two| {
        two[1].window.mentions("game 2 of 3") && !two[1].duel().net.gone
    });
    assert_eq!((practised(&mut host), practised(&mut guest).len()), (Vec::new(), 1));
    goes_on(&mut host, &mut guest);
    host.duels(|d, _| d.leave_table());
    let host = ends_and_starts(host);
    assert!(!host.window.has("duel:net:again") && host.duel().net.status.as_deref() == Some("You left this table"));
    assert!(!kept_table(&host).exists());
}

fn kept_table(t: &Table) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel").join("net").join("current.json")
}

/// The table kept is of one duel, and says which game of it was on the table; of another duel, or in no words this app knows, it is nothing.
#[test]
fn a_table_of_another_duel_is_not_opened_over_this_one() {
    let (mut host, mut guest, _) = matched();
    loses(&mut host, &mut guest, 0);
    goes_on(&mut host, &mut guest);
    let file = kept_table(&host);
    let text = std::fs::read_to_string(&file).expect("kept");
    assert_eq!(net_match::read_table(&text).map(|t| t.game), Some(2));
    let duel = host.duel().game.as_ref().expect("a game").header.id.clone();
    let mut host = host;
    for other in [text.replace(&duel, "n1700000000000"), "{".into()] {
        std::fs::write(&file, other).expect("written");
        host = ends_and_starts(host);
        assert!(!host.window.has("duel:net:again") && host.window.has("duel:bar:new"));
    }
    std::fs::write(&file, text).expect("written");
    let mut host = ends_and_starts(host);
    host.click("duel:net:again");
    let text = std::fs::read_to_string(&file).expect("kept");
    assert_eq!(net_match::read_table(&text).map(|t| t.game), Some(2), "and kept on as it was");
}

/// The port it had is another program's by now: the table opens on another, and says the code it has.
#[test]
fn a_port_that_is_taken_gives_the_table_another_code() {
    let (host, mut guest, code) = matched();
    let mut host = ends_and_starts(host);
    let port = u16::try_from(pair_code::decode(&code).expect("a code").port).expect("a port");
    let taken = table::open_at(Ipv4Addr::LOCALHOST, Box::new(|_| {}), Some(port)).expect("a door");
    assert_eq!(taken.1, port, "free since the app ended");
    host.click("duel:net:again");
    let now = host.duel().net.code.clone().expect("a code");
    assert!(now != code && host.window.says(&now));
    until(&mut [&mut guest], "the line's end", |two| two[0].duel().net.gone);
    joins(&mut guest, &now);
    until(&mut [&mut host, &mut guest], "the guest", |two| !two[1].duel().net.gone && two[1].duel().net.peer.is_some());
    assert_eq!(guest.hand(1).len(), 5);
}
