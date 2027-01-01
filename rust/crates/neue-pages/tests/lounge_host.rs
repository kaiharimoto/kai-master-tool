//! The Lounge's rooms (`LoungeServerTest` and `LoungeMatchFlowTest`, without their sockets): who is let in, what is dealt,
//! and what each is sent. Whole duels of random moves are played from two seats before two watchers, and every byte sent is
//! read for a card its reader has not seen.

#![allow(clippy::unwrap_used)]

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{
    Answer, ChainAdd, Chat as Chats, Concede, Draw, DuelAction, GoFirst, Lp, Move, OpeningRoll, Place, Position, Reveal,
};
use neue_core::duel::log::DuelGame;
use neue_core::duel::lounge::lounge_wire::{
    self, AiSeat, AskAi, Check, Close, Create, DeckDelete, DeckGet, DeckInfo, DeckSave, Enter, Hi, Kick, LoungeWire,
    Ready, RoomSet, Said, Say, Side, Siding, Sit, Swap, Table,
};
use neue_core::duel::lounge::rooms::SEEN;
use neue_core::duel::net::duel_wire::{ALWAYS, Intent, Look, SetWindows, TakeBack, Update, Wire};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::view::ViewCard;
use neue_core::model::deck::Deck;
use neue_pages::lounge::host::kept::Keeps;
use neue_pages::lounge::host::{Around, HOST, LoungeHost, Rules, guests};
use neue_parity::hurt::{self, Dice};
use neue_profile::DataRoot;

/// Cards named by their own numbers, so one search finds either; `9…` is an Extra Deck monster.
struct Named;

impl DuelCatalog for Named {
    fn info(&self, code: i32) -> Option<DuelCardInfo> {
        let kind = if code >= 90_000_000 { CardKind::ExtraMonster } else { CardKind::Monster };
        Some(DuelCardInfo::new(&format!("Made up {code}"), kind))
    }
}

fn mixed(n: u64) -> u64 {
    let mut z = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (z ^ (z >> 27)) ^ (z >> 31)
}

/// Another number each time it is asked, as the system's own chance is.
fn chance() -> u64 {
    static ASKED: AtomicU64 = AtomicU64::new(1);
    mixed(ASKED.fetch_add(1, Ordering::SeqCst))
}

struct Lounge {
    host: LoungeHost,
    now: Cell<i64>,
    /// What each connection has heard and nobody read yet; whether it was let go of.
    heard: BTreeMap<u64, Vec<LoungeWire>>,
    shut: HashSet<u64>,
    /// What each came in with, to come back by.
    tokens: BTreeMap<u64, String>,
    legal: bool,
    unread: bool,
    /// Another number for other rules, and how many decks were held to them.
    mark: u64,
    checked: Cell<usize>,
    /// What its rooms are sealed with.
    key: [u8; 32],
    _dir: tempfile::TempDir,
    root: DataRoot,
}

const ASH: u64 = 1;
const MIRA: u64 = 2;
const KIM: u64 = 3;
const LEE: u64 = 4;
const HOST_WINDOW: u64 = 99;

impl Lounge {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = DataRoot::open_at(&dir.path().join("data")).unwrap();
        let host = LoungeHost::new(Some(root.clone()), chance);
        let (heard, shut) = (BTreeMap::new(), HashSet::new());
        Lounge {
            host,
            now: Cell::new(1_700_000_000_000),
            heard,
            shut,
            tokens: BTreeMap::new(),
            legal: false,
            unread: false,
            mark: 0,
            checked: Cell::new(0),
            key: [5; 32],
            _dir: dir,
            root,
        }
    }

    fn with(&mut self, does: impl FnOnce(&mut LoungeHost, &Around<'_>)) {
        let checked = &self.checked;
        let one = |deck: &Deck| -> Vec<String> {
            checked.set(checked.get() + 1);
            deck.main.iter().filter(|id| id.0 == 13).map(|_| "Unlucky is Forbidden".to_string()).collect()
        };
        let rules: Option<Rules<'_>> = self.legal.then_some(("TCG", &one));
        self.now.set(self.now.get() + 1);
        does(
            &mut self.host,
            &Around {
                now: self.now.get(),
                catalog: &Named,
                cards: None,
                rules,
                mark: self.mark,
                marked: &Vec::new,
                ai: None,
            },
        );
        self.host.keep_rooms(self.now.get());
        for (to, wire) in self.host.told() {
            match wire {
                Some(wire) => self.heard.entry(to).or_default().push(wire),
                None => drop(self.shut.insert(to)),
            }
        }
        assert!(self.unread || self.host.unsaid.is_empty(), "{:?}", self.host.unsaid);
    }

    /// Said by a connection, as its browser writes it.
    fn say(&mut self, who: u64, wire: &LoungeWire) {
        let wire = lounge_wire::decode(&lounge_wire::encode(wire).unwrap()).unwrap();
        self.with(|host, around| host.hear(who, wire, around));
    }

    /// Said where kai may be told something of their own.
    fn say_unread(&mut self, who: u64, wire: &LoungeWire) {
        self.unread = true;
        self.say(who, wire);
        self.unread = false;
    }

    /// Time goes by, a tick every five seconds, as the app's clock ticks.
    fn wait(&mut self, seconds: i64) {
        for _ in 0..seconds / 5 {
            self.now.set(self.now.get() + 5_000);
            self.with(LoungeHost::tick);
        }
    }

    fn took(&mut self, who: u64) -> Vec<LoungeWire> {
        self.heard.remove(&who).unwrap_or_default()
    }

    /// The last message of a kind heard, all before it passed over.
    fn last<T>(&mut self, who: u64, of: impl Fn(LoungeWire) -> Option<T>) -> T {
        self.took(who).into_iter().filter_map(of).next_back().expect("it was heard")
    }

    fn refusal(&mut self, who: u64, wire: &LoungeWire) -> String {
        self.took(who);
        self.say(who, wire);
        self.last(who, |w| match w {
            LoungeWire::Refused(r) => Some(r.reason),
            LoungeWire::Table(Table { wire: Wire::Refused(r) }) => Some(r.reason),
            _ => None,
        })
    }

    fn joins(&mut self, who: u64, nick: &str) -> (String, String) {
        self.back(who, nick, None)
    }

    fn back(&mut self, who: u64, nick: &str, token: Option<&str>) -> (String, String) {
        self.say(who, &hi(nick, token));
        let (you, token) =
            self.last(who, |w| if let LoungeWire::Welcome(w) = w { Some((w.you, w.token)) } else { None });
        self.tokens.insert(who, token.clone());
        (you, token)
    }

    fn deck(&mut self, who: u64, text: &str) -> String {
        self.say(
            who,
            &LoungeWire::DeckSave(DeckSave {
                id: None,
                name: "One".into(),
                text: text.into(),
                library: None,
                from: None,
            }),
        );
        self.last(who, |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None })
    }

    fn room(&self) -> String {
        self.host.lounge.rooms[0].id.clone()
    }

    fn game(&self) -> &DuelGame {
        self.host.duel(&self.room()).expect("a duel is on")
    }

    /// Two at the table of a room and two watching, everyone's decks brought.
    fn table(&mut self) -> [String; 2] {
        for (who, nick) in [(ASH, "Ash"), (MIRA, "Mira"), (KIM, "Kim"), (LEE, "Lee")] {
            self.joins(who, nick);
        }
        self.say(ASH, &LoungeWire::Create(Create { name: "Locals".into() }));
        let room = self.room();
        for who in [MIRA, KIM, LEE] {
            self.say(who, &LoungeWire::Enter(Enter { room: Some(room.clone()) }));
        }
        self.say(ASH, &LoungeWire::Sit(Sit { seat: 0, room: None }));
        self.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
        [self.deck(ASH, &deck(1)), self.deck(MIRA, &deck(2))]
    }

    fn deals(&mut self, decks: &[String; 2]) {
        self.say(ASH, &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
        self.say(MIRA, &LoungeWire::Ready(Ready { deck: decks[1].clone() }));
    }

    fn does(&mut self, who: u64, actions: Vec<DuelAction>) {
        self.say(who, &LoungeWire::Table(Table { wire: Wire::Intent(Intent::new(1, actions, false)) }));
    }

    /// Both roll until one wins, who goes first.
    fn opens(&mut self) {
        while self.game().state.opening.as_ref().is_some_and(|o| o.winner.is_none()) {
            for (who, seat) in [(ASH, 0), (MIRA, 1)] {
                self.does(who, vec![DuelAction::OpeningRoll(OpeningRoll { seat, values: vec![], toss: None })]);
            }
        }
        let seat = self.game().state.opening.as_ref().unwrap().winner.unwrap();
        let who = if seat == 0 { ASH } else { MIRA };
        self.does(who, vec![DuelAction::GoFirst(GoFirst { seat, first: true })]);
    }
}

fn hi(nick: &str, token: Option<&str>) -> LoungeWire {
    LoungeWire::Hi(Hi { nick: nick.into(), token: token.map(str::to_string), proto: lounge_wire::PROTO })
}

/// Forty cards, fifteen of the Extra Deck and five of the Side Deck, each once and of its own number.
fn deck(of: i32) -> String {
    let list = |from: i32, n: i32| (0..n).map(|i| (from + of * 1000 + i).to_string()).collect::<Vec<_>>().join("\n");
    format!("#main\n{}\n#extra\n{}\n!side\n{}\n", list(10_000_000, 40), list(90_000_000, 15), list(20_000_000, 5))
}

fn update(wire: LoungeWire) -> Option<Update> {
    if let LoungeWire::Table(Table { wire: Wire::Update(u) }) = wire { Some(u) } else { None }
}

// ---- the duel, and who sees what of it

/// The numbers of the cards a reader may see on the table as it is, by where they lie and nothing else: what is face-up, a
/// seat's own hand, Extra Deck and Set cards. A watcher of a room that is not kept to the public table sees all of it, the
/// Decks' order too: that is the Lounge's own rule (`docs/SECURITY.md`).
fn may_see(game: &DuelGame, reader: Option<i32>, everything: bool) -> HashSet<i32> {
    let s = &game.state;
    if everything {
        return s.cards.values().map(|card| card.code).collect();
    }
    let mut out = HashSet::new();
    let undecided = s.opening.as_ref().is_some_and(|o| o.first.is_none());
    for seat in 0..2 {
        let own = reader == Some(seat);
        let theirs = s.seat(seat).unwrap();
        for kind in [PileKind::Hand, PileKind::Extra, PileKind::Gy, PileKind::Banished] {
            for uid in theirs.pile(kind).iter() {
                let card = s.card(*uid).unwrap();
                let private = matches!(kind, PileKind::Hand | PileKind::Extra);
                if if private { own && !(undecided && kind == PileKind::Hand) } else { own || card.pos.face_up() } {
                    out.insert(card.code);
                }
            }
        }
    }
    let zones = |seat| {
        let t = s.seat(seat).unwrap();
        t.monsters.iter().chain(t.spells.iter()).chain([&t.field]).copied()
    };
    for uid in zones(0).chain(zones(1)).chain(s.emz.iter().copied()).flatten() {
        let card = s.card(uid).unwrap();
        if card.pos.face_up() || reader == Some(card.controller) {
            out.insert(card.code);
        }
    }
    out
}

/// Every card's number in a message: the decks' own, not a veil's.
fn numbers(wire: &LoungeWire) -> HashSet<i32> {
    let text = lounge_wire::encode(wire).unwrap();
    let runs = text.split(|c: char| !c.is_ascii_digit()).filter(|run| {
        run.len() == 8
            && ["1000", "9000", "2000"].iter().any(|of| run.starts_with(of))
            && matches!(&run[4..6], "10" | "20")
    });
    runs.map(|run| run.parse().unwrap()).collect()
}

fn pick<T>(from: &[T], at: u64) -> Option<&T> {
    from.get(usize::try_from(at % u64::try_from(from.len().max(1)).unwrap()).unwrap())
}

/// Something a player might do, by what their browser shows them.
fn something(seat: i32, view: &Update, n: u64) -> DuelAction {
    let mine = &view.view.seats[usize::try_from(seat).unwrap()];
    let index = i32::try_from(n >> 40 & 3).unwrap();
    let hand = |at: u64| pick(&mine.hand, at).map_or(1, |c| c.reference);
    let board: Vec<&ViewCard> = mine.monsters.iter().chain(&mine.spells).flatten().collect();
    let on_board = pick(&board, n >> 8).map_or(1, |c| c.reference);
    let to = |uid, to, pos| DuelAction::Move(Move { uid, to, pos, how: None, over: false });
    let pile = |kind| Place::pile(seat, kind, None);
    match n % 16 {
        0 | 1 => DuelAction::Draw(Draw { seat, n: 1 }),
        2 | 3 => {
            let down = Some(CardPosition::FaceDownDef);
            to(hand(n >> 8), Place::zone(seat, ZoneKind::Monster, index), down)
        }
        4 => to(hand(n >> 8), Place::zone(seat, ZoneKind::Monster, index), Some(CardPosition::FaceUpAtk)),
        5 => to(hand(n >> 8), Place::zone(seat, ZoneKind::Spell, index), Some(CardPosition::FaceDownAtk)),
        6 => to(hand(n >> 8), pile(PileKind::Gy), None),
        7 => to(on_board, pile(PileKind::Gy), None),
        8 => to(on_board, pile(PileKind::Hand), None),
        9 => to(hand(n >> 8), pile(PileKind::Deck), None),
        10 => DuelAction::Position(Position { uid: on_board, pos: CardPosition::FaceUpAtk }),
        11 => DuelAction::Chat(Chats { seat, text: "well played".into() }),
        12 => DuelAction::Lp(Lp { seat, delta: -100, set: None }),
        13 => DuelAction::Answer(Answer { seat, respond: n >> 8 & 1 == 0 }),
        14 => {
            let extra = pick(&mine.extra, n >> 8).map_or(1, |c| c.reference);
            to(extra, Place::zone(seat, ZoneKind::Monster, index), Some(CardPosition::FaceUpAtk))
        }
        _ => DuelAction::EndTurn,
    }
}

/// A table is its own room's: whoever is in the lobby, in another room or has left is sent nothing of its cards, not even as a watcher
/// would be; and whoever comes in is.
#[test]
fn a_table_is_sent_to_its_own_room_alone() {
    let mut l = Lounge::new();
    let decks = l.table();
    let (lobby, elsewhere) = (30, 31);
    l.joins(lobby, "Passer");
    l.joins(elsewhere, "Other");
    l.say(elsewhere, &LoungeWire::Create(Create { name: "Another".into() }));
    l.deals(&decks);
    l.opens();
    l.say(LEE, &LoungeWire::Enter(Enter { room: None }));
    let others = [lobby, elsewhere, LEE];
    // What was sent before Lee left, their own as a watcher.
    l.took(LEE);
    l.does(ASH, vec![life(0, 7000)]);
    l.does(MIRA, vec![DuelAction::Chat(Chats { seat: 1, text: "well played".into() })]);
    assert!(l.took(KIM).into_iter().any(|wire| update(wire).is_some()), "a watcher is");
    for who in others {
        let heard = l.took(who);
        assert!(!heard.iter().any(|wire| matches!(wire, LoungeWire::Table(_))), "{who}: {heard:?}");
        assert!(heard.iter().all(|wire| numbers(wire).is_empty()), "{who}");
    }
    let room = l.host.lounge.rooms.iter().find(|r| r.name == "Locals").expect("the room").id.clone();
    l.say(lobby, &LoungeWire::Enter(Enter { room: Some(room) }));
    assert_eq!(l.last(lobby, update).view.seats[0].lp, 7000);
}

#[test]
fn nobody_is_sent_a_card_they_have_not_seen() {
    let rounds = [(1, false), (2, true), (3, true), (4, true)];
    let played =
        rounds.map(|(round, public_only)| std::thread::spawn(move || a_duel_of_random_moves(round, public_only)));
    let moves: usize = played.map(|round| round.join().unwrap()).iter().sum();
    assert!(moves > 1000, "only {moves} moves were made");
}

/// A duel stirred by `round`, every byte of it read; how many moves were made.
fn a_duel_of_random_moves(round: u64, public_only: bool) -> usize {
    let mut moves = 0;
    let mut l = Lounge::new();
    let decks = l.table();
    l.with(|host, around| host.host_joins(9, "kai", around));
    l.say(9, &LoungeWire::RoomSet(RoomSet { public_only: Some(public_only), ..set(&l.room()) }));
    l.heard.clear();
    let watchers = !public_only;
    let readers = [(ASH, Some(0), false), (MIRA, Some(1), false), (KIM, None, watchers), (LEE, None, watchers)];
    let mut seen: Vec<HashSet<i32>> = vec![HashSet::new(); 4];
    let mut views: BTreeMap<u64, Update> = BTreeMap::new();
    // Who was ever shown a card of the first seat's hand.
    let mut shown = [false; 4];
    // Whoever has been shown a card may be told of it again; nobody else is, in any message.
    let mut read = |l: &mut Lounge, views: &mut BTreeMap<u64, Update>| {
        for (((who, seat, everything), seen), hand) in readers.iter().zip(&mut seen).zip(&mut shown) {
            if let Some(game) = l.host.duel(&l.room()) {
                seen.extend(may_see(game, *seat, *everything));
            }
            for wire in l.took(*who) {
                let more: Vec<i32> = numbers(&wire).difference(seen).copied().collect();
                assert!(more.is_empty(), "{who} was sent {more:?} of {wire:?}");
                if let Some(update) = update(wire) {
                    *hand |= update.view.seats[0].hand.iter().any(|c| c.code.is_some());
                    views.insert(*who, update);
                }
            }
        }
    };
    l.deals(&decks);
    read(&mut l, &mut views);
    l.opens();
    read(&mut l, &mut views);
    for step in 0..600_u64 {
        let n = mixed(round * 10_000 + step);
        let (who, seat) = if (n >> 60).is_multiple_of(4) { (MIRA, 1) } else { (ASH, 0) };
        let (who, seat) = if l.game().state.active == 0 { (who, seat) } else { (3 - who, 1 - seat) };
        let was = l.game().cursor;
        let action = something(seat, &views[&who], n);
        l.does(who, vec![action]);
        moves += usize::from(l.game().cursor != was);
        read(&mut l, &mut views);
        if step % 97 == 0 {
            // A watcher walks out and in, and is sent the whole table again.
            l.say(LEE, &LoungeWire::Enter(Enter { room: None }));
            l.say(LEE, &LoungeWire::Enter(Enter { room: Some(l.room()) }));
            read(&mut l, &mut views);
        }
    }
    assert_eq!(shown, [true, false, watchers, watchers], "and each does see what is theirs to see");
    moves
}

fn set(room: &str) -> RoomSet {
    RoomSet { room: room.into(), ai: None, public_only: None, best_of: None, legal_only: None, ai_strength: None }
}

#[test]
fn a_watcher_moves_nothing_and_a_player_only_what_is_theirs() {
    let mut l = Lounge::new();
    let decks = l.table();
    let draw = |seat| {
        LoungeWire::Table(Table {
            wire: Wire::Intent(Intent::new(1, vec![DuelAction::Draw(Draw { seat, n: 1 })], false)),
        })
    };
    assert!(l.refusal(ASH, &draw(0)).starts_with("No duel is on"));
    l.deals(&decks);
    l.opens();
    let was = l.game().cursor;
    assert_eq!(l.refusal(KIM, &draw(0)), "Sit down to play");
    let theirs = l.game().state.seat(0).unwrap().hand[0];
    let steal = Move { uid: theirs, to: Place::pile(1, PileKind::Hand, None), pos: None, how: None, over: false };
    let wire = Wire::Intent(Intent::new(2, vec![DuelAction::Move(steal)], true));
    l.refusal(MIRA, &LoungeWire::Table(Table { wire }));
    assert_eq!(l.game().cursor, was);
    assert!(l.refusal(KIM, &LoungeWire::End).starts_with("Only a player at the table"));
}

#[test]
fn a_move_is_taken_back_only_by_the_others_word_and_everyone_reads_the_log_again() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let seat = l.game().state.active;
    let (who, other) = if seat == 0 { (ASH, MIRA) } else { (MIRA, ASH) };
    l.does(who, vec![DuelAction::Lp(Lp { seat, delta: -700, set: None })]);
    l.does(other, vec![DuelAction::Chat(Chats { seat: 1 - seat, text: "sure?".into() })]);
    let life = |l: &Lounge| l.game().state.seat(seat).unwrap().lp;
    let take = |ask, yes| LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(ask, yes)) });
    l.say(who, &take(true, false));
    assert_eq!(l.last(other, update).take_back_from, Some(seat));
    l.took(who);
    l.say(other, &take(false, false));
    let no = l
        .took(who)
        .into_iter()
        .any(|w| matches!(w, LoungeWire::Table(Table { wire: Wire::Refused(r) }) if r.reason.contains("would rather")));
    assert!(no && life(&l) == 7300);
    l.say(who, &take(true, false));
    l.took(KIM);
    l.say(other, &take(false, true));
    assert_eq!(life(&l), 8000);
    // What a watcher has of the log, with what it was sent now, is the log.
    let told = l.last(KIM, update);
    let cursor = i32::try_from(l.game().cursor).unwrap();
    assert_eq!((told.cursor, told.lines.last().unwrap().i), (cursor, cursor - 1));
    assert!(
        told.lines.iter().any(|line| line.text.contains("sure?")),
        "the word said since is sent again: {:?}",
        told.lines
    );
}

// ---- the end, and a match

fn life(seat: i32, to: i32) -> DuelAction {
    DuelAction::Lp(Lp { seat, delta: 0, set: Some(to) })
}

#[test]
fn an_end_stands_a_while_before_it_is_written_down_and_a_slip_is_taken_back() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    let words = |l: &mut Lounge| l.took(KIM).into_iter().filter_map(said).map(|s| s.text).collect::<Vec<_>>();
    assert!(words(&mut l).iter().any(|w| w.contains("take it back within 10 seconds: Ctrl Z, or /undo in the log")));
    l.wait(5);
    assert!(l.host.results.is_empty());
    l.say(ASH, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(true, false)) }));
    l.say(MIRA, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(false, true)) }));
    l.wait(60);
    assert!(l.host.results.is_empty(), "it never ended");
    l.does(MIRA, vec![life(1, 0)]);
    l.wait(15);
    let result = l.host.results.pop().unwrap();
    assert_eq!((result.kind.as_deref(), result.winner), (Some("lounge"), Some(0)));
    l.wait(60);
    l.say(ASH, &LoungeWire::End);
    assert!(l.host.results.is_empty(), "it is written down once");
    let (name, game) = l.host.kept.pop().unwrap();
    assert_eq!((name.as_str(), game.header.id), ("Lounge \u{b7} Locals \u{b7} Ash v Mira", result.id));
    // The seats choose again; nothing was dealt, so nothing is kept.
    l.say(ASH, &LoungeWire::End);
    assert!(l.host.kept.is_empty() && !l.host.lounge.rooms[0].playing);
}

fn said(wire: LoungeWire) -> Option<Said> {
    if let LoungeWire::Said(said) = wire { Some(said) } else { None }
}

fn siding(wire: LoungeWire) -> Option<Siding> {
    if let LoungeWire::Siding(s) = wire { Some(s) } else { None }
}

#[test]
fn a_match_sides_between_its_games_and_the_loser_chooses() {
    let mut l = Lounge::new();
    let decks = l.table();
    let room = l.room();
    l.say(ASH, &LoungeWire::RoomSet(RoomSet { best_of: Some(3), ..set(&room) }));
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.took(ASH);
    l.wait(15);
    assert!(l.host.duel(&room).is_none(), "the table is put away");
    let mine = l.last(ASH, siding);
    let theirs = l.last(MIRA, siding);
    assert_eq!((mine.game, mine.choose, theirs.choose, mine.side.len()), (2, true, false, 5));
    let side = |s: &Siding, first| {
        let (mut main, mut side) = (s.main.clone(), s.side.clone());
        std::mem::swap(&mut main[0], &mut side[0]);
        LoungeWire::Side(Side { main, extra: s.extra.clone(), side, first })
    };
    let LoungeWire::Side(mut wrong) = side(&mine, None) else { unreachable!() };
    wrong.main[3] = 12_345_678;
    assert!(!l.refusal(ASH, &LoungeWire::Side(wrong)).is_empty(), "a card of nobody's");
    // Whoever comes back while siding is asked again.
    let was = side(&theirs, None);
    l.say(MIRA, &was);
    l.say(ASH, &side(&mine, Some(false)));
    let game = l.game();
    assert_eq!((game.header.first, game.header.opening_roll), (1, false), "the loser put the other first");
    assert_eq!(game.header.seats[0].main.iter().filter(|c| **c / 10_000_000 == 2).count(), 1);
    l.does(ASH, vec![life(0, 0)]);
    l.wait(15);
    let words: Vec<String> = l.took(KIM).into_iter().filter_map(said).map(|s| s.text).collect();
    assert!(words.iter().any(|w| w.contains("Mira")), "{words:?}");
    assert_eq!(l.host.results.len(), 2);
    assert!(l.host.duel(&room).is_some(), "the last game stays on the table until it is ended");
    l.say(MIRA, &LoungeWire::End);
    assert_eq!((l.host.kept.len(), l.host.lounge.rooms[0].score.clone()), (2, None));
}

/// Nobody lost a game that was drawn, so nobody is told that they did, nor chooses: both side, and the next one is thrown for (B1820).
#[test]
fn a_game_that_was_drawn_is_followed_by_one_that_is_thrown_for() {
    let mut l = Lounge::new();
    let decks = l.table();
    let room = l.room();
    l.say(ASH, &LoungeWire::RoomSet(RoomSet { best_of: Some(3), ..set(&room) }));
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.does(MIRA, vec![life(1, 0)]);
    l.took(ASH);
    l.took(KIM);
    l.wait(15);
    let words: Vec<String> = l.took(KIM).into_iter().filter_map(said).map(|s| s.text).collect();
    let drawn = "The last game was drawn: throw again for who chooses.";
    assert!(
        words.iter().any(|w| w.contains(drawn)) && !words.iter().any(|w| w.contains("chooses who goes")),
        "{words:?}"
    );
    let (mine, theirs) = (l.last(ASH, siding), l.last(MIRA, siding));
    assert_eq!((mine.game, mine.choose, theirs.choose), (2, false, false));
    // Said all the same, by a page that is not ours, it is nobody's to choose.
    for (who, s) in [(ASH, mine), (MIRA, theirs)] {
        let side = Side { main: s.main, extra: s.extra, side: s.side, first: Some(true) };
        l.say(who, &LoungeWire::Side(side));
    }
    let game = l.game();
    assert!(game.header.opening_roll && game.state.opening.as_ref().is_some_and(|o| o.first.is_none()));
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.took(ASH);
    l.wait(15);
    let score = l.host.lounge.rooms[0].score.clone().expect("the match goes on");
    assert_eq!((score.wins, score.games, score.chooser), (vec![0, 1], 2, Some(0)), "and who loses that one chooses");
}

/// A room that is not held to legal decks deals one of more cards than a tournament allows: its player plays the next game with it as it
/// was brought, and may not side it so (B1453).
#[test]
fn a_deck_as_it_was_brought_is_played_on_with() {
    let mut l = Lounge::new();
    let mut decks = l.table();
    let more = (0..21).map(|n| (10_001_900 + n).to_string()).collect::<Vec<_>>().join("\n");
    let large = deck(1).replace("#extra", &format!("{more}\n#extra"));
    decks[0] = l.deck(ASH, &large);
    let room = l.room();
    l.say(ASH, &LoungeWire::RoomSet(RoomSet { best_of: Some(3), ..set(&room) }));
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.took(ASH);
    l.wait(15);
    let (mine, theirs) = (l.last(ASH, siding), l.last(MIRA, siding));
    assert_eq!(mine.main.len(), 61);
    let as_it_is = |s: &Siding, first| {
        LoungeWire::Side(Side { main: s.main.clone(), extra: s.extra.clone(), side: s.side.clone(), first })
    };
    let LoungeWire::Side(mut sided) = as_it_is(&mine, Some(true)) else { unreachable!() };
    std::mem::swap(&mut sided.main[0], &mut sided.side[0]);
    assert!(l.refusal(ASH, &LoungeWire::Side(sided)).contains("at most 60"));
    l.say(ASH, &as_it_is(&mine, Some(true)));
    l.say(MIRA, &as_it_is(&theirs, None));
    assert_eq!(l.game().header.seats[0].main.len(), 61, "game 2 is dealt");
}

// ---- who is here

#[test]
fn a_dropped_player_comes_back_to_their_seat_by_their_token() {
    let mut l = Lounge::new();
    let decks = l.table();
    // Where watchers see only what is face-up, for whoever has seen both hands takes no seat.
    let room = l.room();
    l.with(|host, around| {
        host.host_joins(HOST_WINDOW, "Host", around);
        host.hear(HOST_WINDOW, LoungeWire::RoomSet(RoomSet { public_only: Some(true), ..set(&room) }), around);
    });
    let (_, token) = l.back(11, "Pat", None);
    l.deals(&decks);
    l.opens();
    l.with(|host, around| host.gone(ASH, around));
    assert!(l.refusal(KIM, &LoungeWire::Sit(Sit { seat: 0, room: None })).contains("waits for Ash"));
    assert!(l.refusal(12, &hi("Ash", None)).contains("already called Ash"));
    // Another's token is another's place.
    let (pat, _) = l.back(12, "", Some(&token));
    assert_eq!(l.host.lounge.member(&pat).unwrap().nick, "Pat");
    assert!(l.shut.contains(&11), "one connection each");
    assert!(l.host.lounge.rooms[0].seats[0].held_until.is_some());
    l.wait(200);
    assert!(l.host.lounge.rooms[0].seats[0].empty() && l.host.duel(&room).is_some());
    l.say(KIM, &LoungeWire::Sit(Sit { seat: 0, room: None }));
    l.took(KIM);
    l.does(KIM, vec![DuelAction::Chat(Chats { seat: 0, text: "mine now".into() })]);
    assert!(l.last(KIM, update).view.seats[0].hand.iter().all(|c| c.code.is_some()), "with the hand it holds");
}

#[test]
fn whoever_is_away_long_enough_leaves_their_name_and_place() {
    let mut l = Lounge::new();
    for n in 0..16 {
        l.joins(n, &format!("Friend {n}"));
    }
    assert_eq!(l.refusal(20, &hi("One more", None)), "The Lounge is full");
    for n in 0..16 {
        l.with(|host, around| host.gone(n, around));
    }
    l.wait(170);
    assert_eq!(l.host.lounge.members.len(), 16, "a page that comes back by itself finds its place");
    l.wait(15);
    assert!(l.host.lounge.members.is_empty());
    l.joins(20, "Friend 3");
}

#[test]
fn a_seat_in_a_duel_is_kept_as_long_as_it_is_held() {
    let mut l = Lounge::new();
    let (ash, token) = l.joins(ASH, "Ash");
    let decks = l.table_with_ash_here();
    l.deals(&decks);
    l.with(|host, around| host.gone(ASH, around));
    l.wait(175);
    assert_eq!(l.host.lounge.seat_of(&ash).map(|(_, seat)| seat), Some(0));
    assert_eq!(l.back(5, "", Some(&token)).0, ash);
    l.wait(600);
    assert_eq!(l.host.lounge.seat_of(&ash).map(|(_, seat)| seat), Some(0), "and once back it is theirs");
}

/// The lid shut with a friend away: the ten minutes it was shut were counted, and their seat was free before they could come back.
#[test]
fn what_this_computer_slept_through_costs_nobody_a_seat() {
    let mut l = Lounge::new();
    let (_, token) = l.joins(ASH, "Ash");
    let decks = l.table_with_ash_here();
    l.deals(&decks);
    let sleeps = |l: &Lounge| l.now.set(l.now.get() + 600_000);
    let held = |l: &Lounge| l.host.lounge.rooms[0].seats[0].held_until.is_some();
    l.with(|host, around| host.gone(ASH, around));
    l.wait(170);
    sleeps(&l);
    l.wait(170);
    assert!(held(&l) && l.host.lounge.members.iter().any(|m| m.nick == "Ash"));
    // Whatever comes first as the lid opens: somebody who takes a free seat, a line that died, a word.
    sleeps(&l);
    l.joins(KIM, "Kim");
    assert!(held(&l));
    sleeps(&l);
    l.with(|host, around| host.gone(KIM, around));
    assert!(held(&l));
    sleeps(&l);
    l.say(MIRA, &LoungeWire::Say(Say { text: "back".into() }));
    assert!(held(&l));
    sleeps(&l);
    l.back(5, "", Some(&token));
    assert!(!held(&l) && !l.host.lounge.rooms[0].seats[0].empty(), "and they are back in it");
    l.with(|host, around| host.gone(5, around));
    sleeps(&l);
    l.wait(190);
    assert!(l.host.lounge.rooms[0].seats[0].empty(), "no longer than any");
}

/// A move that arrived, whose answer alone went with the line: told apart by its number, whatever became of it since.
#[test]
fn a_move_whose_answer_was_lost_is_known_by_its_number() {
    let mut l = Lounge::new();
    let (_, token) = l.joins(ASH, "Ash");
    let decks = l.table_with_ash_here();
    l.deals(&decks);
    l.opens();
    let asks = |l: &mut Lounge, seq: i32, action: DuelAction| {
        l.say(ASH, &LoungeWire::Table(Table { wire: Wire::Intent(Intent::new(seq, vec![action], false)) }));
    };
    let again = |l: &mut Lounge| {
        l.with(|host, around| host.gone(ASH, around));
        l.took(ASH);
        l.say(ASH, &hi("", Some(&token)));
        let u = l.last(ASH, update);
        (u.heard, u.unmade)
    };
    asks(&mut l, 2, life(0, 7000));
    // Undone while they were away.
    l.say(ASH, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(true, false)) }));
    l.say(MIRA, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(false, true)) }));
    assert_eq!(l.game().state.seats[0].lp, 8000);
    assert_eq!(again(&mut l), (Some(2), None));
    // Refused, and nobody read why.
    asks(&mut l, 3, DuelAction::Reveal(Reveal { seat: 0, uids: vec![99_999], to: None }));
    let (heard, unmade) = again(&mut l);
    assert!(heard == Some(3) && unmade.is_some_and(|why| !why.is_empty()));
    asks(&mut l, 4, life(0, 7000));
    assert_eq!(again(&mut l), (Some(4), None));
}

/// Whoever a full Lounge let go of is told nothing of a move from before, though they come back as themselves.
#[test]
fn whoever_made_room_is_told_nothing_of_an_old_move() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    let token = l.tokens[&KIM].clone();
    l.say(KIM, &LoungeWire::Table(Table { wire: Wire::Intent(Intent::new(9, vec![life(0, 1)], false)) }));
    (10..22).for_each(|n| drop(l.joins(n, &format!("G{n}"))));
    for (leaves, comes, nick, token) in [(KIM, 22, "New", None), (22, KIM, "", Some(token.as_str()))] {
        l.with(|host, around| host.gone(leaves, around));
        l.wait(60);
        l.back(comes, nick, token);
        assert_eq!(l.host.lounge.members.len(), 16);
    }
    let room = l.room();
    l.took(KIM);
    l.say(KIM, &LoungeWire::Enter(Enter { room: Some(room) }));
    let told = l.last(KIM, update);
    assert_eq!((told.heard, told.unmade), (Some(0), None));
}

/// Every activation is answered, so none could be taken back: the other player's Pass was the last move, and not theirs who asked.
#[test]
fn a_move_the_other_has_passed_on_is_taken_back_with_the_pass() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let link = ChainAdd { seat: 0, uid: None, note: "a made-up effect".into(), targets: Vec::new() };
    l.does(ASH, vec![DuelAction::ChainAdd(link)]);
    l.does(MIRA, vec![DuelAction::Answer(Answer { seat: 1, respond: false })]);
    assert_eq!(l.game().state.chain.len(), 1);
    l.say(ASH, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(true, false)) }));
    l.say(MIRA, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(false, true)) }));
    assert!(l.game().state.chain.is_empty());
    // Not past a move of theirs, though they answered too.
    l.does(ASH, vec![life(0, 7000)]);
    l.does(MIRA, vec![life(1, 7000)]);
    l.say(ASH, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(true, false)) }));
    l.say(MIRA, &LoungeWire::Table(Table { wire: Wire::TakeBack(TakeBack::new(false, true)) }));
    assert_eq!(l.game().state.seats[0].lp, 7000);
}

/// A game's end stands ten seconds to be taken back, and none of them while the lid is shut.
#[test]
fn an_end_slept_through_stands_anew() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.now.set(l.now.get() + 600_000);
    l.with(LoungeHost::tick);
    assert!(l.host.results.is_empty());
    l.wait(15);
    assert_eq!(l.host.results.len(), 1);
}

impl Lounge {
    /// [`Lounge::table`], with Ash let in already.
    fn table_with_ash_here(&mut self) -> [String; 2] {
        self.joins(MIRA, "Mira");
        self.say(ASH, &LoungeWire::Create(Create { name: "Locals".into() }));
        self.say(MIRA, &LoungeWire::Enter(Enter { room: Some(self.room()) }));
        self.say(ASH, &LoungeWire::Sit(Sit { seat: 0, room: None }));
        self.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
        [self.deck(ASH, &deck(1)), self.deck(MIRA, &deck(2))]
    }
}

#[test]
fn one_connection_is_one_member() {
    let mut l = Lounge::new();
    let (first, _) = l.joins(1, "Ash");
    let (second, _) = l.joins(1, "Bea");
    let online = |l: &Lounge, id: &str| l.host.lounge.member(id).is_some_and(|m| m.online);
    assert!(!online(&l, &first) && online(&l, &second));
    l.with(|host, around| host.gone(1, around));
    assert!(!online(&l, &second));
}

/// Full, the Lounge lets go of whoever is away without a seat, one who keeps no deck first; and new names are so many an hour.
#[test]
fn a_full_lounge_makes_room_and_takes_so_many_new_names_an_hour() {
    let mut l = Lounge::new();
    let gone = |l: &mut Lounge, who| l.with(|host, around| host.gone(who, around));
    let here = |l: &Lounge, nick: &str| l.host.lounge.members.iter().any(|m| m.nick == nick);
    let (_, keeps) = l.joins(1, "Keeps");
    l.deck(1, &deck(1));
    gone(&mut l, 1);
    (2..17).for_each(|n| drop(l.joins(n, &format!("G{n}"))));
    gone(&mut l, 2);
    // One whose line only blinked keeps their place, and comes back to it.
    l.wait(50);
    assert_eq!(l.refusal(20, &hi("Ash", None)), "The Lounge is full");
    l.wait(10);
    l.joins(20, "Ash");
    assert!(here(&l, "Keeps") && !here(&l, "G2") && l.host.lounge.members.len() == 16);
    l.joins(21, "Bo");
    assert!(!here(&l, "Keeps"));
    assert_eq!(l.refusal(22, &hi("Cy", None)), "The Lounge is full");
    (3..17).for_each(|n| gone(&mut l, n));
    l.wait(60);
    l.joins(22, "Cy");
    l.joins(23, "Di");
    assert!(l.refusal(24, &hi("Eve", None)).starts_with("Many new guests came"));
    // Whoever was here before comes in as ever.
    assert!(l.back(25, "", Some(&keeps)).0.starts_with('m') && here(&l, "Keeps"));
    // Closed and opened again, by another passcode perhaps, it counts from nothing.
    l.with(LoungeHost::close);
    l.joins(24, "Eve");
}

/// Nobody is let go of where there is room, nor for one who is in it already; and never one whose seat in a duel is held for them. Of
/// the others the longest away goes first.
#[test]
fn a_lounge_lets_go_of_nobody_without_need_nor_of_a_seat_that_is_held() {
    let mut l = Lounge::new();
    let gone = |l: &mut Lounge, who| l.with(|host, around| host.gone(who, around));
    let here = |l: &Lounge, nick: &str| l.host.lounge.members.iter().any(|m| m.nick == nick);
    let decks = l.table();
    l.deals(&decks);
    let there = l.host.lounge.members.len() as u64;
    let seated =
        l.host.lounge.members.iter().find(|m| l.host.lounge.seat_of(&m.id).is_some()).expect("one").nick.clone();
    l.joins(30, "First");
    l.joins(31, "Second");
    gone(&mut l, 30);
    l.wait(1);
    gone(&mut l, 31);
    l.wait(70);
    // Two away, and room for many.
    let (_, comes_again) = l.joins(32, "Comes again");
    assert!(here(&l, "First") && here(&l, "Second"));
    (0..13 - there).for_each(|n| drop(l.joins(40 + n, &format!("G{n}"))));
    assert_eq!(l.host.lounge.members.len(), 16);
    // Full, and one who is in it comes on another line.
    l.back(33, "", Some(&comes_again));
    assert!(here(&l, "First") && here(&l, "Second"));
    let player = if seated == "Ash" { ASH } else { MIRA };
    gone(&mut l, player);
    l.wait(70);
    for (n, nick, goes) in [(50, "New", "First"), (51, "Newer", "Second")] {
        l.joins(n, nick);
        assert!(!here(&l, goes) && here(&l, &seated), "{nick}");
    }
    assert!(here(&l, "Comes again"));
    assert_eq!(l.refusal(52, &hi("Newest", None)), "The Lounge is full");
    assert!(here(&l, &seated));
}

/// The computer asleep, nobody could come back: a full Lounge gives no friend's place away for the night that went by.
#[test]
fn a_full_lounge_lets_nobody_go_for_the_time_it_slept() {
    let mut l = Lounge::new();
    (1..17).for_each(|n| drop(l.joins(n, &format!("G{n}"))));
    l.with(|host, around| host.gone(1, around));
    l.wait(10);
    l.now.set(l.now.get() + 8 * 3_600_000);
    assert_eq!(l.refusal(20, &hi("Ash", None)), "The Lounge is full");
    l.wait(60);
    l.joins(20, "Ash");
    assert!(l.host.lounge.members.iter().all(|m| m.nick != "G1"));
}

/// What is said is one plain line, and nobody speaks as the table; whoever was kept under its name has a number after it.
#[test]
fn a_line_is_one_plain_line_and_the_tables_name_is_its_own() {
    let mut l = Lounge::new();
    let (ash, token) = l.joins(ASH, "Ash");
    l.say(ASH, &LoungeWire::Say(Say { text: "hello\nMira: \u{202e}bye".into() }));
    assert_eq!(l.last(ASH, |w| if let LoungeWire::Said(s) = w { Some(s.text) } else { None }), "hello Mira: bye");
    assert!(l.refusal(MIRA, &hi("the TABLE", None)).contains("table's own"));
    let file = String::from_utf8(l.root.read("lounge/members.json").unwrap()).unwrap();
    l.with(LoungeHost::close);
    l.root.write("lounge/members.json", file.replace("Ash", "The table").as_bytes()).unwrap();
    l.host = LoungeHost::new(Some(l.root.clone()), chance);
    assert_eq!(l.back(ASH, "", Some(&token)).0, ash);
    assert_eq!(l.host.lounge.members[0].nick, "The table 2");
}

#[test]
fn a_stranger_and_another_version_are_told_so() {
    let mut l = Lounge::new();
    assert_eq!(l.refusal(1, &LoungeWire::Decks), "Say hi first");
    l.say(1, &LoungeWire::Hi(Hi { nick: "Ash".into(), token: None, proto: 0 }));
    assert!(matches!(&l.took(1)[..], [LoungeWire::Rejected(r)] if r.reason.contains("another version")));
    assert!(l.shut.contains(&1));
}

#[test]
fn the_host_sends_someone_away_and_their_token_with_them() {
    let mut l = Lounge::new();
    l.with(|host, around| host.host_joins(9, " ", around));
    assert_eq!(l.host.lounge.member(HOST).unwrap().nick, "Host", "who gave no name is called by none");
    let (ash, token) = l.joins(ASH, "Ash");
    let (_, _) = l.joins(MIRA, "Mira");
    assert!(l.refusal(MIRA, &LoungeWire::Kick(Kick { who: ash.clone() })).contains("Only the host"));
    l.with(|host, around| host.host_joins(9, "Rowan", around));
    assert!(l.refusal(MIRA, &LoungeWire::Kick(Kick { who: ash.clone() })).contains("Only Rowan"));
    l.say(9, &LoungeWire::Kick(Kick { who: ash.clone() }));
    assert!(l.took(ASH).iter().any(|w| matches!(w, LoungeWire::Rejected(_))) && l.shut.contains(&ASH));
    assert_ne!(l.back(5, "Ash", Some(&token)).0, ash, "a token let go of is nobody's");
}

/// A name the host gave is what everybody is told; without one it is *the host*.
#[test]
fn a_friend_is_told_of_the_host_by_the_name_they_gave_and_of_nobody_else() {
    for (given, nick, says) in [
        ("", "Host", "the host"),
        (" ", "Host", "the host"),
        ("Rowan", "Rowan", "Rowan"),
        ("O'Brien", "OBrien", "OBrien"),
    ] {
        let mut l = Lounge::new();
        let (ash, _) = l.joins(ASH, "Ash");
        l.joins(MIRA, "Mira");
        l.with(|host, around| host.host_joins(9, given, around));
        assert_eq!(l.host.lounge.member(HOST).unwrap().nick, nick);
        let refused = l.refusal(MIRA, &LoungeWire::Kick(Kick { who: ash.clone() }));
        assert_eq!(refused, format!("Only {says} sends people away"));
        l.say(9, &LoungeWire::Kick(Kick { who: ash }));
        let last = l.took(ASH).pop();
        let said = format!("{} asked you to leave", if says == "the host" { "The host" } else { says });
        assert!(matches!(last, Some(LoungeWire::Rejected(r)) if r.reason == said));
    }
}

#[test]
fn guests_are_known_again_when_the_app_was_closed_and_their_tokens_are_kept_as_hashes() {
    let mut l = Lounge::new();
    let (ash, token) = l.joins(ASH, "Ash");
    let deck = l.deck(ASH, &deck(1));
    l.with(LoungeHost::close);
    assert!(matches!(&l.took(ASH)[..], [.., LoungeWire::Rejected(r)] if r.reason == "The host closed the Lounge"));
    let file = String::from_utf8(l.root.read("lounge/members.json").unwrap()).unwrap();
    assert!(file.contains(&ash) && !file.contains(&token));
    l.host = LoungeHost::new(Some(l.root.clone()), chance);
    assert_eq!(l.back(1, "", Some(&token)).0, ash);
    l.say(1, &LoungeWire::DeckGet(DeckGet { id: deck }));
    assert!(l.took(1).iter().any(|w| matches!(w, LoungeWire::Deck(_))));
    // A list this version cannot read is left as it is.
    l.root.write("lounge/members.json", b"{\"newer\":1}").unwrap();
    let mut again = LoungeHost::new(Some(l.root.clone()), chance);
    assert_eq!(std::mem::take(&mut again.unsaid).len(), 1);
    l.host = again;
    l.joins(2, "Mira");
    assert_eq!(l.root.read("lounge/members.json").unwrap(), b"{\"newer\":1}");
}

#[test]
fn guests_without_a_deck_make_room_and_the_list_never_grows_without_end() {
    let mut l = Lounge::new();
    l.joins(1, "Keeps");
    l.deck(1, &deck(1));
    // So many new names are let in within an hour, and no more.
    l.wait(185);
    for n in 0..230 {
        l.joins(2, &format!("G{n}"));
        l.wait(185);
    }
    let file = String::from_utf8(l.root.read("lounge/members.json").unwrap()).unwrap();
    assert_eq!(file.matches("\"token\"").count(), 200);
    assert!(file.contains("Keeps"));
}

/// Someone new is written down at once; that someone is back is not written each time they say so.
#[test]
fn saying_hi_again_and_again_does_not_write_the_list_each_time() {
    let mut l = Lounge::new();
    let (ash, token) = l.joins(1, "Ash");
    l.joins(2, "Mira");
    let file = |l: &Lounge| String::from_utf8(l.root.read("lounge/members.json").unwrap()).unwrap();
    let new = file(&l);
    assert!(new.contains("Ash") && new.contains("Mira"));
    l.root.write("lounge/members.json", b"[]").unwrap();
    for nick in ["Ash", "Ashes", "Ash", "Cinder"] {
        assert_eq!(l.back(1, nick, Some(&token)).0, ash);
    }
    assert_eq!(file(&l), "[]", "nothing was written");
    l.wait(70);
    let kept = file(&l);
    assert!(kept.contains("Cinder") && !kept.contains("Ash"), "{kept}");
    assert!(kept.find("Mira") < kept.find("Cinder"), "the last here stands last");
    // And as it closes, what waits is written.
    l.back(2, "Moss", None);
    l.root.write("lounge/members.json", b"[]").unwrap();
    l.back(1, "Ember", Some(&token));
    l.with(LoungeHost::close);
    assert!(file(&l).contains("Ember"));
}

// ---- decks

#[test]
fn a_deck_is_kept_checked_changed_and_deleted_by_whoever_it_is_of() {
    let mut l = Lounge::new();
    l.legal = true;
    l.joins(ASH, "Ash");
    l.joins(MIRA, "Mira");
    let id = l.deck(ASH, "#main\n13\n7\n#extra\n!side\n");
    l.say(ASH, &LoungeWire::Decks);
    let list = |l: &mut Lounge, who| l.last(who, |w| if let LoungeWire::DeckList(d) = w { Some(d) } else { None });
    let shown = list(&mut l, ASH);
    assert_eq!((shown.rules.as_str(), shown.decks[0].main, shown.decks[0].legal), ("TCG", 2, false));
    let save = |id: Option<&str>, text: &str| {
        LoungeWire::DeckSave(DeckSave {
            id: id.map(str::to_string),
            name: "Two".into(),
            text: text.into(),
            library: Some("mine".into()),
            from: None,
        })
    };
    // Another's id is no id of one's own: it is a new deck, and the other's stays.
    l.say(MIRA, &save(Some(&id), "#main\n8\n"));
    l.say(ASH, &save(Some(&id), "#main\n9\n"));
    let kept = |l: &mut Lounge, who| list(l, who).decks;
    assert_ne!(kept(&mut l, MIRA)[0].id, id);
    let ours = kept(&mut l, ASH);
    assert_eq!((ours.len(), ours[0].name.as_str(), ours[0].main), (1, "Two", 1));
    let file = l.root.read(&format!("lounge/decks/{}/{id}.json", l.host.lounge.members[0].id)).unwrap();
    assert!(!String::from_utf8(file).unwrap().contains("mine"), "only the host names a library deck");
    for id in ["", "../members", "a/b", "..", "members.json"] {
        assert_eq!(l.refusal(ASH, &LoungeWire::DeckGet(DeckGet { id: id.into() })), "That deck is gone");
        l.say(ASH, &LoungeWire::DeckDelete(DeckDelete { id: id.into() }));
    }
    assert!(l.root.read("lounge/members.json").is_ok());
    l.say(ASH, &LoungeWire::Check(Check { text: "nothing".into() }));
    let checked = l.last(ASH, |w| if let LoungeWire::Checked(c) = w { Some(c.issues) } else { None });
    assert_eq!(checked, ["This is not a deck yet"]);
    let flood = format!("#main\n{}", "1001\n".repeat(2000));
    assert!(l.refusal(ASH, &save(None, &flood)).contains("too large"));
    l.say(ASH, &LoungeWire::DeckDelete(DeckDelete { id }));
    assert!(kept(&mut l, ASH).is_empty());
    for _ in 0..40 {
        l.deck(ASH, "#main\n9\n");
    }
    assert!(l.refusal(ASH, &save(None, "#main\n9\n")).starts_with("You keep 40 decks"));
}

/// A deck's text, of the cards from `n` to `n + 39`.
fn forty(n: i32) -> String {
    let main: Vec<String> = (n..n + 40).map(|n| (900_000_000 + n).to_string()).collect();
    format!("#main\n{}\n#extra\n!side\n", main.join("\n"))
}

impl Lounge {
    /// A file is brought: the deck it is now, and what is said of it.
    fn brings(&mut self, who: u64, name: &str, text: String) -> (String, String, Option<String>) {
        let from = Some("file".to_string());
        self.say(who, &LoungeWire::DeckSave(DeckSave { id: None, name: name.into(), text, library: None, from }));
        self.last(who, |w| if let LoungeWire::Deck(d) = w { Some((d.id, d.name, d.said)) } else { None })
    }

    fn lists(&mut self, who: u64) -> Vec<DeckInfo> {
        self.say(who, &LoungeWire::Decks);
        self.last(who, |w| if let LoungeWire::DeckList(d) = w { Some(d.decks) } else { None })
    }
}

/// A file brought again is the deck it was, and takes its place where it is another by now, with forty decks there too; a seat readied
/// with it is dealt the new one (B1792).
#[test]
fn a_deck_brought_again_takes_the_place_of_the_one_before() {
    let mut l = Lounge::new();
    l.table();
    let mine = l.host.lounge.members[1].id.clone();
    for n in 0..38 {
        l.brings(MIRA, &format!("Other {n}"), forty(100 * (n + 2)));
    }
    let (id, name, said) = l.brings(MIRA, "Lanterns", forty(1));
    assert_eq!((name.as_str(), said, l.lists(MIRA).len()), ("Lanterns", None, 40));
    let (same, _, said) = l.brings(MIRA, "Lanterns", forty(1));
    assert_eq!((&same, said.as_deref()), (&id, Some("Lanterns is here already, just as you brought it.")));
    l.say(MIRA, &LoungeWire::Ready(Ready { deck: id.clone() }));
    let (again, _, said) = l.brings(MIRA, "Lanterns", forty(5));
    let words = "Lanterns is brought again and takes the older one's place, and your seat has the new one.";
    assert_eq!((&again, said.as_deref(), l.lists(MIRA).len()), (&id, Some(words), 40));
    let ash = l.deck(ASH, &deck(1));
    l.say(ASH, &LoungeWire::Ready(Ready { deck: ash }));
    assert!(l.game().header.seats[1].main.contains(&900_000_044), "the new one is dealt");
    // The duel that is on was dealt: nothing of it is another for a deck that comes now.
    let (_, _, said) = l.brings(MIRA, "Lanterns", forty(6));
    assert_eq!(said.as_deref(), Some("Lanterns is brought again and takes the older one's place."));
    // A forty-first has no room, and what is known of the decks goes with whoever is let go of.
    let from = Some("file".to_string());
    let more = DeckSave { id: None, name: "More".into(), text: forty(7_000), library: None, from };
    assert!(l.refusal(MIRA, &LoungeWire::DeckSave(more)).starts_with("You keep 40 decks"));
    let file = format!("lounge/brought/{mine}.json");
    assert!(l.root.read(&file).is_ok());
    l.with(|host, around| host.lets_go(&mine, around).unwrap());
    assert!(
        l.root.read(&file).is_err() && l.root.files(&format!("lounge/decks/{mine}")).unwrap_or_default().is_empty()
    );
}

/// One that was changed here stays, and the seat keeps it; the two are told apart, and a third is held to the one that was brought.
/// Two files of one name are two decks, and what an older page or the editor saves is one more, as it always was (B1792).
#[test]
fn a_deck_that_was_changed_here_stays_beside_the_one_brought_again() {
    let mut l = Lounge::new();
    l.table();
    let (id, ..) = l.brings(MIRA, "Lanterns", forty(1));
    let change = |id: &str, n| DeckSave {
        id: Some(id.into()),
        name: "Lanterns".into(),
        text: forty(n),
        library: None,
        from: None,
    };
    l.say(MIRA, &LoungeWire::DeckSave(change(&id, 2)));
    l.say(MIRA, &LoungeWire::Ready(Ready { deck: id.clone() }));
    let (other, name, said) = l.brings(MIRA, "Lanterns", forty(3));
    let words = "You changed Lanterns here, so both stay. Your seat keeps the one you changed.";
    assert_eq!((name.as_str(), said.as_deref()), ("Lanterns", Some(words)));
    assert_ne!(other, id);
    assert_eq!(l.host.lounge.rooms[0].seats[1].deck.as_ref(), Some(&id));
    let which = |l: &mut Lounge| {
        let all = l.lists(MIRA).into_iter().filter(|d| d.name == "Lanterns");
        all.map(|d| (d.id, d.changed, d.brought.is_some())).collect::<HashSet<_>>()
    };
    assert_eq!(which(&mut l), HashSet::from([(id.clone(), true, false), (other.clone(), false, true)]));
    let (third, ..) = l.brings(MIRA, "Lanterns", forty(4));
    assert_eq!((&third, l.lists(MIRA).len()), (&other, 3), "the other's place, and never three");
    l.say(MIRA, &LoungeWire::DeckDelete(DeckDelete { id }));
    assert_eq!(which(&mut l), HashSet::from([(other, false, false)]), "alone it needs no words");
    let (_, name, said) = l.brings(MIRA, "Lanterns", forty(500));
    let words = "Another deck is called Lanterns here, so this one is Lanterns 2.";
    assert_eq!((name.as_str(), said.as_deref()), ("Lanterns 2", Some(words)));
    let before = l.lists(MIRA).len();
    l.say(MIRA, &LoungeWire::DeckSave(DeckSave { id: None, ..change("", 1) }));
    assert_eq!(l.lists(MIRA).len(), before + 1);
}

/// The same cards with other words in the file are the same deck, and the newer file is the one that is given back.
#[test]
fn the_same_deck_brought_with_other_notes_has_the_newer_ones() {
    let mut l = Lounge::new();
    l.joins(MIRA, "Mira");
    let (id, ..) = l.brings(MIRA, "Lanterns", forty(1));
    let noted = format!("#created by Mira\n{}", forty(1));
    let (same, _, said) = l.brings(MIRA, "Lanterns", noted.clone());
    assert_eq!((&same, said.as_deref()), (&id, Some("Lanterns is here already, just as you brought it.")));
    l.say(MIRA, &LoungeWire::DeckGet(DeckGet { id }));
    assert_eq!(l.last(MIRA, |w| if let LoungeWire::Deck(d) = w { Some(d.text) } else { None }), noted);
    assert_eq!(l.lists(MIRA).len(), 1);
}

/// What is known of the decks as they were brought was written by a later version: it is left as it is, and the decks are kept.
#[test]
fn what_a_later_version_wrote_of_the_decks_is_left_alone() {
    let mut l = Lounge::new();
    l.joins(MIRA, "Mira");
    let file = format!("lounge/brought/{}.json", l.host.lounge.members[0].id);
    l.brings(MIRA, "Lanterns", forty(1));
    l.root.write(&file, b"[\"newer\"]").unwrap();
    let (_, name, _) = l.brings(MIRA, "Lanterns", forty(2));
    assert_eq!((name.as_str(), l.lists(MIRA).len()), ("Lanterns 2", 2), "nothing is taken away where it is not known");
    assert_eq!(l.root.read(&file).unwrap(), b"[\"newer\"]");
}

/// The library's deck brought again in the Lounge's window takes its own place, one that an older version brought as well.
#[test]
fn a_library_deck_brought_again_takes_its_own_place() {
    let mut l = Lounge::new();
    l.with(|host, around| host.host_joins(9, "kai", around));
    let brings = |l: &mut Lounge, name: &str, n| {
        let library = Some("library-7".to_string());
        l.say(9, &LoungeWire::DeckSave(DeckSave { id: None, name: name.into(), text: forty(n), library, from: None }));
        l.last(9, |w| if let LoungeWire::Deck(d) = w { Some((d.id, d.name)) } else { None })
    };
    let (id, _) = brings(&mut l, "Mine", 1);
    l.root.remove_file("lounge/brought/host.json").unwrap();
    assert_eq!(brings(&mut l, "Mine", 2), (id.clone(), "Mine".to_string()));
    assert_eq!(brings(&mut l, "Ours", 2).0, id, "the same cards");
    assert_eq!(brings(&mut l, "Ours", 3), (id, "Ours".to_string()), "called as it is called now");
}

#[test]
fn a_room_of_legal_decks_takes_no_other_and_the_hosts_deck_keeps_its_name_in_the_library() {
    let mut l = Lounge::new();
    l.legal = true;
    l.with(|host, around| host.host_joins(9, "kai", around));
    l.joins(MIRA, "Mira");
    l.say(9, &LoungeWire::Create(Create { name: "Legal".into() }));
    let room = l.room();
    l.say(9, &LoungeWire::RoomSet(RoomSet { legal_only: Some(true), ..set(&room) }));
    l.say(MIRA, &LoungeWire::Enter(Enter { room: Some(room) }));
    l.say(9, &LoungeWire::Sit(Sit { seat: 0, room: None }));
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
    let bad = l.deck(MIRA, &format!("13\n{}", deck(1)).replace("13\n#main\n", "#main\n13\n"));
    assert_eq!(
        l.refusal(MIRA, &LoungeWire::Ready(Ready { deck: bad })),
        "Legal takes only decks legal in TCG: Unlucky is Forbidden"
    );
    let good = l.deck(MIRA, &deck(2));
    let save = DeckSave { id: None, name: "Mine".into(), text: deck(1), library: Some("library-7".into()), from: None };
    l.say(9, &LoungeWire::DeckSave(save));
    let mine = l.last(9, |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None });
    l.say(9, &LoungeWire::Ready(Ready { deck: mine }));
    l.say(MIRA, &LoungeWire::Ready(Ready { deck: good }));
    let ids: Vec<Option<String>> = l.game().header.seats.iter().map(|s| s.deck_id.clone()).collect();
    assert_eq!(ids, [Some("library-7".to_string()), None]);
    assert!(l.took(MIRA).iter().all(|w| !lounge_wire::encode(w).unwrap().contains("library-7")));
}

/// A deck is held to the room's rule as it is dealt, whatever it was when it was readied.
#[test]
fn a_deck_is_judged_as_it_is_dealt() {
    let mut l = Lounge::new();
    l.legal = true;
    l.with(|host, around| host.host_joins(9, "kai", around));
    let decks = l.table();
    let room = l.room();
    l.say(9, &LoungeWire::RoomSet(RoomSet { legal_only: Some(true), ..set(&room) }));
    l.say(ASH, &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
    let save = |text: String| {
        LoungeWire::DeckSave(DeckSave {
            id: Some(decks[0].clone()),
            name: "Mine".into(),
            text,
            library: None,
            from: None,
        })
    };
    l.say(ASH, &save(deck(1).replace("#main\n", "#main\n13\n")));
    l.took(MIRA);
    let why = l.refusal(MIRA, &LoungeWire::Ready(Ready { deck: String::new() }));
    assert_eq!(why, "That deck is gone");
    l.took(ASH);
    l.say(MIRA, &LoungeWire::Ready(Ready { deck: decks[1].clone() }));
    assert!(l.host.duel(&room).is_none());
    let mine = l.last(ASH, |w| if let LoungeWire::Refused(r) = w { Some(r.reason) } else { None });
    assert_eq!(mine, "One: Locals takes only decks legal in TCG: Unlucky is Forbidden");
    let theirs = l.took(MIRA);
    assert!(!theirs.iter().any(|w| matches!(w, LoungeWire::Refused(_)) || format!("{w:?}").contains("Unlucky")));
    assert!(theirs.iter().any(|w| matches!(w, LoungeWire::Said(s) if s.text.starts_with("Not dealt"))));
    let seats = &l.host.lounge.rooms[0].seats;
    assert!(seats.iter().all(|s| s.member.is_some()) && !seats[0].ready && seats[1].ready);
    l.say(ASH, &save(deck(1)));
    l.say(ASH, &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
    l.game();
}

/// So many duels are kept of an hour; past them they are played all the same, and it is said.
#[test]
fn so_many_duels_are_kept_of_an_hour() {
    let mut l = Lounge::new();
    let decks = l.table();
    let duel = |l: &mut Lounge| {
        l.host.unsaid.clear();
        l.deals(&decks);
        l.game();
        l.does(ASH, vec![DuelAction::Concede(Concede { seat: 0 })]);
        l.say_unread(ASH, &LoungeWire::End);
    };
    (0..60).for_each(|_| duel(&mut l));
    assert_eq!((l.host.kept.len(), l.host.results.len(), l.host.unsaid.len()), (60, 60, 0));
    l.took(MIRA);
    duel(&mut l);
    assert_eq!((l.host.kept.len(), l.host.results.len(), l.host.unsaid.len()), (60, 60, 1));
    duel(&mut l);
    assert_eq!((l.host.kept.len(), l.host.results.len(), l.host.unsaid.len()), (60, 60, 0), "said once");
    let not = |w: &LoungeWire| matches!(w, LoungeWire::Said(s) if s.text.contains("not kept"));
    assert_eq!(l.took(MIRA).iter().filter(|w| not(w)).count(), 2);
    l.host.unsaid.clear();
    l.wait(60 * 60);
    duel(&mut l);
    assert_eq!((l.host.kept.len(), l.host.results.len()), (61, 61));
}

// ---- words

#[test]
fn what_is_said_stays_where_it_is_said_and_is_there_for_whoever_comes() {
    let mut l = Lounge::new();
    l.table();
    l.joins(5, "Out");
    for who in [KIM, 5] {
        l.took(who);
    }
    l.say(ASH, &LoungeWire::Say(Say { text: format!("  {}  ", "x".repeat(900)) }));
    let heard = l.last(KIM, said);
    assert_eq!((heard.nick.as_str(), heard.text.len()), ("Ash", 500));
    assert!(!l.took(5).iter().any(|w| matches!(w, LoungeWire::Said(_))), "the lobby does not hear a room");
    for n in 0..70 {
        l.say(ASH, &LoungeWire::Say(Say { text: format!("line {n}") }));
    }
    l.say(ASH, &LoungeWire::Say(Say { text: "   ".into() }));
    l.say(5, &LoungeWire::Enter(Enter { room: Some(l.room()) }));
    let chat = l.last(5, |w| if let LoungeWire::Chat(c) = w { Some(c) } else { None });
    assert_eq!((chat.lines.len(), chat.lines[59].text.as_str()), (60, "line 69"));
}

#[test]
fn ai_is_said_to_be_off_wherever_it_is_asked_for() {
    let mut l = Lounge::new();
    l.table();
    l.with(|host, around| host.host_joins(9, "kai", around));
    let sit = LoungeWire::AiSeat(AiSeat { seat: 0, on: true, deck: None });
    assert_eq!(l.refusal(ASH, &sit), "Ai is off on kai's computer");
    let ask = LoungeWire::AskAi(AskAi { text: "why?".into(), private: false });
    assert!(l.refusal(ASH, &ask).starts_with("Ai is not on in this room"));
    l.say(9, &LoungeWire::RoomSet(RoomSet { ai: Some(true), ..set(&l.room()) }));
    assert_eq!(l.refusal(ASH, &ask), "Ai is off on kai's computer");
}

#[test]
fn a_table_nobody_moved_at_is_kept_by_nobody() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.say(ASH, &LoungeWire::End);
    assert!(l.host.kept.is_empty() && l.host.results.is_empty());
}

/// A room closed while its duel's end still stands to be taken back: nobody can any more, so it is written down.
#[test]
fn a_room_closed_after_its_last_move_writes_the_duel_down() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    assert!(l.host.results.is_empty());
    let room = l.room();
    assert_eq!(l.refusal(ASH, &LoungeWire::Close(Close { room: room.clone() })), "A duel is on in it");
    l.with(|host, around| host.host_joins(9, " ", around));
    l.say(9, &LoungeWire::Close(Close { room }));
    let result = l.host.results.pop().expect("written down");
    assert_eq!((result.kind.as_deref(), result.winner), (Some("lounge"), Some(1)));
    assert_eq!(l.host.kept.pop().expect("its duel").1.header.id, result.id);
    assert!(l.host.lounge.rooms.is_empty());
}

// ---- what the reviewer's planted mistakes came through

#[test]
fn whoever_came_back_stays_and_the_connection_they_left_is_nobodys() {
    let mut l = Lounge::new();
    l.joins(MIRA, "Mira");
    let (ash, token) = l.joins(ASH, "Ash");
    l.with(|host, around| host.gone(ASH, around));
    l.wait(100);
    assert_eq!(l.back(5, "", Some(&token)).0, ash);
    l.wait(600);
    assert!(l.host.lounge.member(&ash).is_some_and(|m| m.online), "the count of their absence was let go of");
    // In again beside the connection they are at: that one is told nothing more, and what it says is nobody's.
    assert_eq!(l.back(6, "", Some(&token)).0, ash);
    l.took(MIRA);
    l.with(|host, around| host.hear(5, LoungeWire::Say(Say { text: "a ghost".into() }), around));
    assert!(l.took(MIRA).into_iter().find_map(said).is_none());
    l.with(|host, around| host.gone(5, around));
    assert!(l.host.lounge.member(&ash).is_some_and(|m| m.online), "nor does its end put them away");
}

#[test]
fn a_deck_of_no_cards_or_none_is_not_ready() {
    let mut l = Lounge::new();
    l.table();
    let empty = l.deck(ASH, "#main\n#extra\n90001001\n!side\n");
    let why = l.refusal(ASH, &LoungeWire::Ready(Ready { deck: empty }));
    assert_eq!(why, "Bring a deck with a Main Deck");
    assert!(!l.host.lounge.rooms[0].seats[0].ready);
}

#[test]
fn ending_ends_the_match_with_the_duel_and_says_which() {
    for games in [1, 3] {
        let mut l = Lounge::new();
        let decks = l.table();
        let room = l.room();
        l.say(ASH, &LoungeWire::RoomSet(RoomSet { best_of: Some(games), ..set(&room) }));
        l.deals(&decks);
        l.opens();
        l.does(ASH, vec![DuelAction::Draw(Draw { seat: 0, n: 1 })]);
        assert!(l.refusal(KIM, &LoungeWire::End).starts_with("Only a player at the table"));
        l.say(MIRA, &LoungeWire::End);
        let words = l.last(KIM, said).text;
        assert_eq!(words, if games == 1 { "ended the duel" } else { "ended the match" });
        let at = &l.host.lounge.rooms[0];
        assert!(!at.playing && at.score.is_none() && l.host.duel(&room).is_none());
        // It is kept, and is nobody's win.
        assert_eq!((l.host.kept.len(), l.host.results.iter().filter(|r| r.winner.is_some()).count()), (1, 0));
        // The next is dealt from the decks brought for it, sided by nobody.
        l.deals(&decks);
        assert_eq!(l.game().header.seats[0].main.iter().filter(|c| **c / 10_000_000 == 2).count(), 0);
    }
}

/// However often a list is asked for, each deck of it is read and checked once, until it or the rules are others.
#[test]
fn a_list_asked_for_again_checks_no_deck_again() {
    let mut l = Lounge::new();
    l.legal = true;
    l.joins(MIRA, "Mira");
    let deck = |n: i32| DeckSave {
        id: None,
        name: format!("Deck {n}"),
        text: format!("#main\n{n}\n"),
        library: None,
        from: None,
    };
    for n in [13, 14, 15] {
        l.say(MIRA, &LoungeWire::DeckSave(deck(n)));
    }
    let list = |l: &mut Lounge| {
        l.took(MIRA);
        l.checked.set(0);
        l.say(MIRA, &LoungeWire::Decks);
        let list = l.last(MIRA, |w| if let LoungeWire::DeckList(w) = w { Some(w.decks) } else { None });
        (list, l.checked.get())
    };
    let (first, _) = list(&mut l);
    assert_eq!(first.iter().filter(|d| d.legal).count(), 2);
    for _ in 0..32 {
        assert_eq!(list(&mut l), (first.clone(), 0));
    }
    // One changed is checked, and it alone, though it is as long as it was and written within the same moment.
    let forbidden = first.iter().find(|d| !d.legal).unwrap().id.clone();
    l.checked.set(0);
    l.say(MIRA, &LoungeWire::DeckSave(DeckSave { id: Some(forbidden.clone()), ..deck(16) }));
    assert_eq!(l.checked.get(), 1);
    let (now, none) = list(&mut l);
    assert!(none == 0 && now.len() == 3 && now.iter().all(|d| d.legal), "{now:?}");
    // One deleted is off it, with no other checked.
    l.say(MIRA, &LoungeWire::DeckDelete(DeckDelete { id: forbidden }));
    let (now, none) = list(&mut l);
    assert_eq!((now.len(), none), (2, 0));
    // Other rules: every one again.
    l.mark += 1;
    assert_eq!(list(&mut l).1, 2);
    l.legal = false;
    assert!(list(&mut l).0.iter().all(|d| d.legal));
    l.legal = true;
    assert_eq!(list(&mut l).1, 2);
}

/// A deck too large for the table is told that alone: its cards are not gone through.
#[test]
fn a_deck_too_large_for_the_table_is_told_that_alone() {
    let mut l = Lounge::new();
    l.legal = true;
    l.joins(ASH, "Ash");
    let check = |l: &mut Lounge, cards: usize| {
        l.checked.set(0);
        l.say(ASH, &LoungeWire::Check(Check { text: format!("#main\n{}", "13\n".repeat(cards)) }));
        let issues = l.last(ASH, |w| if let LoungeWire::Checked(c) = w { Some(c.issues) } else { None });
        (issues, l.checked.get())
    };
    assert_eq!(check(&mut l, 1), (vec!["Unlucky is Forbidden".to_string()], 1));
    let (issues, checks) = check(&mut l, 5_000);
    assert!(issues.len() == 1 && issues[0].starts_with("That deck is too large"), "{issues:?}");
    assert_eq!(checks, 0);
}

// ---- what the second planting came through

/// Another's folder is not reached by a name that leads there, to read or to take away.
#[test]
fn a_decks_name_leads_to_no_folder_but_its_owners() {
    let mut l = Lounge::new();
    let (ash, _) = l.joins(ASH, "Ash");
    l.joins(MIRA, "Mira");
    let theirs = l.deck(ASH, "#main\n9\n");
    let way = format!("../{ash}/{theirs}");
    assert_eq!(l.refusal(MIRA, &LoungeWire::DeckGet(DeckGet { id: way.clone() })), "That deck is gone");
    l.say(MIRA, &LoungeWire::DeckDelete(DeckDelete { id: way }));
    l.say(ASH, &LoungeWire::DeckGet(DeckGet { id: theirs.clone() }));
    let got = l.last(ASH, |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None });
    assert_eq!(got, theirs);
}

/// What someone sent away says after it, before their connection is shut, is nobody's.
#[test]
fn whoever_was_sent_away_says_nothing_more() {
    let mut l = Lounge::new();
    l.with(|host, around| host.host_joins(9, " ", around));
    let (ash, _) = l.joins(ASH, "Ash");
    l.joins(MIRA, "Mira");
    l.say(9, &LoungeWire::Kick(Kick { who: ash }));
    l.took(MIRA);
    let still = LoungeWire::Say(Say { text: "still here".into() });
    assert_eq!(l.refusal(ASH, &still), "Say hi first");
    assert!(!l.took(MIRA).into_iter().filter_map(said).any(|s| s.text == "still here"));
    // Nor is anything more told to them.
    l.took(ASH);
    l.say(MIRA, &LoungeWire::Say(Say { text: "hello".into() }));
    assert!(l.took(ASH).is_empty());
}

/// Two decks and no fewer begin a duel, and no two are shuffled alike.
#[test]
fn a_duel_waits_for_both_and_is_shuffled_by_chance() {
    let mut l = Lounge::new();
    let decks = l.table();
    let room = l.room();
    let mut seeds = HashSet::new();
    for _ in 0..3 {
        l.say(ASH, &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
        assert!(
            l.host.duel(&room).is_none() && !l.took(KIM).into_iter().filter_map(said).any(|s| s.nick == "The table")
        );
        l.say(MIRA, &LoungeWire::Ready(Ready { deck: decks[1].clone() }));
        seeds.insert(l.game().header.seed);
        l.opens();
        l.say(ASH, &LoungeWire::End);
    }
    assert!(seeds.len() == 3 && !seeds.contains(&0), "{seeds:?}");
}

/// One player left at the table is a player at the table: whoever watches does not end their duel.
#[test]
fn a_watcher_ends_no_duel_somebody_still_sits_at() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let room = l.room();
    l.say(MIRA, &LoungeWire::Stand);
    assert_eq!(l.host.lounge.rooms[0].seats.iter().filter(|s| s.member.is_some()).count(), 1);
    assert!(l.refusal(KIM, &LoungeWire::End).starts_with("Only a player at the table"));
    assert!(l.host.duel(&room).is_some());
}

/// Whoever has watched a duel with both hands in view takes no seat in it, a player who left it among them: held here, whatever
/// the friend's page asks. The next duel is everyone's.
#[test]
fn whoever_saw_both_hands_of_a_duel_takes_no_seat_in_it() {
    for by_the_lobby in [false, true] {
        let mut l = Lounge::new();
        let decks = l.table();
        l.deals(&decks);
        l.opens();
        let room = l.room();
        if by_the_lobby {
            l.say(MIRA, &LoungeWire::Enter(Enter { room: None }));
            assert!(!l.host.lounge.rooms[0].barred(&l.host.lounge.members[1].id), "the lobby shows no hand");
            l.say(MIRA, &LoungeWire::Enter(Enter { room: Some(room.clone()) }));
        } else {
            l.say(MIRA, &LoungeWire::Stand);
        }
        let seen = l.took(MIRA).into_iter().filter_map(update).next_back().expect("she watches");
        assert!(seen.view.seats[0].hand.iter().all(|c| c.code.is_some()), "with both hands in view");
        assert_eq!(l.refusal(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None })), SEEN);
        // Nor by going out and in, nor once her connection was away.
        l.say(MIRA, &LoungeWire::Enter(Enter { room: None }));
        l.say(MIRA, &LoungeWire::Enter(Enter { room: Some(room.clone()) }));
        assert_eq!(l.refusal(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None })), SEEN);
        // Nor whoever watched from the start. A newcomer who has seen nothing sits down from the lobby.
        assert_eq!(l.refusal(KIM, &LoungeWire::Sit(Sit { seat: 1, room: None })), SEEN);
        let (rin, _) = l.joins(8, "Rin");
        l.say(8, &LoungeWire::Sit(Sit { seat: 1, room: Some(room.clone()) }));
        assert_eq!(l.host.lounge.rooms[0].seats[1].member.as_ref(), Some(&rin));
        let shown: Vec<_> = l.took(8).into_iter().filter_map(update).collect();
        assert!(!shown.is_empty() && shown.iter().all(|u| u.view.seats[0].hand.iter().all(|c| c.code.is_none())));
        l.say(ASH, &LoungeWire::End);
        l.say(8, &LoungeWire::Stand);
        l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
        assert_eq!(l.host.lounge.rooms[0].seats[1].member.as_ref(), Some(&l.host.lounge.members[1].id));
    }
}

/// What that leaves as it was: a connection that is cut keeps its seat and comes back to it by its token, and somebody who
/// has not seen the other hand since they left sits down again.
#[test]
fn whoever_did_not_see_the_other_hand_sits_down_again() {
    let mira = |l: &Lounge| l.host.lounge.members[1].id.clone();
    let sits = |l: &Lounge| l.host.lounge.rooms[0].seated(&mira(l)) == Some(1);
    // Cut, and back by the token while the seat waits.
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.with(|host, around| host.gone(MIRA, around));
    l.wait(170);
    let token = l.tokens[&MIRA].clone();
    l.back(7, "", Some(&token));
    assert!(sits(&l) && !l.host.lounge.rooms[0].barred(&mira(&l)));
    l.wait(400);
    assert!(sits(&l), "and it waits no more: it is theirs");
    // Cut for longer than that, they are back in the lobby with nothing shown to them: the seat is theirs again while it is
    // empty, until they go in to watch.
    let (room, id) = (l.room(), mira(&l));
    l.took(7);
    l.with(|host, around| host.gone(7, around));
    l.wait(200);
    l.back(7, "", Some(&token));
    let back = l.host.lounge.member(&id).expect("back");
    assert!(back.room.is_none() && l.host.lounge.rooms[0].open(&id) == Some(1));
    let hands = l.took(7).into_iter().filter_map(update).count();
    assert_eq!(hands, 0, "no hand is shown to them on the way");
    l.say(7, &LoungeWire::Sit(Sit { seat: 1, room: Some(room.clone()) }));
    assert_eq!(l.host.lounge.rooms[0].seated(&id), Some(1));
    // The same for one who leaves by their own press; and who goes in to watch has seen both.
    l.say(7, &LoungeWire::Enter(Enter { room: None }));
    l.say(7, &LoungeWire::Enter(Enter { room: Some(room) }));
    assert_eq!(l.refusal(7, &LoungeWire::Sit(Sit { seat: 1, room: None })), SEEN);

    // Watchers see only what is face-up.
    let mut l = Lounge::new();
    let decks = l.table();
    l.with(|host, around| {
        host.host_joins(HOST_WINDOW, "Host", around);
        let room = host.lounge.rooms[0].id.clone();
        host.hear(HOST_WINDOW, LoungeWire::RoomSet(RoomSet { public_only: Some(true), ..set(&room) }), around);
    });
    l.deals(&decks);
    l.opens();
    l.say(MIRA, &LoungeWire::Stand);
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
    assert!(sits(&l));
    // Out to the lobby, and the room shows both hands before she is back: now she has seen them.
    l.say(MIRA, &LoungeWire::Stand);
    let room = l.room();
    l.say(HOST_WINDOW, &LoungeWire::RoomSet(RoomSet { public_only: Some(false), ..set(&room) }));
    assert_eq!(l.refusal(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None })), SEEN);

    // Before a hand is dealt: it is as the duel begins, and there is nothing to have seen till then.
    let mut l = Lounge::new();
    let decks = l.table();
    l.say(ASH, &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
    l.say(MIRA, &LoungeWire::Stand);
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: None }));
    l.say(MIRA, &LoungeWire::Ready(Ready { deck: decks[1].clone() }));
    assert!(sits(&l) && l.game().state.seats.iter().all(|s| !s.hand.is_empty()));
}

/// Nor by a way round: through another room, at the other seat when it falls empty, or by Ai sat down with their deck.
#[test]
fn there_is_no_way_round_to_a_seat_in_a_duel_that_was_watched() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let room = l.room();
    l.say(LEE, &LoungeWire::Enter(Enter { room: None }));
    l.say(LEE, &LoungeWire::Create(Create { name: "Elsewhere".into() }));
    let other = l.host.lounge.rooms[1].id.clone();
    l.say(MIRA, &LoungeWire::Enter(Enter { room: Some(other) }));
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 0, room: None }));
    l.say(MIRA, &LoungeWire::Enter(Enter { room: Some(room) }));
    l.say(ASH, &LoungeWire::Stand);
    for seat in [0, 1] {
        assert_eq!(l.refusal(MIRA, &LoungeWire::Sit(Sit { seat, room: None })), SEEN);
        let ai = AiSeat { seat, on: true, deck: Some(decks[1].clone()) };
        l.refusal(MIRA, &LoungeWire::AiSeat(ai));
    }
    for wire in [LoungeWire::Swap(Swap { yes: None }), LoungeWire::Swap(Swap { yes: Some(true) })] {
        assert_eq!(l.refusal(MIRA, &wire), "Sit down first");
    }
    assert!(l.host.lounge.rooms[0].seats.iter().all(neue_core::duel::lounge::rooms::Seat::empty));
}

// ---- messages made to hurt

/// Every object in `v` that says its kind, up to six of each.
fn kinds(v: &serde_json::Value, out: &mut BTreeMap<String, Vec<String>>) {
    match v {
        serde_json::Value::Array(all) => all.iter().for_each(|v| kinds(v, out)),
        serde_json::Value::Object(all) => {
            if let Some(kind) = all.get("t").and_then(|t| t.as_str()) {
                let of = out.entry(kind.to_string()).or_default();
                if of.len() < 6 {
                    of.push(v.to_string());
                }
            }
            all.values().for_each(|v| kinds(v, out));
        }
        _ => {}
    }
}

/// Every kind of message a friend's page sends, and every kind of move in it.
fn messages() -> Vec<String> {
    let mut good = hurt::documents("lounge-wire");
    good.extend(hurt::documents("duel-wire").iter().map(|wire| format!("{{\"t\":\"table\",\"wire\":{wire}}}")));
    // Every kind of move a duel was ever written with, asked by whoever it is.
    let mut moves = BTreeMap::new();
    for record in hurt::documents("duel-past").into_iter().chain(hurt::documents("duel-replays")) {
        kinds(&serde_json::from_str(&record).unwrap_or_default(), &mut moves);
    }
    assert!(moves.len() > 20, "{:?}", moves.keys());
    for of in moves.into_values().flatten() {
        good.push(format!("{{\"t\":\"table\",\"wire\":{{\"t\":\"intent\",\"seq\":1,\"actions\":[{of}]}}}}"));
    }
    good.retain(|text| lounge_wire::decode(text).is_some());
    assert!(good.len() > 40, "{} messages to begin with", good.len());
    good
}

/// Whatever number a friend's page tells of itself, the host goes on within a moment and holds no more than the message warrants.
#[test]
fn a_number_a_friend_tells_is_not_believed() {
    let dealt = || {
        let mut l = Lounge::new();
        let decks = l.table();
        l.deals(&decks);
        l.opens();
        l
    };
    let (mut l, mut known, mut asked) = (dealt(), BTreeSet::new(), 0);
    for (n, text) in messages().iter().enumerate() {
        // Which move it is is not told by its numbers' names.
        let kind = |of: &str| {
            format!("{} {of}", text.matches("\"t\":\"").count()) + &text.chars().take(90).collect::<String>()
        };
        for (of, text) in hurt::told(text) {
            let Some(wire) = lounge_wire::decode(&text).filter(|_| known.insert(kind(&of))) else { continue };
            let who = [ASH, MIRA, KIM][n % 3];
            let ((), took, more) = hurt::weighed(|| l.with(|host, around| host.hear(who, wire, around)));
            assert!(took.as_secs() < 4 && more < 512, "{of}: {took:?}, {more} MB: {}", &text[..text.len().min(300)]);
            l.heard.clear();
            asked += 1;
            if l.host.lounge.rooms.first().is_none_or(|room| l.host.duel(&room.id).is_none()) {
                l = dealt();
            }
        }
    }
    assert!(asked > 300, "{asked}");
}

/// Whoever has the passcode may send anything at all. Whatever two at a table and a watcher send beside their moves, the
/// host goes on and answers within a moment.
#[test]
fn a_message_made_to_hurt_stops_nothing() {
    let mut dice = Dice(hurt::seed());
    let good = messages();
    let mut l = Lounge::new();
    let mut decks = l.table();
    l.deals(&decks);
    l.opens();
    let mut heard = 0;
    for n in 0..hurt::cases(3_000) {
        let who = [ASH, MIRA, KIM][dice.of(3)];
        let (one, other) = (dice.pick(&good).clone(), dice.pick(&good).clone());
        let text = if n % 40 == 39 { hurt::large(&mut dice, &one) } else { hurt::bad(&mut dice, &one, &other) };
        let begun = std::time::Instant::now();
        let wire = lounge_wire::decode(&text);
        // Who leaves by a word well said has left.
        let Some(wire) = wire.filter(|w| !matches!(w, LoungeWire::Bye | LoungeWire::Stand | LoungeWire::Hi(_))) else {
            assert!(begun.elapsed().as_secs() < 2, "{n} took {:?} to read", begun.elapsed());
            continue;
        };
        heard += 1;
        l.with(|host, around| host.hear(who, wire, around));
        l.heard.clear();
        assert!(begun.elapsed().as_secs() < 2, "{n} took {:?}: {}", begun.elapsed(), &text[..text.len().min(300)]);
        // A duel that was ended, or a room left, is made again.
        let on = l.host.lounge.rooms.first().is_some_and(|room| l.host.duel(&room.id).is_some());
        if !on {
            l = Lounge::new();
            decks = l.table();
            l.deals(&decks);
            l.opens();
        }
    }
    assert!(heard > hurt::cases(3_000) / 10, "only {heard} were messages at all");
}

/// The largest a friend may send, of every kind that holds words or a list: each is answered, or refused, within a moment.
#[test]
fn the_largest_message_is_answered_within_a_moment() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let long = "a ".repeat(4_000_000);
    let list = |of: &str| vec![of; 8_000_000 / (of.len() + 1)].join(",");
    let ids = list("10001001");
    for text in [
        format!(r#"{{"t":"say","text":"{long}"}}"#),
        format!(r#"{{"t":"create","name":"{long}"}}"#),
        format!(r#"{{"t":"ask-ai","text":"{long}"}}"#),
        format!(r##"{{"t":"deck-save","name":"{long}","text":"#main\\n1"}}"##),
        format!(r##"{{"t":"deck-save","name":"One","text":"#main\\n{}"}}"##, ids.replace(',', "\\n")),
        format!(r##"{{"t":"check","text":"#main\\n{}"}}"##, ids.replace(',', "\\n")),
        format!(r#"{{"t":"side","main":[{ids}],"extra":[],"side":[]}}"#),
        format!(r#"{{"t":"table","wire":{{"t":"intent","seq":1,"actions":[{}]}}}}"#, list(r#"{"t":"draw","seat":0}"#)),
        format!(
            r#"{{"t":"table","wire":{{"t":"intent","seq":1,"actions":[{{"t":"chat","seat":0,"text":"{long}"}}]}}}}"#
        ),
        format!(r#"{{"t":"table","wire":{{"t":"hello","name":"{long}","main":[{ids}]}}}}"#),
    ] {
        let begun = std::time::Instant::now();
        let head = text[..60].to_string();
        for who in [ASH, KIM] {
            if let Some(wire) = lounge_wire::decode(&text) {
                l.with(|host, around| host.hear(who, wire, around));
            }
        }
        assert!(begun.elapsed().as_secs() < 8, "{head} took {:?}", begun.elapsed());
        let sent: usize = l.heard.values().flatten().map(|wire| lounge_wire::encode(wire).unwrap().len()).sum();
        assert!(sent < 4_000_000, "{head}: {sent} bytes were sent for it");
        l.heard.clear();
    }
    l.game();
}

/// A Deck laid open is answered to whoever opened it and to nobody else, and said again it is answered to nobody: it cost
/// everybody at the table the whole table each time. How much waits for a player is theirs alone.
#[test]
fn what_a_player_sets_for_their_own_screen_is_sent_to_nobody_else() {
    let mut l = Lounge::new();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let look = |open| LoungeWire::Table(Table { wire: Wire::Look(Look { open }) });
    for who in [ASH, MIRA, KIM] {
        l.took(who);
    }
    for (open, answers) in [(true, 1), (true, 0), (false, 1), (false, 0)] {
        l.say(MIRA, &look(open));
        let told: Vec<_> = l.took(MIRA).into_iter().filter_map(update).collect();
        assert_eq!(told.len(), answers, "{open}");
        assert!(told.iter().all(|u| u.deck.is_some() == open));
        assert!(l.took(ASH).is_empty() && l.took(KIM).is_empty());
    }
    let windows = SetWindows { windows: ALWAYS.into() };
    l.say(MIRA, &LoungeWire::Table(Table { wire: Wire::SetWindows(windows) }));
    assert!([ASH, MIRA, KIM].into_iter().all(|who| l.took(who).is_empty()));
    l.does(ASH, vec![life(0, 7000)]);
    assert_eq!(l.last(ASH, update).waiting_for, Some(1), "and it holds");
}

/// B1289: a player's page says how much waits for them as they sit down, before there is a duel. It was refused, and the duel dealt
/// asked them as it asks everybody; and whoever took a seat was asked as the one before them chose.
#[test]
fn how_much_waits_is_whoevers_who_sits_there() {
    let chooses = |l: &mut Lounge, who: u64, windows: &str| {
        l.took(who);
        l.say(who, &LoungeWire::Table(Table { wire: Wire::SetWindows(SetWindows { windows: windows.into() }) }));
        assert!(l.took(who).is_empty(), "nothing is said to it");
    };
    let mut l = Lounge::new();
    let decks = l.table();
    chooses(&mut l, MIRA, ALWAYS);
    chooses(&mut l, MIRA, "a word of nobody's");
    l.deals(&decks);
    l.opens();
    let asked = |l: &mut Lounge, to: i32| {
        l.does(ASH, vec![life(0, to)]);
        l.last(ASH, update).waiting_for
    };
    assert_eq!(asked(&mut l, 7000), Some(1), "every move waits for her");
    l.does(MIRA, vec![DuelAction::Answer(Answer { seat: 1, respond: false })]);
    // The seat is another's, who chose nothing.
    l.say(MIRA, &LoungeWire::Enter(Enter { room: None }));
    let (noa, _) = l.joins(KIM + 10, "Noa");
    let room = l.room();
    l.say(KIM + 10, &LoungeWire::Sit(Sit { seat: 1, room: Some(room) }));
    assert_eq!(l.host.lounge.rooms[0].seats[1].member.as_ref(), Some(&noa));
    assert_eq!(asked(&mut l, 6000), None);
    // Back at it, her page says what she chose by now; one of an older app says nothing where that is the usual.
    let room = l.room();
    l.say(KIM + 10, &LoungeWire::Enter(Enter { room: None }));
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: Some(room.clone()) }));
    assert_eq!(asked(&mut l, 5000), None);
    // Where she sits already, she sits down at nothing.
    chooses(&mut l, MIRA, ALWAYS);
    l.say(MIRA, &LoungeWire::Sit(Sit { seat: 1, room: Some(room) }));
    assert_eq!(asked(&mut l, 4000), Some(1));
}

/// B1271: a duel's record is a file of its id's name, and two rooms may be dealt in one millisecond.
#[test]
fn rooms_dealt_at_once_have_a_duel_of_their_own_each() {
    let mut l = Lounge::new();
    let mut dealt = Vec::new();
    for (name, two) in [("Den", [ASH, MIRA]), ("Loft", [KIM, LEE])] {
        for who in two {
            l.joins(who, &format!("{name} {who}"));
        }
        l.say(two[0], &LoungeWire::Create(Create { name: name.into() }));
        let room = l.host.lounge.rooms.iter().find(|r| r.name == name).expect("made").id.clone();
        l.say(two[1], &LoungeWire::Enter(Enter { room: Some(room.clone()) }));
        for (who, seat) in two.into_iter().zip([0, 1]) {
            l.say(who, &LoungeWire::Sit(Sit { seat, room: None }));
        }
        let decks = [l.deck(two[0], &deck(1)), l.deck(two[1], &deck(2))];
        l.say(two[0], &LoungeWire::Ready(Ready { deck: decks[0].clone() }));
        l.now.set(1_800_000_000_000);
        l.say(two[1], &LoungeWire::Ready(Ready { deck: decks[1].clone() }));
        dealt.push(l.host.duel(&room).expect("dealt").header.id.clone());
    }
    assert_eq!(dealt, ["lounge-1800000000001", "lounge-1800000000002"]);
}

// ---- a crash

/// The newest key and those of before; the host's clock is two hours ahead.
fn keeps(keys: &[[u8; 32]]) -> Keeps {
    Keeps { key: keys[0], older: keys[1..].to_vec(), away: None, zone: |_| 2 * 3_600_000 }
}

impl Lounge {
    /// A Lounge that keeps its rooms, as the app's own does.
    fn kept() -> Self {
        let mut l = Lounge::new();
        l.host.keeps_rooms(keeps(&[l.key]));
        l
    }

    /// The app ends in the middle of whatever is on, and the Lounge is opened `later` ms after: what the person is told.
    fn crashes(&mut self, later: i64) -> Vec<String> {
        let older = self.key;
        self.key = [older[0] + 1; 32];
        self.host = LoungeHost::new(Some(self.root.clone()), chance);
        self.host.keeps_rooms(keeps(&[self.key, older]));
        self.now.set(self.now.get() + later);
        self.heard.clear();
        self.unread = true;
        self.with(LoungeHost::resume);
        self.unread = false;
        std::mem::take(&mut self.host.unsaid)
    }

    fn files(&self) -> Vec<String> {
        self.root.files("lounge/rooms").unwrap_or_default()
    }
}

fn table_of(game: &DuelGame) -> String {
    neue_core::kotlinx::encode(&*game.state, &neue_core::duel::log::DuelCodec::JSON).unwrap()
}

/// LATER 60: what is on at a table is there again to the last move, for its two players and nobody else.
#[test]
fn a_duel_goes_on_after_a_crash_for_whoever_sat_there() {
    let mut l = Lounge::kept();
    let decks = l.table();
    assert!(l.files().is_empty(), "a room nobody plays in is nothing to keep");
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![DuelAction::Draw(Draw { seat: 0, n: 2 })]);
    l.does(MIRA, vec![life(1, 7_300)]);
    let (was, room, watched) = (l.game().clone(), l.room(), l.host.lounge.rooms[0].watched.clone());
    assert!(watched.len() == 2, "Kim and Lee have seen both hands");
    let tokens = l.tokens.clone();

    let file = l.files().pop().expect("a file");
    let held = String::from_utf8(l.root.read(&file).unwrap()).unwrap();
    let secret = was.state.cards.values().map(|c| c.code.to_string()).chain(tokens.values().cloned());
    for hidden in secret.chain([was.header.seed.to_string(), "Ash".into(), "Mira".into()]) {
        assert!(!held.contains(&hidden), "{hidden} is in {file}");
    }

    let told = l.crashes(60_000);
    assert!(matches!(&told[..], [one] if one.contains("Locals goes on where it was last kept")), "{told:?}");
    assert_eq!((l.room(), l.game().cursor, table_of(l.game())), (room.clone(), was.cursor, table_of(&was)));
    assert!(l.host.lounge.members.iter().all(|m| !m.online), "nobody is there yet");

    // Whoever comes first is no player for it: the seats wait, by whatever name they are asked for.
    let thief = 50;
    let why = l.refusal(thief, &hi("Ash", None));
    assert!(why.contains("already called Ash"), "{why}");
    l.joins(thief, "Passer");
    l.say(thief, &LoungeWire::Sit(Sit { seat: 0, room: Some(room.clone()) }));
    let heard = l.took(thief);
    assert!(
        heard.iter().any(|w| matches!(w, LoungeWire::Refused(r) if r.reason.contains("waits for Ash"))),
        "{heard:?}"
    );
    // Nor is a watcher of before: they have seen both hands.
    l.back(KIM, "Kim", Some(&tokens[&KIM]));
    assert!(l.host.lounge.rooms[0].barred(&l.host.lounge.members.iter().find(|m| m.nick == "Kim").unwrap().id));

    // Ash comes back by their token and nothing else: to their seat, their hand, and not the other's. They are told since when.
    l.say(ASH, &hi("", Some(&tokens[&ASH])));
    let heard = format!("{:?}", l.took(ASH));
    assert!(heard.contains("as it was last kept, at 00:13 by the host's clock"), "{heard}");
    l.back(MIRA, "", Some(&tokens[&MIRA]));
    l.say(ASH, &LoungeWire::Say(Say { text: "back".into() }));
    let seats: Vec<bool> =
        l.host.lounge.rooms[0].seats.iter().map(|s| s.held_until.is_none() && s.member.is_some()).collect();
    assert_eq!(seats, [true, true]);
    l.does(ASH, vec![life(0, 6_500)]);
    for (who, seat) in [(ASH, 0), (MIRA, 1)] {
        let theirs = may_see(l.game(), Some(seat), false);
        for wire in l.took(who) {
            let more: Vec<i32> = numbers(&wire).difference(&theirs).copied().collect();
            assert!(more.is_empty(), "{who} was sent {more:?}");
        }
    }
    assert_eq!(l.game().state.seats[0].lp, 6_500, "and the duel goes on");

    // Ended by its player, it is among the replays, and its file is gone.
    l.say(ASH, &LoungeWire::End);
    assert_eq!((l.host.kept.len(), l.files()), (1, Vec::new()));
}

/// A second crash loses no more than the first, and a seat nobody came back to is let go of after its time.
#[test]
fn a_seat_waits_a_quarter_of_an_hour_after_a_crash() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let was = table_of(l.game());
    let ash = l.tokens[&ASH].clone();
    l.crashes(1_000);
    l.crashes(1_000);
    assert_eq!(table_of(l.game()), was);
    l.wait(14 * 60);
    assert!(l.host.lounge.rooms[0].seats.iter().all(|s| s.member.is_some()), "{:?}", l.host.lounge.rooms[0].seats);
    l.back(ASH, "", Some(&ash));
    l.wait(2 * 60);
    let seats = &l.host.lounge.rooms[0].seats;
    assert!(seats[0].member.is_some() && seats[1].empty(), "{seats:?}");
}

/// A computer that sleeps after a crash lets nobody back meanwhile: its seats wait as long again, for whoever is not back yet.
#[test]
fn a_sleep_after_a_crash_begins_the_quarter_of_an_hour_anew() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    let ash = l.tokens[&ASH].clone();
    l.crashes(1_000);
    l.wait(60);
    l.back(ASH, "", Some(&ash));
    l.with(|host, around| host.gone(ASH, around));
    let sits = |l: &Lounge| [0, 1].map(|at| l.host.lounge.rooms[0].seats[at].member.is_some());
    l.now.set(l.now.get() + 60 * 60_000);
    l.wait(60);
    assert_eq!(sits(&l), [true, true]);
    l.wait(5 * 60);
    assert_eq!(sits(&l), [false, true], "who was back since has the usual three minutes");
    l.wait(8 * 60);
    assert_eq!(sits(&l), [false, true]);
    l.wait(3 * 60);
    assert!(l.host.lounge.rooms.is_empty() || sits(&l) == [false, false]);
}

/// The key is of one opening: what was found is sealed anew, and then the one of before is done with; a file of an earlier opening,
/// put back, makes no room stand.
#[test]
fn a_rooms_file_of_an_earlier_opening_opens_no_more() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    let file = l.files().pop().unwrap();
    let first = l.root.read(&file).unwrap();
    l.crashes(1_000);
    let second = l.root.read(&file).unwrap();
    assert!(l.host.older_keys_are_done() && !l.host.older_keys_are_done(), "once");
    assert!(first != second && l.host.lounge.rooms.len() == 1);
    // The app ends again: what is there is sealed with the newer.
    l.root.write(&file, &first).unwrap();
    assert!(matches!(&l.crashes(1_000)[..], [one] if one.contains("cannot be read")));
    assert!(l.host.lounge.rooms.is_empty());
}

/// What is not gone on with is not lost: an old room's duel is among the replays, and one that had just ended is written down once.
#[test]
fn a_room_that_is_too_old_is_a_replay_and_an_end_is_written_down() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    assert!(l.host.results.is_empty(), "an end stands a while first");
    let id = l.game().header.id.clone();
    let told = l.crashes(13 * 60 * 60_000);
    assert!(matches!(&told[..], [one] if one.contains("among your replays")), "{told:?}");
    assert!(l.host.lounge.rooms.is_empty() && l.files().is_empty());
    assert_eq!((l.host.kept.len(), l.host.results.len()), (1, 1));
    assert_eq!((l.host.kept[0].1.header.id.as_str(), l.host.results[0].id.as_str()), (id.as_str(), id.as_str()));

    // One gone on with is written down once its end has stood, and not again after another crash.
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![life(0, 0)]);
    l.crashes(1_000);
    l.wait(30);
    assert_eq!(l.host.results.len(), 1);
    l.crashes(1_000);
    l.wait(30);
    assert_eq!(l.host.results.len(), 0);
}

/// Between two games of a match, the score and the decks the players side from are there again.
#[test]
fn a_match_goes_on_after_a_crash_between_its_games() {
    let mut l = Lounge::kept();
    let decks = l.table();
    let room = l.room();
    l.say(ASH, &LoungeWire::RoomSet(RoomSet { best_of: Some(3), ..set(&room) }));
    l.deals(&decks);
    l.opens();
    l.does(ASH, vec![DuelAction::Concede(Concede { seat: 0 })]);
    l.wait(15);
    let score = l.host.lounge.rooms[0].score.clone().unwrap();
    assert!(score.siding && l.host.duel(&room).is_none());
    let tokens = l.tokens.clone();
    let (file, was) = (l.files().pop().unwrap(), l.key);
    let kept = l.root.read(&file).unwrap();
    l.crashes(1_000);
    assert_eq!(l.host.lounge.rooms[0].score.as_ref(), Some(&score));
    for who in [ASH, MIRA] {
        l.say(who, &hi("", Some(&tokens[&who])));
        let from = l.last(who, siding);
        assert_eq!((from.main.len(), from.game), (40, 2));
        let (main, extra, side) = (from.main, from.extra, from.side);
        l.say(who, &LoungeWire::Side(Side { main, extra, side, first: from.choose.then_some(true) }));
    }
    assert_eq!(l.game().state.seats[0].lp, 8_000, "the second game is dealt");
    // One that is too old is let go of, and that is said.
    l.root.write(&file, &kept).unwrap();
    l.key = was;
    let told = l.crashes(13 * 60 * 60_000);
    assert!(matches!(&told[..], [one] if one.contains("The match in Locals was between two of its games")), "{told:?}");
    assert!(l.host.lounge.rooms.is_empty() && l.files().is_empty());
}

/// A file sealed with another key, or cut short, is left as it is and said; a room of now is kept beside it.
#[test]
fn a_rooms_file_that_does_not_read_is_left_alone() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    let file = l.files().pop().unwrap();
    let was = l.root.read(&file).unwrap();
    l.key = [90; 32];
    let told = l.crashes(1_000);
    assert!(matches!(&told[..], [one] if one.contains("cannot be read")), "{told:?}");
    assert!(l.host.lounge.rooms.is_empty());
    l.tokens.clear();
    let decks = l.table();
    l.deals(&decks);
    assert_eq!((l.files().len(), l.root.read(&file).unwrap()), (2, was));
}

/// The Lounge closed as a person closes it leaves no room behind.
#[test]
fn a_lounge_that_is_closed_leaves_no_rooms_file() {
    let mut l = Lounge::kept();
    let decks = l.table();
    l.deals(&decks);
    l.opens();
    assert_eq!(l.files().len(), 1);
    l.with(LoungeHost::close);
    assert_eq!((l.files(), l.host.kept.len()), (Vec::new(), 1));
    assert!(l.crashes(1_000).is_empty() && l.host.lounge.rooms.is_empty());
}

/// Who has been at the Lounge, and one let go of: sent away with their decks, and somebody new when they come again (IMPROVEMENTS 120).
#[test]
fn whoever_was_here_is_listed_and_let_go_of_with_their_decks() {
    let mut l = Lounge::new();
    l.with(|host, around| host.host_joins(HOST_WINDOW, "Rowan", around));
    let (ash, token) = l.joins(ASH, "Ash");
    let (kim, _) = l.joins(KIM, "Kim");
    let theirs = [l.deck(ASH, &deck(1)), l.deck(ASH, &deck(2))];
    let kims = l.deck(KIM, &deck(3));
    let listed = |l: &Lounge| l.host.guests().into_iter().map(|g| (g.nick, g.decks)).collect::<Vec<_>>();
    assert_eq!(listed(&l), [("Kim".into(), 1), ("Ash".into(), 2)], "whoever came last first, and the host is no guest");
    let came = l.host.guests()[1].at;
    l.wait(60);
    l.with(|host, around| host.gone(ASH, around));
    assert!(l.host.guests()[1].at > came, "when they were last here is when they went");
    // Here, they are sent away and told why; what is Kim's stays.
    assert_eq!(l.back(5, "Ash", Some(&token)).0, ash);
    let mut done = Ok(());
    l.with(|host, around| done = host.lets_go(&ash, around));
    assert_eq!(done, Ok(()));
    let why = "Rowan removed you from this Lounge. Your name and decks here are deleted";
    assert!(l.took(5).iter().any(|w| matches!(w, LoungeWire::Rejected(r) if r.reason == why)) && l.shut.contains(&5));
    let kept = |l: &Lounge, who: &str, deck: &str| l.root.read(&format!("lounge/decks/{who}/{deck}.json")).is_ok();
    assert!(theirs.iter().all(|deck| !kept(&l, &ash, deck)) && kept(&l, &kim, &kims));
    assert!(l.host.lounge.members.iter().all(|m| m.id != ash));
    let (again, _) = l.back(6, "Ash", Some(&token));
    assert_ne!(again, ash, "they are somebody new");
    assert_eq!(listed(&l), [("Ash".into(), 0), ("Kim".into(), 1)]);

    // The same with the Lounge closed, whose file alone is there.
    l.with(LoungeHost::close);
    let of = |l: &Lounge| guests::of(Some(l.root.clone())).unwrap();
    assert_eq!(of(&l).len(), 2);
    guests::let_go(Some(l.root.clone()), &kim).unwrap();
    assert!(!kept(&l, &kim, &kims) && of(&l).iter().map(|g| &g.id).eq([&again]));
    // A list of a version that wrote no times reads, and one that does not read is left as it is.
    let list = "lounge/members.json";
    l.root.write(list, br#"[{"id":"m1","nick":"Lee","token":"00"}]"#).unwrap();
    assert_eq!((of(&l)[0].nick.as_str(), of(&l)[0].at), ("Lee", None));
    l.root.write(list, b"{").unwrap();
    assert!(guests::of(Some(l.root.clone())).is_err() && guests::let_go(Some(l.root.clone()), "m1").is_err());
    assert_eq!(l.root.read(list).unwrap(), b"{");
}

/// Whom a browser's cookie names counts where its page says nobody (B1474), and nobody comes in without a name or a face.
#[test]
fn a_cookie_names_whoever_the_page_does_not() {
    let mut l = Lounge::new();
    let (ash, ashs) = l.joins(ASH, "Ash");
    let (mira, miras) = l.joins(MIRA, "Mira");
    let mut n = 50;
    let mut comes = |l: &mut Lounge, cookie: &str, nick: &str, token: Option<&str>| {
        n += 1;
        l.host.came(n, cookie.into());
        l.say(n, &hi(nick, token));
        l.last(n, |w| match w {
            LoungeWire::Welcome(w) => Some(Ok((w.you, w.token))),
            LoungeWire::Refused(r) => Some(Err(r.reason)),
            _ => None,
        })
    };
    assert_eq!(comes(&mut l, &ashs, "", None), Ok((ash.clone(), ashs.clone())));
    assert_eq!(comes(&mut l, &ashs, "", Some(&miras)), Ok((mira, miras.clone())), "the page's own is the newer");
    let (new, token) = comes(&mut l, &ashs, "Zed", Some("nobodys")).unwrap();
    assert!(new != ash && token != ashs, "one it kept that nobody knows is no reason to look further");
    assert_eq!(comes(&mut l, "nobodys", "", None), Err("Type a name first".into()));
    let (new, token) = comes(&mut l, "nobodys", "Kit", None).unwrap();
    assert!(new != ash && token != "nobodys");
    // The door is told whom the Lounge knows, as often as that changes.
    let friends = l.host.friends().unwrap();
    assert!(friends.contains(&neue_core::sync::sha256::hex_text(&ashs)) && l.host.friends().is_none());
    l.with(|host, around| host.lets_go(&ash, around).unwrap());
    assert_eq!(l.host.friends().unwrap().len(), friends.len() - 1);
}
