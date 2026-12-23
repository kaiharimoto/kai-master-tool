//! `core/ai/seminar/Seminar.kt`: a seminar as it is kept ([`Seminar`], `ai/seminars/<deck>/<id>.json`, kai's stored data,
//! its names stable), and where its files are (`SeminarPaths`).
//!
//! Parity lane: `seminars`.

use crate::ai::memory::ai_memory::safe_id;
use crate::kotlin;
use crate::kotlinx::Map;
use crate::kotlinx_class;

kotlinx_class! {
    /// `Pause`: when on the seminar's clock, and how long it lasted on the machine's.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Pause {
        /// When.
        "at" => pub at: i64 = 0,
        /// How long.
        "forMs" => pub for_ms: i64 = 0,
    }
}

kotlinx_class! {
    /// `SeminarEvent`: one thing the person did, on the seminar's clock.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SeminarEvent {
        /// When, in ms.
        "at" => pub at: i64 = 0,
        /// Its kind.
        "kind" => pub kind: String = String::new(),
        /// Its words, as the screen would say them.
        "words" => pub words: String = String::new(),
        /// What it points at, by id.
        "refs" => pub refs: Map<String, String> = Map::default(),
    }
}

impl SeminarEvent {
    /// An event.
    #[must_use]
    pub fn new(at: i64, kind: &str, words: &str, refs: &[(&str, &str)]) -> Self {
        let refs = refs.iter().map(|(k, v)| ((*k).to_string(), (*v).to_string())).collect();
        Self { at, kind: kind.to_string(), words: words.to_string(), refs: Map(refs) }
    }

    /// `refs[key]`.
    pub(crate) fn reference(&self, key: &str) -> Option<&str> {
        self.refs.0.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// `SeminarEvent.PAGE`.
pub const PAGE: &str = "page";
/// `SeminarEvent.DECK_OPENED`.
pub const DECK_OPENED: &str = "deck-opened";
/// `SeminarEvent.DECK_EDIT`.
pub const DECK_EDIT: &str = "deck-edit";
/// `SeminarEvent.CARD_OPENED`.
pub const CARD_OPENED: &str = "card-opened";
/// `SeminarEvent.CARD_SELECTED`.
pub const CARD_SELECTED: &str = "card-selected";
/// `SeminarEvent.GROUPS`.
pub const GROUPS: &str = "groups";
/// `SeminarEvent.DUEL_NEW`.
pub const DUEL_NEW: &str = "duel-new";
/// `SeminarEvent.OPENING_HAND`.
pub const OPENING_HAND: &str = "opening-hand";
/// `SeminarEvent.DUEL_MOVE`.
pub const DUEL_MOVE: &str = "duel-move";
/// `SeminarEvent.DUEL_NOTE`.
pub const DUEL_NOTE: &str = "duel-note";
/// `SeminarEvent.REPLAY`.
pub const REPLAY: &str = "replay";
/// `SeminarEvent.MARK`.
pub const MARK: &str = "mark";
/// `SeminarEvent.PAUSE`.
pub const PAUSE: &str = "pause";
/// `SeminarEvent.RESUME`.
pub const RESUME: &str = "resume";
/// `SeminarEvent.KINDS`: every kind this build writes; a reader passes over one it does not know.
pub const KINDS: [&str; 14] = [
    PAGE,
    DECK_OPENED,
    DECK_EDIT,
    CARD_OPENED,
    CARD_SELECTED,
    GROUPS,
    DUEL_NEW,
    OPENING_HAND,
    DUEL_MOVE,
    DUEL_NOTE,
    REPLAY,
    MARK,
    PAUSE,
    RESUME,
];
/// `SeminarEvent.CARD`, a key of the references.
pub const CARD: &str = "card";
/// `SeminarEvent.SECTION`.
pub const SECTION: &str = "section";
/// `SeminarEvent.BEFORE`.
pub const BEFORE: &str = "before";
/// `SeminarEvent.AFTER`.
pub const AFTER: &str = "after";
/// `SeminarEvent.WHERE`.
pub const WHERE: &str = "where";
/// `SeminarEvent.REPLAY_ID`.
pub const REPLAY_ID: &str = "replay";

kotlinx_class! {
    /// `SpeechSegment`: what was said, kept word for word.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SpeechSegment {
        /// From, in ms on the seminar's clock.
        "from" => pub from: i64 = 0,
        /// To.
        "to" => pub to: i64 = 0,
        /// The words.
        "text" => pub text: String = String::new(),
    }
}

kotlinx_class! {
    /// A stretch of the seminar's clock whose sound held no voice, and so was not written out. Not Kotlin's (`seminar_heard`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Stretch {
        /// From, in ms.
        "from" => pub from: i64 = 0,
        /// To.
        "to" => pub to: i64 = 0,
    }
}

/// `Transcription.NONE`.
pub const NONE: &str = "none";
/// `Transcription.PARTIAL`.
pub const PARTIAL: &str = "partial";
/// `Transcription.DONE`.
pub const DONE: &str = "done";

kotlinx_class! {
    /// `Transcription`: where a seminar's transcription stands.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Transcription {
        /// None, partial or done.
        "state" => pub state: String = NONE.to_string(),
        /// How far into the sound it has read.
        "upToMs" => pub up_to_ms: i64 = 0,
        /// The model.
        "model" => pub model: String = String::new(),
        /// The language.
        "language" => pub language: String = String::new(),
        /// When.
        "at" => pub at: i64 = 0,
    }
}

impl Default for Transcription {
    fn default() -> Self {
        Self { state: NONE.to_string(), up_to_ms: 0, model: String::new(), language: String::new(), at: 0 }
    }
}

/// `Seminar.VERSION`.
pub const VERSION: i32 = 1;

kotlinx_class! {
    /// `Seminar`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Seminar {
        /// The file's version.
        "version" => pub version: i32 = VERSION,
        /// Its id.
        "id" => pub id: String = String::new(),
        /// The person's own name for it.
        "title" => pub title: String = String::new(),
        /// The deck it teaches: its id.
        "deck" => pub deck: String = String::new(),
        /// Its name.
        "deckName" => pub deck_name: String = String::new(),
        /// Its print.
        "deckPrint" => pub deck_print: String = String::new(),
        /// When it began, on the machine's clock.
        "startedAt" => pub started_at: i64 = 0,
        /// How long it ran on its own clock.
        "durationMs" => pub duration_ms: i64 = 0,
        /// Its pauses.
        "pauses" => pub pauses: Vec<Pause> = Vec::new(),
        /// What the person did, in time order.
        "events" => pub events: Vec<SeminarEvent> = Vec::new(),
        /// What the person said.
        "speech" => pub speech: Vec<SpeechSegment> = Vec::new(),
        /// Where its transcription stands.
        "transcription" => pub transcription: Transcription = Transcription::default(),
        /// Events left out once the log was full.
        "dropped" => pub dropped: i32 = 0,
        /// Where on the seminar's clock its sound begins.
        "soundFrom" => pub sound_from: i64 = 0,
        /// What was not written out, since it held no voice. Not Kotlin's: absent when there is none, so a file without any is
        /// written as Kotlin writes it, and Kotlin passes over it.
        "unheard" never => pub unheard: Vec<Stretch> = Vec::new(),
    }
}

/// `SeminarPaths.FOLDER`, under Ai's folder.
pub const FOLDER: &str = "seminars";
/// `SeminarPaths.AUDIO`, under the data folder: this device's alone, never synced or backed up.
pub const AUDIO: &str = "seminar-audio";
/// `SeminarPaths.WORKING`: the ending of a working copy's name.
pub const WORKING: &str = ".timeline.json";

fn deck_folder(deck: &str) -> String {
    safe_id(if kotlin::is_blank(deck) { "no-deck" } else { deck })
}

/// `SeminarPaths.dir(deck)`.
#[must_use]
pub fn dir(deck: &str) -> String {
    format!("{FOLDER}/{}", deck_folder(deck))
}

/// `SeminarPaths.path(deck, id)`: a seminar's timeline.
#[must_use]
pub fn path(deck: &str, id: &str) -> String {
    format!("{}/{}.json", dir(deck), safe_id(id))
}

/// `SeminarPaths.audioDir(deck)`.
#[must_use]
pub fn audio_dir(deck: &str) -> String {
    format!("{AUDIO}/{}", deck_folder(deck))
}

/// `SeminarPaths.audio(deck, id)`: its sound.
#[must_use]
pub fn audio(deck: &str, id: &str) -> String {
    format!("{}/{}.wav", audio_dir(deck), safe_id(id))
}

/// `SeminarPaths.working(deck, id)`: its working copy while it records.
#[must_use]
pub fn working(deck: &str, id: &str) -> String {
    format!("{}/{}{WORKING}", audio_dir(deck), safe_id(id))
}

/// `SeminarPaths.duelsDir(deck, id)`.
#[must_use]
pub fn duels_dir(deck: &str, id: &str) -> String {
    format!("{}/{}.duels", audio_dir(deck), safe_id(id))
}

/// `SeminarPaths.duel(deck, id, duelId)`: a duel it played, kept as its log beside its sound: a log holds the seed.
#[must_use]
pub fn duel(deck: &str, id: &str, duel_id: &str) -> String {
    format!("{}/{}.json", duels_dir(deck, id), safe_id(duel_id))
}

/// `SeminarPaths.id(now, salt)`: a seminar's id: when it began, so a listing sorts by age.
#[must_use]
pub fn id(now: i64, salt: i32) -> String {
    if salt > 0 { format!("s{now}-{salt}") } else { format!("s{now}") }
}
