//! A course walked from its contents to the deck's guide, a step at a time (`CourseStudies`' own loop): what is next is asked of
//! what is saved, so a study cut off anywhere goes on from there.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use neue_core::ai::course::browse_guard;
use neue_core::ai::course::chapters;
use neue_core::ai::course::course::{self, Chapter, ChapterKind, ChapterState, Course, CourseState, DEPTH, ReplayRef};
use neue_core::ai::course::course_brief::{self, CourseSkill};
use neue_core::ai::course::course_reading::{self as reading, Section};
use neue_core::ai::course::db_replay;
use neue_core::ai::course::page_snapshot::{self, PageSnapshot, SavedLink, SavedPicture};
use neue_core::ai::course::study_chunks::{self, Part};
use neue_core::ai::course::study_queue::{self, Step as Next};
use neue_core::ai::course::web_surface::WebSurface;
use neue_core::ai::course_tools as tools;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_review::{self, MemoryChange};
use neue_core::ai::playbook::{playbook, playbook_review};
use neue_core::ai::skills::course_skills;
use neue_core::ai::web::{html_text, one_line};
use neue_core::kotlin;

use super::CODEX;
use super::engine::{Engine, Review, Trouble, asks_the_app, logged_out};
use super::halt::held;
use super::replays_data;
use super::step::Step;
use super::tools::page_at;
use crate::tools::{units, wrote};

/// `ENOUGH_WORDS`: what a page must show to be kept as the chapter's text without asking Ai.
pub(super) const ENOUGH_WORDS: usize = 150;
/// `PAGE_CAP`.
pub(super) const PAGE_CAP: usize = 400_000;
/// `PART_STEPS`: a part's rounds.
const PART_STEPS: usize = 48;
/// `EFFORT`.
const EFFORT: &str = "high";
/// `REPLAY_WAIT_MS`: how long a replay's page has to receive its replay.
pub(super) const REPLAY_WAIT: std::time::Duration = std::time::Duration::from_secs(90);
/// `NOT_SENT`.
pub(super) const NOT_SENT: &str =
    "DuelingBook did not send the replay: its check may want a person, or the page did not load.";
/// `CHECK_WANTS_PERSON`.
const CHECK_WANTS_PERSON: &str = "DuelingBook's check did not pass by itself twice running. Press Go on and watch the browser window: tick the check's box when DuelingBook asks.";
/// `STOPPED`.
pub(super) const STOPPED: &str = "Stopped.";

/// Notes on one chapter or replay, taken a part at a time (`noteInParts`).
struct Notes<'a> {
    text: String,
    path: String,
    /// "ch. 5".
    unit: String,
    /// The last section noted.
    through: i32,
    /// Where the notes ended when the part going began, or -1.
    at: i32,
    kind: &'static str,
    /// Where it stands, written down: through, of how many sections, and where the part began.
    mark: &'a dyn Fn(&Course, i32, i32, i32) -> Course,
    brief: &'a dyn Fn(&Course, &Part, bool) -> String,
    last: &'a dyn Fn(&[Section], bool) -> String,
    done: &'a dyn Fn(&Course, bool) -> Course,
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

fn skill_words(skill: CourseSkill) -> String {
    match skill {
        CourseSkill::Study => course_skills::STUDY,
        CourseSkill::Replay => course_skills::REPLAY,
        CourseSkill::Consolidate => course_skills::CONSOLIDATE,
        CourseSkill::Distil => course_skills::DISTIL,
    }
    .to_string()
}

/// `steps(kind)`: a step's rounds.
fn rounds(kind: &str) -> usize {
    match kind {
        tools::STEP_LIST | tools::STEP_READ => 16,
        tools::STEP_NOTES => 80,
        tools::STEP_REPLAY_NOTES => 60,
        tools::STEP_CONSOLIDATE => 160,
        _ => 100,
    }
}

/// The words of a page with only the pictures' markers that were kept (`MARKER`).
fn marked_only(text: &str, kept: &[i32]) -> String {
    const MARK: &str = "[Picture ";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        let after = &rest[at + MARK.len()..];
        let digits = after.bytes().take(3).take_while(u8::is_ascii_digit).count();
        let tail = &after[digits..];
        let end = match tail.as_bytes().first() {
            Some(b']') => Some(1),
            Some(b':') => tail.find([']', '\n']).filter(|end| tail.as_bytes()[*end] == b']').map(|end| end + 1),
            _ => None,
        };
        let Some(end) = end.filter(|_| digits > 0) else {
            out += &rest[..at + MARK.len()];
            rest = after;
            continue;
        };
        out += &rest[..at];
        if kotlin::to_int_or_null(&after[..digits]).is_some_and(|n| kept.contains(&n)) {
            out += &rest[at..at + MARK.len() + digits + end];
        }
        rest = &tail[end..];
    }
    out + rest
}

impl Engine {
    /// `loop(id)`: until the study is done, waits for the person, or is stopped.
    ///
    /// # Errors
    ///
    /// It was stopped, or could not be saved.
    pub(super) fn walk(self: &Arc<Self>, id: &str) -> Result<(), Trouble> {
        loop {
            self.rest(0)?;
            let Some(mut course) = self.load(id) else { return Ok(()) };
            // A course begun before exams were drawn draws its own once, from the replays it has not studied.
            if !course.exam_drawn {
                course = course.draw_exam(&self.studied(&course));
                self.save(&course)?;
            }
            self.show(|s| s.current = Some(course.clone()));
            // However it came to go on, and whatever was chosen since it was begun.
            if self.over_codex() {
                self.block(&course, CODEX);
                return Ok(());
            }
            // Stopped by the model or the network: it waits, then goes on from the same part, after a restart too.
            // Never longer than it was ever set for: the clock may have stood ahead then, and been put right since.
            let wait = course.retry_at.saturating_sub(self.ways.now()).min(study_chunks::LONGEST_MS);
            if wait > 0 && course.state == CourseState::Studying {
                let note = if kotlin::is_blank(&course.note) { "Waiting to go on." } else { &course.note };
                self.line(note);
                self.rest(wait)?;
                if let Some(c) = self.load(id).filter(|c| c.state == CourseState::Studying) {
                    self.save(&Course { retry_at: 0, note: String::new(), ..c })?;
                }
                continue;
            }
            if course.retry_at > 0 {
                self.save(&Course { retry_at: 0, note: String::new(), ..course.clone() })?;
            }
            let step = study_queue::next(&course, self.can_watch());
            let line = study_queue::line(&course, &step);
            self.line(&*line);
            self.event(&format!("study: {line}"));
            match self.take(&course, &step) {
                Ok(false) => return Ok(()),
                Ok(true) => {}
                Err(Trouble::Halted) => return Err(Trouble::Halted),
                Err(Trouble::Failed { message, auth, retryable }) => {
                    self.rest(0)?;
                    if !self.stumbled(id, &step, (&message, auth, retryable))? {
                        return Ok(());
                    }
                    continue;
                }
            }
            // A step went through: whatever stopped the study before is over.
            let over = |c: &Course| c.state == CourseState::Studying && (c.tries > 0 || c.retry_at > 0);
            if let Some(c) = self.load(id).filter(over) {
                self.save(&Course { tries: 0, retry_at: 0, note: String::new(), ..c })?;
            }
        }
    }

    /// `canWatch`: whether a video chapter can be listened to here.
    pub(super) fn can_watch(&self) -> bool {
        self.ways.deaf(&self.voice()).is_none()
    }

    /// `stumbled(id, step, t)`: whether it goes on by itself: it waits, or passes over the one page it was about.
    fn stumbled(&self, id: &str, step: &Next, (why, auth, retryable): (&str, bool, bool)) -> Result<bool, Trouble> {
        let Some(c) = self.load(id) else { return Ok(false) };
        if self.over_codex() {
            self.block(&c, CODEX);
            return Ok(false);
        }
        self.event(&format!("study stumbled: {why}"));
        let kind = study_chunks::kind(why, auth, retryable);
        let tries = c.tries.wrapping_add(1);
        if study_chunks::unit_gives_up(kind, tries, why)
            && let Some(next) = Self::passed_over(&c, step, why)
        {
            self.save(&Course { tries: 0, retry_at: 0, note: String::new(), ..next })?;
            return Ok(true);
        }
        if study_chunks::gives_up(kind, tries) {
            self.block(&Course { tries: 0, retry_at: 0, ..c }, why);
            return Ok(false);
        }
        let wait = study_chunks::wait_ms(tries);
        self.close_browser();
        let (retry_at, note) = (self.ways.now().saturating_add(wait), study_chunks::note(why, wait / 60_000));
        self.save(&Course { tries, retry_at, note, ..c })?;
        Ok(true)
    }

    /// `passedOver(c, step, why)`: the one chapter or replay a step was about counted as failed; none for another step.
    fn passed_over(c: &Course, step: &Next, why: &str) -> Option<Course> {
        match step {
            Next::Read(n) => Some(study_queue::failed(c, *n, why)),
            Next::Scan(n) => Some(c.found(*n, &[], &[])),
            Next::Save(n) => c.chapter(*n).map(|ch| c.with_chapter(&Chapter { saved: true, ..ch.clone() })),
            Next::Watch(n) => c.chapter(*n).map(|ch| {
                let video_note = units(why, 300);
                c.with_chapter(&Chapter { video_checked: true, watched: true, video_note, ..ch.clone() })
            }),
            Next::Replay(n) => Some(study_queue::replay_failed(c, *n, why, false)),
            _ => None,
        }
    }

    /// `take(course, step)`: whether the study goes on after it.
    fn take(self: &Arc<Self>, course: &Course, step: &Next) -> Result<bool, Trouble> {
        match step {
            Next::Waiting(why) => {
                if course.state == CourseState::Studying {
                    self.save(&Course { state: CourseState::Blocked, note: why.clone(), ..course.clone() })?;
                }
                self.close_browser();
                return Ok(false);
            }
            Next::Done => {
                self.finish(course)?;
                return Ok(false);
            }
            Next::List => self.list(course)?,
            Next::Read(n) => self.read_chapter(course, *n)?,
            Next::Notes(n) => self.notes(course, *n)?,
            Next::Distil => self.distil(course)?,
            Next::Scan(n) => self.scan(course, *n)?,
            Next::Save(n) => self.save_page(course, *n)?,
            Next::Watch(n) => self.watch_step(course, *n)?,
            Next::Replay(n) => self.replay(course, *n)?,
            Next::ReplayNotes(n) => self.replay_notes(course, *n)?,
            Next::Consolidate => self.consolidate(course)?,
        }
        Ok(true)
    }

    /// `step(course, kind, brief, steps, unit)`: one step as a conversation of its own. Whether it was cut short.
    fn step(
        self: &Arc<Self>,
        course: &Course,
        kind: &'static str,
        brief: String,
        (steps, unit): (Option<usize>, Option<&str>),
    ) -> Result<bool, Trouble> {
        self.logged_out.store(false, Ordering::SeqCst);
        let given = self.given();
        let names = tools::for_step(kind);
        let system = course_brief::system(&given.name, &self.soul(&given.name), course);
        let step = Step {
            course: course.id.clone(),
            deck: (course.deck_id.clone(), course.deck_or("")),
            system: course_brief::with_skill(&system, kind, &skill_words),
            brief,
            offered: given.tools.into_iter().filter(|t| names.contains(&t.name)).collect(),
            effort: EFFORT.into(),
            rounds: steps.unwrap_or_else(|| rounds(kind)),
            room: None,
            unit: unit.map(str::to_string),
            connection: None,
            trace: "study",
        };
        let halt = self.halt();
        let out = self.converse(step, &halt, Arc::new(asks_the_app))?;
        if let Some(c) = self.load(&course.id) {
            let used = out.usage;
            let spent = c.spent + used.input + used.output + used.cache_read + used.cache_write;
            self.save(&Course { spent, ..c })?;
        }
        if self.logged_out.swap(false, Ordering::SeqCst) { Err(logged_out(None)) } else { Ok(out.cut) }
    }

    // ---- reading ---------------------------------------------------------------------------------------------------------

    /// `list(course)`: the contents, off the guide's own links, or by Ai when the page does not list them so.
    fn list(self: &Arc<Self>, course: &Course) -> Result<(), Trouble> {
        let page = self.visit(course, &course.start)?;
        // Read against the course's own address, never where it landed.
        let (_, links) = self.reading(course, |b, _| b.links())?;
        let found = chapters::from_links(&links, &course.start);
        // As long as a title that is recorded by hand.
        let page_title = units(&one_line::joined(&page.title), 160);
        let titled = |c: &Course| if kotlin::is_blank(&c.title) { page_title.clone() } else { c.title.clone() };
        if !found.is_empty() {
            let now = self.load(&course.id).unwrap_or_else(|| course.clone());
            return self.save(&Course { chapters: found, listed: true, title: titled(&now), ..now });
        }
        self.step(course, tools::STEP_LIST, course_brief::list(course), (None, None))?;
        let Some(after) = self.load(&course.id).filter(|c| !c.listed) else { return Ok(()) };
        // Nothing listed: the guide is the one page.
        let title = if kotlin::is_blank(&page_title) { "The guide" } else { &page_title };
        let chapters = vec![Chapter::new(1, title, &course.start)];
        self.save(&Course { listed: true, title: titled(&after), chapters, ..after })
    }

    /// `read(start, n)`: a chapter's text, kept.
    fn read_chapter(self: &Arc<Self>, start: &Course, n: i32) -> Result<(), Trouble> {
        let Some(chapter) = start.chapter(n) else { return Ok(()) };
        if let Some(why) = browse_guard::open_refusal(&chapter.url, start) {
            return self.save(&study_queue::failed(start, n, &why));
        }
        // A replay is never read as a chapter: the exam's would be seen.
        if db_replay::is_replay(&chapter.url) {
            let why = "A DuelingBook replay is not a chapter: it is read as a replay.";
            return self.save(&study_queue::failed(start, n, why));
        }
        let stands = page_at(&self.visit(start, &chapter.url)?.url);
        let snap = self.keep_page(start, n)?;
        let text = self.page_text(start, snap.as_ref())?;
        self.reads(&format!("Reading chapter {n}: {}", chapter.title), &text, &format!("ch. {n}"));
        let links: Vec<(String, String)> =
            snap.iter().flat_map(|s| &s.links).map(|l| (l.text.clone(), l.href.clone())).collect();
        if self.harvest(&start.id, n, (&links, &text))?.is_none() {
            return Ok(());
        }
        let Some(c) = self.load(&start.id) else { return Ok(()) };
        let pictures = snap.as_ref().map_or(0, |s| count(s.pictures.len()));
        let course = c.with_chapter(&Chapter { saved: true, pictures, ..c.chapter(n).unwrap_or(chapter).clone() });
        self.save(&course)?;
        let words = chapters::words(&text);
        // A chapter with a video has it watched, whatever the page says beside it.
        if self.still(&stands, || self.on(WebSurface::has_video))? {
            let watched = self.watch(&course, chapter, &text, &stands)?;
            return self.settle_video(&course, n, &text, watched, true);
        }
        if words >= ENOUGH_WORDS {
            return self.keep(&course, n, &text);
        }
        let brief = course_brief::read(chapter, &format!("the page showed only {words} words."));
        self.step(&course, tools::STEP_READ, brief, (None, None))?;
        let Some(after) = self.load(&course.id) else { return Ok(()) };
        if after.chapter(n).is_some_and(|c| c.state == ChapterState::Read) {
            Ok(())
        } else if words > 0 {
            self.keep(&after, n, &text)
        } else {
            self.save(&study_queue::failed(&after, n, "No words could be read on the page."))
        }
    }

    /// `keep(course, n, text)`: a page kept as its chapter's text.
    pub(super) fn keep(&self, course: &Course, n: i32, text: &str) -> Result<(), Trouble> {
        let Some(chapter) = course.chapter(n) else { return Ok(()) };
        self.overwrite(&course::page_path(&course.id, n), text)?;
        self.save(&course.with_chapter(&Chapter {
            kind: ChapterKind::Text,
            state: ChapterState::Read,
            words: count(chapters::words(text)),
            error: String::new(),
            video_checked: true,
            watched: !chapter.has_video || chapter.watched,
            ..chapter.clone()
        }))
    }

    /// `pageText(snap)`: the page's words, each picture marked where it stands; with a snapshot, only those it kept.
    pub(super) fn page_text(&self, course: &Course, snap: Option<&PageSnapshot>) -> Result<String, Trouble> {
        if held(&self.hand).browser.is_none() {
            return Ok(String::new());
        }
        let (_, html) = self.reading(course, |b, _| b.marked_html())?;
        let text = html_text::text(&html, PAGE_CAP);
        let Some(snap) = snap else { return Ok(text) };
        let kept: Vec<i32> = snap.pictures.iter().map(|p| p.n).collect();
        Ok(marked_only(&text, &kept))
    }

    /// `keepPage(id, n)`: the page that is open kept whole on this computer: its pictures from the browser's own copy, its
    /// links and whether it holds a video. None when the browser is gone. Those kept before stay until these are known to be of a
    /// page that may be kept.
    pub(super) fn keep_page(&self, course: &Course, n: i32) -> Result<Option<PageSnapshot>, Trouble> {
        let Some(Ok(_)) = self.with_open(WebSurface::here) else { return Ok(None) };
        let (id, folder) = (&course.id, course::pictures_path(&course.id, n));
        let beside = format!("{folder}.part");
        self.emptied(&beside);
        let read = self.reading(course, |b, _| {
            let kept = self.pictures_of(b, &beside);
            Ok((kept, b.links().unwrap_or_default(), b.has_video().unwrap_or(false)))
        });
        let put = read.and_then(|(here, (kept, links, video))| {
            // What was asked of a browser stopped meanwhile came back empty: that is no page to keep.
            self.rest(0)?;
            let (kept, first) = kept?;
            self.emptied(&folder);
            for picture in &kept {
                self.put_in_place(&format!("{beside}/{}", picture.file), &format!("{folder}/{}", picture.file))?;
            }
            Ok((here, kept, first, links, video))
        });
        self.emptied(&beside);
        let (here, kept, first, links, video) = put?;
        if let Some(bytes) = first {
            let many = if kept.len() == 1 { "" } else { "s" };
            let caption = format!("Chapter {n}: {} picture{many} kept", kept.len());
            self.monitored(|m| m.sees(bytes, &caption));
        }
        let snap = PageSnapshot {
            url: here.url,
            title: here.title,
            at: self.ways.now(),
            links: links.into_iter().map(|(text, href)| SavedLink { text, href }).collect(),
            pictures: kept,
            video,
        };
        self.overwrite(&course::snapshot_path(id, n), &page_snapshot::write(&snap).map_err(|why| why.what)?)?;
        Ok(Some(snap))
    }

    /// The page's pictures worth keeping, each written to `folder`, and the first one's bytes.
    fn pictures_of(
        &self,
        b: &mut (dyn WebSurface + 'static),
        folder: &str,
    ) -> Result<(Vec<SavedPicture>, Option<Vec<u8>>), Trouble> {
        let (mut kept, mut first) = (Vec::new(), None);
        let images = b.pictures();
        for img in page_snapshot::worth(&images) {
            let whole = |b: &Vec<u8>| !b.is_empty() && count(b.len()) <= page_snapshot::MAX_BYTES;
            let Some(bytes) = b.resource(&img.src).ok().flatten().filter(whole) else { continue };
            let Some(kind) = page_snapshot::extension(&bytes) else { continue };
            let file = format!("{}.{kind}", img.n);
            self.write_bytes(&format!("{folder}/{file}"), &bytes)?;
            let (alt, src, near) = (img.alt.clone(), img.src.clone(), img.near.clone());
            kept.push(SavedPicture { n: img.n, file, alt, src, near, w: img.w, h: img.h });
            first.get_or_insert(bytes);
        }
        Ok((kept, first))
    }

    /// `harvest(id, n, text)`: the page that is open looked over for replays.
    fn harvest(&self, id: &str, n: i32, (links, text): (&[(String, String)], &str)) -> Result<Option<Course>, Trouble> {
        let Some(c) = self.load(id) else { return Ok(None) };
        let c = c.found(n, &db_replay::found(links, text), &self.studied(&c));
        self.save(&c)?;
        Ok(Some(c))
    }

    /// `savePage(course, n)`: a chapter read before pages were kept, opened once more and kept whole.
    fn save_page(&self, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(chapter) = course.chapter(n) else { return Ok(()) };
        if browse_guard::open_refusal(&chapter.url, course).is_some() {
            return self.save(&course.with_chapter(&Chapter { saved: true, ..chapter.clone() }));
        }
        self.visit(course, &chapter.url)?;
        let snap = self.keep_page(course, n)?;
        let text = self.page_text(course, snap.as_ref())?;
        let path = course::page_path(&course.id, n);
        let before = self.read(&path).unwrap_or_default();
        let Some(c) = self.load(&course.id) else { return Ok(()) };
        let links: Vec<(String, String)> =
            snap.iter().flat_map(|s| &s.links).map(|l| (l.text.clone(), l.href.clone())).collect();
        let c = c.found(n, &db_replay::found(&links, &format!("{text}\n{before}")), &self.studied(&c));
        let Some(ch) = c.chapter(n) else { return Ok(()) };
        // Its words gain the pictures' markers while no notes rest on their sections.
        let open = ch.state == ChapterState::Read || (ch.state == ChapterState::Noted && ch.depth < DEPTH);
        let rewrite = ch.kind != ChapterKind::Video
            && !ch.has_video
            && ch.noted_through == 0
            && ch.notes_mark < 0
            && open
            && snap.as_ref().is_some_and(|s| !s.pictures.is_empty())
            && chapters::words(&text) >= chapters::words(&before) * 8 / 10;
        if rewrite {
            self.overwrite(&path, &text)?;
        }
        let video = snap.as_ref().is_some_and(|s| s.video);
        self.save(&c.with_chapter(&Chapter {
            saved: true,
            pictures: snap.as_ref().map_or(0, |s| count(s.pictures.len())),
            error: String::new(),
            words: if rewrite { count(chapters::words(&text)) } else { ch.words },
            video_checked: true,
            has_video: ch.has_video || video,
            // A video still to watch is watched next; none, and that is settled.
            watched: !video || (ch.has_video && ch.watched),
            ..ch.clone()
        }))
    }

    /// `scan(course, n)`: a chapter read before replays were looked for, opened again only to find them.
    fn scan(&self, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(chapter) = course.chapter(n) else { return Ok(()) };
        if browse_guard::open_refusal(&chapter.url, course).is_some() {
            return self.save(&course.found(n, &[], &[]));
        }
        self.visit(course, &chapter.url)?;
        let kept = self.read(&course::page_path(&course.id, n)).unwrap_or_default();
        let text = format!("{}\n{kept}", self.page_text(course, None)?);
        let (_, links) = self.reading(course, |b, _| b.links())?;
        self.harvest(&course.id, n, (&links, &text))?;
        Ok(())
    }

    // ---- replays -------------------------------------------------------------------------------------------------------

    /// `replay(course, n)`: its page opened as the person would open it, and what the site sends the page read from the
    /// browser, never asked for by the app.
    fn replay(&self, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(r) = course.replay(n) else { return Ok(()) };
        let failed = |c: &Course, why: &str, give_up| self.save(&study_queue::replay_failed(c, n, why, give_up));
        let raw_path = course::replay_raw_path(&course.id, n);
        let raw = if let Some(raw) = self.read(&raw_path).filter(|raw| !kotlin::is_blank(raw)) {
            raw
        } else {
            if let Some(why) = browse_guard::open_refusal(&r.url, course) {
                return failed(course, &why, true);
            }
            let of = course.replays.len();
            self.line(format!("Reading replay {n} of {of}: if DuelingBook asks to check the browser, tick its box in the browser window."));
            let got = self.paced(|| self.on(|b| b.open_receiving(&r.url, &replays_data, REPLAY_WAIT)))?;
            // Where it landed is asked, and not where it was sent: another replay may be one held out for an exam.
            if db_replay::is_replay(&got.loaded.url) && db_replay::id(&got.loaded.url) != db_replay::id(&r.url) {
                let after = self.load(&course.id).unwrap_or_else(|| course.clone());
                return failed(&after, "Its address led to another replay.", true);
            }
            self.arrived(course, got.loaded, true)?;
            let Some(after) = self.load(&course.id) else { return Ok(()) };
            let Some(raw) = got.body else {
                failed(&after, NOT_SENT, false)?;
                // Twice running: DuelingBook's check wants a person, and every replay after would spend a page on it.
                if self.unsent.fetch_add(1, Ordering::SeqCst) + 1 >= 2 {
                    self.unsent.store(0, Ordering::SeqCst);
                    self.block(&self.load(&course.id).unwrap_or(after), CHECK_WANTS_PERSON);
                }
                return Ok(());
            };
            self.unsent.store(0, Ordering::SeqCst);
            if let Some(why) = db_replay::error(&raw) {
                return failed(&after, &format!("DuelingBook: {why}"), true);
            }
            // Something that is no replay is never kept as one, or it would never be asked for again.
            if db_replay::parse(&raw).is_none() && !kotlin::trim_start(&raw).starts_with('{') {
                return failed(&after, "DuelingBook sent something that is not a replay.", false);
            }
            self.overwrite(&raw_path, &raw)?;
            raw
        };
        let Some(after) = self.load(&course.id) else { return Ok(()) };
        let Some(parsed) = db_replay::parse(&raw) else {
            let why = "This version could not read the replay's record; it is kept, for a later version to read.";
            return failed(&after, why, true);
        };
        let titled = after.chapter(r.chapter).map(|c| format!(" \u{201c}{}\u{201d}", c.title)).unwrap_or_default();
        let heading = format!("Replay {n} \u{2014} linked from chapter {}{titled} ({})", r.chapter, r.url);
        let words = db_replay::render(&parsed, &heading);
        self.overwrite(&course::replay_text_path(&course.id, n), &words)?;
        let (players, games) = (parsed.players.join(" vs "), count(parsed.games.len()));
        // The exam's replays are read and kept, never shown, not even on the monitor.
        if !r.exam {
            self.reads(&format!("Replay {n}: {players}"), &words, &format!("replay {n}"));
        }
        held(&self.parsed).insert(format!("{}/{n}", course.id), Arc::new(parsed));
        let read = ReplayRef { state: ChapterState::Read, error: String::new(), players, games, ..r.clone() };
        self.save(&after.with_replay(&read))
    }

    /// `studiedIds(course)`: the replays a study of this deck has already read, by id: never held out afterwards.
    pub(super) fn studied(&self, course: &Course) -> Vec<String> {
        let read = |r: &&ReplayRef| !r.exam && matches!(r.state, ChapterState::Read | ChapterState::Noted);
        let mut out = Vec::new();
        for course in self.deck_courses(course) {
            for id in course.replays.iter().filter(read).filter_map(|r| db_replay::id(&r.url)) {
                if !out.contains(&id) {
                    out.push(id);
                }
            }
        }
        out
    }

    /// `deckCourses(course)`: every course for its deck, it as it is now among them.
    pub(super) fn deck_courses(&self, course: &Course) -> Vec<Course> {
        let mut all: Vec<Course> =
            self.courses().into_iter().filter(|c| c.deck_id == course.deck_id && c.id != course.id).collect();
        all.push(course.clone());
        all
    }

    // ---- notes ---------------------------------------------------------------------------------------------------------

    /// `notes(course, n)`: a chapter mastered, a part at a time.
    fn notes(self: &Arc<Self>, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(chapter) = course.chapter(n) else { return Ok(()) };
        let of = |c: &Course| c.chapter(n).unwrap_or(chapter).clone();
        let notes = Notes {
            text: self.read(&course::page_path(&course.id, n)).unwrap_or_default(),
            path: course::notes_path(&course.id, n),
            unit: format!("ch. {n}"),
            through: chapter.noted_through,
            at: chapter.notes_mark,
            kind: tools::STEP_NOTES,
            mark: &|c, noted_through, sections, notes_mark| {
                c.with_chapter(&Chapter { noted_through, sections, notes_mark, ..of(c) })
            },
            brief: &|c, part, begun| course_brief::notes_part(c, &of(c), part, begun),
            last: &|left, begun| course_brief::uncovered_again(&format!("chapter {n}"), &chapter.title, left, begun),
            done: &|c, written| {
                let c = if written { c.renoted() } else { study_queue::failed(c, n, "No notes were written.") };
                let now = Chapter { noted_through: 0, notes_mark: -1, ..of(&c) };
                if written {
                    c.with_chapter(&Chapter { state: ChapterState::Noted, error: String::new(), depth: DEPTH, ..now })
                } else {
                    c.with_chapter(&now)
                }
            },
        };
        self.note_in_parts(course, &notes)
    }

    fn replay_notes(self: &Arc<Self>, course: &Course, n: i32) -> Result<(), Trouble> {
        let Some(r) = course.replay(n).filter(|r| !r.exam) else { return Ok(()) };
        let of = |c: &Course| c.replay(n).unwrap_or(r).clone();
        let notes = Notes {
            text: self.read(&course::replay_text_path(&course.id, n)).unwrap_or_default(),
            path: course::replay_notes_path(&course.id, n),
            unit: format!("replay {n}"),
            through: r.noted_through,
            at: r.notes_mark,
            kind: tools::STEP_REPLAY_NOTES,
            mark: &|c, noted_through, sections, notes_mark| {
                c.with_replay(&ReplayRef { noted_through, sections, notes_mark, ..of(c) })
            },
            brief: &|c, part, begun| course_brief::replay_notes_part(c, &of(c), part, begun),
            last: &|left, begun| course_brief::uncovered_again(&format!("replay {n}"), &r.players, left, begun),
            done: &|c, written| {
                let failed = || study_queue::replay_failed(c, n, "No notes were written.", false);
                let c = if written { c.renoted() } else { failed() };
                let now = ReplayRef { noted_through: 0, notes_mark: -1, ..of(&c) };
                if written {
                    c.with_replay(&ReplayRef { state: ChapterState::Noted, error: String::new(), depth: DEPTH, ..now })
                } else {
                    c.with_replay(&now)
                }
            },
        };
        self.note_in_parts(course, &notes)
    }

    /// `noteInParts(…)`: the next part, or, every part noted, one more pass for the sections left out. A part stopped half-way
    /// is set back to where it began and taken again whole.
    fn note_in_parts(self: &Arc<Self>, course: &Course, of: &Notes<'_>) -> Result<(), Trouble> {
        let id = &course.id;
        let now = || self.load(id).unwrap_or_else(|| course.clone());
        let parts = study_chunks::parts(&of.text, study_chunks::WORDS);
        let sections = parts.last().map_or(0, |p| p.of);
        let begun = of.at >= 0;
        let notes = self.known(&of.path)?.unwrap_or_default();
        let from = if begun {
            of.at
        } else if of.through == 0 {
            0
        } else {
            count(kotlin::length(&notes))
        };
        let kept = if of.through == 0 && !begun { String::new() } else { study_chunks::set_back(&notes, from) };
        if kept != notes {
            self.write(&of.path, &kept)?;
        }
        self.save(&(of.mark)(&now(), of.through, sections, count(kotlin::length(&kept))))?;
        let how = (Some(PART_STEPS), Some(of.unit.as_str()));
        if let Some(part) = parts.iter().find(|p| p.last > of.through) {
            self.step(&now(), of.kind, (of.brief)(course, part, begun), how)?;
            // A part is done when its own sections are cited: what it left out is asked for once more, by name.
            let written = self.read(&of.path).unwrap_or_default();
            let mut left = reading::uncovered(&of.text, &written, Some(&of.unit));
            left.retain(|s| (part.first..=part.last).contains(&s.n));
            if !left.is_empty()
                && let Some(c) = self.load(id)
            {
                self.step(&c, of.kind, (of.last)(&left, false), how)?;
            }
            let Some(c) = self.load(id) else { return Ok(()) };
            return self.save(&(of.mark)(&c, part.last, sections, -1));
        }
        let left = reading::uncovered(&of.text, &kept, Some(&of.unit));
        if !left.is_empty() {
            self.step(&now(), of.kind, (of.last)(&left, begun), how)?;
        }
        let Some(after) = self.load(id) else { return Ok(()) };
        let written = self.read(&of.path).is_some_and(|notes| !kotlin::is_blank(&notes));
        self.save(&(of.done)(&after, written))
    }

    /// `consolidate(course)`: the playbook put together, a kind of entry at a time, then whole.
    fn consolidate(self: &Arc<Self>, course: &Course) -> Result<(), Trouble> {
        self.close_browser();
        let Some(part) = study_chunks::next_consolidate(course) else {
            return self.save(&Course {
                consolidated: true,
                consolidate_done: Vec::new(),
                part_begun: String::new(),
                ..course.clone()
            });
        };
        let key = format!("consolidate:{part}");
        let begun = course.part_begun == key;
        self.save(&Course { part_begun: key, ..course.clone() })?;
        let steps = if part == study_chunks::WHOLE { 120 } else { 60 };
        let brief = course_brief::consolidate_part(course, part, begun);
        let cut = self.step(course, tools::STEP_CONSOLIDATE, brief, (Some(steps), None))?;
        // Cut short the first time: taken again, told it was begun; a second time, it stands.
        if cut && !begun {
            return Ok(());
        }
        let Some(mut c) = self.load(&course.id) else { return Ok(()) };
        c.consolidate_done.push(part.to_string());
        c.consolidated = study_chunks::consolidate_parts().iter().all(|p| c.consolidate_done.iter().any(|d| d == p));
        self.save(&Course { part_begun: String::new(), ..c })
    }

    /// `distil(course)`: the guide written from the notes, a few chapters, then a few replays at a time, then whole.
    fn distil(self: &Arc<Self>, course: &Course) -> Result<(), Trouble> {
        self.close_browser();
        if let Some(part) = study_chunks::next_distil(course) {
            let key = format!("distil:{part}");
            let begun = course.part_begun == key;
            self.save(&Course { part_begun: key, ..course.clone() })?;
            let steps = if part == study_chunks::WHOLE { 120 } else { 80 };
            let brief = course_brief::distil_part(course, &part, begun);
            let cut = self.step(course, tools::STEP_DISTIL, brief, (Some(steps), None))?;
            if cut && !begun {
                return Ok(());
            }
            let Some(mut after) = self.load(&course.id) else { return Ok(()) };
            after.distil_done.push(part);
            if study_chunks::next_distil(&after).is_some() {
                return self.save(&Course { part_begun: String::new(), ..after });
            }
        }
        let Some(after) = self.load(&course.id) else { return Ok(()) };
        self.save(&Course {
            distilled: true,
            distil_depth: DEPTH,
            replays_distilled: after.replays.iter().any(|r| r.state == ChapterState::Noted),
            note: String::new(),
            distil_done: Vec::new(),
            part_begun: String::new(),
            ..after
        })
    }

    // ---- the end, and its review -----------------------------------------------------------------------------------------

    fn finish(&self, course: &Course) -> Result<(), Trouble> {
        self.close_browser();
        let done = Course { state: CourseState::Done, ..course.clone() };
        self.save(&done)?;
        self.line(study_queue::line(&done, &Next::Done));
        self.offer_review(&done)
    }

    /// `offerReview(course)`: what the study wrote into the guide and the playbook, put before the person once: its own writes as they were made,
    /// less what was taken back since.
    pub(super) fn offer_review(&self, course: &Course) -> Result<(), Trouble> {
        if course.reviewed || kotlin::is_blank(&course.deck_id) {
            return Ok(());
        }
        let path = ai_memory::path(MemoryKind::Guide, Some(&course.deck_id));
        let before = vec![(path.clone(), course.guide_before.clone())];
        // Either not to be read just now: offered at the next opening, never a review of what is not known.
        let (Ok(now), Ok(log)) = (self.known(&path), self.known(&wrote::path(&course.id))) else { return Ok(()) };
        let changes = match log {
            Some(log) => {
                let (log, deck) = (wrote::read(Some(&log)), course.deck_id.as_str());
                let played = playbook::path(deck);
                // One that does not read is not known to have changed since: what the study wrote in it is listed whole.
                let book = self.known(&played).ok().and_then(|text| playbook::read(text.as_deref(), deck));
                let wrote: Vec<MemoryChange> = log.iter().filter(|c| c.path == played).cloned().collect();
                let played = playbook_review::net(deck, &wrote, book.as_ref())?;
                net(&path, &log, now.as_deref()).into_iter().chain(played).collect()
            }
            None => memory_review::diff(&before, &[(path, now)]),
        };
        let offered = changes.is_empty() || {
            let mut review = held(&self.reviews);
            let free = review.is_none();
            if free {
                *review = Some(Review { before, changes });
            }
            free
        };
        // Marked shown only when it is on screen: one already waiting puts it off to the next opening.
        if offered {
            self.save(&Course { reviewed: true, ..course.clone() })?;
            self.remove(&wrote::path(&course.id));
        }
        self.show(|_| ());
        Ok(())
    }

    /// `heldOut(course, url)`: whether it is a replay held out for the exam of any course for this deck, found yet or not.
    pub(super) fn held_out(&self, course: &Course, url: &str) -> bool {
        db_replay::id(url).is_some() && reading::held_for(url, &self.deck_courses(course), &self.studied(course))
    }
}

/// `net(path, changes, now)`: a study's changes to a file as one: an entry it added and later removed is neither, and only
/// what still holds.
fn net(path: &str, changes: &[MemoryChange], now: Option<&str>) -> Option<MemoryChange> {
    let (mut added, mut removed): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let takes = |from: &mut Vec<String>, entry: &String| {
        let at = from.iter().position(|e| e == entry);
        at.map(|at| from.remove(at)).is_some()
    };
    let puts = |to: &mut Vec<String>, entry: &String| {
        if !to.contains(entry) {
            to.push(entry.clone());
        }
    };
    for c in changes.iter().filter(|c| c.path == path) {
        for e in &c.removed {
            if !takes(&mut added, e) {
                puts(&mut removed, e);
            }
        }
        for e in &c.added {
            if !takes(&mut removed, e) {
                puts(&mut added, e);
            }
        }
    }
    let there = now.map(|text| ai_memory::parse(text).entries).unwrap_or_default();
    added.retain(|e| there.contains(e));
    removed.retain(|e| !there.contains(e));
    let change = MemoryChange { path: path.to_string(), added, removed };
    (!change.is_empty()).then_some(change)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a study wrote of the guide, put before the person: each entry once, none that it took back itself or that is no more so.
    #[test]
    fn a_studys_changes_are_told_as_they_came_out() {
        let change = |path: &str, added: &[&str], removed: &[&str]| MemoryChange {
            path: path.into(),
            added: added.iter().map(|e| (*e).to_string()).collect(),
            removed: removed.iter().map(|e| (*e).to_string()).collect(),
        };
        let all = [
            change("g", &["Kept", "Taken back", "Gone since"], &["Old", "Put back"]),
            change("other", &["Another file's"], &[]),
            change("g", &["Put back"], &["Taken back"]),
            change("g", &["Kept"], &["Old", "There again"]),
        ];
        let now = "# The guide\n\n- Kept\n- Put back\n- There again\n";
        let told = net("g", &all, Some(now)).expect("a change");
        assert_eq!((told.added, told.removed), (vec!["Kept".to_string()], vec!["Old".to_string()]));
        assert!(net("g", &all[1..2], Some(now)).is_none());
    }
}
