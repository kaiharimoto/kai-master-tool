//! A take's video drawn (`TakeRenderer.kt`): every frame by the presenter's own drawing ([`paint::show::stage`]), set to what the
//! take says was shown at its moment, with the camera's picture of that moment in its zone; and handed on to be written.
//!
//! It is drawn on a thread of its own and the window goes on. The cards' pictures are the window's, so the thread says which it
//! wants and waits for them; the presentation's own, and the cards' originals, it reads itself. The video is written beside the take under a name no take
//! has for its video, and given its own only once it is whole.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::model::card::Card;
use neue_core::present::play::builds::SlideBuilds;
use neue_core::present::play::present_show::{CompiledShow, Cursor};
use neue_core::present::present_model::Presentation;
use neue_core::present::record::take::{Take, TakeEvent, TakeState};
use neue_core::present::record::{encoder_pick, render_plan, take_paths};
use neue_core::present::themes;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::text::Raster;
use neue_kit::tokens::Colors;
use neue_takes::store::{HALF, Store};
use neue_takes::video::{Shape, Studio};
use skia_safe::{AlphaType, Canvas, ColorType, Data, Image, ImageInfo, PictureRecorder, Surface, surfaces};

use super::files::Files;
use super::holder::decoded;
use super::paint::faces::SlideFaces;
use super::paint::{self, Shows, View};
use super::pictures::{self, SlidePictures};
use super::show::Playing;
use super::stand::{self, Place};
use crate::art_library::Library;
use crate::faces::Faces;
use crate::rules::ListWorn;
use crate::work::{Asked, Tell};

/// The video's pictures (`RenderRequest`): full HD.
pub const FULL: (i32, i32) = (1_920, 1_080);
/// How long the next of the cards' pictures is waited for before the video goes on without those still to come.
const PATIENCE: Duration = Duration::from_secs(10);
/// How often how far it is is told, in frames, and from which on how long it will take is known.
const TELLS: i32 = 15;
const KNOWS: i32 = 30;
/// How wide the picture beside how far it is.
const PREVIEW: (i32, i32) = (480, 270);

/// What is wanted of the window before anything is drawn: the cards' names and faces.
pub struct Props {
    /// The cards on the slides, by their passcodes.
    pub cards: HashMap<i32, Card>,
    /// The pictures they are drawn with, by those pictures' passcodes, and the ones there is none of.
    pub art: Vec<(i32, Option<Image>)>,
    /// Whose picture is another's, by the card's passcode.
    pub worn: HashMap<i32, i32>,
    /// The list they wear in their corners.
    pub(crate) list: ListWorn,
}

/// How far a video is.
#[derive(Debug, Clone, Default)]
pub struct Progress {
    /// Frames made.
    pub done: i32,
    /// Of so many.
    pub total: i32,
    /// What is being done.
    pub stage: String,
    /// How long it goes on at this pace, in ms, once that is known.
    pub left: Option<i64>,
    /// A frame just made.
    pub preview: Option<Image>,
}

/// What comes of a video on its way.
pub(super) enum Told {
    /// The cards it wants by their passcodes, each with the printing it is shown as.
    Wants(Vec<(i32, i32)>),
    /// No more of them came for a while: it goes on with those there are.
    Enough,
    /// How far it is.
    Far(Progress),
    /// The video is whole: its name in the take's folder, and its encoder.
    Done(String, &'static str),
    /// It is not, and why.
    Failed(String),
}

/// What a video is made of.
pub(super) struct Order {
    pub take: Take,
    pub store: Store,
    pub studio: Arc<dyn Studio>,
    /// The presentations' pictures.
    pub files: Files,
    /// The look the faces are drawn in.
    pub colours: Colors,
    pub size: (i32, i32),
    /// Held while a video is made.
    pub one: Arc<Mutex<()>>,
    /// The cards' originals, which it reads and decodes itself.
    pub library: Option<Arc<Library>>,
    /// What it wants of the window, and how many of the pictures wanted have come so far, told as each does.
    pub props: Receiver<Given>,
}

/// What the window gives.
pub(super) enum Given {
    /// Another picture came: there is more to wait for.
    More,
    /// All of it.
    All(Box<Props>),
}

/// Notes what a slide asks for, and shows nothing.
#[derive(Default)]
struct Asks {
    cards: RefCell<HashSet<i32>>,
}

impl Shows for Asks {
    fn picture(&self, _: &str) -> Option<Image> {
        None
    }

    fn name(&self, id: i32) -> Option<String> {
        self.cards.borrow_mut().insert(id);
        None
    }

    fn card(&self, _: &Canvas, id: i32, _: (i32, i32)) {
        self.cards.borrow_mut().insert(id);
    }
}

/// The cards and the pictures as the video has them.
struct Held {
    kit: Kit,
    faces: Faces,
    cards: HashMap<i32, Card>,
    arts: Vec<(i32, i32)>,
    list: ListWorn,
    files: Files,
    pictures: SlidePictures,
    without: RefCell<HashSet<String>>,
}

impl Shows for Held {
    fn picture(&self, name: &str) -> Option<Image> {
        if let Some(picture) = self.pictures.get(name) {
            return Some(picture);
        }
        if !super::files::valid_media(name) || self.without.borrow().contains(name) {
            return None;
        }
        // Read here and now: a video waits for its pictures, where a window would show without.
        let picture = self.files.media(name).as_deref().and_then(decoded);
        match &picture {
            Some(picture) => self.pictures.put(name, picture.clone()),
            None => _ = self.without.borrow_mut().insert(name.to_string()),
        }
        picture
    }

    fn name(&self, id: i32) -> Option<String> {
        self.cards.get(&id).map(|card| card.name.clone())
    }

    fn card(&self, canvas: &Canvas, id: i32, size: (i32, i32)) {
        if let Some(card) = self.cards.get(&id) {
            let worn = (card, self.list.corner(card));
            stand::face(canvas, (&self.kit, &self.faces), worn, (&self.arts, Place::Out), size);
        }
    }
}

/// What the presenter showed at the moments of a take, drawn.
struct Stage {
    playing: Playing,
    faces: SlideFaces,
    size: (i32, i32),
}

impl Stage {
    fn new(p: &Arc<Presentation>, size: (i32, i32)) -> Result<Self, String> {
        let show = Rc::new(CompiledShow::new((**p).clone()));
        let playing = Playing::new(Arc::clone(p), show, Cursor::new(0, 0), 0);
        Ok(Stage { playing, faces: SlideFaces::new()?, size })
    }

    fn draw(&self, canvas: &Canvas, shows: &dyn Shows, camera: Option<&(Image, bool)>, time: i64) {
        let theme = themes::of_presentation(&self.playing.of);
        let film = |canvas: &Canvas, size: (f32, f32)| {
            if let Some((picture, mirror)) = camera {
                paint::camera::film(canvas, picture, size, *mirror);
            }
        };
        let view = View {
            presentation: &self.playing.of,
            theme: &theme,
            faces: &self.faces,
            raster: Raster::compose(),
            shows,
            editing: false,
            finished: true,
            camera: camera.map(|_| &film as paint::Live<'_>),
        };
        paint::show::stage(canvas, &view, &self.playing, time, (self.size.0 as f32, self.size.1 as f32));
    }

    /// The cards on every slide the take shows, at each of its steps, and on the whole deck where that is shown.
    fn wants(&mut self, take: &Take) -> HashSet<i32> {
        let asks = Asks::default();
        let Some(mut nowhere) = surfaces::null(self.size) else { return HashSet::new() };
        let mut slides: Vec<i32> = take.events.iter().filter(|e| e.kind == TakeEvent::GO).map(|e| e.slide).collect();
        slides.push(0);
        slides.sort_unstable();
        slides.dedup();
        let whole = take.events.iter().any(|event| event.kind == TakeEvent::OVERVIEW);
        for slide in slides {
            let builds = usize::try_from(slide).ok().and_then(|at| self.playing.show.builds.get(at));
            let Some(steps) = builds.map(SlideBuilds::count) else { continue };
            for step in 0..steps.max(1) {
                self.playing.replay(&TakeState::at_start(Cursor::new(slide, step)));
                self.draw(nowhere.canvas(), &asks, None, 0);
            }
            if whole {
                let state = TakeState { overview: true, ..TakeState::at_start(Cursor::new(slide, 0)) };
                self.playing.replay(&state);
                self.draw(nowhere.canvas(), &asks, None, super::show::OVERVIEW_MS * 2);
            }
        }
        asks.cards.into_inner()
    }
}

/// The whole video at `half` given the take's name; one a player has open keeps its own, and this is called "(2)" then.
fn named(order: &Order, half: &std::path::Path, container: &str) -> Result<String, String> {
    // On the disk before it is given the name of a whole one. A disk that will not say so is no reason to lose the video.
    let _ = std::fs::OpenOptions::new().write(true).open(half).and_then(|file| neue_profile::settled(&file));
    let whole = take_paths::file_name(&order.take.name, container);
    let bare = whole.strip_suffix(&format!(".{container}")).unwrap_or(&whole);
    let mut places = Vec::new();
    for n in 1..=9 {
        let numbered = if n == 1 { String::new() } else { format!(" ({n})") };
        let name = format!("{bare}{numbered}.{container}");
        places.push((order.store.place(&order.take.presentation_id, &order.take.id, &name)?, name));
    }
    // One that no name can be given is held itself, by a virus scanner, and is let go of in a moment.
    let given = neue_profile::once_let_go(|| {
        let mut why = None;
        for (place, name) in &places {
            match std::fs::rename(half, place) {
                Ok(()) => return Ok(name.clone()),
                Err(refused) => why = Some(refused),
            }
        }
        Err(why.unwrap_or_else(|| std::io::ErrorKind::NotFound.into()))
    });
    given.map_err(|why| why.to_string())
}

/// The video of `order` drawn and written, and all that comes of it told. One begun before ends first: both write one half.
pub(super) fn draws(order: &Order, asked: &Asked, tell: &Tell<Told>) {
    let _alone = order.one.lock().unwrap_or_else(PoisonError::into_inner);
    let to = order.store.place(&order.take.presentation_id, &order.take.id, HALF);
    let done = to.clone().and_then(|to| made(order, asked, tell).map(|codec| (to, codec)));
    let done = done.and_then(|(half, codec)| Ok((named(order, &half, encoder_pick::container(codec))?, codec)));
    match done {
        Ok((name, codec)) => tell.say(Told::Done(name, codec)),
        Err(why) => {
            // An encoder seldom says that this is why.
            let full = order.store.room().is_some_and(|room| room < NONE_LEFT);
            let why = if full { format!("{} ({why})", neue_profile::FULL) } else { why };
            if let Ok(half) = to {
                let _ = std::fs::remove_file(half);
            }
            if !asked.stopped() {
                tell.say(Told::Failed(why));
            }
        }
    }
}

/// What the window gives of the cards `wants` asks for.
fn waited(order: &Order, asked: &Asked, tell: &Tell<Told>) -> Result<Props, String> {
    let (mut since, mut hurried) = (Instant::now(), false);
    loop {
        match order.props.recv_timeout(Duration::from_millis(100)) {
            Ok(Given::All(props)) => return Ok(*props),
            Ok(Given::More) => since = Instant::now(),
            Err(RecvTimeoutError::Timeout) if !asked.stopped() => {
                if !hurried && since.elapsed() > PATIENCE {
                    hurried = true;
                    tell.say(Told::Enough);
                }
            }
            Err(_) => return Err("It is no longer wanted.".into()),
        }
    }
}

/// Less than this left on a disk, and it is why a video could not be written.
const NONE_LEFT: u64 = 16_000_000;

fn bytes(n: u64) -> String {
    take_paths::size(i64::try_from(n).unwrap_or(i64::MAX))
}

/// What is said when a video like `shape` does not fit in `room`; none when it does.
fn too_little(room: u64, shape: &Shape) -> Option<String> {
    let bits = encoder_pick::bitrate(shape.size.0, shape.size.1, shape.fps) + encoder_pick::AUDIO_BITRATE;
    let bits = u64::try_from(bits).unwrap_or(0) * u64::try_from(shape.frames).unwrap_or(0);
    let needs = bits / u64::try_from(shape.fps.max(1)).unwrap_or(1) / 8 + NONE_LEFT;
    let words = || format!("only {} are free on this disk, and the video may take {}", bytes(room), bytes(needs));
    (room < needs).then(words)
}

/// The video whole at its first name; its encoder.
fn made(order: &Order, asked: &Asked, tell: &Tell<Told>) -> Result<&'static str, String> {
    let (take, store, wanted) = (&order.take, &order.store, || !asked.stopped());
    let p = store.frozen(take).ok_or("the presentation kept with it could not be read")?;
    let (p, total) = (Arc::new(p), render_plan::frames(take, take.fps));
    let size = order.studio.size(order.size, &wanted);
    let shape = Shape { size, fps: take.fps, frames: total };
    if total <= 0 || shape.fps <= 0 {
        return Err("nothing of this take was kept".into());
    }
    if let Some(short) = store.room().and_then(|room| too_little(room, &shape)) {
        return Err(short);
    }
    let mut stage = Stage::new(&p, size)?;
    tell.say(Told::Far(Progress { total, stage: "Getting the art ready".into(), ..Progress::default() }));
    let arts = p.deck.as_ref().map_or_else(Vec::new, |deck| deck.arts.0.clone());
    let cards = stage.wants(take).into_iter().map(|id| (id, stand::printed(&arts, id)));
    tell.say(Told::Wants(cards.collect()));
    let props = waited(order, asked, tell)?;
    let mut faces = Faces::new();
    for (passcode, picture) in props.art {
        match picture {
            Some(picture) => faces.put(passcode, picture),
            None => faces.fail(passcode),
        }
    }
    faces.wear(props.worn);
    if let Some(library) = &order.library {
        faces.drawn_from(library);
    }
    let mut held = Held {
        kit: Kit::new(Fonts::new()?, order.colours, 1.0),
        faces,
        cards: props.cards,
        arts,
        list: props.list,
        files: order.files.clone(),
        pictures: SlidePictures::new(pictures::SHELF),
        without: RefCell::default(),
    };
    tell.say(Told::Far(Progress { total, stage: "Getting the camera ready".into(), ..Progress::default() }));
    let mut film = order.studio.film(store, take, &wanted)?;
    let place = |file: &str| store.place(&take.presentation_id, &take.id, file);
    let sound = take.audio.as_deref().filter(|file| store.size_of(take, file).is_some()).map(place).transpose()?;
    let (mut video, codec) = order.studio.video(&place(HALF)?, &shape, sound.as_deref(), &wanted)?;
    let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).ok_or("there is no room to draw it")?;
    let walk = render_plan::walk(take, take.fps, Cursor::new(0, 0));
    let (begun, mut camera, mut last) = (Instant::now(), None, None::<(TakeState, i64)>);
    let mut pixels = Arc::new(Vec::new());
    for frame in walk {
        if asked.stopped() {
            return Err("It is no longer wanted.".into());
        }
        let seen = film.as_mut().map(|film| film.advance_to(frame.at_ms, &wanted)).transpose()?.flatten();
        let seen = seen.and_then(|jpeg| Image::from_encoded(Data::new_copy(&jpeg))?.make_raster_image(None, None));
        let new = seen.is_some();
        camera = seen.map(|picture| (picture, take.mirror)).or(camera);
        stage.playing.replay(&frame.state);
        // One that is as the last was is not drawn again.
        let moves = |at: i64| stage.playing.moving(at);
        let stands =
            last.as_ref().is_some_and(|(state, at)| *state == frame.state && !moves(*at) && !moves(frame.at_ms));
        if new || !stands {
            held.pictures.frame();
            held.faces.frame();
            // By way of a picture, as a window's are: Skia folds a picture's layers, and one drawn at once is a step of a colour off.
            let picture = loop {
                let mut recorder = PictureRecorder::new();
                let bounds = skia_safe::Rect::from_wh(size.0 as f32, size.1 as f32);
                stage.draw(recorder.begin_recording(bounds, false), &held, camera.as_ref(), frame.at_ms);
                // A card drawn larger than its small picture has pixels for is drawn again from its original.
                if !held.faces.sharpened() {
                    break recorder.finish_recording_as_picture(None).ok_or("a frame could not be drawn")?;
                }
            };
            surface.canvas().draw_picture(&picture, None, None);
            pixels = Arc::new(read(&mut surface, &info)?);
        }
        video.picture(&pixels, &wanted)?;
        last = Some((frame.state, frame.at_ms));
        if frame.n % TELLS == 0 || frame.n == total - 1 {
            let done = frame.n + 1;
            let left =
                i64::try_from(begun.elapsed().as_millis()).unwrap_or(0) * i64::from(total - done) / i64::from(done);
            tell.say(Told::Far(Progress {
                done,
                total,
                stage: format!("Drawing and encoding \u{b7} {}", encoder_pick::describe(codec)),
                left: (done > KNOWS).then_some(left),
                preview: small(&mut surface),
            }));
        }
    }
    video.finish(&wanted)?;
    Ok(codec)
}

fn read(surface: &mut Surface, info: &ImageInfo) -> Result<Vec<u8>, String> {
    let row = info.min_row_bytes();
    let mut pixels = vec![0; row * info.height() as usize];
    let whole = surface.read_pixels(info, &mut pixels, row, (0, 0));
    if whole { Ok(pixels) } else { Err("a frame could not be read".into()) }
}

/// The frame on `surface` as the window shows it beside how far it is.
fn small(surface: &mut Surface) -> Option<Image> {
    let (wide, high) = (surface.width() as f32, surface.height() as f32);
    let mut to = surfaces::raster_n32_premul(PREVIEW)?;
    to.canvas().scale((PREVIEW.0 as f32 / wide, PREVIEW.1 as f32 / high));
    let sampled = skia_safe::SamplingOptions::new(skia_safe::FilterMode::Linear, skia_safe::MipmapMode::Linear);
    to.canvas().draw_image_with_sampling_options(surface.image_snapshot(), (0, 0), sampled, None);
    Some(to.image_snapshot())
}
