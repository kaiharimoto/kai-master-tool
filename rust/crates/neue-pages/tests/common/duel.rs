//! A duel in each of the states the studio puts it in (`NeueStudio.kt`'s `--duel-…`): the same moves by the same calls, over
//! the builder's made-up deck on both sides.

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::ai::combos::{self, Combo, ComboBook};
use neue_core::duel::coach::decisions;
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::dice::sim::ACROSS;
use neue_core::duel::dice::stage::DiceStage;
use neue_core::duel::dice::throw::DiceThrow;
use neue_core::duel::dice::toss::Toss;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::net::{duel_host, duel_mirror};
use neue_core::duel::state::{DuelState, PileKind, ResponseWindow, ZoneKind};
use neue_core::duel::text::notation;
use neue_core::duel::text::spotlight::Mode;
use neue_core::duel::verbs::{self, DuelVerb};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::layout::duel_focus::{self, FocusSlot, Shape};
use neue_pages::desk::Input;
use neue_pages::pages::duel::dice::{ChanceCarry, DiceCarry, die_home, resting};
use neue_pages::pages::duel::duels::{Aim, Drawer, Duels};
use neue_pages::pages::duel::net::Role;
use neue_pages::shell::{App, PageId};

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

/// The deck a shot with combos is played with.
const KEPT: &str = "studio";

/// `studioCombos`: two combos kept with the near seat's deck, by the names of the cards it was dealt.
fn keep_combos(app: &App, d: &Duels) {
    let s = state(d);
    let pool = d.pool(app);
    let named =
        |uids: &[i32]| uids.iter().map(|u| verbs::name_of(&pool, s.card(*u).expect("a card"))).collect::<Vec<_>>();
    let (hand, deck) = (named(&hand(d, 0)), named(&pile(d, 0, PileKind::Deck)));
    let away = deck.into_iter().find(|name| !hand.contains(name)).expect("a card not in the hand");
    let kept = |id: &str, name: &str, needs: Vec<String>, steps: Vec<String>, created| Combo {
        id: id.into(),
        name: name.into(),
        deck_id: Some(KEPT.into()),
        needs,
        steps,
        notes: String::new(),
        created,
    };
    let opening = vec![format!("summon {} to m1", hand[0]), format!("set {} to s2", hand[1]), "end".into()];
    let book = ComboBook {
        version: 1,
        combos: vec![
            kept("c1", "Opening line", hand[..2].to_vec(), opening, 1),
            kept("c2", "Going second, into a full board", vec![away.clone()], vec![format!("summon {away} to m3")], 2),
        ],
    };
    let root = app.folder.clone().expect("a folder");
    let path = format!("duel/{}", combos::path(KEPT));
    root.create_dir(path.rsplit_once('/').expect("a folder's file").0).expect("a folder");
    root.write(&path, book.encode().as_bytes()).expect("written");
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
        if let Some(how) = self.arg("duel-match") {
            super::matched::stand_at(framed, how);
        }
        let Some(mode) = self.arg("duel") else { return };
        framed.app.update_settings(|s| {
            s.ai.enabled = self.arg("ai-off") == Some("false");
            s.duel.two_sided = mode != "one";
            s.duel.knowledge = if self.arg("duel-know") == Some("seat") { "seat" } else { "all" }.into();
            s.duel.facing = self.flag("duel-facing");
            s.duel.coordinates = self.flag("duel-coords");
        });
        if self.arg("duel-records").is_some() {
            tallied(framed);
        }
        let waits = self.reads("Wait");
        framed.app.with(|d: &mut Duels, app| {
            d.clock = moves;
            let mut header = header(app, mode == "solo", self.arg("duel-dice").is_some());
            let kept = self.flag("duel-combos").then(|| KEPT.to_string());
            header.seats[0].deck_id.clone_from(&kept);
            d.start(app, &header);
            // Looked at once its first player has taken the cover off.
            d.covered = false;
            if kept.is_some() {
                keep_combos(app, d);
            }
        });
        framed.app.with(|d: &mut Duels, app| {
            if self.flag("duel-play") {
                play(app, d);
            }
            self.picked(app, d);
            if let Some(how) = self.arg("duel-net") {
                networked(app, d, how);
            }
        });
        // Drawn before what else is asked for is done, as the studio draws it: the log follows a line or two more, and not all.
        settle(framed);
        framed.app.with(|d: &mut Duels, app| {
            self.on_table(app, d);
            if self.flag("duel-cover") {
                d.swap(app);
            }
            self.by_keys(app, d);
            self.typed_in(app, d);
            if let Some(question) = self.arg("duel-shortcut") {
                super::shortcut::stand_at(app, d, question);
            }
            if !waits {
                d.clock = later;
            }
            d.moments(app);
        });
        // Every card glides to its place, and is there by the time the window is looked at.
        settle(framed);
        for frame in 1..=GLIDES / 16 {
            framed.dispatch_at(Input::Tick, 1_000 + frame * 16);
        }
        self.rolled(framed);
        self.tossed(framed);
        if self.flag("duel-setup") || matches!(self.arg("duel-net"), Some("host" | "join")) {
            framed.run(DeskAction::DuelNew);
        }
        if self.arg("open") == Some("duel-ai") {
            framed.app.with(|d: &mut Duels, _| d.drawer = Some(Drawer::Log));
            settle(framed);
            framed.press("duel:combos");
            framed.app.with(|d: &mut Duels, _| d.drawer = None);
        }
        if let Some(player) = self.arg("duel-ai") {
            at_the_table(framed, player);
        }
        if self.arg("duel-replay").is_some() {
            replayed(framed, self.arg("duel-review"));
        }
        if self.flag("duel-search") {
            searched(framed);
        }
        if let Some(how) = self.arg("duel-solve") {
            solved(framed, how == "replay");
        }
        if self.arg("duel-records").is_some() {
            framed.app.go(PageId::Duel, Some("replays".into()));
            framed.dispatch(Input::Tick);
            settle(framed);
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
        let heard = self.arg("duel-heard").map(|h| h.replace('_', " "));
        if self.arg("duel-spot").is_none() && state.is_none() && heard.is_none() {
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
        if state == Some("listening") {
            // The studio has no microphone: the box, how loud it hears and the words so far.
            d.open_spotlight("", Mode::Listening);
            d.spot.open.as_mut().expect("the box").heard = heard;
            d.voice.level = 0.03;
        } else if let Some(heard) = heard {
            d.spot_heard(app, &heard);
        } else if state == Some("answer") {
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

/// `studioNet`: a table of two devices with no network under it.
fn networked(app: &App, d: &mut Duels, how: &str) {
    if how == "guest" {
        return guested(app, d);
    }
    d.net.role = Some(if how == "join" { Role::Guest } else { Role::Host });
    match how {
        "host" => {
            d.net.code = Some("K7Q2-M9XA-3FBCP".into());
            d.net.status = Some("Waiting for someone to join".into());
        }
        "join" => d.net.status = Some("Joining\u{2026}".into()),
        _ => {
            d.net.peer = Some("Robin".into());
            d.net.status = Some("Playing Robin over the network".into());
            let mut game = d.game.clone().expect("a duel");
            let mut state = (*game.state).clone();
            let entry = i32::try_from(game.cursor).expect("a few") - 1;
            state.window = Some(ResponseWindow { opener: 0, responder: 1, entry, what: String::new() });
            state.proposal = None;
            game.state = state.into();
            d.game = Some(game);
            d.net.asked = (how == "asked").then_some(1);
        }
    }
}

/// `studioAiDialog`: "Ai and combos" with Ai on, its seat played by `player`.
fn at_the_table(framed: &mut Framed, player: &str) {
    framed.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = player.into();
    });
    framed.press("duel:bar:table");
    settle(framed);
    let menu = framed.app.menu.as_ref().expect("the table's menu");
    let row = menu.rows.iter().find(|row| row.entry.label == "Ai and combos\u{2026}").expect("its row");
    let name = format!("menu:{}:{}", menu.name, row.key);
    framed.press(&name);
    settle(framed);
}

/// `studioGuest`: the duel as the guest's seat is sent it, its own view and nothing else.
pub fn guested(app: &App, d: &mut Duels) {
    let g = d.game.clone().expect("a duel");
    let sent = duel_host::update(&g, Some(1), 0, g.header.seed, &d.pool(app), None).expect("a view");
    d.net.role = Some(Role::Guest);
    d.net.remote = Some(duel_mirror::game(&sent.view, &g.header).expect("a table"));
    d.net.lines = sent.lines;
    d.net.remote_waiting = Some(1);
    d.net.peer = Some("Robin".into());
    d.net.status = Some("Playing Robin over the network".into());
    d.bottom = 1;
}

/// `--duel-search`: the first turn ended, and the second seat's played by the app's own search.
fn searched(framed: &mut Framed) {
    // The studio turns Ai on for it, whatever else it draws with Ai off.
    framed.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_strength = "fast".into();
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
        s.duel.ai_pace = 0;
    });
    framed.app.with(|d: &mut Duels, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    // Given up where it stands still, and not where a slow machine plays it slowly.
    let far = |framed: &Framed| framed.app.held::<Duels>().and_then(|d| Some(d.game.as_ref()?.cursor));
    let (mut was, mut since) = (far(framed), std::time::Instant::now());
    while framed.app.held::<Duels>().is_some_and(|d| state(d).active == 1 || d.search.busy()) {
        let now = far(framed);
        if now != was {
            (was, since) = (now, std::time::Instant::now());
        }
        assert!(since.elapsed().as_secs() < 120, "the search's turn stands still at {was:?}");
        framed.dispatch(Input::Tick);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
}

/// `studioRecords`: finished duels against two people at several settings, and Ai against itself by its models and decks.
fn tallied(framed: &mut Framed) {
    let root = framed.app.folder.clone().expect("a folder");
    root.create_dir("duel/records").expect("a folder");
    let mut n = 0;
    let mut keep = |kind: &str, rest: String| {
        let text = format!(
            r#"{{"id": "studio-{kind}{n}", "duel": "studio-{kind}{n}", "ended": {}, {rest}}}"#,
            1_760_000_000_000_i64 + n
        );
        root.write(&format!("duel/records/studio-{kind}{n}.json"), text.as_bytes()).expect("written");
        n += 1;
    };
    let won = |winner: Option<i32>| winner.map_or("null".to_string(), |w| w.to_string());
    let mut table = |person: &str, winner: Option<i32>, first: i32, ai: &str, eyes: &str, net: bool| {
        let player = if net { "guest" } else { "person" };
        keep(
            "d",
            format!(
                r#""first": {first}, "firstBy": "roll", "winner": {}, "turns": 7, "net": {net}, "eyes": {eyes}, "ai": {{"moves": 30, {ai}}},
                "seats": [{{"name": "{person}", "deckId": "lab", "deckName": "Paper Comet", "player": "{player}"}},
                    {{"name": "Ai", "deckId": "k9", "deckName": "Tin Harbour", "player": "ai"}}]"#,
                won(winner)
            ),
        );
    };
    for (winner, first) in [(Some(1), 1), (Some(1), 0), (Some(0), 0), (None, 1), (Some(1), 0)] {
        table("Robin", winner, first, r#""knows": "self""#, r#""seat""#, false);
    }
    table("Robin", Some(1), 1, r#""knows": "auto", "peeks": 2"#, r#""all""#, false);
    table("Robin", Some(0), 0, r#""knows": "auto", "peeks": 1"#, r#""all""#, false);
    table("Sam", Some(0), 1, r#""knows": "self""#, "null", true);
    let mut met = |winner: Option<i32>, first: i32, a: (&str, &str), b: (&str, &str)| {
        let seat = |(model, deck): (&str, &str)| {
            format!(r#"{{"name": "{model}", "deckName": "{deck}", "player": "ai", "model": "{model}"}}"#)
        };
        keep(
            "m",
            format!(
                r#""first": {first}, "firstBy": "roll", "winner": {}, "turns": 9, "kind": "ai-vs-ai", "seats": [{}, {}]"#,
                won(winner),
                seat(a),
                seat(b)
            ),
        );
    };
    let (one, two) = (("model-one", "Paper Comet"), ("model-two", "Tin Harbour"));
    met(Some(0), 0, one, two);
    met(Some(1), 1, two, one);
    met(Some(1), 1, one, two);
    met(None, 0, one, two);
    met(Some(0), 0, one, two);
    met(Some(1), 1, one, ("model-one", "Glass Orchard"));
}

/// `studioSolve`: the second seat's first turn solved, and its line opened and stood at its end.
fn solved(framed: &mut Framed, replay: bool) {
    framed.app.with(|d: &mut Duels, app| {
        d.act(app, &[DuelAction::EndTurn], Some(0));
        d.act(app, &[DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 })], Some(1));
        d.bottom = 1;
    });
    framed.run(DeskAction::DuelSolve);
    while framed.app.held::<Duels>().is_some_and(|d| d.solver.running()) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        framed.dispatch(Input::Tick);
    }
    if replay {
        framed.press("duel:solve:play");
        framed.app.with(|d: &mut Duels, _| d.seek(usize::MAX));
    }
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
}

/// When the studio's library was opened: it dates its replays by the wall's clock.
fn shot() -> i64 {
    1_798_029_240_000
}

/// `--duel-replay` and `studioReview`: the duel kept and stood halfway, a note there, and a made-up review of it; or the
/// library over it, with the months before.
fn replayed(framed: &mut Framed, review: Option<&str>) {
    let root = framed.app.folder.clone().expect("a folder");
    for folder in ["duel/replays", "duel/coach"] {
        root.create_dir(folder).expect("a folder");
    }
    let mut game = framed.app.held::<Duels>().and_then(|d| d.game.clone()).expect("a duel");
    let at = game.cursor / 2;
    let taught = review == Some("teach");
    if taught {
        framed.app.update_settings(|s| s.ai.enabled = true);
        for seat in &mut game.header.seats {
            (seat.deck_id, seat.deck_name) = (Some("far".into()), "Tin Harbour".into());
        }
    }
    // The first of the two in the studio's picture, so the later by a millisecond: two of one moment stand in the order the
    // disk lists them, which is each machine's own.
    let text = DuelCodec::encode(&game.record("Studio duel", None, None, shot() + 1)).expect("a record");
    root.write("duel/replays/studio.json", text.as_bytes()).expect("written");
    let keep = |name: &str, played: i64, decisions: &[String]| {
        let text = format!(
            r#"{{"replay": "{name}", "version": "search-v0", "played": {played}, "decisions": [{}]}}"#,
            decisions.join(", ")
        );
        root.write(&format!("duel/coach/{name}.json"), text.as_bytes()).expect("written");
    };
    if review.is_some() {
        keep("studio", 1_790_000_000_000, &made_up(&game, at, taught));
    }
    let library = review == Some("library");
    if library {
        for (k, (n, bad)) in [(9, 2), (14, 4), (22, 4), (18, 2), (25, 2), (31, 2)].into_iter().enumerate() {
            let one = |i: i32| {
                let mark = if i < bad { r#", "mark": "MISTAKE""# } else { "" };
                format!(r#"{{"at": {i}, "seat": 0, "by": "person"{mark}}}"#)
            };
            let played = 1_774_000_000_000 + i64::try_from(k).expect("a few") * 2_629_800_000;
            keep(&format!("old{k}"), played, &(0..n).map(one).collect::<Vec<_>>());
        }
    }
    framed.app.with(|d: &mut Duels, app| {
        d.clock = shot;
        assert!(d.open_replay("studio", Some(at)));
        d.annotate("A trap here would have stopped the whole line");
        if library {
            assert!(d.save_replay(app, "Studio duel"));
        }
    });
    settle(framed);
    for frame in 1..=GLIDES / 16 {
        framed.dispatch_at(Input::Tick, 5_000 + frame * 16);
    }
    if library {
        framed.app.go(PageId::Duel, Some("replays".into()));
        framed.dispatch(Input::Tick);
        settle(framed);
    }
}

/// Every decision of `game` judged, one in two of them marked, and the last before `at` a blunder; those of the far seat Ai's
/// where they are to be `taught`.
fn made_up(game: &DuelGame, at: usize, taught: bool) -> Vec<String> {
    let marks = [("BLUNDER", 38.6), ("", 1.4), ("MISTAKE", 11.2), ("", 1.4), ("INACCURACY", 6.0), ("", 1.4)];
    let decided = decisions::of(game);
    let last = decided.iter().rposition(|d| d.at < at);
    let judged = decided.iter().zip(marks.into_iter().cycle()).enumerate().map(|(k, (d, mark))| {
        let (mark, drop) = if Some(k) == last { ("BLUNDER", 38.6) } else { mark };
        let better = if mark.is_empty() {
            r#""best": "End the turn""#.to_string()
        } else {
            let line = r#"["Battle Phase", "Example Knight attacks directly", "End Phase"]"#;
            format!(r#""best": "Battle Phase", "line": {line}, "mark": "{mark}""#)
        };
        let by = if taught && d.seat == 1 { "ai" } else { "person" };
        let known = if taught { r#""knows": "self", "turn": 1, "phase": "Main 1", "# } else { "" };
        format!(
            r#"{{"at": {}, "seat": {}, "by": "{by}", {known}"played": "End the turn", "drop": {drop}, "worlds": 8, {better}}}"#,
            d.at, d.seat
        )
    });
    judged.collect()
}
