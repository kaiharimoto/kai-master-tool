//! `core/ai/course/Course.kt`: the guide someone wrote that Ai studies ([`Course`]), its chapters and the replays they
//! link to, kept as `ai/courses/<id>/course.json` ([`read`], [`write`]) and saved as each step ends. It is kai's stored
//! data: unknown keys are ignored, and every shape an older build wrote reads.
//!
//! Parity lane: `course-kept`.

use super::course_reading::replay_held;
use super::{after, after_last, before, db_replay, study_queue};
use crate::ai::memory::ai_memory;
use crate::ai::web::one_line;
use crate::ai::{take, text_of, units};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::{kotlinx_class, kotlinx_enum};

kotlinx_enum! {
    /// `Course.State`.
    pub enum CourseState {
        /// `STUDYING`: going, or ready to go on when the app opens.
        Studying = "STUDYING",
        /// `PAUSED`: the person paused it.
        Paused = "PAUSED",
        /// `BLOCKED`: stopped by something only the person can fix; the note says what.
        Blocked = "BLOCKED",
        /// `DONE`: every chapter read and noted, the notes distilled.
        Done = "DONE",
    }
}

kotlinx_enum! {
    /// `Chapter.Kind`.
    pub enum ChapterKind {
        /// `UNKNOWN`.
        Unknown = "UNKNOWN",
        /// `TEXT`.
        Text = "TEXT",
        /// `VIDEO`: mostly a video, its words from the video.
        Video = "VIDEO",
    }
}

kotlinx_enum! {
    /// `Chapter.State`.
    pub enum ChapterState {
        /// `PENDING`.
        Pending = "PENDING",
        /// `READ`: its text is kept; notes not yet taken.
        Read = "READ",
        /// `NOTED`.
        Noted = "NOTED",
        /// `FAILED`.
        Failed = "FAILED",
        /// `WAITING`: a video chapter this build cannot watch yet.
        Waiting = "WAITING",
    }
}

kotlinx_class! {
    /// `Chapter`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Chapter {
        /// Its place in the guide, from 1.
        "n" => pub n: i32,
        /// Its title.
        "title" => pub title: String,
        /// Its address.
        "url" => pub url: String,
        /// Text or video.
        "kind" => pub kind: ChapterKind = ChapterKind::Unknown,
        /// Where it stands.
        "state" => pub state: ChapterState = ChapterState::Pending,
        /// What went wrong the last time.
        "error" => pub error: String = String::new(),
        /// How often it was tried.
        "attempts" => pub attempts: i32 = 0,
        /// Words of its text kept.
        "words" => pub words: i32 = 0,
        /// Its page was looked over for replays.
        "scanned" => pub scanned: bool = false,
        /// How deeply its notes were taken.
        "depth" => pub depth: i32 = 0,
        /// Its page was looked over for a video.
        "videoChecked" => pub video_checked: bool = false,
        /// The page holds a video.
        "hasVideo" => pub has_video: bool = false,
        /// Its video was watched, or given up on.
        "watched" => pub watched: bool = false,
        /// What became of its video when it was not watched.
        "videoNote" => pub video_note: String = String::new(),
        /// The last section noted.
        "notedThrough" => pub noted_through: i32 = 0,
        /// Its sections, once its notes are begun.
        "sections" => pub sections: i32 = 0,
        /// Where its notes ended when the part going now began, or -1.
        "notesMark" => pub notes_mark: i32 = -1,
        /// Its page is kept on this computer whole.
        "saved" => pub saved: bool = false,
        /// Pictures kept from its page.
        "pictures" => pub pictures: i32 = 0,
    }
}

impl Chapter {
    /// `Chapter(n, title, url)`, the rest at their defaults.
    #[must_use]
    pub fn new(n: i32, title: &str, url: &str) -> Self {
        Self {
            n,
            title: title.to_string(),
            url: url.to_string(),
            kind: ChapterKind::Unknown,
            state: ChapterState::Pending,
            error: String::new(),
            attempts: 0,
            words: 0,
            scanned: false,
            depth: 0,
            video_checked: false,
            has_video: false,
            watched: false,
            video_note: String::new(),
            noted_through: 0,
            sections: 0,
            notes_mark: -1,
            saved: false,
            pictures: 0,
        }
    }

    /// `gaveUp`: tried as often as a chapter is, and failed every time.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.state == ChapterState::Failed && self.attempts >= study_queue::ATTEMPTS
    }
}

kotlinx_class! {
    /// `ReplayRef`: a `DuelingBook` replay a chapter links to.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ReplayRef {
        /// Its place among the course's replays, from 1.
        "n" => pub n: i32,
        /// The replay's page.
        "url" => pub url: String,
        /// The chapter that links to it.
        "chapter" => pub chapter: i32,
        /// Where it stands; never waiting.
        "state" => pub state: ChapterState = ChapterState::Pending,
        /// What went wrong the last time.
        "error" => pub error: String = String::new(),
        /// How often it was tried.
        "attempts" => pub attempts: i32 = 0,
        /// Its players, once read.
        "players" => pub players: String = String::new(),
        /// Its games.
        "games" => pub games: i32 = 0,
        /// Held out of the study, for the exam.
        "exam" => pub exam: bool = false,
        /// How deeply its notes were taken.
        "depth" => pub depth: i32 = 0,
        /// The last section noted.
        "notedThrough" => pub noted_through: i32 = 0,
        /// Its sections.
        "sections" => pub sections: i32 = 0,
        /// Where its notes ended when the part going now began, or -1.
        "notesMark" => pub notes_mark: i32 = -1,
    }
}

impl ReplayRef {
    /// `ReplayRef(n, url, chapter, exam = exam)`, the rest at their defaults.
    #[must_use]
    pub fn new(n: i32, url: &str, chapter: i32, exam: bool) -> Self {
        Self {
            n,
            url: url.to_string(),
            chapter,
            state: ChapterState::Pending,
            error: String::new(),
            attempts: 0,
            players: String::new(),
            games: 0,
            exam,
            depth: 0,
            noted_through: 0,
            sections: 0,
            notes_mark: -1,
        }
    }

    /// `gaveUp`.
    #[must_use]
    pub fn gave_up(&self) -> bool {
        self.state == ChapterState::Failed && self.attempts >= study_queue::ATTEMPTS
    }

    /// `DbReplays.id(url) ?: url`: the duel it is, whatever its address carries besides.
    pub(crate) fn duel(&self) -> String {
        duel_of(&self.url)
    }
}

/// `DbReplays.id(url) ?: url`.
fn duel_of(url: &str) -> String {
    db_replay::id(url).unwrap_or_else(|| url.to_string())
}

kotlinx_class! {
    /// `Course`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Course {
        /// Its id.
        "id" => pub id: String,
        /// Where the guide starts.
        "start" => pub start: String,
        /// The guide's title.
        "title" => pub title: String = String::new(),
        /// Who wrote it.
        "author" => pub author: String = String::new(),
        /// The hosts the browser may load from, the start's own beside them.
        "hosts" => pub hosts: Vec<String> = Vec::new(),
        /// The deck the guide is about.
        "deckId" => pub deck_id: String = String::new(),
        /// Its name.
        "deckName" => pub deck_name: String = String::new(),
        /// Its chapters.
        "chapters" => pub chapters: Vec<Chapter> = Vec::new(),
        /// The contents were read.
        "listed" => pub listed: bool = false,
        /// The notes were distilled into the deck's guide.
        "distilled" => pub distilled: bool = false,
        /// Where it stands.
        "state" => pub state: CourseState = CourseState::Studying,
        /// Why it stopped.
        "note" => pub note: String = String::new(),
        /// When it was begun.
        "createdAt" => pub created_at: i64 = 0,
        /// When it last changed.
        "updatedAt" => pub updated_at: i64 = 0,
        /// Tokens spent on it, said and never a reason to stop.
        "spent" => pub spent: i64 = 0,
        /// A cap an older build gave it: read and ignored.
        "cap" => pub cap: i64 = 0,
        /// The day [`Self::loads`] counts, in days since the epoch.
        "loadsDay" => pub loads_day: i64 = 0,
        /// Pages loaded that day.
        "loads" => pub loads: i32 = 0,
        /// The guide as it was when the study began.
        "guideBefore" => pub guide_before: Option<String> = None,
        /// The person was shown what the study wrote.
        "reviewed" => pub reviewed: bool = false,
        /// The replays the chapters link to.
        "replays" => pub replays: Vec<ReplayRef> = Vec::new(),
        /// The replays' notes are in the deck's guide.
        "replaysDistilled" => pub replays_distilled: bool = false,
        /// The playbook was put together since the last notes were taken.
        "consolidated" => pub consolidated: bool = false,
        /// The notes depth the guide was last distilled at.
        "distilDepth" => pub distil_depth: i32 = 0,
        /// The held-out replays were drawn.
        "examDrawn" => pub exam_drawn: bool = false,
        /// The playbook's parts put together so far.
        "consolidateDone" => pub consolidate_done: Vec<String> = Vec::new(),
        /// The guide's parts distilled so far.
        "distilDone" => pub distil_done: Vec<String> = Vec::new(),
        /// A part begun and not finished.
        "partBegun" => pub part_begun: String = String::new(),
        /// When the study tries again; 0 when nothing waits.
        "retryAt" => pub retry_at: i64 = 0,
        /// Tries in a row that failed.
        "tries" => pub tries: i32 = 0,
    }
}

impl Course {
    /// `chapter(n)`.
    #[must_use]
    pub fn chapter(&self, n: i32) -> Option<&Chapter> {
        self.chapters.iter().find(|c| c.n == n)
    }

    /// `renoted()`: new notes were taken, so the playbook and the guide are made again from their first parts.
    #[must_use]
    pub fn renoted(&self) -> Self {
        Self {
            consolidated: false,
            distilled: false,
            consolidate_done: Vec::new(),
            distil_done: Vec::new(),
            part_begun: String::new(),
            ..self.clone()
        }
    }

    /// `with(chapter)`: put in place of the one with its number.
    #[must_use]
    pub fn with_chapter(&self, chapter: &Chapter) -> Self {
        let chapters = self.chapters.iter().map(|c| if c.n == chapter.n { chapter } else { c }).cloned().collect();
        Self { chapters, ..self.clone() }
    }

    /// `replay(n)`.
    #[must_use]
    pub fn replay(&self, n: i32) -> Option<&ReplayRef> {
        self.replays.iter().find(|r| r.n == n)
    }

    /// `with(replay)`: put in place of the one with its number.
    #[must_use]
    pub fn with_replay(&self, replay: &ReplayRef) -> Self {
        let replays = self.replays.iter().map(|r| if r.n == replay.n { replay } else { r }).cloned().collect();
        Self { replays, ..self.clone() }
    }

    /// `found(n, found, studied)`: chapter `n` scanned for replays, each duel once, a new one held out for the exam when
    /// it is drawn for it and Ai has not read it already (`studied`, `DuelingBook` ids).
    #[must_use]
    pub fn found(&self, n: i32, found: &[String], studied: &[String]) -> Self {
        let mut known: Vec<String> = self.replays.iter().map(ReplayRef::duel).collect();
        let mut next = self.replays.iter().map(|r| r.n).max().unwrap_or(0).wrapping_add(1);
        let mut replays = self.replays.clone();
        for url in found {
            let id = duel_of(url);
            if known.contains(&id) {
                continue;
            }
            replays.push(ReplayRef::new(next, url, n, replay_held(url) && !studied.contains(&id)));
            next = next.wrapping_add(1);
            known.push(id);
        }
        let c = Self { replays, ..self.clone() };
        match self.chapter(n) {
            Some(chapter) => c.with_chapter(&Chapter { scanned: true, ..chapter.clone() }),
            None => c,
        }
    }

    /// `replaysDone`: replays noted, given up on, or held out and read.
    #[must_use]
    pub fn replays_done(&self) -> usize {
        self.replays
            .iter()
            .filter(|r| r.state == ChapterState::Noted || r.gave_up() || (r.exam && r.state == ChapterState::Read))
            .count()
    }

    /// `studied`: every replay but the exam's.
    #[must_use]
    pub fn studied(&self) -> Vec<&ReplayRef> {
        self.replays.iter().filter(|r| !r.exam).collect()
    }

    /// `drawExam(studied)`: the exam drawn, once: one read or noted already is never held out.
    #[must_use]
    pub fn draw_exam(&self, studied: &[String]) -> Self {
        if self.exam_drawn {
            return self.clone();
        }
        let replays = self
            .replays
            .iter()
            .map(|r| {
                let unseen =
                    matches!(r.state, ChapterState::Pending | ChapterState::Failed) && !studied.contains(&r.duel());
                ReplayRef { exam: unseen && replay_held(&r.url), ..r.clone() }
            })
            .collect();
        Self { exam_drawn: true, replays, ..self.clone() }
    }

    /// `done`: chapters noted or given up on.
    #[must_use]
    pub fn done(&self) -> usize {
        self.chapters.iter().filter(|c| c.state == ChapterState::Noted || c.gave_up()).count()
    }

    /// `label`: its title, else where it starts.
    #[must_use]
    pub fn label(&self) -> &str {
        if kotlin::is_blank(&self.title) { &self.start } else { &self.title }
    }

    /// `deckName.ifBlank { other }`.
    pub fn deck_or(&self, other: &str) -> String {
        if kotlin::is_blank(&self.deck_name) { other.to_string() } else { one_line::joined(&self.deck_name) }
    }

    /// `author.ifBlank { "the author" }`.
    pub(crate) fn who(&self) -> &str {
        if kotlin::is_blank(&self.author) { "the author" } else { &self.author }
    }
}

/// `CourseDepth.MASTERY`, `CourseDepth.CURRENT`: the depth notes are taken at now; 1 was the first study's.
pub const DEPTH: i32 = 2;

/// `CoursePaths.ROOT`.
pub const ROOT: &str = "courses";

/// `CoursePaths.dir(id)`.
#[must_use]
pub fn dir(id: &str) -> String {
    format!("{ROOT}/{}", ai_memory::safe_id(id))
}

/// `CoursePaths.course(id)`.
#[must_use]
pub fn course_path(id: &str) -> String {
    format!("{}/course.json", dir(id))
}

/// `CoursePaths.page(id, n)`.
#[must_use]
pub fn page_path(id: &str, n: i32) -> String {
    format!("{}/pages/{n}.md", dir(id))
}

/// `CoursePaths.notes(id, n)`.
#[must_use]
pub fn notes_path(id: &str, n: i32) -> String {
    format!("{}/notes/{n}.md", dir(id))
}

/// `CoursePaths.snapshot(id, n)`.
#[must_use]
pub fn snapshot_path(id: &str, n: i32) -> String {
    format!("{}/pages/{n}.page.json", dir(id))
}

/// `CoursePaths.pictures(id, n)`.
#[must_use]
pub fn pictures_path(id: &str, n: i32) -> String {
    format!("{}/pictures/{n}", dir(id))
}

/// `CoursePaths.frames(id, n)`.
#[must_use]
pub fn frames_path(id: &str, n: i32) -> String {
    format!("{}/frames/{n}", dir(id))
}

/// `CoursePaths.replayRaw(id, n)`.
#[must_use]
pub fn replay_raw_path(id: &str, n: i32) -> String {
    format!("{}/replays/{n}.json", dir(id))
}

/// `CoursePaths.replayText(id, n)`.
#[must_use]
pub fn replay_text_path(id: &str, n: i32) -> String {
    format!("{}/replays/{n}.md", dir(id))
}

/// `CoursePaths.replayNotes(id, n)`.
#[must_use]
pub fn replay_notes_path(id: &str, n: i32) -> String {
    format!("{}/replay-notes/{n}.md", dir(id))
}

/// `CoursePaths.idFor(start, now)`: a course's id from its start and when it began.
#[must_use]
pub fn id_for(start: &str, now: i64) -> String {
    let address = before(after(start, "://"), "?").trim_end_matches('/');
    let dashed: Vec<u16> = units(&kotlin::lowercase(after_last(address, "/")))
        .into_iter()
        .map(|u| if kotlin::is_letter_or_digit(u) { u } else { u16::from(b'-') })
        .collect();
    let slug = take(text_of(&dashed).trim_matches('-'), 40);
    format!("{}-{}", if slug.is_empty() { "course" } else { &slug }, base_36(now / 1000))
}

/// `Long.toString(36)`.
fn base_36(n: i64) -> String {
    let mut left = n.unsigned_abs();
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit(u32::try_from(left % 36).unwrap_or(0), 36).unwrap_or('0'));
        left /= 36;
        if left == 0 {
            break;
        }
    }
    if n < 0 {
        out.push('-');
    }
    out.iter().rev().collect()
}

/// `CourseCodec.json`.
const JSON: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

/// `CourseCodec.read(text)`: the course; none for nothing, blank or a file that does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Course> {
    kotlinx::decode(text.filter(|t| !kotlin::is_blank(t))?, &JSON).ok()
}

/// `CourseCodec.write(course)`.
///
/// # Errors
///
/// None that a course can hold: it has no floats.
pub fn write(course: &Course) -> Result<String, Failure> {
    kotlinx::encode(course, &JSON)
}
