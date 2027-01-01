//! A talk written out (`SlideExport.kt`'s `ExportOverlay`): each frame drawn at its full size once every picture on it is here,
//! pressed away from the window, and the next one asked for, with a preview of the one at hand and a way to stop.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use neue_core::present::play::present_show::{CompiledShow, Cursor};
use neue_core::present::present_model::Presentation;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use skia_safe::Picture;

use super::ask;
use crate::menus::Ask;
use crate::present::holder::Presentations;
use crate::present::marks;
use crate::present::out::{Kind, SlideFile};
use crate::present::service;
use crate::present::stand::{self, Cards, Place};
use crate::shell::{After, App, Dialog, Held};
use crate::work::{Came, Work};

const STOP: &str = "present:export:stop";
/// How long a frame waits for its pictures, in milliseconds (`capture`'s limit).
const PATIENCE: i64 = 10_000;
/// How soon after it is asked for a window that is seen draws itself again.
const SEEN: i64 = 1_000;

/// What is written out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum What {
    Travel,
    Offline,
    Pdf,
    Picture(usize),
    Pictures,
    Notes,
    Outline(bool),
    Thumbnail(usize),
}

/// One under way.
struct Export {
    kind: Kind,
    of: Arc<Presentation>,
    show: Rc<CompiledShow>,
    frames: Vec<Cursor>,
    at: usize,
    /// When the frame at hand was asked for.
    since: i64,
    /// When it was last drawn with a picture still on its way.
    waited: Cell<i64>,
    /// When, its time being up, it was asked to be drawn once more: a window nobody can see is not drawn, and gets no pictures.
    asked: Option<i64>,
    /// It, once it is drawn whole.
    drawn: RefCell<Option<Picture>>,
    /// The file so far, but while a frame is being pressed into it.
    file: Option<SlideFile>,
    pressing: Option<Work<Result<Pressed, String>>>,
}

/// What pressing a frame came to.
enum Pressed {
    /// The file with it, more to come.
    More(SlideFile),
    /// The last: the file's name, and all of it.
    Whole(String, Vec<u8>),
}

/// What is being written out, if anything.
struct Out(Option<Export>);

impl Held for Out {
    fn make(_: &App) -> Self {
        Out(None)
    }
}

/// Writes it out: a job of the holder's, or slides to be drawn.
pub(super) fn ask(app: &mut App, what: What) {
    let Some(p) = app.held::<Presentations>().and_then(|present| present.open().cloned()) else { return };
    let shown = || (0..).zip(&p.slides).filter(|(_, slide)| !slide.hidden).map(|(i, _)| i).collect::<Vec<i32>>();
    let one = |i: usize| i32::try_from(i).into_iter().collect::<Vec<i32>>();
    let (kind, slides) = match what {
        What::Offline => (Kind::Html, shown()),
        What::Pdf => (Kind::Pdf, shown()),
        What::Pictures => (Kind::Png, shown()),
        What::Picture(i) => (Kind::Png, one(i)),
        What::Thumbnail(i) => (Kind::Thumbnail, one(i)),
        What::Travel => return job(app, |present, app| service::travel(app, present, &p)),
        What::Notes => return job(app, |present, _| service::cues(present)),
        What::Outline(brief) => return job(app, |present, app| service::outline(app, present, brief)),
    };
    let show = app.with(|present: &mut Presentations, _| present.stands.show(&p));
    let frames = kind.frames(&show, &slides);
    if frames.is_empty() {
        app.note("Choose at least one visible slide.");
        return;
    }
    service::wants_art(app, &p);
    let file = Some(SlideFile::new(kind, &p, slides.len()));
    let (drawn, since) = (RefCell::default(), app.time);
    let export = Export {
        kind,
        of: p,
        show,
        frames,
        at: 0,
        since,
        drawn,
        file,
        pressing: None,
        waited: Cell::new(since),
        asked: None,
    };
    app.with(|out: &mut Out, _| out.0 = Some(export));
    app.open_dialog(Exporting);
}

/// Whether something is being written out.
pub(crate) fn under_way(app: &App) -> bool {
    app.held::<Out>().is_some_and(|out| out.0.is_some())
}

/// A job begun, which says what it is at.
pub(super) fn job(app: &mut App, begin: impl FnOnce(&mut Presentations, &App)) {
    app.with(|present: &mut Presentations, app| begin(present, app));
    if app.held::<Presentations>().is_some_and(|present| present.job.is_some()) && !app.dialog_is::<ask::Busy>() {
        app.open_dialog(ask::Busy);
    }
}

/// When one under way gives up on the pictures of the frame at hand.
pub(super) fn wakes(app: &App) -> Option<i64> {
    let export = app.held::<Out>()?.0.as_ref()?;
    // Asked to be drawn again, it waits for that and for no time.
    (export.pressing.is_none() && export.asked.is_none()).then_some(export.since + PATIENCE)
}

/// The one under way taken on: a frame that is drawn pressed, one that was pressed put away and the next asked for. Whether
/// anything drawn changed.
pub(super) fn follow(app: &mut App) -> bool {
    let Some(mut export) = app.with(|out: &mut Out, _| out.0.take()) else { return false };
    let came = export.pressing.as_ref().and_then(Work::next);
    let (mut changed, mut wrong) = (false, None);
    match came {
        None | Some(Came::Over) => {}
        Some(Came::Died(why) | Came::Found(Err(why))) => wrong = Some(why),
        Some(Came::Found(Ok(Pressed::Whole(name, bytes)))) => {
            app.asked.push(Ask::KeepDocument { name, bytes, missing: 0 });
            app.shut::<Exporting>();
            return true;
        }
        Some(Came::Found(Ok(Pressed::More(file)))) => {
            (export.file, export.pressing) = (Some(file), None);
            export.at += 1;
            (export.since, export.asked) = (app.time, None);
            export.waited.set(app.time);
            changed = true;
        }
    }
    if export.pressing.is_none() && wrong.is_none() {
        let drawn = export.drawn.borrow_mut().take();
        if let Some(picture) = drawn {
            wrong = export.press(app, picture).err();
        } else if app.time - export.since >= PATIENCE {
            let why = "Some slide artwork did not load. Check sync or repair the pictures before exporting.";
            match export.asked {
                None => (export.asked, changed) = (Some(app.time), true),
                // Not drawn since: the window is not seen.
                Some(asked) if export.waited.get() < asked => {}
                Some(asked) if export.waited.get() <= asked + SEEN => wrong = Some(why.to_string()),
                // Drawn again after a while out of sight: its pictures have their time again.
                Some(_) => (export.since, export.asked) = (export.waited.get(), None),
            }
        }
    }
    if let Some(why) = wrong {
        let slide = export.frames.get(export.at).map_or(0, |at| at.slide) + 1;
        app.shut::<Exporting>();
        app.open_dialog(ask::Wrong(format!("Slide {slide}. {why}")));
        return true;
    }
    app.with(|out: &mut Out, _| out.0 = Some(export));
    changed
}

impl Export {
    /// The frame at hand pressed into the file, on a thread of its own, and the file ended after the last.
    fn press(&mut self, app: &App, picture: Picture) -> Result<(), String> {
        let Some(mut file) = self.file.take() else { return Ok(()) };
        let (at, of, size) = (self.frames[self.at], Arc::clone(&self.of), self.kind.size());
        let last = self.at + 1 == self.frames.len();
        let press = move || {
            let mut surface = skia_safe::surfaces::raster_n32_premul(size).ok_or("There is no room to draw it.")?;
            surface.canvas().draw_picture(&picture, None, None);
            file.add(at, &of, &surface.image_snapshot())?;
            Ok(if last { Pressed::Whole(file.file_name(), file.finish()?) } else { Pressed::More(file) })
        };
        self.pressing = Some(Work::begin("present: export", app.waker.clone(), move |_, tell| tell.say(press()))?);
        Ok(())
    }
}

/// How far it is, over the page.
struct Exporting;

impl Dialog for Exporting {
    fn title(&self, app: &App) -> String {
        let kind = app.held::<Out>().and_then(|out| Some(out.0.as_ref()?.kind));
        match kind {
            Some(Kind::Pdf) => "Writing the PDF",
            Some(Kind::Html) => "Saving an offline slideshow",
            _ => "Saving pictures",
        }
        .into()
    }

    fn width(&self) -> f32 {
        408.0
    }

    fn body(&self, kit: &Kit, app: &App, room: i32) -> Option<Node> {
        let export = app.held::<Out>()?.0.as_ref()?;
        let present = app.held::<Presentations>()?;
        let at = export.frames.get(export.at)?;
        let cards = Cards::new(kit, app, present, Place::Out, &export.of);
        let picture = stand::finished(&cards, &export.of, &export.show, *at, export.kind.size())?;
        let mut lines = Vec::new();
        let small = (room, stand::high(room));
        lines.push(marks::edged(kit, stand::shrunk(&picture, export.kind.size(), small), small, false));
        // From its cards' originals, as sharp as it is large; from what there is only once it has waited in sight.
        let whole = !cards.sharpens.get() || export.asked.is_some_and(|asked| app.time <= asked + SEEN);
        if export.pressing.is_none() && !cards.waiting.get() && whole {
            *export.drawn.borrow_mut() = Some(picture);
        } else {
            export.waited.set(app.time);
        }
        let what = if export.kind == Kind::Html { "Frame" } else { "Slide" };
        lines.push(kit.working(what, Some(&format!("{} of {}", export.at + 1, export.frames.len()))));
        lines.push(kit.words("The audience copy leaves out notes and the camera feed.", false, true));
        Some(Node::column(kit.px(10.0), Bias::START, lines).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Stop", ActionStyle::default()).pressing(Press::new(STOP))]
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|out: &mut Out, _| out.0 = None);
    }

    fn chose(&mut self, app: &mut App, _name: &str) -> After {
        self.put_away(app);
        After::Closes
    }
}
