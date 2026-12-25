//! Study a course (`ai/course/CourseStudies.kt`): a guide someone wrote, learned unattended in the person's own browser, a step at
//! a time, one course at a time. The person pastes its address and logs in once ([`Studies::prepare`], [`Studies::begin`]);
//! everything after is the study's, and what it wrote waits for them ([`Reviews`]).
//!
//! - **The window owns what the person does**; the work is a thread's, on [`engine`], which saves after every step. What is
//!   shown of it is read from [`Studies::shown`].
//! - **Pause, Stop and Go on wait for the job** ([`After`]): one still ending would save its older copy of the course over them.
//! - What the app must give is [`ways`]; without it a study says that there is none here.

pub mod engine;
mod exams;
pub mod halt;
pub mod monitor;
pub mod pictures;
mod run;
pub mod shelf;
pub mod step;
mod tools;
mod watch;
pub mod ways;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use neue_core::ai::blind_work;
use neue_core::ai::course::browse_guard;
use neue_core::ai::course::course::{self, Chapter, ChapterState, Course, CourseState, DEPTH, ReplayRef};
use neue_core::ai::course::course_export::{self, ChapterDoc, ReplayDoc};
use neue_core::ai::course::course_orphans;
use neue_core::ai::course::db_replay;
use neue_core::ai::course::page_snapshot;
use neue_core::ai::course::study_chunks;
use neue_core::ai::course::study_queue;
use neue_core::ai::course::web_surface::WebSurface;
use neue_core::ai::deck_learning;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::kotlin;
use neue_store::decks;

use engine::{BLANK, Engine, asks_elsewhere};
pub use engine::{Given, Review, Reviews, Shown, Trouble};
pub use exams::{Sat, waits};
use halt::{Halt, held};
use monitor::Monitor;
use ways::Ways;

use crate::ai::crews;
use crate::ai::crews::learns::{Body, Learns, Studied, Works};
use crate::ai::recheck;
use crate::menus::Ask;
use crate::shell::{App, Held};
use crate::tools::{Host, Until, wrote};
use crate::work::{Came, Work};
use run::{NOT_SENT, REPLAY_WAIT, STOPPED};

/// `AWAITING_LOGIN`: a course saved before the person pressed Begin, never begun by itself.
const AWAITING_LOGIN: &str = "Waiting for you to log in to the course, then Begin.";
/// `CourseStudies.refusal`'s word to Codex, whose sandbox reads any file on this computer.
const CODEX: &str = "A course is not studied over Codex: its sandbox can read files on this computer beyond the study's tools (the exam's held-out replays among them). Use another connection.";
/// What a course waits with whose deck was deleted.
const DECK_GONE: &str = "Its deck was deleted.";
const NO_WAY: &str = "A course cannot be studied here yet.";

/// What waits for the study's job to end (`afterJob`).
enum After {
    Pause(String),
    Stop(String),
    /// A deck, by its id, is out of the library: the course that was studied for it, if one was, and what is written of it.
    Lost {
        course: Option<String>,
        deck: String,
    },
    /// Go on, from where it stopped; only a study still waiting out a limit, when that is what it was for.
    Go {
        course: String,
        waiting: bool,
    },
}

/// A study's thread.
struct Job {
    halt: Halt,
    over: Arc<AtomicBool>,
}

/// A copy of a course, made to be saved where the person chooses: its name and its page.
type Copied = (String, String);

/// `CourseStudies`, held by the app.
#[derive(Default)]
pub struct Studies {
    engine: Option<Arc<Engine>>,
    job: Option<Job>,
    after: Vec<After>,
    copying: Option<Work<Copied>>,
    /// The name of the copy the person is asked where to keep.
    saving: Option<String>,
    /// Whether Ai was on when it was last looked at, once a study goes on and off with it ([`goes_with_ai`]).
    with_ai: Option<bool>,
    exams: exams::Exams,
}

impl std::fmt::Debug for Studies {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Studies").field("runs", &self.runs()).finish_non_exhaustive()
    }
}

impl Held for Studies {
    fn make(_: &App) -> Self {
        Studies::default()
    }
}

/// The app's ways handed over, once, as it opens. Nothing is studied before.
pub fn opened_by(app: &mut App, ways: Arc<dyn Ways>) {
    let Some(root) = app.folder.clone() else { return };
    let engine = app.with(|host: &mut Host, app| {
        let engine = Arc::new(Engine::new(ways, root, app.waker.clone(), Arc::clone(&host.talk.review)));
        host.join(Box::new(tools::StudyTools(Arc::clone(&engine))));
        engine
    });
    give(app, &engine);
    app.with(|studies: &mut Studies, _| studies.engine = Some(engine));
}

/// What the window draws of the studies.
#[derive(Debug, Clone)]
pub struct Stands {
    /// Whether a study's job runs.
    pub runs: bool,
    /// The course, and what is said of it.
    pub shown: Shown,
    /// Its exam.
    pub exam: Sat,
    /// What it reads beside what it writes.
    pub monitor: Monitor,
    /// Whether a video without captions can be heard here.
    pub can_watch: bool,
}

/// When [`Studies::stands`] was asked.
pub type Mark = (u64, bool, bool);

/// From here on a study left going when the app closed goes on, once Ai is on, and one finished meanwhile is put before the
/// person (`NeueEffects`); with Ai off what runs is stopped and its browser closed (`shutDown`).
pub fn goes_with_ai(app: &mut App) {
    app.with(|studies: &mut Studies, _| studies.with_ai = Some(false));
}

/// The copy the person was asked where to keep, called `name` as it was offered: whether it is this one.
pub fn copies(app: &App, name: &str) -> bool {
    app.held::<Studies>().is_some_and(|studies| studies.saving.as_deref() == Some(name))
}

/// What became of it, in the words the course's strip says it with (`copySaid`); none where nobody can tell.
pub fn copied(app: &mut App, said: Option<String>) {
    app.with(|studies: &mut Studies, _| {
        if studies.saving.take().is_some()
            && let Some(engine) = &studies.engine
        {
            engine.show(|s| s.copy_said = said);
        }
    });
}

/// What a study reads of the app, given anew.
fn give(app: &mut App, engine: &Engine) {
    let (calls, tools) =
        app.with(|host: &mut Host, app| (host.calls(), host.tools(app).into_iter().cloned().collect()));
    let (prefs, name) = (app.settings().ai.clone(), crate::tools::name(app));
    engine.give(Given { prefs, name, tools, calls, cards: Arc::clone(&app.builder.cards) });
}

/// The app is closing: a study stops where it is, to go on from there when it opens again.
pub fn shut(app: &mut App) {
    if app.held::<Studies>().is_some() {
        app.with(|studies: &mut Studies, _| {
            studies.after = Vec::new();
            studies.exams.stop();
            if let Some(engine) = &studies.engine {
                studies.halts();
                engine.halt().stop();
            }
        });
    }
}

/// The deck called `id` is out of the library, whoever deleted it, and what is kept for it goes next: the study of a course for
/// it stops, and so does its exam. The course is kept, to be pointed at another deck.
pub(crate) fn deck_gone(app: &mut App, id: &str) {
    if !crate::GUESTS_ALONE && app.held::<Studies>().is_some() {
        app.with(|studies: &mut Studies, app| studies.loses(app, id));
    }
}

/// Whether the library has the deck called `id`; one that cannot be read is not taken for gone.
fn has_deck(app: &App, id: &str) -> bool {
    app.library.as_ref().is_none_or(|library| !matches!(decks::by_id(library, id), Ok(None)))
}

/// The window's tick. Whether anything is another thing to look at.
pub(crate) fn hear(app: &mut App) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let any = app.held::<Studies>().is_some() && app.with(|studies: &mut Studies, app| studies.hear(app));
    if let Some(deck) = app.held::<Studies>().and_then(|studies| studies.exams.given()) {
        recheck::marked(app, &deck);
    }
    shelf::hear(app) | any
}

/// `goingOn(c)`: studying again; one already reviewed is reviewed afresh, against the guide as it is now.
fn going_on(engine: &Engine, c: Course) -> Course {
    let fresh = if c.reviewed {
        // Its own writes are the review; the guide as it was is only for a course begun before those were kept.
        let _ = engine.overwrite(&wrote::path(&c.id), "[]");
        let guide = engine.read(&ai_memory::path(MemoryKind::Guide, Some(&c.deck_id)));
        Course { reviewed: false, guide_before: Some(guide.unwrap_or_default()), ..c }
    } else {
        c
    };
    Course { state: CourseState::Studying, note: String::new(), retry_at: 0, tries: 0, ..fresh }
}

/// The study of `start`, to its end: what is learned of its deck held while it goes on, and as a crew's one task where the person
/// said so. `stops` is whoever began it, `its` the study's own.
fn walked(engine: &Arc<Engine>, start: &Course, learns: Option<&dyn Learns>, stops: &Halt, its: Halt) -> Studied {
    let (own, id) = (Arc::clone(engine), start.id.clone());
    let body: Body = Box::new(move |works: Works| {
        struct Task(Arc<Engine>);
        impl Drop for Task {
            fn drop(&mut self) {
                *held(&self.0.task) = None;
            }
        }
        *held(&own.task) = works.agent.map(|agent| (agent, works.spent));
        let task = Task(own);
        let _ends = (works.until)(Box::new(move || its.stop()));
        let walk = || task.0.walk(&id);
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(walk)) {
            Ok(ended) => ended.map_err(words),
            Err(_) => Err("The study stopped.".to_string()),
        }
    });
    let halt = stops.clone();
    let until: Until = Box::new(move |ends| Box::new(halt.also(ends)));
    if let Some(learns) = learns {
        return learns.studies(&start.id, &start.title, &start.deck_id, &until, body);
    }
    match body(Works { agent: None, until, spent: Arc::new(|_| true) }) {
        Ok(()) => Studied::Ran,
        Err(_) if stops.stopped() => Studied::Stopped,
        Err(why) => Studied::Failed(why),
    }
}

impl Studies {
    /// Whether a study's job runs, or is still ending after Pause or Stop (`running`).
    pub fn runs(&self) -> bool {
        self.job.as_ref().is_some_and(|job| !job.over.load(Ordering::SeqCst))
    }

    /// The job that runs asked to end: before anything it ends, so that a crew's own Stop is never read into it.
    fn halts(&self) {
        if let Some(job) = &self.job {
            job.halt.stop();
        }
    }

    /// Everything the window draws of it; none where nothing studies here.
    pub fn stands(&self) -> Option<Stands> {
        let engine = self.engine.as_ref()?;
        let exam = Sat { running: self.exams.runs(), ..self.exam() };
        let (shown, monitor) = (engine.shown(), engine.monitor());
        Some(Stands { runs: self.runs(), shown, exam, monitor, can_watch: engine.can_watch() })
    }

    /// Another number once [`Self::stands`] may say something else; none where nothing studies here.
    pub fn mark(&self) -> Option<Mark> {
        Some((self.engine.as_ref()?.told(), self.runs(), self.exams.runs()))
    }

    /// What the person sees of it.
    pub fn shown(&self) -> Shown {
        self.engine.as_ref().map(|e| e.shown()).unwrap_or_default()
    }

    /// The monitor as it stands.
    pub fn monitor(&self) -> Monitor {
        self.engine.as_ref().map(|e| e.monitor()).unwrap_or_default()
    }

    /// Its engine, for the other work that runs as a study's steps do.
    pub fn engine(&self) -> Option<Arc<Engine>> {
        self.engine.clone()
    }

    /// `courses()`.
    pub fn courses(&self) -> Vec<Course> {
        self.engine.as_ref().map(|e| e.courses()).unwrap_or_default()
    }

    fn says(&self, problem: impl Into<String>) {
        if let Some(engine) = &self.engine {
            let problem = problem.into();
            engine.show(|s| s.problem = Some(problem));
        }
    }

    /// `refusal()`: why a study cannot start or go on now.
    pub fn refusal(&self, app: &App) -> Option<String> {
        let Some(engine) = &self.engine else { return Some(NO_WAY.into()) };
        let provider = app.settings().ai.connection().map(|c| c.provider.as_str());
        if blind_work::refusal(provider, "").is_some() {
            Some(CODEX.into())
        } else if engine.receiving.load(Ordering::SeqCst) {
            Some("A replay is being added to the library in the study's browser: wait for it.".into())
        } else if self.exams.runs() {
            // Never beside an exam, which asks one state of knowledge.
            Some(
                "An exam is being sat: the study waits until it is done, so the exam asks one state of knowledge."
                    .into(),
            )
        } else {
            None
        }
    }

    // ---- the person's two steps ------------------------------------------------------------------------------------------

    /// `prepare(start)`: a course to study, from its contents page, for the deck open in the builder: saved, and the browser
    /// opened on it for the person to log in. None when it could not start, the problem saying why.
    pub fn prepare(&mut self, app: &mut App, start: &str) -> Option<Course> {
        let engine = self.engine.clone()?;
        engine.show(|s| s.problem = None);
        let url = kotlin::trim(start);
        let plain = url.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("http://"));
        let url = if plain { format!("https://{}", &url[7..]) } else { url.to_string() };
        let Some(deck) = app.builder.deck_id.clone() else {
            self.says("Save the deck first: the course is studied for its guide.");
            return None;
        };
        let secure = url.get(..8).is_some_and(|s| s.eq_ignore_ascii_case("https://"));
        if !secure || kotlin::is_blank(&browse_guard::host(&url)) {
            self.says("That is not a course's address.");
            return None;
        }
        let missing = engine.ways.missing(&app.settings().ai.course_browser);
        let running = || self.runs().then(|| "A course is being studied already: stop it first.".to_string());
        if let Some(why) = missing.or_else(running).or_else(|| self.refusal(app)) {
            self.says(why);
            return None;
        }
        give(app, &engine);
        // The same guide for the same deck again goes on from where it stopped.
        let again = engine.courses().into_iter().find(|c| c.start == url && c.deck_id == deck);
        if let Some(again) = again {
            engine.show(|s| {
                (s.current, s.awaiting_login) = (Some(again.clone()), true);
                s.line =
                    "Log in to the course in the browser window, then press Begin: it goes on from where it stopped."
                        .into();
            });
            self.opens(&engine, &again.start);
            return Some(again);
        }
        let now = engine.ways.now();
        // What the review compares against: a guide that cannot be read is not an empty one (B523).
        let guide = match engine.known(&ai_memory::path(MemoryKind::Guide, Some(&deck))) {
            Ok(guide) => guide,
            Err(why) => {
                self.says(words(why));
                return None;
            }
        };
        let made = Course {
            id: course::id_for(&url, now),
            start: url,
            deck_id: deck,
            deck_name: app.builder.name.clone(),
            created_at: now,
            updated_at: now,
            guide_before: Some(guide.unwrap_or_default()),
            state: CourseState::Paused,
            note: AWAITING_LOGIN.into(),
            ..blank()
        };
        let kept = engine.save(&made).and_then(|()| engine.overwrite(&wrote::path(&made.id), "[]"));
        if let Err(why) = kept {
            self.says(words(why));
            return None;
        }
        engine.monitored(|m| *m = Monitor::default());
        engine.show(|s| {
            (s.current, s.awaiting_login) = (Some(made.clone()), true);
            s.line = "Log in to the course in the browser window, then press Begin.".into();
        });
        self.opens(&engine, &made.start);
        Some(made)
    }

    /// The browser opened for the person, on a thread of its own.
    fn opens(&self, engine: &Arc<Engine>, start: &str) {
        engine.runs_under(Halt::default());
        let (its, start) = (Arc::clone(engine), start.to_string());
        // Counted here: a Stop pressed before the thread has begun closes it too.
        let asked = engine.closes();
        let opens = move || {
            if let Err(why) = its.open_asked(&start, asked) {
                let why = words(why);
                return its.show(|s| (s.problem, s.awaiting_login) = (Some(why), false));
            }
            // Asked before the person types anything: the course's address may lead to another site's own page.
            let Some(course) = its.shown().current else { return };
            let Some(Ok(here)) = its.with_open(WebSurface::here) else { return };
            if here.url != BLANK && browse_guard::landed_refusal(&here.url, &course, false).is_some() {
                let site = browse_guard::host(&here.url);
                let asks =
                    format!("The browser is{}.", asks_elsewhere(if site.is_empty() { &here.url } else { &site }));
                its.show(|s| s.problem = Some(asks));
            }
        };
        if let Err(why) = thread::Builder::new().name("the study's browser".into()).spawn(opens) {
            self.says(format!("The browser did not open: {why}"));
        }
    }

    /// `begin()`: the person is logged in; the study goes on alone from here.
    pub fn begin(&mut self, app: &mut App) {
        if let Some(why) = self.refusal(app) {
            return self.says(why);
        }
        if let Some(engine) = self.engine.clone()
            && let Some(course) = engine.shown().current
        {
            engine.show(|s| s.awaiting_login = false);
            self.once_over(app, false, After::Go { course: course.id, waiting: false });
        }
    }

    /// `resume()`: Go on.
    pub fn resume(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        let missing = || engine.ways.missing(&app.settings().ai.course_browser);
        if let Some(why) = self.refusal(app).or_else(missing) {
            return self.says(why);
        }
        if let Some(course) = engine.shown().current {
            self.once_over(app, false, After::Go { course: course.id, waiting: false });
        }
    }

    /// `tryNow()`: a study waiting out the model's limit or the network tries again now, from the same part.
    pub fn try_now(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        let Some(id) = engine.shown().current.map(|c| c.id) else { return };
        if engine.load(&id).is_some_and(|c| c.retry_at != 0) {
            self.once_over(app, true, After::Go { course: id, waiting: true });
        }
    }

    /// `pause()`.
    pub fn pause(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        let Some(id) = engine.shown().current.map(|c| c.id) else { return };
        engine.line("Pausing\u{2026}");
        self.once_over(app, true, After::Pause(id));
    }

    /// `stop()`: for good: the course stays as far as it got, and what it wrote is reviewed.
    pub fn stop(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        let Some(id) = engine.shown().current.map(|c| c.id) else { return };
        engine.show(|s| (s.awaiting_login, s.line) = (false, "Stopping\u{2026}".into()));
        self.once_over(app, true, After::Stop(id));
    }

    fn loses(&mut self, app: &mut App, deck: &str) {
        let Some(engine) = self.engine.clone() else { return };
        let sat = self.sits_on(deck);
        if sat {
            self.exams.stop();
        }
        // A review of what was learned of it alone: its Undo would write the deck's files again.
        let its = |path: &String| deck_learning::paths(deck, &[]).contains(path);
        let mut review = held(&engine.reviews);
        if review.as_ref().is_some_and(|r| r.changes.iter().all(|change| its(&change.path))) {
            *review = None;
        }
        drop(review);
        // A course studied to its end is done yet, on screen or not.
        let going = |c: &Course| c.deck_id == deck && (c.state != CourseState::Done || self.runs());
        let course = engine.shown().current.filter(going).map(|c| c.id);
        // What the others wrote went with the deck, and is no review either.
        let others = |c: &Course| c.deck_id == deck && !c.reviewed && Some(&c.id) != course.as_ref();
        for c in engine.courses().into_iter().filter(others) {
            let _ = engine.overwrite(&wrote::path(&c.id), "[]");
            let _ = engine.save(&Course { reviewed: true, guide_before: Some(String::new()), ..c });
        }
        if course.is_some() {
            engine.show(|s| (s.awaiting_login, s.line) = (false, "Stopping\u{2026}".into()));
            closes(&engine);
            // Nothing asked of it before is done any more.
            self.after = Vec::new();
        } else if !sat {
            return;
        }
        let studied = course.is_some();
        self.once_over(app, studied, After::Lost { course, deck: deck.to_string() });
    }

    /// `letGo(forget)`: Ai turned off, or told to forget: the browser closed, nothing waiting for a login, and with `forget`
    /// every course left stopped, its review dropped.
    pub fn let_go(&mut self, forget: bool) {
        let Some(engine) = self.engine.clone() else { return };
        self.halts();
        self.exams.stop();
        engine.halt().stop();
        self.after = Vec::new();
        engine.show(|s| s.awaiting_login = false);
        closes(&engine);
        if !forget {
            return;
        }
        for c in engine.courses() {
            let done = c.state == CourseState::Done;
            let _ = engine.save(&Course {
                state: if done { c.state } else { CourseState::Blocked },
                note: if done { c.note.clone() } else { STOPPED.into() },
                reviewed: true,
                guide_before: Some(String::new()),
                retry_at: 0,
                tries: 0,
                ..c
            });
        }
        engine.show(|s| (s.current, s.line) = (None, String::new()));
    }

    /// `dismiss()`: a finished course with more to study, put aside until the app opens again.
    pub fn dismiss(&mut self) {
        if let Some(engine) = self.engine.as_ref().filter(|_| !self.runs()) {
            engine.show(|s| (s.current, s.line) = (None, String::new()));
        }
    }

    /// `reopen()`: as the app opens: a study that was going goes on, and a finished one not yet reviewed is offered.
    pub fn reopen(&mut self, app: &mut App) {
        let Some(engine) = self.engine.clone() else { return };
        for c in engine.courses() {
            // Stopped by the spending cap there was before 1.1.46.
            if c.state == CourseState::Blocked && c.note == study_queue::CAP_REACHED {
                let _ = engine.save(&Course { state: CourseState::Studying, note: String::new(), ..c });
            }
        }
        let all = engine.courses();
        let ended = |c: &&Course| {
            let stopped = c.state == CourseState::Blocked && c.note == STOPPED;
            !c.reviewed && (c.state == CourseState::Done || stopped)
        };
        if let Some(c) = all.iter().find(ended) {
            let _ = engine.offer_review(c);
        }
        let of = |state: CourseState| all.iter().find(|c| c.state == state).cloned();
        if let Some(going) = of(CourseState::Studying).or_else(|| of(CourseState::Paused)) {
            let line = if going.note == AWAITING_LOGIN {
                "Log in to the course in the browser window \u{2014} Go on opens it \u{2014} then press Begin."
                    .to_string()
            } else {
                study_queue::line(&going, &study_queue::next(&going, false))
            };
            engine.show(|s| (s.current, s.line) = (Some(going.clone()), line));
            let prefs = &app.settings().ai;
            let set_up = prefs.enabled && prefs.connection().is_some();
            let missing = engine.ways.missing(&prefs.course_browser).is_some();
            if going.state == CourseState::Studying && set_up && !missing {
                self.run(app, going);
            }
            return;
        }
        // One finished before this version could study more of it, or stopped on what the person can mend: offered, and never
        // begun without them.
        let watches = engine.can_watch();
        let more = all.iter().find(|c| c.state == CourseState::Done && study_queue::more(c, watches));
        let offered = more.map(|c| (c, more_to_study(c)));
        let blocked = || all.iter().find(|c| c.state == CourseState::Blocked && c.note != STOPPED);
        if let Some((c, line)) = offered.or_else(|| blocked().map(|c| (c, c.note.clone()))) {
            engine.show(|s| (s.current, s.line) = (Some(c.clone()), line));
        }
    }

    // ---- its job ---------------------------------------------------------------------------------------------------------

    /// `afterJob(cancel, then)`: once the job is over, stopped first when it is to be.
    fn once_over(&mut self, app: &mut App, cancel: bool, then: After) {
        if let Some(job) = self.job.as_ref().filter(|_| cancel) {
            job.halt.stop();
        }
        // The person's last word stands: a Pause or a Stop lets go of a Go on that still waits, which would begin the study
        // again before it; and a Go on pressed twice is one, or the second would wait for the next end.
        let goes = |after: &After| matches!(after, After::Go { .. });
        if matches!(then, After::Go { waiting: true, .. }) && self.after.iter().any(goes) {
            return;
        }
        self.after.retain(|after| !goes(after));
        self.after.push(then);
        self.settle(app);
    }

    fn settle(&mut self, app: &mut App) -> bool {
        let mut any = false;
        while !self.runs() && !self.after.is_empty() {
            // A sitting of the deck's writes until it has ended too.
            if matches!(self.after.first(), Some(After::Lost { .. })) && self.exams.runs() {
                break;
            }
            any = true;
            let Some(engine) = self.engine.clone() else { break };
            match self.after.remove(0) {
                After::Pause(id) => {
                    if let Some(c) = engine.load(&id) {
                        let _ = engine.save(&Course { state: CourseState::Paused, ..c });
                    }
                    engine.line("Paused.");
                }
                After::Stop(id) => {
                    closes(&engine);
                    let Some(c) = engine.load(&id) else { continue };
                    let stopped =
                        Course { state: CourseState::Blocked, note: STOPPED.into(), retry_at: 0, tries: 0, ..c };
                    let _ = engine.save(&stopped).and_then(|()| engine.offer_review(&stopped));
                    engine.show(|s| {
                        if s.current.as_ref().is_some_and(|c| c.id == id) {
                            s.current = None;
                        }
                        s.line = String::new();
                    });
                }
                After::Lost { course, deck } => {
                    if let Some(c) = course.and_then(|course| engine.load(&course)) {
                        waits_for_a_deck(&engine, &c);
                    }
                    // Whatever its last step was still writing as the deck went.
                    if let Some(root) = app.folder.as_ref().filter(|_| !has_deck(app, &deck)) {
                        crate::tools::forget_deck(root, &deck);
                    }
                }
                After::Go { course, waiting } => {
                    let still = |c: &Course| !waiting || (c.state == CourseState::Studying && c.retry_at > 0);
                    if let Some(c) = engine.load(&course).filter(still) {
                        self.run(app, going_on(&engine, c));
                    }
                }
            }
        }
        any
    }

    /// `run(start)`: the study's thread begun.
    fn run(&mut self, app: &mut App, start: Course) {
        let Some(engine) = self.engine.clone().filter(|_| !self.runs()) else { return };
        // Deleted as the app closed, or by another device while it was: nothing is learned for a deck there is none of.
        if !has_deck(app, &start.deck_id) {
            engine.show(|s| s.current = Some(start.clone()));
            return waits_for_a_deck(&engine, &start);
        }
        give(app, &engine);
        engine.show(|s| (s.problem, s.current) = (None, Some(start.clone())));
        if let Err(why) = engine.save(&start) {
            return self.says(words(why));
        }
        let (halt, over) = (Halt::default(), Arc::new(AtomicBool::new(false)));
        // The study's own, which its crew may end too: the job that runs ends it, and not the other way round.
        let its = Halt::default();
        engine.runs_under(its.clone());
        let (ends, waker, id) = (Arc::clone(&over), app.waker.clone(), start.id.clone());
        let (learns, stops) = (crews::learns(app), halt.clone());
        let studies = move || {
            struct Over(Arc<AtomicBool>, crate::shell::Waker);
            impl Drop for Over {
                fn drop(&mut self) {
                    self.0.store(true, Ordering::SeqCst);
                    self.1.wake();
                }
            }
            let _over = Over(ends, waker);
            let ends = its.clone();
            let _with = stops.also(Box::new(move || ends.stop()));
            let wrong = match walked(&engine, &start, learns.as_deref(), &stops, its) {
                Studied::Ran | Studied::Stopped => None,
                Studied::Failed(why) => Some(why),
                Studied::Waits(why) => {
                    return engine.block(&start, &format!("The study waits: {why}."));
                }
            };
            if let Some(why) = wrong {
                engine.block(&engine.load(&id).unwrap_or(start), &why);
            }
            let ended = engine.load(&id);
            let how = ended.as_ref().map_or_else(
                || "gone".to_string(),
                |c| {
                    let note = if kotlin::is_blank(&c.note) { String::new() } else { format!(" \u{2014} {}", c.note) };
                    let state = match c.state {
                        CourseState::Studying => "studying",
                        CourseState::Paused => "paused",
                        CourseState::Blocked => "blocked",
                        CourseState::Done => "done",
                    };
                    format!("{state}{note}")
                },
            );
            engine.event(&format!("study ended: {how}"));
            // The browser goes with the study; the login stays in its profile.
            engine.close_browser();
            // Logged out on the way: the browser opens again on the course, and Begin goes on from where it stopped.
            let out = |c: &Course| c.state == CourseState::Blocked && c.note.starts_with(study_chunks::LOGGED_OUT);
            if let Some(c) = ended.filter(out) {
                engine.show(|s| {
                    s.awaiting_login = true;
                    s.line = "The course asked to log in again: log in in the browser window, then press Begin.".into();
                });
                let _ = engine.open_browser(&c.start);
            }
        };
        match thread::Builder::new().name("a course's study".into()).stack_size(16 << 20).spawn(studies) {
            Ok(_) => self.job = Some(Job { halt, over }),
            Err(why) => self.says(format!("No thread could be started: {why}")),
        }
    }

    fn hear(&mut self, app: &mut App) -> bool {
        let Some(engine) = self.engine.clone() else { return false };
        let on = app.settings().ai.enabled;
        if self.with_ai.is_some_and(|was| was != on) {
            self.with_ai = Some(on);
            if on { self.reopen(app) } else { self.let_go(false) }
        }
        if self.runs() || self.exams.runs() || engine.receiving.load(Ordering::SeqCst) {
            give(app, &engine);
        }
        let mut any = self.settle(app);
        if let Some(came) = self.copying.as_ref().and_then(Work::next) {
            any = true;
            match came {
                Came::Found((name, page)) => {
                    self.saving = Some(name.clone());
                    app.asked.push(Ask::KeepDocument { name, bytes: page.into_bytes(), missing: 0 });
                }
                Came::Died(why) => {
                    engine.show(|s| s.copy_said = Some(format!("The copy could not be written: {why}")));
                    self.copying = None;
                }
                Came::Over => self.copying = None,
            }
        }
        any
    }

    // ---- the rest --------------------------------------------------------------------------------------------------------

    /// `saveCopy(course)`: a course as it is kept here made one page to read anywhere, and the person asked where to keep it.
    pub fn save_copy(&mut self, app: &App, course: &Course) {
        let Some(engine) = self.engine.clone() else { return };
        engine.show(|s| s.copy_said = Some("Writing the copy\u{2026}".into()));
        let course = engine.load(&course.id).unwrap_or_else(|| course.clone());
        let its = Arc::clone(&engine);
        let copies = Work::begin("a course's copy", app.waker.clone(), move |_, tell| {
            tell.say((course_export::file_name(&course), its.copy_of(&course)));
        });
        match copies {
            Ok(work) => self.copying = Some(work),
            Err(why) => engine.show(|s| s.copy_said = Some(format!("The copy could not be written: {why}"))),
        }
    }

    /// `repoint(…)`: a course whose deck is gone pointed at one of the library's, by the person's click alone. Why not, else
    /// none.
    pub fn repoint(&self, course: &str, deck: (&str, &str), decks: &[String]) -> Option<String> {
        let Some(engine) = &self.engine else { return Some(NO_WAY.into()) };
        let Some(c) = engine.load(course) else { return Some("That course could not be read.".into()) };
        let busy = self.runs() || self.exams.runs();
        if let Some(why) = course_orphans::refusal(&c, deck.0, decks, &engine.courses(), busy) {
            return Some(why.to_string());
        }
        let mut moved = course_orphans::repoint(&c, deck.0, deck.1, engine.ways.now());
        // It has a deck again: that it had none is said no more.
        if moved.note == DECK_GONE {
            moved.note = String::new();
            engine.show(|s| {
                if s.current.as_ref().is_some_and(|c| c.id == moved.id) {
                    s.line = String::new();
                }
            });
        }
        engine.save(&moved).err().map(words)
    }

    /// `receiveReplay(url)`: a replay for the library: its page opened in the study's browser as the person would open it, and
    /// what the site sends the page kept. Work under way that says what came, or why nothing did.
    ///
    /// # Errors
    ///
    /// Why it cannot be received now.
    pub fn receive_replay(&self, app: &mut App, url: &str) -> Result<Receiving, String> {
        let engine = self.engine.clone().ok_or(NO_WAY)?;
        if self.runs() {
            return Err("A course is being studied in the browser: pause it, then add the replay.".into());
        }
        if engine.shown().awaiting_login {
            let why = "The study's browser is waiting for you to log in to a course: press Begin first, or Stop.";
            return Err(why.into());
        }
        if let Some(why) = engine.ways.missing(&app.settings().ai.course_browser) {
            return Err(why);
        }
        if !db_replay::is_replay(url) {
            return Err("That is not a DuelingBook replay's address.".into());
        }
        if engine.receiving.swap(true, Ordering::SeqCst) {
            return Err("A replay is being added already.".into());
        }
        give(app, &engine);
        let halt = Halt::default();
        engine.runs_under(halt.clone());
        let (its, url) = (Arc::clone(&engine), url.to_string());
        let begun = Work::begin("a replay for the library", app.waker.clone(), move |_, tell| {
            struct Done(Arc<Engine>);
            impl Drop for Done {
                fn drop(&mut self) {
                    self.0.close_browser();
                    self.0.receiving.store(false, Ordering::SeqCst);
                }
            }
            let done = Done(its);
            let got = done.0.received(&url).map_err(words);
            drop(done);
            tell.say(got);
        });
        match begun {
            Ok(work) => Ok(Receiving { work, halt }),
            Err(why) => {
                engine.receiving.store(false, Ordering::SeqCst);
                Err(why)
            }
        }
    }
}

/// A replay being received. Let go of, it is given up.
pub struct Receiving {
    work: Work<Result<String, String>>,
    halt: Halt,
}

impl std::fmt::Debug for Receiving {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Receiving").finish_non_exhaustive()
    }
}

impl Receiving {
    /// What came, or why nothing did; none while it is under way.
    pub fn next(&self) -> Option<Result<String, String>> {
        match self.work.next()? {
            Came::Found(got) => Some(got),
            Came::Died(why) => Some(Err(why)),
            Came::Over => None,
        }
    }
}

impl Drop for Receiving {
    fn drop(&mut self) {
        self.halt.stop();
    }
}

/// What the replay's own page asks its record from, on its own site and over https: nothing else the page receives is one.
fn replays_data(from: &str) -> bool {
    let host = browse_guard::host(from);
    let secure = from.get(..8).is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"));
    secure && host.strip_prefix("www.").unwrap_or(&host) == db_replay::HOST && from.contains(db_replay::DATA)
}

impl Engine {
    fn received(&self, url: &str) -> Result<String, Trouble> {
        self.open_browser(BLANK)?;
        let got = self.paced(|| self.on(|b| b.open_receiving(url, &replays_data, REPLAY_WAIT)))?;
        if db_replay::id(&got.loaded.url) != db_replay::id(url) {
            return Err("That address led to another page: nothing of it is kept.".into());
        }
        let body = got.body.ok_or(NOT_SENT)?;
        if let Some(why) = db_replay::error(&body) {
            return Err(format!("DuelingBook: {why}").into());
        }
        if db_replay::parse(&body).is_none() {
            return Err("DuelingBook sent something that is not a replay.".into());
        }
        Ok(body)
    }

    /// `copyOf(course)`: every chapter's words with its pictures in place, the replays in words, the exam's by name alone.
    fn copy_of(&self, course: &Course) -> String {
        let mut chapters: Vec<&Chapter> = course.chapters.iter().collect();
        chapters.sort_by_key(|c| c.n);
        let chapter = |ch: &Chapter| {
            let text = self.read(&course::page_path(&course.id, ch.n))?;
            let folder = course::pictures_path(&course.id, ch.n);
            let snap = page_snapshot::read(self.read(&course::snapshot_path(&course.id, ch.n)).as_deref());
            let inside = |p: &page_snapshot::SavedPicture| {
                let bytes = self.picture_of(&folder, &p.file)?;
                let kind = page_snapshot::media_type(&p.file);
                Some((p.n, format!("data:{kind};base64,{}", pictures::base64(&bytes))))
            };
            let pictures = snap.iter().flat_map(|s| &s.pictures).filter_map(inside).collect();
            Some(ChapterDoc {
                n: ch.n,
                title: ch.title.clone(),
                url: ch.url.clone(),
                text,
                pictures,
                notes: String::new(),
            })
        };
        let read = |r: &&ReplayRef| matches!(r.state, ChapterState::Read | ChapterState::Noted);
        let mut replays: Vec<&ReplayRef> = course.replays.iter().filter(read).collect();
        replays.sort_by_key(|r| r.n);
        let replay = |r: &&ReplayRef| {
            let text = if r.exam { None } else { self.read(&course::replay_text_path(&course.id, r.n)) };
            let (players, url, text) = (r.players.clone(), r.url.clone(), text.unwrap_or_default());
            ReplayDoc { n: r.n, players, url, text, held_out: r.exam }
        };
        let chapters: Vec<ChapterDoc> = chapters.into_iter().filter_map(chapter).collect();
        course_export::html(course, &chapters, &replays.iter().map(replay).collect::<Vec<_>>(), false)
    }
}

/// `course`'s deck was deleted: it waits for another to be pointed at. What it wrote went with the deck, and is no review.
fn waits_for_a_deck(engine: &Engine, course: &Course) {
    let waits = Course {
        state: CourseState::Blocked,
        note: DECK_GONE.into(),
        reviewed: true,
        guide_before: Some(String::new()),
        retry_at: 0,
        tries: 0,
        ..course.clone()
    };
    let _ = engine.save(&waits);
    let _ = engine.overwrite(&wrote::path(&course.id), "[]");
    engine.show(|s| (s.line, s.problem, s.awaiting_login) = (DECK_GONE.into(), None, false));
}

/// The browser closed on a thread of its own: it may be in the middle of something, and the window waits for nobody.
fn closes(engine: &Arc<Engine>) {
    // At once: one asked for just before may not have begun to open.
    engine.to_be_closed();
    let its = Arc::clone(engine);
    if thread::Builder::new().name("the study's browser".into()).spawn(move || its.shut_browser()).is_err() {
        engine.shut_browser();
    }
}

/// What went wrong, in words.
fn words(why: Trouble) -> String {
    match why {
        Trouble::Halted => "The study stopped.".into(),
        Trouble::Failed { message, .. } => message,
    }
}

/// `Course(id, start)`, its other properties at their defaults.
fn blank() -> Course {
    Course {
        id: String::new(),
        start: String::new(),
        title: String::new(),
        author: String::new(),
        hosts: Vec::new(),
        deck_id: String::new(),
        deck_name: String::new(),
        chapters: Vec::new(),
        listed: false,
        distilled: false,
        state: CourseState::Studying,
        note: String::new(),
        created_at: 0,
        updated_at: 0,
        spent: 0,
        cap: 0,
        loads_day: 0,
        loads: 0,
        guide_before: None,
        reviewed: false,
        replays: Vec::new(),
        replays_distilled: false,
        consolidated: false,
        distil_depth: 0,
        exam_drawn: false,
        consolidate_done: Vec::new(),
        distil_done: Vec::new(),
        part_begun: String::new(),
        retry_at: 0,
        tries: 0,
    }
}

/// `moreToStudy(course)`: what the panel says of a finished course this version can study further.
pub fn more_to_study(course: &Course) -> String {
    let count = |of: &dyn Fn(&Chapter) -> bool| course.chapters.iter().filter(|c| of(c)).count();
    let shallow = count(&|c| c.state == ChapterState::Noted && c.depth < DEPTH);
    let open = |c: &Chapter| matches!(c.state, ChapterState::Read | ChapterState::Noted | ChapterState::Waiting);
    let unsaved = count(&|c| !c.saved && open(c));
    let to_note = |r: &&ReplayRef| r.state != ChapterState::Noted && !r.gave_up() && !r.exam;
    let left = course.replays.iter().filter(to_note).count();
    let s = |n: usize| if n == 1 { "" } else { "s" };
    let replays =
        |before: &str| if left > 0 { format!(", {before}{left} replay{}.", s(left)) } else { ".".to_string() };
    if unsaved > 0 && shallow == 0 {
        format!(
            "This version keeps every page of a course on this computer \u{2014} its pictures and links too \u{2014} so it is never opened again. It can keep the {unsaved} page{} it read before{}",
            s(unsaved),
            replays("and study ")
        )
    } else if shallow > 0 {
        format!(
            "This version studies a course to mastery: section by section, every card checked, a playbook written as it goes. It can take {shallow} chapter{} again from what it kept, without loading a page{}",
            s(shallow),
            replays("and ")
        )
    } else if left > 0 {
        format!("It links to {left} DuelingBook replay{} not studied yet.", s(left))
    } else {
        "This version can study the DuelingBook replays a course links to: it looks for them in each chapter first."
            .to_string()
    }
}
