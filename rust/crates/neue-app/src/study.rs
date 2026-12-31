//! What a course's study needs of this computer (`neue_pages::study::ways`): the person's own browser, a model of its own for
//! each step, the clock and the log.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::sync::Arc;
use std::time::Duration;

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_core::ai::voice::pcm;
use neue_core::ai::voice::voice_model::VoiceModel;
use neue_core::kotlin;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_net::browser::{self, Asked, Browser, Launch, STOPPED, finder};
use neue_net::live::Stop;
use neue_pages::library::now;
use neue_pages::places;
use neue_pages::study::halt::{Also, Halt};
use neue_pages::study::ways::{Model, Wanted, Ways};
use neue_profile::DataRoot;
use neue_runs::apart::Apart;
use neue_sound::desk::{Clip, Transcriber};
use neue_sound::mic::{Mic, Owner};
use neue_sound::models::Models;
use neue_store::secrets::Secrets;
use neue_takes::program::Program;

/// `CourseStudies.PROFILE`: the study's browser profile, with the person's login to the course: on this device alone.
const PROFILE: &str = "browser";
/// `PIECE_SECONDS`: how much of a video is written out at a time, in samples.
const PIECE: usize = 28 * pcm::RATE;
/// `SILENT`: a piece quieter than this is passed over, for Whisper invents words in silence.
const SILENT: f64 = 0.004;
/// What the voice model is told of what it will hear.
const HINT: &str = "A Yu-Gi-Oh! deck guide";
/// `VideoListening.missing(model)`.
const NO_FFMPEG: &str = "A course's videos cannot be listened to: FFmpeg, which comes with the app, is not beside it. Install the app again.";

/// Kotlin's sentence, with the place the model is downloaded at as Settings has it.
fn no_model() -> String {
    let at = places::to(SettingsTopic::Teaching, Some("Seminar speech model"), "Voice");
    format!("To listen to a course's videos, download the voice model first ({at}).")
}

/// What a video is listened to with (`VideoListening.jvm.kt`).
pub struct Ears {
    /// The voice models, the same the microphone's words are written out by.
    pub models: Models,
    /// What writes them out.
    pub words: Arc<dyn Transcriber>,
    /// What reads the recording, where it is beside the app.
    pub ffmpeg: Option<Program>,
    /// Why the voice model cannot run on this computer at all.
    pub cannot: fn() -> Option<&'static str>,
}

impl Ears {
    fn missing(&self, model: VoiceModel) -> Option<String> {
        if let Some(why) = (self.cannot)() {
            return Some(format!("A course's videos cannot be listened to on this computer. {why}"));
        }
        if self.ffmpeg.is_none() {
            return Some(NO_FFMPEG.into());
        }
        self.models.needs(model).then(no_model)
    }

    /// What is said in the recording, and why that is not all of it, where it is not: an hour's words are not thrown away for its last minute.
    fn hears(&self, webm: &[u8], model: VoiceModel, rate: f64, halt: &Halt) -> (Vec<Line>, Option<String>) {
        let mut out = Vec::new();
        let why = self.hears_into(&mut out, webm, (model, rate), halt).err();
        (out, why)
    }

    fn hears_into(
        &self,
        out: &mut Vec<Line>,
        webm: &[u8],
        (model, rate): (VoiceModel, f64),
        halt: &Halt,
    ) -> Result<(), String> {
        let file = self.models.whole(model)?;
        let mut sound = self.ffmpeg.as_ref().ok_or(NO_FFMPEG)?.hears(webm.to_vec(), PIECE)?;
        // Let go of as the study halts, in the middle of a piece too. A turn at nobody's microphone: the person's own is not touched.
        let (hold, turn) = Mic::default().take(Owner::Ai).map_err(|_| "It cannot listen now.")?;
        let _halts = halt.also(Box::new(move || drop(hold)));
        let mut at = 0;
        while let Some(piece) = sound.next(&|| !halt.stopped())? {
            if level(&piece) > SILENT {
                let clip = Clip { samples: &piece, hints: HINT, command: false };
                let text = self.words.write_out(&file, model == VoiceModel::Base, clip, turn.asked())?;
                if !kotlin::is_blank(&text) {
                    out.push(Line { at_ms: moment(at, rate), text });
                }
            }
            at += piece.len();
        }
        Ok(())
    }
}

/// `VideoAudio.level(samples)`: how loud they are, their root mean square.
fn level(samples: &[f32]) -> f64 {
    let sum: f64 = samples.iter().map(|s| f64::from(*s) * f64::from(*s)).sum();
    if samples.is_empty() { 0.0 } else { (sum / samples.len() as f64).sqrt() }
}

/// When the sample `at` is in the video, in ms: the recording ran at `rate`, so its seconds are the video's times that.
fn moment(at: usize, rate: f64) -> i64 {
    ((at * 1_000 / pcm::RATE) as f64 * rate) as i64
}

/// What came of asking the browser, as a study hears it: a stop is a stop, and no fault of the browser's.
fn came<T>(asked: Asked<T>) -> Result<T, Fault> {
    asked.map_err(|why| if why == STOPPED { Fault::Stopped } else { Fault::Said(why) })
}

fn loaded(at: browser::Loaded) -> Loaded {
    Loaded { url: at.url, title: at.title }
}

/// The study's browser, ended with the job it is open for.
struct Surface {
    browser: Browser,
    _halts: Also,
}

impl WebSurface for Surface {
    fn open(&mut self, url: &str, referrer: Option<&str>) -> Result<Loaded, Fault> {
        came(self.browser.open(url, referrer)).map(loaded)
    }

    fn here(&mut self) -> Result<Loaded, Fault> {
        came(self.browser.here()).map(loaded)
    }

    fn asks_login(&mut self) -> Result<bool, Fault> {
        came(self.browser.asks_login())
    }

    fn open_receiving(
        &mut self,
        url: &str,
        wanted: &dyn Fn(&str) -> bool,
        within: Duration,
    ) -> Result<Received, Fault> {
        let (at, body) = came(self.browser.open_receiving(url, wanted, within))?;
        Ok(Received { loaded: loaded(at), body })
    }

    fn html(&mut self) -> Result<String, Fault> {
        came(self.browser.html())
    }

    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        came(self.browser.links())
    }

    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        came(self.browser.elements())
    }

    fn element_at(&mut self, x: i32, y: i32) -> Result<Option<PageElement>, Fault> {
        came(self.browser.element_at(x, y))
    }

    fn press(&mut self, handle: i32, judge: Judge<'_>) -> Result<Option<String>, Fault> {
        let asks = |all: &[PageElement]| Ok(judge(all, &loaded(self.browser.here()?)));
        came(self.browser.press(handle, &asks))
    }

    fn scroll(&mut self, down: bool) -> Result<(), Fault> {
        came(self.browser.scroll(down))
    }

    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        came(self.browser.screenshot())
    }

    fn has_video(&mut self) -> Result<bool, Fault> {
        came(self.browser.has_video())
    }

    fn pictures(&mut self) -> Vec<PageImage> {
        self.browser.pictures()
    }

    fn marked_html(&mut self) -> Result<String, Fault> {
        came(self.browser.marked_html())
    }

    fn resource(&mut self, url: &str) -> Result<Option<Vec<u8>>, Fault> {
        came(self.browser.resource(url))
    }

    fn video(&mut self) -> Result<Option<Video>, Fault> {
        let of = |v: browser::Video| {
            let [x, y, w, h] = v.area;
            let (frame, duration, time) = (v.frame, v.duration, v.time);
            Video { frame, duration, time, ended: v.ended, paused: v.paused, protected: v.protected, x, y, w, h }
        };
        Ok(came(self.browser.video())?.map(of))
    }

    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        came(self.browser.captions())
    }

    fn listen(&mut self, rate: f64) -> Result<String, Fault> {
        came(self.browser.listen(rate))
    }

    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        came(self.browser.take_sound())
    }

    fn stop_listening(&mut self) -> Result<(), Fault> {
        came(self.browser.stop_listening())
    }

    fn video_frame(&mut self, scale: f64) -> Result<Option<Vec<u8>>, Fault> {
        came(self.browser.video_frame(scale))
    }

    fn alive(&mut self) -> bool {
        self.browser.alive()
    }

    fn close(&mut self) {
        self.browser.close();
    }
}

/// This computer's ways.
pub struct Desk {
    apart: Apart,
    ears: Option<Ears>,
}

impl Desk {
    /// With the app's folder, its keys, the version its tools' server says, and what a video is listened to with.
    pub fn new(root: DataRoot, secrets: Secrets, version: &str, ears: Option<Ears>) -> Self {
        Desk { apart: Apart::new(root, secrets, version, true), ears }
    }
}

impl Ways for Desk {
    fn missing(&self, custom: &str) -> Option<String> {
        finder::find(custom).is_none().then(|| finder::MISSING.to_string())
    }

    fn launch(&self, root: &DataRoot, start: &str, custom: &str, halt: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        let program = finder::find(custom).ok_or_else(|| Fault::Said(finder::MISSING.into()))?;
        let profile = root.file_path(PROFILE).map_err(|why| Fault::Said(why.to_string()))?;
        let stop = Stop::new();
        let ends = stop.clone();
        let halts = halt.also(Box::new(move || ends.stop()));
        let how = Launch { program: &program, profile: &profile, start, visible: true, extra: &[] };
        let browser = came(browser::launch(how, stop))?;
        Ok(Box::new(Surface { browser, _halts: halts }))
    }

    fn model(&self, wanted: Wanted) -> Result<Model, String> {
        self.apart.model(wanted)
    }

    fn deaf(&self, model: &str) -> Option<String> {
        self.ears.as_ref().map_or_else(|| Some(no_model()), |ears| ears.missing(VoiceModel::of(Some(model))))
    }

    fn transcribe(&self, sound: &[u8], model: &str, rate: f64, halt: &Halt) -> (Vec<Line>, Option<String>) {
        let Some(ears) = &self.ears else { return (Vec::new(), Some(no_model())) };
        ears.hears(sound, VoiceModel::of(Some(model)), rate, halt)
    }

    fn event(&self, words: &str) {
        crate::crashes::event(words);
    }

    fn now(&self) -> i64 {
        now()
    }

    fn chance(&self) -> f64 {
        // When a page is loaded is nothing secret: the standard library's hasher, which the system's own chance keys.
        let drawn = RandomState::new().build_hasher().finish();
        // 53 bits, which a double holds whole.
        let whole = u32::try_from(drawn >> 32).unwrap_or(0);
        f64::from(whole) / (f64::from(u32::MAX) + 1.0)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::path::Path;
    use std::sync::Mutex;
    use std::sync::mpsc::{Sender, channel};

    use neue_core::ai::seminar::seminar_listening::Raw;
    use neue_sound::mic::Asked as Wants;

    use super::*;

    const MODEL: VoiceModel = VoiceModel::TinyEn;
    const FILM: &[u8] = b"a made-up film";

    /// Whisper's place: what it was given, and how loud; and where it is to wait until nobody wants it.
    #[derive(Default)]
    struct Says {
        given: Mutex<Vec<(usize, String)>>,
        waits: Option<Mutex<Sender<()>>>,
    }

    impl Transcriber for Says {
        fn write_out(&self, file: &Path, any: bool, clip: Clip<'_>, asked: &Wants) -> Result<String, String> {
            assert!(file.ends_with("voice/ggml-tiny.en.bin") && !any && !clip.command);
            if let Some(waits) = &self.waits {
                waits.lock().unwrap().send(()).unwrap();
                let until = std::time::Instant::now() + Duration::from_secs(20);
                while !asked.gone() {
                    assert!(std::time::Instant::now() < until, "nobody told it to stop");
                    std::thread::sleep(Duration::from_millis(5));
                }
                return Err("Stopped.".into());
            }
            let mut given = self.given.lock().unwrap();
            given.push((clip.samples.len(), clip.hints.to_string()));
            Ok(if given.len() == 2 { " ".into() } else { format!("Words {}.", given.len()) })
        }

        fn segments(&self, _: &Path, _: bool, _: Clip<'_>, _: &str, _: &Wants) -> Result<Vec<Raw>, String> {
            unreachable!("a seminar's")
        }
    }

    /// A folder of the test's own, and the app's data in it.
    fn folder() -> (tempfile::TempDir, DataRoot) {
        let dir = tempfile::tempdir().expect("a folder");
        let data = dir.path().join("data");
        std::fs::create_dir(&data).expect("made");
        (dir, DataRoot::open_at(&data).expect("the app's folder"))
    }

    /// A shell's few lines in `FFmpeg`'s place, in a folder of its own.
    fn program(at: &Path, lines: &str) -> Program {
        let mut shell = std::process::Command::new("sh");
        shell.args(["-c", "printf %s \"$1\" > \"$2/ffmpeg\" && chmod 755 \"$2/ffmpeg\"", "sh"]);
        assert!(shell.arg(format!("#!/bin/sh\n{lines}\n")).arg(at).status().expect("a shell").success());
        Program::at(at).expect("there")
    }

    /// Ears whose model is downloaded, or not.
    fn ears(root: &DataRoot, there: bool, words: Says, ffmpeg: Option<Program>) -> (Ears, Arc<Says>) {
        if there {
            root.create_dir("voice").expect("a folder");
            let file =
                std::fs::File::create(root.file_path("voice/ggml-tiny.en.bin").expect("its place")).expect("a file");
            file.set_len(MODEL.bytes()).expect("as long as it should be");
        }
        let models = Models::looked_at(root.clone(), |_, _| unreachable!("nothing is fetched"), |_, _| Ok(true));
        let words = Arc::new(words);
        (Ears { models, words: words.clone(), ffmpeg, cannot: || None }, words)
    }

    #[test]
    fn a_film_is_written_out_a_piece_at_a_time_and_its_silence_passed_over() {
        let (dir, root) = folder();
        // Four pieces of 28 seconds and a second more: loud, quiet, loud, loud, loud. A sample is four bytes: 0.5 is 0x3f000000.
        let loud = |seconds: usize| format!("head -c {} /dev/zero | tr '\\0' '\\077'", seconds * pcm::RATE * 4);
        let quiet = format!("head -c {} /dev/zero", PIECE * 4);
        let lines = format!("cat > /dev/null; {}; {quiet}; {}", loud(28), loud(57));
        let (ears, says) = ears(&root, true, Says::default(), Some(program(dir.path(), &lines)));
        let (heard, why) = ears.hears(FILM, MODEL, 1.5, &Halt::default());
        assert_eq!(why, None);
        // Each at its moment in the video, which played at one and a half: 0, 56, 84 and 112 seconds of sound. The second said was blank.
        let heard: Vec<_> = heard.iter().map(|l| (l.at_ms, l.text.as_str())).collect();
        assert_eq!(heard, [(0, "Words 1."), (126_000, "Words 3."), (168_000, "Words 4.")]);
        let given = says.given.lock().unwrap();
        assert_eq!(given.iter().map(|(many, _)| *many).collect::<Vec<_>>(), [PIECE, PIECE, PIECE, pcm::RATE]);
        assert!(given.iter().all(|(_, hint)| hint == "A Yu-Gi-Oh! deck guide"));
    }

    #[test]
    fn a_halt_in_the_middle_ends_it_at_once() {
        let (dir, root) = folder();
        let (told, began) = channel();
        let words = Says { waits: Some(Mutex::new(told)), ..Says::default() };
        let (ears, _) = ears(&root, true, words, Some(program(dir.path(), "exec tr '\\0' '\\077' < /dev/zero")));
        let halt = Halt::default();
        let stops = halt.clone();
        let stopping = move || {
            began.recv().expect("it writes out the first");
            stops.stop();
        };
        let asks = std::thread::Builder::new().name("who stops it".into()).spawn(stopping).expect("a thread");
        assert_eq!(ears.hears(FILM, MODEL, 1.0, &halt), (Vec::new(), Some("Stopped.".into())));
        asks.join().expect("asked");
        // One that is halted before it begins gives nothing.
        let (ears, _) = super::tests::ears(&root, true, Says::default(), Some(program(dir.path(), "exec sleep 300")));
        assert_eq!(ears.hears(FILM, MODEL, 1.0, &halt), (Vec::new(), Some("It is no longer wanted.".into())));
    }

    #[test]
    fn what_was_heard_before_it_broke_off_is_kept() {
        let (dir, root) = folder();
        let lines = format!("cat > /dev/null; head -c {} /dev/zero | tr '\\0' '\\077'; exit 1", PIECE * 4);
        let (ears, _) = ears(&root, true, Says::default(), Some(program(dir.path(), &lines)));
        let (heard, why) = ears.hears(FILM, MODEL, 1.5, &Halt::default());
        assert_eq!(heard.iter().map(|l| l.text.as_str()).collect::<Vec<_>>(), ["Words 1."]);
        assert!(why.is_some_and(|why| why.starts_with("The video's sound could not be read: ")));
    }

    #[test]
    fn why_a_video_cannot_be_heard_is_said() {
        let (dir, root) = folder();
        let ffmpeg = || Some(program(dir.path(), "exit 0"));
        let (none, _) = ears(&root, false, Says::default(), ffmpeg());
        let place = "Assistant \u{203a} Voice & teaching \u{203a} Seminar speech model";
        let said = |place| {
            format!("To listen to a course's videos, download the voice model first (Settings \u{203a} {place}).")
        };
        assert_eq!(none.missing(MODEL), Some(said(place)), "where Settings has it");
        places::as_the_studio(true);
        assert_eq!(none.missing(MODEL), Some(said("Voice")), "and else as Kotlin says it");
        places::as_the_studio(false);
        assert!(none.hears(FILM, MODEL, 1.0, &Halt::default()).1.is_some());
        let (whole, _) = ears(&root, true, Says::default(), ffmpeg());
        assert_eq!(whole.missing(MODEL), None);
        assert!(whole.missing(VoiceModel::Base).is_some(), "another model than the one that is there");
        let (alone, _) = ears(&root, true, Says::default(), None);
        assert!(alone.missing(MODEL).is_some_and(|why| why.contains("FFmpeg")));
        assert!(alone.hears(FILM, MODEL, 1.0, &Halt::default()).1.is_some());
        let old = Ears { cannot: || Some("This computer's processor is too old for it."), ..whole };
        assert!(old.missing(MODEL).is_some_and(|why| why.ends_with("too old for it.")));
    }

    #[test]
    fn its_numbers_are_kotlins() {
        let kotlin = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../app/neue/src/jvmMain/kotlin/com/kaiharimoto/neue/browser/VideoListening.jvm.kt"
        );
        let kotlin = std::fs::read_to_string(kotlin).expect("its source");
        for line in [
            "\"To listen to a course's videos, download the voice model first (Settings \u{203a} Voice).\"",
            "const val PIECE_SECONDS = 28",
            "const val SILENT = 0.004",
            "const val RATE = 16_000",
            "if (VideoAudio.level(chunk) > SILENT)",
            "model == VoiceModel.BASE, chunk, \"A Yu-Gi-Oh! deck guide\")",
            "(at * 1000L / VideoAudio.RATE * rate).toLong()",
            "kotlin.math.sqrt(samples.sumOf { it * it.toDouble() } / samples.size)",
        ] {
            assert!(kotlin.contains(line), "Kotlin no longer has {line}");
        }
        assert_eq!((level(&[]), level(&[0.5; 7]), level(&[1.0, 0.0, 0.0, 0.0])), (0.0, 0.5, 0.5));
        // At the loudness itself a piece is silence, as `>` has it.
        assert!(level(&[0.003_9; 9]) < SILENT && level(&[0.004_1; 9]) > SILENT);
        assert_eq!(
            [(PIECE, 1.5), (PIECE * 3, 1.5), (PIECE, 1.25), (PIECE, 0.0)].map(|(at, rate)| moment(at, rate)),
            [42_000, 126_000, 35_000, 0]
        );
    }

    /// The whole way with what the app has: `NEUE_FFMPEG` is `FFmpeg`'s folder, `NEUE_WHISPER_MODEL` the small English model's file and
    /// `NEUE_VIDEO` a `WebM` of somebody speaking, played at one and a half.
    #[test]
    #[ignore = "needs FFmpeg, a speech model and a recording"]
    fn a_recording_is_written_out_by_the_real_ones() {
        let given = |name: &str| {
            std::path::PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} says where")))
        };
        let (_dir, root) = folder();
        root.create_dir("voice").expect("a folder");
        std::fs::copy(given("NEUE_WHISPER_MODEL"), root.file_path("voice/ggml-tiny.en.bin").expect("its place"))
            .expect("copied");
        let models = Models::new(root.clone(), |_, _| unreachable!("nothing is fetched"));
        let words = Arc::new(neue_devices::whisper::Whisper::default());
        let ears = Ears {
            models,
            words,
            ffmpeg: Program::at(&given("NEUE_FFMPEG")),
            cannot: neue_devices::whisper::cannot_run,
        };
        assert_eq!(ears.missing(MODEL), None);
        let film = std::fs::read(given("NEUE_VIDEO")).expect("read");
        let (heard, why) = ears.hears(&film, MODEL, 1.5, &Halt::default());
        for line in &heard {
            println!("{} ms: {}", line.at_ms, line.text);
        }
        assert!(!heard.is_empty() && why.is_none(), "{why:?}");
    }
}
