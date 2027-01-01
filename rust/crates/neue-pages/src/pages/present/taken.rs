//! The takes of the presentation open (`TakesDialog`): each with its length and when it was recorded, and what can be done with it.

use std::rc::Rc;

use neue_core::companion::cards;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::present::record::take::{Take, TakeEvent};
use neue_core::present::record::{encoder_pick, take_paths};

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node, kotlin_round};
use neue_kit::tokens::tokens;

use super::ask::Ask as Question;
use super::asked::{self, Asked, Asks, Foot, Kept};
use super::form::{Form, Hold, Voice, Wide, Word};
use super::{devices, recording};
use crate::menus::Ask;
use crate::present::holder::Presentations;
use crate::present::paint::looks;
use crate::present::render;
use crate::present::takes::{self, Rendering, Takes};
use crate::shell::{After, App, PageId};

const CANNOT: &str = "Recording is not on this device";
const NONE_YET: &str = "No takes yet. Record presents from this slide and counts you in; R pauses and carries on, M marks a \
                        chapter, Shift R stops and keeps the take, and Esc ends the show.";
const CUT_OFF: &str = "The app closed while this take was recording: it renders up to the last moment it wrote down (every \
                       five seconds).";
const CHAPTERS: &str = "The chapters for the video's description, from the slides' titles and sections and the chapters you \
                        marked";

/// Where takes stay, in the words of the device they are on.
fn here(app: &App) -> &'static str {
    if app.android { "device" } else { "computer" }
}

/// The Takes dialog.
pub(super) struct Taken {
    /// Whose takes, by its id, and what it is called.
    of: (String, String),
    /// The take being named, and what its field says.
    naming: Option<(String, String)>,
}

/// The Takes dialog on the presentation open.
pub(super) fn open(app: &mut App) {
    let open = app.held::<Presentations>().and_then(|present| present.open());
    if let Some(of) = open.map(|p| (p.id.clone(), p.name.clone())) {
        app.with(|takes: &mut Takes, app| takes.load(app, &of.0));
        asked::open(app, Taken { of, naming: None });
    }
}

/// The dialog opened where a take that ended, or a note's press, wants it. The presentation it is on is opened first, on its page.
/// Whether anything was.
pub(crate) fn follow(app: &mut App) -> bool {
    let Some(of) = app.held::<Takes>().and_then(|takes| takes.asked_for.clone()) else { return false };
    if app.going().is_some() {
        return false;
    }
    let done = |app: &mut App| app.with(|takes: &mut Takes, _| (takes.asked_for, takes.at_once) = (None, false));
    if super::show::playing(app).is_some() {
        // In front of the show, which goes on behind it, as a take under way does: nobody's recording ends by a look at the last one.
        return app.held::<Takes>().is_some_and(|takes| takes.at_once) && {
            done(app);
            over_a_show(app, of);
            true
        };
    }
    let is_open = |present: &Presentations| present.open().is_some_and(|open| open.id == of);
    if app.held::<Presentations>().is_some_and(is_open) {
        done(app);
        app.shut::<Asked<Taken>>();
        open(app);
        return true;
    }
    let found = app.with(|present: &mut Presentations, _| {
        present.load();
        present.loaded.then(|| present.library.iter().find(|p| p.id == of).cloned())
    });
    match found {
        None => return false,
        Some(None) => done(app),
        Some(Some(p)) => {
            app.with(|present: &mut Presentations, _| present.open_it(&p));
            app.go(PageId::Present, None);
        }
    }
    true
}

/// The takes of the presentation `of`, whether it is the one shown or another.
fn over_a_show(app: &mut App, of: String) {
    let name = app.with(|present: &mut Presentations, _| {
        let shown = present.playing.as_ref().map(|playing| &playing.of);
        shown.into_iter().chain(&present.library).find(|p| p.id == of).map(|p| p.name.clone())
    });
    let Some(name) = name else { return };
    app.with(|takes: &mut Takes, app| takes.load(app, &of));
    app.shut::<Asked<Taken>>();
    asked::open(app, Taken { of: (of, name), naming: None });
}

fn does(app: &mut App, id: &str, deed: impl FnOnce(&mut Takes, &mut App, &Take)) {
    app.with(|takes: &mut Takes, app| {
        if let Some(take) = takes.takes.iter().find(|take| take.id == id).cloned() {
            deed(takes, app, &take);
        }
    });
}

/// A file of a take's, or its folder, handed to the window.
fn show(app: &mut App, id: &str, file: impl FnOnce(&Takes, &Take) -> Option<Ask>) {
    does(app, id, |takes, app, take| app.asked.extend(file(takes, take)));
}

/// Its video, where it is.
fn video(takes: &Takes, take: &Take) -> Option<(std::path::PathBuf, String)> {
    let (store, name) = (takes.store()?, takes.files.get(&take.id)?.video.clone()?);
    Some((store.place(&take.presentation_id, &take.id, &name).ok()?, name))
}

fn delete(app: &mut App, take: &Take) {
    let id = take.id.clone();
    let words = format!("Its camera, its sound and its video go from this {}. The presentation stays.", here(app));
    app.open_dialog(Question {
        title: format!("Delete {}?", take.name),
        words,
        keep: "Keep it",
        does: "Delete the take",
        deed: Box::new(move |app: &mut App| app.with(|takes: &mut Takes, app| takes.delete(app, &id))),
    });
}

/// The quiet line under a take's name.
fn details(take: &Take, takes: &Takes, zone: fn(i64) -> i64) -> String {
    let files = takes.files.get(&take.id);
    let size = files.map(|files| files.size).filter(|size| *size > 0);
    let renders = takes.rendering.as_ref().is_some_and(|own| own.take.id == take.id);
    let video = files.and_then(|files| files.video.as_ref()).filter(|_| !renders).map(|name| {
        let kind = name.rsplit('.').next().unwrap_or_default();
        format!("video: {}", take.rendered_codec.as_deref().map_or(kind, |codec| encoder_pick::describe(codec)))
    });
    let clicks = take.events.iter().filter(|event| event.kind == TakeEvent::GO).count();
    let said = [
        Some(cards::saved_at(take.started_at, zone(take.started_at)).replace(" \u{b7} ", ", ")),
        Some(if take.camera.is_some() { "camera" } else { "no camera" }.to_string()),
        Some(if take.audio.is_some() { "sound" } else { "no sound" }.to_string()),
        Some(if clicks == 1 { "1 click".to_string() } else { format!("{clicks} clicks") }),
        size.map(|size| take_paths::size(i64::try_from(size).unwrap_or(i64::MAX))),
        Some(video.unwrap_or_else(|| if renders { "rendering" } else { "not rendered yet" }.to_string())),
    ];
    said.into_iter().flatten().collect::<Vec<_>>().join(" \u{b7} ")
}

/// `RenderPanel`: the frame just made, how far it is, how long it goes on, and Stop.
fn rendering(form: &mut Form, own: &Rendering) -> Vec<Hold> {
    let far = own.progress.clone();
    let panel = move |kit: &Kit, _: &App, width: i32| {
        let gap = kit.px(tokens().grid.gutter as f32);
        // Under half the row on a phone, so the words keep their room.
        let wide = kotlin_round(width as f32 * 0.45);
        let size = vec![Modifier::Width(wide), Modifier::Height(kotlin_round(wide as f32 * 9.0 / 16.0))];
        let picture = if let Some(picture) = &far.preview {
            let film = Modifier::Draw(looks::film(picture.clone(), false));
            Node::space().outside(size.into_iter().chain([film]).collect())
        } else {
            let words = kit.words("The first frame\u{2026}", false, true);
            Node::stack((Bias::CENTER, Bias::CENTER), vec![words]).outside(size)
        };
        let whole =
            (far.total > 0 && far.done > 0).then(|| format!("{} %", i64::from(far.done) * 100 / i64::from(far.total)));
        let mut said = vec![kit.working(&far.stage, whole.as_deref())];
        if let Some(left) = far.left {
            let words = format!("{} of {} frames \u{b7} about {} left", far.done, far.total, take_paths::length(left));
            said.push(kit.words(&words, false, true));
        }
        Node::row(gap, Bias::CENTER, vec![picture, Node::column(0, Bias::START, said).weighted(1.0, true)])
            .with(Modifier::Width(width))
    };
    let stop = form.word("Stop rendering", |app| app.with(|takes: &mut Takes, app| takes.cancel_render(app)));
    let name = Hold::Say(format!("Rendering {}", own.take.name), Voice::Medium);
    vec![name, Hold::Drawn(Rc::new(panel)), Hold::Flow(vec![stop])]
}

impl Taken {
    fn row(&self, form: &mut Form, kept: &Kept<Self>, app: &App, takes: &Takes, take: &Take) -> Vec<Hold> {
        let naming = self.naming.as_ref().filter(|(id, _)| *id == take.id);
        let named = if let Some((_, text)) = naming {
            let put = kept.puts(|own: &mut Self, text: &str| {
                if let Some(naming) = &mut own.naming {
                    naming.1 = text.to_string();
                }
            });
            let field = form.field(Some("Its name"), text, "", put);
            let own = kept.clone();
            let done = form.word("Done", move |app| own.0.borrow_mut().entered(app));
            vec![(field, Wide::Rest), (Hold::Flow(vec![done]), Wide::Own)]
        } else {
            let length = Hold::Say(take_paths::length(take.duration_ms), Voice::Label);
            vec![(Hold::Say(take.name.clone(), Voice::Name), Wide::Rest), (length, Wide::Own)]
        };
        let mut holds = vec![Hold::Along(named), Hold::Say(details(take, takes, app.zone), Voice::Quiet)];
        let told = take_paths::told(&take.events, take.duration_ms);
        holds.extend(told.into_iter().map(|words| Hold::Say(words, Voice::Quiet)));
        if !take.finished {
            holds.push(Hold::Say(CUT_OFF.into(), Voice::Quiet));
        }
        holds.push(Hold::Flow(Self::words(form, kept, app, takes, take)));
        holds
    }

    fn words(form: &mut Form, kept: &Kept<Self>, app: &App, takes: &Takes, take: &Take) -> Vec<Word> {
        let has = video(takes, take).is_some();
        let id = || take.id.clone();
        let mut words = Vec::new();
        if has {
            let of = id();
            let play = move |app: &mut App| show(app, &of, |takes, take| Some(Ask::Show(video(takes, take)?.0)));
            words.push(form.word("Play", play));
        }
        let short = (take.duration_ms < 1_000).then_some("Nothing of this take was kept");
        let off = short.or(takes.rendering.is_some().then_some("One take renders at a time"));
        let of = id();
        let render = move |app: &mut App| app.with(|takes: &mut Takes, app| takes.render(app, &of, render::FULL));
        words.push(form.word(if has { "Render again" } else { "Render" }, render).first(!has).unless(off));
        if has {
            let of = id();
            let copy = move |app: &mut App| {
                show(app, &of, |takes, take| {
                    let (from, name) = video(takes, take)?;
                    let name = take_paths::file_name(&take.name, name.rsplit('.').next().unwrap_or("mp4"));
                    Some(Ask::KeepFile { name, from })
                });
            };
            words.push(form.word(if app.android { "Share" } else { "Save a copy\u{2026}" }, copy));
        }
        let of = id();
        let chapters = move |app: &mut App| app.with(|takes: &mut Takes, app| takes.copy_chapters(app, &of));
        words.push(form.word("Copy chapters", chapters).caption(CHAPTERS));
        if !app.android {
            let of = id();
            let folder = move |app: &mut App| {
                show(app, &of, |takes, take| Some(Ask::Show(takes.store()?.folder_of(take).ok()?)));
            };
            words.push(form.word("Show in folder", folder));
        }
        let naming = (id(), take.name.clone());
        words.push(form.word("Rename", kept.does(move |own| own.naming = Some(naming.clone()))));
        let of = take.clone();
        words.push(form.word("Delete", move |app| delete(app, &of)).opens());
        words
    }
}

impl Asks for Taken {
    fn title(&self) -> String {
        format!("Takes of {}", self.of.1)
    }

    fn describes(&self, app: &App) -> Option<String> {
        Some(format!(
            "A take is your show as you gave it: every {}, your camera and your voice. Render one to make the video \u{2014} \
             the slides are drawn again, to the pixel, with your camera in its zone. Takes stay on this {}: they are never \
             synced or backed up.",
            app.builder.form.press(),
            here(app)
        ))
    }

    fn width(&self) -> f32 {
        720.0
    }

    fn form(&self, kept: &Kept<Self>, app: &App) -> Form {
        let mut form = Form::default();
        let Some(takes) = app.held::<Takes>() else { return form };
        if !takes.can() {
            form.alone(vec![Hold::Say(CANNOT.into(), Voice::Quiet)]);
        }
        if let Some(own) = &takes.rendering {
            let holds = rendering(&mut form, own);
            form.alone(holds);
        }
        // The one under way is none yet: read off the disk it would stand here as one that was cut off.
        let under_way = takes.recording.as_ref().map(|own| own.id.as_str());
        let own = takes.takes.iter().filter(|take| take.presentation_id == self.of.0 && Some(&*take.id) != under_way);
        for take in own.clone() {
            let holds = self.row(&mut form, kept, app, takes, take);
            form.alone(holds);
        }
        if own.count() == 0 {
            form.alone(vec![Hold::Say(NONE_YET.into(), Voice::Quiet)]);
        }
        form
    }

    fn foot(&self, app: &App) -> Vec<Foot<Self>> {
        let cannot = app.held::<Takes>().is_none_or(|takes| !takes.can()).then_some(CANNOT);
        let cannot = cannot.or(takes::recording(app).then_some("A take is under way"));
        let shown = super::show::playing(app).map(|_| "Chosen once the show is over");
        let key = super::menus::key_of(DeskAction::PresentRecord);
        let devices = |_: &Kept<Self>, app: &mut App| {
            devices::open(app);
            After::Stays
        };
        let record = |_: &Kept<Self>, app: &mut App| {
            recording::record(app);
            After::Closes
        };
        let tip = "Present from this slide and record";
        let tip = key.map_or(tip.to_string(), |key| format!("{tip} \u{b7} {key}"));
        vec![
            Foot::new("Camera and microphone", Some(devices)).opens().unless(shown),
            Foot::new("Record a take", Some(record)).first(cannot).tip(tip),
        ]
    }

    /// The name typed is the take's.
    fn entered(&mut self, app: &mut App) {
        if let Some((id, name)) = self.naming.take() {
            app.with(|takes: &mut Takes, app| takes.rename(app, &id, &name));
        }
    }
}
