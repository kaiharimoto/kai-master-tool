//! What Ai learned, before it is kept (`AiTuning.kt`'s snapshot and review, `ReviewDialog`): each memory file, skill and guide a
//! session of learning wrote, with the entries added and the ones gone. Keep leaves them; Undo puts back what was. However such
//! a session is left (Finish, a new conversation, another from the history, another begun), what it learned is put before
//! the person: nothing is learned behind their back.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use neue_core::ai::better::skill_versions::{self, Change};
use neue_core::ai::deck_learning;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_review::{self, MemoryChange};
use neue_core::ai::memory::persona;
use neue_core::ai::playbook::{playbook, playbook_review};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::guide_quoted::Quoted;
use neue_core::ai::report::book::{book_review, chapter_past, own_words};
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::ai::skills::skills;
use neue_core::ai::web::one_line;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_profile::DataRoot;

use super::answer::Sheet;
use super::cards::Names;
use super::context::form;
use super::memory::{self, on_disk, to_disk};
use super::state::AiState;
use super::{lessons, living, skill_files};
use crate::shell::{After, App, Dialog};
use crate::shootout::Shootouts;
use crate::study;
use crate::study::halt::held;
use crate::tools::{self, Caller, Host};
use crate::tray::guide_words;

const KEEP: &str = "ai:review:keep";
const UNDO_ALL: &str = "ai:review:undo-all";
const SAVE: &str = "ai:review:report";
/// What was left as the person wrote it, opened.
const SEE: &str = "ai:review:see";
const NOTES: &str = "ai:review:notes";
/// Over the person's own words that were replaced.
const REPLACED: &str = "Words of yours that it replaced";
/// One entry's own Undo: the change it is of, whether it was added, and its place among those.
const UNDO: &str = "ai:review:undo:";

/// Files as they stood, by their path in Ai's folder.
#[derive(Debug, Clone, Default)]
struct Stood {
    /// What each said; none for one that was not there.
    said: BTreeMap<String, Option<String>>,
    /// Those that could not be read then: what changed in them is not known, so it is never listed and never undone.
    unread: HashSet<String>,
}

impl Stood {
    fn pairs(&self, books: bool, but: &HashSet<String>) -> Vec<(String, Option<String>)> {
        let of = self.said.iter().filter(|(path, _)| is_book(path) == books && !but.contains(*path));
        of.map(|(path, text)| (path.clone(), text.clone())).collect()
    }

    fn of(&self, path: &str) -> Option<&str> {
        self.said.get(path)?.as_deref()
    }
}

/// A session that teaches Ai something: which conversation it is, and what Ai's files said as it began (`tuneBefore`).
#[derive(Debug, Default)]
pub(crate) struct Lesson {
    conversation: String,
    before: Stood,
    /// What it wrote in a deck's playbook, write by write (B1396): its review lists it, and Undo all takes it back.
    pub(crate) wrote: Vec<MemoryChange>,
    /// The siding plans it wrote, in words: they are the deck's own, so the review says them and Undo all leaves them.
    sided: Vec<String>,
    /// The questions of what it would have changed of the person's own words in a guide, each by its deck and its id.
    held: Vec<(String, String)>,
    /// What the person is told as it ends, once it used all of its room in the guide (`guideFilled`).
    pub(super) filled: Option<String>,
}

impl Lesson {
    pub(crate) fn sided(&mut self, plan: String) {
        if !self.sided.contains(&plan) {
            self.sided.push(plan);
        }
    }
}

/// `inLesson()`: what a tool wrote told to the lesson, where it was asked by the panel's own teaching run and not by a study, an
/// agent of a swarm or Claude at the desk beside it.
pub(crate) fn taught(app: &mut App, by: &Caller, tells: impl FnOnce(&mut Lesson)) {
    if by.study.is_some() || by.agent.is_some() || by.operator.is_some() || app.held::<AiState>().is_none() {
        return;
    }
    app.with(|ai: &mut AiState, _| ai.lesson.as_mut().map(tells));
}

/// What Ai would have changed of the person's own words waits for them: told at the lesson's end with the rest, and at once where none is under way.
pub(crate) fn held_back(app: &mut App, asked: Vec<(String, String)>) {
    let under_way = app.held::<AiState>().is_some_and(|ai| ai.lesson.is_some());
    if !under_way {
        return guide_words::note(app, asked);
    }
    app.with(|ai: &mut AiState, _| {
        let Some(lesson) = ai.lesson.as_mut() else { return };
        for one in asked {
            if !lesson.held.contains(&one) {
                lesson.held.push(one);
            }
        }
    });
}

/// `sidedWords(sided)`: what a run did to siding, for its review: a plan is kept with its deck, not in Ai's memory.
fn sided_words(sided: &[String]) -> String {
    format!(
        "It also wrote siding plans: {}. They are kept with the deck, on Siding: undoing its memory leaves them.",
        sided.join("; ")
    )
}

fn is_book(path: &str) -> bool {
    path.strip_suffix(".book.json").is_some()
}

/// Whether a file is undone an entry at a time (`entryWise`): never a skill, which is put back whole, nor the playbook's words,
/// which are drawn from its data.
fn entry_wise(path: &str) -> bool {
    !skills::is_path(path) && !path.starts_with("playbooks/")
}

/// `snapshot()`: every memory file, skill and guide as it stands now.
fn stands(app: &mut App) -> Stood {
    let Some(root) = app.folder.clone() else { return Stood::default() };
    let mut paths: HashSet<String> =
        [persona::FILE, MemoryKind::User.file(), MemoryKind::Agent.file()].into_iter().map(String::from).collect();
    let ending = |folder: &str, end: &str| -> Vec<String> {
        let names = root.list(&format!("ai/{folder}")).unwrap_or_default();
        let of = names.into_iter().filter(|name| name.strip_suffix(end).is_some());
        of.map(|name| format!("{folder}/{name}")).collect()
    };
    // A playbook in words is drawn from its data, and what a lesson writes in that is kept as it is written ([`Lesson::wrote`]).
    for (folder, end) in [("decks", ".md"), ("guides", ".md"), ("webs", ".md"), ("guides", ".book.json")] {
        paths.extend(ending(folder, end));
    }
    paths.extend(root.list("ai/skills").unwrap_or_default().into_iter().map(|name| format!("skills/{name}/SKILL.md")));
    // The deck's own notes and book, there or not: one that is not there yet is one Undo takes away again.
    paths.extend(tools::scope(app).map(|scope| scope.path()));
    let session = app.held::<AiState>().and_then(AiState::session).and_then(|s| s.deck_id.as_deref());
    paths.extend(app.builder.deck_id.as_deref().into_iter().chain(session).map(guide_book::path));
    // The rubric an interview writes is reviewed as a guide is.
    paths.extend(app.held::<Shootouts>().and_then(Shootouts::interviewed));
    let mut stood = Stood::default();
    for path in paths {
        match on_disk(&root, &path) {
            Ok(said) => _ = stood.said.insert(path, said),
            Err(_) => _ = stood.unread.insert(path),
        }
    }
    stood
}

/// A lesson begun: what `begins` starts is compared, at its end, with what Ai's files say now. `begins` gives the id of its
/// conversation, or none where nothing began.
pub(super) fn lesson(app: &mut App, begins: impl FnOnce(&mut AiState, &mut App) -> Option<String>) {
    let before = stands(app);
    app.with(|ai: &mut AiState, app| {
        ai.lesson = begins(ai, app).map(|conversation| Lesson {
            conversation,
            before,
            wrote: Vec::new(),
            sided: Vec::new(),
            held: Vec::new(),
            filled: None,
        });
    });
}

/// `settleTuning()`: a lesson whose conversation is no longer the one on screen is over, and what it learned is put before the
/// person. Whether it was.
pub(super) fn settle(app: &mut App) -> bool {
    let left = |ai: &AiState| {
        ai.lesson.as_ref().is_some_and(|of| ai.session().map(|s| s.id.as_str()) != Some(of.conversation.as_str()))
    };
    app.held::<AiState>().is_some_and(left) && over(app)
}

/// The lesson over, and what it learned offered. Whether there was anything.
pub(crate) fn over(app: &mut App) -> bool {
    ends(app, None)
}

/// The same with the `report` it filed, which is shown whether or not it learned anything.
pub(super) fn ends(app: &mut App, report: Option<SessionReport>) -> bool {
    let filled = lessons::let_go(app);
    let lesson = app.with(|ai: &mut AiState, _| ai.lesson.take());
    let begun = lesson.is_some();
    let Lesson { before, wrote, sided, held: kept_back, filled: told, .. } = lesson.unwrap_or_default();
    // The lesson was full, never the guide.
    if let Some(words) = filled.or(told) {
        app.note(words);
    }
    let mut changes = if begun { changed(&before, &stands(app)) } else { Vec::new() };
    match played(app, &wrote) {
        Ok(played) => changes.extend(played),
        Err(why) => app.note(why),
    }
    if changes.is_empty() && report.is_none() {
        if !sided.is_empty() {
            app.note(sided_words(&sided));
        }
        if !kept_back.is_empty() {
            guide_words::note(app, kept_back);
        }
        return false;
    }
    // One still before the person waits under this one: a study's is marked read by then, and its Undo is nowhere else (B732).
    let slot = app.with(|host: &mut Host, _| Arc::clone(&host.talk.review));
    let open = app.dialog_of::<Review>().map(Review::leaves);
    let under = open.or_else(|| held(&slot).take().map(Under::from));
    app.shut::<Review>();
    app.with(|ai: &mut AiState, _| ai.under.extend(under));
    let ended = report.map(|of| Filed::of(app, of));
    let next = Under { before, changes, filed: ended, shown: HashMap::new(), sided, held: kept_back };
    puts(app, slot, next);
    true
}

/// The playbook's part of a lesson's review: what it wrote in each, and still stands there.
fn played(app: &App, wrote: &[MemoryChange]) -> Result<Vec<MemoryChange>, String> {
    let paths: BTreeSet<&str> = wrote.iter().map(|change| change.path.as_str()).collect();
    let one = |path: &str| {
        let deck = deck_of(path);
        let its: Vec<MemoryChange> = wrote.iter().filter(|change| change.path == path).cloned().collect();
        let read = app.folder.as_ref().and_then(|root| on_disk(root, path).ok());
        let now = read.and_then(|text| playbook::read(text.as_deref(), deck));
        playbook_review::net(deck, &its, now.as_ref())
    };
    paths.into_iter().filter_map(|path| one(path).transpose()).collect()
}

/// The deck whose playbook is at `path`.
fn deck_of(path: &str) -> &str {
    path.strip_prefix("playbooks/").and_then(|name| name.strip_suffix(".json")).unwrap_or(path)
}

/// What a course's study wrote put before the person, once there is something and nothing else of Ai's is there already
/// (`offerCourseReview`); or, with none, the review the one just answered came over (`nextReview`). Whether it was.
pub(super) fn offered(app: &mut App) -> bool {
    let Some(slot) = app.held::<Host>().map(|host| Arc::clone(&host.talk.review)) else { return false };
    if !app.settings().ai.enabled || app.dialog_is::<Review>() {
        return false;
    }
    let waiting = held(&slot).clone().map(Under::from);
    let next = waiting.or_else(|| {
        let any = app.held::<AiState>().is_some_and(|ai| !ai.under.is_empty());
        any.then(|| app.with(|ai: &mut AiState, _| ai.under.pop())).flatten()
    });
    let any = next.is_some();
    if let Some(next) = next {
        puts(app, slot, next);
    }
    any
}

/// `forgetLearned()`: what teaching sessions learned, and what stood before them, let go with everything else: an Undo would write it
/// back (B1381).
pub(super) fn forgotten(app: &mut App) {
    lessons::let_go(app);
    app.with(|ai: &mut AiState, _| {
        ai.lesson = None;
        ai.under.clear();
    });
    app.shut::<Review>();
    app.with(|host: &mut Host, _| {
        host.talk.report = None;
        *held(&host.talk.review) = None;
    });
}

/// The deck called `id` is gone: its files go from every review, one of those alone with them, since its Undo would write them again
/// (`dropReviewsOf`).
pub(crate) fn deck_gone(app: &mut App, id: &str) {
    let its = deck_learning::paths(id, &[]);
    let of_it = |changes: &[MemoryChange]| changes.iter().any(|change| its.contains(&change.path));
    let left = |under: &mut Under| {
        let any = of_it(&under.changes);
        under.changes.retain(|change| !its.contains(&change.path));
        under.before.said.retain(|path, _| !its.contains(path));
        !any || !under.changes.is_empty()
    };
    if app.held::<AiState>().is_some() {
        app.with(|ai: &mut AiState, _| {
            ai.under.retain_mut(left);
            // A lesson not left yet would list them all as taken out by it.
            if let Some(lesson) = &mut ai.lesson {
                lesson.before.said.retain(|path, _| !its.contains(path));
                lesson.wrote.retain(|change| !its.contains(&change.path));
            }
        });
    }
    let slot = app.held::<Host>().map(|host| Arc::clone(&host.talk.review));
    if let Some(slot) = &slot {
        let waiting = held(slot).take().map(Under::from);
        if let Some(mut waiting) = waiting
            && left(&mut waiting)
        {
            let before = waiting.before.said.into_iter().collect();
            *held(slot) = Some(study::Review { before, changes: waiting.changes });
        }
    }
    // The one before the person is put there again without them.
    let open = app.dialog_of::<Review>().filter(|open| of_it(&open.changes)).map(Review::leaves);
    if let Some((mut open, slot)) = open.zip(slot) {
        let stays = left(&mut open);
        app.shut::<Review>();
        if stays {
            puts(app, slot, open);
        }
    }
}

fn puts(
    app: &mut App,
    slot: study::Reviews,
    Under { before, changes, filed, mut shown, sided, held: kept_back }: Under,
) {
    if let Some(root) = app.folder.clone() {
        for path in changes.iter().map(|change| &change.path).filter(|path| is_book(path)) {
            shown.entry(path.clone()).or_insert_with(|| on_disk(&root, path).ok().flatten());
        }
    }
    let said = before.said.iter().map(|(path, text)| (path.clone(), text.clone())).collect();
    *held(&slot) = Some(study::Review { before: said, changes: changes.clone() });
    let known = crate::library::names(app);
    let names = changes.iter().map(|change| (change.path.clone(), memory::called(app, &known, &change.path))).collect();
    let replaced = replaced(app, &before);
    app.open_dialog(Review {
        names,
        before,
        changes,
        filed,
        shown,
        sided,
        replaced,
        held: kept_back,
        _waits: Waits(slot),
    });
}

/// What the person had written themselves in the guides as they stood `before`, and somebody else's words stand for now: a line each, by the
/// chapter it was in.
fn replaced(app: &App, before: &Stood) -> Vec<String> {
    let Some(root) = app.folder.as_ref() else { return Vec::new() };
    let mut out = Vec::new();
    for (path, was) in &before.said {
        let Some(deck) = path.strip_prefix("guides/").and_then(|name| name.strip_suffix(".book.json")) else {
            continue;
        };
        let text = |path: &str| on_disk(root, path).ok().flatten();
        let Some(own) = own_words::read(text(&own_words::path(deck)).as_deref()) else { continue };
        let Some(was) = guide_book::read(was.as_deref()) else { continue };
        let now = guide_book::read(text(path).as_deref()).unwrap_or_else(|| GuideBook::new(""));
        let reads = Quoted::by(&now, &was.chapters);
        let quoted =
            |texts: &[String]| format!("\u{201c}{}\u{201d}", one_line::flat(&reads.said(&texts.join(" ")), 160));
        for gone in own.replaced(&was.with_ids(), &now.with_ids()) {
            let place = if gone.was.chapter.is_empty() { "The cover".to_string() } else { quoted(&[gone.was.chapter]) };
            let now =
                gone.now.map_or_else(|| "was taken out".to_string(), |now| format!("is now {}", quoted(&now.texts)));
            out.push(format!("{place}: {} {now}.", quoted(&gone.was.texts)));
        }
    }
    out
}

/// A review not yet answered (`ReviewUnder`): the files as they were, what changed, and the report over it.
#[derive(Debug, Default)]
pub(super) struct Under {
    before: Stood,
    changes: Vec<MemoryChange>,
    filed: Option<Filed>,
    shown: Shown,
    sided: Vec<String>,
    held: Vec<(String, String)>,
}

/// The books of a review as they stood when it was first put before the person: a chapter changed since is somebody's own.
type Shown = HashMap<String, Option<String>>;

impl From<study::Review> for Under {
    fn from(study::Review { before, changes }: study::Review) -> Self {
        let before = Stood { said: before.into_iter().collect(), unread: HashSet::new() };
        Self { before, changes, filed: None, shown: Shown::new(), sided: Vec::new(), held: Vec::new() }
    }
}

/// While a review is before the person no other takes its place; once it is gone the next may come.
struct Waits(study::Reviews);

impl Drop for Waits {
    fn drop(&mut self) {
        *held(&self.0) = None;
    }
}

/// What a chapter was in between, kept no longer once a review has put the chapter back: a later run would bring it back unasked.
/// Before the book, so that one that cannot be written leaves the review as it was.
fn unkept(
    root: &DataRoot,
    path: &str,
    was: Option<&str>,
    (now, back): (Option<&str>, Option<&str>),
) -> Result<(), String> {
    let Some(deck) = path.strip_prefix("guides/").and_then(|name| name.strip_suffix(".book.json")) else {
        return Ok(());
    };
    let earlier = chapter_past::path(deck);
    let Some(past) = on_disk(root, &earlier)?.and_then(|text| chapter_past::read(Some(&text))) else { return Ok(()) };
    let (was, now, back) = (guide_book::read(was), guide_book::read(now), guide_book::read(back));
    let gone = GuideBook::new("");
    let next =
        chapter_past::taken_back(&past, was.as_ref(), (now.as_ref().unwrap_or(&gone), back.as_ref().unwrap_or(&gone)));
    if next == past {
        return Ok(());
    }
    to_disk(root, &earlier, &chapter_past::write(&next).map_err(|why| why.what)?)
}

fn changed(before: &Stood, after: &Stood) -> Vec<MemoryChange> {
    let unread: HashSet<String> = before.unread.union(&after.unread).cloned().collect();
    let mut changes = memory_review::diff(&before.pairs(false, &unread), &after.pairs(false, &unread));
    let books: BTreeSet<String> =
        before.pairs(true, &unread).into_iter().chain(after.pairs(true, &unread)).map(|(path, _)| path).collect();
    for path in books {
        // A book is data, not entries: its change is told a chapter at a time, and undone so.
        if let Ok((added, removed)) = book_review::diff(before.of(&path), after.of(&path)) {
            changes.push(MemoryChange { path, added, removed });
        }
    }
    changes.retain(|change| !change.is_empty());
    changes
}

/// What the person wrote themselves in a file while a lesson runs, made on what it was before too (`notedByHand`): the review
/// lists Ai's changes alone, and Undo never takes the person's back.
pub(crate) fn by_hand(app: &mut App, path: &str, loaded: Option<&str>, text: &str) {
    app.with(|ai: &mut AiState, _| {
        let Some(lesson) = &mut ai.lesson else { return };
        let was = lesson.before.of(path);
        let is = if memory::is_entries(path) { memory::merged(loaded, was, text) } else { text.to_string() };
        lesson.before.said.insert(path.to_string(), Some(is));
    });
}

/// The report a lesson filed, and the deck's others with it.
#[derive(Debug)]
struct Filed {
    report: SessionReport,
    log: Vec<SessionReport>,
}

impl Filed {
    fn of(app: &App, report: SessionReport) -> Self {
        let log = app.folder.as_ref().and_then(|root| on_disk(root, &session_report::path(&report.deck_id)).ok());
        let log = session_report::read(log.flatten().as_deref());
        let log = if log.is_empty() { vec![report.clone()] } else { log };
        Self { report, log }
    }
}

/// The review.
struct Review {
    /// The report above what it learned (`EndReport`).
    filed: Option<Filed>,
    /// What the files listed are called.
    names: HashMap<String, String>,
    before: Stood,
    changes: Vec<MemoryChange>,
    shown: Shown,
    /// The siding plans written in the run under review, which no Undo of it takes back.
    sided: Vec<String>,
    /// The person's own words in a guide that something else stands for now.
    replaced: Vec<String>,
    /// The questions of what was left as the person wrote it.
    held: Vec<(String, String)>,
    _waits: Waits,
}

/// What `change` says of one memory file taken back, entry by entry.
pub(super) fn take_back(app: &mut App, change: &MemoryChange) -> Result<(), String> {
    let root = app.folder.clone().ok_or("there is no folder to keep it in")?;
    let now = on_disk(&root, &change.path)?;
    Review::put_back(app, &change.path, memory_review::revert(now.as_deref(), change).as_deref())
}

impl Review {
    /// What is left of it to answer, for when it is before the person again.
    fn leaves(&mut self) -> Under {
        let changes = std::mem::take(&mut self.changes);
        let shown = std::mem::take(&mut self.shown);
        let sided = std::mem::take(&mut self.sided);
        let held = std::mem::take(&mut self.held);
        Under { before: std::mem::take(&mut self.before), changes, filed: self.filed.take(), shown, sided, held }
    }

    fn called<'a>(&'a self, path: &'a str) -> &'a str {
        self.names.get(path).map_or(path, String::as_str)
    }

    /// `text` put in the place of the file at `path`; none is no file.
    fn put_back(app: &mut App, path: &str, text: Option<&str>) -> Result<(), String> {
        let Some(root) = app.folder.clone() else { return Err("there is no folder to keep it in".into()) };
        if let Some(name) = skill_files::named(path) {
            let (by, how) = (skill_versions::PERSON, skill_versions::BACK);
            let at = crate::library::now();
            return skill_files::change(&root, name, &Change { at, by, how, text, ..Change::default() });
        }
        match text {
            Some(text) => to_disk(&root, path, text)?,
            None if on_disk(&root, path)?.is_none() => {}
            None => root.remove_file(&memory::place(path)).map_err(|why| why.to_string())?,
        }
        if is_book(path) {
            crate::reader::shelf::changed(app);
        } else if path.starts_with(memory::OUT) {
            app.with(|s: &mut Shootouts, app| s.rubric_changed(app));
        }
        Ok(())
    }

    /// What `change` says of one file taken back, and whatever anyone else wrote there meanwhile left: what of it stays for that.
    fn undo(&self, app: &mut App, change: &MemoryChange) -> Result<MemoryChange, String> {
        if playbook_review::is_path(&change.path) {
            return Self::unplayed(app, change);
        }
        if is_book(&change.path) {
            // Read and written with no other writer at it.
            let books = app.books.clone();
            return books.with(|| self.undone(app, change));
        }
        self.undone(app, change)
    }

    /// The playbook without what the run under review wrote in it (`playbookBack`); an entry changed since is somebody's own, and
    /// left.
    fn unplayed(app: &mut App, change: &MemoryChange) -> Result<MemoryChange, String> {
        let root = app.folder.clone().ok_or("there is no folder to keep it in")?;
        let text = on_disk(&root, &change.path)?;
        let now = playbook::read(text.as_deref(), deck_of(&change.path)).ok_or(crate::playbooks::UNREADABLE)?;
        let back = playbook_review::revert(&now, change, crate::library::now());
        if back.book != now {
            crate::playbooks::save(app, &back.book)?;
        }
        let left = back.left.into_iter().map(|play| play.title).collect();
        Ok(MemoryChange { path: change.path.clone(), added: left, removed: Vec::new() })
    }

    fn undone(&self, app: &mut App, change: &MemoryChange) -> Result<MemoryChange, String> {
        let mut stays = MemoryChange { path: change.path.clone(), added: Vec::new(), removed: Vec::new() };
        let root = app.folder.clone().ok_or("there is no folder to keep it in")?;
        let path = change.path.as_str();
        let now = on_disk(&root, path)?;
        let text = if is_book(path) {
            let each = change.added.iter().map(|e| (e, true)).chain(change.removed.iter().map(|e| (e, false)));
            let shown = self.shown.get(path).map(Option::as_deref);
            let (was, mut text) = (self.before.of(path), now.clone());
            for (entry, added) in each {
                let since = shown.map(|shown| book_review::gone_on([was, shown, now.as_deref()], (entry, added)));
                if since.transpose().map_err(|why| why.what)? == Some(true) {
                    if added { &mut stays.added } else { &mut stays.removed }.push(entry.clone());
                    continue;
                }
                text = book_review::revert(was, text.as_deref(), entry, added).map_err(|why| why.what)?;
            }
            text
        } else if skills::is_path(path) {
            self.before.of(path).map(String::from)
        } else {
            memory_review::revert(now.as_deref(), change)
        };
        if text != now && is_book(path) {
            unkept(&root, path, self.before.of(path), (now.as_deref(), text.as_deref()))?;
        }
        if text != now || !is_book(path) {
            Self::put_back(app, path, text.as_deref())?;
        }
        Ok(stays)
    }

    /// What stays of the guide because it was changed since the review was made, said.
    fn left(app: &mut App, stays: &MemoryChange) {
        let what: Vec<String> =
            stays.added.iter().chain(&stays.removed).map(|entry| format!("\u{201c}{entry}\u{201d}")).collect();
        if !what.is_empty() {
            let was = if what.len() == 1 { "was" } else { "were" };
            let (of, it) = if playbook_review::is_path(&stays.path) {
                ("playbook", if what.len() == 1 { "it" } else { "them" })
            } else {
                ("guide", "it")
            };
            app.note(format!("{} {was} changed since, and left as the {of} has {it} now.", what.join(", ")));
        }
    }

    /// One entry put back (`undoEntry`), and listed no longer.
    fn undo_one(&mut self, app: &mut App, name: &str) {
        let mut at = name.split(':').map(str::parse::<usize>);
        let (Some(Ok(of)), Some(Ok(added)), Some(Ok(entry))) = (at.next(), at.next(), at.next()) else { return };
        let Some(change) = self.changes.get(of).filter(|change| entry_wise(&change.path)) else { return };
        let list = if added == 1 { &change.added } else { &change.removed };
        let Some(entry) = list.get(entry).cloned() else { return };
        let mut one = MemoryChange { path: change.path.clone(), added: Vec::new(), removed: Vec::new() };
        if added == 1 {
            one.added.push(entry.clone());
        } else {
            one.removed.push(entry.clone());
        }
        match self.undo(app, &one) {
            Ok(stays) => Self::left(app, &stays),
            Err(why) => return app.note_lasting(format!("{} was not put back: {why}", self.called(&one.path)), 10_000),
        }
        let change = &mut self.changes[of];
        let list = if added == 1 { &mut change.added } else { &mut change.removed };
        list.retain(|e| *e != entry);
        self.changes.retain(|change| !change.is_empty());
    }

    /// Everything put back; what could not be stays, to be undone again.
    fn undo_all(&mut self, app: &mut App) {
        let mut left = Vec::new();
        for change in std::mem::take(&mut self.changes) {
            match self.undo(app, &change) {
                Ok(stays) => Self::left(app, &stays),
                Err(why) => {
                    app.note_lasting(format!("{} was not put back: {why}", self.called(&change.path)), 10_000);
                    left.push(change);
                }
            }
        }
        self.changes = left;
    }

    /// `EndReport`: what the lesson came to, its scores beside the last ones, and what can be done with it.
    fn report(kit: &Kit, app: &App, filed: &Filed) -> Node {
        let Filed { report, log } = filed;
        let mut parts = Vec::new();
        if !kotlin::is_blank(&report.summary) {
            let names = Names::default();
            let sheet = Sheet {
                kit,
                pool: &app.builder.cards,
                names: &names,
                faces: &app.faces,
                corner: &|card| app.builder.listed(card),
                phone: app.builder.form.phone(),
                pictured: false,
            };
            parts.push(sheet.marked(&report.summary, false));
        }
        parts.push(living::scores_row(kit, app.builder.form.phone(), report, log));
        if !kotlin::is_blank(&report.why) {
            parts.push(kit.words(&report.why, false, false));
        }
        let save = kit.action("Save the report as a PDF", ActionStyle::default()).pressing(Press::new(SAVE));
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let notes = kit.action("Teaching notes", opens).pressing(Press::new(NOTES));
        parts.push(Node::flow_plain(kit.px(8.0), 0, vec![save, notes]).outside(vec![kit.flush_start()]));
        form(kit, parts)
    }

    fn change(&self, kit: &Kit, of: usize, change: &MemoryChange) -> Node {
        let one = entry_wise(&change.path);
        let plays = playbook_review::is_path(&change.path);
        let mut parts = vec![kit.label(self.called(&change.path), false)];
        let each = |entries: &[String], added: bool| -> Vec<Node> {
            let line = |(at, entry): (usize, &String)| {
                let mark = if added { "+" } else { "\u{2212}" };
                let words = if plays { playbook_review::line(entry) } else { entry.clone() };
                let mut row =
                    vec![kit.words(mark, false, !added), kit.words(&words, false, !added).weighted(1.0, true)];
                if one {
                    let press = Press::new(format!("{UNDO}{of}:{}:{at}", u8::from(added)));
                    row.push(kit.action("Undo", ActionStyle::default()).pressing(press));
                }
                Node::row(kit.px(8.0), Bias::START, row).with(Modifier::FillMaxWidth)
            };
            entries.iter().enumerate().map(line).collect()
        };
        parts.extend(each(&change.added, true));
        parts.extend(each(&change.removed, false));
        Node::column(0, Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}

impl Dialog for Review {
    fn title(&self, app: &App) -> String {
        match &self.filed {
            Some(Filed { report, .. }) => format!("Fine Tuning \u{b7} {}", report.deck_name),
            None => format!("What {} learned", app.assistant()),
        }
    }

    fn describes(&self, app: &App) -> Option<String> {
        let n = memory_review::count(&self.changes);
        let s = if n == 1 { "" } else { "s" };
        Some(match self.filed.as_ref().map(|filed| session_report::mode_words(&filed.report.mode)) {
            Some(mode) if n > 0 => {
                let ai = app.assistant();
                format!("{mode}. The report, then {n} change{s} to {ai}'s memory to keep or undo.")
            }
            Some(mode) => format!("{mode}: the session's report."),
            None => format!("{n} change{s} to its memory. Keep them, or put its memory back as it was."),
        })
    }

    fn width(&self) -> f32 {
        if self.filed.is_some() { 720.0 } else { 560.0 }
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let mut parts: Vec<Node> = self.filed.iter().map(|filed| Review::report(kit, app, filed)).collect();
        if !parts.is_empty() && !self.changes.is_empty() {
            parts.push(Node::space());
        }
        if !self.held.is_empty() {
            let see = ActionStyle { opens: true, ..ActionStyle::default() };
            let see = kit.action("See them", see).pressing(Press::new(SEE)).outside(vec![kit.flush_start()]);
            let said = kit.words(&guide_words::left(app, &self.held), false, false);
            parts.push(Node::column(0, Bias::START, vec![said, see]).with(Modifier::FillMaxWidth));
        }
        // Before everything else: no other change here takes something the person made.
        if !self.replaced.is_empty() {
            let mut own = vec![kit.label(REPLACED, false)];
            own.extend(self.replaced.iter().map(|line| kit.words(line, false, false)));
            own.push(kit.words("Undo the chapter below to have them back.", false, true));
            parts.push(Node::column(0, Bias::START, own).with(Modifier::FillMaxWidth));
        }
        parts.extend(self.changes.iter().enumerate().map(|(of, change)| self.change(kit, of, change)));
        if !self.sided.is_empty() {
            parts.push(kit.words(&sided_words(&self.sided), false, true));
        }
        Some(form(kit, parts))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        if self.changes.is_empty() {
            return vec![kit.action("Done", primary).pressing(Press::new(KEEP))];
        }
        vec![
            kit.action("Undo all", ActionStyle::default()).pressing(Press::new(UNDO_ALL)),
            kit.action("Keep", primary).pressing(Press::new(KEEP)),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        match name {
            KEEP => return After::Closes,
            SEE => {
                let held = self.held.clone();
                guide_words::see(app, &held);
                return After::Stays;
            }
            UNDO_ALL => self.undo_all(app),
            SAVE | NOTES => {
                let Some(Filed { report, .. }) = &self.filed else { return After::Stays };
                if name == SAVE {
                    living::deliver_report(app, report);
                } else {
                    super::hands::open_notes(app, Some(&report.deck_id));
                }
            }
            _ => {
                if let Some(one) = name.strip_prefix(UNDO) {
                    self.undo_one(app, one);
                }
            }
        }
        self.replaced = replaced(app, &self.before);
        if self.changes.is_empty() && self.filed.is_none() { After::Closes } else { After::Stays }
    }
}
