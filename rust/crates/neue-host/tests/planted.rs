//! The log, the crash journal and the file a person sends hold none of the person's words. Each kind there is, a deck's name,
//! what is typed, a conversation, a guide, a key and a folder, is planted; the app is used with them, fails with them and dies
//! with them; and everything that would be sent is looked through.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use neue_host::crash::{self, Caught, CrashScene, Here};
use neue_host::guard::Guard;
use neue_host::health::{Health, Memory};
use neue_host::log::Log;
use neue_host::{Host, builder, panics, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::Input;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;

/// What nothing sent may hold: a word for each place it could come from.
const DECK: &str = "Quillfeather";
const TYPED: &str = "marrowgate";
const SAID: &str = "thistlewick";
const KEY: &str = "zk-0123456789-planted";
const FOLDER: &str = "Ottoline";

fn memory() -> Memory {
    // Past the ceiling of a computer of 16 GB: the guard starts the app again whatever is going on.
    Memory { own: Some(25_600), resident: Some(1), free: Some(8_000), total: Some(16_384), commit: None }
}

#[test]
fn nothing_sent_holds_a_word_of_the_persons() {
    let dir = tempfile::tempdir().expect("a folder");
    let home = dir.path().join(FOLDER);
    let root = Arc::new(DataRoot::open_at(&home.join("data")).expect("a data folder"));
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    for (folder, file, words) in [
        ("ai/sessions", "one.json", SAID),
        ("ai/guides", "one.md", SAID),
        ("ai", "MEMORY.md", SAID),
        ("secrets", "keys.json", KEY),
        ("duel", "lines.txt", TYPED),
    ] {
        root.create_dir(folder).expect("a folder");
        root.write(&format!("{folder}/{file}"), format!("{{\"text\":\"{words}\"}}").as_bytes()).expect("planted");
    }
    let log = Log::started(root.clone(), "Neue (Rust preview) 1.2.3 \u{b7} here", |_| 0);
    let health = Health::new(log.clone(), "1.2.3", memory);
    let says = log.clone();
    let mut host = Host::new(
        Fonts::new().expect("the fonts"),
        builder::own(Ok(&root)),
        None,
        Box::new(move |words| says.event(words)),
    );
    host.set_window(1600, 900, 1.0);
    for page in PageId::ALL {
        host.app.go(page, None);
        host.dispatch(Input::Tick);
        host.take_redraw();
        host.lay_out().expect("a page");
        host.dispatch(Input::Key("k", true, false, false));
        host.dispatch(Input::Typed(TYPED));
        host.dispatch(Input::Key("escape", false, false, false));
        health.drew("software");
        health.note("page", Some(page.title()));
        health.minute();
    }

    // The deck cannot be saved, nor the settings: the table they go in is gone.
    host.app.builder.name = format!("{DECK} Parade");
    host.app.builder.dirty = true;
    let library = host.app.library.as_deref().expect("the library");
    library.execute_batch("DROP TABLE deckEntity; DROP TABLE preferenceEntity").expect("dropped");
    host.save();
    host.app.update_settings(|s| s.auto_save_on = !s.auto_save_on);
    host.dispatch(Input::Moved(1.0, 1.0));
    host.keep_settings();
    // The deck goes in the recovered folder under its name, and only the note to the person says so.
    let mut guard = Guard::new(log.clone(), "1.2.3", "here");
    assert!(host.guard(&mut guard, &memory()), "it starts again");

    // And it dies with the deck's name, the key and the folder in its last words.
    let died = Arc::new(Mutex::new(String::new()));
    let hears = Arc::clone(&died);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Ok(mut died) = hears.lock() {
            *died = panics::said(info);
        }
    }));
    let _ = std::panic::catch_unwind(|| {
        let said = format!("{DECK} {TYPED} {KEY} in {}", home.display());
        said.parse::<i32>().map_err(|_| said).expect("the deck");
    });
    std::panic::set_hook(before);
    let message = died.lock().expect("one thread").clone();
    assert_eq!(message, "the deck: \"\u{2026}\"");
    log.event(&format!("crashed, crash.txt written: panic: {message}"));
    let trace = panics::trace(&message, Some(("crates/neue-host/src/lib.rs", 1)));
    crash::leave(&root, "here", &trace);
    let caught = Caught { trace, headline: format!("panic: {message}"), thread: "main".into() };
    crash::caught(
        &root,
        &caught,
        Here { version: "1.2.3", system: "here", zone: |_| 0 },
        &log.session,
        &log.last_lines(),
        &CrashScene::default(),
    );
    health.closed(" \u{b7} not kept: the deck");

    let sent = neue_store::diagnostics::files(&root);
    let kinds: Vec<&str> = sent.iter().map(|(name, _)| name.split('/').next().unwrap_or_default()).collect();
    assert!(kinds.contains(&"logs") && kinds.contains(&"crash.txt") && kinds.contains(&"crashes"), "{sent:?}");
    let mut looked = String::new();
    for (name, place) in &sent {
        let text = String::from_utf8(root.read(place).expect("a file")).expect("words");
        for word in [DECK, TYPED, SAID, KEY, FOLDER] {
            assert!(!text.contains(word), "{name} holds {word}:\n{text}");
        }
        looked.push_str(&text);
    }
    // They were written, and are no emptier than they should be.
    for word in
        ["the deck was not saved", "the settings were not kept", "Restarted at 25.0 GB", "page: Mapper", "closed"]
    {
        assert!(looked.contains(word), "nothing says {word}:\n{looked}");
    }
}
