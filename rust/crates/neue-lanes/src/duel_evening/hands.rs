//! `HandsEvening` (`DuelEveningTest.kt`): what a person does at a table that the app's players do not. Any row of the verbs on
//! any card in reach, by either seat, with the moves of no card between them; each move undone and made again, and all of them
//! at the end. The replay of it is stepped both ways, cut and branched, and its record read back. Then a match of three, the
//! two Decks sided between the games.

use std::rc::Rc;

use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Pile, Place};
use neue_core::duel::battle::DuelBattle;
use neue_core::duel::effects::fx_engine::{Chooser, Decision};
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord, SeatSetup};
use neue_core::duel::lounge::lounge_match;
use neue_core::duel::record::duel_results;
use neue_core::duel::replay::replays::{self, ReplayUnit};
use neue_core::duel::search::deciders;
use neue_core::duel::state::{DuelState, PileKind, UNTIL_TURN, ZoneKind};
use neue_core::duel::verbs::{self, CardKind, DuelVerb, With};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;

use super::{Dice, Heard, decks, hear, int, lost, told};

struct First;

impl Chooser for First {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        deciders::first(d)
    }
}

const PHASES: [DuelPhase; 6] =
    [DuelPhase::Draw, DuelPhase::Standby, DuelPhase::Main1, DuelPhase::Battle, DuelPhase::Main2, DuelPhase::End];

struct Hands<'a> {
    kit: &'a GoldfishKit,
    dice: Dice,
    heard: Heard,
}

/// `CardKind.name`.
fn kind_name(kind: CardKind) -> &'static str {
    match kind {
        CardKind::Monster => "MONSTER",
        CardKind::ExtraMonster => "EXTRA_MONSTER",
        CardKind::Spell => "SPELL",
        CardKind::FieldSpell => "FIELD_SPELL",
        CardKind::Trap => "TRAP",
        CardKind::Token => "TOKEN",
    }
}

/// The cards within reach of a seat, those in its hand first, then as they lie.
fn reached(s: &DuelState, seat: i32) -> Vec<i32> {
    let mine = s.seat(seat).expect("a seat");
    let mut out: Vec<i32> =
        [&mine.hand, &mine.gy, &mine.banished, &mine.extra].into_iter().flat_map(|p| p.iter().copied()).collect();
    out.extend(mine.deck.iter().take(2));
    let field = s.seats.iter().flat_map(|x| x.monsters.iter().chain(x.spells.iter()).flatten().chain(x.field.iter()));
    let field: Vec<i32> = field.chain(s.emz.iter().flatten()).copied().collect();
    out.extend(field.iter().filter_map(|u| s.card(*u)).flat_map(|c| c.under.iter().copied()));
    out.extend(field);
    out
}

impl Hands<'_> {
    fn pick<T: Clone>(&mut self, all: &[T]) -> Option<T> {
        if all.is_empty() { None } else { Some(all[self.dice.below(all.len())].clone()) }
    }

    /// A move of no card: the phases, the turn, the chain, and what a hand does beside.
    fn beside(&mut self, game: &DuelGame, seat: i32) -> Vec<DuelAction> {
        let (s, other) = (&game.state, 1 - seat);
        match self.dice.below(20) {
            0 | 1 => Self::phase(PHASES[self.dice.below(6)]),
            2 => vec![DuelAction::EndTurn],
            3 => vec![DuelAction::Draw(action::Draw { seat, n: 1 + int(self.dice.below(2)) })],
            4 => vec![DuelAction::Shuffle(action::Shuffle {
                seat,
                pile: if self.dice.below(2) == 0 { PileKind::Deck } else { PileKind::Hand },
                salt: 0,
            })],
            5 => vec![DuelAction::Lp(action::Lp { seat: other, delta: -100 * int(self.dice.below(9)), set: None })],
            6 => vec![DuelAction::Lp(action::Lp { seat, delta: 0, set: Some(500 + 100 * int(self.dice.below(40))) })],
            7 => {
                let free = verbs::nearest_free(s, seat, ZoneKind::Monster, false).expect("a table that stands");
                let name = "Example Token".to_string();
                let token = |to| action::Token {
                    seat,
                    to,
                    pos: CardPosition::FaceUpDef,
                    code: 0,
                    name,
                    atk: Some(300),
                    def: None,
                    uid: None,
                };
                free.map(|to| vec![DuelAction::Token(token(to))]).unwrap_or_default()
            }
            8 => vec![DuelAction::Lock(action::Lock {
                seat,
                text: "no Special Summons".to_string(),
                until: UNTIL_TURN.to_string(),
                id: None,
            })],
            9 => verbs::negate(s, seat, 1 + int(self.dice.below(3)), &self.kit.catalog).actions,
            10 => verbs::resolve(s, &self.kit.catalog, self.dice.below(4) == 0),
            11 => verbs::resolve_all(s, &self.kit.catalog).expect("a table that stands"),
            12 => vec![DuelAction::Coin(Box::new(action::Coin { seat, heads: true, toss: None }))],
            13 => vec![DuelAction::Dice(Box::new(action::Dice { seat, value: 1, toss: None }))],
            14 => {
                let phase = if self.dice.below(3) == 0 { None } else { Some(PHASES[self.dice.below(6)]) };
                vec![DuelAction::Propose(action::Propose { seat: 1 - s.active, phase, end: phase.is_none() })]
            }
            15 => vec![DuelAction::Decline(action::Decline { seat })],
            16 => {
                let o = DuelBattle::owed(game, &self.kit.catalog);
                o.map_or_else(|| Self::phase(DuelPhase::Battle), |o| DuelBattle::actions(s, &o))
            }
            17 => vec![DuelAction::Pick(action::Pick {
                seat,
                to: Pile { seat, kind: PileKind::Gy, at: None },
                from: Some(Pile { seat, kind: PileKind::Hand, at: None }),
                among: Vec::new(),
                n: 1,
                pos: None,
                how: None,
                salt: 0,
            })],
            18 => vec![DuelAction::Stow(action::Stow { seat, coin: None })],
            _ => s.locks.first().map(|l| DuelAction::Unlock(action::Unlock { id: l.id })).into_iter().collect(),
        }
    }

    fn phase(phase: DuelPhase) -> Vec<DuelAction> {
        vec![DuelAction::Phase(action::Phase { phase })]
    }

    /// A row of a card's verbs pressed: what it comes to, or why not.
    fn row(&mut self, s: &Rc<DuelState>, seat: i32) -> Option<(DuelVerb, Vec<DuelAction>)> {
        if s.phase == DuelPhase::Battle && self.dice.below(3) == 0 {
            return self.attack(s, seat);
        }
        let hand = s.seat(seat).expect("a seat").hand.clone();
        let from = if self.dice.below(2) == 0 && !hand.is_empty() { hand.to_vec() } else { reached(s, seat) };
        let uid = self.pick(&from)?;
        let rows = verbs::offered(s, seat, uid, &self.kit.catalog, None);
        let verb = if self.dice.below(3) == 0 { self.pick(DuelVerb::ENTRIES) } else { self.pick(&rows) }?;
        let free = verbs::zone_kind(s, seat, uid, verb, &self.kit.catalog)
            .map(|k| s.free_zones(seat, k).expect("a table that stands"))
            .unwrap_or_default();
        let zone = if self.dice.below(3) == 0 { self.pick(&free) } else { None };
        let field: Vec<i32> =
            s.seats.iter().flat_map(|x| x.monsters.iter().flatten().copied()).filter(|u| *u != uid).collect();
        let needs = matches!(verb, DuelVerb::Attach | DuelVerb::Attack | DuelVerb::Default);
        let host = if needs { self.pick(&field) } else { None };
        let direct = verb == DuelVerb::Attack && host.is_none();
        let with = With { zone, host, direct, ..With::default() };
        self.made(s, seat, uid, verb, &with)
    }

    fn made(
        &self,
        s: &Rc<DuelState>,
        seat: i32,
        uid: i32,
        verb: DuelVerb,
        with: &With,
    ) -> Option<(DuelVerb, Vec<DuelAction>)> {
        let made =
            verbs::actions(s, seat, uid, verb, &self.kit.catalog, with, &mut First).expect("a table that stands");
        let Some(why) = &made.problem else { return Some((verb, made.actions)) };
        let kind = verbs::kind_of(s.card(uid).expect("in reach"), &self.kit.catalog);
        let place = match s.place_of(uid) {
            Some(Place::Zone(z)) => z.kind.serial_name(),
            Some(Place::Pile(p)) => p.kind.serial_name(),
            _ => "UNDER",
        };
        hear(&self.heard, format!("{} of a {} in {place}: {why}", verb.serial_name(), kind_name(kind)));
        None
    }

    /// One of the seat's monsters sent at one of the other's, or at the other player.
    fn attack(&mut self, s: &Rc<DuelState>, seat: i32) -> Option<(DuelVerb, Vec<DuelAction>)> {
        let monsters = |of: i32| s.seat(of).expect("a seat").monsters.iter().flatten().copied().collect::<Vec<i32>>();
        let (mine, theirs) = (monsters(seat), monsters(1 - seat));
        let uid = self.pick(&mine)?;
        let host = self.pick(&theirs);
        let with = With { host, direct: host.is_none(), ..With::default() };
        self.made(s, seat, uid, DuelVerb::Attack, &with)
    }

    /// A duel by hand: how many moves were made of it, and where it stands.
    fn played(&mut self, header: &DuelHeader, steps: usize) -> DuelGame {
        let mut game = DuelGame::start(header, 0).expect("a duel dealt");
        let mut stood = vec![told(&game.state)];
        for _ in 0..steps {
            let s = game.state.clone();
            let seat = if header.solo || self.dice.below(5) > 0 { s.active } else { 1 - s.active };
            let (name, actions) = if self.dice.below(4) == 0 {
                ("BESIDE".to_string(), self.beside(&game, seat))
            } else {
                let Some((verb, actions)) = self.row(&s, seat) else { continue };
                (verb.serial_name().to_string(), actions)
            };
            if actions.is_empty() {
                continue;
            }
            let made = game.act(&actions, Some(seat), 0, false, None, &[]).expect("a table that stands");
            if let Some(why) = made.problem {
                if name != "BESIDE" {
                    hear(&self.heard, format!("{name} made and refused: {why}"));
                }
                continue;
            }
            let after = told(&made.game.state);
            let gone = lost(&made.game.state);
            if !gone.is_empty() {
                hear(&self.heard, format!("{name} lost {gone:?}"));
            }
            let back = made.game.undo().expect("a table that stands");
            if Some(&told(&back.state)) != stood.last() {
                hear(&self.heard, format!("{name} undone leaves another table"));
            }
            let again = back.redo().expect("a table that stands");
            if told(&again.state) != after {
                hear(&self.heard, format!("{name} made again comes to another table"));
            }
            game = again;
            stood.push(after);
        }
        self.unwound(&game, &stood);
        game
    }

    /// Undone to the start and forward again, a move at a time.
    fn unwound(&mut self, game: &DuelGame, stood: &[String]) {
        let mut g = game.clone();
        for at in stood.iter().rev().skip(1) {
            g = g.undo().expect("a table that stands");
            if told(&g.state) != *at {
                return hear(&self.heard, "undone to the start by another way".to_string());
            }
        }
        if g.can_undo() {
            hear(&self.heard, "more to undo than was done".to_string());
        }
        for at in stood.iter().skip(1) {
            g = g.redo().expect("a table that stands");
            if told(&g.state) != *at {
                return hear(&self.heard, "forward again by another way".to_string());
            }
        }
    }

    /// The replay opened, stepped both ways by each unit, a gesture cut from it, and a branch taken and played on: what the
    /// cut left.
    fn replayed(&mut self, game: &DuelGame) -> String {
        let text = DuelCodec::encode(&game.record("Example", None, None, 0)).expect("a record");
        let r: DuelRecord = DuelCodec::decode(&text).expect("the record");
        let line = replays::timeline(&r);
        let at = |k: usize| told(&line.at(int(k)).expect("a table that stands").0);
        let end = r.entries.len();
        if at(end) != told(&game.state) {
            hear(&self.heard, "the replay ends at another table".to_string());
        }
        for (unit, name) in [(ReplayUnit::Group, "gesture"), (ReplayUnit::Phase, "phase"), (ReplayUnit::Turn, "turn")] {
            let mut on = vec![0];
            while on[on.len() - 1] < end {
                let next = replays::next(&r.entries, on[on.len() - 1], unit);
                if next <= on[on.len() - 1] {
                    hear(&self.heard, format!("stuck on the way forward by {name}"));
                    break;
                }
                on.push(next);
            }
            let mut back = vec![end];
            while back[back.len() - 1] > 0 {
                let before = replays::previous(&r.entries, back[back.len() - 1], unit);
                if before >= back[back.len() - 1] {
                    hear(&self.heard, format!("stuck on the way back by {name}"));
                    break;
                }
                back.push(before);
            }
            back.reverse();
            if unit == ReplayUnit::Group && on != back {
                hear(&self.heard, "a gesture forward is not a gesture back".to_string());
            }
        }
        let i = game.floor + self.dice.below((end - game.floor).max(1));
        let cut = replays::delete_group(&r, i).expect("a table that stands");
        let refused = replays::refused(&cut).expect("a table that stands").len();
        let stands = DuelGame::of(&cut).expect("a table that stands");
        let gone = lost(&stands.state);
        if !gone.is_empty() {
            hear(&self.heard, format!("a cut lost {gone:?}"));
        }
        if DuelCodec::encode(&cut)
            .ok()
            .and_then(|t| DuelCodec::decode(&t))
            .is_none_or(|c| c.entries.len() != cut.entries.len())
        {
            hear(&self.heard, format!("a cut with {refused} refused does not read back"));
        }
        let branch = replays::branch(&r, int(i)).expect("a table that stands");
        if told(&branch.state) != at(i) {
            hear(&self.heard, "a branch from another table".to_string());
        }
        let seat = branch.state.active;
        let on =
            branch.act(&[DuelAction::Lp(action::Lp { seat, delta: -100, set: None })], Some(seat), 0, false, None, &[]);
        if on.expect("a table that stands").problem.is_some() {
            hear(&self.heard, "a branch that cannot be played on".to_string());
        }
        format!("{i} cut, {} left, {refused} refused", cut.entries.len())
    }

    /// A game given up or drawn, and its record read back: who won.
    fn recorded(&mut self, game: &DuelGame) -> (Option<i32>, i32) {
        let loser = int(self.dice.below(3));
        let g = if duel_results::ending(&game.state).is_some() || loser == 2 {
            game.clone()
        } else {
            let gives = [DuelAction::Concede(action::Concede { seat: loser })];
            game.act(&gives, Some(loser), 0, false, None, &[]).expect("a table that stands").game
        };
        let r = duel_results::of(&g, 9, "r", false, Some((None, duel_results::LIMIT)), None).expect("an ending given");
        let text = duel_results::encode(&r);
        match duel_results::decode(&text) {
            Some(read) if duel_results::encode(&read) == text => {}
            _ => hear(&self.heard, "a record that does not read back".to_string()),
        }
        (r.winner, duel_results::first_seat(&g.header, &g.state))
    }

    /// Some cards of the Main Deck for as many of the Side Deck's that may stand there.
    fn sided(&mut self, d: &Deck) -> Deck {
        let mut d = d.clone();
        for _ in 0..self.dice.below(5) {
            let (out, into) = (self.dice.below(d.main.len()), self.dice.below(d.side.len()));
            if !self.extra(d.side[into]) {
                std::mem::swap(&mut d.main[out], &mut d.side[into]);
            }
        }
        d
    }

    fn extra(&self, id: CardId) -> bool {
        self.kit.facts.get(id.0).is_some_and(|f| f.extra_deck())
    }

    fn series(&mut self, n: i32, registered: &[Deck]) -> String {
        let names = ["Seat 1", "Seat 2"].map(str::to_string);
        let mut score = lounge_match::start(3);
        let (mut decks, mut first, mut said) = (registered.to_vec(), 0, Vec::new());
        while !score.over() && score.games < 6 {
            let header = header(
                &format!("hands-{n}-{}", score.games),
                i64::from(n) * 31 + i64::from(score.games),
                &decks,
                first,
                false,
            );
            let game = self.played(&header, 40);
            let (winner, went) = self.recorded(&game);
            if went != first {
                hear(&self.heard, "another seat went first than was chosen".to_string());
            }
            score = lounge_match::after(&score, winner, went);
            said.push(lounge_match::words(&score, &names));
            if score.siding {
                for (seat, kept) in (0..).zip(registered) {
                    let at = usize::try_from(seat).expect("a seat");
                    decks[at] = self.sided(&decks[at].clone());
                    if let Some(why) = lounge_match::check(kept, &decks[at], &|id| Some(self.extra(id))) {
                        hear(&self.heard, format!("sided and refused: {why}"));
                    }
                    let chosen = if self.dice.below(3) == 0 { None } else { Some(self.dice.below(2) == 0) };
                    score = lounge_match::sided(&score, seat, chosen);
                }
                if !lounge_match::ready(&score) {
                    hear(&self.heard, "both sided and not ready".to_string());
                }
                first = lounge_match::first_next(&score);
            }
        }
        said.join(" / ")
    }
}

fn header(id: &str, seed: i64, decks: &[Deck], first: i32, solo: bool) -> DuelHeader {
    let codes = |ids: &[CardId]| ids.iter().map(|c| c.0).collect::<Vec<i32>>();
    let seat = |(i, d): (i32, &Deck)| SeatSetup {
        name: format!("Seat {}", i + 1),
        main: codes(&d.main),
        extra: codes(&d.extra),
        ..SeatSetup::default()
    };
    DuelHeader {
        id: id.to_string(),
        seed,
        seats: (0..).zip(decks).map(seat).collect(),
        first,
        solo,
        ..DuelHeader::default()
    }
}

/// A duel by hand and a match of three, in a line.
///
/// # Panics
///
/// Where a table does not stand.
#[must_use]
pub fn line(n: i32) -> String {
    let kit = neue_core::duel::search::ladder::bench::kit();
    let mut dice = Dice(u64::from(n.unsigned_abs()) * 77_003);
    let dealt = decks(&mut dice, &|c| kit.facts.get(c).is_some_and(|f| f.extra_deck()));
    let sides = decks(&mut dice, &|c| kit.facts.get(c).is_some_and(|f| f.extra_deck()));
    let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<CardId>>();
    let registered: Vec<Deck> = dealt
        .iter()
        .zip(&sides)
        .map(|(d, s)| Deck { main: ids(&d.0), extra: ids(&d.1), side: ids(&s.0[..15]) })
        .collect();
    let heard = Heard::default();
    let mut hands = Hands { kit: &kit, dice, heard: heard.clone() };
    let one = header(&format!("hands-{n}"), i64::from(n) * 101, &registered, n.rem_euclid(2), n % 5 == 0);
    let game = hands.played(&one, 160);
    let replay = hands.replayed(&game);
    hands.recorded(&game);
    let print = DuelCodec::print(&game.record("", None, None, 0));
    let said = hands.series(n, &registered);
    let faults = heard.borrow().join(";; ");
    format!("{n}|{} {} {print}|{replay}|{said}| {faults}", game.cursor, game.state.turn)
}
