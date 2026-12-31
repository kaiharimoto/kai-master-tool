//! Ai at the Lounge's tables (`LoungeAiTest`, `docs/LOUNGE.md`, L5), through the host and the app's own sessions, over made-up
//! models whose every request is kept and read: nothing of a seat or of a conversation reaches another but by the table, the
//! day's tokens are held, a room Ai is not let into asks no model, and what one player asks alone is answered to them alone.

#![allow(clippy::unwrap_used)]

use neue_pages_common as common;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::players::{Script, connected};
use common::window::Window;
use neue_core::duel::action::{DuelAction, GoFirst, OpeningRoll};
use neue_core::duel::log::DuelGame;
use neue_core::duel::lounge::lounge_wire::{
    self, AiSeat, AskAi, Create, DeckSave, Enter, Hi, LoungeWire, Ready, RoomSet, Sit, Table, Talk,
};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::net::duel_wire::{Intent, Wire};
use neue_core::duel::opening::Opening;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::lounge::host::{Around, LoungeHost};
use neue_pages::lounge::speaker::{Players, rules};
use neue_pages::pages::duel::duels::Duels;

const KAI: u64 = 9;
const ASH: u64 = 1;
const MIRA: u64 = 2;
const KIM: u64 = 3;
/// Two decks' cards, by the names they are read by.
const NAMES: [&str; 2] = ["Paper Lantern", "Tin Whistle"];

fn mixed(n: u64) -> u64 {
    let mut z = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    (z ^ (z >> 27)) ^ (z >> 31)
}

fn chance() -> u64 {
    static ASKED: AtomicU64 = AtomicU64::new(1);
    mixed(ASKED.fetch_add(1, Ordering::SeqCst))
}

fn code(deck: i32, i: i32) -> i32 {
    900_000_100 + 100 * deck + i
}

fn cards() -> Vec<Card> {
    let one = |deck: i32, name: &str, i: i32| Card {
        id: CardId(code(deck, i)),
        name: format!("{name} {i}"),
        type_name: "Normal Monster".into(),
        frame_type: "normal".into(),
        description: "A made-up card.".into(),
        atk: Some(1_500),
        def: Some(1_000),
        level: Some(4),
        ..Card::default()
    };
    (0..).zip(NAMES).flat_map(|(deck, name)| (1..=20).map(move |i| one(deck, name, i))).collect()
}

/// Forty cards of one of the two decks.
fn deck(of: i32) -> String {
    let main: Vec<String> = (1..=20).flat_map(|i| [code(of, i).to_string(), code(of, i).to_string()]).collect();
    format!("#main\n{}\n#extra\n!side\n", main.join("\n"))
}

struct Room {
    window: Window,
    host: LoungeHost,
    now: Cell<i64>,
    script: Arc<Script>,
    rules: MatchRules,
    heard: BTreeMap<u64, Vec<LoungeWire>>,
}

impl Room {
    /// kai and three friends in one room, Ai let into it.
    fn new() -> Self {
        let mut window = Window::bare(Form::Desk, (1280, 800), 1.0);
        let app = &mut window.hands.app;
        app.zone = |_| 0;
        app.builder.renew_pool(CardIndex::build(cards()));
        let script = connected(app);
        let host = LoungeHost::new(app.folder.clone(), chance);
        let mut room = Room {
            window,
            host,
            now: Cell::new(1_700_000_000_000),
            script,
            rules: MatchRules { pace_ms: 0, ..rules() },
            heard: BTreeMap::new(),
        };
        room.with(|host, around| host.host_joins(KAI, "kai", around));
        for (who, nick) in [(ASH, "Ash"), (MIRA, "Mira"), (KIM, "Kim")] {
            room.say(who, &LoungeWire::Hi(Hi { nick: nick.into(), token: None, proto: lounge_wire::PROTO }));
        }
        room.say(ASH, &LoungeWire::Create(Create { name: "Den".into() }));
        for who in [MIRA, KIM, KAI] {
            let den = room.id();
            room.say(who, &LoungeWire::Enter(Enter { room: Some(den) }));
        }
        room.sets(RoomSet { ai: Some(true), ..room.set() });
        room
    }

    fn with<R>(&mut self, does: impl FnOnce(&mut LoungeHost, &Around<'_>) -> R) -> R {
        self.now.set(self.now.get() + 1);
        let app = &self.window.hands.app;
        let duels = app.held::<Duels>().unwrap();
        let on = app.settings().ai.enabled;
        let mut ai = on.then(|| Players::of(app, duels));
        if let Some(players) = &mut ai {
            players.rules = self.rules.clone();
        }
        let catalog = duels.pool(app);
        let around = Around { now: self.now.get(), catalog: &catalog, cards: None, rules: None, mark: 0, ai };
        let done = does(&mut self.host, &around);
        for (to, wire) in self.host.told() {
            self.heard.entry(to).or_default().extend(wire);
        }
        done
    }

    fn say(&mut self, who: u64, wire: &LoungeWire) {
        let wire = lounge_wire::decode(&lounge_wire::encode(wire).unwrap()).unwrap();
        self.with(|host, around| host.hear(who, wire, around));
    }

    fn id(&self) -> String {
        self.host.lounge.rooms[0].id.clone()
    }

    fn set(&self) -> RoomSet {
        let room = self.id();
        RoomSet { room, ai: None, public_only: None, best_of: None, legal_only: None, ai_strength: None }
    }

    fn sets(&mut self, set: RoomSet) {
        self.say(KAI, &LoungeWire::RoomSet(set));
    }

    fn took(&mut self, who: u64) -> Vec<LoungeWire> {
        self.heard.remove(&who).unwrap_or_default()
    }

    fn refusal(&mut self, who: u64, wire: &LoungeWire) -> String {
        self.took(who);
        self.say(who, wire);
        let why = |w| match w {
            LoungeWire::Refused(r) => Some(r.reason),
            LoungeWire::Table(Table { wire: Wire::Refused(r) }) => Some(r.reason),
            _ => None,
        };
        self.took(who).into_iter().find_map(why).unwrap_or_default()
    }

    fn brings(&mut self, who: u64, of: i32, library: Option<&str>) -> String {
        self.took(who);
        let (name, library) = (format!("Deck {of}"), library.map(str::to_string));
        self.say(who, &LoungeWire::DeckSave(DeckSave { id: None, name, text: deck(of), library }));
        let id = |w| if let LoungeWire::Deck(d) = w { Some(d.id) } else { None };
        self.took(who).into_iter().find_map(id).expect("kept")
    }

    fn ai_sits(&mut self, who: u64, seat: i32, of: i32, library: Option<&str>) {
        let deck = Some(self.brings(who, of, library));
        self.say(who, &LoungeWire::AiSeat(AiSeat { seat, on: true, deck }));
        assert!(self.host.lounge.rooms[0].seats[usize::try_from(seat).unwrap()].ai, "{:?}", self.took(who));
    }

    fn sits(&mut self, who: u64, seat: i32, of: i32) {
        let deck = self.brings(who, of, None);
        self.say(who, &LoungeWire::Sit(Sit { seat, room: None }));
        self.say(who, &LoungeWire::Ready(Ready { deck }));
    }

    fn does(&mut self, who: u64, action: DuelAction) {
        self.say(who, &LoungeWire::Table(Table { wire: Wire::Intent(Intent::new(1, vec![action], false)) }));
    }

    fn game(&self) -> Option<&DuelGame> {
        self.host.duel(&self.id())
    }

    /// What Ai's threads tell is heard, until `done`.
    fn until(&mut self, what: &str, done: impl Fn(&Self) -> bool) {
        let begun = Instant::now();
        while !done(self) {
            assert!(begun.elapsed() < Duration::from_mins(1), "{what} never came: {:?}", self.log());
            self.with(LoungeHost::hear_ai);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Time for whatever is wrong to happen.
    fn a_while(&mut self) {
        for _ in 0..60 {
            self.with(LoungeHost::hear_ai);
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// The notes of the duel's log.
    fn log(&self) -> Vec<String> {
        let notes = self.game().into_iter().flat_map(|g| &g.entries);
        notes.filter_map(|e| if let DuelAction::Note(n) = &e.action { Some(n.text.clone()) } else { None }).collect()
    }

    /// Ash at the first seat rolls for herself and lets Ai go first when she wins.
    fn ash_opens(&mut self) {
        let given_up = Instant::now() + Duration::from_mins(3);
        loop {
            let opening = self.game().unwrap().state.opening.clone();
            let Some(opening) = opening.filter(|o| !o.decided()) else { return };
            // Ai won the roll and is asked who goes first, and its model does not answer.
            if self.script.stuck.load(Ordering::SeqCst) && self.script.count() > 0 {
                return;
            }
            match opening.winner {
                Some(0) => self.does(ASH, DuelAction::GoFirst(GoFirst { seat: 0, first: false })),
                None if opening.waits_on(0) => {
                    self.does(ASH, DuelAction::OpeningRoll(OpeningRoll { seat: 0, values: vec![], toss: None }));
                }
                _ => {}
            }
            assert!(Instant::now() < given_up, "nobody went first");
            self.with(LoungeHost::hear_ai);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn asks(&mut self, who: u64, text: &str, private: bool) {
        self.say(who, &LoungeWire::AskAi(AskAi { text: text.into(), private }));
    }

    fn talk(&self, who: u64) -> Option<&Talk> {
        let talk = |w: &'_ LoungeWire| matches!(w, LoungeWire::Talk(_));
        match self.heard.get(&who)?.iter().rfind(|w| talk(w))? {
            LoungeWire::Talk(talk) => Some(talk),
            _ => None,
        }
    }

    /// Everything a connection was sent, as it was written to it.
    fn read(&self, who: u64) -> String {
        let all = self.heard.get(&who).into_iter().flatten();
        all.map(|w| lounge_wire::encode(w).unwrap()).collect::<Vec<_>>().join("\n")
    }

    fn answered(&mut self, who: u64, n: usize) {
        self.until("the answer", |r| r.talk(who).is_some_and(|t| t.entries.len() >= n && !t.thinking));
    }

    fn spend(&self) -> String {
        let root = self.window.hands.app.folder.as_ref().unwrap();
        root.read("lounge/ai-spend.json").map(|b| String::from_utf8(b).unwrap()).unwrap_or_default()
    }

    fn tokens(&self) -> i64 {
        let kept = self.spend();
        let digits = kept.split("tokens\":").nth(1).unwrap_or("0").trim_end_matches('}');
        digits.parse().unwrap()
    }

    /// Something else happens in the Lounge, by which what was spent is written down.
    fn spends(&mut self, more_than: i64) {
        let begun = Instant::now();
        while self.tokens() <= more_than {
            assert!(begun.elapsed() < Duration::from_mins(1), "nothing was written down: {}", self.spend());
            self.say(KAI, &LoungeWire::Decks);
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn cap(&mut self, tokens: i64) {
        self.window.hands.app.update_settings(|s| s.lounge.ai_daily_tokens = tokens);
    }
}

#[test]
fn ai_takes_its_seat_plays_its_turn_and_hands_it_back() {
    let mut r = Room::new();
    r.sets(RoomSet { ai: Some(false), ..r.set() });
    let nothing = LoungeWire::AiSeat(AiSeat { seat: 1, on: true, deck: Some("nothing".into()) });
    assert_eq!(r.refusal(ASH, &nothing), "Ai is not on in this room: kai turns it on");
    r.sets(RoomSet { ai: Some(true), ai_strength: Some("max".into()), ..r.set() });
    assert_eq!(r.refusal(ASH, &nothing), "That deck is gone");
    // A friend cannot claim one of the person's library decks.
    r.ai_sits(ASH, 1, 1, Some("kais-deck"));
    r.sits(ASH, 0, 0);
    r.ash_opens();
    r.until("Ash's turn", |r| r.game().is_some_and(|g| g.state.turn == 2 && g.state.active == 0));
    r.a_while();
    let names: Vec<&str> = r.game().unwrap().header.seats.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Ash", "Ai"]);
    let read = r.script.read_by(0);
    assert!(read.contains(NAMES[1]) && !read.contains(&format!("{} ", NAMES[0])), "its own hand and none of hers");
    assert!(read.contains("Ash") && !read.contains("What is known of"), "a friend's deck is played blind");
    assert_eq!(r.script.models.load(Ordering::SeqCst), 1, "one session a seat");
    // Her move is hers: Ai waits on it, and has its own when she ends her turn.
    let asked = r.script.count();
    r.a_while();
    assert_eq!(r.script.count(), asked);
    r.does(ASH, DuelAction::EndTurn);
    r.until("Ai's next turn", |r| r.game().is_some_and(|g| g.state.turn == 4));
    assert!(r.script.count() > asked);
    assert!(r.spend().contains("\"day\":\"2023-11-14\""), "{}", r.spend());
    // The duel ended, its session is let go of.
    r.say(ASH, &LoungeWire::End);
    let since = Instant::now();
    while r.script.let_go.load(Ordering::SeqCst) < 1 {
        assert!(since.elapsed() < Duration::from_secs(20), "it was never let go of");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn two_seats_of_ais_share_nothing_but_the_table() {
    let mut r = Room::new();
    r.sets(RoomSet { best_of: Some(3), ..r.set() });
    *r.script.plays.lock().unwrap() = vec!["end", "end", "m1;bp;lp opp -8000"];
    r.ai_sits(KAI, 0, 0, Some("lanterns"));
    r.ai_sits(KAI, 1, 1, Some("whistles"));
    r.until("the first game's end", |r| r.game().is_some_and(|g| g.state.seats.iter().any(|s| s.lp <= 0)));
    let decks: Vec<_> = r.game().unwrap().header.seats.iter().map(|s| s.deck_id.clone()).collect();
    assert_eq!(decks, [None, None], "no game of Ai's is one the person played with a deck of theirs");
    let known = |deck: &str| r.script.told(&format!("What is known of {deck}"));
    let (lanterns, whistles) = (known("lanterns"), known("whistles"));
    assert!(lanterns.len() == 1 && whistles.len() == 1 && lanterns != whistles, "{lanterns:?} {whistles:?}");
    for (model, own) in [(lanterns[0], 0), (whistles[0], 1)] {
        let read = r.script.read_by(model);
        assert!(read.contains(&format!("{} ", NAMES[own])), "it reads its own hand");
        assert!(!read.contains(&format!("{} ", NAMES[1 - own])), "it was sent a card of the other's");
        assert!(!read.contains(["What is known of whistles", "What is known of lanterns"][own]));
    }
    // The table puts the game away once its end has stood, and deals the next to sessions of their own.
    let first = r.game().unwrap().header.id.clone();
    r.now.set(r.now.get() + 20_000);
    r.with(LoungeHost::tick);
    let second = r.game().expect("the next game");
    assert!(second.header.id != first && !second.header.opening_roll);
    r.until("its play", |r| r.game().is_some_and(|g| g.state.turn >= 3));
    assert_eq!(r.script.models.load(Ordering::SeqCst), 4);
}

/// Both throw, and whoever wins goes first.
fn both_open(r: &mut Room) {
    while let Some(o) = r.game().unwrap().state.opening.clone().filter(|o| !o.decided()) {
        for (seat, who) in [(0, ASH), (1, MIRA)] {
            match o.winner {
                Some(winner) if winner == seat => r.does(who, DuelAction::GoFirst(GoFirst { seat, first: true })),
                None if o.waits_on(seat) => {
                    r.does(who, DuelAction::OpeningRoll(OpeningRoll { seat, values: vec![], toss: None }));
                }
                _ => {}
            }
        }
    }
}

/// A duel on between Ash and Mira, Kim watching.
fn dealt() -> Room {
    let mut r = Room::new();
    r.sits(ASH, 0, 0);
    r.sits(MIRA, 1, 1);
    both_open(&mut r);
    r.sets(RoomSet { public_only: Some(true), ..r.set() });
    r.script.looks.store(true, Ordering::SeqCst);
    r
}

#[test]
fn what_one_player_asks_alone_reaches_them_alone() {
    let mut r = dealt();
    for who in [ASH, MIRA, KIM, KAI] {
        r.took(who);
    }
    r.asks(ASH, "What is on the field?", false);
    r.answered(KIM, 2);
    let heard: Vec<(String, bool)> = r.talk(KIM).unwrap().entries.iter().map(|e| (e.who.clone(), e.ai)).collect();
    assert_eq!(heard, [("Ash".into(), false), ("Ai".into(), true)]);
    let public = r.script.read_by(0);
    assert!(NAMES.iter().all(|name| !public.contains(&format!("{name} "))), "the room sees nobody's hand");
    assert!(r.read(KIM).contains("\"streaming\":\"Heard: \""), "it is read as it is written");

    for who in [ASH, KIM, KAI] {
        r.took(who);
    }
    r.asks(MIRA, "Which do I keep, quietly?", true);
    r.answered(MIRA, 4);
    for who in [ASH, KIM, KAI] {
        assert!(r.talk(who).is_none(), "{who} is not even told that something was asked");
    }
    let alone = r.script.read_by(1);
    assert!(alone.contains(&format!("{} ", NAMES[1])), "it answers with her seat's eyes");
    assert!(!alone.contains(&format!("{} ", NAMES[0])) && !alone.contains("What is on the field?"));
    let last = r.talk(MIRA).unwrap().entries.last().unwrap().clone();
    assert!(last.ai && last.to.is_some() && last.text.contains("quietly"), "{last:?}");
    // The others go on asking, and somebody comes back into the room: neither the question nor its answer is ever sent.
    r.asks(ASH, "And now?", false);
    r.answered(ASH, 4);
    let den = r.id();
    r.say(KIM, &LoungeWire::Enter(Enter { room: None }));
    r.say(KIM, &LoungeWire::Enter(Enter { room: Some(den) }));
    for who in [ASH, KIM, KAI] {
        assert!(!r.read(who).contains("quietly"), "{who} was told it");
    }
    assert!(!r.script.read_by(0).contains("quietly"), "the room's conversation knows nothing of hers");
    // Whoever has no seat has nothing to be told alone, and what they meant so is not made the room's to hear.
    let alone = LoungeWire::AskAi(AskAi { text: "Who is ahead?".into(), private: true });
    assert_eq!(r.refusal(KIM, &alone), "Only a player at the table asks for themselves alone");
    r.asks(KIM, "Who is ahead?", false);
    r.answered(ASH, 6);
    assert!(r.talk(ASH).unwrap().entries.iter().all(|e| e.to.is_none()));
}

/// The seat is hers still, and the duel another: what she asked in the last one reads nothing of the hand she has now.
#[test]
fn a_question_sees_by_its_seat_in_its_own_duel_alone() {
    let mut r = dealt();
    r.script.holds.store(true, Ordering::SeqCst);
    r.asks(MIRA, "What have I?", true);
    r.until("the question", |r| r.script.count() == 1);
    r.say(MIRA, &LoungeWire::End);
    r.sits(ASH, 0, 0);
    r.sits(MIRA, 1, 1);
    both_open(&mut r);
    r.script.holds.store(false, Ordering::SeqCst);
    r.answered(MIRA, 2);
    let sent = r.script.all();
    let hers = |words: &str| words.matches(&format!("{} ", NAMES[1])).count();
    assert_eq!((sent.len(), hers(&sent[0].1) > 0), (2, true));
    assert_eq!(hers(&sent[1].1), hers(&sent[0].1), "only what she was shown as she asked");
}

/// While it is written, too: whoever comes into the room meanwhile is not even told that Ai is answering.
#[test]
fn an_answer_to_one_player_is_written_before_nobody_else() {
    let mut r = dealt();
    r.script.looks.store(false, Ordering::SeqCst);
    r.script.holds.store(true, Ordering::SeqCst);
    r.asks(MIRA, "Which do I keep, quietly?", true);
    r.until("its first words", |r| r.talk(MIRA).is_some_and(|t| t.streaming.is_some()));
    let den = r.id();
    r.say(KIM, &LoungeWire::Enter(Enter { room: None }));
    r.say(KIM, &LoungeWire::Enter(Enter { room: Some(den) }));
    let shown = r.talk(KIM).expect("the room's talk as she comes in");
    assert_eq!((shown.entries.len(), shown.thinking, &shown.streaming), (0, false, &None));
    r.script.holds.store(false, Ordering::SeqCst);
    r.answered(MIRA, 2);
}

/// Her question is answered by a table she no longer sits at: what it reads there is what everyone sees.
#[test]
fn a_seat_left_while_ai_answers_is_seen_through_no_more() {
    let mut r = dealt();
    r.script.holds.store(true, Ordering::SeqCst);
    r.asks(MIRA, "What have I?", true);
    r.until("the question", |r| r.script.count() == 1);
    r.say(MIRA, &LoungeWire::Stand);
    r.script.holds.store(false, Ordering::SeqCst);
    r.answered(MIRA, 2);
    let sent = r.script.all();
    let looked = sent.last().unwrap().1.split("asks: What have I?").nth(1).unwrap().to_string();
    let hand = looked.matches(&format!("{} ", NAMES[1])).count();
    let first = sent[0].1.matches(&format!("{} ", NAMES[1])).count();
    assert!(sent.len() == 2 && first > 0 && hand == first, "only what she was shown as she asked: {first}, {hand}");
}

#[test]
fn the_days_tokens_are_held() {
    let mut r = dealt();
    r.cap(1_000);
    r.script.costs.store(600, Ordering::SeqCst);
    r.asks(ASH, "One?", false);
    r.answered(ASH, 2);
    assert_eq!(r.spend(), "{\"day\":\"2023-11-14\",\"tokens\":1200}", "both of its requests");
    let ask = LoungeWire::AskAi(AskAi { text: "Two?".into(), private: false });
    let over = "today's Ai budget is spent (1k tokens); it comes back tomorrow";
    assert_eq!(r.refusal(ASH, &ask), over);
    assert_eq!(r.host.lounge.ai_off, None);
    assert!(r.read(KIM).contains(over), "and everybody is told why");
    // Neither another room's table nor the app begun again has more of it.
    r.host = LoungeHost::new(r.window.hands.app.folder.clone(), chance);
    r.with(|host, around| {
        host.host_joins(KAI, "kai", around);
        host.hear(KAI, LoungeWire::Create(Create { name: "Other".into() }), around);
    });
    r.sets(RoomSet { ai: Some(true), ..r.set() });
    let deck = Some(r.brings(KAI, 0, None));
    assert_eq!(r.refusal(KAI, &LoungeWire::AiSeat(AiSeat { seat: 0, on: true, deck })), over);
    assert_eq!(r.refusal(KAI, &ask), over);
    assert_eq!(r.script.count(), 2);
    // Tomorrow it starts at nothing.
    r.now.set(r.now.get() + 86_400_000);
    r.asks(KAI, "Two?", false);
    r.answered(KAI, 2);
    assert_eq!(r.spend(), "{\"day\":\"2023-11-15\",\"tokens\":1200}");
}

#[test]
fn a_table_stops_where_the_days_tokens_run_out() {
    let mut r = Room::new();
    r.cap(1_000);
    r.script.costs.store(1_000, Ordering::SeqCst);
    r.ai_sits(KAI, 0, 0, None);
    r.ai_sits(KAI, 1, 1, None);
    r.until("the end of it", |r| !r.log().is_empty());
    r.a_while();
    let why = "Ai stops here: today's Ai budget is spent (1k tokens); it comes back tomorrow";
    assert_eq!(r.log(), [why], "said once");
    assert_eq!(r.script.told("").len(), 1, "the other seat was never asked");
}

/// Let go of while a model still answers: its request ended, and what was spent before it counted.
#[test]
fn a_duel_ended_while_ai_thinks_has_spent_what_it_spent() {
    let mut r = dealt();
    r.script.costs.store(700, Ordering::SeqCst);
    r.asks(ASH, "One?", false);
    r.until("its first request", |r| r.script.count() == 2);
    r.with(LoungeHost::close);
    assert!(r.tokens() > 700, "the one answered, and the one that was not: {}", r.spend());
}

/// A request nobody waits for any more is counted by its size, and so is one whose provider never says.
#[test]
fn every_request_is_counted_however_it_ends() {
    let mut r = Room::new();
    r.script.stuck.store(true, Ordering::SeqCst);
    r.ai_sits(KAI, 0, 0, None);
    r.ai_sits(KAI, 1, 1, None);
    r.until("its cue", |r| r.script.count() == 1);
    assert_eq!(r.spend(), "");
    r.say(KAI, &LoungeWire::End);
    r.spends(500);

    let mut r = dealt();
    r.script.silent.store(true, Ordering::SeqCst);
    r.asks(ASH, "One?", false);
    r.answered(ASH, 2);
    assert!(r.tokens() > 500, "{}", r.spend());
    // One that is under way counts already, so that no more is begun than the day has.
    r.script.stuck.store(true, Ordering::SeqCst);
    r.cap(r.tokens() + 100);
    r.asks(ASH, "Two?", false);
    r.until("the question", |r| r.script.count() == 3);
    let more = LoungeWire::AskAi(AskAi { text: "Three?".into(), private: true });
    assert!(r.refusal(MIRA, &more).starts_with("today's Ai budget is spent"));
}

/// A duel of Ash's against Ai, which is at its first turn and has not answered yet.
fn thinking() -> Room {
    let mut r = Room::new();
    r.sits(ASH, 0, 0);
    r.ai_sits(KAI, 1, 1, None);
    r.script.stuck.store(true, Ordering::SeqCst);
    r.ash_opens();
    r.until("its cue", |r| r.script.count() == 1);
    r
}

/// Ash hands her turn over whenever it is hers, until `done`: Ai is owed a move again.
fn ash_plays_on(r: &mut Room, done: impl Fn(&Room) -> bool) {
    for _ in 0..100 {
        r.a_while();
        if done(r) {
            return;
        }
        if r.game().is_some_and(|g| g.state.active == 0 && g.state.opening.as_ref().is_none_or(Opening::decided)) {
            r.does(ASH, DuelAction::EndTurn);
        }
    }
    panic!("it never came: {:?}", r.log());
}

/// Turned off, or its connection taken away, while Ai thinks at a table (B1335): whoever sits across is told why it stopped,
/// nothing more is asked, and the duel stands: Ai's seat has not lost it.
#[test]
fn a_friend_is_told_why_ai_stopped_as_the_person_turned_it_off() {
    let (off, none) = ((false, "Ai is off on kai's computer"), (true, "kai has no Ai connection set up"));
    // Before it says a word, and in the middle of its words.
    for (speaks, (removed, why)) in [(false, off), (false, none), (true, off), (true, none)] {
        let mut r = thinking();
        r.script.speaks.store(speaks, Ordering::SeqCst);
        r.window.hands.app.update_settings(
            |s| {
                if removed { s.ai.connections = Vec::new() } else { s.ai.enabled = false }
            },
        );
        r.script.stuck.store(false, Ordering::SeqCst);
        ash_plays_on(&mut r, |r| !r.log().is_empty());
        let asked = r.script.count();
        r.a_while();
        assert_eq!(r.log(), [format!("Ai stops here: {why}")], "said once, and nothing else of it");
        assert!(r.read(ASH).contains(&format!("Ai stops here: {why}")), "Ash is told");
        assert_eq!(r.script.count(), asked, "nothing more is asked");
        assert!(r.game().is_some_and(|g| g.state.conceded.is_none()), "nobody has lost it");
    }
}

/// Not let into the room any more while it thinks at the table there: what it says then moves nothing, and its session is let go of.
#[test]
fn ai_let_out_of_a_room_moves_nothing_more_there() {
    let mut r = thinking();
    let (asked, was) = (r.script.count(), r.game().unwrap().cursor);
    r.sets(RoomSet { ai: Some(false), ..r.set() });
    r.script.stuck.store(false, Ordering::SeqCst);
    r.a_while();
    assert_eq!((r.script.count(), r.game().map(|g| g.cursor)), (asked, Some(was)));
    let since = Instant::now();
    while r.script.let_go.load(Ordering::SeqCst) < 1 {
        assert!(since.elapsed() < Duration::from_secs(20), "it was never let go of");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Its connection taken away while the person has another: Ai's seat goes on with that one, from the table as it is.
#[test]
fn ai_goes_on_with_the_connection_the_person_has_now() {
    let mut r = thinking();
    r.rules.failures = 1;
    let asked = r.script.count();
    r.asks(ASH, "One?", false);
    r.until("the question", |r| r.script.count() > asked);
    r.window.hands.app.update_settings(|s| {
        s.ai.connections[0].id = "d".into();
        s.ai.active = Some("d".into());
    });
    r.script.stuck.store(false, Ordering::SeqCst);
    let sat = |r: &Room| r.script.told("playing one seat").len();
    ash_plays_on(&mut r, |r| sat(r) > 1);
    assert_eq!(sat(&r), 2, "another model at its seat");
    assert_eq!(r.log(), Vec::<String>::new());
    // An answer that came whole is told; what is asked next cannot be, and whatever is asked after it is.
    r.answered(ASH, 2);
    r.asks(ASH, "Two?", false);
    r.answered(ASH, 4);
    let said = r.talk(ASH).unwrap().entries[3].text.clone();
    assert_eq!(said, "(No answer: the connection it ran on was removed.)");
    r.asks(ASH, "Three?", false);
    r.answered(ASH, 6);
    assert!(r.talk(ASH).unwrap().entries[5].text.starts_with("Heard"), "{:?}", r.talk(ASH).unwrap().entries[5]);
}

/// What a provider says of a failure may hold all it was sent: a room is told in words of the app's own.
#[test]
fn a_failure_is_told_in_words_of_our_own() {
    let mut r = Room::new();
    r.script.repeats.store(true, Ordering::SeqCst);
    r.rules.failures = 1;
    r.sits(ASH, 0, 0);
    r.ai_sits(KAI, 1, 1, Some("whistles"));
    r.ash_opens();
    r.until("its end", |r| r.game().is_some_and(|g| g.state.conceded == Some(1)));
    let why = "Ai's Ai failed 1 times in a row (the provider could not answer): it concedes.";
    assert!(r.log().contains(&why.to_string()), "{:?}", r.log());
    r.asks(ASH, "Why?", false);
    r.answered(ASH, 2);
    assert_eq!(r.talk(ASH).unwrap().entries[1].text, "(No answer: the provider could not answer.)");
    for who in [ASH, MIRA, KIM] {
        let read = r.read(who);
        assert!(!read.contains("bad request") && !read.contains("What is known of"), "{who} was told what it was sent");
    }
    assert!(r.script.read_by(0).contains(&format!("{} ", NAMES[1])), "it held cards nobody was to hear of");
    assert!(r.log().iter().all(|note| !note.contains(NAMES[1])));
}

#[test]
fn a_spend_nothing_can_be_made_of_is_all_of_todays() {
    let mut r = Room::new();
    let root = r.window.hands.app.folder.clone().unwrap();
    r.host = LoungeHost::new(Some(root.clone()), chance);
    root.write("lounge/ai-spend.json", b"[1, 2]").unwrap();
    r.with(|host, around| host.host_joins(KAI, "kai", around));
    r.say(KAI, &LoungeWire::Create(Create { name: "Den".into() }));
    r.sets(RoomSet { ai: Some(true), ..r.set() });
    let ask = LoungeWire::AskAi(AskAi { text: "One?".into(), private: false });
    assert!(r.refusal(KAI, &ask).starts_with("today's Ai budget is spent"));
    r.now.set(r.now.get() + 86_400_000);
    assert_eq!(r.refusal(KAI, &ask), "");
}

#[test]
fn a_room_ai_is_not_let_into_asks_no_model() {
    let mut r = dealt();
    r.script.holds.store(true, Ordering::SeqCst);
    r.asks(ASH, "One?", false);
    r.asks(MIRA, "Two?", true);
    r.until("both", |r| r.script.count() == 2);
    let busy = LoungeWire::AskAi(AskAi { text: "Three?".into(), private: false });
    assert_eq!(r.refusal(KIM, &busy), "Ai is answering: ask again in a moment");
    // Turned off while it answers: what it was asked is asked no further, and that is said to whoever asked it.
    r.sets(RoomSet { ai: Some(false), ..r.set() });
    r.script.holds.store(false, Ordering::SeqCst);
    r.a_while();
    assert_eq!(r.script.count(), 2);
    let last = |r: &Room, who| r.talk(who).unwrap().entries.last().unwrap().text.clone();
    assert_eq!(last(&r, ASH), "(No answer: Ai was turned off.)");
    assert!(!r.talk(KIM).unwrap().thinking);
    assert_eq!(r.refusal(ASH, &busy), "Ai is not on in this room: kai turns it on");
    // Off on the computer altogether, it is off in every room.
    r.sets(RoomSet { ai: Some(true), ..r.set() });
    r.window.hands.app.update_settings(|s| s.ai.enabled = false);
    assert_eq!(r.refusal(ASH, &busy), "Ai is off on kai's computer");
    r.window.hands.app.update_settings(|s| s.ai.enabled = true);
    r.cap(0);
    assert_eq!(r.refusal(ASH, &busy), "kai keeps Ai out of the Lounge");
    r.window.hands.app.update_settings(|s| s.ai.connections[0].provider = "claude-code".into());
    assert!(r.refusal(ASH, &busy).starts_with("kai's Ai runs on a plan's command-line app"));
    r.window.hands.app.update_settings(|s| s.ai.connections = Vec::new());
    assert_eq!(r.refusal(ASH, &busy), "kai has no Ai connection set up");
    assert_eq!(r.script.count(), 2);
}

/// Ai's move is made on the table this moment: a person's waits for it, so neither is lost.
#[test]
fn a_person_waits_while_ai_moves() {
    let mut r = Room::new();
    r.rules.pace_ms = 300;
    *r.script.plays.lock().unwrap() = vec!["m1;set h1;end"];
    r.ai_sits(ASH, 1, 1, None);
    r.sits(ASH, 0, 0);
    r.ash_opens();
    let set = |r: &Room| r.game().unwrap().state.cards.values().filter(|c| c.code >= code(1, 0)).count() > 0;
    assert!(set(&r));
    let moved = |r: &Room| r.game().unwrap().state.phase != neue_core::board::board_card::DuelPhase::Draw;
    r.until("its first move", moved);
    let end = LoungeWire::Table(Table { wire: Wire::Intent(Intent::new(7, vec![DuelAction::EndTurn], false)) });
    assert_eq!(r.refusal(ASH, &end), "A moment: Ai is moving");
    assert_eq!(r.game().unwrap().state.turn, 1, "its moves are shown one at a time");
    r.until("its turn's end", |r| r.game().unwrap().state.turn == 2);
    // The refusal was the answer: the tables sent since say so, and she may ask the same again.
    let heard = |w| if let LoungeWire::Table(Table { wire: Wire::Update(u) }) = w { Some(u.heard) } else { None };
    let since: Vec<_> = r.took(ASH).into_iter().filter_map(heard).collect();
    assert!(!since.is_empty() && since.iter().all(|heard| *heard == Some(7)), "{since:?}");
    // Its last move has stood for its moment, and the table is hers again.
    let since = Instant::now();
    while !r.refusal(ASH, &end).is_empty() {
        assert!(since.elapsed() < Duration::from_secs(20), "it never let go");
        r.a_while();
    }
    assert_eq!(r.game().unwrap().state.turn, 3);
}
