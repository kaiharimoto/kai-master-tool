//! What a seminar is kept in (`seminar/Seminars.kt`'s files): its text, which travels with the decks; and beside its sound, this
//! computer's alone, a working copy of it while it is recorded and the duels played in it.
//!
//! Every write of a seminar's text goes through [`Kept::save`], so that one deleted, here or with its deck, is never written
//! back by what was still being done for it.

use std::collections::HashSet;
use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};

use neue_core::ai::seminar::seminar::{AUDIO, Seminar, WORKING};
use neue_core::ai::seminar::{seminar as paths, seminar_codec, seminar_recovery};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::kotlin;
use neue_profile::DataRoot;
use neue_takes::sixteen;

use super::{at, raw, read_all};

/// What is known of the seminars by whoever writes them.
#[derive(Default)]
struct Known {
    /// Those deleted while the app runs, as `deck/id`, and the decks, as `deck/`: nothing writes one again.
    gone: HashSet<String>,
    /// Those whose working copy is no longer wanted: kept, and done with.
    whole: HashSet<String>,
    /// The one being recorded.
    recording: Option<String>,
}

/// The seminars' files, for the window and for what is done away from it.
pub(super) struct Kept {
    pub root: DataRoot,
    known: Mutex<Known>,
    /// One sound is made small at a time: two of one seminar's would write the same file.
    small: Mutex<()>,
    converting: Mutex<HashSet<String>>,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) fn key(deck: &str, id: &str) -> String {
    format!("{deck}/{id}")
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

impl Known {
    fn lost(&self, deck: &str, id: &str) -> bool {
        self.gone.contains(&key(deck, "")) || self.gone.contains(&key(deck, id))
    }
}

impl Kept {
    pub fn new(root: DataRoot) -> Self {
        Kept { root, known: Mutex::default(), small: Mutex::default(), converting: Mutex::default() }
    }

    /// `text` in its place whole or not at all, and the folder made for it.
    fn write(&self, path: &str, text: &str) -> bool {
        let folder = folder_of(path);
        (folder.is_empty() || self.root.create_dir(folder).is_ok()) && self.root.write(path, text.as_bytes()).is_ok()
    }

    /// A text of it at `path`.
    pub fn read(&self, path: &str) -> Option<Seminar> {
        seminar_codec::read(Some(&String::from_utf8(self.root.read(path).ok()?).ok()?))
    }

    /// The seminar's own text.
    pub fn text(&self, deck: &str, id: &str) -> Option<Seminar> {
        self.read(&at(&paths::path(deck, id)))
    }

    /// Whether the seminar's text is there.
    pub fn is_kept(&self, deck: &str, id: &str) -> bool {
        self.root.size(&at(&paths::path(deck, id))).is_ok()
    }

    /// Whether the seminar's text is gone for certain: a folder that cannot be read now says nothing of what is in it.
    fn is_gone(&self, deck: &str, id: &str) -> bool {
        let path = at(&paths::path(deck, id));
        let mut folder = String::new();
        for name in path.split('/') {
            if folder.is_empty() {
                folder = name.to_string();
                continue;
            }
            let Ok(names) = self.root.list(&folder) else { return false };
            if !names.iter().any(|own| own == name) {
                return true;
            }
            folder = format!("{folder}/{name}");
        }
        false
    }

    /// Which is being recorded now, for what never touches it.
    pub fn records(&self, id: Option<&str>) {
        held(&self.known).recording = id.map(str::to_string);
    }

    /// `forget(deck, id)`: it, or without an id every seminar of the deck, is deleted, and nothing writes it again.
    pub fn forget(&self, deck: &str, id: Option<&str>) {
        held(&self.known).gone.insert(key(deck, id.unwrap_or_default()));
    }

    /// `saveIfKept(s, mustExist)`: its text written, unless it or its deck was deleted meanwhile or, where it `must_exist`, its
    /// file is gone. Whether it was.
    pub fn save(&self, s: &Seminar, must_exist: bool) -> bool {
        let known = held(&self.known);
        if known.lost(&s.deck, &s.id) || (must_exist && !self.is_kept(&s.deck, &s.id)) {
            return false;
        }
        seminar_codec::write(s).is_ok_and(|text| self.write(&at(&paths::path(&s.deck, &s.id)), &text))
    }

    /// `saveWorking(s)`: as it stands while it is recorded, for the next start to find if the app ends on it.
    pub fn save_working(&self, s: &Seminar) {
        let known = held(&self.known);
        if !known.lost(&s.deck, &s.id) && !known.whole.contains(&key(&s.deck, &s.id)) {
            let _ = seminar_codec::write(s).map(|text| self.write(&paths::working(&s.deck, &s.id), &text));
        }
    }

    /// The working copy gone, and none written after it: its text is whole.
    pub fn done(&self, s: &Seminar) {
        let mut known = held(&self.known);
        known.whole.insert(key(&s.deck, &s.id));
        let _ = self.root.remove_file(&paths::working(&s.deck, &s.id));
    }

    /// `keepDuel(r, g)`: the duel beside the sound, its whole log: it holds the seed and every hidden card, so it is this
    /// device's only.
    pub fn duel(&self, deck: &str, id: &str, game: &DuelGame, now: i64) {
        if game.played().len() <= game.floor {
            return;
        }
        let name = if kotlin::is_blank(&game.header.id) { "duel" } else { &game.header.id };
        if let Ok(text) = DuelCodec::encode(&game.record("Seminar", None, None, now)) {
            self.write(&paths::duel(deck, id, name), &text);
        }
    }

    /// Where the sound is recorded, its folder made; none where that cannot be.
    pub fn recorded_at(&self, deck: &str, id: &str) -> Option<std::path::PathBuf> {
        self.root.create_dir(&paths::audio_dir(deck)).ok()?;
        self.root.file_path(&raw(&paths::audio(deck, id))).ok()
    }

    /// Whether its sound is being made small now.
    pub fn converting(&self, deck: &str, id: &str) -> bool {
        held(&self.converting).contains(&key(deck, id))
    }

    /// `convert(deck, id)`: its sound as it was recorded, where there is one, made small. It takes as long as it takes.
    pub fn convert(&self, deck: &str, id: &str) {
        let sound = paths::audio(deck, id);
        let own = key(deck, id);
        let _one = held(&self.small);
        if self.root.size(&raw(&sound)).is_err() {
            return;
        }
        held(&self.converting).insert(own.clone());
        let made = || -> io::Result<bool> {
            let path = |of: &str| self.root.file_path(of).map_err(io::Error::other);
            sixteen::to_16k(&path(&raw(&sound))?, &path(&format!("{sound}.part"))?, &path(&sound)?)
        };
        // One that cannot be stays as it was recorded, to be tried again as it is written out.
        let _ = made();
        held(&self.converting).remove(&own);
    }

    /// `deleteFiles(s, soundOnly)`: its sound and its working copy, and its duels and its text too unless `sound_only`. Whether
    /// what was to go is gone.
    pub fn delete(&self, s: &Seminar, sound_only: bool) -> bool {
        // A sound being made small is waited for, or it would be put back.
        let _one = held(&self.small);
        super::delete(&self.root, s, sound_only)
    }

    /// Everything recorded for `deck` on this device, gone.
    pub fn discard(&self, deck: &str) {
        let _one = held(&self.small);
        for file in self.names(&paths::audio_dir(deck)) {
            let _ = self.root.remove_file(&file);
        }
    }

    /// Every file under `folder`, those only half put in their place too.
    fn names(&self, folder: &str) -> Vec<String> {
        let mut out = Vec::new();
        for name in self.root.list(folder).unwrap_or_default() {
            let path = format!("{folder}/{name}");
            if self.root.size(&path).is_ok() { out.push(path) } else { out.extend(self.names(&path)) }
        }
        out
    }

    /// `recover()`: the seminars the app ended on, each working copy set against its text, written, and its sound made small.
    pub fn recover(&self) {
        for deck in self.root.list(AUDIO).unwrap_or_default() {
            let folder = format!("{AUDIO}/{deck}");
            let names = self.root.list(&folder).unwrap_or_default();
            // A working copy, or one caught as it was put in its place.
            let bare = |name: &str| {
                let name = name.strip_suffix(".tmp").unwrap_or(name);
                name.strip_suffix(WORKING).map(|id| id.trim_start_matches('.').to_string())
            };
            let ids: HashSet<String> = names.iter().filter_map(|name| bare(name)).collect();
            for id in ids {
                let copies: Vec<String> = names.iter().filter(|n| bare(n).as_ref() == Some(&id)).cloned().collect();
                self.recovers(&folder, &copies);
            }
        }
    }

    fn recovers(&self, folder: &str, copies: &[String]) {
        let paths_of: Vec<String> = copies.iter().map(|name| format!("{folder}/{name}")).collect();
        // One the disk will not give now is left for the next start; one that does not read is of no use to anybody.
        if paths_of.iter().any(|path| self.root.read(path).is_err()) {
            return;
        }
        // The longer of the two is the newer.
        let newest = paths_of.iter().filter_map(|path| self.read(path)).max_by_key(|s| s.duration_ms);
        if let Some(working) = newest {
            if held(&self.known).recording.as_ref() == Some(&working.id) {
                return;
            }
            let text = self.text(&working.deck, &working.id);
            if !self.save(&seminar_recovery::promote(&working, text.as_ref()), false) {
                return;
            }
            self.convert(&working.deck, &working.id);
        }
        for path in paths_of {
            let _ = self.root.remove_file(&path);
        }
    }

    /// `sweep()`: the sounds and the duels whose seminar is gone, deleted here or on another device: they hold a voice, a seed and
    /// hidden cards, and nothing lists them. Never one with a working copy, nor the one being recorded.
    pub fn sweep(&self) {
        for deck in self.root.list(AUDIO).unwrap_or_default() {
            let folder = format!("{AUDIO}/{deck}");
            let names = self.root.list(&folder).unwrap_or_default();
            let of = |name: &String| {
                let ends = [WORKING, ".raw.wav", ".wav.part", ".wav", ".duels"];
                let id = ends.iter().find_map(|end| name.strip_suffix(end));
                id.filter(|_| !name.starts_with('.')).map(str::to_string)
            };
            let ids: HashSet<String> = names.iter().filter_map(of).collect();
            for id in ids {
                let _one = held(&self.small);
                let known = held(&self.known);
                let copy = format!("{id}{WORKING}");
                let working = names.iter().any(|name| *name == copy || *name == format!(".{copy}.tmp"));
                if known.recording.as_ref() == Some(&id) || working || !self.is_gone(&deck, &id) {
                    continue;
                }
                for file in
                    [format!("{folder}/{id}.wav"), format!("{folder}/{id}.raw.wav"), format!("{folder}/{id}.wav.part")]
                {
                    let _ = self.root.remove_file(&file);
                }
                for file in self.names(&format!("{folder}/{id}.duels")) {
                    let _ = self.root.remove_file(&file);
                }
            }
        }
    }

    /// `readAll()`, with what is of no seminar any more swept away first.
    pub fn read_all(&self) -> Vec<super::Entry> {
        self.sweep();
        read_all(&self.root)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use neue_core::present::record::wav;

    use super::*;

    /// A data folder of a test's own.
    fn kept() -> (tempfile::TempDir, Kept) {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        (dir, Kept::new(root))
    }

    fn seminar(id: &str, deck: &str, length: i64) -> Seminar {
        let text = format!(r#"{{"id":"{id}","deck":"{deck}","durationMs":{length}}}"#);
        seminar_codec::read(Some(&text)).expect("a seminar")
    }

    fn put(k: &Kept, path: &str, bytes: &[u8]) {
        k.root.create_dir(folder_of(path)).expect("a folder");
        k.root.write(path, bytes).expect("written");
    }

    fn there(k: &Kept, path: &str) -> bool {
        k.root.size(path).is_ok()
    }

    fn sound(seconds: usize) -> Vec<u8> {
        let mut bytes = wav::header(48_000, 1, 0).to_vec();
        bytes.resize(bytes.len() + 96_000 * seconds, 0);
        bytes
    }

    #[test]
    fn one_deleted_or_whose_deck_is_is_never_written_back() {
        let (_dir, k) = kept();
        let (one, two) = (seminar("s20", "a-deck", 1_000), seminar("s21", "b-deck", 1_000));
        assert!(!k.save(&one, true), "it must be there");
        assert!(k.save(&one, false) && k.save(&two, false) && k.save(&two, true));
        k.forget("a-deck", Some("s20"));
        assert!(k.delete(&one, false) && !k.save(&one, false) && !k.is_kept("a-deck", "s20"));
        assert!(k.save(&seminar("s22", "a-deck", 1), false), "another of its deck is");
        k.forget("b-deck", None);
        assert!(!k.save(&two, true) && !k.save(&seminar("s23", "b-deck", 1), false));
        k.save_working(&two);
        assert!(!there(&k, &paths::working("b-deck", "s21")));
    }

    #[test]
    fn a_working_copy_done_with_is_not_written_again() {
        let (_dir, k) = kept();
        let s = seminar("s1", "a-deck", 5);
        k.save_working(&s);
        assert!(there(&k, &paths::working("a-deck", "s1")));
        k.done(&s);
        k.save_working(&s);
        assert!(!there(&k, &paths::working("a-deck", "s1")));
    }

    #[test]
    fn one_the_app_ended_on_is_kept_whole_with_its_sound() {
        let (_dir, k) = kept();
        k.save(&seminar("s2", "a-deck", 3_000), false);
        k.save_working(&seminar("s2", "a-deck", 9_000));
        put(&k, &raw(&paths::audio("a-deck", "s2")), &sound(2));
        // Another caught as it was put in its place, longer than the one there; and one that is nothing.
        k.save_working(&seminar("s3", "a-deck", 4_000));
        let text = seminar_codec::write(&seminar("s3", "a-deck", 7_000)).expect("words");
        put(&k, &format!("{}/.s3{WORKING}.tmp", paths::audio_dir("a-deck")), text.as_bytes());
        put(&k, &paths::working("a-deck", "s4"), b"torn");
        k.recover();
        for (id, length) in [("s2", 9_000), ("s3", 7_000)] {
            let s = k.text("a-deck", id).expect("kept");
            assert!(s.duration_ms == length && seminar_recovery::interrupted(&s), "{id}");
        }
        let left = k.root.list(&paths::audio_dir("a-deck")).expect("a folder");
        assert_eq!(left, ["s2.wav"], "its sound made small, and no working copy");
        assert!(!k.is_kept("a-deck", "s4"));
    }

    #[test]
    fn one_whose_text_cannot_be_written_waits_for_the_next_start() {
        let (_dir, k) = kept();
        k.save_working(&seminar("s5", "a-deck", 5_000));
        // A folder with something in it stands where its text goes.
        let path = at(&paths::path("a-deck", "s5"));
        put(&k, &format!("{path}/in-the-way"), b"x");
        k.recover();
        assert!(there(&k, &paths::working("a-deck", "s5")));
        k.root.remove_file(&format!("{path}/in-the-way")).expect("gone");
        std::fs::remove_dir(k.root.file_path(&path).expect("a place")).expect("gone");
        k.recover();
        assert!(!there(&k, &paths::working("a-deck", "s5")) && k.is_kept("a-deck", "s5"));
    }

    #[test]
    fn the_one_being_recorded_is_left_alone() {
        let (_dir, k) = kept();
        k.records(Some("s6"));
        k.save_working(&seminar("s6", "a-deck", 5));
        put(&k, &raw(&paths::audio("a-deck", "s6")), &sound(1));
        k.recover();
        k.root.remove_file(&paths::working("a-deck", "s6")).expect("gone");
        k.sweep();
        assert!(!k.is_kept("a-deck", "s6") && there(&k, &raw(&paths::audio("a-deck", "s6"))));
    }

    #[test]
    fn what_is_of_no_seminar_is_swept_and_nothing_else() {
        let (_dir, k) = kept();
        k.save(&seminar("kept", "a-deck", 1), false);
        let of = |id: &str| [paths::audio("a-deck", id), paths::duel("a-deck", id, "d1")];
        for path in ["kept", "gone", "live"].iter().flat_map(|id| of(id)) {
            put(&k, &path, b"x");
        }
        put(&k, &raw(&paths::audio("a-deck", "gone")), b"x");
        put(&k, &paths::working("a-deck", "live"), b"{}");
        put(&k, &paths::audio("no-text-at-all", "s9"), b"x");
        k.sweep();
        assert!(of("kept").iter().chain(&of("live")).all(|path| there(&k, path)));
        assert!(!of("gone").iter().any(|path| there(&k, path)));
        assert!(!there(&k, &raw(&paths::audio("a-deck", "gone"))) && !there(&k, &paths::audio("no-text-at-all", "s9")));
    }

    #[test]
    #[cfg(unix)]
    fn nothing_is_swept_where_the_texts_cannot_be_read() {
        use std::os::unix::fs::PermissionsExt;
        let (_dir, k) = kept();
        k.save(&seminar("s1", "a-deck", 1), false);
        put(&k, &paths::audio("a-deck", "s1"), b"x");
        let folder = k.root.file_path("ai/seminars/a-deck").expect("a place");
        let allow = |mode| std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(mode)).expect("set");
        allow(0o000);
        let blind = std::fs::read_dir(&folder).is_err();
        k.sweep();
        allow(0o755);
        // One who may read everything sees through it.
        assert!(!blind || there(&k, &paths::audio("a-deck", "s1")));
        assert!(there(&k, &paths::audio("a-deck", "s1")));
    }

    #[test]
    fn one_sound_is_made_small_once() {
        let (_dir, k) = kept();
        put(&k, &raw(&paths::audio("a-deck", "s7")), &sound(4));
        std::thread::scope(|scope| {
            for _ in 0..3 {
                scope.spawn(|| k.convert("a-deck", "s7"));
            }
        });
        let path = k.root.file_path(&paths::audio("a-deck", "s7")).expect("a place");
        let small = neue_takes::sound::Reader::open(Path::new(&path)).expect("a file").expect("a sound");
        assert!((small.samples().1 - 64_000).abs() <= 2 && !k.converting("a-deck", "s7"));
        assert!(!there(&k, &raw(&paths::audio("a-deck", "s7"))));
    }
}
