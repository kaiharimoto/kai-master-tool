//! Why a card has its count, answered a slide at a time (`CardReasons.kt`): on the slide, and in the speaker's own notes. What is
//! asked is never put in the show, and the saved deck and its guide are only read.

use std::sync::Arc;

use neue_core::kotlin;
use neue_core::present::edit::present_edits;
use neue_core::present::play::present_show::CompiledShow;
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::present::profile_reasons::{self, Choice};
use neue_core::present::themes;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Node};

use super::asked::{self, Asks, Foot, Kept};
use super::form::{Form, Hold, Voice};
use super::profile_slide::preview;
use crate::present::holder::Presentations;
use crate::present::paint::words::Setting;
use crate::present::type_check;
use crate::shell::{After, App};

/// One card's, being answered.
pub(super) struct Reason {
    /// The slide as it was when it was opened.
    slide: Slide,
    /// Its number, what is asked of it, and which card of which pile it is.
    index: i32,
    question: &'static str,
    label: String,
    title: String,
    answer: String,
    notes: String,
    /// Only the cards nothing is said of come after it.
    unanswered: bool,
}

impl Reason {
    fn of(choice: &Choice<'_>, unanswered: bool) -> Self {
        Reason {
            slide: choice.slide.clone(),
            index: choice.index,
            question: choice.question(),
            label: choice.label(),
            title: choice.title(),
            answer: choice.answer(),
            notes: choice.slide.notes.clone(),
            unanswered,
        }
    }

    /// The slide with what is answered.
    fn answered(&self) -> Slide {
        let whole = profile_reasons::answer(&self.slide, &self.answer, &self.notes);
        // Words that cannot be put on it are not offered: only its notes are.
        whole.unwrap_or_else(|_| Slide { notes: self.notes.clone(), ..self.slide.clone() })
    }

    fn changed(&self) -> bool {
        self.answered() != self.slide
    }

    /// The slide is not the one that was opened any more.
    fn stale(&self, app: &App) -> bool {
        let open = app.held::<Presentations>().and_then(Presentations::open);
        open.is_none_or(|p| p.slide(&self.slide.id) != Some(&self.slide))
    }

    /// The next card to be asked of.
    fn next(&self, app: &App) -> Option<Reason> {
        let p = app.held::<Presentations>()?.open()?;
        let after = |choice: &&Choice<'_>| choice.index > self.index && (!self.unanswered || choice.unanswered());
        profile_reasons::choices(p).iter().find(after).map(|choice| Reason::of(choice, self.unanswered))
    }

    fn keep(&self, app: &mut App) {
        if self.changed() {
            let slide = self.answered();
            app.with(|present: &mut Presentations, _| {
                present.edit(&format!("Explain {}", self.title), None, |p, _| {
                    present_edits::update_slide(p, &self.slide.id, |_| slide.clone())
                });
                present.seal();
            });
        }
    }
}

/// Asks of the card on the slide `id`.
pub(super) fn open(app: &mut App, id: &str, unanswered: bool) {
    let reason = app.held::<Presentations>().and_then(|present| {
        let choices = profile_reasons::choices(present.open()?);
        Some(Reason::of(choices.iter().find(|choice| choice.slide.id == id)?, unanswered))
    });
    if let Some(reason) = reason {
        asked::open(app, reason);
    }
}

fn save(kept: &Kept<Reason>, app: &mut App) -> After {
    kept.0.borrow().keep(app);
    After::Closes
}

/// It is kept, and the next stands in its place.
fn on(kept: &Kept<Reason>, app: &mut App) -> After {
    let next = {
        let reason = kept.0.borrow();
        let next = reason.next(app);
        reason.keep(app);
        next
    };
    let Some(next) = next else { return After::Closes };
    *kept.0.borrow_mut() = next;
    After::Stays
}

impl Asks for Reason {
    const LAYER: usize = 1;

    fn title(&self) -> String {
        "Card choices".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some(format!("Slide {}    /    {}", self.index + 1, self.label))
    }

    fn width(&self) -> f32 {
        990.0
    }

    fn replaces(&self) -> bool {
        true
    }

    fn form(&self, kept: &Kept<Self>, app: &App) -> Form {
        let mut form = Form::default();
        form.alone(vec![Hold::Say(self.question.into(), Voice::Medium)]);
        let said = profile_reasons::explanation(&self.slide);
        let on_slide = if profile_reasons::can_edit(said) {
            let put = kept.puts(|reason: &mut Self, words: &str| reason.answer = words.to_string());
            form.notes(&self.answer, "One decision a viewer should remember", put)
        } else {
            Hold::Say("Edit the custom text on the slide itself.".into(), Voice::Quiet)
        };
        form.part("On the slide", None, vec![on_slide]);
        let put = kept.puts(|reason: &mut Self, words: &str| reason.notes = words.to_string());
        let notes = form.notes(&self.notes, "The trade, a specific hand or a question to revisit", put);
        form.part("Private speaker notes", None, vec![notes]);
        if self.stale(app) {
            let stale = "This slide changed during the edit. Copy any new words and reopen it.";
            form.alone(vec![Hold::Say(stale.into(), Voice::Plain)]);
        }
        form
    }

    fn foot(&self, app: &App) -> Vec<Foot<Self>> {
        let (changed, next, stale) = (self.changed(), self.next(app).is_some(), self.stale(app));
        let off = stale.then_some("Review the newer slide first");
        let mut feet = vec![Foot::new(if changed { "Cancel" } else { "Close" }, None)];
        if changed && next {
            feet.push(Foot::new("Save", Some(save)).unless(off));
        }
        let label = match (next, changed) {
            (false, true) => "Save",
            (false, false) => "Done",
            (true, true) => "Save and next",
            (true, false) => "Next",
        };
        feet.push(Foot::new(label, Some(on)).first(off));
        feet
    }

    fn splits(&self) -> (f32, f32, bool) {
        (690.0, 0.465, true)
    }

    fn beside(&self, kit: &Kit, app: &App, width: i32) -> Option<Node> {
        let present = app.held::<Presentations>()?;
        let p = present.open()?;
        let slide = self.answered();
        let credit = slide.source.as_ref().map(|source| source.credit.clone()).filter(|said| !kotlin::is_blank(said));
        let alone = Arc::new(Presentation { slides: vec![slide], ..(**p).clone() });
        let show = CompiledShow::new((*alone).clone());
        let theme = themes::of_presentation(&alone);
        let set = Setting { faces: present.faces(), theme: &theme, raster: kit.raster };
        let issues = type_check::measure(set, &show, 0);
        let mut lines = vec![preview(kit, app, &alone, width)];
        let warned = type_check::findings(&issues, 0).into_iter().map(|finding| finding.message);
        lines.extend(warned.chain(show.cues(0).warning()).map(|issue| kit.words(&issue, false, false)));
        lines.extend(credit.map(|said| kit.words(&said, false, true)));
        lines.push(kit.words("Edits apply to this presentation only.", false, true));
        Some(Node::column(kit.px(16.0), Bias::START, lines))
    }
}
