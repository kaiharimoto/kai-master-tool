//! Slides to a screen reader: which one is in view as another is turned to, in the editor and while the show plays, where the page's
//! own keys turn them and nothing is come to by it.

use neue_core::present::play::builds::SlideBuilds;
use neue_core::present::present_model::Presentation;

use super::show;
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
    let now = Told { open, playing: playing.map(|it| (it.cursor.slide, it.cursor.step, it.blank)) };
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
}
