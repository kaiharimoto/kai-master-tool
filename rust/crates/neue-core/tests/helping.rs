//! The end of a helper's work ([`Ending`]): told once to each who asked, and at once to one who asks when it is over.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use neue_core::ai::helping::Ending;

#[test]
fn an_end_is_told_once_to_each_and_at_once_when_it_was_already() {
    let (ending, told) = (Ending::default(), Arc::new(AtomicUsize::new(0)));
    let tells = || {
        let told = Arc::clone(&told);
        Box::new(move || {
            told.fetch_add(1, Ordering::SeqCst);
        })
    };
    ending.also(tells());
    ending.also(tells());
    assert!(!ending.over() && told.load(Ordering::SeqCst) == 0);
    // Any that was made of it is the same end, from any thread.
    let other = ending.clone();
    std::thread::spawn(move || other.end()).join().expect("ended");
    assert!(ending.over() && told.load(Ordering::SeqCst) == 2);
    ending.end();
    assert_eq!(told.load(Ordering::SeqCst), 2, "each is told once");
    ending.also(tells());
    assert_eq!(told.load(Ordering::SeqCst), 3);
}

/// One told of the end may ask whether it is over: nothing is held while they are told.
#[test]
fn whoever_is_told_may_ask_it() {
    let (ending, seen) = (Ending::default(), Arc::new(AtomicUsize::new(0)));
    let (asked, saw) = (ending.clone(), Arc::clone(&seen));
    ending.also(Box::new(move || saw.store(1 + usize::from(asked.over()), Ordering::SeqCst)));
    ending.end();
    assert_eq!(seen.load(Ordering::SeqCst), 2);
}
