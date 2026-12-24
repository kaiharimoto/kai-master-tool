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
