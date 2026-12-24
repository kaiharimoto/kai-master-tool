//! What the activity's shell hands the host, held by its lines: it is built for Android alone, and what each does is tested
//! where it runs everywhere (`neue-host/tests/window.rs`).

/// The shell with each run of white space made one space, so that its layout is no part of what is held.
fn shell() -> String {
    include_str!("../src/shell.rs").split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Holding a key to speak ends as the key comes up, and as the screen goes to something else with it still down.
#[test]
fn a_key_that_comes_up_and_a_screen_that_loses_the_keys_are_heard() {
    let shell = shell();
    for line in [
        "MainEvent::LostFocus => { self.host.set_focused(false);",
        "MainEvent::GainedFocus => { self.host.set_focused(true);",
        "if key.action() == KeyAction::Up { let outcome = self.host.dispatch(Input::LetGo(Some(name)));",
    ] {
        assert_eq!(shell.matches(line).count(), 1, "{line}");
    }
    // Before anything that may turn the key away: a key is not down for ever because the page has no size.
    let key = shell.split("fn key(&mut self, key: &KeyEvent<'_>) -> InputStatus {").nth(1).expect("it hears keys");
    let (up, measured) = (key.find("Input::LetGo").expect("up"), key.find("self.measure()").expect("measured"));
    assert!(up < measured);
}

/// What Rust asks of the activity has one number on both sides.
#[test]
fn an_ask_has_the_number_java_knows_it_by() {
    let java = include_str!("../apk/src/main/java/rs/neue/preview/NeueActivity.java");
    let asks = include_str!("../src/asks.rs");
    let what = asks.split("pub mod outcome").next().expect("the asks come first");
    let mut held = 0;
    for line in what.lines().filter_map(|line| neue_core::kotlin::trim(line).strip_prefix("pub const ")) {
        let (name, number) = line.trim_end_matches(';').split_once(": i32 = ").expect("a number");
        assert!(java.contains(&format!("static final int {name} = {number};")), "{name} is {number}");
        held += 1;
    }
    assert!(held > 25, "{held}");
}

/// An installer is one of the preview's own releases, fetched and held to GitHub's own sum of it, and only then handed on.
#[test]
fn a_newer_version_is_fetched_by_the_one_way_that_checks_it() {
    let shell = shell();
    for line in [
        "updates::fetched_by(&mut host.app, Arc::new(|| neue_net::releases::newest()",
        "updates::installers_by( &mut host.app, Arc::new(|url, from, on_piece| { neue_net::releases::installer(url, from, on_piece)",
    ] {
        assert_eq!(shell.matches(line).count(), 1, "{line}");
    }
    // Its folder, and no other of the preview's, is what Android's installer may be lent a file of.
    let lent = include_str!("../apk/src/main/res/xml/file_paths.xml");
    assert_eq!(lent.matches("<files-path").count(), 1);
    assert!(lent.contains("path=\"neue-rs-preview/updates/\""));
    assert_eq!(neue_pages::installers::FOLDER, "updates");
}
