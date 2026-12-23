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
fn cannot_run() -> Option<&'static str> {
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

/// What both ways of reading ask for.
fn asked_for<'a>(threads: i32, hints: &str) -> FullParams<'a, 'a> {
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(threads);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    params.set_suppress_nst(true);
    // A zero in it would end the app: whisper-rs hands C a text of its own kind.
    let hints = hints.replace('\0', " ");
    if !kotlin::is_blank(&hints) {
        params.set_initial_prompt(&hints);
    }
    params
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
        let mut params = asked_for(cores(1, 8), clip.hints);
        // As Kotlin asks it, and a fault of Kotlin's: whisper.cpp then names the language and writes nothing, so *Any language*
        // hears nobody. `set_language(Some("auto"))` is what names it and writes.
        params.set_detect_language(any_language);
        params.set_no_timestamps(true);
        if clip.command {
            params.set_single_segment(true);
            params.set_no_context(true);
            params.set_audio_ctx(command_tuning::audio_ctx(clip.samples.len() as f64 / pcm::RATE as f64));
        }
        self.full(file, params, clip.samples, asked, words)
    }

    fn segments(
        &self,
        file: &Path,
        any_language: bool,
        clip: Clip<'_>,
        language: &str,
        asked: &Asked,
    ) -> Result<Vec<Raw>, String> {
        // Half the cores: it runs by itself after every Stop while the person goes on using the app.
        let mut params = asked_for(cores(2, 4), clip.hints);
        if any_language {
            if kotlin::is_blank(language) {
                // The same fault.
                params.set_detect_language(true);
            } else {
                params.set_language(Some(language));
            }
        }
        params.set_no_timestamps(false);
        // Each window stands alone: what the last one heard is not carried.
        params.set_no_context(true);
        self.full(file, params, clip.samples, asked, |state| {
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
