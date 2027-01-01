//! Whisper on this computer (`Voice.jvm.kt`'s `transcribe` and `segments`), through whisper.cpp. A model is read once and kept,
//! and one clip is written out at a time.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once, PoisonError};
use std::time::Duration;

use neue_core::ai::seminar::seminar_listening::Raw;
use neue_core::ai::voice::{command_tuning, pcm};
use neue_core::kotlin;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperError, WhisperState,
    install_logging_hooks,
};

use neue_sound::desk::{Clip, Transcriber};
use neue_sound::mic::Asked;

/// Whisper, with the model it read last.
#[derive(Default)]
pub struct Whisper(Mutex<Option<(PathBuf, WhisperContext)>>);

/// The processor's cores, `most` at the most.
fn cores(share: usize, most: usize) -> i32 {
    let there = std::thread::available_parallelism().map_or(1, usize::from);
    (there / share).clamp(1, most) as i32
}

/// Why Whisper cannot run here, when it cannot: whisper.cpp asks nothing itself, and ends the app on a computer that has not
/// what it was built for (`.cargo/config.toml`).
#[must_use]
pub fn cannot_run() -> Option<&'static str> {
    #[cfg(target_arch = "x86_64")]
    if !(is_x86_feature_detected!("avx2")
        && is_x86_feature_detected!("fma")
        && is_x86_feature_detected!("f16c")
        && is_x86_feature_detected!("bmi2"))
    {
        return Some("This computer's processor is too old for it.");
    }
    #[cfg(target_os = "macos")]
    {
        // Its sums are the system's own, by functions a Mac has had since 13.3.
        static OLD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        if *OLD.get_or_init(|| {
            let said = std::process::Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
            said.is_ok_and(|said| older(&String::from_utf8_lossy(&said.stdout)))
        }) {
            return Some("It needs macOS 13.3 or newer.");
        }
    }
    None
}

/// Whether a Mac's version is older than 13.3; one that does not read is not.
#[cfg(any(target_os = "macos", test))]
fn older(version: &str) -> bool {
    let mut parts = kotlin::trim(version).split('.').map(str::parse::<u32>);
    let major = parts.next();
    let minor = parts.next().and_then(Result::ok).unwrap_or(0);
    matches!(major, Some(Ok(major)) if (major, minor) < (13, 3))
}

fn failed(why: &WhisperError) -> String {
    format!("The speech model could not read it ({why}).")
}

impl Whisper {
    /// `params` run over `clip` by the model in `file`, and the state they leave, which `read` reads.
    fn full<R>(
        &self,
        file: &Path,
        params: FullParams<'_, '_>,
        samples: &[f32],
        asked: &Asked,
        read: impl FnOnce(&WhisperState) -> Result<R, WhisperError>,
    ) -> Result<R, String> {
        static QUIET: Once = Once::new();
        if let Some(why) = cannot_run() {
            return Err(why.to_string());
        }
        // whisper.cpp tells its log all it does: it goes nowhere.
        QUIET.call_once(install_logging_hooks);
        // Another clip is being written out: it is waited for, for as long as this one is wanted.
        let mut kept = loop {
            match self.0.try_lock() {
                Ok(kept) => break kept,
                Err(std::sync::TryLockError::Poisoned(kept)) => break PoisonError::into_inner(kept),
                Err(std::sync::TryLockError::WouldBlock) if asked.gone() => return Err("Stopped.".to_string()),
                Err(std::sync::TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(10)),
            }
        };
        if kept.as_ref().is_none_or(|(of, _)| of != file) {
            *kept = None;
            let context = WhisperContext::new_with_params(file, WhisperContextParameters::default())
                .map_err(|why| format!("The speech model could not be read ({why})."))?;
            *kept = Some((file.to_path_buf(), context));
        }
        let Some((_, context)) = kept.as_ref() else { return Err("There is no speech model.".to_string()) };
        let mut state = context.create_state().map_err(|why| failed(&why))?;
        let mut params = params;
        // whisper-rs reads the closure back as the type it is handed as, though it keeps it as a boxed one: handed boxed, the
        // two are the same. It is never let go of: a few bytes a clip.
        let gone = asked.clone();
        let stop: Box<dyn FnMut() -> bool> = Box::new(move || gone.gone());
        params.set_abort_callback_safe::<_, Box<dyn FnMut() -> bool>>(stop);
        state.full(params, samples).map_err(|why| failed(&why))?;
        read(&state).map_err(|why| failed(&why))
    }
}

/// What a model is asked for: apart from whisper.cpp's own, so a test reads it with no model.
#[derive(Debug, Clone, PartialEq)]
struct Settings {
    threads: i32,
    hints: String,
    /// The language spoken, `auto` for the model's own guess. There is no way here to ask for the language to be detected and
    /// nothing more (`detect_language`): whisper.cpp then names it and stops, with no words written (B195), whatever
    /// whisper-rs says of the two.
    language: String,
    timestamps: bool,
    /// All of it one segment.
    single: bool,
    /// The encoder's frames read; none for the whole window.
    frames: Option<i32>,
}

/// The language a model is given: English for one that knows no other, else `code`, or its own guess where that is blank.
fn language(any_language: bool, code: &str) -> String {
    let language = match (any_language, kotlin::is_blank(code)) {
        (false, _) => "en",
        (true, true) => "auto",
        (true, false) => code,
    };
    // whisper-rs ends the app at a zero in it.
    language.replace('\0', " ")
}

impl Settings {
    /// `clipSettings(anyLanguage, hints, command, seconds)`.
    fn of_clip(any_language: bool, clip: Clip<'_>) -> Self {
        let seconds = clip.samples.len() as f64 / pcm::RATE as f64;
        Settings {
            threads: cores(1, 8),
            hints: clip.hints.to_string(),
            language: language(any_language, ""),
            timestamps: false,
            single: clip.command,
            frames: clip.command.then(|| command_tuning::audio_ctx(seconds)),
        }
    }

    /// `windowSettings(anyLanguage, hints, language)`: half the cores, since it runs by itself after every Stop while the person
    /// goes on using the app.
    fn of_window(any_language: bool, hints: &str, code: &str) -> Self {
        Settings {
            threads: cores(2, 4),
            hints: hints.to_string(),
            language: language(any_language, code),
            timestamps: true,
            single: false,
            frames: None,
        }
    }

    /// As whisper.cpp has them.
    fn params(&self) -> FullParams<'_, '_> {
        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_n_threads(self.threads);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        params.set_suppress_nst(true);
        params.set_language(Some(&self.language));
        params.set_no_timestamps(!self.timestamps);
        params.set_single_segment(self.single);
        // As it is by itself, there and in Kotlin's library: each clip stands alone.
        params.set_no_context(true);
        if let Some(frames) = self.frames {
            params.set_audio_ctx(frames);
        }
        // A zero in it would end the app: whisper-rs hands C a text of its own kind.
        let hints = self.hints.replace('\0', " ");
        if !kotlin::is_blank(&hints) {
            params.set_initial_prompt(&hints);
        }
        params
    }
}

fn words(state: &WhisperState) -> Result<String, WhisperError> {
    let mut said = String::new();
    for segment in state.as_iter() {
        said.push_str(&segment.to_str_lossy()?);
    }
    Ok(kotlin::trim(&said).to_string())
}

impl Transcriber for Whisper {
    fn write_out(&self, file: &Path, any_language: bool, clip: Clip<'_>, asked: &Asked) -> Result<String, String> {
        let settings = Settings::of_clip(any_language, clip);
        self.full(file, settings.params(), clip.samples, asked, words)
    }

    fn segments(
        &self,
        file: &Path,
        any_language: bool,
        clip: Clip<'_>,
        language: &str,
        asked: &Asked,
    ) -> Result<Vec<Raw>, String> {
        let settings = Settings::of_window(any_language, clip.hints, language);
        self.full(file, settings.params(), clip.samples, asked, |state| {
            state
                .as_iter()
                .map(|s| {
                    let text = s.to_str_lossy()?.into_owned();
                    Ok(Raw { t0: s.start_timestamp(), t1: s.end_timestamp(), text })
                })
                .collect()
        })
    }
}

#[cfg(test)]
mod tests {
    use neue_sound::mic::{Mic, Owner};

    use super::{Asked, Clip, Settings, Transcriber, Whisper, cannot_run, command_tuning, cores, pcm};

    #[test]
    fn a_model_of_many_languages_names_the_language_and_goes_on() {
        let clip = |command| Clip { samples: &[], hints: "", command };
        for command in [false, true] {
            assert_eq!(Settings::of_clip(true, clip(command)).language, "auto");
            assert_eq!(Settings::of_clip(false, clip(command)).language, "en");
        }
        for blank in ["", " ", "auto"] {
            assert_eq!(Settings::of_window(true, "", blank).language, "auto");
        }
        assert_eq!(Settings::of_window(true, "", "de").language, "de");
        assert_eq!(Settings::of_window(false, "", "de").language, "en");
        // whisper-rs keeps what it was told to itself: the one word that would stop it is not in this file's code.
        let stops = concat!("set_detect", "_language(");
        assert!(!include_str!("whisper.rs").contains(stops), "whisper.cpp then writes no words");
    }

    /// A command is written out for speed, a message whole, and a seminar's window with its times and half the computer.
    #[test]
    fn each_kind_of_sound_is_asked_for_its_own_way() {
        let samples = vec![0.0; pcm::RATE * 2];
        let clip = |command| Clip { samples: &samples, hints: "a made-up name", command };
        let hints = String::from("a made-up name");
        let threads = cores(1, 8);
        let message =
            Settings { threads, hints, language: "en".into(), timestamps: false, single: false, frames: None };
        assert_eq!(Settings::of_clip(false, clip(false)), message);
        let frames = Some(command_tuning::audio_ctx(2.0));
        assert_eq!(Settings::of_clip(false, clip(true)), Settings { single: true, frames, ..message.clone() });
        let window = Settings { threads: cores(2, 4), timestamps: true, ..message };
        assert_eq!(Settings::of_window(false, "a made-up name", ""), window);
        assert!((1..=8).contains(&threads) && (1..=4).contains(&window.threads) && cores(1_000_000, 4) == 1);
    }

    #[test]
    fn a_model_that_cannot_be_read_or_waited_for_is_said() {
        let folder = std::env::temp_dir().join("a-model-nobody-has.bin");
        let clip = || Clip { samples: &[0.0; 1_600], hints: "", command: true };
        let whisper = Whisper::default();
        let why = whisper.write_out(&folder, false, clip(), &Asked::default()).expect_err("there is none");
        assert!(why.starts_with("The speech model could not be read (") || cannot_run() == Some(&why), "{why}");
        if cannot_run().is_some() {
            return;
        }
        // Another clip is being written out, and nobody wants this one any more.
        let mic = Mic::default();
        let (wants, turn) = mic.take(Owner::Ai).expect("free");
        drop(wants);
        let writes = whisper.0.lock().expect("free");
        assert_eq!(whisper.write_out(&folder, false, clip(), turn.asked()), Err("Stopped.".to_string()));
        drop(writes);
    }

    #[test]
    fn an_old_mac_is_known_by_its_version() {
        for old in ["11.7.10\n", "13.2.1", "13", "12.6"] {
            assert!(super::older(old), "{old}");
        }
        for new in ["13.3", "13.6.1\n", "14.0", "26.1", "", "a version"] {
            assert!(!super::older(new), "{new}");
        }
    }
}
