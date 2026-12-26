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
        while self.running.load(Ordering::Acquire) {
            match source() {
                Next::Picture(jpeg) => {
                    number += 1;
                    last = Instant::now();
                    if std::mem::take(&mut stalled) {
                        self.say(None);
                    }
                    self.keep(&jpeg);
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

    /// Into the take's file. One that cannot be written ends the file as it stands, and it is said.
    fn keep(&self, jpeg: &[u8]) {
        let mut file = held(&self.file);
        let Some((writer, moment)) = file.as_mut() else { return };
        let Some(at) = moment() else { return };
        if let Err(why) = writer.write(jpeg, at) {
            *file = None;
            self.say(Some(broken(&why)));
        }
    }
}
