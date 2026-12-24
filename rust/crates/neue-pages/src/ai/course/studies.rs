//! What the panel knows of the courses (`CourseStudies.kt`, `CourseExams.kt`): the one on screen and how far it is, what the
//! study says it is doing, and how its exam went. Read from the files a study keeps.

use neue_core::ai::blind_work;
use neue_core::ai::course::course::{self, ChapterState, Course, CourseState, DEPTH};
use neue_core::ai::course::{course_orphans, study_queue};
use neue_core::ai::exam::author_exam::{self, ExamRun};
use neue_core::kotlin;
use neue_profile::DataRoot;

use super::monitor::Monitor;
use crate::shell::{App, Held};
use crate::work::{Came, Work};

/// What a course stopped by the person says (`STOPPED`).
const STOPPED: &str = "Stopped.";
/// What one says that waits for the person's login (`AWAITING_LOGIN`).
const AWAITING: &str = "Waiting for you to log in to the course, then Begin.";

/// An exam being sat, or the last one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exam {
    /// Whether it is being sat now.
    pub running: bool,
    /// What it is doing, or how it went.
    pub line: String,
    /// The course that is said of.
    pub course: String,
    /// Whether it is the control: the same positions with nothing learned.
    pub control: bool,
}

/// The courses.
#[derive(Default)]
pub struct Studies {
    /// The course on screen: being studied, waiting for the login, or the last one studied.
    pub current: Option<Course>,
    /// What it is doing, in words.
    pub line: String,
    /// Whether the browser waits for the person to log in and press Begin.
    pub awaiting_login: bool,
    /// Whether a study is going.
    pub running: bool,
    /// What the person should see, when a study could not start or stopped.
    pub problem: Option<String>,
    /// What became of the last copy saved.
    pub copy_said: Option<String>,
    /// Whether this device can take notes from a video that has no captions.
    pub can_watch: bool,
    /// What it reads beside what it writes.
    pub monitor: Monitor,
    /// Its exam.
    pub exam: Exam,
    /// Every course studied or begun, the newest first.
    courses: Vec<Course>,
    /// The sittings of each deck a course is for.
    sittings: Vec<(String, Vec<ExamRun>)>,
    /// The first reading of them, on a thread of its own: a course's file may be megabytes.
    reading: Option<Work<Kept>>,
}

/// The courses and the sittings of their exams, as the files have them.
type Kept = (Vec<Course>, Vec<(String, Vec<ExamRun>)>);

impl Held for Studies {
    fn make(app: &App) -> Self {
        let read = |root: DataRoot| {
            Work::begin("the courses kept", app.waker.clone(), move |_, tell| tell.say(kept(&root))).ok()
        };
        Studies { reading: app.folder.clone().and_then(read), ..Studies::default() }
    }
}

fn words(root: &DataRoot, path: &str) -> Option<String> {
    String::from_utf8(root.read(&format!("ai/{path}")).ok()?).ok()
}

/// Every course kept, the newest first.
fn courses(root: &DataRoot) -> Vec<Course> {
    let named = |id: String| course::read(words(root, &course::course_path(&id)).as_deref());
    let folders = root.list(&format!("ai/{}", course::ROOT)).unwrap_or_default();
    let mut all: Vec<Course> = folders.into_iter().filter_map(named).collect();
    all.sort_by_key(|course| std::cmp::Reverse(course.updated_at));
    all
}

/// Every course kept, and what was sat of their exams.
fn kept(root: &DataRoot) -> Kept {
    let courses = courses(root);
    let mut decks: Vec<&str> = courses.iter().map(|course| course.deck_id.as_str()).collect();
    decks.sort_unstable();
    decks.dedup();
    let sat = |deck: &str| author_exam::read(words(root, &author_exam::path(deck)).as_deref());
    let sittings = decks.into_iter().map(|deck| (deck.to_string(), sat(deck))).collect();
    (courses, sittings)
}

/// Whether a chapter or a replay has been read.
pub(super) fn read(state: ChapterState) -> bool {
    matches!(state, ChapterState::Read | ChapterState::Noted)
}

/// The held-out replays of `course` that have been read: what its exam can ask.
pub(super) fn held(course: &Course) -> usize {
    course.replays.iter().filter(|r| r.exam && read(r.state)).count()
}

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// What a finished course has left to study, in words (`moreToStudy`).
fn more_to_study(course: &Course) -> String {
    let count = |of: &dyn Fn(&course::Chapter) -> bool| course.chapters.iter().filter(|c| of(c)).count();
    let shallow = count(&|c| c.state == ChapterState::Noted && c.depth < DEPTH);
    let unsaved = count(&|c| !c.saved && (read(c.state) || c.state == ChapterState::Waiting));
    let left = course.replays.iter().filter(|r| r.state != ChapterState::Noted && !r.gave_up() && !r.exam).count();
    let replays =
        |lead: &str| if left > 0 { format!(", and {lead}{left} replay{}.", s(left)) } else { ".".to_string() };
    if unsaved > 0 && shallow == 0 {
        format!(
            "This version keeps every page of a course on this computer \u{2014} its pictures and links too \u{2014} so it is \
             never opened again. It can keep the {unsaved} page{} it read before{}",
            s(unsaved),
            replays("study ")
        )
    } else if shallow > 0 {
        format!(
            "This version studies a course to mastery: section by section, every card checked, a playbook written as it goes. It \
             can take {shallow} chapter{} again from what it kept, without loading a page{}",
            s(shallow),
            replays("")
        )
    } else if left > 0 {
        format!("It links to {left} DuelingBook replay{} not studied yet.", s(left))
    } else {
        "This version can study the DuelingBook replays a course links to: it looks for them in each chapter first."
            .into()
    }
}

impl Studies {
    /// The courses and their exams as the files have them now.
    pub fn read(&mut self, root: &DataRoot) {
        // One still being read is older than this.
        self.reading = None;
        (self.courses, self.sittings) = kept(root);
        let id = self.current.as_ref().map(|course| course.id.clone());
        if let Some(now) = id.and_then(|id| self.courses.iter().find(|course| course.id == id)) {
            self.current = Some(now.clone());
        }
    }

    /// What the first reading found, once it has: the course to go on with is then on screen. Whether anything came.
    pub fn hear(app: &mut App) -> bool {
        if app.held::<Studies>().is_none_or(|studies| studies.reading.is_none()) {
            return false;
        }
        app.with(|studies: &mut Studies, _| match studies.reading.as_ref().and_then(Work::next) {
            Some(Came::Found(found)) => {
                (studies.courses, studies.sittings) = found;
                studies.reading = None;
                studies.reopen();
                true
            }
            Some(Came::Died(_)) => {
                studies.reading = None;
                studies.problem = Some("The courses could not be read.".to_string());
                true
            }
            Some(Came::Over) | None => false,
        })
    }

    /// Whether the files are still being read for the first time.
    pub fn being_read(&self) -> bool {
        self.reading.is_some()
    }

    /// Every course kept, the newest first.
    pub fn courses(&self) -> &[Course] {
        &self.courses
    }

    /// The course to go on with, as the app opens: the one being studied, the one paused, one finished with study left in it,
    /// or one that stopped on something the person can mend (`reopen`). None begins by itself.
    fn reopen(&mut self) {
        let first = |of: &dyn Fn(&Course) -> bool| self.courses.iter().find(|course| of(course));
        let going = first(&|c| c.state == CourseState::Studying).or_else(|| first(&|c| c.state == CourseState::Paused));
        let done = || first(&|c| c.state == CourseState::Done && study_queue::more(c, self.can_watch));
        let stopped = || first(&|c| c.state == CourseState::Blocked && c.note != STOPPED);
        let (course, line) = if let Some(course) = going {
            let line = if course.note == AWAITING {
                "Log in to the course in the browser window \u{2014} Go on opens it \u{2014} then press Begin."
                    .to_string()
            } else {
                study_queue::line(course, &study_queue::next(course, self.can_watch))
            };
            (course, line)
        } else if let Some(course) = done() {
            (course, more_to_study(course))
        } else if let Some(course) = stopped() {
            (course, course.note.clone())
        } else {
            return;
        };
        (self.current, self.line) = (Some(course.clone()), line);
    }

    /// A finished course with more to study put aside, until the app opens again.
    pub(super) fn dismiss(&mut self) {
        if !self.running {
            (self.current, self.line) = (None, String::new());
        }
    }

    /// The course on screen while it is being studied, waits, or has more to study.
    pub(super) fn studying(&self) -> Option<&Course> {
        let done = |c: &&Course| c.state == CourseState::Done && !self.running && !self.more(c);
        self.current.as_ref().filter(|c| !done(c))
    }

    /// Whether a finished course has study left that this device can do.
    pub(super) fn more(&self, course: &Course) -> bool {
        course.state == CourseState::Done && !self.running && study_queue::more(course, self.can_watch)
    }

    /// The last course of `deck` whose exam can be sat.
    pub(super) fn examined(&self, deck: Option<&str>) -> Option<&Course> {
        self.courses.iter().find(|c| Some(c.deck_id.as_str()) == deck && held(c) > 0)
    }

    /// The last sitting of `course`'s exam, or of its control.
    pub(super) fn last(&self, course: &Course, control: bool) -> Option<&ExamRun> {
        let (_, runs) = self.sittings.iter().find(|(deck, _)| *deck == course.deck_id)?;
        let own = |run: &&ExamRun| run.course == course.id || kotlin::is_blank(&run.course);
        runs.iter().filter(own).rfind(|run| run.control == control)
    }

    /// Why an exam cannot be sat now, or none.
    pub(super) fn exam_refusal(&self, app: &App) -> Option<String> {
        if self.running || self.awaiting_login {
            let why =
                "The study is going: the exam waits until it is paused or done, so it asks one state of knowledge.";
            return Some(why.to_string());
        }
        let provider = app.settings().ai.connection().map(|connection| connection.provider.as_str());
        blind_work::refusal(provider, "The exam")
    }

    /// The courses whose deck is none of `decks`.
    pub fn orphans(&self, decks: &[String]) -> Vec<&Course> {
        course_orphans::orphaned(&self.courses, decks)
    }

    /// The course `id`, whose deck is gone, pointed at a deck of the library, by the person's click alone. Why it could not be.
    pub fn repoint(
        &mut self,
        root: &DataRoot,
        id: &str,
        (deck, name): (&str, &str),
        decks: &[String],
    ) -> Result<(), String> {
        let all = courses(root);
        let course = all.iter().find(|course| course.id == id).ok_or("That course could not be read.")?;
        let busy = self.running || self.exam.running;
        if let Some(why) = course_orphans::refusal(course, deck, decks, &all, busy) {
            return Err(why.to_string());
        }
        let now = course_orphans::repoint(course, deck, name, crate::library::now());
        let text = course::write(&now).map_err(|why| format!("That course could not be written: {why:?}"))?;
        let path = format!("ai/{}", course::course_path(id));
        root.write(&path, text.as_bytes()).map_err(|why| format!("That course could not be kept: {why}"))?;
        self.read(root);
        Ok(())
    }
}
