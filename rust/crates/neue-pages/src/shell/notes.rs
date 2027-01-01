//! The passing notes at the window's bottom right (`NeueState.note`, `Toasts`): what was done, or why something was not,
//! with one action beside it at most. Two may stand at once: the window's own, and the builder's
//! ([`crate::builder::BuilderState::toast`]).

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Constraints, INFINITY, Modifier, Node, measure};

use super::app::App;
use super::menu::Deed;
use crate::builder::Toast;
use neue_kit::press::Press;
use neue_profile::plain;

/// How long a note of the window's own stands (`Note.lastsMs`), and the builder's, in milliseconds.
pub const LASTS_MS: i64 = 6_000;
const TOAST_MS: i64 = 4_000;
/// How long a failure goes on standing where it was read aloud.
const AFTER_MS: i64 = 20_000;
/// How many words are read in the least of them, and how long each after them takes.
const AT_ONCE: usize = 10;
const WORD_MS: i64 = 300;
/// How many failures stand over one another at the most: the oldest goes for one more.
const FAILURES: usize = 3;
const ON_A_PHONE: usize = 2;

/// The note's action pressed, and the builder's.
pub(super) const NOTE: &str = "shell:note";
/// Its second action: put away, most often.
pub(super) const SECOND: &str = "shell:note-away";
/// What a note says of something that went wrong, whoever worded it: many an error comes whole from where it arose.
const NOT_DONE: &str = " could not be ";

/// A failure put away, and its own action, each with the failure's number behind it.
pub(super) const READ: &str = "shell:failure:";
pub(super) const MENDS: &str = "shell:failure-does:";
/// The toast's Undo.
pub(super) const UNDO: &str = "shell:toast";

/// A passing note (`Note`, drawn by `OwnNote`).
#[derive(Clone)]
pub struct Note {
    words: String,
    action: Option<(String, Deed)>,
    second: Option<Second>,
    lasts: i64,
    stays: bool,
    fails: bool,
    of: Option<&'static str>,
}

/// How long `words` stand that are given `floor` milliseconds: longer where that is not enough to read them in (B1750).
fn to_read(words: &str, floor: i64) -> i64 {
    let more = words.split_whitespace().count().saturating_sub(AT_ONCE);
    let more = i64::try_from(more).unwrap_or(0).saturating_mul(WORD_MS);
    if more == 0 { floor } else { floor.max(TOAST_MS.saturating_add(more)) }
}

/// What stands before a note's action.
#[derive(Clone)]
struct Second {
    words: String,
    does: Deed,
    /// The note goes with it.
    ends: bool,
}

impl Note {
    /// A note that says `words` for six seconds, or for as long as they take to read. A system's own are said as a person would ([`plain`]).
    pub fn new(words: impl Into<String>) -> Self {
        let words = plain(&words.into());
        let note = Note { words, action: None, second: None, lasts: LASTS_MS, stays: false, fails: false, of: None };
        if note.words.contains(NOT_DONE) { note.failing() } else { note }
    }

    /// A note that says what went wrong: it stands until it is put away, or was read aloud, and hides no other.
    pub fn failed(words: impl Into<String>) -> Self {
        Note::new(words).failing()
    }

    fn failing(self) -> Self {
        Note { fails: true, lasts: AFTER_MS, ..self }
    }

    /// A failure of `what`, which goes by itself once that is mended ([`Notes::mended`]).
    #[must_use]
    pub fn of(mut self, what: &'static str) -> Self {
        self.of = Some(what);
        self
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
        self.second = Some(Second { words: "Dismiss".into(), does: std::rc::Rc::new(does), ends: true });
        self
    }

    /// With a second action before its own, which does `does` and leaves the note where it is, for the first is still to be answered.
    #[must_use]
    pub fn also(mut self, action: &str, does: impl Fn(&mut App) + 'static) -> Self {
        self.second = Some(Second { words: action.to_string(), does: std::rc::Rc::new(does), ends: false });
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

    /// Whether it is a failure's and stands with them: one with a time or an end of its own is not.
    fn stands(&self) -> bool {
        self.fails && !self.stays && self.second.is_none()
    }

    /// Its words.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// How long it stands, in milliseconds.
    pub fn lasts(&self) -> i64 {
        to_read(&self.words, self.lasts)
    }

    /// Whether it has an action beside it.
    pub fn acts(&self) -> bool {
        self.action.is_some()
    }
}

/// A failure that stands.
struct Failure {
    /// Which of all there were.
    number: u64,
    note: Note,
    /// When it goes, once it was read aloud.
    until: Option<i64>,
}

/// The notes standing, and when each goes, on the window's clock.
#[derive(Default)]
pub struct Notes {
    own: Option<Note>,
    own_until: Option<i64>,
    /// The newest that passes beside one that stays, and when it goes.
    passing: Option<(Note, Option<i64>)>,
    /// What is drawn of the two: the one that stays, with the words of both.
    shown: Option<Note>,
    /// What went wrong, the newest last, and how many there ever were.
    failures: Vec<Failure>,
    failed: u64,
    /// Whether a failure is what was said last.
    fails: bool,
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

    /// Whether what is said now can be read: not while the app is out of sight on a phone.
    pub fn is_seen(&self) -> bool {
        !self.unseen
    }

    /// Says `note` in place of the window's own last one; a failure beside it.
    pub fn say(&mut self, note: Note) {
        self.fails = note.stands();
        if note.stands() {
            return self.fail(note);
        }
        (self.own, self.own_until, self.passing) = (Some(note), None, None);
        self.shows();
    }

    /// Says `note`, and with it one that is to stay ([`Note::staying`]), whose press and time are left as they are. What passes stands by it for its
    /// own time, in place of what passed there before; one that is to stay too is a part of it from then on, and gives it a press where it has none.
    pub fn beside(&mut self, note: Note) {
        self.fails = note.stands();
        match &mut self.own {
            _ if note.stands() => self.fail(note),
            Some(own) if own.stays && note.stays => {
                own.words = format!("{} {}", own.words, note.words);
                own.lasts = own.lasts.max(note.lasts);
                if !own.acts() && own.second.is_none() {
                    (own.action, own.second) = (note.action, note.second);
                }
                self.own_until = None;
                self.shows();
            }
            Some(own) if own.stays => {
                self.passing = Some((note, None));
                self.shows();
            }
            _ => self.say(note),
        }
    }

    /// What went wrong, under what went wrong before; the same again in place of itself.
    fn fail(&mut self, note: Note) {
        self.failures.retain(|one| one.note.words != note.words && (note.of.is_none() || one.note.of != note.of));
        if self.failures.len() == FAILURES {
            self.failures.remove(0);
        }
        self.failed += 1;
        self.failures.push(Failure { number: self.failed, note, until: None });
        // What only passes, and has nothing to press, gives way to it.
        if self.own.as_ref().is_some_and(|own| !own.stays && !own.acts()) {
            self.put_away();
        }
    }

    /// `what` is mended: that it had failed is so no more.
    pub fn mended(&mut self, what: &str) {
        self.failures.retain(|one| one.note.of != Some(what));
    }

    /// What was said in words that begin with `begins` is so no more.
    pub fn no_more(&mut self, begins: &str) {
        self.failures.retain(|one| !one.note.words.starts_with(begins));
    }

    /// Takes the failure `number` away, handing back what its own action does.
    pub(super) fn read(&mut self, number: &str) -> Option<Deed> {
        let at = self.failures.iter().position(|one| one.number.to_string() == number)?;
        self.failures.remove(at).note.action.map(|(_, does)| does)
    }

    /// The last said of the window's own notes that stand.
    pub fn said(&self) -> Option<&Note> {
        let failure = self.failures.last().map(|one| &one.note);
        if self.fails { failure.or(self.shown.as_ref()) } else { self.shown.as_ref().or(failure) }
    }

    /// Takes the window's own note away where it says `words`: what it said is so no more.
    pub fn over(&mut self, words: &str) {
        let words = &plain(words);
        self.failures.retain(|one| one.note.words != *words);
        if self.passing.take_if(|(note, _)| note.words == *words).is_some() {
            self.shows();
        } else if self.own.as_ref().is_some_and(|own| own.words == *words) {
            self.goes();
        }
    }

    /// The window's own is gone: what passes beside it stands alone for the rest of its time.
    fn goes(&mut self) {
        (self.own, self.own_until) = self.passing.take().map_or((None, None), |(note, until)| (Some(note), until));
        self.shows();
    }

    /// What is drawn made anew of what stands.
    fn shows(&mut self) {
        self.shown = self.own.clone().map(|own| match &self.passing {
            Some((note, _)) => Note { words: format!("{} {}", own.words, note.words), ..own },
            None => own,
        });
    }

    /// Takes the window's own note away, with what passes beside it.
    fn put_away(&mut self) -> Option<Note> {
        (self.own_until, self.passing, self.shown) = (None, None, None);
        self.own.take()
    }

    /// Takes the window's own note away, handing back what its action does.
    pub(crate) fn answer(&mut self) -> Option<Deed> {
        self.put_away()?.action.map(|(_, does)| does)
    }

    /// The note's second action pressed: what is to be done then, the note put away where it goes with it.
    pub(super) fn second(&mut self) -> Option<Deed> {
        let second = self.own.as_ref()?.second.clone()?;
        if second.ends {
            self.put_away();
        }
        Some(second.does)
    }

    /// Whether a note stands.
    fn standing(&self, toast: Option<&Toast>) -> bool {
        self.own.is_some() || toast.is_some() || !self.failures.is_empty()
    }

    /// When the next one goes, `toast` the builder's; at once for one just said, which is not given its time yet, and never for one
    /// said where nobody sees it. A failure goes by itself only where it is read aloud, `listened`.
    pub(super) fn next(&self, toast: Option<&Toast>, listened: bool) -> Option<i64> {
        let now = (!self.unseen).then_some(i64::MIN);
        let own = self.own.as_ref().and_then(|_| self.own_until.or(now));
        let passing = self.passing.as_ref().and_then(|(_, until)| until.or(now));
        let toast = toast.and_then(|said| match &self.toast_until {
            Some((toast, until)) if toast == said => Some(*until),
            _ => now,
        });
        let failures = self.failures.iter().filter_map(|one| one.until.or(now).filter(|_| listened));
        own.into_iter().chain(passing).chain(toast).chain(failures).min()
    }

    /// Time passed for what went wrong, while it is read aloud. Whether one went.
    fn fades(&mut self, time: i64) -> bool {
        for one in self.failures.iter_mut().filter(|_| !self.unseen) {
            one.until = one.until.or(Some(time + one.note.lasts()));
        }
        let had = self.failures.len();
        self.failures.retain(|one| one.until.is_none_or(|until| time < until));
        self.failures.len() < had
    }

    /// Time passed for the window's own. Whether one went.
    fn passes(&mut self, time: i64) -> bool {
        let unseen = self.unseen;
        let given = |lasts: i64| (!unseen).then_some(time + lasts);
        let up = |until: &Option<i64>| until.is_some_and(|until| time >= until);
        let mut went = false;
        if let Some((note, until)) = &mut self.passing {
            *until = until.or(given(note.lasts()));
            if up(until) {
                self.passing = None;
                self.shows();
                went = true;
            }
        }
        if let Some(note) = &self.own {
            self.own_until = self.own_until.or(given(note.lasts()));
            if up(&self.own_until) {
                self.goes();
                went = true;
            }
        }
        went
    }
}

/// Time passed: a note whose time is up goes, and one just said is given its time where it can be seen. Whether one went.
pub(super) fn tick(app: &mut App, time: i64) -> bool {
    let unseen = app.notes.unseen;
    let mut went = app.notes.passes(time);
    went |= app.listened && app.notes.fades(time);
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
        (Some(said), _) => app.notes.toast_until = Some((said.clone(), time + to_read(&said.words, TOAST_MS))),
    }
    went
}

fn listening(kit: &Kit, words: &str) -> Node {
    kit.notice_pressed("shell:listens", words, None, None)
}

/// The same over everything, where Chessy has the window: at its foot, clear of her own words.
pub(super) fn over_her(kit: &Kit, words: &str) -> Node {
    Node::stack((Bias::CENTER, Bias::END), vec![listening(kit, words)]).with(Modifier::FillMaxSize)
}

/// How much of the foot of a window `width` pixels wide that line takes, with what [`draw`] leaves under it.
pub(super) fn foot(kit: &Kit, app: &App, under: f32, words: &str, width: i32) -> i32 {
    let (end, bottom) = room(app, under);
    let line = measure(&listening(kit, words), Constraints::up_to(width - kit.px(end), INFINITY)).bounds.height;
    line + kit.px(bottom)
}

/// The room a note leaves at the window's end and at its foot: clear of the tabs where they stand, on an upright phone.
fn room(app: &App, under: f32) -> (f32, f32) {
    (if app.builder.form.phone() { 12.0 } else { 24.0 }, if under > 0.0 { under + 12.0 } else { 24.0 })
}

/// The notes over a window whose bottom `under` dp are the tabs' (`Toasts`).
/// `listens`, that the phone's ordinary recogniser does, stands under them for as long as it is so.
pub(super) fn draw(kit: &Kit, app: &App, under: f32, listens: Option<&str>) -> Option<Node> {
    if !app.notes.standing(app.builder.toast.as_ref()) && listens.is_none() {
        return None;
    }
    let mut column = Vec::new();
    if let Some(toast) = &app.builder.toast {
        let undo = toast.undo().then(|| ("Undo", Press::new(UNDO)));
        let said = kit.notice_pressed("shell:the-builders", &toast.words, undo, None);
        // The one with an action has its room first, and this what it leaves: letters may be large, and the window low.
        let gives_way = app.notes.shown.as_ref().is_some_and(Note::acts);
        column.push(if gives_way { said.weighted(1.0, false) } else { said });
    }
    // Three would hide a phone's cards: the third comes as one of them is read.
    let shown = if app.builder.form.phone() { ON_A_PHONE } else { FAILURES };
    for one in app.notes.failures.iter().rev().take(shown).rev() {
        let note = &one.note;
        let mends = Press::new(format!("{MENDS}{}", one.number));
        let read = Press::new(format!("{READ}{}", one.number)).told(format!("Dismiss, {}", note.words));
        let (action, away) = match &note.action {
            Some((words, _)) => ((words.as_str(), mends), Some(("Dismiss", read))),
            None => (("Dismiss", read), None),
        };
        let said = kit.notice_pressed(&format!("shell:failed:{}", one.number), &note.words, Some(action), away);
        column.push(if app.notes.failures.len() > 1 || app.notes.own.is_some() {
            said.weighted(1.0, false)
        } else {
            said
        });
    }
    if let Some(note) = &app.notes.shown {
        // The column stands on its foot, so whatever is under another moves it as it comes and as it goes: the note with an action,
        // which is about to be pressed, stands lowest.
        let at = if note.acts() { column.len() } else { 0 };
        let action = note.action.as_ref().map(|(words, _)| (words.as_str(), Press::new(NOTE)));
        let second = note.second.as_ref().map(|second| (second.words.as_str(), Press::new(SECOND)));
        column.insert(at, kit.notice_pressed("shell:own", &note.words, action, second));
    }
    column.extend(listens.map(|words| listening(kit, words)));
    let (end, bottom) = room(app, under);
    Some(
        Node::stack((Bias::END, Bias::END), vec![Node::column(kit.px(8.0), Bias::END, column)])
            .with(Modifier::FillMaxSize)
            .with(Modifier::Padding(0, 0, kit.px(end), kit.px(bottom))),
    )
}

#[cfg(test)]
mod tests {
    use super::{Note, Notes};

    /// The crash's note, said and given its twenty seconds at 0.
    fn crash() -> Notes {
        let mut notes = Notes::default();
        notes.beside(Note::new("The app closed.").lasting(20_000).staying().with("Copy report", |_| {}));
        notes.passes(0);
        notes
    }

    fn words(notes: &Notes) -> &str {
        notes.said().map(Note::words).unwrap_or_default()
    }

    /// However much is said while it stands, it says its own and the last of them, and goes when its own time is up (B1497).
    #[test]
    fn what_passes_neither_grows_nor_holds_a_note_that_stays() {
        let mut notes = crash();
        for n in 1..=12 {
            notes.beside(Note::new(format!("Saved deck {n}.")));
            notes.passes(n * 1_000);
        }
        assert_eq!(words(&notes), "The app closed. Saved deck 12.");
        assert!(!notes.passes(17_999) && notes.passes(18_000), "the last has its own six seconds");
        assert_eq!(words(&notes), "The app closed.");
        assert!(notes.said().is_some_and(Note::acts));
        assert_eq!(notes.next(None, false), Some(20_000));
        assert!(!notes.passes(19_999) && notes.passes(20_000));
        assert!(notes.said().is_none() && notes.next(None, false).is_none());
    }

    #[test]
    fn what_passes_stands_alone_for_the_rest_of_its_time() {
        let mut notes = crash();
        notes.beside(Note::new("Copied."));
        notes.passes(19_000);
        assert!(notes.passes(20_000));
        assert_eq!(words(&notes), "Copied.");
        assert!(!notes.said().is_some_and(Note::acts));
        assert!(!notes.passes(24_999) && notes.passes(25_000) && notes.said().is_none());
    }

    #[test]
    fn each_is_over_by_its_own_words_and_the_press_puts_both_away() {
        let mut notes = crash();
        notes.beside(Note::new("Copied."));
        notes.over("The app closed.");
        assert_eq!(words(&notes), "Copied.");
        let mut notes = crash();
        notes.beside(Note::new("Copied."));
        notes.over("Copied.");
        assert_eq!(words(&notes), "The app closed.");
        notes.beside(Note::new("Copied."));
        assert!(notes.answer().is_some() && notes.said().is_none() && !notes.passes(1));
    }

    /// B1750: what went wrong stands until it is put away, and nothing said after it hides it, another failure neither.
    #[test]
    fn a_failure_stands_until_it_is_read() {
        let mut notes = Notes::default();
        notes.beside(Note::failed("The deck was not saved").of("deck"));
        notes.mended("deck");
        assert!(notes.said().is_none());
        notes.beside(Note::failed("The plan was not saved: No space left on device (os error 28)"));
        notes.say(Note::new("Copied.").with("Undo", |_| {}));
        notes.beside(Note::failed("The web was not opened: it is empty"));
        notes.beside(Note::failed("The plan was not saved: the disk is full"));
        let stand = |notes: &Notes| notes.failures.iter().map(|one| one.note.words.clone()).collect::<Vec<_>>();
        assert_eq!(stand(&notes), ["The web was not opened: it is empty", "The plan was not saved: the disk is full"]);
        assert!(!notes.passes(0) && notes.passes(6_000) && !notes.passes(9_000_000));
        assert_eq!((words(&notes), notes.next(None, false)), ("The plan was not saved: the disk is full", None));
        let first = notes.failures[0].number.to_string();
        assert!(notes.read(&first).is_none() && stand(&notes).len() == 1);
        // Where it was read aloud it goes as any other does.
        assert!(notes.next(None, true).is_some() && !notes.fades(0) && !notes.fades(19_999) && notes.fades(20_000));
        assert!(notes.said().is_none());
        notes.beside(Note::failed("The plan was not saved: the disk is full"));
        notes.over("The plan was not saved: the disk is full");
        assert!(notes.said().is_none(), "it was saved after all");
    }

    #[test]
    fn a_long_note_stands_as_long_as_it_takes_to_read() {
        let long = || Note::new("a word ".repeat(20));
        assert_eq!(
            (Note::new("A word").lasts(), long().lasts(), long().lasting(30_000).lasts()),
            (6_000, 13_000, 30_000)
        );
    }

    /// What passes beside a note that stays is given its time once somebody can read it, as any other is (B1500).
    #[test]
    fn what_is_said_out_of_sight_passes_only_once_it_is_seen() {
        let mut notes = crash();
        notes.seen(false);
        notes.beside(Note::new("Synced."));
        assert_eq!(notes.next(None, false), Some(20_000), "the one that stood goes on counting");
        assert!(!notes.passes(15_000) && notes.said().is_some_and(|note| note.words().contains("Synced.")));
        notes.seen(true);
        assert_eq!(notes.next(None, false), Some(i64::MIN));
        assert!(!notes.passes(16_000));
        assert!(
            notes.passes(20_000) && notes.said().is_some_and(|note| note.words() == "Synced."),
            "that one goes first"
        );
    }
}
