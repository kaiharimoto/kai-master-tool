//! The desk's speech models (`Voice.jvm.kt`): files under `<data>/voice`, each downloaded once from whisper.cpp's own
//! repository and checked by its SHA-256. They are named and laid out as Kotlin's, so one Kotlin downloaded is read as it is.

use std::fs::{self, File};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::voice::voice_model::VoiceModel;
use neue_profile::{DataRoot, in_its_place, settled, system_words};
use sha2::{Digest, Sha256};

/// How a file is fetched: the pieces of what an address holds, handed over as they come until one is answered with false. The
/// app's one network client does it (`neue_net::speech_model`).
pub type Fetch = fn(&str, &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched>;

/// Says whether a model's file is what it should be, read whole.
pub type Looks = fn(VoiceModel, &Path) -> std::io::Result<bool>;

/// Why a file was not fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unfetched {
    /// The server answered with an error's status.
    Status(u16),
    /// The request failed on its way, and why.
    Failed(String),
}

/// The folder they are in, inside the data folder.
const FOLDER: &str = "voice";

/// Why a model that is there is not read.
const NOT_WHOLE: &str = "The speech model is damaged. Download it again.";

const DAMAGED: &str = "The download came out damaged; try again.";

/// Where the models are.
#[derive(Debug, Clone)]
pub struct Models {
    data: DataRoot,
    fetch: Fetch,
    looks: Looks,
    known: Arc<Mutex<Known>>,
}

/// What is known of the files since the app began.
#[derive(Debug, Default)]
struct Known {
    /// The models whose sum was looked at, and whether each is what it should be.
    sums: Vec<(VoiceModel, bool)>,
    /// The parts being written.
    parts: Vec<String>,
}

/// A part being written: its name is free again once it is let go of.
struct Part {
    known: Arc<Mutex<Known>>,
    name: String,
}

impl Drop for Part {
    fn drop(&mut self) {
        self.known.lock().unwrap_or_else(PoisonError::into_inner).parts.retain(|name| *name != self.name);
    }
}

fn figures(digest: Sha256) -> String {
    digest.finalize().iter().fold(String::new(), |hex, byte| hex + &format!("{byte:02x}"))
}

/// The SHA-256 of a file.
fn sum_of(path: &Path) -> std::io::Result<String> {
    let (mut file, mut digest, mut chunk) = (File::open(path)?, Sha256::new(), vec![0; 1 << 20]);
    loop {
        match file.read(&mut chunk)? {
            0 => return Ok(figures(digest)),
            n => digest.update(&chunk[..n]),
        }
    }
}

impl Models {
    /// The models in a data folder.
    pub fn new(data: DataRoot, fetch: Fetch) -> Self {
        Models::looked_at(data, fetch, |model, path| Ok(sum_of(path)? == model.sha256()))
    }

    /// The same, whose files `looks` says are whole or not: made-up ones.
    pub fn looked_at(data: DataRoot, fetch: Fetch, looks: Looks) -> Self {
        Models { data, fetch, looks, known: Arc::default() }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `fileOf(model)`, opened at once and not kept.
    ///
    /// # Errors
    ///
    /// When its place is not one the app may use.
    fn file(&self, model: VoiceModel) -> Result<PathBuf, String> {
        self.path(&format!("{FOLDER}/{}", model.file()))
    }

    fn path(&self, relative: &str) -> Result<PathBuf, String> {
        self.data.file_path(relative).map_err(|why| why.to_string())
    }

    /// `needsModel(model)`: whether it is not there, or not whole, or was found damaged.
    pub fn needs(&self, model: VoiceModel) -> bool {
        if self.known().sums.contains(&(model, false)) {
            return true;
        }
        let there = self.file(model).ok().and_then(|path| fs::metadata(path).ok());
        !there.is_some_and(|file| file.is_file() && file.len() == model.bytes())
    }

    /// The file of `model`, for whisper.cpp to read: it is as long as it should be and, looked at once while the app runs, has the
    /// sum it should. whisper.cpp ends the app at a damaged one.
    ///
    /// # Errors
    ///
    /// Why it is not to be read, in words. One that is damaged is needed again.
    pub fn whole(&self, model: VoiceModel) -> Result<PathBuf, String> {
        if self.needs(model) {
            return Err(NOT_WHOLE.to_string());
        }
        let path = self.file(model)?;
        if !self.known().sums.contains(&(model, true)) {
            let whole =
                (self.looks)(model, &path).map_err(|why| format!("The speech model could not be read ({why})."))?;
            self.found(model, whole);
            if !whole {
                return Err(NOT_WHOLE.to_string());
            }
        }
        Ok(path)
    }

    fn found(&self, model: VoiceModel, whole: bool) {
        let mut known = self.known();
        known.sums.retain(|(of, _)| *of != model);
        known.sums.push((model, whole));
    }

    /// `download(model, progress)`: into a file beside its place, and put there only once it is the file it should be.
    ///
    /// # Errors
    ///
    /// Why it is not there now, in words. Nothing of it is left on the disk then.
    pub fn download(&self, model: VoiceModel, goes_on: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        self.download_as(&model.file(), &model.url(), (model.bytes(), model.sha256()), goes_on)?;
        self.found(model, true);
        Ok(())
    }

    fn download_as(
        &self,
        name: &str,
        url: &str,
        whole: (u64, &str),
        goes_on: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), String> {
        self.data.create_dir(FOLDER).map_err(|why| why.to_string())?;
        let own = self.part(name);
        let part = self.path(&format!("{FOLDER}/{}", own.name))?;
        self.fetched(&part, url, whole, goes_on).inspect_err(|_| drop(fs::remove_file(&part)))?;
        let target = self.path(&format!("{FOLDER}/{name}"))?;
        in_its_place(&part, &target).map_err(|_| {
            let _ = fs::remove_file(&part);
            "The model could not be put in place.".to_string()
        })
    }

    /// A part of `name` no other download is writing: one that was stopped ends only when its next piece comes, and may still
    /// have its own.
    fn part(&self, name: &str) -> Part {
        let mut known = self.known();
        let names = std::iter::once(format!("{name}.part")).chain((2..).map(|n| format!("{name}.{n}.part")));
        let own = names.into_iter().find(|name| !known.parts.contains(name)).unwrap_or_default();
        known.parts.push(own.clone());
        Part { known: Arc::clone(&self.known), name: own }
    }

    /// What is at `url`, in `part`, once it is so many bytes long and has the sum it should.
    fn fetched(
        &self,
        part: &Path,
        url: &str,
        (bytes, sha256): (u64, &str),
        goes_on: &mut dyn FnMut(u64) -> bool,
    ) -> Result<(), String> {
        let mut out = File::create(part).map_err(|why| disk(&why))?;
        let mut digest = Sha256::new();
        let mut done = 0;
        let mut ended = None;
        let fetched = (self.fetch)(url, &mut |piece| {
            done += piece.len() as u64;
            // More than the whole of it is not it, whatever else would come.
            if done > bytes {
                ended = Some(DAMAGED.to_string());
                return false;
            }
            if let Err(why) = out.write_all(piece) {
                ended = Some(disk(&why));
                return false;
            }
            digest.update(piece);
            let goes_on = goes_on(done);
            if !goes_on {
                ended = Some("Stopped.".to_string());
            }
            goes_on
        });
        if let Some(why) = ended {
            return Err(why);
        }
        fetched.map_err(|why| match why {
            Unfetched::Status(code) => format!("The download was refused ({code})."),
            Unfetched::Failed(why) => why,
        })?;
        // On the disk before it is given its name: a file of the right length is taken for a whole one.
        settled(&out).map_err(|why| disk(&why))?;
        drop(out);
        if figures(digest) != sha256 {
            return Err(DAMAGED.to_string());
        }
        Ok(())
    }
}

/// What the disk refused, in the system's own words.
fn disk(why: &std::io::Error) -> String {
    system_words(&why.to_string()).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::sync::sha256;

    const WORDS: &[u8] = b"a made-up model of a few words";

    #[allow(clippy::unnecessary_wraps)] // A [`Fetch`].
    fn whole(_: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        for some in WORDS.chunks(7) {
            if !piece(some) {
                return Ok(());
            }
        }
        Ok(())
    }

    #[allow(clippy::unnecessary_wraps)] // A [`Fetch`].
    fn half(_: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        piece(&WORDS[..9]);
        Ok(())
    }

    fn broken(_: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        piece(&WORDS[..9]);
        Err(Unfetched::Failed("the line went dead".into()))
    }

    fn refused(_: &str, _: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        Err(Unfetched::Status(503))
    }

    /// More than the file is, and it would go on for ever.
    #[allow(clippy::unnecessary_wraps)] // A [`Fetch`].
    fn endless(_: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        while piece(&WORDS[..20]) {}
        Ok(())
    }

    fn fetched(fetch: Fetch, stop_at: u64) -> (Result<(), String>, Vec<u64>, Option<Vec<u8>>, bool) {
        let data = DataRoot::scratch().expect("a folder");
        let models = Models::new(data.root().clone(), fetch);
        let mut told = Vec::new();
        let sha = sha256::hex_text(std::str::from_utf8(WORDS).expect("words"));
        let done = models.download_as("made-up.bin", "https://example.org/made-up.bin", (30, &sha), &mut |bytes| {
            told.push(bytes);
            bytes < stop_at
        });
        let kept = |name: &str| data.root().read(name).ok();
        (done, told, kept("voice/made-up.bin"), kept("voice/made-up.bin.part").is_some())
    }

    #[test]
    fn a_model_is_put_in_its_place_once_it_is_whole() {
        assert_eq!(fetched(whole, 99), (Ok(()), vec![7, 14, 21, 28, 30], Some(WORDS.to_vec()), false));
    }

    #[test]
    fn a_model_that_came_wrong_is_never_put_there() {
        let damaged = Err("The download came out damaged; try again.".to_string());
        assert_eq!(fetched(half, 99), (damaged.clone(), vec![9], None, false));
        assert_eq!(fetched(endless, 99), (damaged, vec![20], None, false), "stopped at the first byte too many");
        assert_eq!(fetched(broken, 99), (Err("the line went dead".into()), vec![9], None, false));
        assert_eq!(fetched(refused, 99), (Err("The download was refused (503).".into()), vec![], None, false));
        assert_eq!(fetched(whole, 14), (Err("Stopped.".into()), vec![7, 14], None, false));
    }

    #[test]
    fn a_model_already_there_is_known_by_its_name_and_its_length() {
        let data = DataRoot::scratch().expect("a folder");
        let models = Models::new(data.root().clone(), refused);
        for model in VoiceModel::ALL {
            assert!(models.needs(model));
            data.root().create_dir("voice").expect("a folder");
            // As long as the real one, with nothing in it.
            let place = data.root().file_path(&format!("voice/ggml-{}.bin", model.id())).expect("a place");
            let kept = File::create(place).expect("a file");
            kept.set_len(model.bytes() - 1).expect("a length");
            assert!(models.needs(model), "one cut short");
            kept.set_len(model.bytes()).expect("a length");
            assert!(!models.needs(model));
        }
    }

    /// The first of these is stopped, and hears of it only once the second is well under way.
    #[allow(clippy::unnecessary_wraps)] // A [`Fetch`].
    fn slow(url: &str, piece: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), Unfetched> {
        if url.ends_with("slow") {
            piece(&WORDS[..9]);
            std::thread::sleep(std::time::Duration::from_millis(150));
            piece(&WORDS[9..]);
            return Ok(());
        }
        for some in WORDS.chunks(3) {
            std::thread::sleep(std::time::Duration::from_millis(40));
            if !piece(some) {
                break;
            }
        }
        Ok(())
    }

    #[test]
    fn one_stopped_late_takes_nothing_from_the_one_begun_after_it() {
        let data = DataRoot::scratch().expect("a folder");
        let models = Models::new(data.root().clone(), slow);
        let sha = sha256::hex_text(std::str::from_utf8(WORDS).expect("words"));
        std::thread::scope(|scope| {
            let first = scope.spawn(|| models.download_as("m.bin", "slow", (30, &sha), &mut |bytes| bytes < 30));
            std::thread::sleep(std::time::Duration::from_millis(50));
            let second = models.clone().download_as("m.bin", "quick", (30, &sha), &mut |_| true);
            assert_eq!((second, first.join().expect("it ends")), (Ok(()), Err("Stopped.".into())));
        });
        assert_eq!(data.root().list(FOLDER).expect("listed"), ["m.bin"], "and no part of either is left");
    }

    /// The one that was there was deleted before the new one could take its place (B1084).
    #[test]
    fn a_model_that_cannot_be_put_in_its_place_leaves_what_was_there() {
        let data = DataRoot::scratch().expect("a folder");
        // What no system puts a file over.
        data.root().create_dir("voice/m.bin/in it").expect("made");
        let models = Models::new(data.root().clone(), whole);
        let sha = sha256::hex_text(std::str::from_utf8(WORDS).expect("words"));
        let done = models.download_as("m.bin", "made up", (30, &sha), &mut |_| true);
        assert_eq!(done, Err("The model could not be put in place.".into()));
        assert_eq!(data.root().list(FOLDER).expect("listed"), ["m.bin"], "and no part of the new one is left");
        assert!(data.root().list("voice/m.bin").is_ok(), "it is there still");
    }

    /// One found damaged is needed again until another is put there, and a download's own name is free once it is over.
    #[test]
    fn what_is_known_of_a_model_is_the_last_that_was_found() {
        let data = DataRoot::scratch().expect("a folder");
        let models = Models::new(data.root().clone(), refused);
        let model = VoiceModel::BaseEn;
        data.root().create_dir(FOLDER).expect("a folder");
        // As long as the real one, with nothing in it: its sum is another.
        File::create(models.file(model).expect("a place")).expect("a file").set_len(model.bytes()).expect("a length");
        assert!(!models.needs(model));
        assert_eq!(models.whole(model), Err(NOT_WHOLE.to_string()));
        assert!(models.needs(model));
        models.found(model, true);
        assert!(!models.needs(model) && models.whole(model).is_ok());
        let first = models.part("m.bin");
        assert_eq!((first.name.as_str(), models.part("m.bin").name.as_str()), ("m.bin.part", "m.bin.2.part"));
        drop(first);
        assert_eq!(models.part("m.bin").name, "m.bin.part");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_disk_that_fills_as_a_model_comes_ends_it_and_is_said() {
        let data = DataRoot::scratch().expect("a folder");
        let models = Models::new(data.root().clone(), endless);
        let mut told = 0;
        let ended = models.fetched(Path::new("/dev/full"), "x", (9_999, ""), &mut |_| {
            told += 1;
            true
        });
        assert_eq!((ended, told), (Err("No space left on device".to_string()), 0));
    }

    /// The disk's refusal was said with the number the system gives it (B1016).
    #[cfg(unix)]
    #[test]
    fn a_full_disk_is_said_in_words() {
        assert_eq!(disk(&std::io::Error::from_raw_os_error(28)), "No space left on device");
    }

    #[test]
    fn the_sum_of_a_file_is_read_whole() {
        let data = DataRoot::scratch().expect("a folder");
        let place = data.root().file_path("x").expect("a place");
        fs::write(&place, vec![7; 2_500_000]).expect("written");
        assert_eq!(sum_of(&place).expect("read"), sha256::hex(&vec![7; 2_500_000]));
    }
}
