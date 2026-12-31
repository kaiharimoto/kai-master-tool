//! What each task of a crew read from outside the app (`CrewReviews.kt`, O.4d), and what this desk does not know of a
//! conversation: `crews/<conversation>/outside.json`, this device's alone. A write that rests on any of it waits for the
//! person's own Keep, whoever would keep it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use neue_core::ai::crew::crew_log::{FOLDER, ROOT};
use neue_core::ai::crew::taint;
use neue_core::ai::crew::unwatched::{self, Unwatched};
use neue_core::ai::memory::ai_memory;
use neue_core::ai::web::one_line;
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config};

use crate::remote::{Files, kept};

/// The record's key that says this desk watched the conversation from its start.
const DESK: &str = "@desk";
/// The record's key for what this desk does not know of the conversation, kept apart from any task's.
const UNKNOWN: &str = "@unknown";
/// The record's key for what every task of it is to be read as having read: its record did not read as it was deleted.
const ALL: &str = "@all";
/// The folder of the conversations' own files.
const SESSIONS: &str = "sessions";

/// Told of every outside read as it is recorded: Heavy Swarm puts it on the unit's draft at once.
pub type OnTaint = Box<dyn Fn(&str, &[String]) + Send + Sync>;

/// The records.
pub struct Outside {
    files: Arc<dyn Files>,
    turn: Mutex<()>,
    /// Conversations begun here in this run of the app, marked the moment they are made: before anything can spawn.
    here: Mutex<BTreeSet<String>>,
    /// What is not in its conversation's record yet, as the record would have it: the disk refused it, or the record did not
    /// read just then. Read with the record, and written as soon as it can be.
    unwritten: Mutex<BTreeMap<String, Record>>,
    /// Conversations deleted here in this run of the app. Their records went with them, and an agent of theirs may be in the
    /// middle of a step: what each had read stays in `unwritten`.
    ended: Mutex<BTreeSet<String>>,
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
        Self {
            files,
            turn: Mutex::default(),
            here: Mutex::default(),
            unwritten: Mutex::default(),
            ended: Mutex::default(),
            on_taint: Mutex::default(),
        }
    }

    /// `onTaint`.
    pub fn on_taint(&self, told: OnTaint) {
        *held(&self.on_taint) = Some(told);
    }

    /// The file's reading: nothing where there is no file, or none when it is there and cannot be read, which is unknown and
    /// so read as tainted.
    fn read(&self, conversation: &str) -> Option<Record> {
        let Some(text) = kept(&*self.files, &path(conversation)).ok()? else { return Some(Vec::new()) };
        let config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
        let read: kotlinx::Map<String, Vec<String>> = kotlinx::decode(&text, &config).ok()?;
        Some(read.0)
    }

    fn write(&self, conversation: &str, record: &Record) -> Result<(), String> {
        self.files.write(&path(conversation), Some(&Self::text(record)))
    }

    fn text(record: &Record) -> String {
        let mut all = Object::default();
        for (key, sources) in record {
            all.put(key, Element::Array(sources.iter().map(Element::string).collect()));
        }
        json::to_text(&Element::Object(all))
    }

    /// `all + (key to sources)`.
    fn with(mut record: Record, key: &str, sources: Vec<String>) -> Record {
        match record.iter_mut().find(|(name, _)| name == key) {
            Some((_, had)) => *had = sources,
            None => record.push((key.to_string(), sources)),
        }
        record
    }

    /// `all` with what `more` says of each beside it.
    fn joined(all: Record, more: &Record) -> Record {
        more.iter().fold(all, |all, (key, sources)| {
            let now = taint::add(of(&all, key).map_or(&[], Vec::as_slice), sources);
            Self::with(all, key, now)
        })
    }

    /// `outsideOf(conversation, task)`: what it read from outside so far. A record that cannot be read is tainted for all.
    #[must_use]
    pub fn of(&self, conversation: &str, task: &str) -> Vec<String> {
        let (all, more) = self.known(conversation);
        let read = match &all {
            Some(all) => of(all, task).cloned().unwrap_or_default(),
            None => vec![taint::UNREADABLE.to_string()],
        };
        let every = all.as_ref().and_then(|all| of(all, ALL));
        every.into_iter().chain(of(&more, ALL)).chain(of(&more, task)).fold(read, |read, more| taint::add(&read, more))
    }

    /// `unknownOf(conversation)`: what this desk does not know of it: not begun here, or arrived from another device. For
    /// Claude at the desk alone, never for the crew's review or Heavy Swarm.
    #[must_use]
    pub fn unknown_of(&self, conversation: &str) -> Vec<Unwatched> {
        let (all, more) = self.known(conversation);
        let begun = held(&self.here).contains(conversation) || all.as_ref().is_some_and(|all| of(all, DESK).is_some());
        let mut out = Vec::new();
        if !begun {
            out.push(Unwatched::NotBegunHere);
        }
        let marked = all.iter().chain([&more]).filter_map(|all| of(all, UNKNOWN)).flatten();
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

    /// Whether it was begun in this run of the app, and is not deleted.
    pub(super) fn is_here(&self, conversation: &str) -> bool {
        held(&self.here).contains(conversation)
    }

    /// Whether it is there to be opened. One that was deleted is again, when it comes from another device or a backup.
    pub(super) fn is_kept(&self, conversation: &str) -> bool {
        !self.files.is_none(&format!("{SESSIONS}/{}.json", ai_memory::safe_id(conversation)))
    }

    /// Whether it was deleted in this run of the app, and has not come back.
    pub(super) fn is_ended(&self, conversation: &str) -> bool {
        held(&self.ended).contains(conversation) && !self.is_kept(conversation)
    }

    /// It is deleted, and its record is about to go: what its tasks read is remembered while the app runs, so that one still in
    /// the middle of a step writes as the reader it is.
    pub(super) fn ends(&self, conversation: &str) {
        let _turn = held(&self.turn);
        self.is_over(conversation);
    }

    /// The same, its turn taken already.
    fn is_over(&self, conversation: &str) {
        let was =
            self.read(conversation).unwrap_or_else(|| vec![(ALL.to_string(), vec![taint::UNREADABLE.to_string()])]);
        let mut unwritten = held(&self.unwritten);
        let waiting = unwritten.remove(conversation).unwrap_or_default();
        unwritten.insert(conversation.to_string(), Self::joined(was, &waiting));
        held(&self.ended).insert(conversation.to_string());
        held(&self.here).remove(conversation);
    }

    /// Everything is forgotten: every conversation known of, and `more`, is ended as a deleted one is. The conversations' own
    /// files go here too, before anybody else has a turn: while one is still there its conversation counts as kept, and its record
    /// would be written after all.
    pub(super) fn all_end(&self, more: impl IntoIterator<Item = String>) {
        let _turn = held(&self.turn);
        let mut all: BTreeSet<String> = more.into_iter().collect();
        all.extend(self.files.list(SESSIONS).iter().filter_map(|name| name.strip_suffix(".json")).map(str::to_string));
        all.extend(held(&self.here).iter().cloned());
        all.extend(held(&self.unwritten).keys().cloned());
        for conversation in &all {
            self.is_over(conversation);
        }
        self.files.remove_folder(SESSIONS);
    }

    /// `begunHere(conversation)`: marked, and in its record, which every later run reads. Nothing of one that is gone by now.
    ///
    /// # Errors
    ///
    /// It is marked for this run of the app alone.
    pub fn begun_here(&self, conversation: &str) -> Result<(), String> {
        let _turn = held(&self.turn);
        if self.is_ended(conversation) {
            return Ok(());
        }
        self.mark_here(conversation);
        if let Some(all) = self.read(conversation).filter(|all| of(all, DESK).is_none()) {
            self.write(conversation, &Self::with(all, DESK, Vec::new()))?;
        }
        Ok(())
    }

    /// `carry(from, to)`: `to` carries a summary of `from`: what its root had read is `to`'s root's too, and what is not
    /// known of it is not known of `to` either.
    ///
    /// # Errors
    ///
    /// One of them could not be written down: nothing is to be carried.
    pub fn carry(&self, from: &str, to: &str) -> Result<(), String> {
        self.taint(to, ROOT, &self.of(from, ROOT))?;
        self.unknown(to, &self.unknown_of(from))
    }

    /// `arrived(conversation)`: its file came from another device: what was read there is not known here.
    ///
    /// # Errors
    ///
    /// It could not be written down.
    pub fn arrived(&self, conversation: &str) -> Result<(), String> {
        self.unknown(conversation, &[Unwatched::Arrived])
    }

    /// `arrived(conversations)`: the same of several, each in a record of its own, written side by side. Asked before their files
    /// are in their places, so that an app ended in between leaves none that is not marked.
    ///
    /// # Errors
    ///
    /// One could not be written down: none of them is to be put in its place.
    pub fn all_arrived(&self, conversations: &[String]) -> Result<(), String> {
        let _turn = held(&self.turn);
        let mut unwritten = held(&self.unwritten);
        let (mut marked, mut files) = (Vec::new(), Vec::new());
        for conversation in conversations {
            let waiting = unwritten.entry(conversation.clone()).or_default();
            let all =
                taint::add(of(waiting, UNKNOWN).map_or(&[], Vec::as_slice), &[Unwatched::Arrived.name().to_string()]);
            *waiting = Self::with(std::mem::take(waiting), UNKNOWN, all);
            // As in `settle`: one that is deleted, or whose record does not read, goes on waiting.
            if self.is_ended(conversation) {
                continue;
            }
            let Some(was) = self.read(conversation) else { continue };
            let all = Self::joined(was.clone(), waiting);
            if all != was {
                files.push((path(conversation), Self::text(&all)));
            }
            marked.push(conversation);
        }
        self.files.write_all(&files)?;
        for conversation in marked {
            unwritten.remove(conversation);
        }
        Ok(())
    }

    fn unknown(&self, conversation: &str, more: &[Unwatched]) -> Result<(), String> {
        if more.is_empty() {
            return Ok(());
        }
        self.add(conversation, UNKNOWN, &more.iter().map(|one| one.name().to_string()).collect::<Vec<_>>())
    }

    /// `taint(conversation, task, sources)`: it read them from outside: every write it makes from now waits for the person.
    ///
    /// # Errors
    ///
    /// It could not be written down: true while the app runs, and gone after. Whatever read them goes no further.
    pub fn taint(&self, conversation: &str, task: &str, sources: &[String]) -> Result<(), String> {
        if sources.is_empty() {
            return Ok(());
        }
        let done = self.add(conversation, task, sources);
        if let Some(told) = held(&self.on_taint).as_ref() {
            told(conversation, sources);
        }
        done
    }

    /// `providerRan(conversation, task, name, summary)`: `task`'s provider ran `name` on its own side, or a command-line app a
    /// tool of its own. What it read there never passes through the app, so where it may have read outside the task is marked.
    ///
    /// # Errors
    ///
    /// As `taint`'s.
    pub fn provider_ran(&self, conversation: &str, task: &str, name: &str, summary: &str) -> Result<(), String> {
        if !taint::provider_reads(name) {
            return Ok(());
        }
        let source = format!("{}: {name} {summary}", taint::PROVIDER_WEB);
        self.taint(conversation, task, &[one_line::of(&source, one_line::MAX, false)])
    }

    /// `more` put under `key`: in the record, or kept until it can be.
    fn add(&self, conversation: &str, key: &str, more: &[String]) -> Result<(), String> {
        let _turn = held(&self.turn);
        {
            let mut unwritten = held(&self.unwritten);
            let waiting = unwritten.entry(conversation.to_string()).or_default();
            let all = taint::add(of(waiting, key).map_or(&[], Vec::as_slice), more);
            *waiting = Self::with(std::mem::take(waiting), key, all);
        }
        self.settle(conversation)
    }

    /// What waits to be written put into its record, where that reads. One that does not is left as it is: it is read as
    /// tainted by everyone, and a fresh one in its place would forget it. The turn is the caller's.
    fn settle(&self, conversation: &str) -> Result<(), String> {
        let mut unwritten = held(&self.unwritten);
        let Some(more) = unwritten.get(conversation) else { return Ok(()) };
        // A deleted one's record is not begun again.
        if self.is_ended(conversation) {
            return Ok(());
        }
        let Some(was) = self.read(conversation) else { return Ok(()) };
        let all = Self::joined(was.clone(), more);
        if all != was {
            self.write(conversation, &all)?;
        }
        unwritten.remove(conversation);
        Ok(())
    }

    /// The record, or none where it does not read, and what is still to be written into it.
    fn known(&self, conversation: &str) -> (Option<Record>, Record) {
        let _turn = held(&self.turn);
        // Refused still, it goes on waiting, and is read from here.
        let _ = self.settle(conversation);
        (self.read(conversation), held(&self.unwritten).get(conversation).cloned().unwrap_or_default())
    }

    /// `inherit(conversation, task, read)`: it read what those tasks say: their sources are its too.
    ///
    /// # Errors
    ///
    /// As [`Self::taint`]'s.
    pub fn inherit(&self, conversation: &str, task: &str, read: &[String]) -> Result<(), String> {
        let sources: Vec<String> = read.iter().flat_map(|one| self.of(conversation, one)).collect();
        self.taint(conversation, task, &sources)
    }
}
