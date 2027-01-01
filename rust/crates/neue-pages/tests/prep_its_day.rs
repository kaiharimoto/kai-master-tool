//! Prep opens on *The day* on the event's own day, until its last round is written down (B1901).

use neue_pages_common as common;

use common::window::Window;
use neue_core::stored::generated::PrepEvent;
use neue_pages::builder::Form;
use neue_pages::prep::{Prep, Tab};
use neue_pages::shell::PageId;

const DAY: i64 = 86_400_000;
/// 30 December 2026, noon.
const EVE: i64 = 1_798_632_000_000;

fn event(date: &str, players: i32) -> PrepEvent {
    let blank: PrepEvent = neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#);
    PrepEvent {
        id: "e".into(),
        name: "Spring Regional".into(),
        date: date.into(),
        tier: 1,
        attendance: players,
        ..blank
    }
}

fn tab(w: &mut Window) -> Tab {
    w.hands.app.with(|prep: &mut Prep, _| prep.tab)
}

#[test]
fn on_its_own_day_an_event_is_opened_on_the_day() {
    for (form, size, density) in [(Form::Desk, (1440, 900), 1.0), (Form::Phone { tall: true }, (1080, 2340), 3.0)] {
        let mut w = Window::bare(form, size, density);
        // Eight players play three rounds.
        w.hands.app.with(|prep: &mut Prep, app| {
            prep.clock = || EVE;
            prep.put_event(app, event("2026-12-31", 8), true, false);
        });
        w.go(PageId::Prep);
        assert_eq!(tab(&mut w), Tab::Plan, "{form:?}: the day before");
        // The app is left open overnight.
        w.go(PageId::Builder);
        w.hands.app.with(|prep: &mut Prep, _| prep.clock = || EVE + DAY);
        w.go(PageId::Prep);
        assert_eq!(tab(&mut w), Tab::Day, "{form:?}");
        // Another tab stays for that visit, whatever happens on it.
        w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Decklist);
        w.settled();
        w.settled();
        assert_eq!(tab(&mut w), Tab::Decklist, "{form:?}");
        w.go(PageId::Builder);
        w.go(PageId::Prep);
        assert_eq!(tab(&mut w), Tab::Day, "{form:?}: opened again");
        // Each round written by its press, until there is none left.
        for round in 1..=3 {
            w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Day);
            w.settled();
            w.hands.app.with(|prep: &mut Prep, _| prep.set_against("Heron"));
            w.settled();
            w.click("prep:round:0");
            w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
            w.go(PageId::Builder);
            w.go(PageId::Prep);
            assert_eq!(tab(&mut w) == Tab::Day, round < 3, "{form:?}: after round {round}");
        }
    }
}

/// The last round begun in the evening is written after midnight, and a large event has a second day: it is the day still. An event nobody
/// wrote a round of is over with its day, and two days later every one is.
#[test]
fn past_midnight_and_on_a_second_day_it_is_the_day_still() {
    // By players and tier, whether a round was written, and the days since: whether it opens on the day.
    for (players, tier, wrote, after, is) in [
        (8, 1, true, 1, true),
        (8, 1, false, 1, false),
        (0, 1, true, 1, true),
        (2_000, 3, false, 1, true),
        (2_000, 3, true, 1, true),
        (8, 1, true, 2, false),
        (2_000, 3, true, 2, false),
    ] {
        let mut w = Window::bare(Form::Phone { tall: true }, (1080, 2340), 3.0);
        w.hands.app.with(|prep: &mut Prep, app| {
            prep.clock = || EVE;
            prep.put_event(app, PrepEvent { tier, ..event("2026-12-30", players) }, true, false);
        });
        w.go(PageId::Prep);
        assert_eq!(tab(&mut w), Tab::Day);
        if wrote {
            w.hands.app.with(|prep: &mut Prep, _| prep.set_against("Heron"));
            w.settled();
            w.click("prep:round:0");
        }
        w.go(PageId::Builder);
        w.hands.app.with(|prep: &mut Prep, _| {
            prep.tab = Tab::Plan;
            prep.clock = if after == 1 { || EVE + DAY } else { || EVE + 2 * DAY };
        });
        w.go(PageId::Prep);
        assert_eq!(
            tab(&mut w) == Tab::Day,
            is,
            "{players} players, tier {tier}, a round written {wrote}, {after} days on"
        );
    }
}
