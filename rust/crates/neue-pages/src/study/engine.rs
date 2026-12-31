//! What a study is done with, shared by its thread, its tools and the window (`CourseStudies`' own state): the course as it is
//! saved, the browser at a person's pace, and what the person sees of it.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use neue_core::ai::blind_work;
use neue_core::ai::chat::ToolUse;
use neue_core::ai::course::browse_guard::{self, PageElement};
use neue_core::ai::course::course::{self, Course, CourseState};
use neue_core::ai::course::db_replay::DbReplay;
use neue_core::ai::course::human_pace;
use neue_core::ai::course::study_chunks;
use neue_core::ai::course::web_surface::{Fault, Loaded, WebSurface};
use neue_core::ai::memory::memory_review::MemoryChange;
use neue_core::ai::memory::persona;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::kotlin;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiPrefs;
use neue_profile::DataRoot;

use super::halt::{Also, Halt, held};
use super::monitor::Monitor;
use super::tools::page_at;
use super::ways::Ways;
use crate::ai::crews::learns::Spends;
use crate::shell::Waker;
use crate::tools::crews::Agent;
use crate::tools::{Calls, soul_of, unread};

/// `CourseStudies.PACE`: the day's pages of the study's browser, whichever course loaded them: "day count".
const PACE: &str = "courses/pace.txt";
const DAY_MS: i64 = 86_400_000;
/// `BLANK`: what the study's browser opens on when it is not for the person to log in.
pub const BLANK: &str = "about:blank";

/// Why something did not go through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trouble {
    /// The study was asked to stop.
    Halted,
    /// It failed (`StepFailed`, and whatever else is thrown).
    Failed {
        /// In words.
        message: String,
        /// The connection's key or account was refused, or the course's own login ended.
        auth: bool,
        /// Whether it is worth trying again.
        retryable: bool,
    },
}

impl From<String> for Trouble {
    fn from(message: String) -> Self {
        Trouble::Failed { message, auth: false, retryable: false }
    }
}

impl From<&str> for Trouble {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

impl From<Fault> for Trouble {
    fn from(fault: Fault) -> Self {
        match fault {
            Fault::Said(why) => why.into(),
            Fault::Stopped => Trouble::Halted,
        }
    }
}

/// `StepFailed(StudyRetry.LOGGED_OUT, auth = true)`. A page that asks so on a site none of the course's is named: whoever logs in
/// there gives that site what they type.
pub fn logged_out(elsewhere: Option<&str>) -> Trouble {
    let on = elsewhere.map(asks_elsewhere).unwrap_or_default();
    Trouble::Failed { message: format!("{}{on}", study_chunks::LOGGED_OUT), auth: true, retryable: false }
}

/// What the person is told of a page that asks to log in on another site than the course's.
pub(super) fn asks_elsewhere(site: &str) -> String {
    format!(" on {site}, which is not the course's own site: log in there only if you know it")
}

/// What the app is as a study works: put anew by the window, which alone reads it.
#[derive(Clone)]
pub struct Given {
    /// Ai's settings.
    pub prefs: AiPrefs,
    /// What Ai is called now.
    pub name: String,
    /// Every tool there is.
    pub tools: Vec<ToolSpec>,
    /// The way to the window's tools.
    pub calls: Calls,
    /// The cards.
    pub cards: Arc<CardIndex>,
}

impl Default for Given {
    fn default() -> Self {
        Given {
            prefs: neue_core::kotlinx::constant("{}"),
            name: String::new(),
            tools: Vec::new(),
            calls: Calls::default(),
            cards: Arc::default(),
        }
    }
}

/// What the person sees of the studies.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Shown {
    /// `current`: the course studied, waiting for the login, or last studied.
    pub current: Option<Course>,
    /// `line`: what it is doing.
    pub line: String,
    /// `awaitingLogin`: the browser is open on the course for the person to log in and press Begin.
    pub awaiting_login: bool,
    /// `problem`: what the person should see.
    pub problem: Option<String>,
    /// `copySaid`: what became of the last copy saved.
    pub copy_said: Option<String>,
}

/// What a run changed of what Ai knows, before the person: Keep, or Undo all (`ai.review`, `ai.reviewBefore`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Review {
    /// The files as they were.
    pub before: Vec<(String, Option<String>)>,
    /// What changed.
    pub changes: Vec<MemoryChange>,
}

/// The review waiting for the person, whoever left it. One at a time.
pub type Reviews = Arc<Mutex<Option<Review>>>;

/// The study's browser, and what it showed last.
#[derive(Default)]
pub struct Hand {
    /// It, while it is open.
    pub browser: Option<Box<dyn WebSurface>>,
    /// `shown`: the elements listed last, by their handles: what `browser_click` presses.
    pub listed: Vec<PageElement>,
    last_load: i64,
}

/// A study's parts.
pub struct Engine {
    /// What the app hands over.
    pub ways: Arc<dyn Ways>,
    pub(super) root: DataRoot,
    waker: Waker,
    shown: Mutex<Shown>,
    given: Mutex<Given>,
    pub(super) hand: Mutex<Hand>,
    /// The job that runs, for the browser to stop with: it may outlive one, as from the login to the study.
    halt: Mutex<Halt>,
    /// The open browser's own, stopped with the job that runs: once it is, that browser answers nothing more.
    its: Arc<Mutex<Halt>>,
    follows: Mutex<Option<Also>>,
    closes: AtomicU64,
    /// Replays in a row nothing was sent for.
    pub(super) unsent: AtomicI32,
    /// A tool found the course logged out during the step going.
    pub(super) logged_out: AtomicBool,
    /// A replay is being added to the library in the study's browser.
    pub(super) receiving: AtomicBool,
    pub(super) parsed: Mutex<HashMap<String, Arc<DbReplay>>>,
    monitor: Mutex<Monitor>,
    pub(super) reviews: Reviews,
    /// How often what the person sees of it changed.
    told: AtomicU64,
    /// Whose task of a crew the study is that runs now, and where its rounds' use is told; none for one that is no crew's.
    pub(super) task: Mutex<Option<(Agent, Spends)>>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine").finish_non_exhaustive()
    }
}

impl Engine {
    pub(super) fn new(ways: Arc<dyn Ways>, root: DataRoot, waker: Waker, reviews: Reviews) -> Self {
        Engine {
            ways,
            root,
            waker,
            shown: Mutex::default(),
            given: Mutex::default(),
            hand: Mutex::default(),
            halt: Mutex::default(),
            its: Arc::default(),
            follows: Mutex::default(),
            closes: AtomicU64::new(0),
            unsent: AtomicI32::new(0),
            logged_out: AtomicBool::new(false),
            receiving: AtomicBool::new(false),
            parsed: Mutex::default(),
            monitor: Mutex::default(),
            reviews,
            told: AtomicU64::new(0),
            task: Mutex::default(),
        }
    }

    // ---- what is shown and given ---------------------------------------------------------------------------------------

    /// What the person sees, as it stands.
    pub fn shown(&self) -> Shown {
        held(&self.shown).clone()
    }

    pub(super) fn show<T>(&self, does: impl FnOnce(&mut Shown) -> T) -> T {
        let out = does(&mut held(&self.shown));
        self.wake();
        out
    }

    /// The window looks again.
    pub(super) fn wake(&self) {
        self.told.fetch_add(1, Ordering::SeqCst);
        self.waker.wake();
    }

    /// How often what the person sees of it changed.
    pub(super) fn told(&self) -> u64 {
        self.told.load(Ordering::SeqCst)
    }

    /// `line = …`
    pub(super) fn line(&self, line: impl Into<String>) {
        let line = line.into();
        self.show(|s| s.line = line);
    }

    /// The monitor as it stands.
    pub(super) fn monitor(&self) -> Monitor {
        held(&self.monitor).clone()
    }

    /// The monitor told something.
    pub(super) fn monitored<T>(&self, does: impl FnOnce(&mut Monitor) -> T) -> T {
        let out = does(&mut held(&self.monitor));
        self.wake();
        out
    }

    /// `monitor.reading(…)`.
    pub(super) fn reads(&self, title: &str, text: &str, place: &str) {
        let now = self.ways.now();
        self.monitored(|m| m.reads(title, text, place, now));
    }

    pub(super) fn given(&self) -> Given {
        held(&self.given).clone()
    }

    /// The voice model the person has set.
    pub(super) fn voice(&self) -> String {
        held(&self.given).prefs.voice_model.clone()
    }

    pub(super) fn give(&self, given: Given) {
        *held(&self.given) = given;
    }

    /// The deck's skills, the soul: `files.soul(name)`.
    pub(super) fn soul(&self, name: &str) -> String {
        // One that is there and does not read now is its person's own, and is left as it is (B1418).
        let Ok(kept) = self.known(persona::FILE) else { return persona::default(name) };
        let (soul, writes) = soul_of(kept, name);
        if writes {
            let _ = self.write(persona::FILE, &soul);
        }
        soul
    }

    // ---- files ---------------------------------------------------------------------------------------------------------

    /// `files.read(path)`.
    pub(super) fn read(&self, path: &str) -> Option<String> {
        self.root.read(&at(path)).ok().map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    /// `files.known(path)`: none only when it is not there.
    pub(super) fn known(&self, path: &str) -> Result<Option<String>, Trouble> {
        match self.read(path) {
            None if !self.root.is_none(&at(path)) => Err(unread(path).into()),
            text => Ok(text),
        }
    }

    /// `files.write(path, text)`, of what was made from what is there: never over a file that cannot be read.
    pub(super) fn write(&self, path: &str, text: &str) -> Result<(), Trouble> {
        self.known(path)?;
        self.overwrite(path, text)
    }

    /// `files.overwrite(path, text)`: whatever is there, for what is new and whole.
    pub(super) fn overwrite(&self, path: &str, text: &str) -> Result<(), Trouble> {
        self.write_bytes(path, text.as_bytes())
    }

    pub(super) fn write_bytes(&self, path: &str, bytes: &[u8]) -> Result<(), Trouble> {
        let path = at(path);
        let folder = path.rsplit_once('/').map_or("ai", |(folder, _)| folder);
        let kept = self.root.create_dir(folder).and_then(|()| self.root.write(&path, bytes));
        kept.map_err(|why| why.to_string().into())
    }

    /// A file put in another's place.
    pub(super) fn put_in_place(&self, from: &str, to: &str) -> Result<(), Trouble> {
        let (from, to) = (at(from), at(to));
        let folder = to.rsplit_once('/').map_or("ai", |(folder, _)| folder);
        let put = self.root.create_dir(folder).and_then(|()| self.root.put_in_place(&from, &to));
        put.map_err(|why| why.to_string().into())
    }

    pub(super) fn bytes(&self, path: &str) -> Option<Vec<u8>> {
        self.root.read(&at(path)).ok()
    }

    /// `PictureFiles.inside(folder, name)`: a picture a page's record names, only when it is a file of that page's own.
    pub(super) fn picture_of(&self, folder: &str, name: &str) -> Option<Vec<u8>> {
        let odd = |c: char| c == '\\' || c == ':' || c.is_control();
        let plain = |part: &str| !kotlin::is_blank(part) && part != "." && part != ".." && !part.contains(odd);
        if !name.split('/').all(plain) {
            return None;
        }
        self.bytes(&format!("{folder}/{name}"))
    }

    pub(super) fn remove(&self, path: &str) {
        let _ = self.root.remove_file(&at(path));
    }

    /// The files of a folder of Ai's and below it, by their paths from it.
    pub(super) fn listed(&self, folder: &str) -> Vec<String> {
        let folder = format!("{}/", at(folder));
        let all = self.root.files(folder.trim_end_matches('/')).unwrap_or_default();
        all.iter().filter_map(|path| path.strip_prefix(&folder).map(str::to_string)).collect()
    }

    /// `deleteRecursively()`, as far as its files go.
    pub(super) fn emptied(&self, folder: &str) {
        for file in self.listed(folder) {
            self.remove(&format!("{folder}/{file}"));
        }
    }

    // ---- the course as it is saved ---------------------------------------------------------------------------------------

    /// `load(id)`.
    pub(super) fn load(&self, id: &str) -> Option<Course> {
        course::read(self.read(&course::course_path(id)).as_deref())
    }

    /// `save(course)`.
    pub(super) fn save(&self, course: &Course) -> Result<(), Trouble> {
        let stamped = Course { updated_at: self.ways.now(), ..course.clone() };
        let text = course::write(&stamped).map_err(|why| why.what)?;
        self.write(&course::course_path(&course.id), &text)?;
        self.show(|s| {
            if s.current.as_ref().is_some_and(|c| c.id == stamped.id) {
                s.current = Some(stamped);
            }
        });
        Ok(())
    }

    /// `courses()`: every course studied or begun, the newest first.
    pub fn courses(&self) -> Vec<Course> {
        let folders = self.root.list(&at(course::ROOT)).unwrap_or_default();
        let one = |id: &String| course::read(self.read(&format!("{}/{id}/course.json", course::ROOT)).as_deref());
        let mut all: Vec<Course> = folders.iter().filter_map(one).collect();
        all.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        all
    }

    /// How many courses there are whose file cannot be read now.
    pub(super) fn unread(&self) -> usize {
        let folders = self.root.list(&at(course::ROOT)).unwrap_or_default();
        let one = |id: &&String| {
            let file = at(&format!("{}/{id}/course.json", course::ROOT));
            // The wall lets no file of two names through, and one that is not there is no course.
            self.root.read(&file).is_err() && !self.root.is_none(&file)
        };
        folders.iter().filter(one).count()
    }

    /// Whether the connection the person has set is one no course is studied over.
    pub(super) fn over_codex(&self) -> bool {
        blind_work::refusal(self.given().prefs.connection().map(|c| c.provider.as_str()), "").is_some()
    }

    /// `block(course, why)`: it waits for the person.
    pub(super) fn block(&self, course: &Course, why: &str) {
        self.event(&format!("study waits for the person: {why}"));
        self.close_browser();
        let note = crate::tools::units(why, 300);
        // One that cannot be written is said all the same.
        let _ = self.save(&Course { state: CourseState::Blocked, note, ..course.clone() });
        self.show(|s| (s.line, s.problem) = (why.to_string(), Some(why.to_string())));
    }

    /// `DiagnosticLog.event`, with no address and no name of the course's: the log is written to be sent.
    pub(super) fn event(&self, words: &str) {
        self.ways.event(&sites(words));
    }

    // ---- the browser ---------------------------------------------------------------------------------------------------

    /// The job that runs now, for the browser to stop with.
    pub(super) fn runs_under(&self, halt: Halt) {
        let its = Arc::clone(&self.its);
        // Told on whichever thread stops it: the lock is let go of before the browser's own waits are ended.
        let also = halt.also(Box::new(move || {
            let its = held(&its).clone();
            its.stop();
        }));
        *held(&self.follows) = Some(also);
        *held(&self.halt) = halt;
    }

    /// The job that runs, or ran last.
    pub(super) fn halt(&self) -> Halt {
        held(&self.halt).clone()
    }

    /// `openBrowser(course, start)`: opened on `start` when it is not open. A close while it was opening wins.
    pub(super) fn open_browser(&self, start: &str) -> Result<(), Trouble> {
        self.open_asked(start, self.closes())
    }

    /// How often it was closed: asked by whoever opens it before they hand that to a thread of its own.
    pub(super) fn closes(&self) -> u64 {
        self.closes.load(Ordering::SeqCst)
    }

    /// The same, asked for when it had been closed `asked` times: a close since then wins, though nothing had begun to open.
    pub(super) fn open_asked(&self, start: &str, asked: u64) -> Result<(), Trouble> {
        let mut hand = held(&self.hand);
        self.opened(&mut hand, start, asked)
    }

    fn opened(&self, hand: &mut Hand, start: &str, asked: u64) -> Result<(), Trouble> {
        const CLOSED: &str = "The browser was closed as it opened.";
        if asked != self.closes() {
            return Err(CLOSED.into());
        }
        // One stopped with the job before answers nothing more: it is closed, and another opened on the same profile.
        let over = held(&self.its).stopped();
        if hand.browser.as_mut().is_some_and(|b| b.alive()) && !over {
            return Ok(());
        }
        if let Some(mut gone) = hand.browser.take() {
            gone.close();
        }
        // The browser may outlive the job it was opened for, as from the login to the study: it stops with the one that runs.
        let its = Halt::default();
        *held(&self.its) = its.clone();
        if self.halt().stopped() {
            its.stop();
        }
        let custom = held(&self.given).prefs.course_browser.clone();
        let mut browser = self.ways.launch(&self.root, start, &custom, &its)?;
        if asked != self.closes() {
            browser.close();
            return Err(CLOSED.into());
        }
        hand.browser = Some(browser);
        Ok(())
    }

    /// `surface(course)`: something done with the browser, opened when it is not.
    pub(super) fn on<T>(
        &self,
        does: impl FnOnce(&mut (dyn WebSurface + 'static)) -> Result<T, Fault>,
    ) -> Result<T, Trouble> {
        let mut hand = held(&self.hand);
        self.opened(&mut hand, BLANK, self.closes())?;
        let Some(browser) = hand.browser.as_mut() else { return Err("The browser is closed.".into()) };
        Ok(does(browser.as_mut())?)
    }

    /// The same with the browser that is open, and nothing when there is none.
    pub(super) fn with_open<T>(&self, does: impl FnOnce(&mut (dyn WebSurface + 'static)) -> T) -> Option<T> {
        let mut hand = held(&self.hand);
        let browser = hand.browser.as_mut()?;
        browser.alive().then(|| does(browser.as_mut()))
    }

    /// `closeBrowser()`.
    pub(super) fn close_browser(&self) {
        self.to_be_closed();
        self.shut_browser();
    }

    /// Whatever was asked to open before now does not.
    pub(super) fn to_be_closed(&self) {
        self.closes.fetch_add(1, Ordering::SeqCst);
    }

    /// The browser that is open closed, which may wait for what it is in the middle of.
    pub(super) fn shut_browser(&self) {
        let browser = held(&self.hand).browser.take();
        if let Some(mut browser) = browser {
            browser.close();
        }
    }

    /// `delay(ms)`, for the study that runs now.
    pub(super) fn rest(&self, ms: i64) -> Result<(), Trouble> {
        let halt = self.halt();
        if ms <= 0 {
            return if halt.stopped() { Err(Trouble::Halted) } else { Ok(()) };
        }
        if self.ways.rest(ms, &halt) { Ok(()) } else { Err(Trouble::Halted) }
    }

    /// `paced(action)`: a load at a person's pace: never sooner than one would, and no more today once the day's are spent.
    pub(super) fn paced<T>(&self, action: impl FnOnce() -> Result<T, Trouble>) -> Result<T, Trouble> {
        let id = self.shown().current.map(|c| c.id);
        let now = self.ways.now();
        // The day's pages are the account's, whichever course reads them.
        let (day, count) = self.loads();
        let spent = id.as_deref().and_then(|id| self.load(id)).is_some_and(|c| human_pace::spent(&c, now));
        if spent || human_pace::spent_on(day, count, now) {
            self.line("Resting: it has read as many pages today as a person would. It goes on tomorrow.");
            self.rest(human_pace::until_tomorrow(now))?;
        }
        let last = held(&self.hand).last_load;
        self.rest(human_pace::wait(last, self.ways.now(), self.ways.chance()))?;
        let result = action()?;
        let now = self.ways.now();
        held(&self.hand).last_load = now;
        if let Some(course) = id.as_deref().and_then(|id| self.load(id)) {
            self.save(&human_pace::loaded(&course, now))?;
        }
        let (today, (day, count)) = (now / DAY_MS, self.loads());
        let (day, count) = if human_pace::counts(day, today) { (day, count.saturating_add(1)) } else { (today, 1) };
        self.overwrite(PACE, &format!("{day} {count}"))?;
        Ok(result)
    }

    /// `profileLoads()`: the day, since the epoch, and how many pages were loaded on it.
    fn loads(&self) -> (i64, i32) {
        let Some(text) = self.read(PACE) else { return (0, 0) };
        let mut parts = kotlin::split(kotlin::trim(&text), ' ');
        let day = parts.next().and_then(kotlin::to_long_or_null).unwrap_or(0);
        (day, parts.next().and_then(kotlin::to_int_or_null).unwrap_or(0))
    }

    /// `arrived(course, landed, replay)`: where a load ended, looked at before anything of it is kept. A page that asks to log in
    /// on another site is said with that site's name.
    pub(super) fn arrived(&self, course: &Course, landed: Loaded, replay: bool) -> Result<Loaded, Trouble> {
        // DuelingBook's own "Log in" is not the course's.
        let off = browse_guard::landed_refusal(&landed.url, course, replay);
        if !replay {
            let asks = self.on(WebSurface::asks_login)?;
            if browse_guard::login_page(&landed.url, asks) {
                let elsewhere = off.map(|_| browse_guard::host(&landed.url));
                return Err(logged_out(elsewhere.as_deref()));
            }
        }
        match off {
            Some(why) => Err(why.into()),
            None => Ok(landed),
        }
    }

    /// A page of the course's opened at a person's pace, and looked at.
    pub(super) fn visit(&self, course: &Course, url: &str) -> Result<Loaded, Trouble> {
        let landed = self.paced(|| self.on(|b| b.open(url, None)))?;
        self.arrived(course, landed, false)
    }

    /// `read` of the page open now: one of the course's before and after it, and the same one. A page may leave by itself, and
    /// the person may in its window; what was read meanwhile is let go of.
    pub(super) fn reading<T>(
        &self,
        course: &Course,
        read: impl FnOnce(&mut (dyn WebSurface + 'static), &Loaded) -> Result<T, Fault>,
    ) -> Result<(Loaded, T), Trouble> {
        let here = self.on(WebSurface::here)?;
        let here = self.arrived(course, here, false)?;
        let was = self.on(|b| Ok(read(b, &here)))?;
        let after = self.on(WebSurface::here)?;
        let after = self.arrived(course, after, false)?;
        if page_at(&after.url) != page_at(&here.url) {
            return Err(MOVED.into());
        }
        Ok((here, was?))
    }
}

/// What was read of a page that was another by the time it was read.
pub(super) const MOVED: &str = "The page changed while it was read: read it again.";

/// A path of Ai's, in the app's folder.
fn at(path: &str) -> String {
    format!("ai/{path}")
}

/// Nothing is a step's own: the app is asked for every call.
pub fn asks_the_app(_: &ToolUse) -> Option<neue_core::ai::chat::ToolResult> {
    None
}

/// `PathScrub.addresses(text)`: each web address cut to its site: a course's path says what the person studies.
fn sites(text: &str) -> String {
    let ends = |c: char| kotlin::is_whitespace_char(c) || matches!(c, '"' | '\'' | '<' | '>');
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("http") {
        let (before, from) = rest.split_at(at);
        out += before;
        let said = ["https://", "http://"].iter().find(|scheme| from.starts_with(**scheme)).map(|scheme| {
            let site = &from[scheme.len()..];
            let long = site.find(|c| ends(c) || c == '/').unwrap_or(site.len());
            let after = site[long..].strip_prefix('/').unwrap_or_default();
            let path = after.find(|c| ends(c) || matches!(c, ')' | ']')).unwrap_or(after.len());
            (scheme.len() + long, path)
        });
        match said {
            Some((site, path)) if site > "https://".len() && path > 0 => {
                out += &from[..site];
                out += "/\u{2026}";
                rest = &from[site + 1 + path..];
            }
            _ => {
                out += "http";
                rest = &from["http".len()..];
            }
        }
    }
    out + rest
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use neue_profile::DataRoot;

    use super::{Engine, sites};
    use crate::study::ways::Phone;

    /// Asked to open, then closed before it began: nothing is launched. Asked after, it is tried.
    #[test]
    fn a_close_before_it_began_to_open_wins() {
        let folder = DataRoot::scratch().expect("a folder");
        let ways = Arc::new(Phone { says: |_| {}, models: Box::new(|_| Err("no model here".into())) });
        let engine = Engine::new(ways, folder.root().clone(), crate::shell::Waker::default(), Arc::default());
        let asked = engine.closes();
        engine.close_browser();
        let said = |tried| format!("{:?}", engine.open_asked("https://guides.example/a", tried));
        assert!(said(asked).contains("closed as it opened"), "{}", said(asked));
        assert!(said(engine.closes()).contains("needs the desktop app"), "it came as far as its launch");
    }

    #[test]
    fn an_address_is_said_by_its_site_alone() {
        for (text, says) in [
            ("https://course.example/@ash/pond did not open", "https://course.example/\u{2026} did not open"),
            ("(http://a.example/b) https://c.example/", "(http://a.example/\u{2026}) https://c.example/"),
            ("https://a.example is the site alone", "https://a.example is the site alone"),
            ("no http here, https:// nor http:///x", "no http here, https:// nor http:///x"),
        ] {
            assert_eq!(sites(text), says);
        }
    }
}
