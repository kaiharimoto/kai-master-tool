//! Whole duels at two devices over a bad line: slow, uneven, ending in the middle of what was said, and one side hearing of the end
//! long after the other. The duels are the evening's (`cargo xtask duel-gate --logs <folder>`), whose logs the judge of the game's
//! rules has read. Every move is made by its own player, at their own device, with the cards as their own screen names them; whoever
//! sees no answer tries again, and whoever lost the line sits down again. In the end the host's log holds the same moves in the same
//! order, so what the judge says of the one holds of the other, and both devices show one table and one log. They do so as well at each
//! moment that the line is up and nothing has been on its way for a while, not at the end alone: whatever a new link sends again would
//! mend what went wrong on the one before.
//!
//! One duel is kept here. `NEUE_EVENING=<folder>` plays every one in it, `NEUE_EVENING_PART=<k>/<n>` a part of them.

use neue_pages_common as common;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::table::Table;
use neue_core::duel::action::{Answer, Chat, DuelAction, Note, Place};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::net::{duel_host, duel_mirror, duel_wire};
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::view::{DuelSight, DuelView};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::net::{Network, table_over};

type Hears = Box<dyn FnMut(Result<String, String>) + Send>;
type Says = Box<dyn Fn(Option<String>)>;
type Open = (String, u16, Box<dyn Any>);
type Guests = Box<dyn FnMut(Result<(Box<dyn Any + Send>, String), String>) + Send>;

/// The most beats that one move may take: a duel that stands still is a fault.
const PATIENCE: u64 = 4_000;

/// So many beats with nothing on its way, and both devices have heard whatever there is to hear.
const CALM: u64 = 10;

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % n
    }

    fn one_in(&mut self, n: u64) -> bool {
        self.below(n) == 0
    }
}

/// What is on its way to one end of a link: messages, and the end of it, each with the beat it comes at.
#[derive(Default)]
struct Way {
    hears: Option<Hears>,
    coming: VecDeque<(u64, Result<String, String>)>,
    /// Nothing more is taken on it: the line is down, or this way was closed.
    down: bool,
    /// This end was let go of by its own app.
    closed: bool,
    last: u64,
}

/// A line between the two devices: what the guest hears, and what the host does.
#[derive(Default)]
struct Line {
    ways: [Way; 2],
    /// The guest came with the token of its seat.
    by_token: bool,
}

struct World {
    beat: u64,
    dice: Dice,
    door: Option<Guests>,
    /// The lines that knock, each at its beat.
    knocks: VecDeque<(u64, usize)>,
    lines: Vec<Line>,
    told: Told,
}

/// What the line did, so a run that was no trial is seen.
#[derive(Default, Debug, Clone, Copy)]
struct Told {
    said: u64,
    lost: u64,
    ends: u64,
    /// The host turned the guest away, though it held its seat's token.
    kept_out: bool,
}

thread_local! {
    static WORLD: RefCell<World> = const { RefCell::new(World {
        beat: 0, dice: Dice(0), door: None, knocks: VecDeque::new(), lines: Vec::new(),
        told: Told { said: 0, lost: 0, ends: 0, kept_out: false },
    }) };
    static KEPT: Cell<u64> = const { Cell::new(0) };
}

/// One end of a line, a socket and then a link, which closes when it is let go of.
struct End {
    line: usize,
    me: usize,
}

impl End {
    fn says(&self, text: Option<String>) {
        WORLD.with_borrow_mut(|w| {
            if w.lines.get(self.line).is_none_or(|l| l.ways[self.me].closed) {
                return;
            }
            let closes = text.is_none();
            let has = |words: &str| text.as_deref().is_some_and(|text| text.contains(words));
            // One whose welcome never came has no token, and waits until its old link has ended.
            w.lines[self.line].by_token |= self.me == 0 && has("\"token\":\"");
            w.told.kept_out |= w.lines[self.line].by_token && has("A duel is in play");
            w.put(self.line, 1 - self.me, text.ok_or_else(|| "closed".to_string()));
            if closes {
                // Whoever closes it hears nothing more.
                let mine = &mut w.lines[self.line].ways[self.me];
                *mine = Way { closed: true, down: true, ..Way::default() };
            }
        });
    }
}

impl Drop for End {
    fn drop(&mut self) {
        self.says(None);
    }
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn open(guests: Guests, _: Option<u16>) -> Result<Option<Open>, String> {
    WORLD.with_borrow_mut(|w| w.door = Some(guests));
    Ok(Some(("192.0.2.7".into(), 4_321, Box::new(()) as Box<dyn Any>)))
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn dial(_: &str, _: u16) -> Result<Box<dyn Any + Send>, String> {
    Ok(Box::new(()))
}

impl World {
    fn delay(&mut self) -> u64 {
        // Mostly quick, now and then a long wait.
        if self.dice.one_in(12) { self.dice.below(40) } else { self.dice.below(4) }
    }

    fn put(&mut self, line: usize, to: usize, what: Result<String, String>) {
        let at = self.beat + self.delay();
        self.told.said += 1;
        let way = &mut self.lines[line].ways[to];
        if way.down {
            self.told.lost += 1;
            return;
        }
        way.last = way.last.max(at);
        way.down = what.is_err();
        way.coming.push_back((way.last, what));
    }

    /// The line goes down: of what is on its way some still comes, and each side hears of the end in its own time.
    fn cut(&mut self) {
        let Some(line) = self.lines.len().checked_sub(1) else { return };
        if self.lines[line].ways.iter().any(|w| w.down) {
            return;
        }
        self.told.ends += 1;
        for to in 0..2 {
            let on_its_way = self.lines[line].ways[to].coming.len();
            let still = usize::try_from(self.dice.below(on_its_way as u64 + 1)).expect("small");
            self.told.lost += (on_its_way - still) as u64;
            let at = self.beat + if self.dice.one_in(3) { self.dice.below(200) } else { self.dice.below(4) };
            let way = &mut self.lines[line].ways[to];
            way.coming.truncate(still);
            way.last = way.last.max(at);
            way.coming.push_back((way.last, Err("the line went down".into())));
            way.down = true;
        }
    }

    /// The first thing whose beat has come, and who hears it.
    fn next(&mut self) -> Option<(usize, usize, Result<String, String>)> {
        let beat = self.beat;
        for (n, line) in self.lines.iter_mut().enumerate() {
            for (to, way) in line.ways.iter_mut().enumerate() {
                if way.hears.is_some() && way.coming.front().is_some_and(|(at, _)| *at <= beat) {
                    return way.coming.pop_front().map(|(_, what)| (n, to, what));
                }
            }
        }
        None
    }
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn talk(socket: Box<dyn Any + Send>, hears: Hears) -> Result<Says, String> {
    let mut hears = Some(hears);
    let end = socket.downcast::<End>().map_or_else(
        |_| {
            let line = WORLD.with_borrow_mut(|w| {
                w.lines.push(Line::default());
                let line = w.lines.len() - 1;
                let at = w.beat + w.delay();
                w.knocks.push_back((at, line));
                line
            });
            End { line, me: 0 }
        },
        |end| *end,
    );
    WORLD.with_borrow_mut(|w| w.lines[end.line].ways[end.me].hears = hears.take());
    Ok(Box::new(move |text| end.says(text)))
}

/// A beat of the line: what has come is heard, by the two windows in either order.
fn beat(two: &mut [Table]) {
    let knock = WORLD.with_borrow_mut(|w| {
        w.beat += 1;
        let due = w.knocks.front().is_some_and(|(at, _)| *at <= w.beat);
        due.then(|| w.knocks.pop_front()).flatten().and_then(|(_, line)| Some((w.door.take()?, line)))
    });
    if let Some((mut door, line)) = knock {
        door(Ok((Box::new(End { line, me: 1 }), "192.0.2.9".into())));
        WORLD.with_borrow_mut(|w| w.door = Some(door));
    }
    // No more at once than a link holds, or it would wait here for the window that this thread draws.
    for _ in 0..8 {
        let Some((line, to, what)) = WORLD.with_borrow_mut(World::next) else { break };
        let end = what.is_err();
        let hears = WORLD.with_borrow_mut(|w| w.lines[line].ways[to].hears.take());
        let Some(mut hears) = hears else { continue };
        hears(what);
        WORLD.with_borrow_mut(|w| {
            let way = &mut w.lines[line].ways[to];
            if !(end || way.down && way.coming.is_empty()) {
                way.hears = Some(hears);
            }
        });
    }
    let first = WORLD.with_borrow_mut(|w| usize::from(w.dice.one_in(2)));
    for k in [first, 1 - first] {
        two[k].window.hands.dispatch(Input::Tick);
    }
}

fn device(header: &DuelHeader, seat: usize, windows: &str) -> Table {
    let mut t = Table::bare(Form::Desk, (1280, 800), 1.0);
    let app = &mut t.window.hands.app;
    app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    let mine = &header.seats[seat];
    let ids = |all: &[i32]| all.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    app.builder.deck = Deck { main: ids(&mine.main), extra: ids(&mine.extra), side: Vec::new() };
    table_over(app, Network { open, dial, talk });
    app.update_settings(|s| {
        s.duel.opening_roll = header.opening_roll;
        s.duel.windows = windows.to_string();
    });
    t.duels(|d, _| d.net.chance = || KEPT.get());
    t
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
        return duel_mirror::deck_ref(p.seat, i32::try_from(at).expect("a deck"));
    }
    DuelView::veil(secret, uid, s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, n)| *n))
}

/// A move with its cards as the guest's screen names them.
fn as_the_guest_sees(s: &DuelState, secret: i64, a: &DuelAction) -> DuelAction {
    let name = |u: i32| named(s, 1, secret, u);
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

/// Whose hand makes a move: the engine makes the other player's part of an effect with the mover's own.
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

/// The moves of a log, a note without who signed it.
fn moves(g: &DuelGame) -> Vec<(Option<i32>, DuelAction)> {
    let made = |a: &DuelAction| match a {
        DuelAction::Note(n) => DuelAction::Note(Note { text: n.text.clone(), seat: None }),
        a => a.clone(),
    };
    g.played().iter().map(|e| (e.seat, made(&e.action))).collect()
}

/// All a table says, in one order.
fn told(s: &DuelState) -> String {
    let mut cards: Vec<_> = s.cards.values().collect();
    cards.sort_by_key(|c| c.uid);
    let table = (&s.seats, &s.emz, s.turn, s.active, s.phase, &s.chain, &s.arrows);
    let asked = (&s.thinking, s.conceded, &s.proposal, &s.locks, &s.window);
    format!("{cards:?} {table:?} {asked:?} {:?} {:?} {:?}", s.attacks, s.opening, s.chance)
}

struct Pair {
    two: Vec<Table>,
    /// The same moves, made with no line between.
    plain: DuelGame,
    code: String,
    begun: Instant,
    since: u64,
    /// For how many beats nothing has been on its way.
    calm: u64,
    /// Somebody asks for a move back, and the other may not have answered yet.
    asks: bool,
    /// How often the two were held to each other.
    held: u64,
    again: u64,
    tried: u64,
    backs: u64,
}

impl Pair {
    fn host(&self) -> &DuelGame {
        self.two[0].duel().game.as_ref().expect("the host's duel")
    }

    /// The host's device says no more of the table than the guest's shows, each by its own log.
    fn guest_has(&self) -> usize {
        let of = |d: &Duels| d.net.lines.last().map_or(0, |l| usize::try_from(l.i + 1).expect("a line"));
        if self.two[1].duel().shown().is_some() { of(self.two[1].duel()) } else { 0 }
    }

    /// How many beats ago the last move was begun.
    fn waited(&self) -> u64 {
        WORLD.with_borrow(|w| w.beat) - self.since
    }

    /// A beat, and the two devices held to each other once it has been calm for long enough.
    fn beats(&mut self, n: u64) -> Result<(), String> {
        for _ in 0..n {
            beat(&mut self.two);
            let still = WORLD.with_borrow(|w| {
                w.knocks.is_empty()
                    && w.lines.last().is_some_and(|l| l.ways.iter().all(|w| !w.down && w.coming.is_empty()))
            });
            self.calm = if still { self.calm + 1 } else { 0 };
            if self.calm == CALM {
                self.compares()?;
            }
        }
        Ok(())
    }

    /// The line may go down here, and it is the guest who sits down again.
    fn weather(&mut self, n: u64) -> Result<(), String> {
        WORLD.with_borrow_mut(|w| {
            if n > 0 && w.dice.one_in(n) {
                w.cut();
            }
        });
        if WORLD.with_borrow(|w| w.told.kept_out) {
            return Err(format!("the guest is kept from its own seat: {}", self.stands()));
        }
        let d = self.two[1].duel();
        let away = d.net.status.as_deref().is_some_and(|s| s.contains("Join again")) || d.net.role.is_none();
        if away {
            self.again += 1;
            self.joins();
        }
        assert!(self.waited() < PATIENCE, "it stands still: {}", self.stands());
        Ok(())
    }

    fn stands(&self) -> String {
        let of = |t: &Table| {
            let d = t.duel();
            format!("{:?} {:?} asked {:?}", d.net.status, d.problem, d.net.asked)
        };
        let (host, guest) = (of(&self.two[0]), of(&self.two[1]));
        let ways = WORLD.with_borrow(|w| {
            let way = |w: &Way| (w.hears.is_some(), w.down, w.closed, w.coming.len(), w.last);
            format!(
                "beat {}, {} knocks, {:?}",
                w.beat,
                w.knocks.len(),
                w.lines.last().map(|l| [way(&l.ways[0]), way(&l.ways[1])])
            )
        });
        format!(
            "host {host} at {}, guest {guest} at {}, {} made; {ways}",
            self.host().cursor,
            self.guest_has(),
            self.plain.cursor
        )
    }

    fn joins(&mut self) {
        let dialled = || WORLD.with_borrow(|w| w.lines.len());
        let before = dialled();
        let code = self.code.clone();
        let guest = &mut self.two[1];
        guest.still();
        // The dialog stays, with the code in it, until the seat is taken.
        if !guest.window.has("duel:setup:join") {
            for name in ["duel:bar:new", "duel:setup:who:3", "duel:setup:where:2", "duel:setup:code"] {
                guest.click(name);
            }
            guest.window.hands.typed(&code);
        }
        guest.click("duel:setup:join");
        // It is dialled on a thread of its own, which no beat waits for.
        let begun = Instant::now();
        while dialled() == before {
            std::thread::sleep(Duration::from_micros(100));
            self.two[1].window.hands.dispatch(Input::Tick);
            assert!(begun.elapsed() < Duration::from_secs(30), "nobody dials: {}", self.stands());
        }
    }

    /// `seat`'s player makes it, as often as it takes: until their own screen shows it.
    fn makes(&mut self, seat: i32, a: &DuelAction, cuts: u64) -> Result<(), String> {
        let acted = |g: &DuelGame, seat: Option<i32>| g.act(std::slice::from_ref(a), seat, 0, false, None, &[]);
        let next = acted(&self.plain, Some(seat)).map_err(|t| format!("{a:?}: {}", t.what))?;
        if let Some(why) = next.problem {
            return Err(format!("not a move at all, {a:?}: {why}"));
        }
        let (before, after) = (self.plain.cursor, next.game.cursor);
        let state = self.plain.state.clone();
        self.plain = next.game;
        if seat == 0 {
            let at = |d: &mut Duels, app: &mut neue_pages::shell::App| {
                (d.act(app, std::slice::from_ref(a), Some(0)), d.problem.take())
            };
            let (made, why) = self.two[0].duels(at);
            if !made {
                return Err(format!("the host may not {a:?}: {why:?}"));
            }
            return self.weather(cuts);
        }
        let theirs = as_the_guest_sees(&state, self.host().header.seed, a);
        let mut said = None;
        loop {
            self.beats(1)?;
            self.weather(cuts)?;
            let has = self.guest_has();
            if has >= after {
                return Ok(());
            }
            if has < before {
                continue;
            }
            // Words pressed again are said again, so they are said once a line; a move may be pressed as often as anybody likes.
            if a.social() && said == Some(self.again) {
                continue;
            }
            said = Some(self.again);
            // The screen shows the table as it is, and the move not made: it is made, or made again.
            let d = |d: &mut Duels, app: &mut neue_pages::shell::App| {
                (d.act(app, std::slice::from_ref(&theirs), Some(1)), d.problem.take())
            };
            let (went, why) = self.two[1].duels(d);
            self.tried += u64::from(went);
            let waits = why.as_deref().is_none_or(|w| w.contains("on its way") || w.contains("Not connected"));
            if !went && !waits {
                return Err(format!("the guest may not {a:?}: {why:?}"));
            }
        }
    }

    /// The last move taken back with the other's word, and made again.
    fn back(&mut self, seat: i32, a: &DuelAction, words: Option<i32>, cuts: u64) -> Result<(), String> {
        let made = self.plain.cursor;
        // What was said since stays, and stands before the move now.
        if let Some(seat) = words {
            self.makes(seat, &DuelAction::Chat(Chat { seat, text: "Hm.".into() }), cuts)?;
        }
        let at = self.plain.cursor;
        let Ok(Some(back)) = self.plain.taken_back(seat) else { return Ok(()) };
        if back.cursor + 1 != at || moves(&back)[..made - 1] != moves(&self.plain)[..made - 1] {
            return Ok(());
        }
        let (asker, other) = if seat == 0 { (0, 1) } else { (1, 0) };
        self.asks = true;
        while self.host().cursor == at {
            self.beats(1)?;
            self.weather(cuts)?;
            // Taken back in this very beat, it is not asked again: that would be about the move before.
            if self.host().cursor != at {
                break;
            }
            if self.guest_has() < at {
                continue;
            }
            self.two[asker].duels(|d, app| d.undo(app));
            for _ in 0..30 {
                self.beats(1)?;
                self.weather(cuts)?;
                if self.host().cursor != at {
                    break;
                }
                if self.two[other].duel().net.asked.is_some() {
                    self.two[other].duels(|d, app| d.answer_take_back(app, true));
                }
            }
        }
        self.asks = false;
        if self.host().cursor != back.cursor {
            return Err(format!("one move taken back left {} of {at}", self.host().cursor));
        }
        self.plain = back;
        self.backs += 1;
        // Both see it before anybody goes on.
        self.quiet(cuts)?;
        self.makes(seat, a, cuts)
    }

    /// Everything said is heard, and both show one table and one log.
    fn quiet(&mut self, cuts: u64) -> Result<(), String> {
        self.calm = 0;
        while self.calm < CALM {
            self.beats(1)?;
            // Calm once, it is let be.
            self.weather(if self.calm > 0 { 0 } else { cuts })?;
        }
        Ok(())
    }

    /// Both show one table and one log.
    fn compares(&mut self) -> Result<(), String> {
        if self.two[1].duel().shown().is_none() {
            return Err(format!("the guest has no table: {}", self.stands()));
        }
        self.held += 1;
        // Nothing is on its way, so neither waits for anything of the other's that was said, and no question stands that
        // nobody asks any more.
        let stands = !self.asks && self.two.iter().any(|t| t.duel().net.asked.is_some());
        if self.two[1].duel().asking() || stands {
            return Err(format!("something is waited for that is not on its way: {}", self.stands()));
        }
        let g = self.host().clone();
        let (lines, sent) = self.two[0].duels(|d, app| {
            let pool = d.pool(app);
            let lines = duel_host::lines(&g, 0, Some(1), &pool).expect("its lines");
            (lines, duel_host::update(&g, Some(1), 0, g.header.seed, &pool, None).expect("a table"))
        });
        let theirs = &self.two[1].duel().net.lines;
        if theirs.len() != lines.len() {
            return Err(format!("the guest's log has {} lines and the host's {}", theirs.len(), lines.len()));
        }
        if let Some(k) = (0..lines.len()).find(|k| theirs.get(*k) != Some(&lines[*k])) {
            return Err(format!("line {k} is {:?} to the host and {:?} to the guest", lines[k], theirs.get(k)));
        }
        let ought = duel_mirror::game(&sent.view, &DuelHeader::default()).expect("a table");
        let shows = self.two[1].duel().shown().expect("the guest's table");
        let (due, drawn) = (told(&ought.state), told(&shows.state));
        if due != drawn {
            let k = due.bytes().zip(drawn.bytes()).position(|(a, b)| a != b).unwrap_or(0).saturating_sub(80);
            let part = |s: &str| s.chars().skip(k).take(240).collect::<String>();
            return Err(format!(
                "the guest's table is not the host's as it may be seen:\n{}\n{}",
                part(&due),
                part(&drawn)
            ));
        }
        Ok(())
    }

    fn plays(&mut self, record: &DuelRecord, dice: &mut Dice, cuts: u64) -> Result<(), String> {
        for e in record.entries.iter().skip(self.plain.cursor) {
            // What the match's own table said or did is nobody's move.
            let Some(seat) = e.seat else {
                if matches!(e.action, DuelAction::Note(_)) {
                    continue;
                }
                return Err(format!("nobody's move: {:?}", e.action));
            };
            let seat = hand(seat, &e.action);
            self.since = WORLD.with_borrow(|w| w.beat);
            // Whoever waits for an answer is given it by the other player.
            let waits = |g: &DuelGame| g.state.window.as_ref().map(|w| (w.opener, w.responder));
            // The host's own table alone opens a window, by what each asked for.
            if let Some((opener, responder)) = waits(self.host())
                && opener == seat
                && !e.action.social()
            {
                self.makes(responder, &DuelAction::Answer(Answer { seat: responder, respond: false }), cuts)?;
            }
            self.makes(seat, &e.action, cuts)?;
            if !DuelGame::is_talk(&e.action) && dice.one_in(25) {
                let words = [None, Some(0), Some(1)][usize::try_from(dice.below(3)).expect("small")];
                self.back(seat, &e.action, words, cuts)?;
            }
            if dice.one_in(5) {
                self.quiet(cuts)?;
            }
        }
        self.quiet(0)?;
        let (here, there) = (moves(self.host()), moves(&self.plain));
        if here != there {
            let k = here.iter().zip(&there).position(|(a, b)| a != b).unwrap_or(here.len().min(there.len()));
            let from = k.saturating_sub(3);
            let part = |all: &[(Option<i32>, DuelAction)]| {
                all.iter().skip(from).take(6).map(|m| format!("  {m:?}")).collect::<Vec<_>>().join("\n")
            };
            return Err(format!("the host's log holds\n{}\nwhere these were made\n{}", part(&here), part(&there)));
        }
        Ok(())
    }
}

/// The duel over a line that goes down once in so many beats: what the line did, how often the guest sat down again and tried.
fn played(record: &DuelRecord, n: u64) -> Result<String, String> {
    let mut dice = Dice(n);
    let cuts = [40, 120, 400][usize::try_from(n % 3).expect("small")];
    let windows = [duel_wire::ACTIVATIONS, duel_wire::OFF, duel_wire::SUMMONS, duel_wire::FULL];
    let mut waits = || windows[usize::try_from(dice.below(4)).expect("small")];
    let (hosts, guests) = (waits(), waits());
    KEPT.set(record.header.seed.cast_unsigned());
    WORLD.with_borrow_mut(|w| {
        *w = World {
            beat: 0,
            dice: Dice(n ^ 0x5eed),
            door: None,
            knocks: VecDeque::new(),
            lines: Vec::new(),
            told: Told::default(),
        };
    });
    let mut two = vec![device(&record.header, 0, hosts), device(&record.header, 1, guests)];
    for name in ["duel:bar:new", "duel:setup:who:3", "duel:setup:where:1", "duel:setup:open"] {
        two[0].click(name);
    }
    let code = two[0].duel().net.code.clone().expect("a code");
    let plain = DuelGame::start(&record.header, 0).expect("a duel dealt");
    let mut pair = Pair {
        two,
        plain,
        code,
        begun: Instant::now(),
        since: 0,
        calm: 0,
        asks: false,
        held: 0,
        again: 0,
        tried: 0,
        backs: 0,
    };
    pair.joins();
    while pair.two[1].duel().shown().is_none() {
        pair.beats(1)?;
        pair.weather(cuts)?;
    }
    if moves(pair.host()) != moves(&pair.plain) {
        return Err("another duel was dealt".into());
    }
    pair.plays(record, &mut dice, cuts)?;
    let (told, beats) = WORLD.with_borrow(|w| (w.told, w.beat));
    Ok(format!(
        "{} moves, {beats} beats, {} said, {} lost, {} ends, {} joined again, {} tried, {} taken back, {} times held to each other, {:.1} s",
        pair.plain.cursor,
        told.said,
        told.lost,
        told.ends,
        pair.again,
        pair.tried,
        pair.backs,
        pair.held,
        pair.begun.elapsed().as_secs_f32()
    ))
}

fn kept(text: &str) -> DuelRecord {
    DuelCodec::decode(text).expect("a duel's log")
}

#[test]
fn a_whole_duel_over_a_bad_line_is_the_duel_it_was() {
    let record = kept(include_str!("../../neue-lanes/src/duel_evening/judged.json"));
    for n in 0..2 {
        let said = played(&record, n).unwrap_or_else(|why| panic!("over line {n}: {why}"));
        println!("{n}: {said}");
    }
}

#[test]
fn the_evening_s_duels_over_bad_lines() {
    let Ok(folder) = std::env::var("NEUE_EVENING") else { return };
    let part = std::env::var("NEUE_EVENING_PART").unwrap_or_else(|_| "0/1".into());
    let (k, of) = part.split_once('/').expect("k/n");
    let (k, of): (u64, u64) = (k.parse().expect("k"), of.parse().expect("n"));
    let number = |p: &PathBuf| p.file_stem().and_then(|s| s.to_str()).and_then(|s| s.parse::<u64>().ok());
    let all = std::fs::read_dir(folder).expect("a folder").map(|f| f.expect("a file").path());
    let mut all: Vec<(u64, PathBuf)> =
        all.filter_map(|p| Some((number(&p)?, p))).filter(|(n, _)| n % of == k).collect();
    all.sort();
    let mut faults = 0;
    for (n, path) in all {
        let record = kept(&std::fs::read_to_string(path).expect("a log"));
        // One that falls says so, and the rest are played.
        let said = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| played(&record, n)))
            .unwrap_or_else(|_| Err("it fell".into()));
        faults += usize::from(said.is_err());
        println!("{n}: {}", said.unwrap_or_else(|why| format!("FAULT {why}")));
    }
    assert_eq!(faults, 0);
}
