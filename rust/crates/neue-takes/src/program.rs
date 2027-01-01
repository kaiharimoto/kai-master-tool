//! `FFmpeg`, run as a program beside the app and spoken to over pipes: the files bytedeco builds and Kotlin's app ships, LGPL
//! v3, never a build with the GPL's parts in it. Whoever wants another puts it in this one's place.
//!
//! It writes a take's video and reads the camera's file of a take Kotlin's app recorded ([`crate::video`]), and opens a desk's cameras (`CameraInput`, `Capture.jvm.kt`): `DirectShow` on Windows, `AVFoundation` on a Mac and
//! `Video4Linux` on Linux, and hands each picture over as a JPEG.

use std::collections::VecDeque;
use std::io::{self, BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use neue_core::kotlin;
use neue_core::present::record::camera_names::{self, Device};
use neue_core::present::record::encoder_pick;

use crate::camera::{Next, Source};
use crate::frames::MOST_BYTES;

/// How long a camera is given for its first picture, as each of [`ASKS`] is tried. The first is the one that nearly every camera answers, and
/// it may take its time: a phone used as one over the air, a camera that wakes, or a Mac that asks whether the app may have it, with the
/// person still reading the question. Ended too soon it was asked for from the start again, three times, and given up (B1606).
const OPENS: [Duration; 3] = [Duration::from_mins(1), Duration::from_secs(10), Duration::from_secs(10)];
/// How long the cameras are given to be listed.
const LISTS: Duration = Duration::from_secs(10);
/// How often a wait looks up.
pub(crate) const LOOKS: Duration = Duration::from_millis(50);
/// How much of what it says is kept.
const LINES: usize = 200;
/// How much of why it ended is said, in letters.
const LONGEST: usize = 200;

/// The program, where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Program {
    path: PathBuf,
}

impl Program {
    /// The one in `folder`, a whole path inside the app's own, if it is there: never one found by its name alone.
    #[must_use]
    pub fn at(folder: &Path) -> Option<Self> {
        let path = folder.join(format!("ffmpeg{}", std::env::consts::EXE_SUFFIX));
        (path.is_absolute() && path.is_file()).then_some(Self { path })
    }

    pub(crate) fn command(&self) -> Command {
        let mut command = Command::new(&self.path);
        command.args(["-hide_banner", "-nostdin"]).stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW: a program with no window of its own would open a console's.
            command.creation_flags(0x0800_0000);
        }
        command
    }

    /// `devices()`: the cameras of `os` (`EncoderPick`'s names for the systems), asked of the program where only it can say.
    ///
    /// # Errors
    ///
    /// Why they could not be listed, in words.
    pub fn cameras(&self, os: &str, wanted: &dyn Fn() -> bool) -> Result<Vec<Device>, String> {
        if os == encoder_pick::LINUX {
            return Ok(camera_names::video4linux(&nodes(Path::new("/sys/class/video4linux"), Path::new("/dev"))));
        }
        let said = |why: io::Error| format!("The cameras could not be listed: {why}");
        let mut command = self.command();
        let name = if os == encoder_pick::WINDOWS { "dummy" } else { "" };
        command.args(["-f", format(os), "-list_devices", "true", "-i", name]).stdout(Stdio::null());
        let mut running = Running::new(command).map_err(said)?;
        // It lists them, fails to open what it was given, and ends: how it ends says nothing.
        let ended = running.ended(LISTS, wanted).map_err(said)?;
        if !ended {
            return Err("The cameras could not be listed: nothing answered".into());
        }
        let log = running.words();
        Ok(if os == encoder_pick::WINDOWS {
            camera_names::dshow(&log, false)
        } else {
            camera_names::avfoundation(&log)
        })
    }

    /// `CameraInput.open(os, input)`: the camera's pictures, once the first has come: at 1280 by 720 and 30 a second, else at
    /// its own size, else as it gives them.
    ///
    /// # Errors
    ///
    /// Why it would not open, in the program's own words, or that it is no longer `wanted`.
    pub fn camera(&self, os: &str, input: &str, wanted: &dyn Fn() -> bool) -> Result<Source, String> {
        let mut why = String::new();
        for (asks, opens) in ASKS.into_iter().zip(OPENS) {
            let mut command = self.command();
            command.args(camera_arguments(os, input, asks)).stdout(Stdio::piped());
            let mut running = Running::new(command).map_err(|why| why.to_string())?;
            let pictures = running.pictures().map_err(|why| why.to_string())?;
            let until = Instant::now() + opens;
            loop {
                if !wanted() {
                    return Err("It is no longer wanted.".into());
                }
                match pictures.recv_timeout(LOOKS) {
                    Ok(first) => return Ok(source(first, pictures, running)),
                    Err(RecvTimeoutError::Timeout) if Instant::now() < until => {}
                    Err(RecvTimeoutError::Timeout) => {
                        why = "it sent no picture".into();
                        break;
                    }
                    Err(RecvTimeoutError::Disconnected) => {
                        why = running.why();
                        break;
                    }
                }
            }
        }
        Err(why)
    }
}

/// `CameraInput.format(os)`.
fn format(os: &str) -> &'static str {
    match os {
        encoder_pick::WINDOWS => "dshow",
        encoder_pick::MAC => "avfoundation",
        _ => "video4linux2",
    }
}

/// What a camera is asked for, in turn: it refuses a size or a rate it has not got.
const ASKS: [&[&str]; 3] = [&["-video_size", "1280x720", "-framerate", "30"], &["-framerate", "30"], &[]];

/// Each picture's own time said beside it, in ms, where the errors go: `frame:7 pts:233`. The stream has none in it.
const TIMES: &str = r"settb=1/1000,metadata=mode=add:key=at:value=1,metadata=mode=print:file=pipe\\:2:direct=1";

/// Whether [`TIMES`] says `line`, and not what went wrong.
fn is_time(line: &str) -> bool {
    line == "at=1" || line.starts_with("frame:")
}

/// The number and the time of the picture `line` says; none where the picture has no time.
fn time(line: &str) -> Option<(u64, i64)> {
    let mut words = line.strip_prefix("frame:")?.split(' ').filter(|word| !word.is_empty());
    let number = words.next()?.parse().ok()?;
    Some((number, words.next()?.strip_prefix("pts:")?.parse().ok()?))
}

/// What the program is told to open `input` with, asking `asks` of it, and to hand its pictures over one by one.
#[must_use]
pub fn camera_arguments<'a>(os: &str, input: &'a str, asks: &[&'a str]) -> Vec<&'a str> {
    let mut all = vec!["-loglevel", "error", "-fflags", "nobuffer", "-f", format(os)];
    all.extend(asks);
    all.extend([
        "-i",
        input,
        "-an",
        "-fps_mode",
        "passthrough",
        "-vf",
        TIMES,
        "-c:v",
        "mjpeg",
        "-q:v",
        "3",
        "-pix_fmt",
        "yuvj420p",
    ]);
    all.extend(["-flush_packets", "1", "-f", "mpjpeg", "pipe:1"]);
    all
}

/// Linux's cameras, each node with its name.
fn nodes(names: &Path, devices: &Path) -> Vec<(String, String)> {
    let all = std::fs::read_dir(names).into_iter().flatten().flatten();
    let all = all.filter_map(|entry| Some((entry.file_name().into_string().ok()?, entry.path().join("name"))));
    let there = all.filter(|(node, _)| devices.join(node).exists());
    there.map(|(node, name)| (node.clone(), std::fs::read_to_string(name).unwrap_or(node))).collect()
}

fn source(first: Vec<u8>, pictures: Receiver<Vec<u8>>, mut running: Running) -> Source {
    let (mut first, mut number, mut told) = (Some(first), 0, true);
    let times = running.times.take();
    Box::new(move || {
        let picture = match first.take().map_or_else(|| pictures.recv_timeout(LOOKS), Ok) {
            Ok(picture) => picture,
            Err(RecvTimeoutError::Timeout) => return Next::Waiting,
            Err(RecvTimeoutError::Disconnected) => return Next::Gone(running.why()),
        };
        // Its time is said before it is encoded, by another way. One that says none is not waited for again.
        let of = number;
        number += 1;
        let wait = if told { LOOKS } else { Duration::ZERO };
        let own = times
            .as_ref()
            .and_then(|times| std::iter::from_fn(|| times.recv_timeout(wait).ok()).find(|(number, _)| *number >= of));
        told = own.is_some();
        match own.filter(|(number, _)| *number == of) {
            Some((_, at)) => Next::Taken(picture, at),
            None => Next::Picture(picture),
        }
    })
}

/// The program at work. Dropped, it is ended, and what it held is let go of.
pub(crate) struct Running {
    pub(crate) child: Child,
    said: Arc<Mutex<VecDeque<String>>>,
    listener: Option<std::thread::JoinHandle<()>>,
    /// Each picture's number and its time, as it says them.
    times: Option<Receiver<(u64, i64)>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Running {
    pub(crate) fn new(mut command: Command) -> io::Result<Self> {
        let mut child = command.stderr(Stdio::piped()).spawn()?;
        let (said, errors) = (Arc::new(Mutex::new(VecDeque::new())), child.stderr.take());
        let (tells, times) = channel();
        let mut running = Self { child, said: Arc::clone(&said), listener: None, times: Some(times) };
        if let Some(errors) = errors {
            // Read as it comes: a pipe nobody reads fills, and the program waits on it for ever.
            let listen = move || {
                let mut errors = BufReader::new(errors);
                let mut line = Vec::new();
                while matches!((&mut errors).take(4_096).read_until(b'\n', &mut line), Ok(1..)) {
                    let words = String::from_utf8_lossy(&line);
                    let words = kotlin::trim_end(&words);
                    if is_time(words) {
                        // Whoever does not ask for them has let go of the other end.
                        let _ = time(words).map(|time| tells.send(time));
                    } else {
                        let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
                        if said.len() == LINES {
                            said.pop_front();
                        }
                        said.push_back(words.to_string());
                    }
                    line.clear();
                }
            };
            running.listener = Some(std::thread::Builder::new().name("what FFmpeg says".into()).spawn(listen)?);
        }
        Ok(running)
    }

    /// Whether it ended by itself within `most`, or stopped being waited for.
    pub(crate) fn ended(&mut self, most: Duration, wanted: &dyn Fn() -> bool) -> io::Result<bool> {
        let until = Instant::now() + most;
        while self.child.try_wait()?.is_none() {
            if Instant::now() >= until || !wanted() {
                return Ok(false);
            }
            std::thread::sleep(LOOKS);
        }
        Ok(true)
    }

    /// All it said, once it has ended.
    fn words(&mut self) -> String {
        if let Some(listener) = self.listener.take() {
            let _ = listener.join();
        }
        let said = self.said.lock().unwrap_or_else(PoisonError::into_inner);
        said.iter().cloned().collect::<Vec<_>>().join("\n")
    }

    /// Why it ended: the first thing it said, without who in it said so, and no longer than a note is read.
    pub(crate) fn why(&mut self) -> String {
        // Its pictures are over, so it is ending: it is not left to linger.
        let _ = self.ended(Duration::from_secs(1), &|| true);
        let _ = self.child.kill();
        let words = self.words();
        if let Some(library) = lacking(&words) {
            return format!("FFmpeg cannot start without {library}, which is not on this computer");
        }
        let first = words.lines().find(|line| !kotlin::is_blank(line));
        let bare =
            first.map(|line| line.strip_prefix('[').and_then(|rest| rest.split_once("] ")).map_or(line, |(_, it)| it));
        bare.map_or_else(|| "it ended".to_string(), |line| line.chars().take(LONGEST).collect())
    }

    /// Its pictures as they come, two kept waiting at the most.
    pub(crate) fn pictures(&mut self) -> io::Result<Receiver<Vec<u8>>> {
        let from = self.child.stdout.take().ok_or_else(|| io::Error::other("it has nothing to read from"))?;
        let (to, pictures) = sync_channel(2);
        let read = move || {
            let mut from = BufReader::with_capacity(1 << 16, from);
            while let Ok(Some(picture)) = next_picture(&mut from) {
                if to.send(picture).is_err() {
                    break;
                }
            }
        };
        std::thread::Builder::new().name("the camera's pictures".into()).spawn(read)?;
        Ok(pictures)
    }
}

/// The library a program that never started was missing, as Linux's loader and the Mac's say it. The app's own package asks for
/// every one, so this is somebody who unpacked it on another Linux.
fn lacking(words: &str) -> Option<&str> {
    let rest = words
        .split_once("error while loading shared libraries: ")
        .or_else(|| words.split_once("Library not loaded: "))?;
    let path = rest.1.split([':', '\n']).next()?;
    path.rsplit('/').next().filter(|name| !name.is_empty())
}

/// The next picture of `FFmpeg`'s `mpjpeg`: a line that parts it from the last, its kind, its length, an empty line and its
/// bytes. None at the end.
///
/// # Errors
///
/// A stream cut short, or one that is not this.
pub fn next_picture(from: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut length = None;
    let mut line = Vec::new();
    loop {
        line.clear();
        if from.by_ref().take(1_024).read_until(b'\n', &mut line)? == 0 {
            return Ok(None);
        }
        let words = String::from_utf8_lossy(&line);
        let words = kotlin::trim(&words);
        if let Some((name, value)) = words.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = kotlin::trim(value).parse::<usize>().ok().filter(|length| *length <= MOST_BYTES);
                if length.is_none() {
                    return Err(io::Error::other(format!("a picture of {} bytes", kotlin::trim(value))));
                }
            }
        } else if let Some(length) = length.filter(|_| words.is_empty()) {
            let mut picture = vec![0; length];
            from.read_exact(&mut picture)?;
            return Ok(Some(picture));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_library_that_is_not_there_is_named() {
        let linux = "/opt/a/ffmpeg: error while loading shared libraries: libva.so.2: cannot open shared object file: No such file";
        assert_eq!(lacking(linux), Some("libva.so.2"));
        assert_eq!(
            lacking("dyld[7]: Library not loaded: @rpath/libmade.62.dylib\n  Referenced from: x"),
            Some("libmade.62.dylib")
        );
        assert_eq!(lacking("[in#0] Error opening input: No such device"), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_program_that_cannot_start_says_what_it_lacks() {
        let mut command = Command::new("sh");
        command
            .args(["-c", "echo 'ffmpeg: error while loading shared libraries: libva.so.2: cannot open' >&2; exit 127"]);
        let mut running = Running::new(command).expect("a shell");
        assert_eq!(running.why(), "FFmpeg cannot start without libva.so.2, which is not on this computer");
    }

    #[test]
    fn linuxs_cameras_are_those_whose_device_is_there() {
        let dir = tempfile::tempdir().expect("a folder");
        let (names, devices) = (dir.path().join("sys"), dir.path().join("dev"));
        for (node, name, there) in
            [("video0", "Made-up eye\n", true), ("video1", "Gone\n", false), ("video2", "", true)]
        {
            std::fs::create_dir_all(names.join(node)).expect("a node");
            if !name.is_empty() {
                std::fs::write(names.join(node).join("name"), name).expect("its name");
            }
            std::fs::create_dir_all(&devices).expect("a folder");
            if there {
                std::fs::write(devices.join(node), "").expect("its device");
            }
        }
        let cameras = camera_names::video4linux(&nodes(&names, &devices));
        let cameras: Vec<_> = cameras.iter().map(|it| (it.name.as_str(), it.input.as_str())).collect();
        assert_eq!(cameras, [("Made-up eye", "/dev/video0"), ("video2", "/dev/video2")]);
        assert_eq!(nodes(&dir.path().join("none"), &devices), []);
    }
}
