//! What Ai learned, before it is kept (`AiTuning.kt`'s snapshot and review, `ReviewDialog`): each memory file, skill and guide a
//! session of learning wrote, with the entries added and the ones gone. Keep leaves them; Undo puts back what was. However such
//! a session is left (Finish, a new conversation, another from the history, another begun), what it learned is put before
//! the person: nothing is learned behind their back.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use neue_core::ai::better::skill_versions::{self, Change};
use neue_core::ai::chat::{MODE_PROFILE, MODE_REFACTOR, MODE_RUBRIC, MODE_SEMINAR, MODE_TUNE, MODE_WRITE};
use neue_core::ai::deck_learning;
use neue_core::ai::memory::ai_memory::MemoryKind;
use neue_core::ai::memory::memory_review::{self, MemoryChange};
use neue_core::ai::memory::persona;
use neue_core::ai::playbook::{playbook, playbook_review};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::report::book::{book_review, chapter_past};
use neue_core::ai::report::session_report::{self, SessionReport};
use neue_core::ai::skills::skills;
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
use super::{left, lessons, living, skill_files};
use crate::shell::{After, App, Dialog};
use crate::shootout::Shootouts;
use crate::study;
use crate::study::halt::held;
use crate::tools::{self, Caller, Host};

const KEEP: &str = "ai:review:keep";
const UNDO_ALL: &str = "ai:review:undo-all";
const SAVE: &str = "ai:review:report";
const NOTES: &str = "ai:review:notes";
/// One entry's own Undo: the change it is of, whether it was added, and its place among those.
const UNDO: &str = "ai:review:undo:";

/// Files as they stood, by their path in Ai's folder.
#[derive(Debug, Clone, Default)]
pub(super) struct Stood {
    /// What each said; none for one that was not there.
    pub(super) said: BTreeMap<String, Option<String>>,
    /// Those that could not be read then: what changed in them is not known, so it is never listed and never undone.
    pub(super) unread: HashSet<String>,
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
    pub(super) conversation: String,
    /// What kind it is, the deck it is about by its name, and when it began: for the person, where it is asked about another day.
    pub(super) mode: String,
    pub(super) deck: String,
    pub(super) at: i64,
    /// What the files said but for what it did itself: as it found them, and with what anybody else wrote there meanwhile.
    pub(super) before: Stood,
    /// What it wrote in a deck's playbook, write by write (B1396): its review lists it, and Undo all takes it back.
    pub(crate) wrote: Vec<MemoryChange>,
    /// The siding plans it wrote, in words: they are the deck's own, so the review says them and Undo all leaves them.
    pub(super) sided: Vec<String>,
    /// What the person is told as it ends, once it used all of its room in the guide (`guideFilled`).
    pub(super) filled: Option<String>,
    /// What the files it changed said after it last did anything. What they say otherwise is somebody's own.
    pub(super) after: BTreeMap<String, Option<String>>,
    /// Of one the app was closed in: how many of its changes the person has taken back, and whether this run of the app has asked.
    pub(super) undone: usize,
    pub(super) asked: bool,
    /// Whether it was over, and only its review stood open still.
    pub(super) over: bool,
}

impl Lesson {
    /// Somebody else turned the file at `path` from what it said, `left`, into `now`: the same is laid over what it said but for the lesson.
    fn turned(&mut self, path: &str, left: Option<&str>, now: Option<String>) {
        let was = self.before.said.get(path).and_then(Option::as_deref);
        let is = match &now {
            // The lesson has nothing of its own in it.
            _ if was == left => now,
            Some(text) if memory::is_entries(path) => Some(memory::merged(left, was, text)),
            Some(_) if is_book(path) => turned(was, left, now.as_deref()),
            // Written by nobody else but as a whole: what the lesson did in it before is no more its own.
            _ => now,
        };
        self.before.said.insert(path.to_string(), is);
    }

    pub(crate) fn sided(&mut self, plan: String) {
        if !self.sided.contains(&plan) {
            self.sided.push(plan);
        }
    }
}

/// `inLesson()`: what a tool wrote told to the lesson under way, where it was the lesson that asked for it.
pub(crate) fn taught(app: &mut App, by: &Caller, tells: impl FnOnce(&mut Lesson)) {
    if !of_lesson(app, by) {
        return;
    }
    app.with(|ai: &mut AiState, _| {
        if let Some(lesson) = &mut ai.lesson {
            tells(lesson);
            ai.lessons_unkept = true;
        }
    });
}

/// Whether it is the lesson under way that `by` calls for: not a study, an agent of a swarm, Claude at the desk, a conversation read
/// back or another that runs beside it.
fn of_lesson(app: &App, by: &Caller) -> bool {
    if by.study.is_some() || by.agent.is_some() || by.operator.is_some() || by.read_back.is_some() {
        return false;
    }
    let lesson = app.held::<AiState>().and_then(|ai| ai.lesson.as_ref());
    lesson.is_some_and(|lesson| by.of.as_ref().is_none_or(|of| *of == lesson.conversation))
}

/// A tool is about to work for the lesson: whatever its files say otherwise than it left them was written by somebody else, by the
/// person, a sync, another of Ai's or the app itself, and is none of what it learned.
pub(crate) fn works(app: &mut App, by: &Caller) {
    if !of_lesson(app, by) {
        return;
    }
    let meanwhile = app.meanwhile.clone();
    let mut came = meanwhile.hold();
    let now = stands(app);
    // Seen in the files themselves.
    came.iter_mut().for_each(Vec::clear);
    app.with(|ai: &mut AiState, _| {
        let Some(lesson) = &mut ai.lesson else { return };
        for (path, said) in now.said {
            let left = lesson.after.get(&path).or_else(|| lesson.before.said.get(&path)).cloned();
            match left {
                Some(left) if left == said => continue,
                Some(left) => lesson.turned(&path, left.as_deref(), said.clone()),
                None => _ = lesson.before.said.insert(path.clone(), said.clone()),
            }
            if let Some(after) = lesson.after.get_mut(&path) {
                *after = said;
            }
        }
    });
}

/// The book `was` with each chapter that somebody turned from what it was `left` as into what it is `now`.
fn turned(was: Option<&str>, left: Option<&str>, now: Option<&str>) -> Option<String> {
    // What does not read is nobody's to tell apart.
    let Ok(others) = book_review::changes(now, left) else { return now.map(String::from) };
    let mut out = was.map(String::from);
    for other in others {
        let Ok(mine) = book_review::changes(now, out.as_deref()) else { return now.map(String::from) };
        // One of the lesson's own as well is somebody's now.
        let same = |c: &&book_review::Change| {
            if other.chapter.is_some() {
                c.chapter == other.chapter
            } else {
                c.chapter.is_none() && c.entry == other.entry
            }
        };
        let Some(one) = mine.iter().find(same) else { continue };
        match book_review::revert(now, out.as_deref(), &one.entry, one.added) {
            Ok(next) => out = next,
            Err(_) => return now.map(String::from),
        }
    }
    out
}

/// It has worked: what the lesson had it write is on the disk as its own, before anything else is done.
pub(crate) fn worked(app: &mut App, by: &Caller) {
    if !of_lesson(app, by) {
        return;
    }
    let meanwhile = app.meanwhile.clone();
    let mut came = meanwhile.hold();
    let now = stands(app);
    let came = came.as_mut().map(std::mem::take).unwrap_or_default();
    app.with(|ai: &mut AiState, _| {
        if let Some(lesson) = &mut ai.lesson {
            // What a sync put there while the tool waited is none of what it wrote.
            for one in came {
                let path =
                    one.at.strip_prefix("ai/").map_or_else(|| format!("{}{}", memory::OUT, one.at), String::from);
                if now.said.contains_key(&path) {
                    lesson.turned(&path, one.was.as_deref(), one.now);
                }
            }
            let another = |(path, said): &(String, Option<String>)| lesson.before.said.get(path) != Some(said);
            let after = now.said.into_iter().filter(another).collect();
            ai.lessons_unkept |= after != lesson.after;
            lesson.after = after;
        }
    });
    keeps(app);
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
    let meanwhile = app.meanwhile.clone();
    let before = {
        let mut listens = meanwhile.hold();
        *listens = Some(Vec::new());
        stands(app)
    };
    app.with(|ai: &mut AiState, app| {
        let conversation = begins(ai, app);
        let its = ai.session().map(|s| (s.mode.clone(), s.deck_name.clone().unwrap_or_default(), s.created_at));
        let (mode, deck, at) = its.unwrap_or_default();
        ai.lesson =
            conversation.map(|conversation| Lesson { conversation, mode, deck, at, before, ..Lesson::default() });
        ai.lessons_unkept = true;
        // None began, and nobody would let go of what a sync brings from here on.
        if ai.lesson.is_none() {
            *meanwhile.hold() = None;
        }
    });
}

/// `settleTuning()`: a lesson whose conversation is no longer the one on screen is over, and what it learned is put before the
/// person. Whether it was.
pub(super) fn settle(app: &mut App) -> bool {
    let left = |ai: &AiState| {
        ai.lesson.as_ref().is_some_and(|of| ai.session().map(|s| s.id.as_str()) != Some(of.conversation.as_str()))
    };
    let offered = app.held::<AiState>().is_some_and(left) && over(app);
    let late = asks_late(app);
    keeps(app);
    offered || late
}

/// One that an app before this one was closed in, put before the person, once in a run of the app: what it wrote itself, and nobody has
/// changed since. It waits while Ai is off and while another review is there. Whether there was one.
fn asks_late(app: &mut App) -> bool {
    let waits = |ai: &AiState| ai.late.iter().any(|lesson| !lesson.asked);
    if !app.held::<AiState>().is_some_and(waits) || !app.settings().ai.enabled || app.dialog_is::<Review>() {
        return false;
    }
    let slot = app.with(|host: &mut Host, _| Arc::clone(&host.talk.review));
    if held(&slot).is_some() {
        return false;
    }
    app.with(|ai: &mut AiState, app| {
        let Some(at) = ai.late.iter().position(|lesson| !lesson.asked) else { return false };
        let lesson = &mut ai.late[at];
        lesson.asked = true;
        // A playbook that does not read now is asked about another day, and so is the lesson whole.
        let Ok((own, changes)) = learned(app, lesson) else { return false };
        if changes.is_empty() {
            ai.late.remove(at);
            ai.lessons_unkept = true;
            return false;
        }
        let count = memory_review::count;
        let stays = own.saturating_sub(count(&changes) + lesson.undone);
        let late = Late { conversation: lesson.conversation.clone(), again: Some((from_words(app, lesson), stays)) };
        let (before, sided, shown) = (lesson.before.clone(), lesson.sided.clone(), books(lesson));
        puts(app, slot, Under { before, changes, filed: None, shown, sided, late: Some(late) });
        true
    })
}

/// Which lesson it was, for the person who meets it another day.
fn from_words(app: &App, lesson: &Lesson) -> String {
    let (ai, when) = (app.assistant(), crate::library::written_moment(lesson.at, app.zone));
    let deck = if kotlin::is_blank(&lesson.deck) { "a deck" } else { &format!("\u{201c}{}\u{201d}", lesson.deck) };
    let what = match lesson.mode.as_str() {
        MODE_SEMINAR => "your seminar lesson of".to_string(),
        MODE_TUNE => format!("your Fine Tuning of {deck} on"),
        MODE_PROFILE => "your Learn About You of".to_string(),
        MODE_RUBRIC => "your Shootout interview of".to_string(),
        MODE_REFACTOR | MODE_WRITE => format!("{ai}\u{2019}s work on the guide of {deck} on"),
        _ => format!("{ai}\u{2019}s own study of {deck} on"),
    };
    let closed = if lesson.over { "" } else { ", which Neue was closed in" };
    format!("From {what} {when}{closed}.")
}

/// The lessons are on the disk as they are now: the one under way, and those not answered for.
fn keeps(app: &mut App) {
    if !app.held::<AiState>().is_some_and(|ai| ai.lessons_unkept) {
        return;
    }
    let Some(root) = app.folder.clone() else { return };
    let why = app.with(|ai: &mut AiState, _| {
        // Asked once for each thing it does: a disk that refuses is not asked at every look.
        ai.lessons_unkept = false;
        left::keep(&root, ai.late.iter().chain(&ai.lesson)).err()
    });
    if let Some(why) = why {
        app.note(format!("This lesson could not be written down, and is not reviewed if the app closes in it: {why}"));
    }
}

/// The person has answered for a lesson: it is asked about no more.
fn answered(app: &mut App, late: &Late) {
    app.with(|ai: &mut AiState, _| {
        ai.late.retain(|lesson| lesson.conversation != late.conversation);
        ai.lessons_unkept = true;
    });
    keeps(app);
}

/// The lesson over, and what it learned offered. Whether there was anything.
pub(crate) fn over(app: &mut App) -> bool {
    ends(app, None)
}

/// The same with the `report` it filed, which is shown whether or not it learned anything.
pub(super) fn ends(app: &mut App, report: Option<SessionReport>) -> bool {
    let filled = lessons::let_go(app);
    let lesson = app.with(|ai: &mut AiState, _| ai.lesson.take());
    *app.meanwhile.hold() = None;
    let begun = lesson.is_some();
    let lesson = lesson.unwrap_or_default();
    app.with(|ai: &mut AiState, _| ai.lessons_unkept |= begun);
    let (sided, told) = (lesson.sided.clone(), lesson.filled.clone());
    // The lesson was full, never the guide.
    if let Some(words) = filled.or(told) {
        app.note(words);
    }
    let changes = match learned(app, &lesson) {
        Ok((_, changes)) => changes,
        Err(why) => {
            app.note(why);
            Vec::new()
        }
    };
    if changes.is_empty() && report.is_none() {
        if !sided.is_empty() {
            app.note(sided_words(&sided));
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
    let late = (begun && !changes.is_empty()).then(|| Late { conversation: lesson.conversation.clone(), again: None });
    let (before, shown) = (lesson.before.clone(), books(&lesson));
    let next = Under { before, changes, filed: ended, shown, sided, late };
    if next.late.is_some() {
        // An app that is closed before they have answered asks again.
        app.with(|ai: &mut AiState, _| ai.late.push(Lesson { asked: true, over: true, ..lesson }));
    }
    puts(app, slot, next);
    keeps(app);
    true
}

/// What a lesson wrote, how many changes in all, and those that stand as it made them: what anybody else wrote there is none of them, and
/// what is otherwise since is somebody's own.
fn learned(app: &mut App, lesson: &Lesson) -> Result<(usize, Vec<MemoryChange>), String> {
    let now = stands(app);
    let own = its_own(&lesson.before, &lesson.after);
    let wrote = played(None, &lesson.wrote)?;
    let count = memory_review::count(&own) + memory_review::count(&wrote);
    let mut changes = still(&own, &now, &lesson.after, changed(&lesson.before, &now));
    changes.extend(played(Some(app), &lesson.wrote)?);
    Ok((count, changes))
}

/// The reader's books as a lesson left them: a chapter that is otherwise by now is somebody's own.
fn books(lesson: &Lesson) -> Shown {
    lesson.after.iter().filter(|(path, _)| is_book(path)).map(|(path, said)| (path.clone(), said.clone())).collect()
}

/// What a lesson did itself: it found its files as `before`, and left them as `after`.
fn its_own(before: &Stood, after: &BTreeMap<String, Option<String>>) -> Vec<MemoryChange> {
    let mut left = before.clone();
    left.said.extend(after.clone());
    changed(before, &left)
}

/// Of `all` that is another thing `now` than before the lesson, what it did itself (`own`): what is otherwise than it left it is
/// somebody's own since.
fn still(
    own: &[MemoryChange],
    now: &Stood,
    after: &BTreeMap<String, Option<String>>,
    all: Vec<MemoryChange>,
) -> Vec<MemoryChange> {
    let of = |mut change: MemoryChange| {
        let its = own.iter().find(|its| its.path == change.path)?;
        // A skill is put back whole.
        if skills::is_path(&change.path) && now.said.get(&change.path) != after.get(&change.path) {
            return None;
        }
        change.added.retain(|entry| its.added.contains(entry));
        change.removed.retain(|entry| its.removed.contains(entry));
        (!change.is_empty()).then_some(change)
    };
    all.into_iter().filter_map(of).collect()
}

/// The playbook's part of a lesson's review: what it wrote in each, and, in the folder of `app`, still stands there.
fn played(app: Option<&App>, wrote: &[MemoryChange]) -> Result<Vec<MemoryChange>, String> {
    let paths: BTreeSet<&str> = wrote.iter().map(|change| change.path.as_str()).collect();
    let one = |path: &str| {
        let deck = deck_of(path);
        let its: Vec<MemoryChange> = wrote.iter().filter(|change| change.path == path).cloned().collect();
        let read = app.and_then(|app| app.folder.as_ref()).and_then(|root| on_disk(root, path).ok());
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
    app.with(|ai: &mut AiState, app| {
        ai.lesson = None;
        *app.meanwhile.hold() = None;
        (ai.late, ai.lessons_unkept) = (Vec::new(), true);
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
                lesson.after.retain(|path, _| !its.contains(path));
                lesson.wrote.retain(|change| !its.contains(&change.path));
            }
            for late in &mut ai.late {
                late.after.retain(|path, _| !its.contains(path));
                late.wrote.retain(|change| !its.contains(&change.path));
            }
            ai.lessons_unkept = true;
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

fn puts(app: &mut App, slot: study::Reviews, Under { before, changes, filed, mut shown, sided, late }: Under) {
    if let Some(root) = app.folder.clone() {
        for path in changes.iter().map(|change| &change.path).filter(|path| is_book(path)) {
            shown.entry(path.clone()).or_insert_with(|| on_disk(&root, path).ok().flatten());
        }
    }
    let said = before.said.iter().map(|(path, text)| (path.clone(), text.clone())).collect();
    *held(&slot) = Some(study::Review { before: said, changes: changes.clone() });
    let known = crate::library::names(app);
    let names = changes.iter().map(|change| (change.path.clone(), memory::called(app, &known, &change.path))).collect();
    app.open_dialog(Review { names, before, changes, filed, shown, sided, late, _waits: Waits(slot) });
}

/// A review not yet answered (`ReviewUnder`): the files as they were, what changed, and the report over it.
#[derive(Debug, Default)]
pub(super) struct Under {
    before: Stood,
    changes: Vec<MemoryChange>,
    filed: Option<Filed>,
    shown: Shown,
    sided: Vec<String>,
    late: Option<Late>,
}

/// The lesson a review is of, which is on the disk until the person has answered.
#[derive(Debug, Clone)]
struct Late {
    conversation: String,
    /// Of one from before this start: which it was, and how many of its changes somebody has changed since, which stay as they are. Put
    /// away, such a one is not answered, and is asked about at the next start.
    again: Option<(String, usize)>,
}

/// The books of a review as they stood when it was first put before the person: a chapter changed since is somebody's own.
type Shown = HashMap<String, Option<String>>;

impl From<study::Review> for Under {
    fn from(study::Review { before, changes }: study::Review) -> Self {
        let before = Stood { said: before.into_iter().collect(), unread: HashSet::new() };
        Self { before, changes, filed: None, shown: Shown::new(), sided: Vec::new(), late: None }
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
    late: Option<Late>,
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
        Under {
            before: std::mem::take(&mut self.before),
            changes,
            filed: self.filed.take(),
            shown,
            sided,
            late: self.late.take(),
        }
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
            Ok(stays) => {
                Self::left(app, &stays);
                self.counts_undone(app, &one);
            }
            Err(why) => return app.note_lasting(format!("{} was not put back: {why}", self.called(&one.path)), 10_000),
        }
        let change = &mut self.changes[of];
        let list = if added == 1 { &mut change.added } else { &mut change.removed };
        list.retain(|e| *e != entry);
        self.changes.retain(|change| !change.is_empty());
    }

    /// So many of the lesson's changes are taken back, and not changed by somebody since.
    fn counts_undone(&self, app: &mut App, back: &MemoryChange) {
        let Some(late) = &self.late else { return };
        app.with(|ai: &mut AiState, _| {
            let its = ai.late.iter_mut().filter(|lesson| lesson.conversation == late.conversation);
            for lesson in its {
                let own = its_own(&lesson.before, &lesson.after).into_iter().chain(lesson.wrote.clone());
                let own: Vec<MemoryChange> = own.filter(|own| own.path == back.path).collect();
                let did =
                    |entry: &&String| own.iter().any(|own| own.added.contains(entry) || own.removed.contains(entry));
                // What somebody else wrote while it went on was listed with it, and is none of its own.
                lesson.undone += back.added.iter().chain(&back.removed).filter(did).count();
            }
            ai.lessons_unkept = true;
        });
        keeps(app);
    }

    /// Everything put back; what could not be stays, to be undone again.
    fn undo_all(&mut self, app: &mut App) {
        let mut left = Vec::new();
        for change in std::mem::take(&mut self.changes) {
            match self.undo(app, &change) {
                Ok(stays) => {
                    Self::left(app, &stays);
                    self.counts_undone(app, &change);
                }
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
        if let Some((from, stays)) = self.late.as_ref().and_then(|late| late.again.as_ref()) {
            let back = match stays {
                0 => "Keep them, or put its memory back as it was.".to_string(),
                1 => "Keep them, or take them back. 1 more was changed since, and stays as it is.".to_string(),
                n => format!("Keep them, or take them back. {n} more were changed since, and stay as they are."),
            };
            return Some(format!("{from}\n{n} change{s} to its memory. {back}"));
        }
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
            KEEP => {
                if let Some(late) = &self.late {
                    answered(app, late);
                }
                return After::Closes;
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
        if !self.changes.is_empty() {
            return After::Stays;
        }
        if let Some(late) = &self.late {
            answered(app, late);
        }
        if self.filed.is_some() { After::Stays } else { After::Closes }
    }

    fn put_away(&mut self, app: &mut App) {
        if let Some(late) = self.late.as_ref().filter(|late| late.again.is_none()) {
            answered(app, late);
        }
    }
}

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_profile::DataRoot;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;

    /// Where no lesson began, nothing of what a sync brings is kept in memory for one.
    #[test]
    fn nothing_listens_where_no_lesson_began() {
        let folder = DataRoot::scratch().expect("a folder");
        let builder = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2027-01-01");
        let mut app = App::new(builder, Faces::new());
        app.folder = Some(folder.root().clone());
        lesson(&mut app, |_, _| Some("c-1".into()));
        assert!(app.meanwhile.hold().is_some(), "a lesson listens");
        lesson(&mut app, |_, _| None);
        assert!(app.meanwhile.hold().is_none(), "none began");
    }
}
