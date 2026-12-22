//! `core/ai/course/StudyQueue.kt`: what a course study does next, from the course as it is saved and nothing else, so a
//! study stopped anywhere goes on from the same place.
//!
//! Parity lane: `course-study`.

use super::course::{Chapter, ChapterState, Course, CourseState, DEPTH, ReplayRef};
use super::study_chunks;
use crate::ai::take;
use crate::kotlin;

/// `StudyQueue.ATTEMPTS`: how often a chapter is tried before it is passed over.
pub const ATTEMPTS: i32 = 3;

/// `StudyQueue.Step`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// `List`: read the guide's contents.
    List,
    /// `Read(n)`: load chapter `n` and keep its text.
    Read(i32),
    /// `Notes(n)`: take notes from chapter `n`'s text.
    Notes(i32),
    /// `Scan(n)`: look chapter `n`'s page over for replays.
    Scan(i32),
    /// `Save(n)`: keep chapter `n`'s page whole on this computer.
    Save(i32),
    /// `Watch(n)`: look chapter `n`'s page over for a video, and watch it.
    Watch(i32),
    /// `Replay(n)`: read replay `n` from its page.
    Replay(i32),
    /// `ReplayNotes(n)`: take notes from replay `n`.
    ReplayNotes(i32),
    /// `Distil`: the notes into the deck's guide.
    Distil,
    /// `Consolidate`: put the playbook together.
    Consolidate,
    /// `Done`: the review waits for the person.
    Done,
    /// `Waiting(why)`: nothing to do until the person does something.
    Waiting(String),
}

/// The chapters whose pages are looked over: those the study could open.
fn scannable(c: &Chapter) -> bool {
    matches!(c.state, ChapterState::Read | ChapterState::Noted | ChapterState::Waiting)
}

fn notes_or_save(c: &Chapter) -> Step {
    if c.saved { Step::Notes(c.n) } else { Step::Save(c.n) }
}

fn chapter_step(c: &Chapter, can_watch: bool) -> Option<Step> {
    match c.state {
        ChapterState::Pending => Some(Step::Read(c.n)),
        ChapterState::Read => Some(notes_or_save(c)),
        ChapterState::Failed => (!c.gave_up()).then_some(Step::Read(c.n)),
        ChapterState::Waiting => can_watch.then_some(Step::Read(c.n)),
        // Noted by a shallower study: noted again, at mastery, from the text it kept.
        ChapterState::Noted => (c.depth < DEPTH).then(|| notes_or_save(c)),
    }
}

fn replay_step(r: &ReplayRef) -> Option<Step> {
    match r.state {
        // The exam's replays are read too, since the exam needs them, and never noted.
        ChapterState::Pending | ChapterState::Waiting => Some(Step::Replay(r.n)),
        ChapterState::Read => (!r.exam).then_some(Step::ReplayNotes(r.n)),
        ChapterState::Failed => (!r.gave_up()).then_some(Step::Replay(r.n)),
        ChapterState::Noted => (!r.exam && r.depth < DEPTH).then_some(Step::ReplayNotes(r.n)),
    }
}

/// `StudyQueue.next(course, canWatch)`: the next step; `can_watch` is whether this build can take notes from a video.
#[must_use]
pub fn next(course: &Course, can_watch: bool) -> Step {
    match course.state {
        CourseState::Paused => return Step::Waiting("Paused.".to_string()),
        CourseState::Blocked => {
            let why = if kotlin::is_blank(&course.note) { "Stopped." } else { &course.note };
            return Step::Waiting(why.to_string());
        }
        CourseState::Done => return Step::Done,
        CourseState::Studying => {}
    }
    if !course.listed {
        return Step::List;
    }
    let mut chapters: Vec<&Chapter> = course.chapters.iter().collect();
    chapters.sort_by_key(|c| c.n);
    // In the guide's order: a chapter's notes are taken before the next is loaded.
    if let Some(step) = chapters.iter().find_map(|c| chapter_step(c, can_watch)) {
        return step;
    }
    // Every page kept on this computer, then looked over for replays, then its video watched.
    if let Some(c) = chapters.iter().find(|c| !c.saved && scannable(c)) {
        return Step::Save(c.n);
    }
    if let Some(c) = chapters.iter().find(|c| !c.scanned && scannable(c)) {
        return Step::Scan(c.n);
    }
    let unwatched = |c: &Chapter| !c.video_checked || (c.has_video && !c.watched && can_watch);
    if let Some(c) = chapters.iter().find(|c| scannable(c) && unwatched(c)) {
        return Step::Watch(c.n);
    }
    let mut replays: Vec<&ReplayRef> = course.replays.iter().collect();
    replays.sort_by_key(|r| r.n);
    if let Some(step) = replays.iter().find_map(|r| replay_step(r)) {
        return step;
    }
    let noted = course.chapters.iter().any(|c| c.state == ChapterState::Noted)
        || course.replays.iter().any(|r| r.state == ChapterState::Noted);
    if !noted {
        Step::Waiting(NOTHING_READ.to_string())
    } else if !course.consolidated {
        Step::Consolidate
    } else if !course.distilled || course.distil_depth < DEPTH {
        Step::Distil
    } else {
        Step::Done
    }
}

/// `StudyQueue.more(course, canWatch)`: whether a course finished or stopped has study left that this build can do.
#[must_use]
pub fn more(course: &Course, can_watch: bool) -> bool {
    course.listed
        && !matches!(
            next(&Course { state: CourseState::Studying, ..course.clone() }, can_watch),
            Step::Done | Step::Waiting(_)
        )
}

/// `StudyQueue.CAP_REACHED`: what a course stopped by its spending cap said before 1.1.46.
pub const CAP_REACHED: &str = "It has spent what you allowed it. Raise the limit to go on.";
/// `StudyQueue.NOTHING_READ`.
pub const NOTHING_READ: &str = "No chapter could be read: nothing to learn from yet.";

/// `StudyQueue.failed(course, n, why)`: chapter `n` failed.
#[must_use]
pub fn failed(course: &Course, n: i32, why: &str) -> Course {
    let Some(c) = course.chapter(n) else { return course.clone() };
    course.with_chapter(&Chapter {
        state: ChapterState::Failed,
        error: take(why, 300),
        attempts: c.attempts.wrapping_add(1),
        ..c.clone()
    })
}

/// `StudyQueue.replayFailed(course, n, why, giveUp)`: replay `n` failed, or is passed over at once.
#[must_use]
pub fn replay_failed(course: &Course, n: i32, why: &str, give_up: bool) -> Course {
    let Some(r) = course.replay(n) else { return course.clone() };
    course.with_replay(&ReplayRef {
        state: ChapterState::Failed,
        error: take(why, 300),
        attempts: if give_up { ATTEMPTS } else { r.attempts.wrapping_add(1) },
        ..r.clone()
    })
}

/// Where the notes are, in words: from the section after `through`, of `sections`.
fn part(through: i32, sections: i32) -> String {
    if sections <= 0 {
        String::new()
    } else if through >= sections {
        ", checking every section is noted".to_string()
    } else {
        format!(", from \u{a7}{} of {sections}", through + 1)
    }
}

/// `StudyQueue.line(course, step)`: what the person reads about a course: where it is and what it is doing.
#[must_use]
pub fn line(course: &Course, step: &Step) -> String {
    let of = course.chapters.len();
    let replays = course.replays.len();
    let then = |next: Option<String>| next.map_or(String::new(), |p| format!(": {}", study_chunks::words(&p)));
    match step {
        Step::List => "Reading the contents".to_string(),
        Step::Read(n) => format!("Reading chapter {n} of {of}"),
        Step::Notes(n) => format!(
            "Taking notes on chapter {n} of {of}{}",
            course.chapter(*n).map_or(String::new(), |c| part(c.noted_through, c.sections))
        ),
        Step::Scan(n) => format!("Looking for replays in chapter {n} of {of}"),
        Step::Save(n) => format!("Keeping chapter {n} of {of} on this computer"),
        Step::Watch(n) => format!("Watching chapter {n}'s video"),
        Step::Replay(n) => format!("Reading replay {n} of {replays}"),
        Step::ReplayNotes(n) => format!(
            "Taking notes on replay {n} of {replays}{}",
            course.replay(*n).map_or(String::new(), |r| part(r.noted_through, r.sections))
        ),
        Step::Distil => {
            format!("Writing what it learned into the guide{}", then(study_chunks::next_distil(course)))
        }
        Step::Consolidate => {
            format!("Putting the playbook together{}", then(study_chunks::next_consolidate(course).map(str::to_string)))
        }
        Step::Done => {
            let duels = if replays > 0 {
                format!(" and {} of {replays} replays", course.replays_done())
            } else {
                String::new()
            };
            format!("Studied {} of {of} chapters{duels}", course.done())
        }
        Step::Waiting(why) => why.clone(),
    }
}
