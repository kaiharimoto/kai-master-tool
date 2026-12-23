//! A duel in each of the states the studio puts it in (`NeueStudio.kt`'s `--duel-…`): the same moves by the same calls, over
//! the builder's made-up deck on both sides.

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::dice::sim::ACROSS;
use neue_core::duel::dice::stage::DiceStage;
use neue_core::duel::dice::throw::DiceThrow;
use neue_core::duel::dice::toss::Toss;
use neue_core::duel::log::{DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::state::{DuelState, PileKind, ZoneKind};
use neue_core::duel::text::notation;
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::duel_focus::{self, FocusSlot, Shape};
use neue_pages::desk::Input;
use neue_pages::pages::duel::dice::{ChanceCarry, DiceCarry, die_home, resting};
use neue_pages::pages::duel::duels::{Aim, Drawer, Duels};
use neue_pages::shell::App;

use super::decks::{DAY, Shot, settle};
use super::frame::Framed;

/// When the moves are made; a shot is looked at then, while the ping among them still stands, or [`later`], once it has gone:
/// as quick as the studio was.
fn moves() -> i64 {
    DAY
}

/// How long the cards are given to come to rest, in milliseconds.
const GLIDES: i64 = 1_600;

/// How many of the studio's frames pass before a throw it makes has set off.
const LATE: i64 = 2;

fn later() -> i64 {
    DAY + 60_000
}

/// The two decks and who has them, with the opening roll before the first turn where it is of the dice.
fn header(app: &App, solo: bool, opening_roll: bool) -> DuelHeader {
    let ids = |cards: &[neue_core::model::card::CardId]| cards.iter().map(|c| c.0).collect::<Vec<i32>>();
    let (main, extra) = (ids(&app.builder.deck.main), ids(&app.builder.deck.extra));
    let seat = |name: &str, empty: bool| SeatSetup {
        name: name.into(),
        main: if empty { Vec::new() } else { main.clone() },
        extra: if empty { Vec::new() } else { extra.clone() },
        ..SeatSetup::default()
    };
    let seeded = |seed: i64| DuelHeader {
        id: "studio".into(),
        seed,
        seats: vec![seat("You", false), seat("Rival", solo)],
        solo,
        opening_roll,
        ..DuelHeader::default()
    };
    // For the choice, a seed whose first round the near seat wins.
    let near_wins = |header: &DuelHeader| {
        let roll = |seat: i32| DuelAction::OpeningRoll(action::OpeningRoll { seat, values: Vec::new(), toss: None });
        let thrown = [0, 1].into_iter().fold(DuelGame::start(header, DAY).expect("a duel"), |game, seat| {
            game.act(&[roll(seat)], Some(seat), DAY, false, None, &[]).expect("a throw").game
        });
        thrown.state.opening.as_ref().and_then(|o| o.winner) == Some(0)
    };
    if opening_roll { (7..400).map(seeded).find(near_wins).expect("a seed") } else { seeded(7) }
}

fn state(d: &Duels) -> DuelState {
    (**d.state().expect("a duel")).clone()
}

fn hand(d: &Duels, seat: i32) -> Vec<i32> {
    state(d).seat(seat).expect("a seat").hand.to_vec()
}

fn pile(d: &Duels, seat: i32, kind: PileKind) -> Vec<i32> {
    state(d).seat(seat).expect("a seat").pile(kind).to_vec()
}

fn to_pile(uid: i32, kind: PileKind, pos: Option<CardPosition>, how: &str) -> DuelAction {
    DuelAction::Move(action::Move {
        uid,
        to: Place::Pile(action::Pile { seat: 0, kind, at: None }),
        pos,
        how: Some(how.into()),
        over: false,
    })
}

fn chain(seat: i32, uid: i32, targets: Vec<i32>) -> DuelAction {
    DuelAction::ChainAdd(action::ChainAdd { seat, uid: Some(uid), note: "".into(), targets })
}

fn controlled(d: &Duels, by: i32) -> Option<i32> {
    let s = state(d);
    s.on_field().into_iter().find(|u| s.card(*u).is_some_and(|c| c.controller == by))
}

/// A point of the near seat's side of the table, where the window draws it, dp.
fn on_the_table(d: &Duels, p: V3) -> (f32, f32) {
    let at = DiceStage::new(d.layout.borrow().as_ref().expect("a table")).to_table(0, p);
    (at.x as f32, at.y as f32)
}

/// How a die is turned a little in the hand.
fn in_the_hand() -> Quat {
    Quat { w: 0.93, x: 0.25, y: 0.2, z: 0.18 }.normalized()
}

/// So many of the studio's frames after a throw, a sixtieth of a second each: what is thrown sets off with one, and is as
/// far as the last by the next. Gives the time after them.
fn frames_on(framed: &mut Framed, from: i64, count: i64) -> i64 {
    let last = from + ((count - LATE) * 1_000 + 30) / 60;
    framed.dispatch_at(Input::Tick, from);
    framed.dispatch_at(Input::Tick, last);
    last + 1_000
}

/// `studioDuelMoves`: a turn's worth of moves on both sides, and the other seat asking to move on.
fn play(app: &mut App, d: &mut Duels) {
    d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 })], Some(0));
    for seat in 0..2 {
        if state(d).solo && seat == 1 {
            break;
        }
        d.bottom = seat;
        for uid in hand(d, seat).into_iter().take(3) {
            d.verb(app, uid, DuelVerb::Default, Aim::default());
        }
        if let Some(x) = pile(d, seat, PileKind::Extra).first().copied()
            && d.verb(app, x, DuelVerb::Summon, Aim::default())
            && let Some(m) = hand(d, seat).first().copied()
        {
            d.verb(app, m, DuelVerb::Attach, Aim { host: Some(x), ..Aim::default() });
        }
        let sent: Vec<DuelAction> = pile(d, seat, PileKind::Deck)
            .into_iter()
            .take(2)
            .map(|uid| {
                DuelAction::Move(action::Move {
                    uid,
                    to: Place::Pile(action::Pile { seat, kind: PileKind::Gy, at: None }),
                    pos: None,
                    how: Some("send".into()),
                    over: false,
                })
            })
            .collect();
        d.act(app, &sent, Some(seat));
    }
    d.bottom = 0;
    if let (Some(theirs), Some(mine)) = (controlled(d, 1), controlled(d, 0)) {
        d.act(app, &[chain(1, theirs, vec![mine])], Some(1));
        let wait = action::Ping { seat: 0, kind: action::PING_WAIT.into(), uid: Some(theirs), place: None };
        d.act(app, &[DuelAction::Ping(wait)], Some(0));
    }
    d.act(app, &[DuelAction::Lp(action::Lp { seat: 1, delta: -1500, set: None })], Some(1));
    d.act(app, &[DuelAction::Thinking(action::Thinking { seat: 1, on: true })], Some(1));
    d.act(app, &[DuelAction::Chat(action::Chat { seat: 0, text: "Anything on that?".into() })], Some(0));
    d.run_line(app, "lock Synchro Monsters only from the Extra Deck");
    d.run_line(app, "token sheep atk 0 def 0 def");
    d.bottom = 1;
    d.run_line(app, "bp");
    d.bottom = 0;
}

impl Shot {
    fn flag(&self, name: &str) -> bool {
        self.arg(name) == Some("true")
    }

    /// The duel the shot is of, on the page.
    pub fn duelled(&self, framed: &mut Framed) {
        let Some(mode) = self.arg("duel") else { return };
        framed.app.update_settings(|s| {
            s.duel.two_sided = mode != "one";
            s.duel.knowledge = if self.arg("duel-know") == Some("seat") { "seat" } else { "all" }.into();
            s.duel.facing = self.flag("duel-facing");
            s.duel.coordinates = self.flag("duel-coords");
        });
        let waits = self.reads("Wait");
        framed.app.with(|d: &mut Duels, app| {
            d.clock = moves;
            d.start(app, &header(app, mode == "solo", self.arg("duel-dice").is_some()));
        });
        framed.app.with(|d: &mut Duels, app| {
            if self.flag("duel-play") {
                play(app, d);
            }
            self.picked(app, d);
        });
        // Drawn before what else is asked for is done, as the studio draws it: the log follows a line or two more, and not all.
        settle(framed);
        framed.app.with(|d: &mut Duels, app| {
            self.on_table(app, d);
            self.by_keys(app, d);
            self.typed_in(app, d);
            if let Some(question) = self.arg("duel-shortcut") {
                super::shortcut::stand_at(app, d, question);
            }
            if !waits {
                d.clock = later;
            }
            d.moments();
        });
        // Every card glides to its place, and is there by the time the window is looked at.
        settle(framed);
        for frame in 1..=GLIDES / 16 {
            framed.dispatch_at(Input::Tick, 1_000 + frame * 16);
        }
        self.rolled(framed);
        self.tossed(framed);
        if self.flag("duel-setup") {
            framed.run(DeskAction::DuelNew);
        }
    }

    /// The opening roll's dice (`studioDice`): at rest, in the hand, or thrown by the studio's own two hands.
    fn rolled(&self, framed: &mut Framed) {
        let Some(how) = self.arg("duel-dice") else { return };
        let throw = |at: V3, v: V3, wobble: f64| DiceThrow::from_drag(at, &resting(), v, wobble);
        let near = throw(V3::of(6.5, 7.0, 0.0), V3::of(13.0, -21.0, 0.0), 3.0);
        let far = throw(V3::of(13.0, 7.0, 0.0), V3::of(-9.0, -19.0, 0.0), -2.0);
        let mut time = 1_000 + 2 * GLIDES;
        let mut thrown = |seat: i32, toss: DiceThrow, frames: i64| {
            framed.app.with(|d: &mut Duels, app| d.throw_dice(app, seat, Some(toss)));
            time = frames_on(framed, time, frames);
        };
        match how {
            "held" => framed.app.with(|d: &mut Duels, _| {
                let at = on_the_table(d, V3::of(9.0, 5.5, 0.0));
                let held = resting().iter().map(|q| in_the_hand().times(*q).normalized()).collect();
                d.dice_carry = Some(DiceCarry { seat: 0, at, held });
            }),
            "flying" => {
                thrown(1, far, 240);
                thrown(0, near, self.frames(7.0));
            }
            "settled" => thrown(0, near, 240),
            "over" => thrown(0, throw(V3::of(9.4, 7.0, 0.0), V3::of(0.5, -27.0, 0.0), 1.0), 240),
            "choose" => {
                thrown(0, near, 30);
                thrown(1, far, 260);
            }
            _ => {}
        }
    }

    /// How many frames pass between a throw and the picture: those it is let fly for, and those before any picture.
    fn frames(&self, flown: f32) -> i64 {
        (self.number("duel-dice-frames", flown) + self.number("frames", 90.0)) as i64
    }

    /// The table's own die and coin (`studioChance`).
    fn tossed(&self, framed: &mut Framed) {
        let Some(how) = self.arg("duel-chance") else { return };
        let mut thrown = |seat: i32, coin: bool, toss: Option<Toss>| {
            framed.app.with(|d: &mut Duels, app| d.throw_chance(app, seat, coin, toss));
        };
        let die = |x: f64, y: f64, vx: f64, vy: f64, wobble: f64| {
            Some(Toss::die(V3::of(x, y, 0.0), die_home(), V3::of(vx, vy, 0.0), wobble, ACROSS))
        };
        let coin = |x: f64, y: f64, vx: f64, vy: f64, wobble: f64| {
            Some(Toss::coin(V3::of(x, y, 0.0), Quat::IDENTITY, V3::of(vx, vy, 0.0), wobble, ACROSS))
        };
        match how {
            "far" => {
                thrown(0, false, die(9.0, 7.0, 1.5, -25.0, 3.0));
                thrown(1, true, coin(12.0, 7.0, -1.0, -38.0, -2.0));
            }
            "flying" => thrown(0, true, coin(5.0, 6.5, 8.0, -14.0, 2.0)),
            "home" | "carried" => thrown(0, false, die(5.0, 6.5, 12.0, -16.0, 3.0)),
            _ => {
                thrown(0, false, die(5.0, 6.5, 12.0, -16.0, 3.0));
                thrown(0, true, coin(4.0, 6.5, 10.0, -12.0, -2.0));
                thrown(1, false, None);
                thrown(1, true, None);
            }
        }
        frames_on(framed, 1_000 + 2 * GLIDES, if how == "flying" { self.frames(14.0) } else { 420 });
        if matches!(how, "home" | "carried") {
            framed.app.with(|d: &mut Duels, _| {
                let home = DiceStage::new(d.layout.borrow().as_ref().expect("a table")).home(0).expect("a home").die;
                let at = if how == "home" { home } else { on_the_table(d, V3::of(9.0, 3.0, 0.0)) };
                d.chance_carry = Some(ChanceCarry { seat: 0, coin: false, at, held: in_the_hand() });
            });
        }
    }

    fn on_table(&self, app: &mut App, d: &mut Duels) {
        if let Some(n) = self.arg("duel-chain") {
            let n: usize = n.parse().expect("a number");
            let s = state(d);
            let mut pool: Vec<(i32, i32)> = hand(d, 0).into_iter().map(|u| (0, u)).collect();
            pool.extend(s.on_field().into_iter().filter_map(|u| s.card(u).map(|c| (c.controller, u))));
            for (seat, uid) in pool {
                let links = state(d).chain;
                if links.len() >= n {
                    break;
                }
                if !links.iter().any(|l| l.uid == Some(uid)) {
                    d.act(app, &[chain(seat, uid, Vec::new())], Some(seat));
                }
            }
        }
        if let Some(whose) = self.arg("duel-lp") {
            d.lp_pad = Some(i32::from(whose == "far"));
        }
        d.drawer = match self.arg("duel-drawer") {
            Some("card") => Some(Drawer::Card),
            Some(_) => Some(Drawer::Log),
            None => None,
        };
        if let Some(kind) = self.arg("duel-strip") {
            let kind = match kind {
                "deck" => PileKind::Deck,
                "extra" => PileKind::Extra,
                "banished" => PileKind::Banished,
                _ => PileKind::Gy,
            };
            d.open_pile(0, kind);
        }
        if let Some(how) = self.arg("duel-attack") {
            d.bottom = 0;
            d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Battle })], Some(0));
            let s = state(d);
            let mine = s.on_field().into_iter().find(|u| verbs::can_attack(&s, 0, *u)).expect("one to attack with");
            let stands = |u: i32| match s.place_of(u) {
                Some(Place::Zone(Zone { kind, .. })) => kind != ZoneKind::Spell && kind != ZoneKind::Field,
                _ => false,
            };
            let theirs = s
                .on_field()
                .into_iter()
                .find(|u| s.card(*u).is_some_and(|c| c.controller == 1 && c.face_up()) && stands(*u));
            d.verb(app, mine, DuelVerb::Default, Aim::default());
            if how == "declared" {
                d.attack(app, theirs);
            }
        }
        if self.flag("duel-over") {
            d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1));
        }
        if self.flag("duel-defense") {
            let s = state(d);
            let up = |u: &i32| s.card(*u).is_some_and(|c| c.pos == CardPosition::FaceUpAtk);
            let turned = s.seat(0).expect("a seat").monsters.iter().flatten().copied().find(|u| up(u));
            d.verb(app, turned.expect("one to turn"), DuelVerb::Position, Aim::default());
        }
        if let Some(side) = self.arg("duel-select") {
            let seat = i32::from(side == "far");
            let s = state(d);
            let first = s.seat(seat).expect("a seat").monsters.iter().flatten().copied().next();
            show_verbs(d, first.or_else(|| hand(d, seat).first().copied()).expect("a card"));
        }
    }

    /// The Spotlight with a line in it, an underscore for each space; a few lines made before it.
    fn typed_in(&self, app: &mut App, d: &mut Duels) {
        let state = self.arg("duel-spot-state");
        if self.arg("duel-spot").is_none() && state.is_none() {
            return;
        }
        d.bottom = 0;
        let mut line = self.arg("duel-spot").filter(|l| *l != "true").unwrap_or_default().replace('_', " ");
        if line == "attack" {
            line = Self::attacks(app, d);
        }
        for made in ["draw", "s h1 m3", "bp"] {
            d.remember_line(made);
        }
        if state == Some("answer") {
            d.open_spotlight(if line.is_empty() { "their field" } else { &line }, Mode::Typing);
            d.spot_enter(app, false);
        } else {
            d.open_spotlight(&line, Mode::Typing);
        }
    }

    /// The Battle Phase, and an attack this table can make, in the line's own words.
    fn attacks(app: &mut App, d: &mut Duels) -> String {
        d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Battle })], Some(0));
        let s = state(d);
        let secret = d.game.as_ref().expect("a duel").header.seed;
        let mine = s.on_field().into_iter().find(|u| verbs::can_attack(&s, 0, *u)).expect("one to attack with");
        let theirs = s.on_field().into_iter().find(|u| {
            let monster = |z: Zone| matches!(z.kind, ZoneKind::Monster | ZoneKind::Emz);
            s.card(*u).is_some_and(|c| c.controller == 1 && c.face_up())
                && matches!(s.place_of(*u), Some(Place::Zone(z)) if monster(z))
        });
        let at = |u: i32| notation::coord_of(&s, u, 0, secret).expect("a place");
        format!("a {} {}", at(mine), theirs.map_or("direct".into(), at))
    }

    fn picked(&self, app: &mut App, d: &mut Duels) {
        let order = self.arg("duel-order");
        if !self.flag("duel-multi") && order.is_none() {
            return;
        }
        d.bottom = 0;
        let up = Some(CardPosition::FaceUpAtk);
        let gone: Vec<DuelAction> = pile(d, 0, PileKind::Deck)
            .into_iter()
            .take(2)
            .map(|uid| to_pile(uid, PileKind::Banished, up, "banish"))
            .collect();
        d.act(app, &gone, Some(0));
        let (gy, ban) = (pile(d, 0, PileKind::Gy), pile(d, 0, PileKind::Banished));
        for uid in [gy.first(), ban.first(), gy.get(1), ban.get(1)].into_iter().flatten() {
            d.toggle_select(*uid);
        }
        let Some(to) = order else {
            d.open_pile(0, PileKind::Banished);
            return;
        };
        let three = [gy.first().copied(), ban.first().copied(), hand(d, 0).first().copied()];
        d.clear_selection();
        for uid in three.into_iter().flatten() {
            d.toggle_select(uid);
        }
        d.verb_all(app, if to == "bottom" { DuelVerb::DeckBottom } else { DuelVerb::DeckTop }, None);
        d.order_move(1, None);
    }

    fn by_keys(&self, app: &mut App, d: &mut Duels) {
        if let Some(link) = self.arg("duel-chain-focus") {
            d.bottom = 0;
            for uid in [hand(d, 0).first().copied(), controlled(d, 0)].into_iter().flatten() {
                d.act(app, &[chain(0, uid, Vec::new())], Some(0));
            }
            let n = state(d).chain.len();
            let link = link.parse::<usize>().map_or(n - 1, |l| (l - 1).min(n - 1));
            d.focus_on(app, Some(FocusSlot::Link(i32::try_from(link).expect("a few links"))));
            if self.flag("duel-chain-menu") {
                (d.chain_menu, d.chain_cursor) = (Some(link), 0);
            }
        }
        if let Some(at) = self.arg("duel-focus") {
            let s = state(d);
            let shape = Shape { two_sided: app.settings().duel.two_sided, ..Shape::default() };
            let cells = duel_focus::cells(&s, d.bottom, &shape).expect("cells");
            let slot = cells.iter().map(|c| c.slot).find(|slot| duel_focus::label(*slot, d.bottom) == at);
            d.focus_on(app, Some(slot.expect("a place of that name")));
            if self.flag("duel-focus-menu") {
                let uid = d.focus_uid(app).expect("a card there");
                show_verbs(d, uid);
                d.verb_cursor = Some(1);
            }
        }
    }
}

fn show_verbs(d: &mut Duels, uid: i32) {
    d.inspected = Some(uid);
    d.selection = vec![uid];
    d.show_verbs(true);
}
