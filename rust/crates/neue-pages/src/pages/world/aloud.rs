//! The World to a screen reader: the window that comes to the front, by a key, a press or Ai's own hand, and what the Terminal
//! answers, which stands beside the line the keys are on.

use neue_core::world::desk::app_ref::{AppRef, BuiltInApp};

use crate::shell::App;
use crate::world::{LineKind, Worlds};

/// As much of what the Terminal prints as is said at once, in lines: a run may print thousands.
const MOST: usize = 12;

/// How far a listener has been told.
#[derive(Default, PartialEq)]
pub(super) struct Told {
    /// The world that is open, and the window in front.
    front: Option<(String, Option<String>)>,
    /// How many lines the Terminal has had.
    lines: usize,
}

/// What came since `told`, said to whoever listens.
pub(super) fn follow(app: &App, w: &Worlds, told: &mut Told) {
    if !app.listened {
        *told = Told::default();
        return;
    }
    let front = w.open.as_ref().map(|open| (open.id.clone(), w.desk.desk.front.clone()));
    // What a run prints is said once it is over.
    let lines = if w.running().is_some() { told.lines } else { w.printed() };
    let now = Told { front, lines };
    if now == *told {
        return;
    }
    let was = std::mem::replace(told, now);
    // The world opened, and not one of its windows brought to the front in it: as it stands it is no news.
    let same = |a: &Option<(String, _)>, b: &Option<(String, _)>| a.as_ref().map(|a| &a.0) == b.as_ref().map(|b| &b.0);
    if !same(&told.front, &was.front) {
        return;
    }
    let key = |front: &Option<(String, Option<String>)>| front.as_ref().and_then(|(_, key)| key.clone());
    let (on, before) = (key(&told.front), key(&was.front));
    if on != before {
        app.says(
            &on.as_ref().map_or_else(|| "The desktop.".to_string(), |key| format!("{} window.", w.desk.title(key))),
        );
    }
    if on.is_none_or(|key| key != AppRef::BuiltIn(BuiltInApp::Terminal).key()) {
        return;
    }
    let new = told.lines.saturating_sub(was.lines).min(w.terminal.len());
    let new = &w.terminal[w.terminal.len() - new..];
    let new: Vec<&str> =
        new.iter().filter(|line| line.kind != LineKind::Command).map(|line| line.text.as_str()).collect();
    app.says(&new[..new.len().min(MOST)].join("\n"));
    if new.len() > MOST {
        app.says(&format!("And {} lines more.", new.len() - MOST));
    }
}
