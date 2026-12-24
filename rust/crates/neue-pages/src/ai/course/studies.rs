//! What the panel draws of the courses (`CourseStudies.kt`, `CourseExams.kt`): the one on screen and how far it is, what the
//! study says it is doing, and how its exam went. The study itself is [`crate::study::Studies`], which every press goes to; what
//! it says is taken from there on each tick, and what is kept is read from its files.

use neue_core::ai::course::course::{self, ChapterState, Course, CourseState};
use neue_core::ai::course::{course_orphans, study_queue};
use neue_core::ai::exam::author_exam::{self, ExamRun};
use neue_core::kotlin;
use neue_profile::DataRoot;

use crate::shell::{App, Held};
use crate::study::monitor::Monitor;
use crate::study::{self, Mark, Sat};
use crate::work::{Came, Work};

/// The courses, as they are drawn.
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
    pub exam: Sat,
    /// As of when the study's own was last looked at.
    mark: Option<Mark>,
    /// Every course studied or begun, the newest first.
    courses: Vec<Course>,
    /// The sittings of each deck a course is for.
    sittings: Vec<(String, Vec<ExamRun>)>,
    /// The reading of them, on a thread of its own: a course's file may be megabytes.
    reading: Option<Work<Kept>>,
}

/// The courses and the sittings of their exams, as the files have them.
type Kept = (Vec<Course>, Vec<(String, Vec<ExamRun>)>);

impl Held for Studies {
    fn make(app: &App) -> Self {
        Studies { reading: reading(app), ..Studies::default() }
    }
}

/// The files read, on a thread of their own.
fn reading(app: &App) -> Option<Work<Kept>> {
    let root = app.folder.clone()?;
    Work::begin("the courses kept", app.waker.clone(), move |_, tell| tell.say(kept(&root))).ok()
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

    /// What the study says now, and what was read of the files once it has been. Whether anything is another thing to look at.
    pub fn hear(app: &mut App) -> bool {
        let mark = app.held::<study::Studies>().and_then(study::Studies::mark);
        let waiting = |s: &Studies| s.reading.is_some() || mark.is_some() && mark != s.mark;
        if !app.held::<Studies>().map_or(mark.is_some(), waiting) {
            return false;
        }
        app.with(|studies: &mut Studies, app| studies.follows(app, mark) | studies.found())
    }

    /// Everything the study says, taken as it says it: this holds what is drawn, and decides nothing of it.
    fn follows(&mut self, app: &App, mark: Option<Mark>) -> bool {
        if mark.is_none() || mark == self.mark {
            return false;
        }
        let Some(now) = app.held::<study::Studies>().and_then(study::Studies::stands) else { return false };
        let of = |s: &Studies| (s.running, s.exam.running, s.current.as_ref().map(|c| (c.id.clone(), c.state)));
        let before = of(self);
        (self.running, self.exam, self.can_watch) = (now.runs, now.exam, now.can_watch);
        (self.monitor, self.mark) = (now.monitor, mark);
        let shown = now.shown;
        (self.current, self.line, self.awaiting_login) = (shown.current, shown.line, shown.awaiting_login);
        (self.problem, self.copy_said) = (shown.problem, shown.copy_said);
        // Begun, ended or another: the files say something else of it than when they were read.
        if of(self) != before {
            self.reading = reading(app);
        }
        true
    }

    fn found(&mut self) -> bool {
        match self.reading.as_ref().and_then(Work::next) {
            Some(Came::Found(found)) => {
                (self.courses, self.sittings) = found;
                self.reading = None;
                true
            }
            Some(Came::Died(_)) => {
                self.reading = None;
                self.problem = Some("The courses could not be read.".to_string());
                true
            }
            Some(Came::Over) | None => false,
        }
    }

    /// Whether the files are still being read for the first time.
    pub fn being_read(&self) -> bool {
        self.reading.is_some()
    }

    /// Every course kept, the newest first.
    pub fn courses(&self) -> &[Course] {
        &self.courses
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
        study::waits(app, self.running || self.awaiting_login)
    }

    /// The courses whose deck is none of `decks`.
    pub fn orphans(&self, decks: &[String]) -> Vec<&Course> {
        course_orphans::orphaned(&self.courses, decks)
    }
}
