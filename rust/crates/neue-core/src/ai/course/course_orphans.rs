//! `core/ai/course/CourseOrphans.kt`: courses whose deck is gone, pointed at another by the person's click.
//!
//! Parity lane: `course-kept`.

use super::course::Course;
use crate::kotlin;

/// `CourseOrphans.orphaned(courses, deckIds)`: the courses studied for a deck not among `deck_ids`.
#[must_use]
pub fn orphaned<'a>(courses: &'a [Course], deck_ids: &[String]) -> Vec<&'a Course> {
    courses.iter().filter(|c| !kotlin::is_blank(&c.deck_id) && !deck_ids.contains(&c.deck_id)).collect()
}

/// `CourseOrphans.refusal(course, deckId, deckIds, all, busy)`: why it cannot be pointed there now, or none.
#[must_use]
pub fn refusal(
    course: &Course,
    deck_id: &str,
    deck_ids: &[String],
    all: &[Course],
    busy: bool,
) -> Option<&'static str> {
    if busy {
        Some("A study or an exam is running: point the course at a deck once it is done.")
    } else if kotlin::is_blank(deck_id) || !deck_ids.iter().any(|d| d == deck_id) {
        Some("Save the deck to your library first.")
    } else if deck_ids.contains(&course.deck_id) {
        Some("This course's deck is still in your library.")
    } else if all.iter().any(|c| c.id != course.id && c.deck_id == deck_id && c.start == course.start) {
        Some("That deck already has this course.")
    } else {
        None
    }
}

/// `CourseOrphans.repoint(course, deckId, deckName, now)`: nothing else of it changes.
#[must_use]
pub fn repoint(course: &Course, deck_id: &str, deck_name: &str, now: i64) -> Course {
    Course { deck_id: deck_id.to_string(), deck_name: deck_name.to_string(), updated_at: now, ..course.clone() }
}
