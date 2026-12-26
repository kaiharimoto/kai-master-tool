//! Every key of the desk is answered by the window or by one of its pages, but for a page's own away from it, which do nothing as
//! in Kotlin: those are the list below, so that one nobody joined is told from them. Asked from the builder, which holds no other
//! page's keys, and from the two pages that hold most.

use neue_pages_common as common;

use common::takes::table;
use common::window::Window;
use neue_core::input::desk_shortcuts::{ALL, DeskAction, DeskScope};
use neue_pages::desk::Input;
use neue_pages::shell::PageId;

/// The actions of `asked` that nobody takes from the window `makes`.
fn passed(asked: &[DeskAction], makes: impl Fn() -> Window) -> Vec<DeskAction> {
    let by = asked.iter().copied().filter(|action| {
        let mut w = makes();
        w.hands.app.run(*action);
        w.hands.dispatch(Input::Tick);
        let said = w.hands.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
        assert!(!said.contains("not in this version"), "{}: {said}", action.name());
        w.hands.shell.passed_by.is_some()
    });
    by.collect()
}

#[test]
fn every_key_of_the_desk_is_answered() {
    // Away from its own page a key does nothing only where every row it has is that page's.
    let theirs =
        [DeskScope::Duel, DeskScope::ShortcutWindow, DeskScope::Replay, DeskScope::PresentEdit, DeskScope::Presenting];
    let left = passed(DeskAction::ENTRIES, || Window::desk(PageId::Builder));
    for action in &left {
        let elsewhere = ALL.iter().find(|row| row.action == *action && !theirs.contains(&row.scope));
        assert!(elsewhere.is_none(), "{} is nobody's", action.name());
    }
    // And on its own page it is that page's: Present's with slides to make, and then to show.
    let left = passed(&left, || Window::desk(PageId::Duel));
    let left = passed(&left, || table(false).window);
    let shown = || {
        let mut t = table(false);
        t.window.hands.app.run(DeskAction::PresentStart);
        t.window.hands.dispatch(Input::Tick);
        t.window
    };
    let left = passed(&left, shown);
    assert_eq!(left.iter().map(|a| a.name()).collect::<Vec<_>>(), Vec::<&str>::new());
}
