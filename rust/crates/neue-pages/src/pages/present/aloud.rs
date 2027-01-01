//! Slides to a screen reader: which one is in view as another is turned to, in the editor and while the show plays, where the page's
//! own keys turn them and nothing is come to by it.

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::present::play::builds::SlideBuilds;
use neue_core::present::present_model::{Presentation, Slide, type_name};
use neue_kit::layout::kotlin_round;

use super::{show, words};
use crate::present::holder::Presentations;
use crate::present::show::Blank;
use crate::shell::App;

/// How far a listener has been told.
#[derive(Default, PartialEq)]
pub(super) struct Told {
    /// The presentation that is open, and the slide in view.
    open: Option<(String, Option<String>)>,
    /// Where the show is: its slide, its click, and whether something stands over it.
    playing: Option<(i32, i32, Option<Blank>)>,
    /// What is selected on the slide, by its ids, and where the first of it stands.
    selected: (Vec<String>, Option<(i32, i32)>),
}

/// The thing `at` from 0 on `slide`: what it is, and which of how many.
pub(super) fn place(slide: &Slide, at: usize) -> String {
    let kind = slide.elements.get(at).map_or("", |e| type_name(&e.kind));
    format!("{kind}, {} of {}", at + 1, slide.elements.len())
}

/// The same with its words or its card.
pub(super) fn element(app: &App, slide: &Slide, at: usize) -> String {
    let Some(e) = slide.elements.get(at) else { return String::new() };
    let words = words::plain(e).replace('\n', " ");
    let card = |id: &i32| app.builder.cards.by_id(CardId(*id)).map(|card| card.name.clone());
    let says = if !kotlin::is_blank(&words) {
        words
    } else if !e.cards.is_empty() {
        e.cards.iter().filter_map(card).collect::<Vec<_>>().join(", ")
    } else {
        e.name.clone()
    };
    let says = if kotlin::is_blank(&says) { String::new() } else { format!(": {says}") };
    let locked = if e.locked { ", locked" } else { "" };
    format!("{}{locked}{says}", place(slide, at))
}

/// What a key did to what is selected: another thing selected, several, none, or the same somewhere else.
fn chosen(present: &Presentations, was: &Told, now: &Told) -> Option<String> {
    let slide = present.slide()?;
    let same_slide = was.open == now.open;
    match (&now.selected.0[..], &was.selected.0[..]) {
        ([], []) => None,
        // The slide turned to is said by itself.
        ([], _) if !same_slide => None,
        ([], gone) => {
            let there = gone.iter().any(|id| slide.element(id).is_some());
            Some(if there { "Nothing selected." } else { "Deleted." }.to_string())
        }
        (now_on, was_on) if now_on == was_on => {
            let (across, down) = now.selected.1.filter(|at| Some(*at) != was.selected.1)?;
            Some(format!("{across} from the left, {down} from the top."))
        }
        // One alone has the keys on it, and is read out for that.
        ([_], _) => None,
        (several, _) => Some(format!("{} things selected.", several.len())),
    }
}

/// Slide `at` from 0 of `p`, by its place and its title.
pub(super) fn slide(p: &Presentation, at: usize) -> String {
    let title = p.slides.get(at).map_or("Untitled", show::titled);
    let skipped = if p.slides.get(at).is_some_and(|slide| slide.hidden) { ", skipped when presenting" } else { "" };
    format!("Slide {} of {}, {title}{skipped}", at + 1, p.slides.len())
}

/// What came since `told`, said to whoever listens.
pub(super) fn follow(app: &App, told: &mut Told) {
    let Some(present) = app.held::<Presentations>().filter(|_| app.listened) else {
        *told = Told::default();
        return;
    };
    let open = present.open().map(|p| (p.id.clone(), present.slide().map(|slide| slide.id.clone())));
    let playing = present.playing.as_ref();
    let first = crate::present::actions::selected(present).first().map(|e| (kotlin_round(e.x), kotlin_round(e.y)));
    let selected = (present.selection.clone(), first);
    let now = Told { open, playing: playing.map(|it| (it.cursor.slide, it.cursor.step, it.blank)), selected };
    if now == *told {
        return;
    }
    let was = std::mem::replace(told, now);
    if let (Some(it), Some((at, step, blank))) = (playing, told.playing) {
        let on = was.playing;
        if on.is_none_or(|on| on.0 != at) {
            app.says(&format!("{}.", slide(&it.of, usize::try_from(at).unwrap_or(0))));
        } else if on.is_some_and(|on| on.1 != step) {
            let builds = usize::try_from(at).ok().and_then(|at| it.show.builds.get(at));
            app.says(&format!("Click {} of {}.", step + 1, builds.map_or(1, SlideBuilds::count)));
        }
        let over = on.and_then(|on| on.2);
        if blank != over {
            app.says(match blank {
                Some(Blank::Black) => "The screen is black.",
                Some(Blank::White) => "The screen is white.",
                None => "The slide is shown again.",
            });
        }
    } else if let Some(p) = present.open().filter(|_| told.open != was.open) {
        let at = told.open.as_ref().and_then(|(_, id)| p.index_of(id.as_deref()?)).unwrap_or(0);
        app.says(&format!("{}.", slide(p, at)));
    }
    if playing.is_none() && present.writing.is_none() {
        app.says(&chosen(present, &was, told).unwrap_or_default());
    }
}
