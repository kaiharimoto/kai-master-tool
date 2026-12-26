//! The library's own thread ([`shelf`]): what is asked is done in order and told, and whoever reads finds it (B1189).

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

use neue_store::Database;
use neue_store::shelf::{self, Answer, Asked, Shelf};

fn shelf() -> (Shelf, Arc<AtomicUsize>) {
    let library = Database::open_in_memory().expect("one");
    library.execute_batch("CREATE TABLE said (word TEXT)").expect("made");
    let (woken, wakes) = (Arc::new(AtomicUsize::new(0)), Shelf::new(library));
    let (mut shelf, count) = (wakes, Arc::clone(&woken));
    shelf.goes_away(move || {
        count.fetch_add(1, Ordering::SeqCst);
    });
    (shelf, woken)
}

fn says(shelf: &mut Shelf, what: &'static str, word: &'static str) -> Asked<usize> {
    shelf.ask(what, move |library| library.execute("INSERT INTO said VALUES (?1)", [word]).expect("written"))
}

/// The thread kept at something until it is let go: a disk that waits.
fn asleep(shelf: &mut Shelf) -> Sender<()> {
    let (wake, sleeps) = channel::<()>();
    let (tell, began) = channel();
    shelf.ask("asleep", move |_| {
        let _ = tell.send(());
        let _ = sleeps.recv();
    });
    began.recv_timeout(Duration::from_secs(20)).expect("it sleeps");
    wake
}

fn said(shelf: &Shelf) -> Vec<String> {
    let mut all = shelf.prepare("SELECT word FROM said ORDER BY rowid").expect("asked");
    let rows = all.query_map([], |row| row.get(0)).expect("read");
    rows.collect::<Result<_, _>>().expect("words")
}

#[test]
fn whoever_reads_it_finds_all_that_was_asked_before_in_order() {
    let (mut shelf, woken) = shelf();
    let wake = asleep(&mut shelf);
    let one = says(&mut shelf, "one", "one");
    says(&mut shelf, "two", "two");
    assert!(!shelf.idle() && !shelf.settled_within(Duration::from_millis(20)));
    assert_eq!(
        (one.now(), woken.load(Ordering::SeqCst)),
        (Answer::Waits, 0),
        "nothing is said to be done before it is"
    );
    wake.send(()).expect("it wakes");
    assert_eq!(said(&shelf), ["one", "two"]);
    assert_eq!(one.now(), Answer::Came(1));
    assert!(shelf.idle());
    // And again: the connection went and came back.
    says(&mut shelf, "three", "three");
    assert_eq!(said(&shelf), ["one", "two", "three"]);
    assert!(woken.load(Ordering::SeqCst) >= 4, "told of each");
}

#[test]
fn the_same_asked_twice_is_done_once_and_the_last() {
    let (mut shelf, _) = shelf();
    let wake = asleep(&mut shelf);
    let first = says(&mut shelf, "deck", "first");
    says(&mut shelf, "settings", "settings");
    let last = says(&mut shelf, "deck", "last");
    assert_eq!(first.now(), Answer::Never);
    wake.send(()).expect("it wakes");
    assert_eq!(last.within(Duration::from_secs(20)), Answer::Came(1));
    assert_eq!(said(&shelf), ["settings", "last"]);
}

#[test]
fn what_is_asked_each_time_anew_is_done_each_time() {
    let (mut shelf, _) = shelf();
    let wake = asleep(&mut shelf);
    for word in ["one", "two"] {
        shelf.ask_each(move |library| library.execute("INSERT INTO said VALUES (?1)", [word]).expect("written"));
    }
    wake.send(()).expect("it wakes");
    assert_eq!(said(&shelf), ["one", "two"]);
}

/// It is said by its silence, its transaction is taken back, and what waits behind it is done.
#[test]
fn one_that_breaks_down_takes_nothing_with_it() {
    let (mut shelf, _) = shelf();
    let broke: Asked<()> = shelf.ask("breaks", |library| {
        library.execute_batch("BEGIN IMMEDIATE; INSERT INTO said VALUES ('half')").expect("begun");
        panic!("made up");
    });
    says(&mut shelf, "after", "after");
    assert_eq!(said(&shelf), ["after"]);
    assert_eq!(broke.now(), Answer::Never);
}

#[test]
fn until_it_is_told_to_go_away_all_is_done_at_once() {
    let library = Database::open_in_memory().expect("one");
    library.execute_batch("CREATE TABLE said (word TEXT)").expect("made");
    let mut shelf = Shelf::new(library);
    assert!(!shelf.waits_for_nobody());
    assert_eq!(says(&mut shelf, "one", "one").now(), Answer::Came(1));
    assert!(shelf.idle());
}

/// Asked over and over, as its thread takes its leave: none is lost between.
#[test]
fn none_is_lost_as_the_thread_takes_its_leave() {
    let (mut shelf, _) = shelf();
    let names: [&'static str; 4] = ["a", "b", "c", "d"];
    for turn in 0..2_000 {
        says(&mut shelf, names[turn % 4], "x");
        if turn % 7 == 0 {
            shelf.settle();
        }
        // Each is waited for before it is asked again, so none takes another's place.
        if turn % 4 == 3 {
            shelf.settle();
        }
    }
    assert_eq!(said(&shelf).len(), 2_000);
}

/// The connection in the place of one that went with its drive has what is asked after it.
#[test]
fn another_takes_the_place_of_one_that_went() {
    let (mut shelf, _) = shelf();
    assert!(shelf.waits_for_nobody());
    says(&mut shelf, "one", "one");
    let other = Database::open_in_memory().expect("one");
    other.execute_batch("CREATE TABLE said (word TEXT)").expect("made");
    shelf.replace(other);
    says(&mut shelf, "two", "two");
    assert_eq!(said(&shelf), ["two"]);
}

#[test]
fn what_is_asked_is_done_by_a_thread_of_that_name() {
    let (mut shelf, _) = shelf();
    let who = shelf.ask("who", |_| std::thread::current().name().map(str::to_string));
    assert_eq!(who.within(Duration::from_secs(20)), Answer::Came(Some(shelf::THREAD.to_string())));
}

/// Another program that holds the file is waited for once, and not by each write; and as ever where it lets go.
#[test]
fn who_holds_the_file_is_waited_for_once_as_the_app_closes() {
    let dir = tempfile::tempdir().expect("a folder");
    let path = dir.path().join("library.db");
    let other = Database::open(&path).expect("one");
    let library = Database::open(&path).expect("one");
    library.busy_timeout(Duration::from_millis(400)).expect("set");
    let mut shelf = Shelf::new(library);
    shelf.waits_once();
    assert_eq!(shelf::waited(&shelf), Duration::from_millis(400), "nobody holds it");
    other.execute_batch("BEGIN EXCLUSIVE").expect("held");
    shelf.waits_once();
    assert!(shelf::waited(&shelf) < Duration::from_millis(400));
    other.execute_batch("ROLLBACK").expect("let go of");
    shelf.waits_once();
    assert!(shelf::waited(&shelf) >= Duration::from_secs(5), "as ever");
}

/// What waits already is spared as well.
#[test]
fn it_is_asked_before_all_that_waits() {
    let (mut shelf, _) = shelf();
    shelf.busy_timeout(Duration::from_millis(20)).expect("set");
    let wake = asleep(&mut shelf);
    let waits = shelf.ask("a write", shelf::waited);
    shelf.waits_once();
    wake.send(()).expect("it wakes");
    assert_eq!(waits.within(Duration::from_secs(20)), Answer::Came(Duration::from_secs(5)), "nobody holds it: as ever");
}

/// What can wait is done after what is asked later, and whoever waits for the rest does not wait for it.
#[test]
fn what_can_wait_is_done_last() {
    let (mut shelf, _) = shelf();
    let wake = asleep(&mut shelf);
    let (goes, held) = channel::<()>();
    shelf.ask_last(move |library| {
        let _ = held.recv();
        library.execute("INSERT INTO said VALUES ('last')", []).expect("written");
    });
    says(&mut shelf, "deck", "deck");
    // Only once it is waited for: what is under way is waited for by everybody.
    let wakes = std::thread::Builder::new().spawn(move || {
        std::thread::sleep(Duration::from_millis(200));
        wake.send(()).expect("it wakes");
    });
    shelf.settle_first();
    wakes.expect("begun").join().expect("over");
    assert!(!shelf.idle(), "it is still at the last");
    goes.send(()).expect("it goes on");
    assert_eq!(said(&shelf), ["deck", "last"]);
}
