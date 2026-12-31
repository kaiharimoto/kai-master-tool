//! The passing notes at the window's bottom right (`NeueState.note`, `Toasts`): what was done, or why something was not,
//! with one action beside it at most. Two may stand at once: the window's own, and the builder's
//! ([`crate::builder::BuilderState::toast`]).

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};

use super::app::App;
use super::menu::Deed;
use crate::builder::Toast;
use neue_kit::press::Press;

/// How long a note of the window's own stands (`Note.lastsMs`), and the builder's, in milliseconds.
pub const LASTS_MS: i64 = 6_000;
const TOAST_MS: i64 = 4_000;

/// The note's action pressed, and the builder's.
pub(super) const NOTE: &str = "shell:note";
/// The note put away.
pub(super) const AWAY: &str = "shell:note-away";
/// The toast's Undo.
pub(super) const UNDO: &str = "shell:toast";

/// A passing note (`Note`, drawn by `OwnNote`).
#[derive(Clone)]
pub struct Note {
    words: String,
    action: Option<(String, Deed)>,
    dismiss: Option<Deed>,
    lasts: i64,
    stays: bool,
}

impl Note {
    /// A note that says `words` for six seconds.
    pub fn new(words: impl Into<String>) -> Self {
        Note { words: words.into(), action: None, dismiss: None, lasts: LASTS_MS, stays: false }
    }

    /// With an action beside it, which does `does` and puts the note away.
    #[must_use]
    pub fn with(mut self, action: &str, does: impl Fn(&mut App) + 'static) -> Self {
        self.action = Some((action.to_string(), std::rc::Rc::new(does)));
        self
    }

    /// With *Dismiss* before its action, which puts the note away and does `does` (`onDismiss`).
    #[must_use]
    pub fn dismissed(mut self, does: impl Fn(&mut App) + 'static) -> Self {
        self.dismiss = Some(std::rc::Rc::new(does));
        self
    }

    /// Standing for `milliseconds`.
    #[must_use]
    pub fn lasting(mut self, milliseconds: i64) -> Self {
        self.lasts = milliseconds;
        self
    }

    /// Not to be put away by one that is only [`Notes::beside`] it.
    #[must_use]
    pub fn staying(mut self) -> Self {
        self.stays = true;
        self
    }

    /// Its words.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// How long it stands, in milliseconds.
    pub fn lasts(&self) -> i64 {
        self.lasts
    }

    /// Whether it has an action beside it.
    pub fn acts(&self) -> bool {
        self.action.is_some()
    }
}

/// The notes standing, and when each goes, on the window's clock.
#[derive(Default)]
pub struct Notes {
    own: Option<Note>,
    own_until: Option<i64>,
    toast_until: Option<(Toast, i64)>,
    /// The app is out of sight on a phone: what is said now is given its time once somebody can read it.
    unseen: bool,
}

impl Notes {
    /// Whether the app is `in_sight`. Kotlin's note begins its time as it is first composed, which a stopped activity does not do; one
    /// that stood already goes on counting, there as here.
    pub fn seen(&mut self, in_sight: bool) {
        self.unseen = !in_sight;
    }

    /// Says `note` in place of the window's own last one.
    pub fn say(&mut self, note: Note) {
        self.own = Some(note);
        self.own_until = None;
    }

    /// Says `note`, and with it one that is to stay ([`Note::staying`]): the words of both, and the press of the one that
    /// stays, or of `note` where that has none.
    pub fn beside(&mut self, note: Note) {
        match self.own.take().filter(|own| own.stays) {
            Some(own) => {
                let (words, lasts) = (format!("{} {}", own.words, note.words), own.lasts.max(note.lasts));
                let (action, dismiss) = if own.acts() || own.dismiss.is_some() {
                    (own.action, own.dismiss)
                } else {
                    (note.action, note.dismiss)
                };
                self.say(Note { words, action, dismiss, lasts, stays: true });
            }
            None => self.say(note),
        }
    }

    /// The window's own note, while it stands.
    pub fn said(&self) -> Option<&Note> {
        self.own.as_ref()
    }

    /// Takes the window's own note away where it says `words`: what it said is so no more.
    pub fn over(&mut self, words: &str) {
        if self.own.take_if(|own| own.words == words).is_some() {
            self.own_until = None;
        }
    }

    /// Takes the window's own note away, handing back what its action does.
    pub(super) fn answer(&mut self) -> Option<Deed> {
        self.own_until = None;
        self.own.take()?.action.map(|(_, does)| does)
    }

    /// Takes the window's own note away for the person, handing back what is to be done then.
    pub(super) fn dismiss(&mut self) -> Option<Deed> {
        self.own_until = None;
        self.own.take()?.dismiss
    }

    /// Whether a note stands.
    fn standing(&self, toast: Option<&Toast>) -> bool {
        self.own.is_some() || toast.is_some()
    }

    /// When the next one goes, `toast` the builder's; at once for one just said, which is not given its time yet, and never for one
    /// said where nobody sees it.
    pub(super) fn next(&self, toast: Option<&Toast>) -> Option<i64> {
        let now = (!self.unseen).then_some(i64::MIN);
        let own = self.own.as_ref().and_then(|_| self.own_until.or(now));
        let toast = toast.and_then(|said| match &self.toast_until {
            Some((toast, until)) if toast == said => Some(*until),
            _ => now,
        });
        own.into_iter().chain(toast).min()
    }
}

/// Time passed: a note whose time is up goes, and one just said is given its time where it can be seen. Whether one went.
pub(super) fn tick(app: &mut App, time: i64) -> bool {
    let mut went = false;
    let unseen = app.notes.unseen;
    if let Some(note) = &app.notes.own {
        let given = (!unseen).then_some(time + note.lasts);
        app.notes.own_until = app.notes.own_until.or(given);
        if app.notes.own_until.is_some_and(|until| time >= until) {
            app.notes.own = None;
            app.notes.own_until = None;
            went = true;
        }
    }
    match (&app.builder.toast, &app.notes.toast_until) {
        (None, _) => app.notes.toast_until = None,
        (Some(said), Some((toast, until))) if said == toast => {
            if time >= *until {
                app.builder.toast = None;
                app.notes.toast_until = None;
                went = true;
            }
        }
        (Some(_), _) if unseen => app.notes.toast_until = None,
        (Some(said), _) => app.notes.toast_until = Some((said.clone(), time + TOAST_MS)),
    }
    went
}

/// The notes over a window whose bottom `under` dp are the tabs' (`Toasts`).
pub(super) fn draw(kit: &Kit, app: &App, under: f32) -> Option<Node> {
    if !app.notes.standing(app.builder.toast.as_ref()) {
        return None;
    }
    let mut column = Vec::new();
    if let Some(toast) = &app.builder.toast {
        let undo = toast.undo().then(|| ("Undo", Press::new(UNDO)));
        let said = kit.notice_pressed("shell:the-builders", &toast.words, undo, None);
        // The one with an action has its room first, and this what it leaves: letters may be large, and the window low.
        let gives_way = app.notes.own.as_ref().is_some_and(Note::acts);
        column.push(if gives_way { said.weighted(1.0, false) } else { said });
    }
    if let Some(note) = &app.notes.own {
        // The column stands on its foot, so whatever is under another moves it as it comes and as it goes: the note with an action,
        // which is about to be pressed, stands lowest.
        let at = if note.acts() { column.len() } else { 0 };
        let action = note.action.as_ref().map(|(words, _)| (words.as_str(), Press::new(NOTE)));
        let away = note.dismiss.as_ref().map(|_| Press::new(AWAY));
        column.insert(at, kit.notice_pressed("shell:own", &note.words, action, away));
    }
    let phone = app.builder.form.phone();
    // Clear of the tabs where they stand, on an upright phone.
    let (end, bottom) = (if phone { 12.0 } else { 24.0 }, if under > 0.0 { under + 12.0 } else { 24.0 });
    Some(
        Node::stack((Bias::END, Bias::END), vec![Node::column(kit.px(8.0), Bias::END, column)])
            .with(Modifier::FillMaxSize)
            .with(Modifier::Padding(0, 0, kit.px(end), kit.px(bottom))),
    )
}
