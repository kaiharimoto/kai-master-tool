//! A table of the ladder's own made-up cards, every one of them written, its scripts in the folder as the app keeps them: what
//! a search plays by.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::search::ladder::bench;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;

use super::table::{NAMES, Table};

/// The folder of written effects.
pub fn effects(t: &Table) -> PathBuf {
    t.window.dir.path().join("data").join("effects")
}

/// The bench's first deck against its second, at the first turn's Main Phase 1; `seed` deals it.
pub fn dealt(seed: i64, form: Form, size: (i32, i32), density: f32) -> Table {
    let mut t = Table::bare(form, size, density);
    t.window.hands.app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    std::fs::create_dir_all(effects(&t)).expect("a folder");
    for script in fx_ref::all_scripts() {
        std::fs::write(effects(&t).join(format!("{}.json", script.card)), FxCodec::encode(&script)).expect("written");
    }
    let seat = |i: usize| {
        let deck = &bench::decks()[i];
        SeatSetup { name: NAMES[i].into(), main: deck.main.clone(), extra: deck.extra.clone(), ..SeatSetup::default() }
    };
    let header = DuelHeader { id: "bench".into(), seed, seats: vec![seat(0), seat(1)], ..DuelHeader::default() };
    t.duels(|d, app| d.start(app, &header));
    phase(&mut t, DuelPhase::Main1);
    t
}

pub fn desk(seed: i64) -> Table {
    dealt(seed, Form::Desk, (1920, 1080), 1.0)
}

/// The turn player moves on to a phase.
pub fn phase(t: &mut Table, phase: DuelPhase) {
    if t.state().phase != phase {
        let seat = Some(t.state().active);
        assert!(t.duels(|d, app| d.act(app, &[DuelAction::Phase(action::Phase { phase })], seat)));
    }
}

/// The window ticks, as a thread that found something wakes it, until `done`.
pub fn until(t: &mut Table, what: &str, done: impl Fn(&Table) -> bool) {
    let begun = Instant::now();
    while !done(t) {
        // Long enough for a search on a machine with eight more beside it.
        assert!(begun.elapsed() < Duration::from_mins(10), "{what} never came");
        std::thread::sleep(Duration::from_millis(5));
        t.window.hands.dispatch(Input::Tick);
    }
    t.window.hands.lay_out();
}
