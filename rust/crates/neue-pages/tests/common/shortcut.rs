//! The table of the samples' written effects (`FxSamples`), and the Shortcut window stood at each question the studio
//! photographs (`studioShortcut`).

use std::rc::Rc;

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::effects::fx_engine::Decision;
use neue_core::duel::effects::fx_samples::{self, uid};
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::shortcuts::Shortcuts;
use neue_core::duel::state::PileKind;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::App;

/// The samples dealt, their effects those the table has; the names of the pool's cards read too.
pub fn dealt(app: &mut App, d: &mut Duels, solo: bool) {
    app.update_settings(|s| s.duel.two_sided = !solo);
    let pool = app.builder.cards.clone();
    let names = move |w: &str| -> Vec<i32> {
        let own = fx_samples::cards();
        let own = own.iter().filter(|c| kotlin::equals_ignore_case(&c.name, kotlin::trim(w))).map(|c| c.id.0);
        pool.by_name(w).map(|c| c.id.0).into_iter().chain(own).collect()
    };
    d.effects.hand(Some(Rc::new(fx_samples::written(Some(Rc::new(names))))));
    d.changed(fx_samples::game(solo, 7));
    d.bottom = 0;
}

/// The cards asked for taken, those of them there are.
pub fn take(d: &mut Duels, uids: &[i32]) {
    let Some(Decision::Cards(q)) = d.choosing().map(|c| c.question.clone()) else { return };
    for at in uids.iter().filter_map(|uid| q.among.iter().position(|u| u == uid)) {
        d.toggle_pick(i32::try_from(at).expect("a few cards"));
    }
}

/// The window at one of the studio's questions.
pub fn stand_at(app: &mut App, d: &mut Duels, shot: &str) {
    dealt(app, d, matches!(shot, "extra" | "order" | "declare"));
    let key = |d: &mut Duels, app: &App, action| {
        assert!(d.choice_key(app, action), "{action:?} does nothing");
    };
    match shot {
        "which" => {
            d.use_shortcut(app, uid::HERALD, None);
        }
        "pick" => {
            d.use_shortcut(app, uid::HERALD, Some("call"));
            d.resolve_by_shortcut(app, false);
            take(d, &[uid::VELL_GY]);
        }
        "pick2" | "place" => {
            d.use_shortcut(app, uid::HERALD, Some("rally"));
            d.resolve_by_shortcut(app, false);
            take(d, &[uid::VELL_HAND, uid::VELL_GY]);
            if shot == "place" {
                d.confirm_choice(app);
                d.choose_position(app, CardPosition::FaceUpDef);
                key(d, app, DeskAction::Shortcut3);
                d.choose_position(app, CardPosition::FaceUpAtk);
                d.stand_on(2);
            }
        }
        "extra" => {
            d.use_shortcut(app, uid::GATE, None);
            key(d, app, DeskAction::ShortcutS3);
        }
        "target" => {
            d.use_shortcut(app, uid::HERALD, Some("sweep"));
            take(d, &[uid::SENTRY]);
            d.open_pile(app, 1, PileKind::Gy);
        }
        "order" => {
            d.use_shortcut(app, uid::TOLL, None);
            key(d, app, DeskAction::ShortcutS3);
            take(d, &uid::ECHO_DECK);
            d.confirm_choice(app);
            key(d, app, DeskAction::ShortcutYes);
            key(d, app, DeskAction::ShortcutYes);
        }
        "declare" => {
            d.use_shortcut(app, uid::OATH, None);
            key(d, app, DeskAction::ShortcutS3);
            d.write_in_choice("Gate");
        }
        other => panic!("no such question: {other}"),
    }
    assert!(d.choosing().is_some(), "{shot}: {:?} {:?}", d.problem, d.unsaid);
}

/// What a card of the samples is called.
pub fn name_of(code: i32) -> String {
    let cards = fx_samples::cards();
    cards.iter().find(|c| c.id.0 == code).map(|c| c.name.clone()).expect("a card of the samples")
}

/// A card laid face-down in a zone, by hand.
pub fn face_down(app: &App, d: &mut Duels, uid: i32, to: Place) {
    let pos = Some(CardPosition::FaceDownDef);
    let set = DuelAction::Move(action::Move { uid, to, pos, how: None, over: false });
    assert!(d.act(app, &[set], Some(1)), "{:?}", d.problem);
}

/// A card given the effects written for another, as if somebody had written them for it.
pub fn written_too(d: &mut Duels, card: i32, like: i32) {
    let mut scripts = fx_samples::scripts();
    let mut copy = scripts.iter().find(|s| s.card == like).expect("written").clone();
    copy.card = card;
    scripts.push(copy);
    let now = (**d.effects.written().expect("the samples' effects")).clone();
    d.effects.hand(Some(Rc::new(Shortcuts { book: Rc::new(ScriptBook::all(&scripts, Rc::new(|code| code))), ..now })));
}

/// The duel in play opened as a replay to watch.
pub fn put_away_and_open(d: &mut Duels, app: &App) {
    let game = d.game.clone().expect("a duel");
    assert!(d.open_game(app, "The one in play", &game));
}

/// Whether each link resolves as it is made, whoever sits there.
pub fn resolves(d: &mut Duels, at_once: bool) {
    let now = (**d.effects.written().expect("the samples' effects")).clone();
    d.effects.hand(Some(Rc::new(Shortcuts { resolve_at_once: Some(at_once), ..now })));
}
