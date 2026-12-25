//! An evening's duel played again at a room's table (`RoomTable`), a move at a time, each seat naming its cards as its own
//! screen has them. Now and then a move is taken back and made again, and a player or a watcher joins again in the middle.
//! The table comes to the same cards; nobody is sent a card they may not see; and whoever joins again reads the same log.

use neue_core::duel::action::{Answer, DuelAction, Note, Place};
use neue_core::duel::log::{DuelGame, DuelRecord};
use neue_core::duel::lounge::room_table::{RoomTable, Viewer};
use neue_core::duel::net::duel_mirror;
use neue_core::duel::net::duel_wire::Intent;
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::{CardInst, DuelState, PileKind};
use neue_core::duel::verbs::{DuelCatalog, name_of};
use neue_core::duel::view::{DuelSight, DuelView};

use super::{Dice, Heard, hear, int, told};

struct Screen {
    viewer: Viewer,
    /// What was sent, a line an entry.
    lines: Vec<String>,
    game: DuelGame,
}

struct Room<'a> {
    table: RoomTable,
    /// The same moves made by nobody's screen.
    plain: DuelGame,
    screens: Vec<Screen>,
    catalog: &'a dyn DuelCatalog,
    /// Every card's name at this table.
    names: Vec<String>,
    dice: Dice,
    heard: Heard,
    backs: usize,
    joins: usize,
}

/// A card as `seat`'s screen names it.
fn named(s: &DuelState, seat: i32, secret: i64, uid: i32) -> i32 {
    if DuelSight::sees(s, uid, Some(seat)) {
        return uid;
    }
    if let Some(Place::Pile(p)) = s.place_of(uid)
        && p.kind == PileKind::Deck
        && let Some(at) = s.seat(p.seat).ok().and_then(|x| x.deck.iter().position(|u| *u == uid))
    {
        return duel_mirror::deck_ref(p.seat, int(at));
    }
    DuelView::veil(secret, uid, s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, n)| *n))
}

/// A move with its cards as `seat`'s screen names them.
fn as_seen(s: &DuelState, seat: i32, secret: i64, a: &DuelAction) -> DuelAction {
    let name = |u: i32| named(s, seat, secret, u);
    let names = |all: &[i32]| all.iter().map(|u| name(*u)).collect::<Vec<i32>>();
    let mut a = a.clone();
    match &mut a {
        DuelAction::Move(m) => {
            m.uid = name(m.uid);
            if let Place::Under(u) = &mut m.to {
                u.host = name(u.host);
            }
        }
        DuelAction::Position(p) => p.uid = name(p.uid),
        DuelAction::Counter(c) => c.uid = name(c.uid),
        DuelAction::Keep(k) => k.uid = name(k.uid),
        DuelAction::ChainAdd(c) => {
            c.uid = c.uid.map(name);
            c.targets = names(&c.targets);
        }
        DuelAction::Target(t) => {
            t.from = t.from.map(name);
            t.to = names(&t.to);
        }
        DuelAction::Reveal(r) => r.uids = names(&r.uids),
        DuelAction::Attack(x) => {
            x.attacker = name(x.attacker);
            x.target = x.target.map(name);
        }
        DuelAction::Pick(p) => p.among = names(&p.among),
        _ => {}
    }
    a
}

/// Whose hand makes a move at a room's table: the engine makes the other player's part of an effect with the mover's own.
fn hand(seat: i32, a: &DuelAction) -> i32 {
    match a {
        DuelAction::Draw(x) => x.seat,
        DuelAction::Shuffle(x) => x.seat,
        DuelAction::Token(x) => x.seat,
        DuelAction::ChainAdd(x) => x.seat,
        DuelAction::Target(x) => x.seat,
        DuelAction::Reveal(x) => x.seat,
        DuelAction::Answer(x) => x.seat,
        _ => seat,
    }
}

/// Whether a line says a name, and not one that only begins with it.
fn says(text: &str, name: &str) -> bool {
    text.match_indices(name).any(|(i, _)| !text[i + name.len()..].starts_with(char::is_alphabetic))
}

fn kind(a: &DuelAction) -> String {
    format!("{a:?}").split('(').next().unwrap_or_default().to_string()
}

impl Room<'_> {
    fn intent(&mut self, seat: i32, a: &DuelAction) -> Option<String> {
        let mut w = Intent::new(0, vec![as_seen(&self.table.game.state, seat, self.table.secret(), a)], false);
        w.seen = Some(int(self.table.game.cursor));
        let by = Provenance::default();
        let made = self.table.intent(seat, &w, 0, &by, Some(self.catalog)).expect("a table that stands");
        if made.refused.is_none() {
            self.table = made.table;
        }
        made.refused
    }

    fn plainly(&mut self, seat: Option<i32>, a: &DuelAction) {
        let made = self.plain.act(std::slice::from_ref(a), seat, 0, false, None, &[]).expect("a table that stands");
        if let Some(why) = made.problem {
            hear(&self.heard, format!("room: not a move at all, {}: {why}", kind(a)));
        }
        self.plain = made.game;
    }

    /// One move of the evening, by its player.
    fn step(&mut self, seat: Option<i32>, a: &DuelAction) {
        let Some(seat) = seat else {
            let made =
                self.table.game.act(std::slice::from_ref(a), None, 0, false, None, &[]).expect("a table that stands");
            self.table.game = made.game;
            self.plainly(None, a);
            return self.sync();
        };
        let seat = hand(seat, a);
        if let Some(w) = self.table.game.state.window.clone().filter(|w| w.opener == seat && !a.social()) {
            let pass = DuelAction::Answer(Answer { seat: w.responder, respond: false });
            if let Some(why) = self.intent(w.responder, &pass) {
                hear(&self.heard, format!("room: a pass refused: {why}"));
            }
            self.plainly(Some(w.responder), &pass);
            self.sync();
        }
        let before = self.table.game.clone();
        if let Some(why) = self.intent(seat, a) {
            hear(&self.heard, format!("room: {} refused: {why}", kind(a)));
            let made = self
                .table
                .game
                .act(std::slice::from_ref(a), Some(seat), 0, false, None, &[])
                .expect("a table that stands");
            self.table.game = made.game;
        }
        self.plainly(Some(seat), a);
        self.sync();
        if told(&self.table.game.state) != told(&self.plain.state) {
            hear(&self.heard, format!("room: {} came to another table", kind(a)));
        }
        if !DuelGame::is_talk(a) && self.dice.below(12) == 0 {
            self.back(seat, a, &before);
        }
    }

    /// The move just made taken back with the other's word, and made again.
    fn back(&mut self, seat: i32, a: &DuelAction, before: &DuelGame) {
        let after = told(&self.table.game.state);
        let asked = self.table.ask_take_back(seat);
        let made = asked.answer_take_back(1 - seat, true).expect("a table that stands");
        if let Some(why) = made.refused {
            // The deal is nobody's to take back.
            return hear(&self.heard, format!("room: {} not taken back: {why}", kind(a)));
        }
        self.backs += 1;
        self.table = made.table;
        self.sync();
        if told(&self.table.game.state) != told(&before.state) {
            hear(&self.heard, format!("room: {} taken back leaves another table", kind(a)));
        }
        if self.intent(seat, a).is_some() {
            let made = self
                .table
                .game
                .act(std::slice::from_ref(a), Some(seat), 0, false, None, &[])
                .expect("a table that stands");
            self.table.game = made.game;
        }
        self.sync();
        if told(&self.table.game.state) != after {
            hear(&self.heard, format!("room: {} made again comes to another table", kind(a)));
        }
    }

    /// Everyone is sent what is new to them; now and then one of them joins again and is sent it all.
    fn sync(&mut self) {
        for i in 0..self.screens.len() {
            let again = self.dice.below(40) == 0;
            self.send(i, again);
        }
    }

    fn send(&mut self, i: usize, again: bool) {
        let game = self.table.game.clone();
        let from = game.shared_with(&self.screens[i].game);
        let viewer = self.screens[i].viewer;
        let u = self.table.update(viewer, from, self.catalog).expect("a table that stands");
        if usize::try_from(u.cursor) != Ok(game.cursor) || u.lines.len() != game.cursor - from {
            hear(&self.heard, format!("room: {viewer:?} was sent too few lines"));
        }
        for (k, line) in (from..).zip(&u.lines) {
            self.told(viewer, k, &line.text);
        }
        let screen = &mut self.screens[i];
        screen.lines.truncate(from);
        screen.lines.extend(u.lines.into_iter().map(|l| l.text));
        screen.game = game;
        self.seen(viewer, &u.view);
        if again {
            self.joins += 1;
            let whole = self.table.update(viewer, 0, self.catalog).expect("a table that stands");
            if whole.lines.into_iter().map(|l| l.text).collect::<Vec<String>>() != self.screens[i].lines {
                hear(&self.heard, format!("room: {viewer:?} joined again and reads another log"));
            }
        }
    }

    /// A line names no card that lies hidden from who reads it, before the move and after, unless a copy lies open to them or
    /// the move shows it to them.
    fn told(&self, viewer: Viewer, k: usize, text: &str) {
        let Some(eyes) = viewer.sight() else { return };
        for name in self.names.iter().filter(|name| says(text, name)) {
            let game = &self.table.game;
            let tables = [k, k + 1].map(|n| game.state_at(n).expect("a table that stands"));
            let of_name = |c: &CardInst| name_of(self.catalog, c) == *name;
            let open = |s: &DuelState| s.cards.values().any(|c| of_name(c) && DuelSight::sees(s, c.uid, Some(eyes)));
            // A card shown is named to those it is shown to, for that moment.
            let shown = matches!(&game.entries[k].action, DuelAction::Reveal(r) if r.to.is_none_or(|to| to == eyes)
                && r.uids.iter().filter_map(|u| tables[0].card(*u)).any(|c| of_name(c)));
            if !shown && !tables.iter().any(|s| open(s)) {
                hear(&self.heard, format!("room: {viewer:?} was told of {name}: {text}"));
            }
        }
    }

    /// What is sent can be drawn, holds as many cards as the table, and names none its viewer may not see.
    fn seen(&self, viewer: Viewer, v: &DuelView) {
        let s = &self.table.game.state;
        let Ok(mirror) = duel_mirror::state(v, &[]) else {
            return hear(&self.heard, format!("room: {viewer:?} was sent a table that cannot be drawn"));
        };
        if mirror.cards.values().count() != s.cards.values().filter(|c| s.place_of(c.uid).is_some()).count() {
            hear(&self.heard, format!("room: {viewer:?} was sent another number of cards"));
        }
        for c in mirror.cards.values().filter(|c| c.code != 0) {
            if c.uid <= 0
                || !DuelSight::sees(s, c.uid, viewer.sight())
                || s.card(c.uid).is_none_or(|x| x.code != c.code)
            {
                hear(&self.heard, format!("room: {viewer:?} was sent a card it may not see"));
            }
        }
    }
}

/// A note by nobody.
fn talk(text: &str) -> DuelAction {
    DuelAction::Note(Note { text: text.to_string(), seat: None })
}

/// The duel at a room's table: how often a move was taken back and somebody joined again, and the table it came to.
/// And, for the judge, whether its log holds the same moves in the same order: then what holds of one log holds of the other.
pub fn again(record: &DuelRecord, catalog: &dyn DuelCatalog, n: u64, heard: &Heard) -> (String, Option<String>) {
    let table = RoomTable::start(&record.header, 0).expect("a duel dealt");
    let dealt = table.game.clone();
    let viewers = [
        Viewer::Seat(0),
        Viewer::Seat(1),
        Viewer::Watcher { public_only: false },
        Viewer::Watcher { public_only: true },
    ];
    let screens = viewers
        .into_iter()
        .map(|viewer| {
            let u = table.update(viewer, 0, catalog).expect("a table that stands");
            Screen { viewer, lines: u.lines.into_iter().map(|l| l.text).collect(), game: dealt.clone() }
        })
        .collect();
    let mut names: Vec<String> = dealt.state.cards.values().map(|c| name_of(catalog, c)).collect();
    names.sort_unstable();
    names.dedup();
    let mut room = Room {
        table,
        plain: dealt.clone(),
        screens,
        catalog,
        names,
        dice: Dice(n),
        heard: heard.clone(),
        backs: 0,
        joins: 0,
    };
    for e in record.entries.iter().skip(dealt.cursor) {
        room.step(e.seat, &e.action);
    }
    for i in 0..room.screens.len() {
        room.send(i, true);
    }
    // A room signs a note with whoever sent it.
    let made = |a: &DuelAction| if let DuelAction::Note(n) = a { talk(&n.text) } else { a.clone() };
    let moves = |g: &DuelGame| g.played().iter().map(|e| (e.seat, made(&e.action))).collect::<Vec<_>>();
    let (here, there) = (moves(&room.table.game), moves(&room.plain));
    let other = (here != there).then(|| {
        let k = here.iter().zip(&there).position(|(a, b)| a != b).unwrap_or(here.len().min(there.len()));
        format!("rule: a room's log holds {:?} where {:?} was made", here.get(k), there.get(k))
    });
    (format!("{} back {} again {}", room.backs, room.joins, room.table.game.cursor), other)
}
