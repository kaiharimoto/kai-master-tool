//! This computer kept awake while a swarm works, where the person chose so on it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_profile::DataRoot;

use super::*;

/// What was asked of a computer: how often it was held, and whether it is.
#[derive(Clone, Default)]
struct Asked {
    held: Arc<AtomicUsize>,
    now: Arc<AtomicBool>,
    refuses: bool,
}

impl Holds for Asked {
    fn hold(&mut self) -> Result<(), String> {
        self.held.fetch_add(1, Ordering::SeqCst);
        if self.refuses {
            return Err("It may sleep meanwhile.".into());
        }
        self.now.store(true, Ordering::SeqCst);
        Ok(())
    }

    fn release(&mut self) {
        self.now.store(false, Ordering::SeqCst);
    }
}

fn until(what: &str, is: impl Fn() -> bool) {
    let over = Instant::now() + Duration::from_secs(20);
    while !is() {
        assert!(Instant::now() < over, "never: {what}");
        thread::sleep(Duration::from_millis(2));
    }
}

fn awake(root: &DataRoot, on: &Asked) -> Arc<Awake> {
    Arc::new(Awake::with(root.clone(), Box::new(on.clone()), Duration::from_millis(5)))
}

#[test]
fn it_is_held_while_a_swarm_works_and_let_go_of_after() {
    let folder = DataRoot::scratch().expect("a folder");
    let (asked, works) = (Asked::default(), Arc::new(AtomicBool::new(true)));
    let awake = awake(folder.root(), &asked);
    let watches = || {
        let works = works.clone();
        awake.watches(move || works.load(Ordering::SeqCst), |why| panic!("{why}"));
    };
    watches();
    until("nobody watches", || !awake.watched.load(Ordering::SeqCst));
    assert_eq!(asked.held.load(Ordering::SeqCst), 0, "it was not chosen");
    awake.choose(true).expect("kept");
    // However often it is asked, one watches.
    (0..50).for_each(|_| watches());
    until("held", || asked.now.load(Ordering::SeqCst));
    thread::sleep(Duration::from_millis(60));
    assert!(asked.now.load(Ordering::SeqCst) && asked.held.load(Ordering::SeqCst) == 1);
    works.store(false, Ordering::SeqCst);
    until("let go of", || !asked.now.load(Ordering::SeqCst));
    // The next swarm has it held again, and the switch turned off lets go though one works.
    until("nobody watches", || !awake.watched.load(Ordering::SeqCst));
    works.store(true, Ordering::SeqCst);
    watches();
    until("held again", || asked.now.load(Ordering::SeqCst));
    awake.choose(false).expect("kept");
    until("let go of again", || !asked.now.load(Ordering::SeqCst));
    // Nobody at work: nothing is asked of the computer at all.
    until("nobody watches", || !awake.watched.load(Ordering::SeqCst));
    awake.choose(true).expect("kept");
    works.store(false, Ordering::SeqCst);
    watches();
    until("looked at", || !awake.watched.load(Ordering::SeqCst));
    assert_eq!(asked.held.load(Ordering::SeqCst), 2);
}

#[test]
fn it_is_this_computers_own_choice_and_why_it_cannot_be_is_said() {
    let folder = DataRoot::scratch().expect("a folder");
    let asked = Asked { refuses: true, ..Asked::default() };
    awake(folder.root(), &asked).choose(true).expect("kept");
    assert_eq!(folder.root().read("ai/run/awake.json").expect("a file"), br#"{"swarms":true}"#);
    let again = awake(folder.root(), &asked);
    assert!(again.is_on(), "after a restart too");
    let (said, on) = (Arc::new(Mutex::new(String::new())), Arc::new(AtomicBool::new(true)));
    let (hears, works) = (said.clone(), on.clone());
    again.watches(move || works.load(Ordering::SeqCst), move |why| *hears.lock().expect("held") = why.to_string());
    until("said", || *said.lock().expect("held") == "It may sleep meanwhile.");
    on.store(false, Ordering::SeqCst);
    until("nobody watches", || !again.watched.load(Ordering::SeqCst));
    // Another build's file, or a damaged one, is off.
    folder.root().write("ai/run/awake.json", b"{\"swarms\":").expect("written");
    assert!(!awake(folder.root(), &asked).is_on());
}
