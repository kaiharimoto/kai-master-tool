//! A take's video (`VideoEncoder`, `CameraTrack` in `TakeRenderer.kt`): the pictures drawn for it handed to `FFmpeg` one by one, with
//! the take's sound beside them, and written as an MP4 by the first encoder the system has; and the take's camera read back.
//!
//! Nothing here waits for the program without looking up: one that hangs, or a video that is not wanted any more, is ended.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::{Duration, Instant};

use neue_core::present::record::take::Take;
use neue_core::present::record::{encoder_pick, render_plan};

use crate::frames::{self, Track};
use crate::program::{LOOKS, Program, Running};
use crate::sound;
use crate::store::Store;

/// What makes videos on a system, and reads a take's camera back for them. Each of these takes as long as it takes, on a thread of
/// the caller's, and ends within a tenth of a second or so once it is no longer `wanted`.
pub trait Studio: Send + Sync {
    /// How large the video is made here, that is to be `size`: no larger, and even both ways.
    fn size(&self, size: (i32, i32), wanted: &dyn Fn() -> bool) -> (i32, i32) {
        let _ = wanted;
        size
    }

    /// The camera of `take` in `store`, to be read from its start, or none where it has none.
    ///
    /// # Errors
    ///
    /// It does not read.
    fn film(&self, store: &Store, take: &Take, wanted: &dyn Fn() -> bool) -> Result<Option<Film>, String>;

    /// A video begun at `to`, over what is there, with the sound in the WAV at `sound`; and its encoder's name.
    ///
    /// # Errors
    ///
    /// No encoder opens, or the sound does not read.
    fn video(
        &self,
        to: &Path,
        shape: &Shape,
        sound: Option<&Path>,
        wanted: &dyn Fn() -> bool,
    ) -> Result<(Box<dyn Video>, &'static str), String>;
}

/// A video being written. Dropped before its end, what there is of the file is no video.
pub trait Video {
    /// The next picture, its pixels blue, green, red and alpha.
    ///
    /// # Errors
    ///
    /// It cannot be written, or is no longer `wanted`.
    fn picture(&mut self, pixels: &Arc<Vec<u8>>, wanted: &dyn Fn() -> bool) -> Result<(), String>;

    /// The video's end: whole in its file when this returns.
    ///
    /// # Errors
    ///
    /// Why it is not.
    fn finish(self: Box<Self>, wanted: &dyn Fn() -> bool) -> Result<(), String>;
}

/// A desk's: `FFmpeg`, with the encoders of `os`.
pub struct Cutting {
    /// `EncoderPick`'s name for the system.
    pub os: &'static str,
    /// The program.
    pub program: Program,
}

impl Studio for Cutting {
    fn film(&self, store: &Store, take: &Take, wanted: &dyn Fn() -> bool) -> Result<Option<Film>, String> {
        self.program.film(store, take, wanted)
    }

    fn video(
        &self,
        to: &Path,
        shape: &Shape,
        sound: Option<&Path>,
        wanted: &dyn Fn() -> bool,
    ) -> Result<(Box<dyn Video>, &'static str), String> {
        let codec = self.program.encoder(self.os, shape, wanted)?;
        let video = self.program.write_video(to, codec, shape, sound).map_err(|why| why.to_string())?;
        Ok((Box::new(video), codec))
    }
}

/// How long an encoder is given to show that it opens.
const OPENS: Duration = Duration::from_secs(20);
/// How long the program may take over what it was last given, a picture or the video's end, before it is said to hang.
pub(crate) const HANGS: Duration = Duration::from_mins(2);

/// What a video is made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// Its pictures' width and height.
    pub size: (i32, i32),
    /// How many a second.
    pub fps: i32,
    /// How many in all.
    pub frames: i32,
}

/// What the program is told of the video's own encoder.
fn encoder_arguments(codec: &str, shape: &Shape) -> Vec<String> {
    let bitrate = encoder_pick::bitrate(shape.size.0, shape.size.1, shape.fps);
    let mut all = vec!["-c:v".to_string(), codec.to_string()];
    all.extend(["-pix_fmt".to_string(), encoder_pick::pixel_format(codec).to_string()]);
    all.extend(["-b:v".to_string(), bitrate.to_string(), "-g".to_string(), (shape.fps * 2).to_string()]);
    all.extend(
        encoder_pick::options(codec).iter().flat_map(|(name, value)| [format!("-{name}"), (*value).to_string()]),
    );
    all
}

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(ToString::to_string).collect()
}

/// What the program is told to write the video with: its pictures from its input, the sound from the take's own file.
fn arguments(codec: &str, shape: &Shape, sound: Option<(&str, &sound::Reader)>, to: &str) -> Vec<String> {
    let (size, fps) = (format!("{}x{}", shape.size.0, shape.size.1), shape.fps.to_string());
    let mut all = words(&["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgra", "-video_size", &size]);
    all.extend(words(&["-framerate", &fps, "-i", "pipe:0"]));
    if let Some((path, sound)) = sound {
        // As samples, by what its header is read to say here: a take cut off has a header that says nothing of its length.
        let (start, samples) = sound.samples();
        let layout = if sound.channels() == 1 { "mono".to_string() } else { format!("{}c", sound.channels()) };
        let rate = sound.rate().to_string();
        all.extend(words(&["-skip_initial_bytes", &start.to_string(), "-f", "s16le", "-sample_rate", &rate]));
        all.extend(words(&["-ch_layout", &layout, "-i", path, "-map", "0:v", "-map", "1:a"]));
        // Silence past its end, as long as there are pictures.
        all.extend(words(&["-af", &format!("atrim=end_sample={samples},apad")]));
        let (rate, bitrate) = (encoder_pick::AUDIO_RATE.to_string(), encoder_pick::AUDIO_BITRATE.to_string());
        all.extend(words(&["-c:a", encoder_pick::audio_codec(codec), "-ar", &rate, "-b:a", &bitrate]));
    }
    all.extend(encoder_arguments(codec, shape));
    let millionths = i64::from(shape.frames) * 1_000_000 / i64::from(shape.fps.max(1));
    all.extend(words(&["-t", &format!("{}.{:06}", millionths / 1_000_000, millionths % 1_000_000)]));
    all.extend(words(&["-f", encoder_pick::container(codec), to]));
    all
}

impl Program {
    /// `EncoderPick.pick`: the first of the encoders of `os` that opens for such a video, asked to make a picture of nothing.
    ///
    /// # Errors
    ///
    /// None does, and why of each; or it is no longer `wanted`.
    pub fn encoder(&self, os: &str, shape: &Shape, wanted: &dyn Fn() -> bool) -> Result<&'static str, String> {
        let mut tried = Vec::new();
        for codec in encoder_pick::order(os).iter().filter(|codec| !encoder_pick::NEVER.contains(codec)) {
            let picture = format!("color=size={}x{}:rate={}", shape.size.0, shape.size.1, shape.fps);
            let mut command = self.command();
            command.args(["-loglevel", "error", "-f", "lavfi", "-i", &picture, "-frames:v", "2"]);
            command.args(encoder_arguments(codec, shape)).args(["-f", "null", "-"]).stdout(Stdio::null());
            let mut running = Running::new(command).map_err(|why| why.to_string())?;
            let ended = running.ended(OPENS, wanted).map_err(|why| why.to_string())?;
            if !wanted() {
                return Err("It is no longer wanted.".into());
            }
            if ended && running.child.wait().is_ok_and(|status| status.success()) {
                return Ok(codec);
            }
            let why = if ended { running.why() } else { "nothing answered".into() };
            tried.push(format!("{codec} ({})", why.chars().take(80).collect::<String>()));
        }
        Err(format!("No video encoder would open here: {}", tried.join("; ")))
    }

    /// A video begun at `to`, over what is there: `codec`'s, with the sound in the WAV at `sound`.
    ///
    /// # Errors
    ///
    /// The program would not start, or the sound does not read.
    pub fn write_video(&self, to: &Path, codec: &str, shape: &Shape, sound: Option<&Path>) -> io::Result<Encoder> {
        let named = |path: &Path| {
            path.to_str().map(str::to_string).ok_or_else(|| io::Error::other("the folder's name cannot be read"))
        };
        let sound = match sound {
            Some(path) => {
                sound::Reader::open(path)?.map(|sound| Ok::<_, io::Error>((named(path)?, sound))).transpose()?
            }
            None => None,
        };
        let sound = sound.as_ref().map(|(path, sound)| (path.as_str(), sound));
        let mut command = self.command();
        command.args(arguments(codec, shape, sound, &named(to)?)).stdin(Stdio::piped()).stdout(Stdio::null());
        let mut running = Running::new(command)?;
        let mut into = running.child.stdin.take().ok_or_else(|| io::Error::other("it has nothing to write to"))?;
        // Handed over on a thread of its own: a program that hangs is not waited for by whoever draws.
        let (pictures, given) = sync_channel::<Arc<Vec<u8>>>(2);
        let hands = move || {
            while let Ok(picture) = given.recv() {
                if into.write_all(&picture).is_err() {
                    break;
                }
            }
        };
        std::thread::Builder::new().name("a video's pictures".into()).spawn(hands)?;
        Ok(Encoder { running, pictures: Some(pictures) })
    }

    /// The camera of `take` in `store`, to be read from its start, or none where it has none.
    ///
    /// # Errors
    ///
    /// It does not read, or it is no longer `wanted`.
    pub fn film(&self, store: &Store, take: &Take, wanted: &dyn Fn() -> bool) -> Result<Option<Film>, String> {
        let Some(name) = take.camera.as_deref().filter(|name| store.size_of(take, name).is_some_and(|size| size > 0))
        else {
            return Ok(None);
        };
        let path = store.place(&take.presentation_id, &take.id, name)?;
        if frames::is_frames(&path) {
            let reader = frames::Reader::open(&path).map_err(|why| why.to_string())?;
            return Ok(Some(Film::Frames(Track::new(reader))));
        }
        self.matroska(&path, wanted).map(Some)
    }

    /// A camera's file Kotlin's desktop app wrote (`camera.mkv`): the moments of its pictures, and then the pictures.
    fn matroska(&self, path: &Path, wanted: &dyn Fn() -> bool) -> Result<Film, String> {
        let said = |why: io::Error| format!("The camera's file could not be read: {why}");
        let reads = |to: &str| {
            let mut command = self.command();
            // Its moments are the take's own, and are not moved to begin at nothing.
            command.args(["-loglevel", "error", "-copyts", "-f", "matroska", "-i"]).arg(path);
            command.args(["-map", "0:v:0", "-c", "copy", "-f", to, "pipe:1"]).stdout(Stdio::piped());
            Running::new(command)
        };
        let mut running = reads("mkvtimestamp_v2").map_err(said)?;
        let from = running.child.stdout.take().ok_or("The camera's file could not be read.")?;
        let (to, moments) = sync_channel(1);
        let read = move || {
            let mut text = String::new();
            // An hour of it is a megabyte.
            let _ = from.take(64 << 20).read_to_string(&mut text);
            let _ = to.send(text);
        };
        std::thread::Builder::new().name("a camera's moments".into()).spawn(read).map_err(said)?;
        let until = Instant::now() + HANGS;
        let text = loop {
            match moments.recv_timeout(LOOKS) {
                Ok(text) => break text,
                Err(RecvTimeoutError::Timeout) if wanted() && Instant::now() < until => {}
                Err(_) => return Err("The camera's file could not be read: nothing answered".into()),
            }
        };
        let moments: Vec<i64> =
            text.lines().filter_map(|line| Some(line.parse::<f64>().ok()?.round() as i64)).collect();
        if moments.is_empty() {
            return Err(format!("The camera's file could not be read: {}", running.why()));
        }
        let mut running = reads("mpjpeg").map_err(said)?;
        let pictures = running.pictures().map_err(said)?;
        Ok(Film::Matroska(Matroska { moments, next: 0, pictures, _running: running }))
    }
}

/// A take's camera, read front to back as the video's frames ask for its pictures.
pub enum Film {
    /// The app's own file.
    Frames(Track),
    /// Kotlin's desktop app's.
    Matroska(Matroska),
}

/// A Matroska file being read by the program.
pub struct Matroska {
    moments: Vec<i64>,
    next: usize,
    pictures: Receiver<Vec<u8>>,
    _running: Running,
}

impl Film {
    /// `advanceTo(atMs)`: the newest picture at or before `at`, a JPEG, when it is a new one; none while the last stands.
    ///
    /// # Errors
    ///
    /// The file does not read on.
    pub fn advance_to(&mut self, at: i64, wanted: &dyn Fn() -> bool) -> Result<Option<Vec<u8>>, String> {
        let film = match self {
            Film::Frames(track) => return track.advance_to(at).map_err(|why| why.to_string()),
            Film::Matroska(film) => film,
        };
        let mut chosen = None;
        while render_plan::advance_camera(film.moments.get(film.next).copied(), at) {
            film.next += 1;
            let until = Instant::now() + HANGS;
            chosen = loop {
                match film.pictures.recv_timeout(LOOKS) {
                    Ok(picture) => break Some(picture),
                    Err(RecvTimeoutError::Timeout) if wanted() && Instant::now() < until => {}
                    Err(RecvTimeoutError::Timeout) => return Err("The camera's file could not be read on.".into()),
                    // A file cut off has a moment more than it has pictures: the last stands.
                    Err(RecvTimeoutError::Disconnected) => {
                        film.moments.truncate(film.next);
                        break chosen;
                    }
                }
            };
        }
        Ok(chosen)
    }
}

/// A video being written by the program, which is ended when this is dropped.
pub struct Encoder {
    running: Running,
    pictures: Option<SyncSender<Arc<Vec<u8>>>>,
}

impl Video for Encoder {
    fn picture(&mut self, pixels: &Arc<Vec<u8>>, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        let until = Instant::now() + HANGS;
        let mut picture = Arc::clone(pixels);
        loop {
            let Some(pictures) = &self.pictures else { return Err("The video is over.".into()) };
            match pictures.try_send(picture) {
                Ok(()) => return Ok(()),
                Err(TrySendError::Disconnected(_)) => return Err(self.running.why()),
                Err(TrySendError::Full(back)) => picture = back,
            }
            if !wanted() {
                return Err("It is no longer wanted.".into());
            }
            if Instant::now() >= until {
                return Err("the encoder stopped answering".into());
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn finish(mut self: Box<Self>, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        drop(self.pictures.take());
        if !self.running.ended(HANGS, wanted).map_err(|why| why.to_string())? {
            return Err(if wanted() { "the encoder stopped answering" } else { "It is no longer wanted." }.into());
        }
        if self.running.child.wait().is_ok_and(|status| status.success()) { Ok(()) } else { Err(self.running.why()) }
    }
}
