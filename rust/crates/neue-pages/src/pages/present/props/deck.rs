//! The Deck tab: how the deck is told, and what this step says.

use crate::present::service;
use neue_core::present::edit::{editor_edits, present_edits};
use neue_core::present::present_model::{DeckFocus, Presentation, Slide};
use neue_core::present::slide_layouts;

use super::super::ask::Ask as Question;
use super::super::form::{Form, Hold};
use super::super::menus;
use super::{Of, on_all, on_slide, quiet, words};
use crate::library::now;
use crate::present::actions;
use crate::present::holder::Presentations;
use crate::shell::App;

impl Of<'_> {
    pub(super) fn deck(&self, form: &mut Form) {
        let styles = form.styles(&Presentation::STYLES, &self.p.style, |app, style| {
            // The whole deck's step moves with the style: Build-up ends on it, and the others open with it.
            on_all(app, "Style", None, |p| editor_edits::retell(p, style));
        });
        form.part("How the deck is told", None, vec![styles]);
        let Some(deck) = &self.p.deck else {
            let line = "This presentation has no deck. Start a deck profile from the library to tell one.";
            return form.alone(vec![quiet(line)]);
        };
        let groups = form.word("Slides from groups", from_groups);
        let add = form.word("Add a deck slide", |app| {
            menus::with(app, |present| actions::add_slide(present, slide_layouts::DECK));
        });
        form.alone(vec![Hold::Flow(vec![groups, add])]);
        let Some(focus) = &self.slide.deck else {
            let line =
                "This is not a deck slide. Pick one in the list, or add one: its deck is told the way chosen above.";
            return form.alone(vec![quiet(line)]);
        };
        self.step(form, focus);
        self.focus(form, focus);
        let mut holds =
            vec![quiet("Kept as it was when the presentation was made, so a take never changes under you.")];
        if let Some(id) = deck.deck_id.clone() {
            let again = form.word("Refresh from the saved deck", move |app| refresh_deck(app, &id));
            holds.push(Hold::Flow(vec![again]));
        }
        form.part("The deck", Some(&deck.name), holds);
    }

    /// What this step is called, and the note beside the deck.
    pub(super) fn step(&self, form: &mut Form, focus: &DeckFocus) {
        let (own, key) = (focus.clone(), format!("step-{}", self.slide.id));
        let title = form.field(Some("This step"), &focus.title, "What this step is about", move |app, words| {
            let focus = DeckFocus { title: words.into(), ..own.clone() };
            on_slide(app, "Step", Some(&key), |s| Slide { title: words.into(), deck: Some(focus.clone()), ..s });
        });
        form.alone(vec![title]);
        let (own, key) = (focus.clone(), format!("note-{}", self.slide.id));
        let none = "Why these cards, in a sentence or two. What only you should see goes in the speaker notes under the slide.";
        let written = form.notes(&focus.note, none, move |app, words| {
            let focus = DeckFocus { note: words.into(), ..own.clone() };
            on_slide(app, "Note", Some(&key), |s| Slide { deck: Some(focus.clone()), ..s });
        });
        let name = |place: &str| match place {
            DeckFocus::NOTE_SIDE => "Side".to_string(),
            DeckFocus::NOTE_BOTTOM => "Under".to_string(),
            DeckFocus::NOTE_NONE => "None".to_string(),
            _ => "Auto".to_string(),
        };
        let places = [DeckFocus::NOTE_AUTO, DeckFocus::NOTE_SIDE, DeckFocus::NOTE_BOTTOM, DeckFocus::NOTE_NONE];
        let own = focus.clone();
        let places = words(&places, &focus.note_place, name, move |app, place| {
            let focus = DeckFocus { note_place: place.into(), ..own.clone() };
            on_slide(app, "Note place", None, |s| Slide { deck: Some(focus.clone()), ..s });
        });
        let one = form.one(places);
        form.part("On the slide", Some("a note beside the deck, everyone sees it"), vec![written, one]);
    }

    /// What this step talks about.
    pub(super) fn focus(&self, form: &mut Form, focus: &DeckFocus) {
        let Some(deck) = &self.p.deck else { return };
        let own = focus.clone();
        let mut holds = vec![form.switch("The whole deck", None, focus.all, move |app, all| {
            let focus = DeckFocus { all, ..own.clone() };
            on_slide(app, "Focus", None, |s| Slide { deck: Some(focus.clone()), ..s });
        })];
        let groups = deck.ordered().into_iter().map(|group| {
            let (own, id) = (focus.clone(), group.id.clone());
            let on = focus.groups.contains(&group.id);
            let word = form.word(&group.name, move |app| {
                let mut focus = DeckFocus { all: false, ..own.clone() };
                if on {
                    focus.groups.retain(|it| *it != id);
                } else {
                    focus.groups.push(id.clone());
                }
                on_slide(app, "Focus", None, |s| Slide { deck: Some(focus.clone()), ..s });
            });
            word.on(on).caption("Talk about")
        });
        let groups: Vec<_> = groups.collect();
        if !groups.is_empty() {
            holds.push(Hold::Flow(groups));
        }
        let press = if self.touch() { "tap" } else { "click" };
        holds.push(quiet(&format!("Or {press} cards on the slide with nothing selected, or below.")));
        let on = |id: i32| {
            let grouped = deck.group_of(id).is_some_and(|group| focus.groups.iter().any(|it| it == group));
            focus.all || focus.cards.contains(&id) || grouped
        };
        let cards = deck.distinct().into_iter().filter_map(|id| Some((id, self.card(id)?.clone(), on(id)))).collect();
        holds.push(form.cards(cards, |app, id| {
            app.with(|present: &mut Presentations, _| actions::toggle_focus(present, id));
        }));
        form.part("Talks about", None, holds);
    }
}

/// "Slides from groups", asked first when the slides it takes the place of hold work.
fn from_groups(app: &mut App) {
    fn make(app: &mut App) {
        app.with(|present: &mut Presentations, _| {
            present.edit("Deck slides from groups", None, present_edits::steps_from_groups);
        });
    }
    let open = app.held::<Presentations>().and_then(Presentations::open).cloned();
    let Some(p) = open else { return };
    if !editor_edits::deck_slides_hold_work(&p) {
        return make(app);
    }
    let n = editor_edits::deck_slides(&p);
    app.open_dialog(Question {
        title: "Make the deck slides again?".into(),
        words: format!(
            "This replaces the {n} deck slides with one for each group, as a new profile has. Their notes, builds and \
             anything added to them go with them; Undo brings them back."
        ),
        keep: "Keep them",
        does: "Make them again",
        deed: std::boxed::Box::new(make),
    });
}

/// The deck taken again as it is saved now.
fn refresh_deck(app: &mut App, id: &str) {
    let Some(source) = service::saved(app, id) else { return };
    app.with(|present: &mut Presentations, _| {
        present.edit("Refresh the deck", None, |mut p, _| {
            let Some(was) = &p.deck else { return p };
            let taken = present_edits::Taken {
                name: source.name.clone(),
                deck_id: was.deck_id.clone(),
                arrangement: was.arrangement.clone(),
                arts: was.arts.clone(),
                palette: was.palette,
                now: now(),
            };
            p.deck = Some(present_edits::snapshot(&source.deck, &source.groups, taken));
            p
        });
    });
}
