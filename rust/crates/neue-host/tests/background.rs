//! Work in the background that breaks down, as Kotlin's `Background` has it: the log has it, a quiet note says it, and the app
//! carries on (B41).

#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)] // A test says what is missing by failing.

use std::sync::{Arc, Mutex};
use std::thread;

use neue_host::background::HERE;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_pages::shell::Note;
use neue_pages::tools::held;
use neue_profile::DataRoot;

/// `does` run on a thread called `name`, which breaks down.
fn broken(name: Option<&str>, does: fn()) {
    let thread = name.map_or_else(thread::Builder::new, |name| thread::Builder::new().name(name.to_string()));
    let _ = thread.spawn(does).expect("a thread").join();
}

#[test]
fn a_thread_that_breaks_down_is_said_in_a_note_and_the_app_carries_on() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let writes = Arc::clone(&log);
    std::panic::set_hook(Box::new(move |info| writes.lock().unwrap().push(HERE.failed(info))));
    let (woke, woken) = std::sync::mpsc::channel();
    let dir = tempfile::tempdir().expect("a folder");
    let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    host.app.waker.bind(move || _ = woke.send(()));
    HERE.wakes(host.app.waker.clone());
    host.tick();
    while woken.try_recv().is_ok() {}

    broken(Some("the pool's update"), || panic!("no room for \"a name\""));
    woken.try_recv().expect("the window is woken to say it");
    host.tick();
    let said = host.app.notes.said().map(Note::words);
    assert_eq!(
        said,
        Some(
            "Something in the pool's update failed: no room for \"a name\". The app carries on, and it is written in the log."
        )
    );
    assert!(!HERE.follow(&mut host.app), "once");
    let line = log.lock().unwrap().pop().expect("a line");
    // The log is sent, and quotes nothing.
    assert!(
        line.starts_with(
            "failed in the background \u{b7} the pool's update \u{b7} no room for \"\u{2026}\" \u{b7} at "
        ),
        "{line}"
    );

    // What its own page says, and what somebody waits for, is in the log alone.
    broken(Some("a tool"), || drop(held::held(|| panic!("the tool fell in"))));
    broken(None, || panic!("a part of the work fell in"));
    assert!(!HERE.follow(&mut host.app));
    assert_eq!(log.lock().unwrap().len(), 2);
    let _ = std::panic::take_hook();
}

/// What another thread has to say before there is a window waits for the first, and joins the note of the last crash, whose press stays.
#[test]
fn a_word_of_another_thread_waits_for_the_window_and_stands_beside_the_crash() {
    let own = neue_host::background::Background::new();
    own.says("It has closed 3 times.".to_string());
    let (woke, woken) = std::sync::mpsc::channel();
    let waker = neue_pages::shell::Waker::default();
    waker.bind(move || _ = woke.send(()));
    own.wakes(waker);
    assert!(woken.try_recv().is_ok());
    let dir = tempfile::tempdir().expect("a folder");
    let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    host.app.notes.say(neue_host::crash::note("Neue\n\nboom"));
    assert!(own.follow(&mut host.app) && !own.follow(&mut host.app));
    let note = host.app.notes.said().expect("a note");
    assert!(
        note.words().contains("boom") && note.words().ends_with("It has closed 3 times.") && note.acts(),
        "{}",
        note.words()
    );
}
