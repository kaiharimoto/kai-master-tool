//! Seminars' files (`Seminars.kt`): the timeline, synced and backed up (`ai/seminars/<deck>/<id>.json`), and beside the sound, on
//! this device alone, the working copy and the duels' logs (`seminar-audio/<deck>/`).
//!
//! - **Every write of a seminar is [`Files::keep`]**: one that was deleted, or whose deck was, is never written back.
//! - A working copy left behind is a seminar the app closed on, and is recovered whole ([`Files::recover`]). Sound and duels
//!   whose seminar is gone are swept ([`Files::sweep`]): they hold a voice, a duel's seed and its hidden cards.

use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Mutex};

use neue_core::ai::seminar::seminar::{self, Seminar};
use neue_core::ai::seminar::{seminar_codec, seminar_recovery};
use neue_profile::DataRoot;

use super::wave::{raw_of, to_16k};
use super::ways::Ways;
use crate::study::halt::held;

/// Ai's folder, which the timelines are in.
const AI: &str = "ai";

/// `Seminars.Entry`: a seminar as the list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// It.
    pub seminar: Seminar,
    /// How long its sound on this device is, in bytes; nought when there is none.
    pub sound: u64,
    /// Its duels kept here.
    pub duels: Vec<String>,
}

/// Beside a sound, for as long as it is to go: its seminar is written out, and the person keeps none ([`Files::marks`]).
const GOES: &str = ".goes";

fn mark_of(deck: &str, id: &str) -> String {
    let sound = seminar::audio(deck, id);
    format!("{}{GOES}", sound.strip_suffix(".wav").unwrap_or(&sound))
}

/// A seminar's timeline, by its path in the app's folder.
pub(super) fn text_of(deck: &str, id: &str) -> String {
    format!("{AI}/{}", seminar::path(deck, id))
}

/// The seminars' files on this device.
pub struct Files {
    pub(super) root: DataRoot,
    pub(super) ways: Arc<dyn Ways>,
    /// The one being recorded now, never touched here.
    pub(super) recording: Mutex<Option<String>>,
    /// Seminars deleted this run ("deck/id") and decks ("deck/").
    gone: Mutex<HashSet<String>>,
    /// Seminars whose sound was deleted this run ("deck/id"): one still being kept as it was is not put back.
    silenced: Mutex<HashSet<String>>,
    /// Seminars whose sound is being brought to 16 kHz now ("deck/id").
    converting: Mutex<BTreeSet<String>>,
    sounds: Mutex<()>,
}

impl Files {
    /// The seminars' files under `root`.
    pub fn new(root: DataRoot, ways: Arc<dyn Ways>) -> Self {
        Self {
            root,
            ways,
            recording: Mutex::default(),
            gone: Mutex::default(),
            silenced: Mutex::default(),
            converting: Mutex::default(),
            sounds: Mutex::default(),
        }
    }

    pub(super) fn event(&self, words: &str) {
        self.ways.event(words);
    }

    /// Whether this is the one being recorded.
    fn live(&self, id: &str) -> bool {
        held(&self.recording).as_deref() == Some(id)
    }

    fn there(&self, path: &str) -> bool {
        !self.root.is_none(path)
    }

    fn text(&self, path: &str) -> Option<String> {
        self.known(path).ok().flatten()
    }

    /// What a file says, a byte that is no letter as `\u{fffd}` (`readText`); none only where there is no file.
    ///
    /// # Errors
    ///
    /// It is there and cannot be read now: what it holds is not known, and nothing may be made of that.
    pub(super) fn known(&self, path: &str) -> Result<Option<String>, String> {
        match self.root.read(path) {
            Ok(bytes) => Ok(Some(String::from_utf8_lossy(&bytes).into_owned())),
            Err(why) if self.there(path) => Err(why.to_string()),
            Err(_) => Ok(None),
        }
    }

    /// The names in a folder; none when it is not there.
    fn names(&self, dir: &str) -> Vec<String> {
        let mut names = self.root.list(dir).unwrap_or_default();
        names.sort();
        names
    }

    /// Every file under a folder of this device's own removed, its unfinished ones too.
    fn empties(&self, dir: &str) {
        for name in self.names(dir) {
            let path = format!("{dir}/{name}");
            if self.root.remove_file(&path).is_err() {
                self.empties(&path);
            }
        }
    }

    /// A file written whole or not at all, its folder made.
    ///
    /// # Errors
    ///
    /// Why it could not be.
    pub(super) fn write(&self, path: &str, text: &str) -> Result<(), String> {
        let dir = path.rsplit_once('/').map_or(AI, |(dir, _)| dir);
        let written = self.root.create_dir(dir).and_then(|()| self.root.write(path, text.as_bytes()));
        written.map_err(|why| why.to_string())
    }

    /// `writeWhole`: a file of this device's own; one that cannot be written is said in the log.
    /// Whether it was.
    pub(super) fn write_here(&self, path: &str, text: &str) -> bool {
        let written = self.write(path, text);
        if let Err(why) = &written {
            let name = path.rsplit('/').next().unwrap_or(path);
            self.event(&format!("A seminar's file could not be written ({name}): {why}"));
        }
        written.is_ok()
    }

    /// The seminar kept, by its deck and id.
    pub fn read(&self, deck: &str, id: &str) -> Option<Seminar> {
        seminar_codec::read(self.text(&text_of(deck, id)).as_deref())
    }

    /// `forget(deck, id)`: that seminar, or every one of the deck's, is deleted: nothing writes it again.
    pub fn forget(&self, deck: &str, id: Option<&str>) {
        held(&self.gone).insert(format!("{deck}/{}", id.unwrap_or_default()));
    }

    /// The deck is there again under its own id, by Undo, a backup or another device: its seminars are written as any other's,
    /// the one of `id` too where that is kept again.
    pub(super) fn comes_back(&self, deck: &str, id: Option<&str>) {
        let mut gone = held(&self.gone);
        gone.remove(&format!("{deck}/"));
        if let Some(id) = id {
            gone.remove(&format!("{deck}/{id}"));
        }
    }

    /// Whether a seminar of that id was ever kept or deleted here: another never takes its id.
    pub(super) fn knows(&self, deck: &str, id: &str) -> bool {
        self.there(&text_of(deck, id)) || held(&self.silenced).contains(&format!("{deck}/{id}"))
    }

    /// Its sound is deleted, whoever is still writing it.
    pub(super) fn silences(&self, deck: &str, id: &str) {
        held(&self.silenced).insert(format!("{deck}/{id}"));
    }

    fn is_gone(gone: &HashSet<String>, deck: &str, id: &str) -> bool {
        gone.contains(&format!("{deck}/")) || gone.contains(&format!("{deck}/{id}"))
    }

    /// `saveIfKept(s, mustExist)`: whether `s` is written to its synced file: not when it or its deck was deleted meanwhile, nor
    /// when it `must_exist` (a transcription's write) and is not there.
    pub fn keep(&self, s: &Seminar, must_exist: bool) -> bool {
        let gone = held(&self.gone);
        let path = text_of(&s.deck, &s.id);
        if Self::is_gone(&gone, &s.deck, &s.id) || (must_exist && !self.there(&path)) {
            return false;
        }
        let written = seminar_codec::write(s).map_err(|why| why.to_string()).and_then(|text| self.write(&path, &text));
        if let Err(why) = &written {
            self.event(&format!("A seminar could not be written: {why}"));
        }
        written.is_ok()
    }

    /// `saveWorking(s)`: the working copy, beside the sound.
    /// Whether it stands, or its seminar is gone.
    pub(super) fn keep_working(&self, s: &Seminar) -> bool {
        let gone = held(&self.gone);
        Self::is_gone(&gone, &s.deck, &s.id)
            || seminar_codec::write(s).is_ok_and(|text| self.write_here(&seminar::working(&s.deck, &s.id), &text))
    }

    pub(super) fn drop_working(&self, s: &Seminar) {
        let _ = self.root.remove_file(&seminar::working(&s.deck, &s.id));
    }

    /// Whether a seminar's sound is being brought to 16 kHz now: writing it out waits for that.
    pub fn is_converting(&self, deck: &str, id: &str) -> bool {
        held(&self.converting).contains(&format!("{deck}/{id}"))
    }

    /// `convert(deck, id)`: a seminar's recording brought to 16 kHz, if there is one; one at a time. One deleted meanwhile is not
    /// put back (B345).
    pub fn convert(&self, deck: &str, id: &str) {
        let _one = held(&self.sounds);
        let kept = seminar::audio(deck, id);
        let raw = raw_of(&kept);
        if !self.there(&raw) {
            return;
        }
        let key = format!("{deck}/{id}");
        held(&self.converting).insert(key.clone());
        if let Err(why) = to_16k(&self.root, &raw, &kept) {
            self.event(&format!("A seminar's sound could not be converted ({id}): {why}"));
        }
        // Looked for once it is in place: whoever deletes says so first, and then takes what is there.
        if held(&self.silenced).contains(&key) || Self::is_gone(&held(&self.gone), deck, id) {
            for path in [raw, kept] {
                let _ = self.root.remove_file(&path);
            }
        }
        held(&self.converting).remove(&key);
    }

    /// Said before `s`, now written out, is kept: its sound goes. An app that is ended before it went knows by this that it was to, and
    /// by nothing else: a sound that was there as the person began to keep none is theirs.
    pub(super) fn marks(&self, s: &Seminar) {
        self.write_here(&mark_of(&s.deck, &s.id), &s.transcription.at.to_string());
    }

    /// Its sound stays after all.
    pub(super) fn unmarks(&self, deck: &str, id: &str) {
        let _ = self.root.remove_file(&mark_of(deck, id));
    }

    /// The sounds that were to go as the app was ended; a mark whose seminar was not written out after it says nothing.
    fn lets_go(&self, dir: &str, names: &[String]) {
        let deck = dir.rsplit('/').next().unwrap_or_default();
        for half in names.iter().filter(|name| name.contains(&format!("{GOES}.writing-"))) {
            let _ = self.root.remove_file(&format!("{dir}/{half}"));
        }
        for id in names.iter().filter_map(|name| name.strip_suffix(GOES)) {
            let (Ok(said), Ok(text)) = (self.known(&mark_of(deck, id)), self.known(&text_of(deck, id))) else {
                continue;
            };
            let its = seminar_codec::read(text.as_deref()).map(|s| s.transcription);
            if its.is_some_and(|it| it.state == seminar::DONE && said == Some(it.at.to_string())) {
                self.delete(deck, id, true);
            }
            self.unmarks(deck, id);
        }
    }

    /// The decks' folders beside the sound.
    fn decks(&self) -> Vec<String> {
        self.names(seminar::AUDIO).iter().map(|deck| format!("{}/{deck}", seminar::AUDIO)).collect()
    }

    /// `recover()`: each working copy left behind set against its synced file and written, its sound kept at 16 kHz, the copy
    /// gone, and so the recording of one that was stopped just before; never the one recording now. One that cannot be read or
    /// written stays for the next start: only a copy that was read is ever removed. A sound that was to go goes.
    pub fn recover(&self) {
        for dir in self.decks() {
            // A working copy, or one caught as it was put in place.
            let seminar = |name: &str| {
                let name = name.strip_prefix('.').unwrap_or(name);
                name.find(seminar::WORKING).map(|at| name[..at].to_string())
            };
            let names = self.names(&dir);
            self.lets_go(&dir, &names);
            let ids: BTreeSet<String> = names.iter().filter_map(|name| seminar(name)).collect();
            for id in ids.iter().filter(|id| !self.live(id)) {
                let copies: Vec<String> = names
                    .iter()
                    .filter(|name| seminar(name).as_ref() == Some(id))
                    .map(|name| format!("{dir}/{name}"))
                    .collect();
                let kept = self.newest(&copies).and_then(|newest| {
                    let Some(s) = &newest else { return Ok((newest, true)) };
                    let synced = seminar_codec::read(self.known(&text_of(&s.deck, &s.id))?.as_deref());
                    let kept = self.keep(&seminar_recovery::promote(s, synced.as_ref()), false);
                    Ok((newest, kept))
                });
                let newest = match kept {
                    Ok((newest, true)) => newest,
                    Ok((_, false)) => continue,
                    Err(why) => {
                        self.event(&format!("A seminar could not be recovered ({id}): {why}"));
                        continue;
                    }
                };
                if let Some(s) = &newest {
                    self.convert(&s.deck, &s.id);
                    let (id, long) = (&s.id, s.duration_ms);
                    self.event(&format!("A seminar the app closed on was kept ({id}, {long} ms)"));
                }
                for path in copies {
                    let _ = self.root.remove_file(&path);
                }
            }
            // One that was stopped, and the app ended before its sound was small: its copy is gone, and its text is there.
            let stopped = names.iter().filter_map(|name| name.strip_suffix(".raw.wav"));
            for id in stopped.filter(|id| !ids.contains(*id) && !self.live(id)) {
                let deck = dir.rsplit('/').next().unwrap_or_default();
                if self.text(&text_of(deck, id)).is_some() {
                    self.convert(deck, id);
                }
            }
        }
    }

    /// The longer of a seminar's working copies, the first of two as long; none where they were read and hold none.
    fn newest(&self, copies: &[String]) -> Result<Option<Seminar>, String> {
        let mut newest: Option<Seminar> = None;
        for path in copies {
            let Some(s) = seminar_codec::read(self.known(path)?.as_deref()) else { continue };
            if newest.as_ref().is_none_or(|was| s.duration_ms > was.duration_ms) {
                newest = Some(s);
            }
        }
        Ok(newest)
    }

    /// Whether a seminar's text is gone for certain: a folder that cannot be read just now says nothing of what is in it.
    fn is_gone_for_good(&self, deck: &str, id: &str) -> bool {
        let path = text_of(deck, id);
        let mut folder = String::new();
        for name in path.split('/') {
            if !folder.is_empty() {
                let Ok(names) = self.root.list(&folder) else { return false };
                if !names.iter().any(|own| own == name) {
                    return true;
                }
                folder.push('/');
            }
            folder.push_str(name);
        }
        false
    }

    /// `sweep()`: sound, recordings, what is left of making one small, and duels whose seminar is gone, deleted here or on
    /// another device and then by sync. Never of a seminar with a working copy, nor of the one recording.
    pub fn sweep(&self) {
        for dir in self.decks() {
            let deck = dir.rsplit('/').next().unwrap_or_default();
            let names = self.names(&dir);
            let ends = [seminar::WORKING, ".raw.wav", ".wav.part", ".wav", ".duels", GOES];
            let of = |name: &String| ends.iter().find_map(|end| name.strip_suffix(end)).map(str::to_string);
            let ids: BTreeSet<String> = names.iter().filter(|name| !name.starts_with('.')).filter_map(of).collect();
            for id in ids {
                let _one = held(&self.sounds);
                let working = format!("{id}{}", seminar::WORKING);
                let copied = names.iter().any(|name| name.strip_prefix('.').unwrap_or(name).starts_with(&working));
                if self.live(&id) || copied || !self.is_gone_for_good(deck, &id) {
                    continue;
                }
                for sound in [".wav", ".raw.wav", ".wav.part", GOES].map(|end| format!("{dir}/{id}{end}")) {
                    let _ = self.root.remove_file(&sound);
                }
                self.empties(&format!("{dir}/{id}.duels"));
                self.event(&format!("A seminar's sound and duels were swept: its text is gone ({id})"));
            }
        }
    }

    /// `deleteFiles(s, soundOnly)`: its sound and working copy, and unless `sound_only` its duels and its text.
    /// Whether what was to go is gone.
    pub fn delete(&self, deck: &str, id: &str, sound_only: bool) -> bool {
        self.silences(deck, id);
        let kept = seminar::audio(deck, id);
        let mut files =
            vec![raw_of(&kept), format!("{kept}.part"), kept, seminar::working(deck, id), mark_of(deck, id)];
        if !sound_only {
            self.empties(&seminar::duels_dir(deck, id));
            files.push(text_of(deck, id));
        }
        for path in &files {
            let _ = self.root.remove_file(path);
        }
        files.iter().all(|path| !self.there(path))
    }

    /// Everything beside the sound of a deck that is gone.
    pub(super) fn drop_deck(&self, deck: &str) {
        self.empties(&seminar::audio_dir(deck));
    }

    /// `readAll()`: every seminar kept, the newest first, with what of it is on this device.
    pub fn all(&self) -> Vec<Entry> {
        let entry = |s: Seminar| {
            let kept = seminar::audio(&s.deck, &s.id);
            let size = |path: &str| self.root.size(path).unwrap_or(0);
            let sound = size(&raw_of(&kept)) + size(&kept);
            let duels = self.names(&seminar::duels_dir(&s.deck, &s.id));
            let duels = duels.iter().filter_map(|name| name.strip_suffix(".json")).map(str::to_string).collect();
            Entry { seminar: s, sound, duels }
        };
        all(&self.root).into_iter().map(entry).collect()
    }
}

/// Every seminar's text kept here, the newest first. A file that does not read is passed by, and so is a working copy.
pub(crate) fn all(root: &DataRoot) -> Vec<Seminar> {
    let folder = format!("{AI}/{}", seminar::FOLDER);
    // Each stands in its deck's folder, and nothing deeper is one.
    let own = |path: &&String| {
        let inside = path.strip_prefix(&folder).unwrap_or_default();
        inside.matches('/').count() == 2 && inside.strip_suffix(".json").is_some()
    };
    let text = |path: &String| root.read(path).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned());
    let files = root.files(&folder).unwrap_or_default();
    let mut out: Vec<Seminar> =
        files.iter().filter(own).filter_map(|path| seminar_codec::read(text(path).as_deref())).collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.started_at));
    out
}
