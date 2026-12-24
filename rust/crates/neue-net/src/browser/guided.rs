//! The study's browser as the study may use it (`CourseStudies.surface`, `paced`, `arrived`, `keepPage`, `pageText` and the
//! `browser_*` tools): each address and each press is judged before it is made and again where it ended, at a person's pace.
//!
//! - **Whether a page asks to log in is part of what opening it answers** ([`Came`]), so nobody can forget to ask.
//! - **A page or a press that leaves the course is come back from**, and so is a replay held out for an exam.
//! - **A page kept is kept from the browser's own copy**: nothing is fetched again.

use std::collections::HashMap;
use std::fs;
use std::hash::{BuildHasher, RandomState};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use neue_core::ai::course::browse_guard::{self, PageElement};
use neue_core::ai::course::course::Course;
use neue_core::ai::course::page_snapshot::{self, PageSnapshot, SavedLink, SavedPicture};
use neue_core::ai::course::{db_replay, human_pace};
use neue_core::ai::web::html_text;
use neue_core::kotlin;

use super::{Asked, Browser, Loaded, STOPPED, held};
use crate::live::Stop;

/// `HELD_OUT`.
pub const HELD_OUT: &str = "That replay is held out for the exam: it is never opened in the study.";
/// What the study says while it waits for tomorrow.
pub const RESTING: &str = "Resting: it has read as many pages today as a person would. It goes on tomorrow.";

/// The most of a page's words kept (`PAGE_CAP`).
const PAGE_CAP: usize = 400_000;
const DAY: i64 = 86_400_000;

/// Where a load or a press came to. The browser's own failures are an `Err` beside it.
#[must_use = "a page that asks to log in stops the study"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Came {
    /// On a page of the course, or a replay it links to.
    At(Loaded),
    /// On a page that asks to log in: the study waits for the person (`StudyRetry.LOGGED_OUT`).
    LoggedOut {
        /// The page.
        page: Loaded,
        /// Its host when that is none of the course's: the person is told it before they log in there.
        elsewhere: Option<String>,
    },
    /// Not made, or come back from, and why.
    Refused(String),
}

/// What was read, or where the browser was instead of on a page the study may read.
pub type Held<T> = Result<T, Came>;

/// Something that can be pressed, and why it never will be when it may not.
pub type Judged = (PageElement, Option<String>);

/// What the study's browser is held to.
#[derive(Clone, Copy)]
pub struct Rules<'a> {
    /// The course being read, as it is now.
    pub course: &'a Course,
    /// Whether an address is a replay held out for an exam, whichever course found it.
    pub held_out: &'a dyn Fn(&str) -> bool,
}

/// What is to be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Press {
    /// An element [`Guided::elements`] listed, by its number.
    Listed(i32),
    /// Whatever stands at a point of the last screenshot, in its pixels.
    Point(i32, i32),
}

fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).ok().and_then(|d| i64::try_from(d.as_millis()).ok()).unwrap_or(0)
}

/// From 0 up to 1, another each time.
fn roll() -> f64 {
    let bits = RandomState::new().hash_one(0_u8);
    f64::from(u32::try_from(bits >> 32).unwrap_or(0)) / 4_294_967_296.0
}

/// How fast pages are loaded (`paced`): one for as long as the app runs, whichever browser and course.
#[derive(Debug, Clone)]
pub struct Pace(Arc<Mutex<Paced>>);

#[derive(Debug)]
struct Paced {
    /// The day's pages of the study's browser, whichever course loaded them: "day count" (`courses/pace.txt`).
    file: PathBuf,
    last: i64,
    made: Vec<i64>,
    /// How long to wait before the next one (`human_pace::wait`).
    gap: fn(i64, i64, f64) -> i64,
}

impl Paced {
    /// `profileLoads()`: the day, and how many pages were loaded on it.
    fn today(&self) -> (i64, i32) {
        let said = fs::read_to_string(&self.file).unwrap_or_default();
        let mut parts = kotlin::trim(&said).split(' ');
        let day = parts.next().and_then(kotlin::to_long_or_null).unwrap_or(0);
        (day, parts.next().and_then(kotlin::to_int_or_null).unwrap_or(0))
    }

    fn rests(&self, course: &Course, now: i64) -> i64 {
        let (day, count) = self.today();
        let spent = human_pace::spent(course, now) || (day == now / DAY && count >= human_pace::DAILY);
        if spent { human_pace::until_tomorrow(now) } else { 0 }
    }

    fn loaded(&mut self, at: i64) -> io::Result<()> {
        self.last = at;
        self.made.push(at);
        let (day, count) = self.today();
        let count = if day == at / DAY { count.saturating_add(1) } else { 1 };
        if let Some(folder) = self.file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(&self.file, format!("{} {count}", at / DAY))
    }
}

impl Pace {
    /// The pace whose day's pages are counted in `file`.
    #[must_use]
    pub fn counted_in(file: &Path) -> Self {
        Pace(Arc::new(Mutex::new(Paced { file: file.to_path_buf(), last: 0, made: Vec::new(), gap: human_pace::wait })))
    }

    /// How long the next load waits for tomorrow, in milliseconds, the day's pages being spent; 0 while they are not. Who
    /// shows the study says [`RESTING`] meanwhile.
    #[must_use]
    pub fn rests(&self, course: &Course) -> i64 {
        held(&self.0).rests(course, now())
    }

    /// When each page was loaded since this was last asked: each is one more of the course's (`human_pace::loaded`).
    #[must_use]
    pub fn take_loads(&self) -> Vec<i64> {
        std::mem::take(&mut held(&self.0).made)
    }

    fn waits(&self, course: &Course, stop: &Stop) -> Asked<()> {
        // The lock is let go of before each wait: who shows the study asks it how long.
        let rests = self.rests(course);
        rest(rests, stop)?;
        let gap = {
            let paced = held(&self.0);
            (paced.gap)(paced.last, now(), roll())
        };
        rest(gap, stop)
    }
}

fn rest(time: i64, stop: &Stop) -> Asked<()> {
    // Nothing to wait for is still asked of the stop: one stopped already loads nothing more.
    if stop.wait(Duration::from_millis(u64::try_from(time).unwrap_or(0))) { Err(STOPPED.into()) } else { Ok(()) }
}

/// The study's browser, held to its course and to a person's pace.
#[derive(Debug)]
pub struct Guided {
    browser: Browser,
    pace: Pace,
    shown: HashMap<i32, PageElement>,
}

impl Guided {
    /// `browser` held to `pace`.
    #[must_use]
    pub fn new(browser: Browser, pace: Pace) -> Self {
        Guided { browser, pace, shown: HashMap::new() }
    }

    /// The browser itself, for what loads and presses nothing: a picture of the page, a scroll, a video's sound.
    #[must_use]
    pub fn surface(&self) -> &Browser {
        &self.browser
    }

    /// `paced(action)`.
    fn paced<T>(&self, course: &Course, action: impl FnOnce(&Browser) -> Asked<T>) -> Asked<T> {
        self.pace.waits(course, &self.browser.stop)?;
        let done = action(&self.browser)?;
        held(&self.pace.0).loaded(now()).map_err(|why| why.to_string())?;
        Ok(done)
    }

    fn asks_login(&self, at: &Loaded) -> Asked<bool> {
        Ok(browse_guard::login_page(&at.url, self.browser.asks_login()?))
    }

    /// `arrived(course, landed)`: a page that asks to log in is said; one off the course is an error, never kept.
    fn arrived(&self, course: &Course, landed: Loaded) -> Asked<Came> {
        let off = browse_guard::landed_refusal(&landed.url, course, false);
        if self.asks_login(&landed)? {
            let elsewhere = off.map(|_| browse_guard::host(&landed.url));
            return Ok(Came::LoggedOut { page: landed, elsewhere });
        }
        off.map_or(Ok(Came::At(landed)), Err)
    }

    /// A page of the course's own opened: its contents or a chapter.
    pub fn load(&self, course: &Course, url: &str) -> Asked<Came> {
        if let Some(why) = browse_guard::open_refusal(url, course) {
            return Ok(Came::Refused(why));
        }
        let landed = self.paced(course, |b| b.open(url, None))?;
        self.arrived(course, landed)
    }

    /// The player of another site that a chapter's page embeds, opened as that page's, for its video alone. The course's
    /// sites stay as they were.
    pub fn player(&self, course: &Course, frame: &str, chapter: &str) -> Asked<Came> {
        let host = browse_guard::host(frame);
        if !is_https(frame) || kotlin::is_blank(no_www(&host)) {
            return Ok(Came::Refused("The video's player is not on https.".into()));
        }
        let landed = self.paced(course, |b| b.open(frame, Some(chapter)))?;
        let (led, https) = (browse_guard::host(&landed.url), is_https(&landed.url));
        if !https || no_www(&led) != no_www(&host) {
            return Ok(Came::Refused("The video's player led to another site.".into()));
        }
        Ok(Came::At(landed))
    }

    /// A replay the course links to, and what `DuelingBook` sent the page; none when it sent nothing in time. A replay is read
    /// logged out of `DuelingBook`, whose own way to log in is not the course's.
    pub fn replay(&self, rules: Rules<'_>, url: &str, at_most: Duration) -> Asked<(Came, Option<String>)> {
        if let Some(why) = browse_guard::open_refusal(url, rules.course) {
            return Ok((Came::Refused(why), None));
        }
        if (rules.held_out)(url) {
            return Ok((Came::Refused(HELD_OUT.into()), None));
        }
        let theirs = |from: &str| {
            is_https(from) && no_www(&browse_guard::host(from)) == db_replay::HOST && from.contains(db_replay::DATA)
        };
        let (landed, body) = self.paced(rules.course, |b| b.open_receiving(url, &theirs, at_most))?;
        if (rules.held_out)(&landed.url) {
            return Ok((self.back(rules, format!("{HELD_OUT} Went back to the course's start."))?, None));
        }
        match browse_guard::landed_refusal(&landed.url, rules.course, true) {
            Some(why) => Err(why),
            None => Ok((Came::At(landed), body)),
        }
    }

    /// `browserOpen(course, url)`: an address the study chose.
    pub fn open(&self, rules: Rules<'_>, url: &str) -> Asked<Came> {
        if let Some(why) = browse_guard::open_refusal(url, rules.course) {
            return Ok(Came::Refused(why));
        }
        if (rules.held_out)(url) {
            return Ok(Came::Refused(HELD_OUT.into()));
        }
        let page = self.paced(rules.course, |b| b.open(url, None))?;
        let replay = db_replay::is_replay(url);
        self.stays(rules, page, replay)
    }

    /// Where a load or a press ended, come back from when the study may not be there.
    fn stays(&self, rules: Rules<'_>, page: Loaded, replay: bool) -> Asked<Came> {
        if (rules.held_out)(&page.url) {
            return self.back(rules, format!("{HELD_OUT} Went back to the course's start."));
        }
        if let Some(why) = browse_guard::landed_refusal(&page.url, rules.course, replay) {
            return self.back(rules, format!("That led off the course ({why}); went back to its start."));
        }
        if !db_replay::is_replay(&page.url) && self.asks_login(&page)? {
            return Ok(Came::LoggedOut { page, elsewhere: None });
        }
        Ok(Came::At(page))
    }

    /// The course's start opened again, and why.
    fn back(&self, rules: Rules<'_>, why: String) -> Asked<Came> {
        self.paced(rules.course, |b| b.open(&rules.course.start, None))?;
        Ok(Came::Refused(why))
    }

    /// Where the page is now, judged as where a load ended is: a page may leave by itself, and the person may in its window.
    fn now(&self, rules: Rules<'_>) -> Asked<Came> {
        let here = self.browser.here()?;
        let replay = db_replay::is_replay(&here.url);
        self.stays(rules, here, replay)
    }

    /// `read` of the page open now, which is one the study may read before and after, and the same one.
    fn reading<T>(&self, rules: Rules<'_>, read: impl FnOnce(&Loaded) -> Asked<T>) -> Asked<Held<T>> {
        let page = match self.now(rules)? {
            Came::At(page) => page,
            other => return Ok(Err(other)),
        };
        let was = read(&page);
        match self.now(rules)? {
            Came::At(after) if place(&after.url) == place(&page.url) => was.map(Ok),
            Came::At(_) => Ok(Err(Came::Refused("The page changed while it was read: read it again.".into()))),
            other => Ok(Err(other)),
        }
    }

    /// `browserElements`: what can be pressed, each with why it never will be when it may not. Their numbers are what
    /// [`Press::Listed`] names until something is pressed.
    pub fn elements(&mut self, rules: Rules<'_>) -> Asked<Held<Vec<Judged>>> {
        let all = match self.reading(rules, |_| self.browser.elements())? {
            Ok(all) => all,
            Err(came) => return Ok(Err(came)),
        };
        self.shown = all.iter().map(|e| (e.handle, e.clone())).collect();
        let judged = |e: PageElement| {
            let why = browse_guard::click_refusal(&e, rules.course);
            (e, why)
        };
        Ok(Ok(all.into_iter().map(judged).collect()))
    }

    /// `browserClick`: what was pressed, and where that came to. None when nothing was there to press. What it is and where the
    /// page is are asked again with the pointer over it.
    pub fn press(&mut self, rules: Rules<'_>, what: Press) -> Asked<(Option<PageElement>, Came)> {
        let refused = |why: String| Ok((None, Came::Refused(why)));
        match self.now(rules)? {
            Came::At(_) => {}
            other => return Ok((None, other)),
        }
        let e = match what {
            Press::Listed(n) => match self.shown.get(&n) {
                Some(e) => e.clone(),
                None => return refused(format!("No element {n}: list them again with browser_elements.")),
            },
            Press::Point(x, y) => match self.browser.element_at(x, y)? {
                Some(e) => e,
                None => return refused("Nothing to press there.".into()),
            },
        };
        if let Some(why) = never(rules, &e) {
            return Ok((Some(e), Came::Refused(why)));
        }
        let judge = |all: &[PageElement]| -> Asked<Option<String>> {
            if let Some(why) = all.iter().find_map(|e| never(rules, e)) {
                return Ok(Some(why));
            }
            let here = self.browser.here()?;
            Ok(browse_guard::landed_refusal(&here.url, rules.course, db_replay::is_replay(&here.url)))
        };
        if let Some(why) = self.paced(rules.course, |b| b.press(e.handle, &judge))? {
            return Ok((Some(e), Came::Refused(why)));
        }
        self.shown = HashMap::new();
        Ok((Some(e), self.now(rules)?))
    }

    /// The page open now, when it is the one at `url` (`pageSave`): only a chapter's own page is kept as that chapter.
    pub fn still_at(&self, course: &Course, url: &str) -> Asked<Came> {
        let here = self.browser.here()?;
        if place(&here.url) != place(url) {
            return Ok(Came::Refused(format!(
                "The page open is {}, not the chapter's ({url}): open it first.",
                here.url
            )));
        }
        self.arrived(course, here)
    }

    /// `pageText(snap)`: the page's words, each picture marked where it stands, or only those `kept` holds.
    pub fn text(&self, rules: Rules<'_>, kept: Option<&PageSnapshot>) -> Asked<Held<(Loaded, String)>> {
        self.reading(rules, |page| {
            let words = html_text::text(&self.browser.marked_html()?, PAGE_CAP);
            let words = kept.map_or_else(|| words.clone(), |snap| marked_only(&words, snap));
            Ok((page.clone(), words))
        })
    }

    /// `keepPage(id, n)`: the page open now, kept whole. Each picture worth keeping is written to `folder`, in place of those
    /// kept there before; its links and whether it holds a video are written down.
    pub fn keep(&self, rules: Rules<'_>, folder: &Path) -> Asked<Held<PageSnapshot>> {
        // Beside it first: those kept before stay until these are known to be of a page that may be kept.
        let mut beside = folder.as_os_str().to_owned();
        beside.push(".part");
        let beside = PathBuf::from(beside);
        let read = self.reading(rules, |here| self.kept(here, &beside));
        let put = |snap: &PageSnapshot| -> io::Result<()> {
            emptied(folder)?;
            for picture in &snap.pictures {
                fs::create_dir_all(folder)?;
                fs::rename(beside.join(&picture.file), folder.join(&picture.file))?;
            }
            Ok(())
        };
        let done = match &read {
            Ok(Ok(snap)) => put(snap).map_err(|why| why.to_string()),
            _ => Ok(()),
        };
        // What is left beside is of no page, and is written over the next time where it will not go now.
        let _ = emptied(&beside).and_then(|()| fs::remove_dir(&beside));
        done.and(read)
    }

    fn kept(&self, here: &Loaded, folder: &Path) -> Asked<PageSnapshot> {
        let b = &self.browser;
        let images = b.pictures();
        let worth = page_snapshot::worth(&images);
        let words = |why: io::Error| why.to_string();
        emptied(folder).map_err(words)?;
        let mut pictures = Vec::new();
        for i in worth {
            let most = usize::try_from(page_snapshot::MAX_BYTES).unwrap_or(0);
            let Some(bytes) = b.resource(&i.src).ok().flatten().filter(|bytes| bytes.len() <= most) else { continue };
            let Some(kind) = page_snapshot::extension(&bytes) else { continue };
            let file = format!("{}.{kind}", i.n);
            fs::create_dir_all(folder).map_err(words)?;
            fs::write(folder.join(&file), bytes).map_err(words)?;
            let (alt, src, near) = (i.alt.clone(), i.src.clone(), i.near.clone());
            pictures.push(SavedPicture { n: i.n, file, alt, src, near, w: i.w, h: i.h });
        }
        let links = b.links().unwrap_or_default().into_iter().map(|(text, href)| SavedLink { text, href }).collect();
        let video = b.has_video().unwrap_or(false);
        // What was asked of a browser stopped meanwhile came back empty: that is no page to keep.
        if b.stop.stopped() {
            return Err(STOPPED.into());
        }
        Ok(PageSnapshot { url: here.url.clone(), title: here.title.clone(), at: now(), links, pictures, video })
    }
}

/// Why `e` is never pressed, or nothing.
fn never(rules: Rules<'_>, e: &PageElement) -> Option<String> {
    browse_guard::click_refusal(e, rules.course)
        .or_else(|| (!kotlin::is_blank(&e.href) && (rules.held_out)(&e.href)).then(|| HELD_OUT.into()))
}

pub(super) fn is_https(url: &str) -> bool {
    url.get(..8).is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
}

fn no_www(host: &str) -> &str {
    host.strip_prefix("www.").unwrap_or(host)
}

/// The pictures a page was kept with before are taken away: the files this names so, and nothing else.
fn emptied(folder: &Path) -> io::Result<()> {
    let files = match fs::read_dir(folder) {
        Err(why) if why.kind() == io::ErrorKind::NotFound => return Ok(()),
        files => files?,
    };
    for file in files {
        let path = file?.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or_default();
        let ours = name.split_once('.').is_some_and(|(n, kind)| {
            !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && ["jpg", "png", "gif", "webp"].contains(&kind)
        });
        if ours {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

/// A picture that could not be kept leaves no marker behind with nothing for it.
fn marked_only(words: &str, snap: &PageSnapshot) -> String {
    let (mut out, mut rest) = (String::new(), words);
    while let Some(at) = rest.find(MARKS) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        let Some((n, long)) = marker(from) else {
            out.push_str(MARKS);
            rest = &from[MARKS.len()..];
            continue;
        };
        if snap.pictures.iter().any(|p| p.n == n) {
            out.push_str(&from[..long]);
        }
        rest = &from[long..];
    }
    out + rest
}

const MARKS: &str = "[Picture ";

/// The marker `from` begins with, as `MARKER` reads one: its number, and how long it is.
fn marker(from: &str) -> Option<(i32, usize)> {
    let rest = from.strip_prefix(MARKS)?;
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    let n = kotlin::to_int_or_null(rest.get(..digits).filter(|n| (1..=3).contains(&n.len()))?)?;
    let after = &rest[digits..];
    let ends = if after.starts_with(':') { after.find([']', '\n'])? } else { 0 };
    after[ends..].starts_with(']').then_some((n, MARKS.len() + digits + ends + 1))
}

/// `place(url)`: an address as a place to compare: host and path, no scheme, query or fragment.
#[must_use]
pub fn place(url: &str) -> String {
    let rest = kotlin::lowercase(url.split_once("://").map_or(url, |(_, rest)| rest));
    let rest = rest.strip_prefix("www.").unwrap_or(&rest);
    rest.split(['?', '#']).next().unwrap_or_default().trim_end_matches('/').to_string()
}

#[cfg(test)]
#[path = "../../tests/guided/mod.rs"]
mod tests;
