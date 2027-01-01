//! The day the lists and the cards are read on, chosen and let go of (B1870). The day itself is a setting; when it was chosen, and that it was said to be
//! past, is this device's alone and stands beside the lists kept here, which never travel.

use neue_core::deck::past_day::{self, ChosenDay};
use neue_core::kotlin;

use crate::prep::Prep;
use crate::shell::{App, Held, Note};

const FOLDER: &str = "banlists";
const FILE: &str = "banlists/as-of.txt";

/// What is known here of the day chosen last, and one that is past and still to be said.
struct Chosen {
    last: Option<ChosenDay>,
    unsaid: Option<String>,
}

impl Held for Chosen {
    fn make(app: &App) -> Self {
        let line = app.folder.as_ref().and_then(|root| String::from_utf8(root.read(FILE).ok()?).ok());
        Chosen { last: line.as_deref().and_then(ChosenDay::read), unsaid: None }
    }
}

/// `day` is what decks are checked for from now on; today's where it is none.
pub(crate) fn choose(app: &mut App, day: &str) {
    if !kotlin::is_blank(day) {
        let chosen = ChosenDay::new(day, &app.builder.today);
        keeps(app, chosen);
    }
    app.update_settings(|settings| settings.legal_as_of = day.to_string());
}

/// A disk that refuses it costs what is known of the day, which then goes by the events.
fn keeps(app: &mut App, chosen: ChosenDay) {
    if let Some(root) = &app.folder {
        let _ = root.create_dir(FOLDER).and_then(|()| root.write(FILE, chosen.write().as_bytes()));
    }
    app.with(|held: &mut Chosen, _| held.last = Some(chosen));
}

/// A day that has gone by is today's again, and that is said once. Whether anything changed.
pub(crate) fn follow(app: &mut App) -> bool {
    let said = says(app);
    let (day, today) = (app.settings().legal_as_of.clone(), app.builder.today.clone());
    if kotlin::is_blank(&day) || kotlin::compare(&day, &today).is_ge() {
        return said;
    }
    let last = app.with(|held: &mut Chosen, _| held.last.clone());
    let events = app.held::<Prep>().into_iter().flat_map(|prep| &prep.doc().events).map(|event| event.date.clone());
    if !past_day::is_over(&day, &today, last.as_ref(), events) {
        return said;
    }
    // One that comes back by a sync, or by a clock that was set back, goes without another word.
    let known = last.filter(|last| last.day == day).unwrap_or_else(|| ChosenDay::new(&day, ""));
    let again = known.said;
    keeps(app, ChosenDay { said: true, ..known });
    app.with(|held: &mut Chosen, _| held.unsaid = (!again).then_some(day));
    app.update_settings(|settings| settings.legal_as_of = String::new());
    says(app);
    true
}

/// Says what is still to be said, once no note stands whose action it would hide or lose its own to.
fn says(app: &mut App) -> bool {
    let waits = app.held::<Chosen>().is_some_and(|held| held.unsaid.is_some());
    if !waits || app.notes.stays() {
        return false;
    }
    let Some(day) = app.with(|held: &mut Chosen, _| held.unsaid.take()) else { return false };
    let back = day.clone();
    let note = Note::new(past_day::words(&day)).lasting(20_000);
    app.notes.say(note.with("Undo", move |app| choose(app, &back)));
    true
}
