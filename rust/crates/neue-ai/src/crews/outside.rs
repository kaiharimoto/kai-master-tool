//! What each task of a crew read from outside the app (`CrewReviews.kt`, O.4d), and what this desk does not know of a
//! conversation: `crews/<conversation>/outside.json`, this device's alone. A write that rests on any of it waits for the
//! person's own Keep, whoever would keep it.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_log::{FOLDER, ROOT};
use neue_core::ai::crew::taint;
use neue_core::ai::crew::unwatched::{self, Unwatched};
use neue_core::ai::memory::ai_memory;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config};

use crate::remote::Files;

/// The record's key that says this desk watched the conversation from its start.
const DESK: &str = "@desk";
/// The record's key for what this desk does not know of the conversation, kept apart from any task's.
const UNKNOWN: &str = "@unknown";

/// Told of every outside read as it is recorded: Heavy Swarm puts it on the unit's draft at once.
pub type OnTaint = Box<dyn Fn(&str, &[String]) + Send + Sync>;

/// The records.
pub struct Outside {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
    /// Conversations begun here in this run of the app, marked the moment they are made: before anything can spawn.
    here: Mutex<BTreeSet<String>>,
    on_taint: Mutex<Option<OnTaint>>,
}

impl std::fmt::Debug for Outside {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Outside")
    }
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

fn path(conversation: &str) -> String {
    format!("{FOLDER}/{}/outside.json", ai_memory::safe_id(conversation))
}

/// Each task and what it read, in the order it was written down.
type Record = Vec<(String, Vec<String>)>;

fn of<'a>(record: &'a Record, key: &str) -> Option<&'a Vec<String>> {
    record.iter().find(|(name, _)| name == key).map(|(_, sources)| sources)
}

impl Outside {
    /// Those kept in `files`.
    #[must_use]
    pub fn new(files: Arc<dyn Files>) -> Self {
        Self { files, turn: Mutex::default(), here: Mutex::default(), on_taint: Mutex::default() }
    }

    /// `onTaint`.
    pub fn on_taint(&self, told: OnTaint) {
        *held(&self.on_taint) = Some(told);
    }

    /// The file's reading: nothing where there is no file, or none when it is there and cannot be read, which is unknown and
    /// so read as tainted.
    fn read(&self, conversation: &str) -> Option<Record> {
        let path = path(conversation);
        let Some(text) = self.files.read(&path) else {
            return self.files.size(&path).is_none().then(Vec::new);
        };
        let config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
        let read = json::parse_stream_quoted(&text).ok()?;
        kotlinx::object(&read)
            .ok()?
            .entries()
            .map(|(key, sources)| {
                Some((key.to_string(), <Vec<String> as kotlinx::Typed>::read(sources, &config).ok()?))
            })
            .collect()
    }

    fn write(&self, conversation: &str, record: &Record) {
        let mut all = Object::default();
        for (key, sources) in record {
            all.put(key, Element::Array(sources.iter().map(Element::string).collect()));
        }
        let _ = self.files.write(&path(conversation), Some(&json::to_text(&Element::Object(all))));
    }

    /// `all + (key to sources)`.
    fn with(mut record: Record, key: &str, sources: Vec<String>) -> Record {
        match record.iter_mut().find(|(name, _)| name == key) {
            Some((_, had)) => *had = sources,
            None => record.push((key.to_string(), sources)),
        }
        record
    }

    /// `outsideOf(conversation, task)`: what it read from outside so far. A record that cannot be read is tainted for all.
    #[must_use]
    pub fn of(&self, conversation: &str, task: &str) -> Vec<String> {
        match self.read(conversation) {
            Some(all) => of(&all, task).cloned().unwrap_or_default(),
            None => vec![taint::UNREADABLE.to_string()],
        }
    }

    /// `unknownOf(conversation)`: what this desk does not know of it: not begun here, or arrived from another device. For
    /// Claude at the desk alone, never for the crew's review or Heavy Swarm.
    #[must_use]
    pub fn unknown_of(&self, conversation: &str) -> Vec<Unwatched> {
        let all = self.read(conversation);
        let begun = held(&self.here).contains(conversation) || all.as_ref().is_some_and(|all| of(all, DESK).is_some());
        let mut out = Vec::new();
        if !begun {
            out.push(Unwatched::NotBegunHere);
        }
        let marked = all.as_ref().and_then(|all| of(all, UNKNOWN)).into_iter().flatten();
        for one in marked.filter_map(|name| Unwatched::named(name)) {
            if !out.contains(&one) {
                out.push(one);
            }
        }
        out
    }

    /// `forClaude(conversation)`: its root's real reads, then what this desk does not know.
    #[must_use]
    pub fn for_claude(&self, conversation: &str) -> Vec<String> {
        unwatched::for_claude(&self.of(conversation, ROOT), &self.unknown_of(conversation))
    }

    /// `markHere(conversation)`: begun on this desk, said the moment it is made.
    pub fn mark_here(&self, conversation: &str) {
        held(&self.here).insert(conversation.to_string());
    }

    /// `begunHere(conversation)`: marked, and in its record, which every later run reads.
    pub fn begun_here(&self, conversation: &str) {
        self.mark_here(conversation);
        let _turn = held(&self.turn);
        if let Some(all) = self.read(conversation).filter(|all| of(all, DESK).is_none()) {
            self.write(conversation, &Self::with(all, DESK, Vec::new()));
        }
    }

    /// `carry(from, to)`: `to` carries a summary of `from`: what its root had read is `to`'s root's too, and what is not
    /// known of it is not known of `to` either.
    pub fn carry(&self, from: &str, to: &str) {
        self.taint(to, ROOT, &self.of(from, ROOT));
        self.unknown(to, &self.unknown_of(from));
    }

    /// `arrived(conversation)`: its file came from another device: what was read there is not known here.
    pub fn arrived(&self, conversation: &str) {
        self.unknown(conversation, &[Unwatched::Arrived]);
    }

    fn unknown(&self, conversation: &str, more: &[Unwatched]) {
        if more.is_empty() {
            return;
        }
        let _turn = held(&self.turn);
        // An unreadable record is left as it is: it is tainted for every reader already.
        let Some(all) = self.read(conversation) else { return };
        let had = of(&all, UNKNOWN).cloned();
        let mut now: Vec<String> = Vec::new();
        for name in had.iter().flatten().cloned().chain(more.iter().map(|one| one.name().to_string())) {
            if !now.contains(&name) {
                now.push(name);
            }
        }
        if had.as_ref() != Some(&now) {
            self.write(conversation, &Self::with(all, UNKNOWN, now));
        }
    }

    /// `taint(conversation, task, sources)`: it read them from outside: every write it makes from now waits for the person.
    pub fn taint(&self, conversation: &str, task: &str, sources: &[String]) {
        if sources.is_empty() {
            return;
        }
        let _turn = held(&self.turn);
        // A fresh record in an unreadable one's place would forget it.
        let Some(all) = self.read(conversation) else { return };
        let now = taint::add(of(&all, task).map_or(&[], Vec::as_slice), sources);
        self.write(conversation, &Self::with(all, task, now));
        if let Some(told) = held(&self.on_taint).as_ref() {
            told(conversation, sources);
        }
    }

    /// `inherit(conversation, task, read)`: it read what those tasks say: their sources are its too.
    pub fn inherit(&self, conversation: &str, task: &str, read: &[String]) {
        let sources: Vec<String> = read.iter().flat_map(|one| self.of(conversation, one)).collect();
        self.taint(conversation, task, &sources);
    }
}
