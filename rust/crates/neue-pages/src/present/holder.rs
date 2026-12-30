//! Present for as long as the app is open (`Presentations.kt`): the presentations of `present/`, their pictures, and the one
//! open in the editor with its undo, its selection and the slide in view. The page, the show and an export change the same
//! thing.
//!
//! An edit is written a moment after the last of them, on a thread of its own, and at once when the page is left or the app
//! closes. A write that fails is said and tried again at the next: what is on the screen is never let go of.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use neue_core::kotlin::random::Random;
use neue_core::present::edit::edit_history::EditHistory;
use neue_core::present::edit::editor_edits::{self, SlidePicks};
use neue_core::present::edit::slide_zoom::{self, SlideZoom};
use neue_core::present::edit::snap::Guide;
use neue_core::present::present_codec;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::slide_layouts::present_ids;
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::Box;
use neue_core::present::themes;
use neue_store::backup::Backup;
use skia_safe::{Data, Image};

use super::files::{Files, LARGEST, Read, media_name, valid_media};
use super::paint::faces::SlideFaces;
use super::pictures::{SHELF, SlidePictures};
use super::service::Made;
use super::show::Playing;
use super::stand::Stands;
use crate::faces;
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
    /// The folder, as the read of this number found it.
    Read(u64, Read),
    /// A write of a presentation, by its turn.
    Wrote(i64, Result<(), String>),
    /// The presentation of this name taken away, or why it is still there.
    Removed(String, Result<(), String>),
    /// A picture added: decoded, none when it cannot be, and whether its file was written.
    Kept(String, Option<Image>, Result<(), String>),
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

/// A thread under way.
struct Busy {
    work: Work<Done>,
    /// Whether something would be lost were the app to end before it does.
    keeps: bool,
}

/// What the page is to ask the person next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Asks {
    /// What a new deck profile is to be.
    New,
    /// How Ai is to build the slides.
    Build,
    /// What Ai is to make them look like.
    Restyle,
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
    /// Whether an answer goes on while there is a look to go back to.
    pub(crate) restyling: bool,
    /// What the page is to ask next (`creating`, `briefing`, `restyling`).
    pub(crate) asks: Option<Asks>,
    /// Whether the profile being made is to be filled in by Ai: asked once it is open.
    pub(crate) then_built: bool,
    /// What the job under way is called.
    pub job: Option<&'static str>,
    /// What came of the last one, for the page to take.
    pub made: Option<Result<Made, String>>,
    /// Why the last write failed, while it has not been made good.
    pub save_problem: Option<String>,
    jobs: u64,
    /// One was written or taken away since sync was last told ([`told_sync`]).
    moved: bool,
    turn: i64,
    pending: Vec<Pending>,
    /// What threads are at.
    busy: Vec<Busy>,
    /// How many times the folder has been read.
    reads: u64,
    /// Those deleted: once it is gone from the folder, the last read that may still have seen it.
    deleted: HashMap<String, Option<u64>>,
    /// Those written here, as they were last, each with the last read that may not have seen it.
    written: HashMap<String, (u64, Arc<Presentation>)>,
    /// The last read that was taken.
    taken: u64,
    /// A backup is being put back ([`holds`]).
    held: bool,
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
        let held = crate::backups::restoring(app);
        Presentations { held, ..Presentations::new(Files::new(app.folder.clone()), app.waker.clone()) }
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
            restyling: false,
            asks: None,
            then_built: false,
            job: None,
            made: None,
            save_problem: None,
            jobs: 0,
            moved: false,
            turn: 0,
            pending: Vec::new(),
            reads: 0,
            deleted: HashMap::new(),
            written: HashMap::new(),
            taken: 0,
            held: false,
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
        self.begun(name, false, does);
    }

    /// The same for what the app may not end before.
    fn keep(&mut self, name: &str, does: impl FnOnce() -> Done + Send + 'static) {
        self.begun(name, true, does);
    }

    fn begun(&mut self, name: &str, keeps: bool, does: impl FnOnce() -> Done + Send + 'static) {
        match Work::begin(name, self.waker.clone(), move |_, tell| tell.say(does())) {
            Ok(work) => self.busy.push(Busy { work, keeps }),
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
        self.then_built = false;
    }

    // ---- the library

    /// `load()`: the folder read, away from the window.
    pub fn load(&mut self) {
        self.reads += 1;
        let (files, number) = (self.files.clone(), self.reads);
        self.begin("present: read", move || Done::Read(number, files.read_all()));
    }

    /// `ensureLoaded()`: the folder read now, for whoever cannot wait for it.
    pub fn ensure_loaded(&mut self) {
        if !self.loaded {
            self.reads += 1;
            let read = self.files.read_all();
            self.took(self.reads, read);
        }
    }

    /// What was read put with what is here: an edit not written yet stands over the file it will become, and the presentation in
    /// the editor follows a file that is newer than it. No Undo then: it would bring back what was there before.
    ///
    /// What was deleted since the read of this `number` began is left out: it saw the file before it went.
    /// One begun before another that is here already is let go of.
    fn took(&mut self, number: u64, read: Read) {
        if number < self.taken {
            return;
        }
        self.taken = number;
        self.library = read.library;
        let deleted = &self.deleted;
        self.library.retain(|p| !deleted.get(&p.id).is_some_and(|gone| gone.is_none_or(|after| number <= after)));
        for p in &self.library {
            // It came back since, from another device: it is one like any other again.
            if self.deleted.remove(&p.id).is_some() {
                self.files.recall(&p.id);
            }
        }
        self.unread = read.unread;
        self.loaded = true;
        // The words and their pictures may come on different days: what was not here before may be now.
        self.without.clear();
        // What was written while it was read is as it was written: an older copy left in the list would be opened from there, and
        // its next edit written over the newer.
        let since = self.written.values().filter(|(after, _)| number <= *after).map(|(_, mine)| Arc::clone(mine));
        for mine in since.collect::<Vec<_>>() {
            if !self.library.iter().any(|p| p.id == mine.id && p.updated_at > mine.updated_at) {
                self.library.retain(|p| p.id != mine.id);
                self.library.insert(0, mine);
            }
        }
        for mine in self.pending.iter().map(|pending| Arc::clone(&pending.of)) {
            self.library.retain(|p| p.id != mine.id);
            self.library.insert(0, mine);
        }
        let Some(open) = &self.open else { return };
        let fresh = self.library.iter().find(|p| p.id == open.id && p.updated_at > open.updated_at).cloned();
        if let Some(fresh) = fresh.filter(|fresh| self.pending.iter().all(|p| p.of.id != fresh.id)) {
            self.follows(fresh);
        }
    }

    /// `follows(fresh)`: in the editor, in place of what it was made of.
    fn follows(&mut self, fresh: Arc<Presentation>) {
        self.history.clear();
        if self.slide_id.as_deref().is_none_or(|id| fresh.slide(id).is_none()) {
            self.slide_id = fresh.slides.first().map(|slide| slide.id.clone());
        }
        self.selection.clear();
        self.writing = None;
        self.open = Some(fresh);
    }

    /// `cameElsewhere(id, text)`: the presentation `id` as another device saved it, about to be put in its file: in the editor from now
    /// on where it is open there. A sync goes on for a while after, and an edit made meanwhile was written over it. False while an
    /// edit made here is not written yet.
    pub(crate) fn came_elsewhere(&mut self, id: &str, text: &str) -> bool {
        if self.pending.iter().any(|pending| pending.of.id == id) {
            return false;
        }
        let here = self.open.as_ref().is_some_and(|open| open.id == id);
        let Some(fresh) = present_codec::decode(Some(text)).filter(|p| p.id == id).map(Arc::new) else { return !here };
        // What was written here before is no longer the newest of it.
        self.written.remove(id);
        for p in self.library.iter_mut().filter(|p| p.id == id) {
            *p = Arc::clone(&fresh);
        }
        if here {
            self.follows(fresh);
        }
        true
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
        self.pending.retain(|pending| pending.of.id != id);
        self.written.remove(id);
        self.saved();
        self.library.retain(|p| p.id != id);
        if self.open.as_ref().is_some_and(|open| open.id == id) {
            self.open = None;
        }
        self.files.forget(id);
        let (files, id) = (self.files.clone(), id.to_string());
        self.deleted.insert(id.clone(), None);
        self.keep("present: delete", move || {
            let result = files.remove(&id);
            Done::Removed(id, result)
        });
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
        // Later than what it is made of, though that came from a device whose clock is ahead: the newer of the two is the one kept.
        let was = self.open.as_ref().map_or(0, |open| open.updated_at);
        next.updated_at = now().max(was.saturating_add(1));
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

    /// The talk as Undo would leave it, and as Redo would.
    pub fn beside(&self) -> (Option<Arc<Presentation>>, Option<Arc<Presentation>>) {
        let Some(open) = &self.open else { return (None, None) };
        // Asked of a copy: what is kept is shared, so that is a list of pointers.
        let mut copy = self.history.clone();
        let undone = copy.undo(Arc::clone(open));
        (undone, self.history.clone().redo(Arc::clone(open)))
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
        !self.pending.is_empty()
    }

    fn save(&mut self, p: Arc<Presentation>) {
        self.pending.retain(|pending| pending.of.id != p.id);
        // Another's still waiting (a duplicate made from the library) goes now, not never. One that could not be waits for this
        // one's turn: it is not tried at every move of a drag.
        self.write(|pending| pending.due != Some(i64::MAX));
        self.turn += 1;
        self.pending.push(Pending { of: p, turn: self.turn, due: None, begun: false });
    }

    /// The page is told the time: what waited long enough is written.
    pub fn tick(&mut self, time: i64) {
        for pending in &mut self.pending {
            pending.due.get_or_insert(time + LATER);
        }
        if self.pending.iter().any(|pending| !pending.begun && pending.due.is_some_and(|due| time >= due)) {
            // One that could not be written is tried again beside it.
            self.write(|pending| pending.due.is_some_and(|due| time >= due || due == i64::MAX));
        }
    }

    /// When it next wants the time.
    pub fn wakes(&self) -> Option<i64> {
        if self.held {
            return None;
        }
        let waits = self.pending.iter().filter(|pending| !pending.begun && pending.due != Some(i64::MAX));
        waits.map(|pending| pending.due.unwrap_or(i64::MIN)).min()
    }

    /// `flush()`: the last edit of each written soon, away from the window; one that could not be, tried again.
    pub fn flush(&mut self) {
        self.write(|_| true);
    }

    /// Those that wait and are `ready`, written.
    fn write(&mut self, ready: impl Fn(&Pending) -> bool) {
        if self.held {
            return;
        }
        let mut all = Vec::new();
        for pending in self.pending.iter_mut().filter(|pending| !pending.begun && ready(pending)) {
            pending.begun = true;
            all.push((Arc::clone(&pending.of), pending.turn));
        }
        for (p, turn) in all {
            let files = self.files.clone();
            self.keep("present: write", move || Done::Wrote(turn, files.write(&p, turn)));
        }
    }

    /// `flushNow()`: every last edit, and every picture and delete still on its way, in the folder before this returns: the app
    /// closes. An export or a reading is not waited for.
    pub fn flush_now(&mut self) {
        let all: Vec<_> = self.pending.iter().map(|pending| (Arc::clone(&pending.of), pending.turn)).collect();
        for (p, turn) in all {
            let wrote = self.files.write(&p, turn);
            self.wrote(turn, wrote);
        }
        let (keeps, rest) = std::mem::take(&mut self.busy).into_iter().partition(|busy: &Busy| busy.keeps);
        self.busy = rest;
        for Busy { work, .. } in keeps {
            while let Came::Found(done) = work.wait() {
                self.did(done);
            }
        }
    }

    /// `putBack(p)`: a restore put `p` in its file, and that is what the presentation is from now on, whatever its time. An edit of the
    /// person's that the disk had refused is let go of, or the next write would put it over what came back (B1337): it is the step
    /// Undo goes back to where the presentation is open, and a copy beside it where it is not. What is said of that.
    fn put_back(&mut self, back: Vec<Presentation>) -> String {
        // All of them first: a copy that is saved writes whatever else still waits.
        let mut all = Vec::new();
        for p in back {
            let at = self.pending.iter().position(|pending| pending.of.id == p.id);
            all.push((p, at.map(|at| self.pending.remove(at).of)));
        }
        self.saved();
        all.into_iter().map(|(p, refused)| self.put_one_back(p, refused)).collect()
    }

    /// Those of a backup's `entries` that a restore put back in their files, and that are open here or wait to be written.
    fn came_back<'a>(&mut self, entries: impl Iterator<Item = (&'a str, &'a [u8])>) -> String {
        self.turn += 1;
        let here = |p: &Presentation| {
            self.open.iter().chain(self.pending.iter().map(|pending| &pending.of)).any(|it| it.id == p.id)
        };
        let back = entries.filter_map(|(name, bytes)| self.files.is_back(name, bytes, self.turn));
        let back: Vec<Presentation> = back.filter(here).collect();
        self.put_back(back)
    }

    fn put_one_back(&mut self, p: Presentation, refused: Option<Arc<Presentation>>) -> String {
        let (back, name) = (Arc::new(p), |p: &Presentation| format!("\u{201c}{}\u{201d}", p.name));
        if let Some(it) = self.library.iter_mut().find(|it| it.id == back.id) {
            *it = Arc::clone(&back);
        }
        if let Some(open) = self.open.clone().filter(|open| open.id == back.id) {
            if open != back {
                self.history.push(open, "Restore a backup", None);
                self.history.seal();
                self.open = Some(Arc::clone(&back));
                if self.slide_id.as_deref().is_none_or(|id| back.slide(id).is_none()) {
                    self.turn_to(back.slides.first().map(|slide| slide.id.as_str()));
                }
                self.selection.clear();
                self.writing = None;
            }
            return refused.map_or_else(String::new, |mine| {
                format!(". Your last change to {} had not been saved: Undo in Present brings it back", name(&mine))
            });
        }
        refused.map_or_else(String::new, |mine| {
            let copy = self.duplicate(&mine);
            format!(". Your last change to {} had not been saved, and is kept as {}", name(&mine), name(&copy))
        })
    }

    /// Whether a change to a presentation is not in its file yet.
    pub fn unsaved(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Nothing is said to be unsaved once nothing that failed is left.
    fn saved(&mut self) {
        if !self.pending.iter().any(|pending| pending.due == Some(i64::MAX)) {
            self.save_problem = None;
        }
    }

    fn wrote(&mut self, turn: i64, result: Result<(), String>) -> Option<String> {
        // One edited since is written again, whatever became of this.
        let at = self.pending.iter().position(|pending| pending.turn == turn)?;
        match result {
            Ok(()) => {
                let mine = self.pending.remove(at).of;
                self.written.insert(mine.id.clone(), (self.reads, mine));
                self.saved();
                self.moved = true;
                None
            }
            Err(why) => {
                // Kept, for the next edit or the next flush to try again.
                (self.pending[at].begun, self.pending[at].due) = (false, Some(i64::MAX));
                let said = format!("Presentation could not be saved. {why}");
                // The same is said once.
                let new = self.save_problem.as_ref() != Some(&said);
                self.save_problem = Some(said.clone());
                new.then_some(said)
            }
        }
    }

    /// What the threads have done since: what is to be said of it, and whether anything drawn changed.
    pub fn follow(&mut self) -> (Vec<String>, bool) {
        let (mut said, mut changed) = (Vec::new(), false);
        for Busy { work, keeps } in std::mem::take(&mut self.busy) {
            let mut over = false;
            while let Some(came) = work.next() {
                match came {
                    Came::Found(done) => {
                        // A write that went well changes nothing of what is seen, but in the check ([`follow`]).
                        let problem = self.save_problem.is_some();
                        let quiet = matches!(done, Done::Wrote(_, Ok(())));
                        said.extend(self.did(done));
                        changed |= !quiet || problem != self.save_problem.is_some();
                    }
                    Came::Died(why) => {
                        if keeps {
                            // Whichever write it was is tried again with the next edit.
                            for pending in self.pending.iter_mut().filter(|pending| pending.begun) {
                                (pending.begun, pending.due) = (false, Some(i64::MAX));
                            }
                        } else {
                            self.job = None;
                        }
                        said.push(format!("Something of Present's ended early: {why}"));
                    }
                    Came::Over => {
                        over = true;
                        break;
                    }
                }
            }
            if !over {
                self.busy.push(Busy { work, keeps });
            }
        }
        (said, changed)
    }

    fn did(&mut self, done: Done) -> Option<String> {
        match done {
            Done::Read(number, read) => {
                self.took(number, read);
                None
            }
            Done::Wrote(turn, result) => self.wrote(turn, result),
            Done::Removed(id, Ok(())) => {
                // Whatever is being read now may have seen it.
                self.deleted.insert(id, Some(self.reads));
                self.moved = true;
                None
            }
            Done::Removed(id, Err(why)) => {
                self.deleted.remove(&id);
                self.load();
                Some(format!("Presentation could not be deleted. {why}"))
            }
            Done::Kept(name, picture, result) => {
                self.decoding.remove(&name);
                let Some(picture) = picture else {
                    self.without.insert(name);
                    return Some(UNREADABLE.to_string());
                };
                self.without.remove(&name);
                self.pictures.put(&name, picture);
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

    /// `putMedia(bytes, extension)`: a picture kept for the presentation, what it is called, and how wide and high it is. It is
    /// decoded away from the window, and seen a moment later.
    ///
    /// # Errors
    ///
    /// Bytes that are no picture, one too large to travel with the talk, or a name none may have, in words.
    pub fn put_media(&mut self, bytes: Vec<u8>, extension: &str) -> Result<(String, (i32, i32)), String> {
        if bytes.len() > LARGEST {
            return Err("Use a picture up to 16 MB.".to_string());
        }
        // Its size is read off its first bytes: nothing is decoded for it.
        let size = Image::from_encoded(Data::new_copy(&bytes)).ok_or(UNREADABLE)?.dimensions();
        if !drawable((size.width, size.height)) {
            return Err("Use a picture of at most 8192 pixels per side and 24 megapixels.".to_string());
        }
        let name = media_name(&bytes, extension)?;
        self.decoding.insert(name.clone());
        let (files, kept) = (self.files.clone(), name.clone());
        self.keep("present: picture", move || {
            let picture = decoded(&bytes);
            // What cannot be drawn is not written.
            let result = picture.as_ref().map_or(Ok(()), |_| files.put_media(&kept, &bytes));
            Done::Kept(kept, picture, result)
        });
        Ok((name, (size.width, size.height)))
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

/// What is said of bytes that are no picture.
const UNREADABLE: &str = "That is not a picture Neue can read.";

/// Whether a picture so many pixels wide and high may be drawn, and travel with a talk.
pub fn drawable((wide, high): (i32, i32)) -> bool {
    let side = 1..=8192;
    side.contains(&wide) && side.contains(&high) && i64::from(wide) * i64::from(high) <= 24_000_000
}

/// A picture's pixels, whole.
pub(super) fn decoded(bytes: &[u8]) -> Option<Image> {
    faces::pixels(bytes)
}

/// What Present's threads did, taken in: the window asks when one wakes it. Whether anything drawn changed.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Presentations>().is_none_or(|present| present.busy.is_empty()) {
        return false;
    }
    let ((said, changed), saved) = app.with(|present: &mut Presentations, _| {
        let saving = present.saving();
        (present.follow(), saving && !present.saving())
    });
    let spoke = !said.is_empty();
    for words in said {
        app.note(words);
    }
    told_sync(app);
    // The check of its sources says "Saving here\u{2026}" until then, and no other place does.
    changed || spoke || (saved && app.dialog_open())
}

/// `onSaved`: what was written or taken away is to travel.
fn told_sync(app: &mut App) {
    if app.with(|present: &mut Presentations, _| std::mem::take(&mut present.moved)) {
        crate::sync::present_changed(app);
    }
}

/// A sync begins: the last edits are in their files before it reads them. Whether any was, and why one could not be.
pub(crate) fn settled(app: &mut App) -> (bool, Option<String>) {
    if app.held::<Presentations>().is_none() {
        return (false, None);
    }
    app.with(|present: &mut Presentations, _| {
        present.flush_now();
        let problem = present.save_problem.clone().filter(|_| present.saving());
        (std::mem::take(&mut present.moved), problem)
    })
}

/// The last edits in their files, as another page is about to turn to the presentations; why one could not be.
pub(crate) fn kept_now(app: &mut App) -> Option<String> {
    flushed(app);
    app.held::<Presentations>().filter(|present| present.saving())?.save_problem.clone()
}

/// What stands in the way of a presentation being anywhere else: it is still being saved here, or could not be.
pub(crate) fn unsaved(app: &App) -> Option<&str> {
    let present = app.held::<Presentations>().filter(|present| present.saving())?;
    Some(present.save_problem.as_deref().unwrap_or("Saving here\u{2026}"))
}

/// A sync or a restore put others in the folder.
pub(crate) fn came(app: &mut App) {
    if app.held::<Presentations>().is_some_and(|present| present.loaded) {
        app.with(|present: &mut Presentations, _| present.load());
    }
}

/// The presentations a restore put back out of `backup` taken for what they are ([`Presentations::put_back`]), before anything that waits
/// is written. What is said of it.
pub(crate) fn restored(app: &mut App, backup: &Backup) -> String {
    if app.held::<Presentations>().is_none() {
        return String::new();
    }
    app.with(|present: &mut Presentations, _| present.came_back(backup.entries()))
}

/// Whether a backup is being put back: until it is, no edit is written, one the disk refused before least of all, or it could land on
/// what was just put in its place (B1386). An app that ends meanwhile writes them all the same.
pub(crate) fn holds(app: &mut App, on: bool) {
    if app.held::<Presentations>().is_some() {
        app.with(|present: &mut Presentations, _| present.held = on);
    }
}

/// The app ends: the last edit is in its file before this returns.
pub fn closing(app: &mut App) {
    super::takes::closing(app);
    flushed(app);
}

/// The app is out of sight on a phone, and may never be seen again.
pub fn out_of_sight(app: &mut App) {
    super::takes::out_of_sight(app);
    flushed(app);
}

/// `flushPresent()`, and sync told of what was written.
pub(crate) fn flushed(app: &mut App) {
    if app.held::<Presentations>().is_some() {
        app.with(|present: &mut Presentations, _| present.flush_now());
        told_sync(app);
    }
}

#[cfg(test)]
mod tests;
