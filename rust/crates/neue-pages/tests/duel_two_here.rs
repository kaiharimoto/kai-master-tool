//! Two people at one screen, as *New duel* offers it (LATER 107): each sees their own hand alone, the screen is covered as it goes
//! from one to the other, and none of it is left on for the next duel.

use neue_pages_common as common;

use common::table::Table;
use neue_core::duel::action::{self, DuelAction};
use neue_core::model::card::CardId;
use neue_pages::builder::Form;

const COVER: &str = "duel:cover";

/// New duel with *Two of you, here* chosen, `them` typed for the other player.
fn chosen(form: Form, size: (i32, i32), density: f32, them: &str) -> Table {
    let mut t = Table::bare(form, size, density);
    t.window.hands.app.update_settings(|s| (s.duel.knowledge, s.duel.opening_roll) = ("all".into(), true));
    t.click("duel:bar:new");
    t.click("duel:setup:who:4");
    t.click("duel:setup:them");
    t.window.hands.typed(them);
    t.still();
    t
}

/// The names in a seat's hand.
fn held(t: &Table, seat: usize) -> Vec<String> {
    let s = t.state();
    let name = |uid: &i32| {
        let code = CardId(s.card(*uid).expect("a card").code);
        t.window.hands.app.builder.cards.by_id(code).expect("in the pool").name.clone()
    };
    s.seats[seat].hand.iter().map(name).collect()
}

fn silent(t: &Table, names: &[String], but: &[String], when: &str) {
    for name in names.iter().filter(|name| !but.contains(name)) {
        assert!(!t.window.mentions(name), "{when}: {name}");
    }
}

/// Both throw with the screen as it is, until one of them has won, who goes second.
fn rolls(t: &mut Table) -> i32 {
    for _ in 0..40 {
        if t.state().opening.as_ref().is_none_or(|o| o.winner.is_some()) {
            break;
        }
        // The same key throws for the one it still waits on.
        t.key("shift r");
        t.pass(4_000);
        assert!(!t.window.has(COVER), "the dice hide nothing");
    }
    let winner = t.state().opening.as_ref().and_then(|o| o.winner).expect("somebody won");
    assert!(t.window.has("duel:opening:first") && !t.window.has("duel:opening:across"), "{:?}", t.window.said());
    t.click("duel:opening:second");
    1 - winner
}

#[test]
fn two_people_sit_down_at_one_screen() {
    let mut t = chosen(Form::Desk, (1920, 1080), 1.0, "Mira");
    assert!(t.window.mentions("You share this screen. Each of you sees only your own hand"), "{:?}", t.window.said());
    assert!(
        t.window.says("Their deck") && t.window.says("Player 1"),
        "a name that was not given is not there to rub out"
    );
    t.click("duel:setup:deal");
    let g = t.duel().game.as_ref().expect("a duel");
    assert!(g.header.shared && g.header.seats.iter().map(|s| s.name.as_str()).eq(["Player 1", "Mira"]));
    let first = rolls(&mut t);
    assert!(t.window.has(COVER) && (t.bottom(), t.state().active) == (first, first));
    let (near, across) = (usize::from(first == 1), usize::from(first == 0));
    silent(&t, &[held(&t, 0), held(&t, 1)].concat(), &[], "under the cover");
    t.click(COVER);
    silent(&t, &held(&t, across), &held(&t, near), "the first's look");
    // Whoever's turn ends hands the screen on, and so does Hand over while it goes on.
    t.click("duel:bar:table");
    let rows = t.window.menu();
    assert!(rows.iter().any(|r| r.starts_with("Hand over")), "{rows:?}");
    for gone in
        ["Sit at the other seat", "Both hands face-up", "Only this seat's eyes", "Turn the table without a cover"]
    {
        assert!(!rows.iter().any(|r| r.starts_with(gone)), "{gone}: {rows:?}");
    }
    t.choose("Hand over");
    assert!(t.window.has(COVER) && (t.bottom(), t.state().active) == (1 - first, first));
    t.click(COVER);
    silent(&t, &held(&t, near), &held(&t, across), "the other's look");
    t.key("tab");
    t.key("enter");
    assert_eq!((t.bottom(), t.window.has(COVER)), (first, false));
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], None)));
    assert!(t.window.has(COVER) && (t.bottom(), t.state().active) == (1 - first, 1 - first));
    silent(&t, &[held(&t, 0), held(&t, 1)].concat(), &[], "the turn passed");
}

/// It is the duel's own: the setting is as it was, the app finds it covered when it opens again, and the next test of a deck is open.
#[test]
fn it_is_this_duels_and_no_others() {
    let mut t = chosen(Form::Desk, (1920, 1080), 1.0, "Mira");
    t.click("duel:setup:deal");
    let first = rolls(&mut t);
    let knowledge = |t: &Table| t.window.hands.app.settings().duel.knowledge.clone();
    assert_eq!(knowledge(&t), "all");
    t.opened_again();
    assert!(t.window.has(COVER) && t.bottom() == first, "{:?}", t.window.said());
    t.click(COVER);
    // Kept and watched, it is read as any replay is, and played on from by whoever reads it.
    assert!(t.duels(|d, app| d.save_replay(app, "Of two")));
    let id = t.duel().library.replays[0].id.clone();
    assert!(t.duels(|d, _| d.open_replay(&id, None)));
    assert!(!t.window.has(COVER));
    t.duels(|d, app| d.branch(app));
    assert!(!t.window.has(COVER) && !t.duel().game.as_ref().expect("a what if").header.shared);
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    t.click("duel:setup:deal");
    assert!(!t.window.has(COVER) && !t.duel().game.as_ref().expect("a duel").header.shared);
    for seat in [0, 1] {
        assert_eq!(t.duel().viewers(&t.window.hands.app), [0, 1], "seat {seat}'s hand is open");
    }
    assert_eq!(knowledge(&t), "all");
}

/// The next game of their match is theirs too.
#[test]
fn a_match_of_two_goes_on_as_it_began() {
    let mut t = chosen(Form::Desk, (1920, 1080), 1.0, "Mira");
    t.click("duel:setup:deal");
    let first = rolls(&mut t);
    t.click(COVER);
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Concede(action::Concede { seat: first })], Some(first))));
    t.click("duel:match:next");
    assert!(t.duel().game.as_ref().expect("the next").header.shared && t.window.has(COVER), "{:?}", t.window.said());
}

/// On a tablet between them the other player's cards can lie the other way round, and a finger is told to tap.
#[test]
fn a_tablet_lies_between_them() {
    let mut t = chosen(Form::Desk, (2560, 1600), 2.0, "Mira");
    assert!(!t.window.has("duel:setup:facing:1"), "nobody turns a desk's screen");
    t.key("escape");
    let mut t = Table::tablet();
    t.tap("duel:bar:new");
    t.tap("duel:setup:who:4");
    t.tap("duel:setup:facing:1");
    assert!(t.window.hands.app.settings().duel.facing);
    t.window.hands.app.update_settings(|s| s.duel.opening_roll = false);
    t.tap("duel:setup:deal");
    assert!(t.window.says("Tap when you are the only one here."), "{:?}", t.window.said());
    assert!(t.window.says("Player 1\u{2019}s turn to look."));
}
