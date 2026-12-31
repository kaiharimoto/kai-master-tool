//! A phone's camera, microphone and encoder, as Java has them (`Capture.android.kt`, `AndroidCameras.kt`, `PhoneMic.kt`,
//! `PhoneEncoder.kt`): what is asked of it, and what it tells. No device in it, so all of it is tried on a desk.
//!
//! Each thing asked has a number, and what Java tells is told by that number: what comes for one that was let go of is nobody's.
//! What is asked waits for the app's own thread, the only one that may ask Java ([`Phone::take`]); what is told is waited for by
//! whoever asked, on a thread of theirs. A video is the other way about: Java's encoder has a thread of its own, which comes for
//! each picture and each piece of the sound ([`Phone::next`]).

use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use neue_core::present::record::take::Take;
use neue_core::present::record::{encoder_pick, render_plan, yuv420};

use crate::camera::{Camera, Next, Woken};
use crate::capture::Capture;
use crate::frames::{self, Track};
use crate::microphone::{Ear, Heard, Microphone};
use crate::sound;
use crate::store::Store;
use crate::video::{Film, HANGS, Shape, Studio, Video};

/// How long one look at a line lasts: whoever waits looks up as often, to see whether they are still wanted.
const LOOKS: Duration = Duration::from_millis(100);
/// How long Java is given to say what devices there are, or how large a video it makes.
const ANSWERS: Duration = Duration::from_secs(10);
/// How long an encoder let go of is given to let go of its file.
const LETS_GO: Duration = Duration::from_secs(5);
/// How many pictures wait for whoever takes them: a camera's oldest gives way, and a video's next waits.
const WAIT: usize = 3;
/// How many pieces of the microphone's sound wait, twenty seconds of them; what is lost past them is silence in the take.
const PIECES: usize = 500;

fn looks(within: Duration) -> u128 {
    within.as_millis() / LOOKS.as_millis()
}

/// What Java tells of a thing asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Told {
    /// The devices there are, by name.
    Names(Vec<String>),
    /// It is open: a microphone's samples a second, and a camera's name.
    Open(i32, String),
    /// It would not open, or a video could not be written, and why.
    Failed(String),
    /// It gives nothing for now, and why.
    Stalls(String),
    /// It gives no more, and why.
    Gone(String),
    /// How large a video is made here.
    Size(i32, i32),
    /// The video is whole.
    Done,
    /// An encoder that was let go of has let go of its file.
    Released,
    /// Whether the system gives a microphone silence, because another app has it.
    Silenced(bool),
    /// A camera's picture, a JPEG, and when it was taken, in ns by the camera's own clock; 0 where that is not said.
    Picture(Vec<u8>, i64),
    /// A piece of the microphone's sound.
    Samples(Vec<i16>),
}

/// `Rust.takes(number, kind, value, words)`, read; none for a kind there is not. The kinds are `Takes.java`'s.
#[must_use]
pub fn told(kind: i32, value: i32, words: String) -> Option<Told> {
    Some(match kind {
        0 => Told::Names(words.split('\n').filter(|name| !name.is_empty()).map(str::to_string).collect()),
        1 => Told::Open(value, words),
        2 => Told::Failed(words),
        3 => Told::Stalls(words),
        4 => Told::Gone(words),
        5 => {
            let (width, height) = words.split_once(' ')?;
            Told::Size(width.parse().ok()?, height.parse().ok()?)
        }
        6 => Told::Done,
        7 => Told::Released,
        8 => Told::Silenced(value != 0),
        _ => return None,
    })
}

/// Something asked of Java: what, with its number and its figures; and its words.
pub type Asked = (String, String);

/// What is told of one thing asked, in its order.
#[derive(Default)]
struct Line {
    told: Mutex<VecDeque<Told>>,
    comes: Condvar,
}

/// What an encoder comes for ([`Phone::next`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Nothing yet: it comes again.
    Nothing,
    /// The next picture is in what it brought.
    Picture,
    /// So many bytes of the sound are.
    Sound(usize),
    /// There is no more: the video is to be made whole.
    End,
    /// The video is not wanted any more.
    LetGo,
}

impl Piece {
    /// As `Rust.nextOfVideo` answers it.
    #[must_use]
    pub fn number(&self) -> i32 {
        match self {
            Piece::Nothing => 0,
            Piece::Picture => -1,
            Piece::End => -2,
            Piece::LetGo => -3,
            Piece::Sound(bytes) => i32::try_from(*bytes).unwrap_or(-3),
        }
    }
}

enum Waits {
    Picture(Arc<Vec<u8>>),
    Sound(Vec<u8>),
    End,
}

/// What waits for an encoder.
struct Feed {
    size: (usize, usize),
    waits: Mutex<VecDeque<Waits>>,
    moves: Condvar,
}

/// The phone, shared by whoever asks and by the doors Java comes in by.
#[derive(Default)]
pub struct Phone {
    last: AtomicU64,
    asked: Mutex<Vec<Asked>>,
    wake: OnceLock<fn()>,
    lines: Mutex<HashMap<u64, Arc<Line>>>,
    feeds: Mutex<HashMap<u64, Arc<Feed>>>,
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Phone {
    /// The app's thread is woken by `wake` when something is asked. The first stays.
    pub fn woken_by(&self, wake: fn()) {
        let _ = self.wake.set(wake);
    }

    /// What waits to be asked, taken by the app's thread in the order it was asked.
    pub fn take(&self) -> Vec<Asked> {
        std::mem::take(&mut *held(&self.asked))
    }

    /// What Java tells of `number`.
    pub fn told(&self, number: u64, told: Told) {
        let line = held(&self.lines).get(&number).cloned();
        let Some(line) = line else { return };
        let mut waits = held(&line.told);
        // Whoever is slow has the newest pictures, and all that is said.
        let (alike, most): (fn(&Told) -> bool, _) = match told {
            Told::Picture(..) => (|one| matches!(one, Told::Picture(..)), WAIT),
            Told::Samples(_) => (|one| matches!(one, Told::Samples(_)), PIECES),
            _ => (|_| false, usize::MAX),
        };
        if waits.iter().filter(|one| alike(one)).count() >= most
            && let Some(oldest) = waits.iter().position(alike)
        {
            waits.remove(oldest);
        }
        waits.push_back(told);
        line.comes.notify_all();
    }

    fn ask(&self, first: String, second: &str) {
        held(&self.asked).push((first, second.to_string()));
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }

    /// An encoder comes for what is next of the video `number`: a picture is written into `into`, its Y, then its U, then its V,
    /// and so is a piece of the sound. It waits a tenth of a second at the most.
    pub fn next(&self, number: u64, into: &mut [u8]) -> Piece {
        let Some(feed) = held(&self.feeds).get(&number).cloned() else { return Piece::LetGo };
        let mut waits = held(&feed.waits);
        if waits.is_empty() {
            (waits, _) = feed.moves.wait_timeout(waits, LOOKS).unwrap_or_else(PoisonError::into_inner);
        }
        let next = waits.pop_front();
        drop(waits);
        feed.moves.notify_all();
        match next {
            None => Piece::Nothing,
            Some(Waits::End) => Piece::End,
            Some(Waits::Sound(sound)) => match into.get_mut(..sound.len()) {
                Some(room) => {
                    room.copy_from_slice(&sound);
                    Piece::Sound(sound.len())
                }
                None => Piece::LetGo,
            },
            Some(Waits::Picture(pixels)) => {
                if planes(&pixels, feed.size, into) {
                    Piece::Picture
                } else {
                    Piece::LetGo
                }
            }
        }
    }
}

/// `pixels`, blue, green, red and alpha, as an encoder takes them; whether there was room.
fn planes(pixels: &[u8], (width, height): (usize, usize), into: &mut [u8]) -> bool {
    let argb: Vec<u32> = pixels.chunks_exact(4).map(|p| u32::from_le_bytes([p[0], p[1], p[2], p[3]])).collect();
    let quarter = yuv420::chroma_width(width) * yuv420::chroma_height(height);
    let Some((y, rest)) = into.split_at_mut_checked(width * height) else { return false };
    let Some((u, v)) = rest.split_at_mut_checked(quarter) else { return false };
    yuv420::convert(&argb, (width, height), y, u, v).is_ok()
}

/// A thing asked for, let go of when this is dropped.
struct Asking {
    phone: Arc<Phone>,
    number: u64,
    line: Arc<Line>,
    /// Whether Java holds something for it, which it is told to let go of.
    holds: bool,
}

impl Asking {
    /// `what` asked with a number of its own, then `figures`, then `words`.
    fn new(phone: &Arc<Phone>, what: &str, figures: &str, words: &str, holds: bool) -> Self {
        let number = phone.last.fetch_add(1, Ordering::Relaxed) + 1;
        let line = Arc::<Line>::default();
        held(&phone.lines).insert(number, Arc::clone(&line));
        let space = if figures.is_empty() { "" } else { " " };
        phone.ask(format!("{what} {number}{space}{figures}"), words);
        Self { phone: Arc::clone(phone), number, line, holds }
    }

    /// The next thing told, waited for a tenth of a second at the most.
    fn next(&self) -> Option<Told> {
        let mut told = held(&self.line.told);
        if told.is_empty() {
            (told, _) = self.line.comes.wait_timeout(told, LOOKS).unwrap_or_else(PoisonError::into_inner);
        }
        told.pop_front()
    }

    /// The next thing told, waited for `within` that and for as long as it is `wanted`.
    fn answer(&self, within: Option<Duration>, wanted: &dyn Fn() -> bool) -> Result<Told, String> {
        // Counted in looks: an app the system froze for a while has not waited.
        let mut looks = within.map(looks);
        loop {
            if let Some(told) = self.next() {
                return Ok(told);
            }
            if !wanted() {
                return Err("It is no longer wanted.".into());
            }
            if let Some(left) = &mut looks {
                *left = left.checked_sub(1).ok_or("The device did not answer")?;
            }
        }
    }

    /// What was opened: its figure and its name. The person may be asked first, for as long as they take.
    fn opened(&self, wanted: &dyn Fn() -> bool) -> Result<(i32, String), String> {
        loop {
            match self.answer(None, wanted)? {
                Told::Open(value, name) => return Ok((value, name)),
                Told::Failed(why) | Told::Gone(why) => return Err(why),
                _ => {}
            }
        }
    }
}

impl Drop for Asking {
    fn drop(&mut self) {
        held(&self.phone.lines).remove(&self.number);
        if self.holds {
            self.phone.ask(format!("close {}", self.number), "");
        }
    }
}

/// A phone's or a tablet's camera, microphones and encoder.
#[derive(Clone)]
pub struct Handheld(pub Arc<Phone>);

impl Handheld {
    fn names(&self, what: &str, wanted: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        match Asking::new(&self.0, what, "", "", false).answer(Some(ANSWERS), wanted)? {
            Told::Names(names) => Ok(names),
            Told::Failed(why) => Err(why),
            _ => Err("The device answered something else".into()),
        }
    }
}

impl Capture for Handheld {
    fn cameras(&self, wanted: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        self.names("cameras", wanted)
    }

    fn camera(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Camera, String> {
        let asking = Asking::new(&self.0, "camera", "", name.unwrap_or_default(), true);
        let (_, name) = asking.opened(wanted)?;
        let source = move || match asking.next() {
            Some(Told::Picture(jpeg, 0)) => Next::Picture(jpeg),
            Some(Told::Picture(jpeg, taken)) => Next::Taken(jpeg, taken / 1_000_000),
            Some(Told::Stalls(why)) => Next::Stalls(why),
            Some(Told::Gone(why) | Told::Failed(why)) => Next::Gone(why),
            _ => Next::Waiting,
        };
        Camera::new(&name, Box::new(source), woken).map_err(|why| why.to_string())
    }

    fn microphones(&self) -> Vec<String> {
        self.names("microphones", &|| true).unwrap_or_default()
    }

    fn microphone(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Microphone, String> {
        let asking = Asking::new(&self.0, "microphone", "", name.unwrap_or_default(), true);
        let (rate, _) = asking.opened(wanted)?;
        let mut rate = Some(u32::try_from(rate).ok().filter(|rate| *rate > 0).ok_or("It gives no sound")?);
        let ear: Ear = Box::new(move || match rate.take() {
            Some(rate) => Heard::Open(rate),
            None => match asking.next() {
                Some(Told::Samples(samples)) => Heard::Samples(samples),
                Some(Told::Silenced(now)) => Heard::Silenced(now),
                Some(Told::Gone(why) | Told::Failed(why)) => Heard::Gone(why),
                _ => Heard::Waiting,
            },
        });
        Microphone::new(ear, woken).map_err(|why| why.to_string())
    }

    fn studio(&self) -> Option<Arc<dyn Studio>> {
        Some(Arc::new(self.clone()))
    }
}

impl Studio for Handheld {
    /// `PhoneEncoder.size`: a phone too old for a video this large still makes one.
    fn size(&self, (width, height): (i32, i32), wanted: &dyn Fn() -> bool) -> (i32, i32) {
        let asking = Asking::new(&self.0, "size", &format!("{width} {height}"), "", false);
        match asking.answer(Some(ANSWERS), wanted) {
            Ok(Told::Size(w, h)) if w >= 2 && h >= 2 && w % 2 == 0 && h % 2 == 0 && w <= width && h <= height => (w, h),
            _ => (width, height),
        }
    }

    /// Kotlin's phone reads no Matroska either: that is a desk's, and takes stay where they were made.
    fn film(&self, store: &Store, take: &Take, _: &dyn Fn() -> bool) -> Result<Option<Film>, String> {
        let Some(name) = take.camera.as_deref().filter(|name| store.size_of(take, name).is_some_and(|size| size > 0))
        else {
            return Ok(None);
        };
        let path = store.place(&take.presentation_id, &take.id, name)?;
        if !frames::is_frames(&path) {
            return Ok(None);
        }
        let reader = frames::Reader::open(&path).map_err(|why| why.to_string())?;
        Ok(Some(Film::Frames(Track::new(reader))))
    }

    fn video(
        &self,
        to: &Path,
        shape: &Shape,
        sound: Option<&Path>,
        wanted: &dyn Fn() -> bool,
    ) -> Result<(Box<dyn Video>, &'static str), String> {
        let (width, height) = shape.size;
        let size = (usize::try_from(width).unwrap_or(0), usize::try_from(height).unwrap_or(0));
        let to = to.to_str().ok_or("the folder's name cannot be read")?;
        let sound = sound.map(sound::Reader::open).transpose().map_err(|why| why.to_string())?.flatten();
        let (rate, channels) = sound.as_ref().map_or((0, 0), |sound| (sound.rate(), sound.channels()));
        let bitrate = encoder_pick::bitrate(width, height, shape.fps);
        let figures =
            format!("{width} {height} {} {bitrate} {rate} {channels} {}", shape.fps, encoder_pick::AUDIO_BITRATE);
        let asking = Asking::new(&self.0, "video", &figures, to, false);
        let feed = Arc::new(Feed { size, waits: Mutex::default(), moves: Condvar::new() });
        held(&self.0.feeds).insert(asking.number, Arc::clone(&feed));
        let mut video = Pulled { asking, feed, sound, fps: shape.fps, frames: 0, over: false };
        if let Err(why) = video.asking.opened(wanted) {
            // One that would not open holds no file; one that is not wanted any more may.
            video.over = wanted();
            return Err(why);
        }
        Ok((Box::new(video), encoder_pick::MEDIACODEC))
    }
}

/// A video whose pictures Java's encoder comes for.
struct Pulled {
    asking: Asking,
    feed: Arc<Feed>,
    sound: Option<sound::Reader>,
    fps: i32,
    frames: i32,
    /// Whether Java has said how it ended.
    over: bool,
}

impl Pulled {
    /// What Java said of the video's end, if it did.
    fn said(&mut self, told: Told) -> Option<Result<(), String>> {
        let ended = match told {
            Told::Done => Ok(()),
            Told::Failed(why) | Told::Gone(why) => Err(why),
            Told::Released => Err("the encoder stopped".into()),
            _ => return None,
        };
        self.over = true;
        Some(ended)
    }

    /// `piece` waiting for the encoder, once there is room.
    fn give(&mut self, piece: Waits, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        let mut left = looks(HANGS);
        loop {
            let mut waits = held(&self.feed.waits);
            // A picture is waited for with its sound: twice as many pieces as pictures.
            if waits.len() >= WAIT * 2 {
                (waits, _) = self.feed.moves.wait_timeout(waits, LOOKS).unwrap_or_else(PoisonError::into_inner);
            }
            if waits.len() < WAIT * 2 {
                waits.push_back(piece);
                self.feed.moves.notify_all();
                return Ok(());
            }
            drop(waits);
            let told = held(&self.asking.line.told).pop_front();
            if let Some(Err(why)) = told.and_then(|told| self.said(told)) {
                return Err(why);
            }
            if !wanted() {
                return Err("It is no longer wanted.".into());
            }
            left = left.checked_sub(1).ok_or("the encoder stopped answering")?;
        }
    }
}

impl Video for Pulled {
    fn picture(&mut self, pixels: &Arc<Vec<u8>>, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        let n = self.frames;
        self.frames += 1;
        self.give(Waits::Picture(Arc::clone(pixels)), wanted)?;
        let Some(sound) = &mut self.sound else { return Ok(()) };
        let through = render_plan::samples_through(n, self.fps, sound.rate());
        let samples = sound.take(through).map_err(|why| format!("The sound: {why}"))?;
        self.give(Waits::Sound(samples.iter().flat_map(|sample| sample.to_le_bytes()).collect()), wanted)
    }

    fn finish(mut self: Box<Self>, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        self.give(Waits::End, wanted)?;
        loop {
            // The pieces still waiting are encoded first.
            let told = self
                .asking
                .answer(Some(HANGS), wanted)
                .map_err(|why| if wanted() { "the encoder stopped answering".to_string() } else { why })?;
            if let Some(ended) = self.said(told) {
                return ended;
            }
        }
    }
}

impl Drop for Pulled {
    fn drop(&mut self) {
        held(&self.asking.phone.feeds).remove(&self.asking.number);
        // Its file is let go of before anybody deletes it, or begins another by the same name.
        let mut left = looks(LETS_GO);
        while !self.over && left > 0 {
            left -= 1;
            self.over = matches!(self.asking.next(), Some(Told::Released | Told::Failed(_) | Told::Done));
        }
    }
}
