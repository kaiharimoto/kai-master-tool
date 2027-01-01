//! What two devices say to each other, word by word: one app, and a link in the test's own hands at its other end, so each
//! message is seen as it is sent and each moment is the test's. Two whole apps over a real socket are `duel_net.rs`'s.

use neue_pages_common as common;

use std::any::Any;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::table::{MOMENT, Table, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction, Move, Zone};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::lounge::lounge_match::MatchScore;
use neue_core::duel::net::duel_wire::{
    self, Hello, Intent, Look, Rejected, SetWindows, TakeBack, Update, Welcome, Wire,
};
use neue_core::duel::net::{duel_host, duel_mirror, pair_code};
use neue_core::duel::state::{Arrow, PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::duel::view::{DuelView, ViewCard};
use neue_core::kotlinx::Map;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::mapper::puzzles;
use neue_pages::pages::duel::duels::{Aim, Duels};
use neue_pages::pages::duel::net::{Network, Role, table_over};
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_parity::hurt;

type Hears = Box<dyn FnMut(Result<String, String>) + Send>;
type Says = Box<dyn Fn(Option<String>)>;
type Open = (String, u16, Box<dyn Any>);
type Arrival = Result<(Box<dyn Any + Send>, String), String>;
type Guests = Box<dyn FnMut(Arrival) + Send>;

/// The far ends of every link, and the door of the table open.
#[derive(Default)]
struct Far {
    door: Option<Guests>,
    /// Whether what holds the door open was let go of.
    shut: Rc<Cell<bool>>,
    hears: Option<Hears>,
    /// What was said on each link, none where it was closed.
    said: Vec<Rc<RefCell<Vec<Option<Wire>>>>>,
}

thread_local! {
    static FAR: RefCell<Far> = RefCell::default();
    /// The next number nobody could tell beforehand.
    static CHANCE: Cell<u64> = const { Cell::new(41) };
}

struct Door(Rc<Cell<bool>>);

impl Drop for Door {
    fn drop(&mut self) {
        self.0.set(true);
    }
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn open(guests: Guests, _: Option<u16>) -> Result<Option<Open>, String> {
    FAR.with_borrow_mut(|far| {
        far.door = Some(guests);
        far.shut = Rc::default();
        Ok(Some(("192.0.2.7".into(), 4_321, Box::new(Door(far.shut.clone())) as Box<dyn Any>)))
    })
}

#[allow(clippy::unnecessary_wraps)] // As the app has them.
fn dial(host: &str, port: u16) -> Result<Box<dyn Any + Send>, String> {
    assert_eq!((host, port), ("192.0.2.7", 4_321));
    Ok(Box::new(()))
}

#[allow(clippy::needless_pass_by_value)] // As the app has them.
fn talk(socket: Box<dyn Any + Send>, hears: Hears) -> Result<Says, String> {
    if socket.is::<&str>() {
        return Err("it is no socket".into());
    }
    let said = Rc::<RefCell<Vec<Option<Wire>>>>::default();
    FAR.with_borrow_mut(|far| {
        far.hears = Some(hears);
        far.said.push(said.clone());
    });
    Ok(Box::new(move |text| {
        said.borrow_mut().push(text.map(|t| duel_wire::decode(&t).expect("a message")));
    }))
}

fn app() -> Table {
    FAR.with_borrow_mut(|far| *far = Far::default());
    CHANCE.set(41);
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    table_over(&mut t.window.hands.app, Network { open, dial, talk });
    t.duels(|d, _| d.net.chance = || CHANCE.get());
    t.window.hands.app.update_settings(|s| s.duel.opening_roll = false);
    t
}

/// The window as it stands once what was told is heard.
fn heard(t: &mut Table) {
    t.window.settled();
    t.still();
}

/// Said to the app on the link.
fn say(t: &mut Table, wire: &Wire) {
    let text = duel_wire::encode(wire).expect("a message");
    FAR.with_borrow_mut(|far| far.hears.as_mut().expect("a link")(Ok(text)));
    heard(t);
}

fn ends(t: &mut Table) {
    FAR.with_borrow_mut(|far| far.hears.as_mut().expect("a link")(Err("gone".into())));
    heard(t);
}

fn links() -> usize {
    FAR.with_borrow(|far| far.said.len())
}

/// What the app said on the last link since this was last asked.
fn said() -> Vec<Option<Wire>> {
    FAR.with_borrow(|far| far.said.last().expect("a link").take())
}

fn updates(said: &[Option<Wire>]) -> Vec<Update> {
    said.iter().filter_map(|w| if let Some(Wire::Update(u)) = w { Some(u.clone()) } else { None }).collect()
}

/// The only table the app sent since this was last asked.
fn update() -> Update {
    let all = updates(&said());
    assert_eq!(all.len(), 1, "one table after one change");
    all.into_iter().next().expect("it")
}

// ---- the host's side

fn hosted() -> Table {
    let mut t = app();
    hosts(&mut t);
    t
}

fn hosts(t: &mut Table) {
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:1");
    t.click("duel:setup:open");
}

fn arrives(t: &mut Table) {
    FAR.with_borrow_mut(|far| far.door.as_mut().expect("a table")(Ok((Box::new(()), "192.0.2.9".into()))));
    heard(t);
}

fn secret(t: &Table) -> i32 {
    pair_code::decode(t.duel().net.code.as_deref().expect("a code")).expect("a code").secret
}

fn hello(t: &Table) -> Hello {
    Hello {
        proto: duel_wire::PROTO,
        name: "Sam".into(),
        main: common::table::header(&t.window).seats[1].main.clone(),
        extra: common::table::header(&t.window).seats[1].extra.clone(),
        deck_name: "Tin Harbour".into(),
        secret: secret(t),
        token: None,
        windows: duel_wire::OFF.into(),
        side: None,
    }
}

fn welcomed(said: &[Option<Wire>]) -> Welcome {
    let found = said.iter().find_map(|w| if let Some(Wire::Welcome(w)) = w { Some(w.clone()) } else { None });
    found.expect("a welcome")
}

/// A guest across the table, and its token.
fn seated(windows: &str) -> (Table, String) {
    let mut t = hosted();
    arrives(&mut t);
    let hello = Hello { windows: windows.into(), ..hello(&t) };
    say(&mut t, &Wire::Hello(hello));
    let token = welcomed(&said()).token;
    (t, token)
}

/// What was said since this was last asked, as it goes over the wire, none where the link was closed.
fn words() -> Vec<Option<String>> {
    said().iter().map(|w| w.as_ref().map(|w| duel_wire::encode(w).expect("a message"))).collect()
}

fn spelt(wire: &Wire) -> String {
    duel_wire::encode(wire).expect("a message")
}

fn rejected(why: &str) -> [Option<String>; 2] {
    [Some(spelt(&Wire::Rejected(Rejected { reason: why.into() }))), None]
}

fn intent(seq: i32, action: DuelAction) -> Wire {
    Wire::Intent(Intent::new(seq, vec![action], false))
}

fn lp(seat: i32, delta: i32) -> DuelAction {
    DuelAction::Lp(action::Lp { seat, delta, set: None })
}

/// The duel in play as the folder keeps it.
fn kept(t: &Table) -> usize {
    let path = t.window.dir.path().join("data").join("duel").join("current.json");
    let text = std::fs::read_to_string(path).expect("the duel in play");
    DuelCodec::decode(&text).expect("a duel").cursor.try_into().expect("a place")
}

fn waits(t: &Table) -> Option<i32> {
    t.duel().waiting_for()
}

#[test]
fn a_guest_is_dealt_a_duel_of_its_own_and_sent_all_of_it() {
    let mut t = app();
    t.window.hands.app.update_settings(|s| {
        s.duel.opening_roll = true;
        s.duel.windows = duel_wire::ALWAYS.into();
    });
    t.duels(|d, _| d.bottom = 1);
    hosts(&mut t);
    assert_eq!((t.bottom(), secret(&t)), (0, 42));
    CHANCE.set(77);
    arrives(&mut t);
    assert!(t.duel().shown().is_none() && said().is_empty(), "nothing before the code");
    // One who goes without it was never here.
    ends(&mut t);
    assert_eq!(t.duel().net.status.as_deref(), Some("Waiting for someone to join"));
    arrives(&mut t);
    let hello = hello(&t);
    say(&mut t, &Wire::Hello(hello.clone()));
    let all = said();
    assert!(matches!(all[..], [Some(Wire::Welcome(_)), Some(Wire::Update(_))]), "{all:?}");
    let welcome = welcomed(&all);
    assert_eq!((welcome.seat, welcome.proto, welcome.host_name.as_str()), (1, duel_wire::PROTO, "Player 1"));
    assert!(welcome.token.len() > 16, "{}", welcome.token);
    let game = t.duel().game.clone().expect("a duel");
    assert_eq!((game.header.id.clone(), game.header.seed, game.header.created), (format!("n{MOMENT}"), 77, MOMENT));
    assert!(game.header.opening_roll);
    let far = &game.header.seats[1];
    assert_eq!((far.name.as_str(), far.deck_name.as_str(), &far.main), ("Sam", "Tin Harbour", &hello.main));
    let sent = &updates(&all)[0];
    let cursor = i32::try_from(game.cursor).expect("a few");
    assert_eq!((sent.cursor, sent.lines.len(), sent.waiting_for), (cursor, game.cursor, None));
    assert_eq!(t.duel().net.status.as_deref(), Some("Playing Sam over the network"));
    assert!(!t.window.hands.app.dialog_open());
}

/// Each update carries what the guest has not had, a guest who comes back all of it, and the duel is on the disk by then.
#[test]
fn a_guest_is_sent_each_line_once_and_all_of_them_when_it_is_back() {
    let (mut t, token) = seated(duel_wire::OFF);
    let start = t.entries();
    t.played("lp -100");
    let one = update();
    let at = i32::try_from(start).expect("a few");
    assert_eq!(one.lines.iter().map(|l| l.i).collect::<Vec<_>>(), [at]);
    assert_eq!((one.cursor, kept(&t)), (at + 1, start + 1));
    let game = t.duel().game.clone().expect("a duel");
    assert_eq!(game.entries.last().expect("a move").at, MOMENT);
    t.pass(100);
    say(&mut t, &intent(1, lp(1, -200)));
    let two = update();
    assert_eq!(two.lines.iter().map(|l| l.i).collect::<Vec<_>>(), [at + 1]);
    assert_eq!(kept(&t), start + 2, "a guest's move is kept as the host's are");
    let game = t.duel().game.clone().expect("a duel");
    assert_eq!(
        (game.entries.last().expect("a move").at, game.entries.last().expect("a move").seat),
        (MOMENT + 100, Some(1))
    );
    // Gone; the host plays on, and nothing is said to nobody.
    ends(&mut t);
    t.played("lp -300");
    assert!(said().is_empty());
    arrives(&mut t);
    let back = Hello { token: Some(token.clone()), ..hello(&t) };
    say(&mut t, &Wire::Hello(back));
    let all = said();
    assert_eq!(welcomed(&all).token, token, "the seat is the one it had");
    let whole = updates(&all);
    assert_eq!(whole[0].lines.iter().map(|l| l.i).collect::<Vec<_>>(), (0..at + 3).collect::<Vec<_>>());
    assert_eq!(t.entries(), start + 3, "and the duel goes on where it was");
}

/// A seat is its token's: with another, with none, or at a duel the host has put there since, nobody has it.
#[test]
fn a_seat_is_nobody_elses() {
    let (mut t, token) = seated(duel_wire::OFF);
    let id = t.duel().game.as_ref().expect("a duel").header.id.clone();
    // Heard from since it sat down, so it had its token (`a_guest_whose_welcome_never_came_has_its_seat`).
    say(&mut t, &Wire::Look(Look { open: false }));
    ends(&mut t);
    for other in [None, Some("another".to_string())] {
        arrives(&mut t);
        let hello = Hello { token: other, ..hello(&t) };
        say(&mut t, &Wire::Hello(hello));
        assert_eq!(words(), rejected("A duel is in play at this table."));
        // Turned away it is a stranger: nothing it asks is done.
        assert_eq!(t.duel().net.peer.as_deref(), Some("Sam"));
    }
    assert_eq!(t.duel().game.as_ref().expect("a duel").header.id, id);
    // Another duel of the host's own: the guest is told at once, and what it still sends is nothing's to answer.
    arrives(&mut t);
    let back = Hello { token: Some(token.clone()), ..hello(&t) };
    say(&mut t, &Wire::Hello(back));
    let _ = said();
    let other = common::table::header(&t.window);
    t.duels(|d, app| d.start(app, &other));
    assert_eq!(words(), [Some(spelt(&Wire::Bye)), None]);
    assert_eq!((t.duel().net.role, t.duel().net.code.is_none()), (None, true), "the table is this screen's own again");
    let was = t.log();
    say(&mut t, &intent(5, lp(1, -100)));
    assert_eq!(t.log(), was);
    t.played("lp -1");
    assert_eq!(words(), [], "nor is it told what is on the table now");
    // Its token is no seat at a table opened after.
    hosts(&mut t);
    arrives(&mut t);
    let back = Hello { token: Some(token.clone()), ..hello(&t) };
    say(&mut t, &Wire::Hello(back));
    assert_ne!(welcomed(&said()).token, token);
}

/// The code comes first on every link, not only on the first: after a guest is gone, whoever finds the door says it too.
#[test]
fn each_link_says_the_code_before_anything_else() {
    let (mut t, _) = seated(duel_wire::OFF);
    let from = t.entries();
    let asks = Wire::TakeBack(TakeBack::new(true, false));
    // Were it heard, the host's next move would wait for an answer.
    let waits = Wire::SetWindows(SetWindows { windows: duel_wire::ALWAYS.into() });
    for unasked in [waits, intent(1, lp(1, -100)), asks] {
        ends(&mut t);
        arrives(&mut t);
        // The host's own move meanwhile is not told to whoever stands at the door.
        t.duels(|d, app| assert!(d.act(app, &[lp(0, -1)], Some(0))));
        assert!(said().is_empty());
        let before = t.log();
        say(&mut t, &unasked);
        assert_eq!(words(), rejected("The code is not this table's."));
        assert_eq!((t.log(), t.duel().net.asked), (before, None));
    }
    assert_eq!(t.entries(), from + 3, "only the host's own moves were made");
}

#[test]
fn there_is_one_seat_across_the_table_and_one_link_to_it() {
    let (mut t, _) = seated(duel_wire::OFF);
    assert_eq!(links(), 1);
    let guest = FAR.with_borrow(|far| far.said[0].clone());
    guest.take();
    arrives(&mut t);
    arrives(&mut t);
    assert_eq!(links(), 2, "one more is heard at the door, and whoever knocks after is let go of");
    // With the code and no seat of its own, it is told so.
    let other = hello(&t);
    say(&mut t, &Wire::Hello(other));
    assert_eq!(words(), rejected("A duel is in play at this table."));
    t.played("lp -100");
    assert_eq!(updates(&guest.take()).len(), 1, "and the one who sits there is heard still");
    // No more will come, and one that could not be let in.
    FAR.with_borrow_mut(|far| far.door.as_mut().expect("a table")(Err("the port closed".into())));
    heard(&mut t);
    assert_eq!(t.note(), "Nobody else can join this table: the port closed");
    ends(&mut t);
    FAR.with_borrow_mut(|far| far.door.as_mut().expect("a table")(Ok((Box::new("no socket"), "192.0.2.9".into()))));
    heard(&mut t);
    assert_eq!(t.note(), "A player could not be let in: it is no socket");
    // A door of a table that was left is nobody's.
    let old = FAR.with_borrow_mut(|far| far.door.take());
    t.duels(|d, _| d.leave_table());
    assert!(FAR.with_borrow(|far| far.shut.get()), "the table is closed");
    hosts(&mut t);
    let before = links();
    old.expect("the old door")(Ok((Box::new(()), "192.0.2.9".into())));
    heard(&mut t);
    assert_eq!(links(), before);
}

/// The guest joins again while its old link still stands, as when its network ended with no goodbye.
#[test]
fn a_guest_comes_back_over_its_own_old_link_and_nobody_else_does() {
    let (mut t, token) = seated(duel_wire::OFF);
    let id = t.duel().game.as_ref().expect("a duel").header.id.clone();
    let old = FAR.with_borrow(|far| far.said[0].clone());
    let ask = |t: &Table, token: Option<&str>, by: i32| {
        Wire::Hello(Hello { token: token.map(str::to_string), secret: secret(t) + by, ..hello(t) })
    };
    let in_play = "A duel is in play at this table.";
    let code = "The code is not this table's.";
    for (first, why) in [
        (ask(&t, None, 0), in_play),
        (ask(&t, Some("another"), 0), in_play),
        (ask(&t, Some(&token), 1), code),
        (intent(1, lp(1, -100)), code),
    ] {
        arrives(&mut t);
        let before = t.log();
        say(&mut t, &first);
        assert_eq!((words(), t.log()), (rejected(why).to_vec(), before));
    }
    assert!(old.take().is_empty(), "the guest hears nothing of them");
    arrives(&mut t);
    let back = ask(&t, Some(&token), 0);
    say(&mut t, &back);
    let heard = said();
    assert_eq!((welcomed(&heard).token, updates(&heard).len()), (token, 1));
    let left: Vec<_> = old.take().iter().map(|w| w.as_ref().map(spelt)).collect();
    assert_eq!(left, rejected("This seat was taken up again from elsewhere."));
    assert_eq!(t.duel().game.as_ref().expect("a duel").header.id, id);
    assert_eq!(t.duel().net.status.as_deref(), Some("Playing Sam over the network"));
    t.played("lp -100");
    assert_eq!(update().lines.len(), 1, "it is heard on its new link");
}

/// A device that has not given the code holds no seat: whoever gives it sits down past it.
#[test]
fn a_silent_device_keeps_nobody_from_the_table() {
    let mut t = hosted();
    arrives(&mut t);
    let silent = FAR.with_borrow(|far| far.said[0].clone());
    arrives(&mut t);
    let right = hello(&t);
    say(&mut t, &Wire::Hello(right));
    assert_eq!(updates(&said()).len(), 1);
    assert_eq!(silent.take().len(), 2, "told, and let go of");
    assert_eq!(t.duel().net.peer.as_deref(), Some("Sam"));
}

/// Wrong codes are counted for the address they come from.
#[test]
fn guessing_waits_by_address() {
    let mut t = hosted();
    let wrong = Hello { secret: secret(&t) + 1, ..hello(&t) };
    for k in 0..6 {
        arrives(&mut t);
        say(&mut t, &Wire::Hello(wrong.clone()));
        let all = words();
        assert_eq!(all == rejected("The code is not this table's."), k < 5, "{all:?}");
    }
    FAR.with_borrow_mut(|far| far.door.as_mut().expect("a table")(Ok((Box::new(()), "192.0.2.10".into()))));
    heard(&mut t);
    let right = hello(&t);
    say(&mut t, &Wire::Hello(right));
    assert_eq!(updates(&said()).len(), 1, "another device waits for nobody's guesses");
}

/// The guest's setting said again changes nothing, and nothing is written for it; another is kept with the table.
#[test]
fn a_setting_said_again_writes_nothing() {
    let (mut t, _) = seated(duel_wire::OFF);
    let kept = t.window.dir.path().join("data/duel/net/current.json");
    std::fs::remove_file(&kept).expect("kept as the guest sat down");
    let set = |windows: &str| Wire::SetWindows(SetWindows { windows: windows.into() });
    say(&mut t, &set(duel_wire::OFF));
    assert!(!kept.exists());
    say(&mut t, &set(duel_wire::ALWAYS));
    assert!(std::fs::read_to_string(&kept).expect("kept again").contains(duel_wire::ALWAYS));
}

/// The line went before the welcome came: the guest has no token to come back by, and has its seat all the same. Nobody else has, nor
/// has it once it was heard from, or while its first link still stands.
#[test]
fn a_guest_whose_welcome_never_came_has_its_seat() {
    let (mut t, token) = seated(duel_wire::OFF);
    let duel = |t: &Table| (t.log(), t.duel().game.as_ref().expect("a duel").header.id.clone());
    let was = duel(&t);
    let came = hello(&t);
    let comes = |t: &mut Table, hello: &Hello| {
        arrives(t);
        say(t, &Wire::Hello(hello.clone()));
        words()
    };
    let full = rejected("A duel is in play at this table.");
    let first = FAR.with_borrow_mut(|far| far.hears.take());
    assert_eq!(comes(&mut t, &came), full, "its first link still stands");
    first.expect("its link")(Err("gone".into()));
    heard(&mut t);
    for other in [
        Hello { name: "Robin".into(), ..came.clone() },
        Hello { main: came.main[1..].to_vec(), ..came.clone() },
        Hello { deck_name: "Lantern Parade".into(), ..came.clone() },
        Hello { side: Some(Vec::new()), ..came.clone() },
        Hello { token: Some("made up".into()), ..came.clone() },
    ] {
        assert_eq!(comes(&mut t, &other), full);
    }
    // What it waits for may be another thing by now.
    arrives(&mut t);
    say(&mut t, &Wire::Hello(Hello { windows: duel_wire::ALWAYS.into(), ..came.clone() }));
    let told = said();
    assert_eq!((welcomed(&told).token, updates(&told).len()), (token, 1));
    assert_eq!(updates(&told)[0].lines.len(), t.entries(), "the whole log");
    assert_eq!(duel(&t), was, "the same duel");
    // Heard from, it has its token.
    say(&mut t, &Wire::Look(Look { open: false }));
    ends(&mut t);
    assert_eq!(comes(&mut t, &came), full);
    // So has one that came back by it, whatever it said since.
    let (mut t, token) = seated(duel_wire::OFF);
    let came = hello(&t);
    ends(&mut t);
    arrives(&mut t);
    say(&mut t, &Wire::Hello(Hello { token: Some(token.clone()), ..came.clone() }));
    assert_eq!(welcomed(&said()).token, token);
    ends(&mut t);
    arrives(&mut t);
    say(&mut t, &Wire::Hello(came));
    assert_eq!(words(), rejected("A duel is in play at this table."));
}

/// What holds the table for the guest is the guest's own to say, when it sits down and after.
#[test]
fn the_guest_says_what_waits_for_it() {
    let draw = DuelAction::Draw(action::Draw { seat: 0, n: 1 });
    let (mut t, _) = seated(duel_wire::OFF);
    assert!(t.duels(|d, app| d.act(app, std::slice::from_ref(&draw), Some(0))));
    assert_eq!((waits(&t), update().waiting_for), (None, None));
    say(&mut t, &Wire::SetWindows(SetWindows { windows: duel_wire::ALWAYS.into() }));
    assert!(t.duels(|d, app| d.act(app, std::slice::from_ref(&draw), Some(0))));
    assert_eq!((waits(&t), update().waiting_for), (Some(1), Some(1)));
    // Refused while it waits, and let go ahead once: the leave is that move's, made or not.
    assert!(!t.duels(|d, app| d.act(app, std::slice::from_ref(&draw), Some(0))));
    assert_eq!(t.note(), "Waiting for Sam to respond or pass");
    t.click("duel:net:anyway");
    assert!(t.duels(|d, app| d.act(app, std::slice::from_ref(&draw), Some(0))) && t.duel().problem.is_none());
    let was = t.entries();
    assert!(!t.duels(|d, app| d.act(app, std::slice::from_ref(&draw), Some(0))));
    assert_eq!(t.entries(), was);
    // The guest may go on too.
    say(&mut t, &intent(1, DuelAction::Answer(action::Answer { seat: 1, respond: false })));
    assert_eq!(waits(&t), None);
    let (t, _) = seated(duel_wire::ALWAYS);
    let mut t = t;
    assert!(t.duels(|d, app| d.act(app, &[draw], Some(0))));
    assert_eq!(waits(&t), Some(1), "from the first");
}

/// A guest's yes counts once, for what the host asked, until the host moves on or is told no.
#[test]
fn a_yes_is_only_an_answer() {
    let yes = Wire::TakeBack(TakeBack::new(false, true));
    let no = Wire::TakeBack(TakeBack::new(false, false));
    let (mut t, _) = seated(duel_wire::OFF);
    t.played("lp -50");
    t.played("lp -100");
    let _ = said();
    let was = t.log();
    say(&mut t, &yes);
    assert_eq!(t.log(), was, "nobody asked");
    // Asked and given: the last move is gone, on the disk too, and the guest sees it so.
    t.click("duel:bar:undo");
    let asked = update();
    assert_eq!((asked.take_back_from, asked.lines.len()), (Some(0), 0));
    let count = t.entries();
    say(&mut t, &yes);
    let after = update();
    assert_eq!((after.cursor, after.take_back_from), (asked.cursor - 1, None));
    assert_eq!(kept(&t), count - 1);
    // Once: the same yes come twice, and one after another move.
    let was = t.log();
    say(&mut t, &yes);
    assert_eq!(t.log(), was);
    t.played("lp -200");
    let was = t.log();
    say(&mut t, &yes);
    assert_eq!(t.log(), was);
    // Asked, and told no: a yes after that is nobody's.
    t.click("duel:bar:undo");
    say(&mut t, &no);
    assert_eq!(t.note(), "Sam would rather you did not take it back");
    say(&mut t, &yes);
    assert_eq!(t.log(), was);
    // Asked, and another move made: it is over.
    t.click("duel:bar:undo");
    t.played("lp -300");
    let was = t.log();
    say(&mut t, &yes);
    assert_eq!(t.log(), was);
    // Words are no move: what was asked stands, of the words now the last.
    t.click("duel:bar:undo");
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Chat(action::Chat { text: "Well?".into(), seat: 0 })], Some(0))));
    let was = t.log();
    say(&mut t, &yes);
    assert_ne!(t.log(), was);
}

/// What the guest asks back is its own last move, or nothing.
#[test]
fn a_guest_takes_back_only_its_own() {
    let asks = Wire::TakeBack(TakeBack::new(true, false));
    let (mut t, _) = seated(duel_wire::OFF);
    t.played("lp -100");
    let (was, stood) = (t.log(), t.entries());
    say(&mut t, &asks);
    let _ = said();
    t.click("duel:net:allow");
    // Whoever asked hears why, and not the host who allowed it.
    assert_eq!((t.note().as_str(), t.log() == was), ("", true));
    let all = said();
    let [Some(Wire::Refused(no))] = &all[..] else { panic!("one refusal: {all:?}") };
    assert_eq!((no.seq, no.reason.as_str()), (0, "The last move is not theirs to take back"));
    say(&mut t, &intent(1, lp(1, -100)));
    let _ = said();
    say(&mut t, &asks);
    t.click("duel:net:refuse");
    let all = said();
    let [Some(Wire::Refused(no))] = &all[..] else { panic!("one refusal: {all:?}") };
    assert_eq!((no.seq, no.reason.as_str()), (0, "Player 1 would rather you did not take it back"));
    assert!(!t.window.has("duel:net:allow"), "it is answered");
    say(&mut t, &asks);
    t.click("duel:net:allow");
    assert_eq!(t.duel().game.as_ref().expect("a duel").cursor, stood);
    assert_eq!(t.state().seat(1).expect("a seat").lp, 8_000);
}

/// Asked again on another link while the first was being allowed, it is about a move that is back already: nobody is asked for
/// the move before it.
#[test]
fn an_ask_of_before_a_move_was_taken_back_is_not_put_again() {
    let (mut t, _) = seated(duel_wire::OFF);
    say(&mut t, &intent(1, lp(1, -100)));
    say(&mut t, &intent(2, lp(1, -200)));
    let heard = |sent: Vec<Option<Wire>>| {
        let told =
            sent.into_iter().rev().find_map(|w| if let Some(Wire::Update(u)) = w { Some(u.taken) } else { None });
        told.expect("the table")
    };
    let asks = |taken| Wire::TakeBack(TakeBack { taken, ..TakeBack::new(true, false) });
    let first = heard(said());
    assert_eq!(first, Some(0));
    say(&mut t, &asks(first));
    t.click("duel:net:allow");
    assert_eq!(t.state().seat(1).expect("a seat").lp, 7_900);
    let now = heard(said());
    say(&mut t, &asks(first));
    assert!(t.duel().net.asked.is_none() && !t.window.has("duel:net:allow"), "that one is back already");
    // Asked at the table as it is now, it is the move before, and one from an app that does not say is asked as ever.
    for taken in [now, None] {
        say(&mut t, &asks(taken));
        assert!(t.duel().net.asked.is_some(), "{taken:?}");
        t.click("duel:net:refuse");
    }
}

/// A puzzle is saved from no table of two people's, one that was left among them; a replay read over that one is this screen's.
#[test]
fn a_puzzle_is_saved_from_no_table_of_two_devices() {
    let (mut t, _) = seated(duel_wire::OFF);
    let refusal = |t: &Table| puzzles::save_refusal(&t.window.hands.app);
    let theirs = Some("A table with another player is theirs and yours: nothing is saved from it.");
    assert_eq!(refusal(&t).as_deref(), theirs);
    t.duels(|d, _| d.leave_table());
    assert_eq!(refusal(&t).as_deref(), theirs);
    let other = DuelGame::start(&common::table::header(&t.window), 0).expect("it is dealt");
    t.duels(|d, _| assert!(d.open_game("Example", &other)));
    assert_ne!(refusal(&t).as_deref(), theirs);
}

/// A table left keeps the duel at the seat it was played from, and nothing of the link: not its code, its asking nor the
/// guest's seat.
#[test]
fn a_table_left_keeps_its_seat_and_no_link() {
    let (mut t, token) = seated(duel_wire::OFF);
    say(&mut t, &Wire::TakeBack(TakeBack::new(true, false)));
    let _ = said();
    t.click("duel:bar:undo");
    t.duels(|d, _| d.leave_table());
    let last = said();
    assert!(matches!(last[..], [Some(Wire::Update(_)), Some(Wire::Bye), None]), "{last:?}");
    let net = &t.duel().net;
    assert_eq!((net.role, net.asked, net.remote_waiting), (Some(Role::Host), None, None));
    assert_eq!((net.status.as_deref(), net.peer.as_deref()), (Some("You left this table"), Some("Sam")));
    assert!(net.code.is_none() && t.duel().left());
    hosts(&mut t);
    arrives(&mut t);
    let back = Hello { token: Some(token.clone()), ..hello(&t) };
    say(&mut t, &Wire::Hello(back));
    assert_ne!(welcomed(&said()).token, token, "another table is another seat");
    // And what the host had asked of the one before is not this one's to grant.
    t.played("lp -100");
    let was = t.log();
    say(&mut t, &Wire::TakeBack(TakeBack::new(false, true)));
    assert_eq!(t.log(), was);
    // The guest's own word that it goes.
    let _ = said();
    say(&mut t, &Wire::Bye);
    assert_eq!(t.duel().net.status.as_deref(), Some("Sam left the table."));
    assert_eq!(words(), [None], "the link is closed");
}

// ---- the guest's side

/// A code of the far table's.
fn code() -> String {
    pair_code::encode(&pair_code::Table { host: "192.0.2.7".into(), port: 4_321, secret: 9 }).expect("a code")
}

fn joins(t: &mut Table) {
    let links = links();
    t.click("duel:bar:new");
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:2");
    t.click("duel:setup:code");
    t.window.hands.typed(&code());
    t.still();
    t.click("duel:setup:join");
    let begun = Instant::now();
    while self::links() == links {
        assert!(begun.elapsed() < Duration::from_mins(1), "no link");
        std::thread::sleep(Duration::from_millis(2));
        t.window.hands.dispatch(Input::Tick);
    }
    heard(t);
}

fn greeting() -> Hello {
    match &said()[..] {
        [Some(Wire::Hello(hello))] => hello.clone(),
        other => panic!("a greeting and no more: {other:?}"),
    }
}

/// A duel on the far device, as it would send it.
struct Host {
    game: DuelGame,
    window: Table,
}

impl Host {
    fn new() -> Self {
        let window = Table::desk();
        Host { game: window.duel().game.clone().expect("a duel"), window }
    }

    fn acts(&mut self, seat: i32, action: DuelAction) {
        self.window.duels(|d, app| assert!(d.act(app, &[action], Some(seat))));
        self.game = self.window.duel().game.clone().expect("a duel");
    }

    fn sends(&self, from: usize, asked: Option<i32>) -> Wire {
        let app = &self.window.window.hands.app;
        let pool = self.window.duel().pool(app);
        Wire::Update(duel_host::update(&self.game, Some(1), from, self.game.header.seed, &pool, asked).expect("sent"))
    }
}

fn welcome(name: &str) -> Wire {
    Wire::Welcome(Welcome {
        seat: 1,
        token: "seat-one".into(),
        host_name: name.into(),
        proto: duel_wire::PROTO,
        looks: true,
    })
}

/// This app sat down at the far table.
fn sits() -> (Table, Host) {
    let host = Host::new();
    let mut t = app();
    joins(&mut t);
    let _ = greeting();
    say(&mut t, &welcome("Robin"));
    say(&mut t, &host.sends(0, None));
    (t, host)
}

#[test]
fn a_guest_brings_its_deck_its_name_and_what_waits_for_it() {
    let mut t = app();
    t.window.hands.app.update_settings(|s| s.duel.windows = duel_wire::SUMMONS.into());
    joins(&mut t);
    assert_eq!(t.duel().net.status.as_deref(), Some("Joining\u{2026}"));
    assert_eq!((t.duel().net.role, t.bottom()), (Some(Role::Guest), 1));
    let hello = greeting();
    let deck = &t.window.hands.app.builder.deck;
    let ids = [&deck.main, &deck.extra].map(|part| part.iter().map(|c| c.0).collect::<Vec<_>>());
    assert_eq!([hello.main, hello.extra], ids);
    assert_eq!(
        (hello.name.as_str(), hello.secret, hello.token, hello.windows.as_str()),
        ("Player 1", 9, None, "summons")
    );
    assert_eq!((hello.proto, hello.deck_name.as_str()), (duel_wire::PROTO, "deck"));
    // A host with no name is the host.
    say(&mut t, &welcome("  "));
    assert_eq!(t.duel().net.peer.as_deref(), Some("Host"));
    assert_eq!(t.duel().net.status.as_deref(), Some("Playing Host over the network"));
    assert!(!t.window.hands.app.dialog_open());
    // Sat down once, it comes back by the token it was given, whether or not its file is there.
    let file = t.window.dir.path().join("data").join("duel").join("net").join("seat-9.txt");
    assert_eq!(std::fs::read_to_string(&file).expect("kept"), "seat-one");
    std::fs::remove_file(&file).expect("removed");
    ends(&mut t);
    t.duels(|d, _| d.leave_table());
    joins(&mut t);
    assert_eq!(greeting().token.as_deref(), Some("seat-one"));
    // And after the app is started again by its file, whatever space somebody left in it.
    let mut again = app();
    std::fs::create_dir_all(again.window.dir.path().join("data").join("duel").join("net")).expect("a folder");
    let file = again.window.dir.path().join("data").join("duel").join("net").join("seat-9.txt");
    std::fs::write(file, " seat-two\n").expect("written");
    joins(&mut again);
    assert_eq!(greeting().token.as_deref(), Some("seat-two"));
}

/// A host's app of before has no next game: the guest is told so when it comes back to one that is over, and is offered nothing.
#[test]
fn a_host_of_before_offers_no_next_game() {
    let (mut t, mut host) = sits();
    host.acts(0, lp(0, -8_000));
    say(&mut t, &host.sends(0, None));
    assert!(t.window.mentions("wins") && !t.window.has("duel:games:next") && !t.window.mentions("game 2"));
    assert!(!t.duel().holds_the_screen());
    let mut back = app();
    joins(&mut back);
    say(&mut back, &welcome("Robin"));
    say(&mut back, &host.sends(0, None));
    assert!(back.note().contains("this game is over"), "{}", back.note());
}

/// The score is the host's to say, and this device's own table stands beside it where the two differ.
#[test]
fn a_score_that_is_not_the_tables_own_is_said_to_be_so() {
    let mut host = Host::new();
    let mut t = app();
    joins(&mut t);
    say(&mut t, &welcome("Robin"));
    host.acts(0, lp(0, -8_000));
    let says = |game: i32, wins: [i32; 2]| {
        let Wire::Update(update) = host.sends(0, None) else { panic!("a table") };
        let stands = MatchScore {
            best_of: 3,
            wins: wins.to_vec(),
            games: 1,
            siding: true,
            chooser: Some(0),
            sided: vec![false, false],
            first: None,
        };
        Wire::Update(Update { score: Some(stands), game: Some(game), ..update })
    };
    say(&mut t, &says(1, [0, 1]));
    assert!(t.window.mentions("1\u{2013}0 to you, game 2 of 3") && !t.window.mentions("By your own table"));
    say(&mut t, &says(1, [1, 0]));
    assert!(t.window.mentions("1\u{2013}0 to Robin"), "{:?}", t.window.said());
    assert!(t.window.says("By your own table it is 1\u{2013}0 to you."), "{:?}", t.window.said());
    // And of the match after it, whose games are counted from none.
    say(&mut t, &says(4, [0, 1]));
    assert!(!t.window.mentions("By your own table"));
    say(&mut t, &says(4, [1, 0]));
    assert!(t.window.says("By your own table it is 1\u{2013}0 to you."), "{:?}", t.window.said());
    // What is made at that table says which game it is.
    said();
    t.click("duel:bar:undo");
    assert!(matches!(said()[..], [Some(Wire::TakeBack(asks))] if asks.ask && asks.game == Some(4)));
    t.duels(|d, app| d.say(app, "well played"));
    assert!(matches!(&said()[..], [Some(Wire::Intent(says))] if says.game == Some(4)));
}

/// A game dealt and over while this device's line was down is another game all the same: its own Prep has both. The host's name is a
/// plain line.
#[test]
fn a_game_missed_whole_is_counted() {
    let mut host = Host::new();
    let mut t = app();
    t.window.hands.app.builder.deck_id = Some("deck".into());
    t.window.hands.app.update_settings(|s| s.duel.log_games = true);
    joins(&mut t);
    say(&mut t, &welcome("Robin\nsays \u{202e}this"));
    assert_eq!(t.duel().net.peer.as_deref(), Some("Robin says this"));
    say(&mut t, &host.sends(0, None));
    host.acts(0, lp(0, -8_000));
    let ended = |games: i32, wins: [i32; 2]| {
        let Wire::Update(update) = host.sends(0, None) else { panic!("a table") };
        let (siding, sided) = (games < 2, vec![false, false]);
        let score = MatchScore { best_of: 3, wins: wins.to_vec(), games, siding, chooser: Some(0), sided, first: None };
        Wire::Update(Update { score: Some(score), game: Some(games), ..update })
    };
    let games = |t: &mut Table| {
        t.window.hands.app.with(|prep: &mut Prep, _| prep.doc().games.iter().map(|g| g.game).collect::<Vec<_>>())
    };
    say(&mut t, &ended(1, [0, 1]));
    assert_eq!(games(&mut t), [1]);
    say(&mut t, &ended(1, [0, 1]));
    assert_eq!(games(&mut t), [1], "sent again it is the same one");
    say(&mut t, &ended(2, [0, 2]));
    assert_eq!(games(&mut t), [1, 2]);
    assert!(t.window.mentions("You won the match 2\u{2013}0"), "{:?}", t.window.said());
}

/// The log the guest has is what it was sent: added to, sent again, and shorter when something is taken back.
#[test]
fn a_guests_log_is_the_hosts() {
    let (mut t, mut host) = sits();
    let lines = |t: &Table| t.duel().net.lines.iter().map(|l| (l.i, l.text.clone())).collect::<Vec<_>>();
    let theirs = |host: &Host| {
        let Wire::Update(all) = host.sends(0, None) else { panic!("a table") };
        all.lines.iter().map(|l| (l.i, l.text.clone())).collect::<Vec<_>>()
    };
    for seat in [0, 1, 0] {
        let had = host.game.cursor;
        host.acts(seat, lp(seat, -100 * (seat + 1)));
        say(&mut t, &host.sends(had, None));
        assert_eq!(lines(&t), theirs(&host));
    }
    // Sent whole again, none stands twice.
    say(&mut t, &host.sends(0, None));
    assert_eq!(lines(&t), theirs(&host));
    // From the middle.
    say(&mut t, &host.sends(1, None));
    assert_eq!(lines(&t), theirs(&host));
    // Two taken back, and the last of them another move.
    host.window.duels(|d, app| d.undo(app));
    host.game = host.window.duel().game.clone().expect("a duel");
    say(&mut t, &host.sends(host.game.cursor, None));
    assert_eq!(lines(&t), theirs(&host));
    host.window.duels(|d, app| d.undo(app));
    host.acts(1, lp(1, -999));
    let cursor = host.game.cursor;
    say(&mut t, &host.sends(cursor - 1, None));
    assert_eq!(lines(&t), theirs(&host));
    // What a table asks and waits for is the last one's.
    say(&mut t, &host.sends(cursor, Some(0)));
    assert!(t.window.has("duel:net:allow"));
    say(&mut t, &host.sends(cursor, None));
    assert!(!t.window.has("duel:net:allow"));
}

#[test]
fn what_a_guest_asks_is_numbered_and_only_asked() {
    let (mut t, host) = sits();
    let _ = said();
    assert_eq!(t.duel().game.as_ref().map(|_| ()), None);
    for _ in 0..2 {
        assert!(t.duels(|d, app| d.act(app, &[lp(1, -100)], Some(1))));
    }
    t.duels(|d, _| d.net.force_next = true);
    for _ in 0..2 {
        assert!(t.duels(|d, app| d.act(app, &[lp(1, -100)], Some(1))));
    }
    let asked = |w: &Option<Wire>| {
        let Some(Wire::Intent(i)) = w else { panic!("{w:?}") };
        (i.seq, i.force, i.actions() == [lp(1, -100)])
    };
    let all: Vec<_> = said().iter().map(asked).collect();
    assert_eq!(all, [(1, false, true), (2, false, true), (3, true, true), (4, false, true)]);
    assert_eq!(t.state().seat(1).expect("a seat").lp, 8_000, "what it draws is what it was sent");
    // Its answers to what is asked of it.
    say(&mut t, &host.sends(0, Some(0)));
    t.click("duel:net:allow");
    assert_eq!(words(), [Some(spelt(&Wire::TakeBack(TakeBack::new(false, true))))]);
    assert!(!t.window.has("duel:net:allow"));
    say(&mut t, &host.sends(0, Some(0)));
    t.click("duel:net:refuse");
    assert_eq!(words(), [Some(spelt(&Wire::TakeBack(TakeBack::new(false, false))))]);
    t.click("duel:bar:undo");
    assert_eq!(words(), [Some(spelt(&Wire::TakeBack(TakeBack::new(true, false))))]);
    assert_eq!(t.note(), "Asked Robin to let you take it back");
}

/// A table made one that no duel is.
type Worse<'a> = Box<dyn Fn(&mut DuelView) + 'a>;

#[test]
fn a_table_that_cannot_be_drawn_is_said_and_one_that_turns_away_is_left() {
    let (mut t, host) = sits();
    let (mut turned, mut bad) = (host.sends(0, None), host.sends(0, None));
    let (Wire::Update(turned), Wire::Update(bad)) = (&mut turned, &mut bad) else { panic!("a table") };
    turned.view.turn = 4;
    say(&mut t, &Wire::Update(turned.clone()));
    bad.view.turn = 6;
    let card = bad.view.seats[1].hand[0].clone();
    let mut piled = card.clone();
    for _ in 0..5 {
        piled.under = vec![piled.clone(); 6];
    }
    let many = vec![card.clone(); 2_300];
    let some: Vec<_> = many.iter().cloned().map(Some).collect();
    let counted = (0..2_300).map(|n| (n.to_string(), 1)).collect();
    let worse: Vec<Worse> = vec![
        Box::new(|v| v.seats[0].deck = -1),
        Box::new(|v| v.seats[0].deck = 2_201),
        Box::new(|v| v.seats[0].deck = i32::MAX),
        Box::new(|v| v.seats.iter_mut().for_each(|s| s.deck = i32::MAX)),
        Box::new(|v| v.seats.clear()),
        Box::new(|v| v.seats.truncate(1)),
        Box::new(|v| v.seats.push(v.seats[0].clone())),
        Box::new(|v| v.seats[0].hand.clone_from(&many)),
        Box::new(|v| v.seats[0].extra.clone_from(&many)),
        Box::new(|v| v.seats[0].gy.clone_from(&many)),
        Box::new(|v| v.seats[0].banished.clone_from(&many)),
        Box::new(|v| v.seats[0].monsters.clone_from(&some)),
        Box::new(|v| v.seats[0].spells = vec![None; 2_300]),
        Box::new(|v| v.seats[0].field = Some(piled.clone())),
        Box::new(|v| v.seats[0].field = Some(ViewCard { counters: Map(Vec::clone(&counted)), ..card.clone() })),
        Box::new(|v| (v.seats[0].deck, v.seats[0].deck_known) = (1, Map(vec![(0, card.clone()), (1, card.clone())]))),
        Box::new(|v| v.seats[0].deck_known = Map(vec![(0, piled.clone())])),
        Box::new(|v| v.emz.clone_from(&some)),
        Box::new(|v| v.resolved = vec![1; 2_300]),
        Box::new(|v| v.arrows = vec![Arrow { seat: 0, from: None, to: vec![1; 2_300] }]),
    ];
    for (i, worse) in worse.iter().enumerate() {
        let mut bad = bad.clone();
        worse(&mut bad.view);
        t.duels(|d, _| d.problem = None);
        say(&mut t, &Wire::Update(bad));
        assert!(t.note().starts_with("The host sent a table that cannot be drawn: "), "{i}: {}", t.note());
        assert_eq!(t.state().turn, 4, "the last that could be drawn stays");
    }
    // Turned away.
    say(&mut t, &Wire::Rejected(Rejected { reason: "A duel is in play at this table.".into() }));
    assert_eq!((t.note().as_str(), t.duel().net.role, t.bottom()), ("A duel is in play at this table.", None, 0));
    let net = &t.duel().net;
    assert!(net.remote.is_none() && net.lines.is_empty() && net.status.is_none() && net.peer.is_none());
    assert!(t.window.says("No duel yet."), "{:?}", t.window.said());
}

/// A guest who goes leaves nothing of the far table on its own, whatever stood on it.
#[test]
fn a_guest_who_leaves_takes_nothing_with_it() {
    let (mut t, mut host) = sits();
    let uid = host.window.held(0, true, 0);
    host.acts(0, DuelAction::Move(Move { uid, to: zone(0, ZoneKind::Monster, 2), pos: None, how: None, over: false }));
    host.acts(0, DuelAction::Phase(action::Phase { phase: DuelPhase::Battle }));
    say(&mut t, &host.sends(0, Some(0)));
    let _ = said();
    t.duels(|d, _| d.attacking = Some(uid));
    t.duels(|d, _| d.leave_table());
    assert_eq!(words(), [Some(spelt(&Wire::Bye)), None]);
    let d = t.duel();
    assert!(d.attacking.is_none() && d.net.asked.is_none() && d.net.lines.is_empty() && d.shown().is_none());
    assert!(!t.window.has("duel:net:allow"));
    // The host's next table there says nothing to it.
    FAR.with_borrow_mut(|far| {
        let Wire::Update(update) = host.sends(0, None) else { panic!("a table") };
        far.hears.as_mut().expect("the old link")(Ok(duel_wire::encode(&Wire::Update(update)).expect("a message")));
    });
    heard(&mut t);
    assert!(t.duel().shown().is_none());
}

// ---- a window that passes by itself

/// The wake the page asks for, in milliseconds from now.
fn wakes_in(t: &Table) -> Option<i64> {
    let hands = &t.window.hands;
    hands.shell.wakes(&hands.app, hands.clock).map(|at| at - hands.clock)
}

#[test]
fn a_window_passes_to_the_moment_and_its_time_begins_with_it() {
    let (mut t, _) = seated(duel_wire::OFF);
    t.window.hands.app.update_settings(|s| {
        s.duel.windows = duel_wire::ALWAYS.into();
        s.duel.auto_pass = 5;
    });
    let _ = said();
    let draw = || intent(1, DuelAction::Draw(action::Draw { seat: 1, n: 1 }));
    say(&mut t, &draw());
    assert_eq!(waits(&t), Some(0));
    t.pass(50);
    let within = wakes_in(&t).expect("the window is to be woken for it");
    assert!((4_900..=5_000).contains(&within), "{within}");
    t.pass(4_800);
    assert_eq!(waits(&t), Some(0), "not before its time");
    t.pass(200);
    assert_eq!(waits(&t), None);
    let last = t.duel().game.as_ref().expect("a duel").entries.last().cloned().expect("a move");
    assert_eq!((last.action, last.seat), (DuelAction::Answer(action::Answer { seat: 0, respond: false }), Some(0)));
    assert_eq!(updates(&said()).len(), 2, "the draw and the pass");
    t.pass(100);
    assert_eq!(wakes_in(&t), None, "and nothing is waited for after it");
    // One answered by hand leaves none of its time to the next.
    say(&mut t, &draw());
    t.pass(4_000);
    t.click("duel:net:respond");
    let last = t.duel().game.as_ref().expect("a duel").entries.last().cloned().expect("a move");
    assert_eq!(last.action, DuelAction::Answer(action::Answer { seat: 0, respond: true }));
    t.pass(100);
    say(&mut t, &draw());
    t.pass(4_000);
    assert_eq!(waits(&t), Some(0));
    // Off the page it waits for the page, and from the beginning.
    t.window.go(PageId::Decks);
    t.pass(6_000);
    assert_eq!(waits(&t), Some(0));
    t.window.go(PageId::Duel);
    t.pass(4_000);
    assert_eq!(waits(&t), Some(0));
    t.pass(1_100);
    assert_eq!(waits(&t), None);
    // Not when nobody asked for it, nor for the other player's window.
    t.window.hands.app.update_settings(|s| s.duel.auto_pass = 0);
    say(&mut t, &draw());
    t.pass(8_000);
    assert_eq!((waits(&t), wakes_in(&t)), (Some(0), None));
}

#[test]
fn another_players_window_is_theirs_to_pass() {
    let (mut t, _) = seated(duel_wire::ALWAYS);
    t.window.hands.app.update_settings(|s| s.duel.auto_pass = 5);
    assert!(t.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat: 0, n: 1 })], Some(0))));
    t.pass(6_000);
    assert_eq!((waits(&t), wakes_in(&t)), (Some(1), None));
}

/// What the network tells wakes the window, and a table told of many things at once is drawn once for them.
#[test]
fn the_window_is_woken_for_what_is_told() {
    let (mut t, _) = seated(duel_wire::OFF);
    let woken = Arc::new(AtomicU64::new(0));
    let count = woken.clone();
    t.window.hands.app.waker.bind(move || {
        count.fetch_add(1, Ordering::Relaxed);
    });
    t.window.hands.app.waker.take();
    let was = t.entries();
    for k in 0..12 {
        let text = duel_wire::encode(&intent(k, lp(1, -1))).expect("a message");
        FAR.with_borrow_mut(|far| far.hears.as_mut().expect("a link")(Ok(text)));
    }
    assert!(woken.load(Ordering::Relaxed) > 0, "the window sleeps until it is told");
    t.window.hands.dispatch(Input::Tick);
    assert_eq!(t.entries(), was + 12);
}

/// A guest whose verbs act as the seat it sits at.
#[test]
fn a_guests_verbs_ask_for_its_own_seat() {
    let (mut t, _host) = sits();
    let _ = said();
    let mine = t.hand(1).into_iter().find(|u| t.is_monster(*u)).expect("a monster");
    let aim = Aim { zone: Some(Zone { seat: 1, kind: ZoneKind::Monster, index: 0 }), ..Aim::default() };
    t.duels(|d: &mut Duels, app| d.verb(app, mine, DuelVerb::Summon, aim));
    let all = said();
    let [Some(Wire::Intent(asked))] = &all[..] else { panic!("{all:?}") };
    let [DuelAction::Move(put)] = &asked.actions()[..] else { panic!("{asked:?}") };
    assert_eq!((put.uid, put.to), (mine, zone(1, ZoneKind::Monster, 0)));
}

/// What is told is drawn, and a tick with nothing new draws nothing.
#[test]
fn what_is_heard_is_drawn() {
    let (mut t, _) = seated(duel_wire::OFF);
    t.still();
    let tick = |t: &mut Table| t.window.hands.dispatch(Input::Tick).redraw;
    let _ = tick(&mut t);
    assert!(!tick(&mut t));
    let text = duel_wire::encode(&intent(1, lp(1, -100))).expect("a message");
    FAR.with_borrow_mut(|far| far.hears.as_mut().expect("a link")(Ok(text)));
    assert!(tick(&mut t));
}

/// The turn's tally beside a guest's log is of the table it was last sent.
#[test]
fn a_guests_tally_goes_with_the_table() {
    let (mut t, mut host) = sits();
    let tally = |t: &Table| t.duel().tally(&t.window.hands.app, Some(1)).map(|tally| format!("{tally:?}"));
    let was = tally(&t);
    let had = host.game.cursor;
    host.acts(0, DuelAction::EndTurn);
    say(&mut t, &host.sends(had, None));
    assert_ne!(tally(&t), was);
}

/// Respond and Pass are the guest's own seat's answers.
#[test]
fn a_guest_answers_for_its_own_seat() {
    let (mut t, mut host) = sits();
    let answer = |t: &mut Table, press: &str| {
        t.click(press);
        let all = said();
        let [Some(Wire::Intent(i))] = &all[..] else { panic!("{all:?}") };
        i.actions()
    };
    host.game.state = {
        let mut s = (*host.game.state).clone();
        s.window =
            Some(neue_core::duel::state::ResponseWindow { opener: 0, responder: 1, entry: 0, what: String::new() });
        s.into()
    };
    let _ = said();
    for (press, respond) in [("duel:net:respond", true), ("duel:net:pass", false)] {
        say(&mut t, &host.sends(0, None));
        assert_eq!(answer(&mut t, press), [DuelAction::Answer(action::Answer { seat: 1, respond })]);
    }
}

/// The table's row is there while something waits, and on a phone the code is in it until somebody sits down.
#[test]
fn the_row_says_what_there_is_to_say() {
    let (mut t, _) = seated(duel_wire::OFF);
    assert!(!t.window.says("Online"), "nothing waits");
    say(&mut t, &Wire::TakeBack(TakeBack::new(true, false)));
    assert!(t.window.says("Online"));
    let mut t = Table::phone();
    t.duels(|d, _| {
        d.net.role = Some(Role::Host);
        d.net.code = Some(code());
    });
    assert!(t.window.says(&code()), "{:?}", t.window.said());
    t.duels(|d, _| d.net.peer = Some("Sam".into()));
    assert!(!t.window.says(&code()));
    t.duels(|d, _| (d.net.role, d.net.peer) = (Some(Role::Guest), None));
    assert!(!t.window.says(&code()), "a code is the host's to show");
    // What is said of joining is not said of hosting.
    let mut t = app();
    joins(&mut t);
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:1");
    assert!(!t.window.says("Joining\u{2026}") && t.window.has("duel:setup:open"));
    t.click("duel:setup:who:3");
    t.click("duel:setup:where:2");
    assert!(t.window.says("Joining\u{2026}"));
}

/// Whatever number the other end tells of itself, the window goes on within a moment, holds no more than the message warrants,
/// and draws the next good table.
#[test]
fn a_number_told_at_the_other_end_is_not_believed() {
    let held = |t: &mut Table, text: String, kind: &str| {
        let ((), took, more) = hurt::weighed(|| {
            FAR.with_borrow_mut(|far| far.hears.as_mut().expect("a link")(Ok(text)));
            heard(t);
        });
        assert!(more < 512, "{kind}: {more} MB");
        took
    };
    let mut asked = 0;
    // The guest's window, by what a host sends.
    let (mut t, mut host) = sits();
    host.acts(0, DuelAction::Draw(action::Draw { seat: 0, n: 1 }));
    let live = duel_wire::encode(&host.sends(0, None)).expect("a message");
    let mut good: Vec<_> = hurt::documents("duel-wire").into_iter().chain([live]).collect();
    good.retain(|text| duel_wire::decode(text).is_some());
    let mut known = std::collections::BTreeSet::new();
    let told: Vec<_> =
        good.iter().flat_map(|text| hurt::told(text)).filter(|(kind, _)| known.insert(kind.clone())).collect();
    for (kind, text) in &told {
        if t.duel().net.role.is_none() {
            (t, host) = sits();
        }
        // What held the window is told again at another table, five times at most: a computer stands still now and then.
        let mut late = Vec::new();
        loop {
            let took = held(&mut t, text.clone(), kind);
            if took < Duration::from_secs(4) {
                break;
            }
            late.push(took);
            assert!(late.len() < 5, "{kind}: {late:?}");
            (t, host) = sits();
        }
        asked += 1;
    }
    if t.duel().net.role.is_none() {
        (t, host) = sits();
    }
    say(&mut t, &host.sends(0, None));
    assert_eq!(t.state().seats.len(), 2);
    assert!(asked > 300, "{asked}");
}

/// The host tells a guest what is in the guest's own Deck while that lies open there, and nothing before or after (B1095).
#[test]
fn a_guest_is_told_what_is_in_its_own_deck_while_it_lies_open() {
    let (mut t, _) = seated(duel_wire::OFF);
    t.duels(|d, _| {
        // The dice are thrown: before that nothing is told, since what is missing would be the hand.
        let mut g = d.game.clone().expect("a duel");
        let mut s = (*g.state).clone();
        s.opening = None;
        g.state = Rc::new(s);
        d.changed(g);
    });
    let _ = said();
    let look = |t: &mut Table, open: bool| {
        say(t, &Wire::Look(Look { open }));
        updates(&said()).pop().expect("an answer")
    };
    let told = look(&mut t, true).deck.expect("it is told");
    let held = |t: &Table| t.duel().game.as_ref().expect("a duel").state.seats[1].deck.len();
    assert_eq!(told.len(), held(&t));
    t.played("lp -100");
    assert_eq!(updates(&said()).pop().expect("a move").deck.as_ref(), Some(&told));
    // A card named out of it goes to the hand, and it is told without it.
    let named = |i: i32, deck: Option<Vec<i32>>| {
        let to = action::Place::pile(1, PileKind::Hand, None);
        let m = Move { uid: duel_mirror::name_ref(1, i), to, pos: None, how: None, over: false };
        let mut intent = Intent::new(i + 1, vec![DuelAction::Move(m)], true);
        intent.deck = deck;
        Wire::Intent(intent)
    };
    say(&mut t, &named(0, Some(told.clone())));
    assert_eq!(updates(&said()).pop().expect("made").deck.as_deref(), Some(&told[1..]));
    // Without what it was read by, the name is nobody's.
    let was = t.log();
    say(&mut t, &named(1, None));
    assert_eq!(t.log(), was);
    let _ = said();
    assert!(look(&mut t, false).deck.is_none());
    t.played("lp -100");
    assert!(updates(&said()).pop().expect("a move").deck.is_none());
}

/// This app at another's table: its Deck is asked for as it is opened. An older host never says that it tells, and is not asked:
/// the guest is told why its cards are backs.
#[test]
fn a_guest_asks_what_is_in_its_deck_of_a_host_that_tells() {
    let (mut t, host) = sits();
    let _ = said();
    let looks = |said: &[Option<Wire>]| -> Vec<bool> {
        said.iter().flatten().filter_map(|w| if let Wire::Look(l) = w { Some(l.open) } else { None }).collect()
    };
    let opens = |t: &mut Table| {
        t.duels(|d, _| d.open_pile(1, PileKind::Deck));
        t.window.hands.dispatch(Input::Tick);
    };
    opens(&mut t);
    assert_eq!(looks(&said()), [true]);
    let Wire::Update(sent) = host.sends(0, None) else { panic!("a table") };
    let pool = host.window.duel().pool(&host.window.window.hands.app);
    let told = duel_host::deck(&host.game.state, 1, &pool);
    say(&mut t, &Wire::Update(Update { deck: Some(told.clone()), ..sent.clone() }));
    let codes = |t: &Table| {
        let s = t.duel().state().expect("a table").clone();
        s.seats[1].deck.iter().map(|uid| s.cards.get(*uid).expect("a card").code).collect::<Vec<_>>()
    };
    assert!(!told.is_empty() && codes(&t) == told);
    opens(&mut t);
    assert_eq!(looks(&said()), [false]);
    assert!(codes(&t).iter().all(|code| *code == 0) && t.duel().problem.is_none());
    // The older host.
    ends(&mut t);
    t.duels(|d, _| d.leave_table());
    joins(&mut t);
    let _ = said();
    let old = r#"{"t":"welcome","seat":1,"token":"seat-one","hostName":"Robin"}"#;
    say(&mut t, &duel_wire::decode(old).expect("as 1.3.6 says it"));
    say(&mut t, &Wire::Update(sent));
    opens(&mut t);
    assert_eq!(looks(&said()), [] as [bool; 0]);
    let notes = t.window.hands.app.notes.said().map(|n| n.words().to_string());
    assert!(notes.as_deref().is_some_and(|n| n.contains("older")), "{notes:?}");
}

#[test]
fn a_test_hand_asked_for_on_the_builder_ends_nobody_s_duel() {
    let (mut t, _) = seated(duel_wire::OFF);
    let was = t.duel().game.as_ref().expect("a duel").header.id.clone();
    t.window.go(PageId::Builder);
    said();
    t.window.hands.app.go(PageId::Duel, Some("test".into()));
    heard(&mut t);
    assert_eq!(t.duel().game.as_ref().expect("it").header.id, was);
    assert!(t.note().starts_with("You are at a table with other people."), "{}", t.note());
    assert!(updates(&said()).is_empty(), "and the other device hears nothing of it");
}

/// The person's own best of three (B1708): a table opened for somebody else asks first, is the match's end only once they sit down, and one
/// that is joined lies over it.
#[test]
fn a_table_for_two_devices_asks_before_it_ends_a_match_of_one_s_own() {
    let stands = |t: &Table| t.window.mentions(", game 2 of 3");
    let led = || {
        let mut t = app();
        let header = common::table::header(&t.window);
        t.duels(|d, app| d.start(app, &header));
        t.duels(|d, app| assert!(d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1))));
        heard(&mut t);
        t.click("duel:match:next");
        heard(&mut t);
        assert!(stands(&t), "{:?}", t.window.said());
        t
    };
    let mut t = led();
    hosts(&mut t);
    assert!(t.window.says("End the match?") && !t.duel().networked());
    t.window.click("confirm:cancel");
    assert!(!t.duel().networked());
    t.window.key("escape");
    hosts(&mut t);
    t.window.click("confirm:do");
    assert!(t.duel().networked() && t.duel().net.code.is_some(), "{}", t.note());
    // Nobody came, for as long as it was waited.
    heard(&mut t);
    t.pass(60_000);
    t.duels(|d, _| d.leave_table());
    t.window.key("escape");
    heard(&mut t);
    assert!(stands(&t), "{:?}", t.window.said());
    hosts(&mut t);
    t.window.click("confirm:do");
    arrives(&mut t);
    let hello = hello(&t);
    say(&mut t, &Wire::Hello(hello));
    assert_eq!(t.duel().net.peer.as_deref(), Some("Sam"));
    t.duels(|d, _| d.leave_table());
    heard(&mut t);
    assert!(!stands(&t));
}
