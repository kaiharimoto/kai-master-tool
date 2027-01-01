//! Present's takes (`TakeLibrary.kt`, `Recording.kt`): the takes of a presentation, the one being recorded, and the camera open
//! for whoever shows it.
//!
//! While a take records nothing is drawn for its video: the presenter's every move is written down on the take's own clock, and
//! the camera and the microphone write their files beside it. The slow parts, a device opened, a file closed, are on threads,
//! and what comes of them is taken in with the window's own ticks ([`follow`]).
//!
//! No camera or microphone is opened but by the person: for a take, for the show whose camera they turned on, or for the dialog
//! that chooses them. Each is let go of when the last who wanted it is done.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;

use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::{Take, TakeEvent};
use neue_core::present::record::take_clock::TakeClock;
use neue_core::present::record::take_log::{PresenterView, TakeLog};
use neue_core::present::record::{chapters, encoder_pick, take_paths};
use neue_core::stored::generated::RecordPrefs;
use neue_kit::tokens::tokens;
use neue_takes::camera::{Camera, Moment, Woken};
use neue_takes::capture::Capture;
use neue_takes::microphone::Microphone;
use neue_takes::store::{Room, Store};

use skia_safe::{Data, Image};

use super::holder::Presentations;
use super::render::{self, Given, Order, Progress, Props, Told};
use super::show::{Blank, Playing};
use crate::art_library;
use crate::awake_clock::AwakeClock;
use crate::library::now;
use crate::menus::Ask;
use crate::shell::{App, Held, Note};
use crate::sound::Sound;
use crate::work::{Came, Work};

/// A take shorter than this is a slip of the key (`MIN_TAKE_MS`).
const LEAST_MS: i64 = 1_000;
/// How often the take so far is written down, so that one the app ended on is kept up to then.
const SAVES_MS: i64 = 5_000;
/// How long the app may be out of sight before a take is over and the devices are let go of. Android stops an app and starts it again within a few milliseconds
/// as its camera opens on a screen that stands the other way (a tablet held upright), and nobody has gone anywhere.
const LEAVES_MS: i64 = 500;
/// How long a microphone is given to open before a take begins without it.
const OPENS_MS: u128 = 3_000;
/// A take is not begun with less room than this on the disk, some minutes of a camera, and ends when there is less than
/// [`LAST_ROOM`]: a full disk loses more than a take.
const ROOM: u64 = 500_000_000;
const LAST_ROOM: u64 = 150_000_000;
/// The note that another app has the microphone stands until it has not: longer than any take.
const TAKEN_MS: i64 = 86_400_000;

/// Milliseconds on a steady clock: the devices' threads and the window read the same one.
pub type Steady = Arc<dyn Fn() -> i64 + Send + Sync>;

/// `Recording.Phase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Counting in; when it is to begin, on the window's clock, once its folder and its microphone are ready.
    Counting(Option<i64>),
    /// It records.
    Recording,
    /// It waits to be carried on.
    Paused,
}

/// `Recording`: a take being recorded.
pub struct Recording {
    /// What is presented, as it is in the take.
    pub of: Arc<Presentation>,
    /// Its id, and its folder's name.
    pub id: String,
    /// `Take 3`, once the folder is read.
    pub name: String,
    /// What it is at.
    pub phase: Phase,
    /// Chapters marked so far.
    pub marks: usize,
    /// Whether its sound is recorded, and whether the camera is.
    pub sound: bool,
    /// The camera.
    pub pictures: bool,
    started_at: i64,
    count_in: i32,
    fps: i32,
    clock: Arc<Mutex<TakeClock>>,
    /// What the machine slept through is not the take's.
    awake: Arc<AwakeClock>,
    log: TakeLog,
    microphone: Option<Microphone>,
    begins: Option<Work<Result<Begun, String>>>,
    /// When, on its own clock, it was last written down.
    saved: i64,
    /// Whether its folder is made and its microphone open, or known not to be.
    ready: bool,
    /// Why it has no sound, until that is said.
    silent: Option<String>,
    /// What of it was last drawn.
    drawn: Drawn,
}

/// What the bar says of a take that changes by itself: the seconds left of the count-in, the seconds it has, why its sound and
/// its camera stopped, whether another app has the microphone, and whether the person muted it.
type Drawn = (Option<i32>, i64, Option<String>, Option<String>, bool, bool);

/// A take's folder made.
struct Begun {
    name: String,
    microphone: Option<Microphone>,
    /// Why there is none, where one was wanted.
    silent: Option<String>,
}

/// What a take's folder holds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Files {
    /// The room it takes, in bytes.
    pub size: u64,
    /// Its video, while there is one.
    pub video: Option<String>,
}

impl Files {
    fn of(store: &Store, take: &Take) -> Self {
        Files { size: store.size(take), video: store.video(take) }
    }
}

/// What a thread did.
enum Done {
    /// The takes of a presentation, read.
    Read(String, Vec<(Take, Files)>),
    /// Those the app ended on while they recorded, each with what it is a take of.
    CutOff(Vec<(Take, String)>),
    /// A take kept, or not and why: its last word, once its files are closed.
    Kept(Result<Box<(Take, Files)>, String>, bool),
    /// What a take's folder holds now.
    Measured(String, Files),
    /// Words to be put on the clipboard, and what is said then.
    Copied(String, &'static str),
    /// Something that failed, in words.
    Failed(String),
    /// The room left, asked while a take records.
    Room(u64),
}

type Opening = Work<Result<Camera, String>>;

/// A device wanted.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
enum Wish {
    /// None is.
    #[default]
    None,
    /// The system's own.
    Own,
    /// The one of this name.
    Named(String),
}

impl Wish {
    /// What the settings call it, where one is wanted at all.
    fn of(name: Option<&String>, wanted: bool) -> Self {
        if wanted { name.map_or(Wish::Own, |name| Wish::Named(name.clone())) } else { Wish::None }
    }
}

/// The camera and the microphone being chosen (`RecordDevices`): what there is, and the one of each that is open to be seen and
/// heard, for as long as whoever shows them holds what [`choose_devices`] gave.
#[derive(Default)]
pub struct Devices {
    /// The cameras there are; none until they are found.
    pub cameras: Option<Result<Vec<String>, String>>,
    /// The microphones.
    pub microphones: Option<Vec<String>>,
    /// The one that is heard.
    pub ear: Option<Microphone>,
    /// Why none is.
    pub ear_problem: Option<String>,
    opening: Option<Work<Result<Microphone, String>>>,
    /// Both looked for.
    lists: Vec<Work<Listed>>,
    /// The camera and the microphone last asked for, by what the settings call them. One that fails is not asked for again.
    asked: (Wish, Wish),
    /// What was last drawn of them.
    drawn: (u64, Option<i32>),
    held: Weak<()>,
    /// Only their names are asked for: neither is opened to be seen or heard.
    names: bool,
}

/// What there is to choose from.
enum Listed {
    Cameras(Result<Vec<String>, String>),
    Microphones(Vec<String>),
}

impl Devices {
    /// The names that came taken in. Whether any did.
    fn listed(&mut self) -> bool {
        let mut came = false;
        for work in std::mem::take(&mut self.lists) {
            match work.next() {
                None => self.lists.push(work),
                Some(Came::Found(Listed::Cameras(names))) => (self.cameras, came) = (Some(names), true),
                Some(Came::Found(Listed::Microphones(names))) => (self.microphones, came) = (Some(names), true),
                Some(Came::Died(_) | Came::Over) => {}
            }
        }
        came
    }

    /// How loud it is, in hundredths; none until the microphone is open.
    pub fn level(&self) -> Option<i32> {
        self.ear.as_ref().filter(|ear| ear.open()).map(|ear| (ear.level() * 100.0) as i32)
    }
}

/// `RenderTask`: a take's video on its way.
pub struct Rendering {
    /// The take, as it was when it began.
    pub take: Take,
    /// How far it is.
    pub progress: Progress,
    /// The cards it waits for, each with the printing it is shown as.
    wants: Vec<(i32, i32)>,
    /// How many of their pictures are still to come; none before they are looked at.
    lacks: Option<usize>,
    props: Sender<Given>,
    work: Work<Told>,
}

impl Rendering {
    /// One on its way that nothing comes of, `progress` far: a picture of it.
    pub fn standing(app: &App, take: Take, progress: Progress) -> Result<Self, String> {
        let work = Work::begin("a render", app.waker.clone(), |asked, _| {
            while !asked.stopped() {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        })?;
        Ok(Rendering { take, progress, wants: Vec::new(), lacks: None, props: channel().0, work })
    }

    /// Asked to stop; what is waited for on a thread, until nothing of it is written any more.
    fn over(self) -> impl FnOnce() + Send + 'static {
        self.work.stop();
        let work = self.work;
        move || while !matches!(work.wait(), Came::Over | Came::Died(_)) {}
    }
}

impl Rendering {
    /// The cards it waits for given, once all their pictures are here or it is `enough`; those still to come are asked for. Whether
    /// the window is to be drawn, which asks for them.
    fn gives(&mut self, app: &mut App, enough: bool) -> bool {
        let Some(lacked) = self.lacks else { return false };
        if lacked == usize::MAX {
            art_library::asks(app, &self.wants);
        }
        let worn: HashMap<i32, i32> = self.wants.iter().map(|(_, print)| (*print, app.faces.worn(*print))).collect();
        let art: HashMap<i32, Option<Image>> = worn.values().map(|worn| (*worn, app.faces.original(*worn))).collect();
        let lacks =
            |(id, picture): (&i32, &Option<Image>)| (picture.is_none() && !app.faces.failed(*id)).then_some(*id);
        let mut missing: Vec<i32> = art.iter().filter_map(lacks).collect();
        missing.sort_unstable();
        // The originals on their way are waited for too, as long as any comes: a card shown large is soft without.
        let library = art_library::library(app);
        let coming = library.map_or(0, |library| art.keys().filter(|worn| library.brings(**worn)).count());
        let to_come = missing.len() + coming;
        if to_come > 0 && !enough {
            self.lacks = Some(to_come);
            if to_come < lacked {
                let _ = self.props.send(Given::More);
            }
            app.faces.also(missing);
            return lacked == usize::MAX;
        }
        app.faces.also(Vec::new());
        let known = |(id, _): &(i32, i32)| Some((*id, app.builder.cards.by_id(CardId(*id))?.clone()));
        let cards = self.wants.iter().filter_map(known).collect();
        let (art, list) = (art.into_iter().collect(), app.builder.list_worn());
        let _ = self.props.send(Given::All(Box::new(Props { cards, art, worn, list })));
        self.lacks = None;
        false
    }
}

/// `TakeLibrary`.
pub struct Takes {
    capture: Option<Arc<dyn Capture>>,
    store: Option<Store>,
    steady: Steady,
    /// The takes of `shown_for`, the newest first.
    pub takes: Vec<Take>,
    /// What each has in its folder, by its id, once that is read.
    pub files: HashMap<String, Files>,
    /// Whose they are.
    pub shown_for: Option<String>,
    /// The one being recorded.
    pub recording: Option<Recording>,
    /// The video on its way.
    pub rendering: Option<Rendering>,
    /// The camera open.
    pub camera: Option<Arc<Camera>>,
    /// Why it did not open, in words.
    pub camera_problem: Option<String>,
    camera_name: Option<String>,
    users: Vec<&'static str>,
    opening: Option<Opening>,
    /// The picture last drawn, decoded, and which it was.
    shown: RefCell<Option<(u64, Image)>>,
    busy: Vec<Work<Done>>,
    /// Renders that are not wanted any more, on their way to an end.
    ending: Vec<Work<Done>>,
    /// Takes made in the show under way: they are shown when it ends.
    made: usize,
    /// The Takes dialog is wanted on this presentation: whoever draws it opens it.
    pub asked_for: Option<String>,
    /// By a hand: in front of a show as well, and not only once it is over (B1720).
    pub at_once: bool,
    /// The devices being chosen, while they are.
    pub devices: Option<Devices>,
    /// Held by the one video that is being made.
    one: Arc<Mutex<()>>,
    /// Whether the take being kept was stopped for want of room.
    filled: bool,
    /// Whether the app is out of sight, where it opens nothing.
    away: bool,
    /// When what was held as the app went out of sight is let go of, on the takes' own clock.
    leaves: Option<i64>,
}

impl Held for Takes {
    fn make(app: &App) -> Self {
        let begun = Instant::now();
        Takes {
            capture: None,
            store: app.folder.clone().map(Store::new),
            steady: Arc::new(move || i64::try_from(begun.elapsed().as_millis()).unwrap_or(i64::MAX)),
            takes: Vec::new(),
            files: HashMap::new(),
            shown_for: None,
            recording: None,
            rendering: None,
            camera: None,
            camera_problem: None,
            camera_name: None,
            users: Vec::new(),
            opening: None,
            shown: RefCell::default(),
            busy: Vec::new(),
            ending: Vec::new(),
            made: 0,
            asked_for: None,
            at_once: false,
            devices: None,
            one: Arc::default(),
            filled: false,
            away: false,
            leaves: None,
        }
    }
}

/// From now on takes are recorded with `capture`. One the app ended on while it recorded is offered, once.
pub fn recorded_with(app: &mut App, capture: Arc<dyn Capture>) {
    app.with(|takes: &mut Takes, app| {
        takes.capture = Some(capture);
        let Some(store) = takes.store.clone() else { return };
        takes.begin(app, "takes: cut off", move || {
            let named = |take: Take| store.frozen(&take).map(|p| (take, p.name));
            Some(Done::CutOff(store.cut_off().into_iter().filter_map(named).collect()))
        });
    });
}

/// The same, on a clock of the caller's: a test's.
pub fn timed_by(app: &mut App, steady: Steady) {
    app.with(|takes: &mut Takes, _| takes.steady = steady);
}

/// The disk takes are kept on has as much room as `room` says.
pub fn roomed_by(app: &mut App, room: Room) {
    app.with(|takes: &mut Takes, _| takes.store = takes.store.take().map(|store| store.on(room)));
}

/// Whether a take is under way, its count and its pauses too.
pub fn recording(app: &App) -> bool {
    app.held::<Takes>().is_some_and(|takes| takes.recording.is_some())
}

/// Whether a video is being made: the screen of a phone stays on for it, or it would be frozen with the app.
pub fn renders(app: &App) -> bool {
    app.held::<Takes>().is_some_and(|takes| takes.rendering.is_some())
}

/// `Playing.view()`: what the audience sees, as a take records it.
fn view(playing: &Playing) -> PresenterView {
    let blank = playing.blank.map(|blank| if blank == Blank::Black { "B" } else { "W" }.to_string());
    PresenterView {
        cursor: playing.cursor,
        overview: playing.overview,
        blank,
        laser: playing.laser_at.filter(|_| playing.laser),
        ink: playing.ink.clone(),
    }
}

fn playing(app: &App) -> Option<&Playing> {
    app.held::<Presentations>()?.playing.as_ref()
}

impl Recording {
    fn at(&self, now: i64) -> i64 {
        let now = self.awake.of(now);
        self.clock.lock().unwrap_or_else(PoisonError::into_inner).elapsed(now)
    }

    /// The clock as a device's thread reads it: none while the take is paused.
    fn moment(&self, steady: &Steady) -> Moment {
        let (clock, steady, awake) = (Arc::clone(&self.clock), Arc::clone(steady), Arc::clone(&self.awake));
        Box::new(move || {
            // Looked at while it is paused too.
            let now = awake.of(steady());
            let clock = clock.lock().unwrap_or_else(PoisonError::into_inner);
            clock.running().then(|| clock.elapsed(now))
        })
    }

    /// The take as it is now.
    fn take(&self, length: i64, finished: bool) -> Take {
        Take {
            name: self.name.clone(),
            started_at: self.started_at,
            duration_ms: length,
            events: self.log.events().to_vec(),
            camera: self.pictures.then(|| Take::CAMERA_FRAMES.to_string()),
            audio: self.sound.then(|| Take::AUDIO.to_string()),
            fps: self.fps,
            finished,
            mirror: self.of.webcam.mirror,
            ..Take::new(&self.id, &self.of.id)
        }
    }

    /// Why its sound stopped, while the take goes on.
    pub fn sound_stopped(&self) -> Option<String> {
        self.microphone.as_ref().filter(|_| self.sound)?.error()
    }

    /// Whether another app has the microphone, and the take is silent for as long.
    pub fn silenced(&self) -> bool {
        self.sound && self.microphone.as_ref().is_some_and(Microphone::silenced)
    }

    /// Whether the person muted it; none where the take has no sound to mute.
    pub fn muted(&self) -> Option<bool> {
        self.microphone.as_ref().filter(|it| self.sound && it.error().is_none()).map(Microphone::muted)
    }

    /// The seconds left of the count-in at `time`; all of them while it waits to begin. None once it records.
    pub fn count(&self, time: i64) -> Option<i32> {
        let Phase::Counting(begins) = self.phase else { return None };
        let left = begins.map(|begins| (begins - time + 999).div_euclid(1_000));
        Some(left.map_or(self.count_in, |left| i32::try_from(left).unwrap_or(0).clamp(0, self.count_in)))
    }
}

impl Takes {
    /// Whether a take can be recorded here.
    pub fn can(&self) -> bool {
        self.capture.is_some() && self.store.is_some()
    }

    /// Whether something is still being read, written or closed.
    pub fn busy(&self) -> bool {
        !self.busy.is_empty() || !self.ending.is_empty()
    }

    /// What it is recorded with.
    pub fn capture(&self) -> Option<Arc<dyn Capture>> {
        self.capture.clone()
    }

    /// Where takes are kept.
    pub fn store(&self) -> Option<&Store> {
        self.store.as_ref()
    }

    /// The same for what waits for a render to end: an encoder may take its time, and nobody who leaves the app waits for it.
    fn begin_after(&mut self, app: &App, name: &str, does: impl FnOnce() -> Option<Done> + Send + 'static) {
        let before = self.busy.len();
        self.begin(app, name, does);
        self.ending.extend(self.busy.drain(before..));
    }

    fn begin(&mut self, app: &App, name: &str, does: impl FnOnce() -> Option<Done> + Send + 'static) {
        let told = move |_: &_, tell: &crate::work::Tell<Done>| {
            if let Some(done) = does() {
                tell.say(done);
            }
        };
        if let Ok(work) = Work::begin(name, app.waker.clone(), told) {
            self.busy.push(work);
        }
    }

    /// `load(presentationId)`: its takes read.
    pub fn load(&mut self, app: &App, presentation: &str) {
        if self.shown_for.as_deref() != Some(presentation) {
            self.takes.clear();
        }
        self.shown_for = Some(presentation.to_string());
        let (Some(store), id) = (self.store.clone(), presentation.to_string()) else { return };
        self.begin(app, "takes: read", move || {
            let takes = store.of(&id).into_iter().map(|take| {
                let files = Files::of(&store, &take);
                (take, files)
            });
            let takes = takes.collect();
            Some(Done::Read(id, takes))
        });
    }

    /// `copyChapters`: a take's chapters as a video site reads them, off the presentation as it was.
    pub fn copy_chapters(&mut self, app: &App, id: &str) {
        let Some(store) = self.store.clone() else { return };
        let Some(take) = self.takes.iter().find(|take| take.id == id).cloned() else { return };
        self.begin(app, "takes: chapters", move || {
            let p = store.frozen(&take)?;
            let text = chapters::text(&chapters::of(&p, &take.events, take.duration_ms));
            let none = "No chapters: YouTube needs at least three, each ten seconds or more. Slide titles and sections name \
                        them, and M marks one while recording.";
            let some = "Chapters copied: paste them into the video's description";
            Some(if kotlin::is_blank(&text) { Done::Failed(none.into()) } else { Done::Copied(text, some) })
        });
    }

    fn put(&mut self, take: Take) {
        if self.shown_for.as_ref() == Some(&take.presentation_id) {
            self.takes.retain(|other| other.id != take.id);
            self.takes.push(take);
            self.takes.sort_by_key(|take| std::cmp::Reverse(take.started_at));
        }
    }

    /// `write(take)`.
    pub fn write(&mut self, app: &App, take: Take) {
        let Some(store) = self.store.clone() else { return };
        self.put(take.clone());
        self.begin(app, "takes: write", move || {
            store.write(&take).err().map(|why| Done::Failed(format!("{} could not be saved. {why}", take.name)))
        });
    }

    /// `rename(take, name)`; nothing for a name that is blank.
    pub fn rename(&mut self, app: &App, id: &str, name: &str) {
        let clean = kotlin::trim(name);
        if let Some(take) = self.takes.iter().find(|take| take.id == id).filter(|_| !clean.is_empty()) {
            self.write(app, Take { name: clean.to_string(), ..take.clone() });
        }
    }

    /// `delete(take)`.
    pub fn delete(&mut self, app: &App, id: &str) {
        let Some(store) = self.store.clone() else { return };
        let Some(at) = self.takes.iter().position(|take| take.id == id) else { return };
        let take = self.takes.remove(at);
        // Its video on its way is stopped first: a folder something is written in does not go.
        let over = self.rendering.take_if(|own| own.take.id == id).map(Rendering::over);
        self.begin_after(app, "takes: delete", move || {
            if let Some(over) = over {
                over();
            }
            let gone = store.delete(&take.presentation_id, &take.id);
            gone.err().map(|why| Done::Failed(format!("{} could not be deleted. {why}", take.name)))
        });
    }

    /// `deleteAll(presentationId)`: the takes of a presentation that is deleted.
    pub fn delete_all(&mut self, app: &App, presentation: &str) {
        let (Some(store), id) = (self.store.clone(), presentation.to_string()) else { return };
        if self.shown_for.as_ref() == Some(&id) {
            self.takes.clear();
        }
        let over = self.rendering.take_if(|own| own.take.presentation_id == id).map(Rendering::over);
        self.begin_after(app, "takes: delete all", move || {
            if let Some(over) = over {
                over();
            }
            store.delete_all(&id).err().map(|why| Done::Failed(format!("Its takes could not be deleted. {why}")))
        });
    }

    // ---- the video -----------------------------------------------------------------------------------------------------

    /// `render(take)`: the video of the take called `id`, `size` pixels large.
    pub fn render(&mut self, app: &mut App, id: &str, size: (i32, i32)) {
        if let Some(own) = &self.rendering {
            app.note(format!("One take renders at a time: {} is rendering", own.take.name));
            return;
        }
        let Some(take) = self.takes.iter().find(|take| take.id == id).cloned() else { return };
        let studio = self.capture.as_ref().and_then(|capture| capture.studio());
        let (Some(studio), Some(store)) = (studio, self.store.clone()) else {
            app.note("Rendering is not on this device");
            return;
        };
        let files = app.with(|present: &mut Presentations, _| present.files().clone());
        let ((look, high), (props, given)) = (app.look(), channel());
        let colours = *tokens().colors(look, high);
        let (library, one) = (art_library::library(app).cloned(), Arc::clone(&self.one));
        let order = Order { take: take.clone(), store, studio, files, colours, size, one, library, props: given };
        let drawn =
            Work::begin("a take's render", app.waker.clone(), move |asked, tell| render::draws(&order, asked, tell));
        match drawn {
            Ok(work) => {
                let progress = Progress { stage: "Getting the art and the camera ready".into(), ..Progress::default() };
                self.rendering = Some(Rendering { take, progress, wants: Vec::new(), lacks: None, props, work });
            }
            Err(why) => app.note_lasting(format!("{} could not be rendered: {why}", take.name), 12_000),
        }
    }

    /// `cancelRender()`.
    pub fn cancel_render(&mut self, app: &mut App) {
        let Some(own) = self.rendering.take() else { return };
        app.faces.also(Vec::new());
        app.note(format!("Rendering {} stopped", own.take.name));
        let over = own.over();
        self.begin_after(app, "takes: a render stops", move || {
            over();
            None
        });
    }

    fn follow_render(&mut self, app: &mut App, notes: &mut Vec<Note>) -> bool {
        let mut changed = false;
        while let Some(came) = self.rendering.as_ref().and_then(|own| own.work.next()) {
            changed = true;
            let Some(own) = &mut self.rendering else { break };
            let failed = match came {
                Came::Found(Told::Far(progress)) => {
                    let preview = progress.preview.or(own.progress.preview.take());
                    own.progress = Progress { preview, ..progress };
                    continue;
                }
                Came::Found(Told::Wants(cards)) => {
                    (own.wants, own.lacks) = (cards, Some(usize::MAX));
                    continue;
                }
                Came::Found(Told::Enough) => {
                    own.gives(app, true);
                    continue;
                }
                Came::Found(Told::Done(name, codec)) => {
                    let take = own.take.clone();
                    self.rendering = None;
                    self.rendered(app, &take, &name, codec, notes);
                    continue;
                }
                Came::Found(Told::Failed(why)) | Came::Died(why) => Some(why),
                Came::Over => None,
            };
            let name = own.take.name.clone();
            self.rendering = None;
            app.faces.also(Vec::new());
            let why = failed.unwrap_or_else(|| "it ended early".into());
            notes.push(Note::new(format!("{name} could not be rendered: {why}")).lasting(12_000));
        }
        if let Some(own) = &mut self.rendering {
            changed |= own.gives(app, false);
        }
        changed
    }

    /// `finish`: the take says which its video is, and the one before goes: a take keeps one.
    fn rendered(&mut self, app: &App, was: &Take, name: &str, codec: &str, notes: &mut Vec<Note>) {
        let Some(store) = self.store.clone() else { return };
        // It may have been named otherwise meanwhile.
        let take = self.takes.iter().find(|take| take.id == was.id).unwrap_or(was).clone();
        let old = store.video(&take).filter(|old| old != name);
        let take = Take {
            rendered: Some(name.to_string()),
            rendered_codec: Some(codec.to_string()),
            rendered_at: now(),
            ..take
        };
        self.put(take.clone());
        let path = store.place(&take.presentation_id, &take.id, name);
        let words = format!(
            "{} is a video: {}, {}{}",
            take.name,
            take_paths::length(take.duration_ms),
            encoder_pick::describe(codec),
            beside(&was.name, name)
        );
        let plays = move |app: &mut App| app.asked.extend(path.clone().map(Ask::Show));
        notes.push(Note::new(words).with("Play", plays).lasting(12_000));
        self.begin(app, "takes: rendered", move || {
            if let Err(why) = store.write(&take) {
                return Some(Done::Failed(format!("{} could not be saved. {why}", take.name)));
            }
            if let Some(old) = old.and_then(|old| store.place(&take.presentation_id, &take.id, &old).ok()) {
                let _ = std::fs::remove_file(old);
            }
            let files = Files::of(&store, &take);
            Some(Done::Measured(take.id, files))
        });
    }

    // ---- the camera ----------------------------------------------------------------------------------------------------

    /// `wantCamera(user, name)`: opened for the first who wants it, and again when it is another that is wanted.
    pub fn want_camera(&mut self, app: &App, user: &'static str, name: Option<&str>) {
        let Some(capture) = self.capture.clone() else { return };
        if !self.users.contains(&user) {
            self.users.push(user);
        }
        let same = self.camera_name.as_deref() == name;
        if same && (self.camera.is_some() || self.opening.is_some()) {
            return;
        }
        *self.shown.borrow_mut() = None;
        self.camera_name = name.map(str::to_string);
        self.camera_problem = None;
        let (old, name) = (self.camera.take(), self.camera_name.clone());
        let waker = app.waker.clone();
        let opens = move |asked: &crate::work::Asked, tell: &crate::work::Tell<Result<Camera, String>>| {
            // Two do not hold one device: the last is let go of first.
            drop(old);
            let woken: Woken = Arc::new(move || waker.wake());
            tell.say(capture.camera(name.as_deref(), woken, &|| !asked.stopped()));
        };
        match Work::begin("a camera opens", app.waker.clone(), opens) {
            Ok(work) => self.opening = Some(work),
            Err(why) => self.camera_problem = Some(why),
        }
    }

    /// `releaseCamera(user)`: closed when nobody wants it any more.
    pub fn release_camera(&mut self, app: &App, user: &'static str) {
        self.users.retain(|other| *other != user);
        if self.users.is_empty() {
            (self.opening, self.camera_name, self.camera_problem) = (None, None, None);
            if let Some(camera) = self.camera.take() {
                self.begin(app, "a camera closes", move || {
                    drop(camera);
                    None
                });
            }
        }
    }

    /// Whether a camera is on its way.
    pub fn opens(&self) -> bool {
        self.opening.is_some()
    }

    fn follow_camera(&mut self) -> bool {
        let Some(came) = self.opening.as_ref().and_then(Work::next) else { return false };
        match came {
            Came::Found(Ok(camera)) => self.camera = Some(Arc::new(camera)),
            Came::Found(Err(why)) | Came::Died(why) => self.camera_problem = Some(why),
            Came::Over => {}
        }
        self.opening = None;
        true
    }
}

/// The devices to be chosen from, looked for: they are, until what this gives is let go of.
pub fn choose_devices(app: &mut App) -> Rc<()> {
    look_for_devices(app, false)
}

/// The same with neither opened: what there is, by name (`RecordDevices(preview = false)`).
pub fn name_devices(app: &mut App) -> Rc<()> {
    look_for_devices(app, true)
}

/// Where the video of a take called `take` got another name than its own, `named`: which, and why.
fn beside(take: &str, named: &str) -> String {
    let kind = std::path::Path::new(named).extension().unwrap_or_default().to_string_lossy();
    if named == take_paths::file_name(take, &kind) {
        return String::new();
    }
    format!(". The one before is open in another program, so this one is {named}")
}

fn look_for_devices(app: &mut App, names: bool) -> Rc<()> {
    let token = Rc::new(());
    app.with(|takes: &mut Takes, app| {
        let mut lists = Vec::new();
        if let Some(capture) = takes.capture.clone() {
            let (cameras, microphones) = (Arc::clone(&capture), capture);
            lists.extend(Work::begin("the cameras", app.waker.clone(), move |asked, tell| {
                tell.say(Listed::Cameras(cameras.cameras(&|| !asked.stopped())));
            }));
            lists.extend(Work::begin("the microphones", app.waker.clone(), move |_, tell| {
                tell.say(Listed::Microphones(microphones.microphones()));
            }));
        }
        takes.devices = Some(Devices { held: Rc::downgrade(&token), lists, names, ..Devices::default() });
    });
    token
}

/// The devices chosen opened to be seen and heard, and let go of when nobody chooses any more. Whether anything drawn changed.
fn follow_devices(takes: &mut Takes, app: &App) -> bool {
    if takes.away {
        return false;
    }
    let Some(mut own) = takes.devices.take() else { return false };
    if own.held.strong_count() == 0 {
        takes.release_camera(app, "setup");
        takes.begin(app, "a microphone closes", move || {
            drop((own.ear, own.opening));
            None
        });
        return true;
    }
    let listed = own.listed();
    if own.names {
        takes.devices = Some(own);
        return listed;
    }
    let prefs = &app.settings().record;
    let some = matches!(&own.cameras, Some(Ok(names)) if !names.is_empty());
    let camera = Wish::of(prefs.camera.as_ref(), some);
    if some && own.asked.0 != camera {
        takes.want_camera(app, "setup", prefs.camera.as_deref());
        own.asked.0 = camera;
    }
    let some = own.microphones.as_ref().is_some_and(|names| !names.is_empty()) && !prefs.muted;
    let ear = Wish::of(prefs.microphone.as_ref(), some);
    let other = own.asked.1 != ear;
    let mut changed = listed || other;
    if other {
        own.asked.1.clone_from(&ear);
        own.ear_problem = None;
        let (old, waker, capture) = ((own.ear.take(), own.opening.take()), app.waker.clone(), takes.capture.clone());
        let opens = Work::begin("a microphone opens", app.waker.clone(), move |asked, tell| {
            drop(old);
            let name = match &ear {
                Wish::None => return,
                Wish::Own => None,
                Wish::Named(name) => Some(name.as_str()),
            };
            if let Some(capture) = capture {
                tell.say(capture.microphone(name, Arc::new(move || waker.wake()), &|| !asked.stopped()));
            }
        });
        match opens {
            Ok(work) => own.opening = Some(work),
            Err(why) => own.ear_problem = Some(why),
        }
    }
    if let Some(came) = own.opening.as_ref().and_then(Work::next) {
        own.opening = None;
        changed = true;
        match came {
            Came::Found(Ok(ear)) => {
                ear.metered();
                own.ear = Some(ear);
            }
            Came::Found(Err(why)) | Came::Died(why) => own.ear_problem = Some(why),
            Came::Over => {}
        }
    }
    if let Some(why) = own.ear.as_ref().and_then(Microphone::error).filter(|_| own.ear_problem.is_none()) {
        own.ear_problem = Some(why);
        changed = true;
    }
    let picture = takes.camera.as_ref().and_then(|camera| camera.picture()).map_or(0, |picture| picture.number);
    let drawn = (picture, own.level());
    changed |= std::mem::replace(&mut own.drawn, drawn) != drawn;
    takes.devices = Some(own);
    changed
}

/// R, the Record button and the light: a take begun over the show under way, put off while it counts in, paused, and carried on
/// (`TakeLibrary.record`). The caller begins a show first when there is none.
pub fn record(app: &mut App) {
    let phase = app.held::<Takes>().and_then(|takes| takes.recording.as_ref()).map(|recording| recording.phase);
    match phase {
        None => begin(app),
        Some(Phase::Counting(_)) => stop(app, false),
        Some(phase) => app.with(|takes: &mut Takes, _| {
            let now = (takes.steady)();
            let Some(recording) = &mut takes.recording else { return };
            let now = recording.awake.of(now);
            let mut clock = recording.clock.lock().unwrap_or_else(PoisonError::into_inner);
            recording.phase = if phase == Phase::Recording {
                clock.pause(now);
                Phase::Paused
            } else {
                clock.resume(now);
                Phase::Recording
            };
        }),
    }
}

fn begin(app: &mut App) {
    let Some(of) = playing(app).map(|playing| Arc::clone(&playing.of)) else { return };
    if !app.with(|takes: &mut Takes, _| takes.can()) {
        app.note("Recording is not on this device");
        return;
    }
    let room = app.held::<Takes>().and_then(|takes| takes.store.as_ref()?.room());
    if let Some(room) = room.filter(|room| *room < ROOM) {
        let left = take_paths::size(i64::try_from(room).unwrap_or(i64::MAX));
        app.note(format!(
            "Only {left} are free on this disk. A minute of a take needs about 60 MB: make some room first."
        ));
        return;
    }
    // Whoever is listening (Ai's microphone, the duel's push-to-talk) lets go: the take has the microphone.
    app.with(|sound: &mut Sound, _| sound.stop_listening());
    let prefs = app.settings().record.clone();
    app.with(|takes: &mut Takes, app| {
        let (Some(capture), Some(store)) = (takes.capture.clone(), takes.store.clone()) else { return };
        let started_at = now();
        let id = take_paths::id(started_at, 0);
        if of.webcam.enabled {
            takes.want_camera(app, "take", prefs.camera.as_deref());
        }
        let (own, p, waker, wanted) = (id.clone(), Arc::clone(&of), app.waker.clone(), prefs.clone());
        let begins = Work::begin("a take begins", app.waker.clone(), move |asked, tell| {
            tell.say(begun(&store, &p, &own, capture.as_ref(), &wanted, &waker, &|| !asked.stopped()));
        });
        let (begins, why) = match begins {
            Ok(work) => (Some(work), None),
            Err(why) => (None, Some(why)),
        };
        takes.filled = false;
        takes.recording = Some(Recording {
            of,
            id,
            name: "Take".into(),
            phase: Phase::Counting(None),
            marks: 0,
            sound: false,
            pictures: false,
            started_at,
            count_in: take_paths::count_in(&prefs),
            fps: take_paths::render_fps(&prefs),
            clock: Arc::default(),
            awake: Arc::default(),
            log: TakeLog::default(),
            microphone: None,
            begins,
            saved: 0,
            ready: false,
            silent: None,
            drawn: Drawn::default(),
        });
        if let Some(why) = why {
            takes.recording = None;
            takes.release_camera(app, "take");
            app.note(format!("The take could not be begun. {why}"));
        }
    });
}

/// The take's folder made, the presentation frozen in it, its name found, and the microphone opened.
fn begun(
    store: &Store,
    p: &Presentation,
    id: &str,
    capture: &dyn Capture,
    prefs: &RecordPrefs,
    waker: &crate::shell::Waker,
    wanted: &dyn Fn() -> bool,
) -> Result<Begun, String> {
    store.begin(p, id)?;
    let names: Vec<String> = store.of(&p.id).into_iter().map(|take| take.name).collect();
    let (mut microphone, mut silent) = (None, None);
    if !prefs.muted {
        let waker = waker.clone();
        match capture.microphone(prefs.microphone.as_deref(), Arc::new(move || waker.wake()), wanted) {
            Ok(opening) => microphone = Some(opening),
            Err(why) => silent = Some(why),
        }
        let since = Instant::now();
        let opens = |one: &Microphone| !one.open() && one.error().is_none();
        while microphone.as_ref().is_some_and(opens) && since.elapsed().as_millis() < OPENS_MS && wanted() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // A take without it records the slides and the camera.
        if let Some(shut) = microphone.take_if(|one| !one.open()) {
            silent = Some(shut.error().unwrap_or_else(|| "it has not opened".into()));
        }
    }
    Ok(Begun { name: take_paths::next_name(&names), microphone, silent })
}

/// M, and a right-click on the light: a chapter here, called what the slide on screen is (`mark`).
pub fn mark(app: &mut App) {
    let said = app.with(|takes: &mut Takes, app| {
        let now = (takes.steady)();
        let recording = takes.recording.as_mut().filter(|it| !matches!(it.phase, Phase::Counting(_)))?;
        let at = recording.at(now);
        let slide = playing(app).and_then(Playing::slide);
        let title = slide.map_or("", |slide| slide.section.as_deref().unwrap_or(&slide.title));
        let title = kotlin::trim(title);
        let own = format!("Chapter {}", recording.marks + 1);
        let length = take_paths::length(at);
        recording.log.mark(at, &format!("{} ({length})", if title.is_empty() { &own } else { title }));
        recording.marks += 1;
        Some(format!("Chapter marked at {length}"))
    });
    if let Some(said) = said {
        app.note(said);
    }
}

/// Shift M and the bar's Mute: the microphone off while the take goes on, and on again. The take says where it has no sound, as it does
/// where another app had the microphone.
pub fn mute(app: &mut App) {
    let said = app.with(|takes: &mut Takes, _| {
        let now = (takes.steady)();
        let recording = takes.recording.as_mut().filter(|it| !matches!(it.phase, Phase::Counting(_)))?;
        let Some(muted) = recording.muted() else { return Some("This take has no sound to mute") };
        let at = recording.at(now);
        if let Some(microphone) = &recording.microphone {
            microphone.mute(!muted);
        }
        let silenced = recording.silenced();
        recording.log.silenced(at, silenced || !muted);
        None
    });
    if let Some(said) = said {
        app.note(said);
    }
}

/// Shift R, Stop, and the show's end: the take kept, its files closed and its length written, and with `then_show` the Takes
/// dialog wanted on it (`stopRecording`). One still counting in keeps nothing.
pub fn stop(app: &mut App, then_show: bool) {
    app.with(|takes: &mut Takes, app| {
        let Some(mut recording) = takes.recording.take() else { return };
        let now = (takes.steady)();
        recording.clock.lock().unwrap_or_else(PoisonError::into_inner).pause(recording.awake.of(now));
        // What was shown since the last look is the take's too.
        if let Some(playing) = playing(app).filter(|_| recording.phase == Phase::Recording) {
            let at = recording.at(now);
            recording.log.observe(at, view(playing));
        }
        let camera = takes.camera.clone().filter(|_| recording.pictures);
        let Some(store) = takes.store.clone() else { return };
        takes.begin(app, "takes: keep", move || kept(&store, recording, camera.as_deref(), now, then_show));
        takes.release_camera(app, "take");
    });
}

/// The take's files closed and its last word written, or nothing kept of one too short.
fn kept(store: &Store, mut own: Recording, camera: Option<&Camera>, now: i64, then_show: bool) -> Option<Done> {
    let (counting, length) = (matches!(own.phase, Phase::Counting(_)), own.at(now));
    // One still being begun is waited for, or its folder would come after it is taken away.
    if let Some(begins) = own.begins.take() {
        begins.stop();
        while !matches!(begins.wait(), Came::Over | Came::Died(_)) {}
    }
    if let Some(camera) = camera {
        camera.stop_recording_at(length);
    }
    if let Some(microphone) = own.microphone.take() {
        microphone.stop_recording();
    }
    if counting || length < LEAST_MS {
        let gone = store.delete(&own.of.id, &own.id);
        let why = gone.err().map(|why| Done::Failed(format!("A take put off could not be taken away. {why}")));
        let short = || Done::Failed("Too short to keep: a take is at least a second".into());
        return why.or_else(|| (!counting).then(short));
    }
    let mut take = own.take(length, true);
    let some = |file: &str| store.size_of(&take, file).is_some_and(|size| size > 8);
    if !some(Take::CAMERA_FRAMES) {
        take.camera = None;
    }
    if !store.sounds(&take) {
        take.audio = None;
    }
    Some(Done::Kept(
        store.write(&take).map(|()| {
            let files = Files::of(store, &take);
            Box::new((take, files))
        }),
        then_show,
    ))
}

/// The show over (`showEnded`): a take under way is kept and shown, or those it made are.
pub fn show_ended(app: &mut App, presentation: &str) {
    if app.held::<Takes>().is_none() {
        return;
    }
    if app.held::<Takes>().is_some_and(|takes| takes.recording.is_some()) {
        stop(app, true);
        app.with(|takes: &mut Takes, _| takes.made = 0);
        return;
    }
    app.with(|takes: &mut Takes, _| {
        if std::mem::take(&mut takes.made) > 0 {
            takes.asked_for = Some(presentation.to_string());
        }
    });
}

/// The number of the camera's newest picture; 0 before there is one.
pub fn picture(app: &App) -> u64 {
    let camera = app.held::<Takes>().and_then(|takes| takes.camera.as_ref());
    camera.and_then(|camera| camera.picture()).map_or(0, |picture| picture.number)
}

/// `liveCamera`: the camera's newest picture for its zone on the slides of `p`, and whether it is mirrored.
pub fn live(app: &App, p: &Presentation) -> Option<(Image, bool)> {
    Some((app.held::<Takes>()?.newest()?, p.webcam.mirror))
}

impl Takes {
    /// The camera's newest picture, decoded once.
    pub fn newest(&self) -> Option<Image> {
        let newest = self.camera.as_ref()?.picture()?;
        let mut shown = self.shown.borrow_mut();
        if shown.as_ref().is_none_or(|(number, _)| *number != newest.number) {
            let picture = Image::from_encoded(Data::new_copy(&newest.jpeg))?.make_raster_image(None, None)?;
            *shown = Some((newest.number, picture));
        }
        shown.as_ref().map(|(_, picture)| picture.clone())
    }
}

/// `words` said, with the takes of the presentation `of` a press away.
fn shows(words: String, of: String) -> Note {
    let shows = move |app: &mut App| {
        app.with(|takes: &mut Takes, _| {
            (takes.asked_for, takes.at_once) = (Some(of.clone()), true);
            // Seen now, they are not shown again as the show ends.
            takes.made = 0;
        });
    };
    Note::new(words).with("Takes", shows).lasting(10_000)
}

/// When a take under way is next looked at: its count, its clock and what is to be written down. None when there is none.
pub fn wakes(app: &App) -> Option<i64> {
    let takes = app.held::<Takes>()?;
    let recording = takes.recording.as_ref()?;
    match recording.phase {
        Phase::Counting(begins) => {
            let left = begins? - app.time;
            Some(app.time + if left <= 0 { 0 } else { (left - 1).rem_euclid(1_000) + 1 })
        }
        Phase::Recording => Some(app.time + 1_000 - recording.at((takes.steady)()).rem_euclid(1_000)),
        Phase::Paused => None,
    }
}

/// How long the take under way is, for the bar.
pub fn length(app: &App) -> i64 {
    let Some(takes) = app.held::<Takes>() else { return 0 };
    takes.recording.as_ref().map_or(0, |recording| recording.at((takes.steady)()))
}

/// What the threads did taken in, and a take under way taken on: the window asks after every input and every tick. Whether
/// anything drawn changed.
pub fn follow(app: &mut App) -> bool {
    if app.held::<Takes>().is_none_or(|t| {
        let rests = !t.busy() && t.opening.is_none() && t.devices.is_none();
        rests && t.recording.is_none() && t.rendering.is_none()
    }) {
        return false;
    }
    if is_gone(app) {
        left_it(app);
        return true;
    }
    let (changed, notes) = app.with(|takes: &mut Takes, app| {
        let mut notes = Vec::new();
        let opened = takes.follow_camera();
        let did = takes.follow_threads(app, &mut notes);
        let taken = takes.follow_recording(app, &mut notes);
        let chosen = follow_devices(takes, app);
        let drew = takes.follow_render(app, &mut notes);
        (opened || did || taken || chosen || drew, notes)
    });
    let spoke = !notes.is_empty();
    for note in notes {
        app.notes.say(note);
    }
    let own = app.held::<Takes>().and_then(|takes| takes.recording.as_ref());
    let (full, silenced) = (own.is_some_and(|own| own.saved < 0), own.is_some_and(Recording::silenced));
    if !silenced {
        app.notes.over(take_paths::TAKEN);
    }
    if full {
        // Said as it is kept: one note takes the place of another.
        app.with(|takes: &mut Takes, _| takes.filled = true);
        stop(app, false);
    }
    changed || spoke || full
}

impl Takes {
    fn follow_threads(&mut self, app: &mut App, notes: &mut Vec<Note>) -> bool {
        let busy = std::mem::take(&mut self.busy);
        let ending = std::mem::take(&mut self.ending);
        let (busy, one) = self.follow_these(busy, app, notes);
        let (ending, other) = self.follow_these(ending, app, notes);
        self.busy.extend(busy);
        self.ending.extend(ending);
        one || other
    }

    /// What came of `all` taken in: those not over yet, and whether anything changed.
    fn follow_these(&mut self, all: Vec<Work<Done>>, app: &mut App, notes: &mut Vec<Note>) -> (Vec<Work<Done>>, bool) {
        let (mut changed, mut left) = (false, Vec::new());
        for work in all {
            let mut over = false;
            while let Some(came) = work.next() {
                match came {
                    Came::Found(done) => changed |= self.did(app, done, notes),
                    Came::Died(why) => notes.push(Note::new(format!("Something of a take's ended early: {why}"))),
                    Came::Over => {
                        over = true;
                        break;
                    }
                }
            }
            if !over {
                left.push(work);
            }
        }
        (left, changed)
    }

    fn did(&mut self, app: &mut App, done: Done, notes: &mut Vec<Note>) -> bool {
        match done {
            Done::Read(of, takes) => {
                let ours = self.shown_for.as_ref() == Some(&of);
                if ours {
                    self.files = takes.iter().map(|(take, files)| (take.id.clone(), files.clone())).collect();
                    self.takes = takes.into_iter().map(|(take, _)| take).collect();
                }
                return ours;
            }
            Done::CutOff(cut) => {
                let Some((take, of)) = cut.first() else { return false };
                let words = match cut.len() {
                    1 => {
                        format!("The app closed while {} of {of} was recording. What it wrote down is kept", take.name)
                    }
                    n => format!("The app closed while {n} takes were recording. What they wrote down is kept"),
                };
                notes.push(shows(words, take.presentation_id.clone()));
            }
            Done::Measured(id, files) => _ = self.files.insert(id, files),
            Done::Copied(text, said) => app.asked.push(Ask::Copy { text, said: said.into() }),
            Done::Kept(Ok(kept), then_show) => {
                let (take, files) = *kept;
                self.files.insert(take.id.clone(), files);
                let of = take.presentation_id.clone();
                if then_show {
                    self.asked_for = Some(of);
                } else {
                    self.made += 1;
                    let length = take_paths::length(take.duration_ms);
                    let words = if std::mem::take(&mut self.filled) {
                        format!("The disk is nearly full, so {} was stopped and kept: {length}", take.name)
                    } else if take.events.iter().any(|event| event.kind == TakeEvent::LEFT) {
                        format!("The app went out of sight, so {} was stopped and kept: {length}", take.name)
                    } else {
                        format!("{} kept: {length}. Render it from Takes", take.name)
                    };
                    notes.push(shows(words, of));
                }
                self.put(take);
            }
            Done::Kept(Err(why), _) => {
                self.filled = false;
                notes.push(Note::new(format!("The take could not be kept. {why}")).lasting(12_000));
            }
            Done::Failed(why) => notes.push(Note::new(why)),
            Done::Room(room) => {
                if let Some(recording) = self.recording.as_mut().filter(|_| room < LAST_ROOM) {
                    recording.saved = -1;
                }
                return false;
            }
        }
        true
    }

    fn follow_recording(&mut self, app: &App, notes: &mut Vec<Note>) -> bool {
        let now = (self.steady)();
        let Some(own) = &mut self.recording else { return false };
        let mut changed = false;
        if let Some(came) = own.begins.as_ref().and_then(Work::next) {
            own.begins = None;
            match came {
                Came::Found(Ok(begun)) => {
                    (own.name, own.microphone, own.silent) = (begun.name, begun.microphone, begun.silent);
                    own.ready = true;
                }
                Came::Found(Err(why)) | Came::Died(why) => {
                    notes.push(Note::new(format!("The take could not be begun. {why}")));
                    self.recording = None;
                    self.release_camera(app, "take");
                    return true;
                }
                Came::Over => {}
            }
            changed = true;
        }
        // A phone may be asking the person whether the camera may be used, over all of this: the count waits for their word.
        if own.ready && own.phase == Phase::Counting(None) && !(app.android && self.opening.is_some()) {
            own.phase = Phase::Counting(Some(app.time + i64::from(own.count_in) * 1_000));
            changed = true;
        }
        let Some(shown) = playing(app) else { return changed };
        match own.phase {
            Phase::Counting(Some(begins)) if app.time >= begins => {
                own.clock.lock().unwrap_or_else(PoisonError::into_inner).start(own.awake.of(now));
                own.phase = Phase::Recording;
                own.log.observe(0, view(shown));
                let place = |file: &str| self.store.as_ref()?.place(&own.of.id, &own.id, file).ok();
                // The camera had the count-in to open; a take without it records the slides and the sound.
                let camera = self.camera.as_ref().filter(|_| own.of.webcam.enabled).zip(place(Take::CAMERA_FRAMES));
                own.pictures = camera.is_some_and(|(it, to)| it.record(&to, own.moment(&self.steady)).is_ok());
                let microphone = own.microphone.as_ref().zip(place(Take::AUDIO));
                own.sound = microphone.is_some_and(|(it, to)| it.record(&to, own.moment(&self.steady)).is_ok());
                if own.of.webcam.enabled && !own.pictures {
                    let why = self.camera_problem.as_deref().unwrap_or("it has not opened yet");
                    notes.push(Note::new(format!("Recording without the camera: {why}")));
                }
                if let Some(why) = own.silent.take() {
                    notes.push(Note::new(format!("Recording without sound: {why}")));
                }
                self.save(app, now);
                return true;
            }
            Phase::Counting(_) => {}
            // A pause's moves are written at the pause's moment, so the take carries on from where the presenter went.
            Phase::Recording | Phase::Paused => {
                let at = own.at(now);
                own.log.observe(at, view(shown));
                let silenced = own.silenced();
                own.log.silenced(at, silenced || own.muted() == Some(true));
                if silenced != own.drawn.4 {
                    notes.extend(silenced.then(|| Note::new(take_paths::TAKEN).lasting(TAKEN_MS)));
                }
                if own.saved >= 0 && at - own.saved >= SAVES_MS {
                    self.save(app, now);
                }
            }
        }
        // The window is drawn for a second gone by, not for every piece of the sound.
        let Some(own) = &mut self.recording else { return changed };
        let filmed = self.camera.as_ref().filter(|_| own.pictures).and_then(|camera| camera.error());
        let drawn = (
            own.count(app.time),
            own.at(now) / 1_000,
            own.sound_stopped(),
            filmed,
            own.silenced(),
            own.muted() == Some(true),
        );
        changed | (std::mem::replace(&mut own.drawn, drawn.clone()) != drawn)
    }

    /// The take so far written down, and the room there is asked for.
    fn save(&mut self, app: &App, now: i64) {
        let (Some(own), Some(store)) = (&mut self.recording, self.store.clone()) else { return };
        let at = own.at(now);
        own.saved = at;
        let take = own.take(at, false);
        self.begin(app, "takes: so far", move || match store.write(&take) {
            Err(why) => Some(Done::Failed(format!("The take so far could not be written down. {why}"))),
            Ok(()) => store.room().map(Done::Room),
        });
    }
}

/// The app ends: a take under way is kept, and whatever was being written is written, before this returns.
pub fn closing(app: &mut App) {
    if app.held::<Takes>().is_some() {
        app.with(|takes: &mut Takes, _| {
            // A video that is not whole is none.
            if let Some(over) = takes.rendering.take().map(Rendering::over) {
                over();
            }
            for work in std::mem::take(&mut takes.ending) {
                while !matches!(work.wait(), Came::Over | Came::Died(_)) {}
            }
        });
        left(app);
    }
}

/// The app out of sight on a phone: a take being recorded is over and kept, and the camera and the microphone are let go of,
/// which no app may use from there. A video being made goes on. A moment is waited for the app to be back ([`LEAVES_MS`]), what a
/// take has so far written down in case it never is. So it is for a camera and a microphone open for something else: opened anew,
/// they would have the system stop the app once more.
pub fn out_of_sight(app: &mut App) {
    let holds = |t: &Takes| t.recording.is_some() || t.opening.is_some() || t.camera.is_some() || t.devices.is_some();
    if !app.held::<Takes>().is_some_and(holds) {
        return left_it(app);
    }
    app.with(|takes: &mut Takes, app| {
        let now = (takes.steady)();
        takes.leaves = Some(now + LEAVES_MS);
        if takes.recording.as_ref().is_some_and(|own| !matches!(own.phase, Phase::Counting(_))) {
            takes.save(app, now);
        }
    });
}

/// How long, in milliseconds, until what is held is let go of, where the app is out of sight and holds something. The window looks
/// again then, whatever page or board it shows.
pub fn leaves_in(app: &App) -> Option<i64> {
    let takes = app.held::<Takes>()?;
    Some((takes.leaves? - (takes.steady)()).max(0))
}

/// Whether the moment it waits for the app has gone by.
fn is_gone(app: &App) -> bool {
    leaves_in(app) == Some(0)
}

/// The app gone out of sight: a take under way says that this is why it ended.
fn left_it(app: &mut App) {
    if app.held::<Takes>().is_some_and(|takes| takes.recording.is_some()) {
        app.with(|takes: &mut Takes, _| {
            let now = (takes.steady)();
            if let Some(own) = &mut takes.recording {
                let at = own.at(now);
                own.log.left(at);
            }
        });
    }
    left(app);
}

/// It is gone: whatever takes hold is kept and let go of.
fn left(app: &mut App) {
    if app.held::<Takes>().is_none() {
        return;
    }
    stop(app, false);
    app.with(|takes: &mut Takes, app| {
        takes.leaves = None;
        let mut notes = Vec::new();
        for work in std::mem::take(&mut takes.busy) {
            while let Came::Found(done) = work.wait() {
                takes.did(app, done, &mut notes);
            }
        }
        for note in notes {
            app.notes.say(note);
        }
        (takes.opening, takes.camera, takes.away) = (None, None, true);
        if let Some(own) = &mut takes.devices {
            (own.ear, own.opening, own.asked) = (None, None, Default::default());
        }
    });
}

/// The app in sight again: the camera is opened for whoever still shows it, and the devices being chosen are.
pub fn in_sight(app: &mut App) {
    if is_gone(app) {
        // The system held the app still meanwhile, so nothing here ended it.
        left_it(app);
    } else if app.held::<Takes>().is_some() {
        app.with(|takes: &mut Takes, _| takes.leaves = None);
    }
    if app.held::<Takes>().is_none_or(|takes| !takes.away) {
        return;
    }
    app.with(|takes: &mut Takes, app| {
        takes.away = false;
        if let Some(user) = takes.users.first().copied() {
            let name = takes.camera_name.clone();
            takes.want_camera(app, user, name.as_deref());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::beside;

    /// As Kotlin's `placedVideo`: a video that a player has open keeps its name, and the note says what the new one is called.
    #[test]
    fn a_video_beside_the_one_before_is_named() {
        assert_eq!(beside("Take 1", "Take 1.mp4"), "");
        assert_eq!(beside("Take: 1", "Take 1.mp4"), "", "a name no file may have");
        assert_eq!(
            beside("Take 1", "Take 1 (2).mp4"),
            ". The one before is open in another program, so this one is Take 1 (2).mp4"
        );
    }
}
