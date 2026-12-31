//! A camera open (`LiveCamera`, `DeskCamera` in `present/record/DeskMedia.kt`): a thread that keeps its newest picture for
//! whoever shows it and, while a take records, writes each into the take's file at its moment.
//!
//! What goes wrong is said ([`Camera::error`]) and never ends the show: a take whose camera is pulled out keeps its slides, its
//! sound and the pictures there were.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::frames::Writer;

/// What a camera gives when it is asked for its next picture. A source answers within a tenth of a second or so, whatever its
/// device does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    /// A JPEG.
    Picture(Vec<u8>),
    /// A JPEG, and when it was taken, in ms by the camera's own clock, which begins anywhere.
    Taken(Vec<u8>, i64),
    /// Nothing yet.
    Waiting,
    /// Nothing for now, and why: it may come back by itself.
    Stalls(String),
    /// There will be no more, and why.
    Gone(String),
}

/// Where the pictures come from. Dropped, the device is let go of.
pub type Source = Box<dyn FnMut() -> Next + Send>;

/// Told at each picture, and when something is said: the window draws again.
pub type Woken = Arc<dyn Fn() + Send + Sync>;

/// The moment on the take's clock, in ms; none while the take is paused.
pub type Moment = Box<dyn Fn() -> Option<i64> + Send>;

/// How long a camera may send nothing before it is said.
const STALLS: Duration = Duration::from_secs(5);

/// How long the soonest picture of a stretch is gone by, in ms: a camera's clock runs a little fast or slow.
const STRETCH: i64 = 5_000;
/// Later than this, in ms, and it is not the machine that stood still but the camera's clock that was set.
const LATEST: i64 = 2_000;

/// How late a picture comes (LATER 72). It is stamped by the camera as it is taken and handed over a moment after; where a machine
/// stands still a while, those it kept come at once, each later than the next. The one that came soonest after it was taken says how
/// long a picture takes when nothing holds it up, and the rest are as late as they are behind that one.
#[derive(Debug, Clone, Default)]
pub struct InTime {
    /// Since when this stretch is looked at, and how far behind its clock the soonest picture of it came.
    now: Option<(i64, i64)>,
    /// The same of the stretch before.
    before: Option<i64>,
}

impl InTime {
    /// How late the picture `taken` by the camera's clock is, which came at `came` by the machine's; both in ms.
    pub fn late(&mut self, taken: i64, came: i64) -> i64 {
        let behind = came.saturating_sub(taken);
        if let Some((since, soonest)) = self.now
            && came - since >= STRETCH
        {
            (self.now, self.before) = (None, Some(soonest));
        }
        let soonest = self.now.map(|(_, soonest)| soonest).into_iter().chain(self.before).min().unwrap_or(behind);
        if behind.saturating_sub(soonest) > LATEST {
            *self = Self::default();
        }
        let (since, own) = self.now.unwrap_or((came, behind));
        let own = own.min(behind);
        self.now = Some((since, own));
        behind - self.before.map_or(own, |before| before.min(own))
    }
}

/// A picture, and which one it is: two with one number are the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    /// 1 for the first.
    pub number: u64,
    /// Its bytes, a JPEG's.
    pub jpeg: Arc<[u8]>,
}

struct Shared {
    running: AtomicBool,
    newest: Mutex<Option<Picture>>,
    error: Mutex<Option<String>>,
    /// Apart from the picture: a disk that is slow never holds up whoever shows it.
    file: Mutex<Option<(Writer, Moment)>>,
}

fn held<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `LiveCamera`. Closed when it is dropped.
pub struct Camera {
    name: String,
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl Camera {
    /// The camera `name`, whose pictures `source` gives.
    pub fn new(name: &str, source: Source, woken: Woken) -> std::io::Result<Self> {
        Self::stalling(name, source, woken, STALLS)
    }

    /// The same, said to have stalled after `stalls`.
    pub fn stalling(name: &str, source: Source, woken: Woken, stalls: Duration) -> std::io::Result<Self> {
        let shared = Arc::new(Shared {
            running: AtomicBool::new(true),
            newest: Mutex::default(),
            error: Mutex::default(),
            file: Mutex::default(),
        });
        let own = Arc::clone(&shared);
        let thread = std::thread::Builder::new().name("the camera".into());
        let thread = thread.spawn(move || own.run(source, &*woken, stalls))?;
        Ok(Self { name: name.to_string(), shared, thread: Some(thread) })
    }

    /// Its name, as the system gives it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The newest picture; none until the first.
    #[must_use]
    pub fn picture(&self) -> Option<Picture> {
        held(&self.shared.newest).clone()
    }

    /// What went wrong, in words; none while it works.
    #[must_use]
    pub fn error(&self) -> Option<String> {
        held(&self.shared.error).clone()
    }

    /// `startRecording`: each picture from now on written into a file at `path`, at its `moment`.
    pub fn record(&self, path: &Path, moment: Moment) -> std::io::Result<()> {
        let writer = Writer::new(path)?;
        *held(&self.shared.file) = Some((writer, moment));
        Ok(())
    }

    /// `stopRecording()`: the file finished and closed when this returns. It may wait on the disk.
    pub fn stop_recording(&self) {
        self.stop(Writer::close);
    }

    /// The same for a take that ended at `end` on its clock: its file holds no picture past it.
    pub fn stop_recording_at(&self, end: i64) {
        self.stop(|writer| writer.close_at(end));
    }

    fn stop(&self, closes: impl FnOnce(Writer) -> std::io::Result<()>) {
        let file = held(&self.shared.file).take();
        if let Some(Err(why)) = file.map(|(writer, _)| closes(writer)) {
            *held(&self.shared.error) = Some(broken(&why));
        }
    }

    /// Whether its pictures are being written.
    #[must_use]
    pub fn recording(&self) -> bool {
        held(&self.shared.file).is_some()
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        self.shared.running.store(false, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            // It looks up within a tenth of a second, and lets the device go as it ends.
            let _ = thread.join();
        }
        self.stop_recording();
    }
}

fn broken(why: &std::io::Error) -> String {
    format!("The camera's file: {why}")
}

impl Shared {
    fn say(&self, words: Option<String>) {
        *held(&self.error) = words;
    }

    fn run(&self, mut source: Source, woken: &(dyn Fn() + Send + Sync), stalls: Duration) {
        let (mut number, mut last, mut stalled) = (0, Instant::now(), false);
        let (began, mut in_time) = (Instant::now(), InTime::default());
        while self.running.load(Ordering::Acquire) {
            let (next, late) = match source() {
                Next::Taken(jpeg, taken) => {
                    let came = i64::try_from(began.elapsed().as_millis()).unwrap_or(i64::MAX);
                    (Next::Picture(jpeg), in_time.late(taken, came))
                }
                next => (next, 0),
            };
            match next {
                Next::Picture(jpeg) | Next::Taken(jpeg, _) => {
                    number += 1;
                    last = Instant::now();
                    if std::mem::take(&mut stalled) {
                        self.say(None);
                    }
                    self.keep(&jpeg, late);
                    *held(&self.newest) = Some(Picture { number, jpeg: jpeg.into() });
                    woken();
                }
                Next::Waiting if !stalled && last.elapsed() >= stalls => {
                    stalled = true;
                    self.say(Some("The camera sends no picture.".into()));
                    woken();
                }
                Next::Waiting => {}
                Next::Stalls(why) => {
                    stalled = true;
                    self.say(Some(why));
                    woken();
                }
                Next::Gone(why) => {
                    self.say(Some(format!("The camera stopped: {why}")));
                    woken();
                    break;
                }
            }
        }
    }

    /// Into the take's file, at the moment it was taken: `late` ms ago. One that cannot be written ends the file as it stands, and it is said.
    fn keep(&self, jpeg: &[u8], late: i64) {
        let mut file = held(&self.file);
        let Some((writer, moment)) = file.as_mut() else { return };
        // One taken before the take began is no picture of it.
        let Some(at) = moment().map(|now| now - late).filter(|at| *at >= 0) else { return };
        if let Err(why) = writer.write(jpeg, at) {
            *file = None;
            self.say(Some(broken(&why)));
        }
    }
}
