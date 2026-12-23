//! Present for as long as the app is open (`Presentations.kt`): the presentations of `present/`, their pictures, and the one
//! open in the editor with its undo, its selection and the slide in view. The page, the show and an export change the same
//! thing.
//!
//! An edit is written a moment after the last of them, on a thread of its own, and at once when the page is left or the app
//! closes. A write that fails is said and tried again at the next: what is on the screen is never let go of.

use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

use neue_core::kotlin::random::Random;
use neue_core::present::edit::edit_history::EditHistory;
use neue_core::present::edit::editor_edits::{self, SlidePicks};
use neue_core::present::edit::slide_zoom::{self, SlideZoom};
use neue_core::present::edit::snap::Guide;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::slide_layouts::present_ids;
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes;
use skia_safe::{Data, Image};

use super::files::{Files, Read, media_name, valid_media};
use super::paint::faces::SlideFaces;
use super::pictures::{SHELF, SlidePictures};
use super::service::Made;
use super::show::Playing;
use super::stand::Stands;
use crate::library::now;
use crate::shell::{App, Held, Waker};
use crate::work::{Came, Work};

/// How long after the last edit it is written, in milliseconds: a drag's hundred moves are one write.
const LATER: i64 = 400;
/// How many pictures are decoded at once.
const AT_ONCE: usize = 3;

/// The editor's right panel (`PropsTab`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tab {
    /// The slide.
    #[default]
    Slide,
    /// What is selected on it.
    Element,
    /// Its builds.
    Animate,
    /// What of the deck it is about.
    Deck,
    /// How the whole presentation looks.
    Theme,
}

impl Tab {
    /// In the panel's order.
    pub const ALL: [Tab; 5] = [Tab::Slide, Tab::Element, Tab::Animate, Tab::Deck, Tab::Theme];

    /// Its name.
    pub fn title(self) -> &'static str {
        match self {
            Tab::Slide => "Slide",
            Tab::Element => "Item",
            Tab::Animate => "Builds",
            Tab::Deck => "Deck",
            Tab::Theme => "Theme",
        }
    }
}

/// What a thread did.
enum Done {
    Read(Read),
    /// A write of a presentation, by its turn.
    Wrote(i64, Result<(), String>),
    Removed(Result<(), String>),
    Kept(String, Result<(), String>),
    /// A picture decoded; none when it cannot be.
    Decoded(String, Option<Image>),
    /// The job is over ([`Presentations::job`]).
    Did(u64, Result<Made, String>),
}

/// An edit not written yet.
struct Pending {
    of: Arc<Presentation>,
    turn: i64,
    /// When it is to be, on the page's clock; none until the page has been told the time.
    due: Option<i64>,
    /// Whether a thread is at it.
    begun: bool,
}

/// `Presentations`.
#[allow(clippy::struct_excessive_bools)] // What the editor's hands are at, each read alone.
pub struct Presentations {
    files: Files,
    waker: Waker,
    random: Random,
    /// Every presentation, newest first.
    pub library: Vec<Arc<Presentation>>,
    /// Whether the folder has been read.
    pub loaded: bool,
    /// The files there that this version cannot read.
    pub unread: Vec<String>,
    /// The one in the editor.
    open: Option<Arc<Presentation>>,
    history: EditHistory<Arc<Presentation>>,
    slide_id: Option<String>,
    /// The elements selected on the slide in view.
    pub selection: Vec<String>,
    /// Slides picked in the sorter beside the one in view.
    pub picked: Vec<String>,
    /// The element whose words are being written in place.
    pub writing: Option<String>,
    /// The right panel's tab.
    pub tab: Tab,
    /// What Copy last took: elements, or whole slides.
    pub clipboard: Vec<Element>,
    /// The slides it took.
    pub clipboard_slides: Vec<Slide>,
    /// How large the slide being made is drawn, and where.
    pub zoom: SlideZoom,
    /// The canvas's size as it was last laid out, in pixels.
    pub view: (f32, f32),
    /// The camera on the slide in view is selected.
    pub camera_picked: bool,
    /// The guides while something is moved.
    pub guides: Vec<Guide>,
    /// The box being dragged to pick what it touches.
    pub marquee: Option<Box>,
    /// The sorter was pressed last: Delete takes slides then, never otherwise.
    pub sorter_focused: bool,
    /// A finger's switches: a tap adds to the selection, and a corner keeps the shape.
    pub select_several: bool,
    /// A corner keeps the shape.
    pub keep_shape: bool,
    /// The selection was just duplicated from a menu: the next drag carries the copy.
    pub just_duplicated: bool,
    /// The slide whose section is being named in the sorter.
    pub naming_section: Option<String>,
    /// The show, while there is one.
    pub playing: Option<Playing>,
    /// The slides on the other screen, where there is one, and the presenter's view here.
    pub audience: bool,
    /// The slides in a window of their own for every show, for a program that records one (`PresentOutput.slidesWindow`).
    pub slides_window: bool,
    /// How large the presenter reads the notes, in sp.
    pub notes_size: f32,
    /// As it looked before a restyle.
    pub restyle_before: Option<Arc<Presentation>>,
    /// What the job under way is called.
    pub job: Option<&'static str>,
    /// What came of the last one, for the page to take.
    pub made: Option<Result<Made, String>>,
    /// Why the last write failed, while it has not been made good.
    pub save_problem: Option<String>,
    jobs: u64,
    turn: i64,
    pending: Option<Pending>,
    /// What threads are at.
    busy: Vec<Work<Done>>,
    pictures: SlidePictures,
    /// Slides painted for the page.
    pub stands: Stands,
    faces: SlideFaces,
    wanted: RefCell<Vec<String>>,
    decoding: HashSet<String>,
    /// Pictures that could not be decoded, or are not here yet.
    without: HashSet<String>,
}

impl Held for Presentations {
    fn make(app: &App) -> Self {
        Presentations::new(Files::new(app.folder.clone()), app.waker.clone())
    }
}

impl Presentations {
    /// Nothing open, and nothing read yet.
    pub fn new(files: Files, waker: Waker) -> Self {
        Presentations {
            files,
            waker,
            random: Random::new(now()),
            library: Vec::new(),
            loaded: false,
            unread: Vec::new(),
            open: None,
            history: EditHistory::default(),
            slide_id: None,
            selection: Vec::new(),
            picked: Vec::new(),
            writing: None,
            tab: Tab::Slide,
            clipboard: Vec::new(),
            clipboard_slides: Vec::new(),
            zoom: SlideZoom::FIT,
            view: (0.0, 0.0),
            camera_picked: false,
            guides: Vec::new(),
            marquee: None,
            sorter_focused: false,
            select_several: false,
            keep_shape: false,
            just_duplicated: false,
            naming_section: None,
            playing: None,
            audience: false,
            slides_window: false,
            notes_size: 26.0,
            restyle_before: None,
            job: None,
            made: None,
            save_problem: None,
            jobs: 0,
            turn: 0,
            pending: None,
            busy: Vec::new(),
            pictures: SlidePictures::new(SHELF),
            stands: Stands::default(),
            faces: SlideFaces::embedded(),
            wanted: RefCell::default(),
            decoding: HashSet::new(),
            without: HashSet::new(),
        }
    }

    /// Where its files are.
    pub fn files(&self) -> &Files {
        &self.files
    }

    /// The faces slides are set in.
    pub fn faces(&self) -> &SlideFaces {
        &self.faces
    }

    /// Fresh ids are drawn from it.
    pub fn random(&mut self) -> &mut Random {
        &mut self.random
    }

    /// The presentation in the editor.
    pub fn open(&self) -> Option<&Arc<Presentation>> {
        self.open.as_ref()
    }

    /// The slide in view: the one last turned to, else the first.
    pub fn slide(&self) -> Option<&Slide> {
        let open = self.open.as_ref()?;
        self.slide_id.as_deref().and_then(|id| open.slide(id)).or_else(|| open.slides.first())
    }

    /// Its place among them.
    pub fn slide_index(&self) -> usize {
        let id = self.slide().map(|slide| slide.id.as_str());
        id.and_then(|id| self.open.as_ref()?.index_of(id)).unwrap_or(0)
    }

    /// Turns to another slide, which lets go of the camera picked on this one.
    pub fn turn_to(&mut self, id: Option<&str>) {
        if id != self.slide_id.as_deref() {
            self.camera_picked = false;
        }
        self.slide_id = id.map(str::to_string);
    }

    /// The slides picked in the sorter, the one in view with them, in the show's order.
    pub fn picked_slides(&self) -> Vec<String> {
        let (Some(open), Some(slide)) = (&self.open, self.slide()) else { return Vec::new() };
        let order: Vec<String> = open.slides.iter().map(|slide| slide.id.clone()).collect();
        SlidePicks { current: slide.id.clone(), picked: self.picked.clone() }.all(&order)
    }

    /// `groupOf(id)`: what a press on an element selects, which is its whole group.
    pub fn group_of(&self, id: &str) -> Vec<String> {
        let group = self.slide().and_then(|slide| Some((slide, slide.element(id)?.group.as_ref()?)));
        let Some((slide, group)) = group else { return vec![id.to_string()] };
        slide.elements.iter().filter(|e| e.group.as_ref() == Some(group)).map(|e| e.id.clone()).collect()
    }

    fn begin(&mut self, name: &str, does: impl FnOnce() -> Done + Send + 'static) {
        match Work::begin(name, self.waker.clone(), move |_, tell| tell.say(does())) {
            Ok(work) => self.busy.push(work),
            Err(why) => self.save_problem = Some(why),
        }
    }

    /// A job done away from the window, called `title` while it is at it. One at a time: another asked for meanwhile is not begun.
    pub fn job(&mut self, title: &'static str, does: impl FnOnce() -> Result<Made, String> + Send + 'static) {
        if self.job.is_none() {
            self.job = Some(title);
            self.jobs += 1;
            let turn = self.jobs;
            self.begin("present: job", move || Done::Did(turn, does()));
        }
    }

    /// The job is given up: what comes of it is let go of.
    pub fn give_up(&mut self) {
        self.job = None;
    }

    // ---- the library

    /// `load()`: the folder read, away from the window.
    pub fn load(&mut self) {
        let files = self.files.clone();
        self.begin("present: read", move || Done::Read(files.read_all()));
    }

    /// `ensureLoaded()`: the folder read now, for whoever cannot wait for it.
    pub fn ensure_loaded(&mut self) {
        if !self.loaded {
            let read = self.files.read_all();
            self.took(read);
        }
    }

    /// What was read put with what is here: an edit not written yet stands over the file it will become, and the presentation in
    /// the editor follows a file that is newer than it. No Undo then: it would bring back what was there before.
    fn took(&mut self, read: Read) {
        self.library = read.library;
        self.unread = read.unread;
        self.loaded = true;
        // The words and their pictures may come on different days: what was not here before may be now.
        self.without.clear();
        if let Some(pending) = &self.pending {
            let mine = Arc::clone(&pending.of);
            self.library.retain(|p| p.id != mine.id);
            self.library.insert(0, mine);
        }
        let Some(open) = &self.open else { return };
        let fresh = self.library.iter().find(|p| p.id == open.id && p.updated_at > open.updated_at).cloned();
        if let Some(fresh) = fresh.filter(|fresh| self.pending.as_ref().is_none_or(|p| p.of.id != fresh.id)) {
            self.history.clear();
            if self.slide_id.as_deref().is_none_or(|id| fresh.slide(id).is_none()) {
                self.slide_id = fresh.slides.first().map(|slide| slide.id.clone());
            }
            self.selection.clear();
            self.writing = None;
            self.open = Some(fresh);
        }
    }

    /// `newId()`.
    pub fn new_id(&mut self) -> String {
        present_ids::next("p", &mut self.random)
    }

    /// `create(p)`: put in the library, and opened.
    pub fn create(&mut self, p: Presentation) {
        let p = Arc::new(p);
        self.shelve(&p);
        self.open_it(&p);
        self.save(p);
    }

    /// First in the library, in place of the one it was.
    fn shelve(&mut self, p: &Arc<Presentation>) {
        self.library.retain(|it| it.id != p.id);
        self.library.insert(0, Arc::clone(p));
    }

    /// `openIt(p)`: in the editor, at its first slide.
    pub fn open_it(&mut self, p: &Arc<Presentation>) {
        self.open = Some(Arc::clone(p));
        self.history.clear();
        self.turn_to(p.slides.first().map(|slide| slide.id.as_str()));
        self.selection.clear();
        self.picked.clear();
        self.writing = None;
        self.camera_picked = false;
        self.sorter_focused = false;
        self.naming_section = None;
        self.zoom = SlideZoom::FIT;
    }

    /// `close()`: back to the library.
    pub fn close(&mut self) {
        self.flush();
        self.open = None;
        self.selection.clear();
        self.writing = None;
        self.camera_picked = false;
    }

    /// `delete(p)`: gone from the library and, with every write of it still on its way, from the folder.
    pub fn delete(&mut self, id: &str) {
        if self.pending.as_ref().is_some_and(|pending| pending.of.id == id) {
            self.pending = None;
        }
        self.library.retain(|p| p.id != id);
        if self.open.as_ref().is_some_and(|open| open.id == id) {
            self.open = None;
        }
        self.files.forget(id);
        let (files, id) = (self.files.clone(), id.to_string());
        self.begin("present: delete", move || Done::Removed(files.remove(&id)));
    }

    /// `duplicate(p)`: a copy of its own, in the library.
    pub fn duplicate(&mut self, p: &Presentation) -> Arc<Presentation> {
        let at = now();
        let copy = Presentation {
            id: self.new_id(),
            name: format!("{} (copy)", p.name),
            created_at: at,
            updated_at: at,
            ..p.clone()
        };
        let copy = Arc::new(copy);
        self.library.insert(0, Arc::clone(&copy));
        self.save(Arc::clone(&copy));
        self.flush();
        copy
    }

    // ---- the one open

    /// `commit(next, label, coalesce)`: `next` made the one open, the one before it kept for Undo. Edits that share a key, one
    /// drag or one stretch of typing, are one step.
    pub fn commit(&mut self, next: Presentation, label: &str, coalesce: Option<&str>) {
        let Some(before) = self.open.clone().filter(|before| **before != next) else { return };
        self.history.push(before, label, coalesce);
        self.put(next);
    }

    /// The open one changed by `change`, as [`Presentations::commit`] does. Nothing when none is open.
    pub fn edit(
        &mut self,
        label: &str,
        coalesce: Option<&str>,
        change: impl FnOnce(Presentation, &mut Random) -> Presentation,
    ) {
        let Some(open) = self.open.as_deref().cloned() else { return };
        let next = change(open, &mut self.random);
        self.commit(next, label, coalesce);
    }

    /// The drag let go: what comes after it is a step of its own.
    pub fn seal(&mut self) {
        self.history.seal();
    }

    fn put(&mut self, next: Presentation) {
        // A camera put on a slide by an older build's paste becomes the slide's own.
        let mut next = slide_camera::fold(next);
        next.updated_at = now();
        let next = Arc::new(next);
        self.shelve(&next);
        if self.slide_id.as_deref().is_some_and(|id| next.slide(id).is_none()) {
            let first = next.slides.first().map(|slide| slide.id.clone());
            self.turn_to(first.as_deref());
        }
        let shown = self.slide_id.as_deref().and_then(|id| next.slide(id));
        self.selection.retain(|id| shown.is_some_and(|slide| slide.element(id).is_some()));
        self.open = Some(Arc::clone(&next));
        self.save(next);
    }

    /// Undo; whether there was anything to.
    pub fn undo(&mut self) -> bool {
        let back = self.open.clone().and_then(|open| self.history.undo(open));
        back.map(|before| self.put(Arc::unwrap_or_clone(before))).is_some()
    }

    /// Redo; whether there was anything to.
    pub fn redo(&mut self) -> bool {
        let on = self.open.clone().and_then(|open| self.history.redo(open));
        on.map(|after| self.put(Arc::unwrap_or_clone(after))).is_some()
    }

    /// What Undo and Redo would do, in words; none where there is nothing to.
    pub fn steps(&self) -> (Option<&str>, Option<&str>) {
        (self.history.undo_label(), self.history.redo_label())
    }

    /// `rename(name)`.
    pub fn rename(&mut self, name: &str) {
        if !neue_core::kotlin::is_blank(name) {
            self.edit("Rename", Some("rename"), |p, _| Presentation { name: name.to_string(), ..p });
        }
    }

    /// `applyTheme(id)`: the look set by hand, one step of Undo.
    pub fn apply_theme(&mut self, id: &str) {
        let label = format!("Style: {}", themes::of(id).name);
        self.edit(&label, None, |p, _| Presentation { theme: id.to_string(), theme_override: None, ..p });
        self.seal();
    }

    /// `undoRestyle()`: the look put back as it was, and only the look: what was made since stays.
    pub fn undo_restyle(&mut self) {
        let Some(before) = self.restyle_before.take() else { return };
        if self.open.as_ref().is_some_and(|open| open.id == before.id) {
            self.edit("Undo restyle", None, |p, _| editor_edits::restore_look(&p, &before));
            self.seal();
        }
    }

    /// `zoomBy(factor)`: round the middle of the canvas, or the whole slide again.
    pub fn zoom_by(&mut self, factor: Option<f32>) {
        let (w, h) = self.view;
        self.zoom = match factor.filter(|_| w > 0.0) {
            Some(factor) => self.zoom.zoom_around(factor, (w / 2.0, h / 2.0), (w, h)),
            None => SlideZoom::FIT,
        };
    }

    /// A step of the keys' zoom, in or out.
    pub fn zoom_step(&mut self, closer: bool) {
        self.zoom_by(Some(if closer { slide_zoom::STEP } else { 1.0 / slide_zoom::STEP }));
    }

    // ---- what is written

    /// Whether an edit has yet to reach its file.
    pub fn saving(&self) -> bool {
        self.pending.is_some()
    }

    fn save(&mut self, p: Arc<Presentation>) {
        // Another's still waiting (a duplicate made from the library) goes now, not never.
        if self.pending.as_ref().is_some_and(|pending| pending.of.id != p.id) {
            self.flush();
        }
        self.turn += 1;
        self.pending = Some(Pending { of: p, turn: self.turn, due: None, begun: false });
    }

    /// The page is told the time: what waited long enough is written.
    pub fn tick(&mut self, time: i64) {
        let Some(pending) = self.pending.as_mut().filter(|pending| !pending.begun) else { return };
        match pending.due {
            None => pending.due = Some(time + LATER),
            Some(due) if time >= due => self.flush(),
            Some(_) => {}
        }
    }

    /// When it next wants the time.
    pub fn wakes(&self) -> Option<i64> {
        self.pending.as_ref().filter(|pending| !pending.begun).map(|pending| pending.due.unwrap_or(i64::MIN))
    }

    /// `flush()`: the last edit written soon, away from the window.
    pub fn flush(&mut self) {
        let Some(pending) = self.pending.as_mut().filter(|pending| !pending.begun) else { return };
        pending.begun = true;
        let (files, p, turn) = (self.files.clone(), Arc::clone(&pending.of), pending.turn);
        self.begin("present: write", move || Done::Wrote(turn, files.write(&p, turn)));
    }

    /// `flushNow()`: the last edit, and whatever threads are still at, in the folder before this returns: the app closes.
    pub fn flush_now(&mut self) {
        if let Some(pending) = &self.pending {
            let (p, turn) = (Arc::clone(&pending.of), pending.turn);
            let wrote = self.files.write(&p, turn);
            self.wrote(turn, wrote);
        }
        while !self.busy.is_empty() {
            self.follow();
            std::thread::yield_now();
        }
    }

    fn wrote(&mut self, turn: i64, result: Result<(), String>) -> Option<String> {
        let mine = self.pending.as_ref().is_some_and(|pending| pending.turn == turn);
        match result {
            Ok(()) if mine => {
                self.pending = None;
                self.save_problem = None;
                None
            }
            Err(why) if mine => {
                // Kept, for the next edit or the next flush to try again.
                self.pending = self.pending.take().map(|p| Pending { begun: false, due: Some(i64::MAX), ..p });
                let said = format!("Presentation could not be saved. {why}");
                self.save_problem = Some(said.clone());
                Some(said)
            }
            _ => None,
        }
    }

    /// What the threads have done since: what is to be said of it, and whether anything drawn changed.
    pub fn follow(&mut self) -> (Vec<String>, bool) {
        let (mut said, mut changed) = (Vec::new(), false);
        for work in std::mem::take(&mut self.busy) {
            let mut over = false;
            while let Some(came) = work.next() {
                match came {
                    Came::Found(done) => {
                        // A write that went well changes nothing of what is seen.
                        let problem = self.save_problem.is_some();
                        let quiet = matches!(done, Done::Wrote(_, Ok(())));
                        said.extend(self.did(done));
                        changed |= !quiet || problem != self.save_problem.is_some();
                    }
                    Came::Died(why) => {
                        self.job = None;
                        said.push(format!("Something of Present's ended early: {why}"));
                    }
                    Came::Over => {
                        over = true;
                        break;
                    }
                }
            }
            if !over {
                self.busy.push(work);
            }
        }
        (said, changed)
    }

    fn did(&mut self, done: Done) -> Option<String> {
        match done {
            Done::Read(read) => {
                self.took(read);
                None
            }
            Done::Wrote(turn, result) => self.wrote(turn, result),
            Done::Removed(result) => result.err().map(|why| {
                self.load();
                format!("Presentation could not be deleted. {why}")
            }),
            Done::Kept(name, result) => {
                self.without.remove(&name);
                result.err().map(|why| format!("The picture could not be kept. {why}"))
            }
            Done::Did(turn, made) => {
                // One given up may end after the next began.
                if turn == self.jobs && self.job.take().is_some() {
                    self.made = Some(made);
                }
                None
            }
            Done::Decoded(name, picture) => {
                self.decoding.remove(&name);
                match picture {
                    Some(picture) => self.pictures.put(&name, picture),
                    None => {
                        self.without.insert(name);
                    }
                }
                None
            }
        }
    }

    // ---- the pictures

    /// `putMedia(bytes, extension)`: a picture kept for the presentation, and what it is called. It is seen at once.
    ///
    /// # Errors
    ///
    /// Bytes that are no picture, or a name none may have.
    pub fn put_media(&mut self, bytes: Vec<u8>, extension: &str) -> Result<String, String> {
        let name = media_name(&bytes, extension)?;
        let picture = decoded(&bytes).ok_or("That is not a picture Neue can read.")?;
        self.pictures.put(&name, picture);
        let (files, kept) = (self.files.clone(), name.clone());
        self.begin("present: picture", move || {
            let result = files.put_media(&kept, &bytes);
            Done::Kept(kept, result)
        });
        Ok(name)
    }

    /// `bitmap(name)`: a picture, decoded; none while it is on its way, which it is from now on.
    pub fn picture(&self, name: &str) -> Option<Image> {
        if !valid_media(name) {
            return None;
        }
        let here = self.pictures.get(name);
        if here.is_none() && !self.without.contains(name) && !self.decoding.contains(name) {
            let mut wanted = self.wanted.borrow_mut();
            if !wanted.iter().any(|it| it == name) {
                wanted.push(name.to_string());
            }
        }
        here
    }

    /// Whether every one of `names` is decoded, or never will be.
    pub fn settled<'n>(&self, names: impl IntoIterator<Item = &'n str>) -> bool {
        let done = |name: &str| self.pictures.get(name).is_some() || self.without.contains(name) || !valid_media(name);
        names.into_iter().all(done)
    }

    /// After a frame: the pictures it wanted and has not got are fetched, a few at once.
    pub fn fetch(&mut self) {
        self.pictures.frame();
        let mut wanted = std::mem::take(&mut *self.wanted.borrow_mut());
        while self.decoding.len() < AT_ONCE && !wanted.is_empty() {
            let name = wanted.remove(0);
            if self.decoding.insert(name.clone()) {
                let files = self.files.clone();
                self.begin("present: decode", move || {
                    let picture = files.media(&name).as_deref().and_then(decoded);
                    Done::Decoded(name, picture)
                });
            }
        }
        // The rest are asked for again as they are drawn again, which the last to come sees to.
    }
}

/// A picture's pixels, whole.
fn decoded(bytes: &[u8]) -> Option<Image> {
    Image::from_encoded(Data::new_copy(bytes))?.make_raster_image(None, None)
}

/// What Present's threads did, taken in: the window asks when one wakes it. Whether anything drawn changed.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Presentations>().is_none_or(|present| present.busy.is_empty()) {
        return false;
    }
    let (said, changed) = app.with(|present: &mut Presentations, _| present.follow());
    let spoke = !said.is_empty();
    for words in said {
        app.note(words);
    }
    changed || spoke
}

/// The app ends: the last edit is in its file before this returns.
pub fn closing(app: &mut App) {
    if app.held::<Presentations>().is_some() {
        app.with(|present: &mut Presentations, _| present.flush_now());
    }
}

#[cfg(test)]
mod tests;
