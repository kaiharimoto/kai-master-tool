//! Two whole apps at one duel over a bad line: every message takes its time, the line stands still or dies, and the moves of both
//! are made in the order chance has them. The line is the test's own, on a clock of its own; a real socket is `duel_net.rs`'s.
//!
//! It is held that what a player answered or resolved is what they saw, that both tables are one once the line is still, and that
//! no message ever names a card its reader has not seen.

use neue_pages_common as common;

use std::any::Any;
use std::cell::RefCell;
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};

use common::table::Table;
use neue_core::board::board_card::CardPosition;
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::net::duel_wire::{self, Update, Wire};
use neue_core::duel::net::{duel_host, duel_mirror};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::duel::view::{DuelSight, DuelView};
use neue_core::kotlinx;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::{Aim, Duels};
use neue_pages::pages::duel::net::{Network, table_over};

type Hears = Box<dyn FnMut(Result<String, String>) + Send>;
type Says = Box<dyn Fn(Option<String>)>;
type Open = (String, u16, Box<dyn Any>);
type Guests = Box<dyn FnMut(Result<(Box<dyn Any + Send>, String), String>) + Send>;

/// Chance that can be had again: xorshift.
#[derive(Clone)]
struct Chance(u64);

impl Chance {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % n.max(1) as u64).expect("small")
    }
}

/// What is on its way to one end of a link.
#[derive(Default)]
struct Way {
    hears: Option<Hears>,
    coming: VecDeque<(i64, Result<String, String>)>,
    shut: bool,
}

/// The line between the two, on its own clock.
struct Line {
    now: i64,
    /// How long a message takes: so much, and up to so much more.
    delay: (i64, usize),
    /// Nothing comes through until then.
    still_until: i64,
    chance: Chance,
    door: Option<Guests>,
    /// Links, each the way to the host and the way to the guest.
    links: Vec<[Way; 2]>,
    /// The end whose app is an older one: it neither says nor hears what came since ([`before`]).
    older: Option<usize>,
    /// Every message that was heard, and whose it was to hear.
    heard: Vec<(usize, Wire)>,
}

impl Default for Line {
    fn default() -> Self {
        let chance = Chance(41);
        Line {
            now: 0,
            delay: (0, 0),
            still_until: 0,
            chance,
            door: None,
            links: Vec::new(),
            older: None,
            heard: Vec::new(),
        }
    }
}

thread_local! {
    static LINE: RefCell<Line> = RefCell::default();
}

/// The host's end of the link of that number.
struct AtHost(usize);

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn open(guests: Guests, _: Option<u16>) -> Result<Option<Open>, String> {
    LINE.with_borrow_mut(|line| line.door = Some(guests));
    Ok(Some(("192.0.2.7".into(), 4_321, Box::new(()))))
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn dial(_: &str, _: u16) -> Result<Box<dyn Any + Send>, String> {
    Ok(Box::new(()))
}

#[allow(clippy::needless_pass_by_value, clippy::unnecessary_wraps)] // As the app has them.
fn talk(socket: Box<dyn Any + Send>, hears: Hears) -> Result<Says, String> {
    let (link, me) = LINE.with_borrow_mut(|line| {
        if let Some(AtHost(link)) = socket.downcast_ref() {
            line.links[*link][0].hears = Some(hears);
            return (*link, 0);
        }
        let link = line.links.len();
        line.links.push([Way::default(), Way { hears: Some(hears), ..Way::default() }]);
        line.door.as_mut().expect("a table")(Ok((Box::new(AtHost(link)), "192.0.2.9".into())));
        (link, 1)
    });
    Ok(Box::new(move |text| LINE.with_borrow_mut(|line| line.sends(link, me, text))))
}

/// A message as an app of 1.3.5 says it, and hears it: without where its player stood, and without what was answered.
fn before(text: &str) -> String {
    let mut message: serde_json::Value = serde_json::from_str(text).expect("a message");
    let fields = message.as_object_mut().expect("its fields");
    fields.remove("seen");
    fields.remove("heard");
    message.to_string()
}

impl Line {
    /// Sent from one end: in order, however long each takes. None closes the link, which the other end hears after all of it.
    fn sends(&mut self, link: usize, from: usize, text: Option<String>) {
        let took = self.delay.0 + i64::try_from(self.chance.below(self.delay.1 + 1)).expect("small");
        if text.is_none() {
            self.links[link][from].shut = true;
        }
        let text = text.map(|text| if self.older.is_some() { before(&text) } else { text });
        let way = &mut self.links[link][1 - from];
        let before = way.coming.back().map_or(0, |(due, _)| *due);
        way.coming.push_back(((self.now + took).max(before), text.ok_or_else(|| "gone".into())));
    }

    /// What is due now, each with the end that hears it: no more at once than an app keeps.
    fn due(&mut self) -> Vec<(usize, usize, Result<String, String>)> {
        let mut out = Vec::new();
        if self.now < self.still_until {
            return out;
        }
        for (link, ways) in self.links.iter_mut().enumerate() {
            for (end, way) in ways.iter_mut().enumerate() {
                for _ in 0..4 {
                    if way.hears.is_none() || way.coming.front().is_none_or(|(due, _)| *due > self.now) {
                        break;
                    }
                    let (_, what) = way.coming.pop_front().expect("one is due");
                    if !way.shut {
                        out.push((link, end, what));
                    }
                }
            }
        }
        out
    }

    fn quiet(&self) -> bool {
        self.links.iter().flatten().all(|way| way.shut || way.coming.is_empty())
    }
}

fn app(seat: usize) -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    table_over(&mut t.window.hands.app, Network { open, dial, talk });
    t.window.hands.app.update_settings(|s| {
        s.duel.opening_roll = false;
        s.duel.windows = duel_wire::ACTIVATIONS.into();
    });
    // Two decks that share no card, so that a name says whose it is.
    let builder = &mut t.window.hands.app.builder;
    let cards = builder.cards.cards().iter().filter(|c| !c.type_name.contains("Link")).map(|c| c.id);
    let theirs: Vec<_> = cards.enumerate().filter(|(i, _)| i % 2 == seat).map(|(_, id)| id).collect();
    builder.deck.main = theirs.iter().cycle().take(40).copied().collect();
    builder.deck.extra = Vec::new();
    t.duels(|d, _| d.net.chance = if seat == 0 { || 41 } else { || 43 });
    t
}

/// The line goes on for so long: what comes through is heard as it comes.
fn goes_on(two: &mut [Table], ms: i64) {
    let until = LINE.with_borrow(|line| line.now) + ms;
    loop {
        let due = LINE.with_borrow_mut(Line::due);
        for (link, end, what) in due {
            let hears = LINE.with_borrow_mut(|line| line.links[link][end].hears.take());
            if let Some(mut hears) = hears {
                if let Some(wire) = what.as_ref().ok().and_then(|text| duel_wire::decode(text)) {
                    LINE.with_borrow_mut(|line| line.heard.push((end, wire)));
                }
                hears(what);
                LINE.with_borrow_mut(|line| line.links[link][end].hears = Some(hears));
            }
            two[end].window.hands.dispatch(Input::Tick);
        }
        let now = LINE.with_borrow_mut(|line| {
            line.now += 50;
            line.now
        });
        if now >= until {
            return;
        }
    }
}

/// Until nothing is on its way.
fn stills(two: &mut [Table]) {
    for _ in 0..2_000 {
        if LINE.with_borrow(Line::quiet) {
            return;
        }
        goes_on(two, 100);
    }
    panic!("the line never falls still");
}

fn joins(two: &mut [Table]) {
    let code = two[0].duel().net.code.clone().expect("a code");
    let links = LINE.with_borrow(|line| line.links.len());
    let guest = &mut two[1];
    guest.click("duel:bar:new");
    guest.click("duel:setup:who:3");
    guest.click("duel:setup:where:2");
    guest.click("duel:setup:code");
    guest.window.hands.typed(&code);
    guest.still();
    guest.click("duel:setup:join");
    let begun = Instant::now();
    while LINE.with_borrow(|line| line.links.len()) == links {
        assert!(begun.elapsed() < Duration::from_mins(1), "no link");
        std::thread::sleep(Duration::from_millis(1));
        guest.window.hands.dispatch(Input::Tick);
    }
    two[0].window.hands.dispatch(Input::Tick);
}

/// Two players at one table, the line as good as none until it is made worse.
fn seated(delay: (i64, usize)) -> Vec<Table> {
    LINE.with_borrow_mut(|line| *line = Line::default());
    let mut two = vec![app(0), app(1)];
    two[0].click("duel:bar:new");
    two[0].click("duel:setup:who:3");
    two[0].click("duel:setup:where:1");
    two[0].click("duel:setup:open");
    joins(&mut two);
    stills(&mut two);
    assert!(two[1].duel().shown().is_some(), "the duel: {:?}", two[1].duel().net.status);
    LINE.with_borrow_mut(|line| line.delay = delay);
    two
}

fn game(two: &[Table]) -> &DuelGame {
    two[0].duel().game.as_ref().expect("the host's duel")
}

/// Both tables are one: the guest's is what its seat sees of the host's, and its log is the host's as it read there.
fn one_table(two: &[Table]) {
    let g = game(two);
    let guest = &two[1].duel().net;
    let view = DuelView::of(&g.state, Some(1), g.header.seed).expect("a view");
    let header = guest.remote.as_ref().expect("a table").header.clone();
    let mirror = duel_mirror::game(&view, &header).expect("a mirror");
    let table = |g: &DuelGame| kotlinx::encode(&*g.state, &DuelCodec::JSON).expect("a table");
    assert_eq!(guest.remote.as_ref().map(table), Some(table(&mirror)), "the guest's table is another");
    assert_eq!(guest.remote_waiting, g.state.window.as_ref().map(|w| w.responder));
    let app = &two[0].window.hands.app;
    let lines = duel_host::lines(g, 0, Some(1), &two[0].duel().pool(app)).expect("lines");
    assert_eq!(guest.lines, lines, "the guest's log is another");
}

/// Everything the guest was sent, held to what its seat could see: a card's code only where it was shown, and nothing of the seed.
fn told_nothing_hidden(two: &[Table]) {
    let g = game(two);
    let updates: Vec<Update> = LINE.with_borrow(|line| {
        let to_guest = line.heard.iter().filter(|(end, _)| *end == 1);
        to_guest.filter_map(|(_, w)| if let Wire::Update(u) = w { Some(u.clone()) } else { None }).collect()
    });
    // The cards of the host's that seat 1 saw at any time.
    let mut seen = HashSet::new();
    for n in 0..=g.entries.len() {
        let Ok(s) = g.state_at(n) else { continue };
        let theirs = s.cards.uids().iter().copied().filter(|uid| DuelSight::sees(&s, *uid, Some(1)));
        seen.extend(theirs.filter_map(|uid| s.card(uid).map(|c| c.code)));
    }
    let own: HashSet<i32> = g.header.seats[1].main.iter().chain(&g.header.seats[1].extra).copied().collect();
    let app = &two[0].window.hands.app;
    let name = |code: i32| app.builder.cards.cards().iter().find(|c| c.id.0 == code).map(|c| c.name.clone());
    let hidden: HashSet<String> = g.header.seats[0]
        .main
        .iter()
        .filter(|code| !seen.contains(code) && !own.contains(code))
        .filter_map(|code| name(*code))
        .collect();
    assert!(!hidden.is_empty(), "the host has cards the guest never saw");
    for update in &updates {
        for line in &update.lines {
            assert!(!hidden.iter().any(|n| line.text.contains(n.as_str())), "{:?} names a hidden card", line.text);
        }
    }
}

fn act(t: &mut Table, action: DuelAction) -> bool {
    let seat = Some(t.duel().my_seat());
    t.window.hands.app.with(|d: &mut Duels, app| d.act(app, &[action], seat))
}

/// An effect of a card's owner put on the chain, from the hand.
fn chains(t: &mut Table, n: usize) -> bool {
    let seat = t.duel().my_seat();
    let uid = t.hand(seat).get(n).copied();
    act(t, DuelAction::ChainAdd(action::ChainAdd { seat, uid, note: "an effect".into(), targets: Vec::new() }))
}

fn passes(t: &mut Table) -> bool {
    let seat = t.duel().my_seat();
    act(t, DuelAction::Answer(action::Answer { seat, respond: false }))
}

fn resolves(t: &mut Table) -> bool {
    t.window.hands.app.with(|d: &mut Duels, app| d.resolve_chain(app, false))
}

fn draws(t: &mut Table) -> bool {
    let seat = t.duel().my_seat();
    act(t, DuelAction::Draw(action::Draw { seat, n: 1 }))
}

/// A Pass still on its way when the table has moved on answers nothing: the window it finds is one its player never saw.
#[test]
fn a_pass_answers_only_the_window_it_was_made_for() {
    let mut two = seated((2_000, 0));
    assert!(chains(&mut two[0], 0));
    stills(&mut two);
    assert_eq!(two[1].duel().waiting_for(), Some(1));
    assert!(passes(&mut two[1]));
    // The host goes on anyway, and activates another before the Pass has come.
    two[0].duels(|d, _| d.net.force_next = true);
    assert!(chains(&mut two[0], 1));
    stills(&mut two);
    let window = game(&two).state.window.clone().expect("the second window waits");
    assert_eq!((window.responder, two[1].duel().waiting_for()), (1, Some(1)));
    assert!(two[1].note().contains("moved on"), "{:?}", two[1].note());
    assert!(passes(&mut two[1]));
    stills(&mut two);
    assert!(game(&two).state.window.is_none(), "and that one is answered as ever");
    one_table(&two);
}

/// Both resolve the chain at once: the link they both saw at its end goes, and not the one under it as well.
#[test]
fn a_link_resolved_by_both_at_once_goes_alone() {
    let mut two = seated((2_000, 0));
    assert!(chains(&mut two[0], 0));
    stills(&mut two);
    assert!(chains(&mut two[1], 0));
    stills(&mut two);
    assert!(passes(&mut two[0]));
    stills(&mut two);
    assert_eq!(game(&two).state.chain.len(), 2);
    assert!(resolves(&mut two[1]));
    assert!(resolves(&mut two[0]));
    stills(&mut two);
    assert_eq!(game(&two).state.chain.len(), 1, "one link, and the other still to resolve");
    one_table(&two);
}

/// A key pressed again because nothing has come back yet does not do it twice.
#[test]
fn what_is_asked_again_before_it_was_answered_is_asked_once() {
    let mut two = seated((2_000, 0));
    let hand = two[1].hand(1).len();
    assert!(draws(&mut two[1]));
    goes_on(&mut two, 500);
    assert!(!draws(&mut two[1]));
    assert!(two[1].duel().problem.as_deref().is_some_and(|w| w.contains("on its way")));
    stills(&mut two);
    assert_eq!(two[1].hand(1).len(), hand + 1);
    assert!(draws(&mut two[1]), "asked anew, it is another");
    stills(&mut two);
    assert_eq!(two[1].hand(1).len(), hand + 2);
}

/// The line dies with a move on it: the guest is told that it may be lost, sits down again, both tables are one, and the move can be
/// made again.
#[test]
fn a_move_lost_with_the_line_is_said() {
    let mut two = seated((2_000, 0));
    assert!(draws(&mut two[1]));
    dies(&mut two);
    let told = two[1].duel().net.status.clone().expect("words");
    assert!(
        told.starts_with("The table closed.") && told.ends_with("Your last move may not have reached it."),
        "{told}"
    );
    joins(&mut two);
    stills(&mut two);
    one_table(&two);
    let hand = two[1].hand(1).len();
    assert!(draws(&mut two[1]), "the same again: nothing of it is on its way any more");
    stills(&mut two);
    assert_eq!(two[1].hand(1).len(), hand + 1);
    dies(&mut two);
    assert_eq!(
        two[1].duel().net.status.as_deref(),
        Some("The table closed. Join again with the same code to sit back down.")
    );
}

/// A guest does not know its own Deck's card. Set or activated from the top of it, it goes where such a card goes: the host, who
/// knows it, sees to that, and what the guest is told of it is the move.
#[test]
fn a_card_its_player_does_not_know_goes_where_it_belongs() {
    for (verb, faced) in [(DuelVerb::Set, false), (DuelVerb::Activate, true)] {
        let mut two = seated((0, 0));
        let top = |two: &[Table]| two[0].pile(1, PileKind::Deck)[0];
        for _ in 0..40 {
            if !two[0].is_monster(top(&two)) {
                break;
            }
            assert!(draws(&mut two[1]));
            stills(&mut two);
        }
        let card = top(&two);
        assert!(!two[0].is_monster(card));
        let theirs = two[1].pile(1, PileKind::Deck)[0];
        let asked = two[1].window.hands.app.with(|d: &mut Duels, app| d.verb(app, theirs, verb, Aim::default()));
        assert!(asked, "{verb:?}: {:?}", two[1].duel().problem);
        stills(&mut two);
        let s = &game(&two).state;
        let Some(Place::Zone(at)) = s.place_of(card) else { panic!("{verb:?}: {:?}", s.place_of(card)) };
        assert_eq!((at.seat, at.kind), (1, ZoneKind::Spell));
        assert_eq!(s.card(card).expect("it").face_up(), faced);
        assert_eq!(s.chain.len(), usize::from(faced));
        one_table(&two);
    }
}

/// A card of one's own Deck asked into a zone that is taken: the table answers alike whatever the card is.
#[test]
fn a_zone_that_is_taken_answers_alike_whatever_the_card_is() {
    let mut told = [Vec::new(), Vec::new()];
    let mut two = seated((0, 0));
    let hand = two[0].pile(1, PileKind::Hand)[0];
    let taken = action::Zone { seat: 1, kind: ZoneKind::Monster, index: 2 };
    let put = |uid: i32, to: action::Zone| {
        DuelAction::Move(action::Move {
            uid,
            to: Place::Zone(to),
            pos: Some(CardPosition::FaceDownDef),
            how: Some("set".into()),
            over: false,
        })
    };
    let held = two[1].hand(1)[0];
    assert!(act(&mut two[1], put(held, taken)));
    stills(&mut two);
    assert_eq!(two[0].zone(1, ZoneKind::Monster, 2), Some(hand));
    for _ in 0..12 {
        let monster = two[0].is_monster(two[0].pile(1, PileKind::Deck)[0]);
        for index in [2, 9] {
            let before = game(&two).cursor;
            let theirs = two[1].pile(1, PileKind::Deck)[0];
            act(&mut two[1], put(theirs, action::Zone { index, ..taken }));
            stills(&mut two);
            assert_eq!(game(&two).cursor, before, "nothing moved");
            told[usize::from(monster)].push((index, two[1].duel().problem.clone()));
        }
        assert!(draws(&mut two[1]));
        stills(&mut two);
    }
    for kind in &mut told {
        kind.sort();
        kind.dedup();
    }
    assert!(!told[0].is_empty() && told[0] == told[1], "{told:?}");
}

/// The line dies under both, with whatever was on it.
fn dies(two: &mut [Table]) {
    LINE.with_borrow_mut(|line| {
        let now = line.now;
        for way in line.links.last_mut().expect("a link") {
            way.coming.clear();
            way.coming.push_back((now, Err("reset".into())));
        }
    });
    stills(two);
}

/// The two need not have the same app: with an older one at either end every move is made as it was in 1.3.5, and none is refused
/// or held back for what the older one does not say.
#[test]
fn an_older_app_at_either_end_plays_as_it_did() {
    for older in 0..2 {
        let mut two = seated((2_000, 0));
        LINE.with_borrow_mut(|line| line.older = Some(older));
        // One more table is sent, without what an older app does not say.
        assert!(act(&mut two[0], DuelAction::Chat(action::Chat { seat: 0, text: "hello".into() })));
        stills(&mut two);
        let hand = two[1].hand(1).len();
        assert!(draws(&mut two[1]) && draws(&mut two[1]), "asked as often as it is pressed");
        stills(&mut two);
        assert_eq!(two[1].hand(1).len(), hand + 2);
        assert!(chains(&mut two[0], 0));
        stills(&mut two);
        assert!(passes(&mut two[1]));
        two[0].duels(|d, _| d.net.force_next = true);
        assert!(chains(&mut two[0], 1));
        stills(&mut two);
        assert!(game(&two).state.window.is_none(), "a late Pass answers what it finds, as ever");
        one_table(&two);
        dies(&mut two);
        joins(&mut two);
        stills(&mut two);
        one_table(&two);
        told_nothing_hidden(&two);
    }
}

/// Whatever two players do on whatever line: a move made at random by either, the line slow, still or dead in between.
fn at_random(seed: u64, moves: usize) {
    let mut two = seated((0, 0));
    let mut chance = Chance(seed);
    for k in 0..moves {
        let who = chance.below(2);
        let slow = [(0, 20), (200, 100), (2_000, 500)][chance.below(3)];
        LINE.with_borrow_mut(|line| line.delay = slow);
        let t = &mut two[who];
        let seat = t.duel().my_seat();
        let hand = t.hand(seat);
        let n = chance.below(hand.len());
        match chance.below(14) {
            0 | 1 => {
                draws(t);
            }
            2 | 3 => {
                chains(t, n);
            }
            4 | 5 => {
                passes(t);
            }
            6 | 7 => {
                resolves(t);
            }
            8 => {
                let index = i32::try_from(chance.below(5)).expect("small");
                let kind = [ZoneKind::Monster, ZoneKind::Spell][chance.below(2)];
                if let Some(uid) = hand.get(n) {
                    t.window.hands.app.with(|d: &mut Duels, app| {
                        let zone = Some(action::Zone { seat, kind, index });
                        let aim = Aim { zone, ..Default::default() };
                        d.verb(app, *uid, DuelVerb::Set, aim)
                    });
                }
            }
            9 => {
                act(t, DuelAction::EndTurn);
            }
            10 => {
                let pile = [PileKind::Deck, PileKind::Hand][chance.below(2)];
                act(t, DuelAction::Shuffle(action::Shuffle { seat, pile, salt: 0 }));
            }
            11 => {
                t.window.hands.app.with(|d: &mut Duels, app| d.undo(app));
            }
            12 => {
                let yes = chance.below(2) == 0;
                t.window.hands.app.with(|d: &mut Duels, app| d.answer_take_back(app, yes));
            }
            _ => {
                act(t, DuelAction::Chat(action::Chat { seat, text: format!("word {k}") }));
            }
        }
        match chance.below(40) {
            0 => LINE.with_borrow_mut(|line| line.still_until = line.now + 10_000),
            1 => stills(&mut two),
            2 => {
                dies(&mut two);
                joins(&mut two);
                stills(&mut two);
            }
            _ => {
                let ms = i64::try_from(chance.below(1_500)).expect("small");
                goes_on(&mut two, ms);
            }
        }
    }
    LINE.with_borrow_mut(|line| line.still_until = 0);
    stills(&mut two);
    told_nothing_hidden(&two);
    one_table(&two);
    assert!(game(&two).cursor > moves / 4, "something was played: {}", game(&two).cursor);
}

#[test]
fn moves_at_random_over_a_bad_line_leave_one_table() {
    for seed in 1..=6 {
        println!("seed {seed}");
        at_random(seed * 7_919, 60);
    }
}

/// `NEUE_LINE_MINUTES=60 cargo test -p neue-pages --test duel_line -- --ignored --nocapture`.
#[test]
#[ignore = "as long as it is given"]
fn moves_at_random_for_an_hour() {
    let minutes = std::env::var("NEUE_LINE_MINUTES").ok().and_then(|m| m.parse().ok()).unwrap_or(1);
    let (begun, mut seed) = (Instant::now(), 1_u64);
    while begun.elapsed() < Duration::from_mins(minutes) {
        println!("seed {seed}");
        at_random(seed.wrapping_mul(2_654_435_761), 200);
        seed += 1;
    }
    println!("{} duels", seed - 1);
}
