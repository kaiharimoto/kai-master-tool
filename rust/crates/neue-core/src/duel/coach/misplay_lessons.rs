//! `core/duel/coach/MisplayLessons.kt`: Ai's own misplays as decisions its playbook may keep, for the person's click alone:
//! shown, never verified, and never from a search cut short.
//!
//! Parity lane: `misplay-words`.

use crate::ai;
use crate::ai::course::course_reading;
use crate::ai::playbook::playbook::{Confidence, Kind, Source};
use crate::ai::playbook::playbook_edits::Draft;
use crate::kotlin;

use super::ai_beside_you::ais_own;
use super::misplay_rate::judged;
use super::review::{Judged, ReviewBook};
use super::win_chance::is_misplay;

/// `MisplayLessons.Lesson`.
#[derive(Debug, Clone, PartialEq)]
pub struct Lesson {
    /// `judged`.
    pub judged: Judged,
    /// `draft`.
    pub draft: Draft,
    /// `ref`: where it was, once.
    pub at: String,
}

/// `ref(replay, at)`.
#[must_use]
pub fn reference(replay: &str, at: i32) -> String {
    format!("replay:{replay}:{at}")
}

fn points(x: f64) -> String {
    format!("{} points", kotlin::double_to_string(f64::from(ai::double_to_int(x * 10.0)) / 10.0))
}

fn first_units(text: &str, n: usize) -> String {
    let units: Vec<u16> = text.encode_utf16().take(n).collect();
    String::from_utf16_lossy(&units)
}

/// The deck a lesson was learned against, where the person's is known: its name and its id.
#[derive(Debug, Clone, Copy, Default)]
pub struct Against<'a> {
    /// `against`.
    pub name: &'a str,
    /// `againstId`.
    pub id: &'a str,
}

/// `of(book, names, against, againstId, known)`: a lesson a misplay, but those already taught.
#[must_use]
pub fn of(book: &ReviewBook, names: &[String], against: Against<'_>, known: &[String]) -> Vec<Lesson> {
    let teaches = |j: &&Judged| {
        ais_own(j)
            && judged(j)
            && is_misplay(j.mark.as_deref())
            && j.complete
            && j.worlds >= 2
            && !kotlin::is_blank(&j.best)
    };
    let lesson = |j: &Judged| {
        let at = reference(&book.replay, j.at);
        if known.contains(&at) {
            return None;
        }
        let mut place = if j.turn > 0 { format!("Turn {}", j.turn) } else { "A turn".to_string() };
        if !kotlin::is_blank(&j.phase) {
            place = format!("{place}, {}", j.phase);
        }
        let then = if j.line.is_empty() { String::new() } else { format!(" Then: {}.", j.line.join("; ")) };
        let ways = j
            .ways
            .iter()
            .skip(1)
            .filter(|w| w.words != j.played)
            .take(2)
            .map(|w| format!("{} gives up {}", w.words, points(w.drop)))
            .collect::<Vec<_>>()
            .join("; ");
        let ways = if kotlin::is_blank(&ways) { String::new() } else { format!("; the other ways: {ways}") };
        let some = |text: &str| Some(text.to_string()).filter(|t| !kotlin::is_blank(t));
        let met = some(against.name).map(|name| format!(" against {name}")).unwrap_or_default();
        let draft = Draft {
            kind: Some(Kind::Decision),
            title: Some(format!("{place}: {}", first_units(&j.best, 120))),
            situation: Some(format!("{place}{met}, where Ai played: {}", j.played)),
            choice: Some(format!("{}{then}", j.best)),
            why: Some(format!(
                concat!(
                    "The app's own search, weighing every way over {} worlds from this seat's view, found it {} of win ",
                    "chance better than what was played ({}){}. Its numbers are its value of the turn, not a proof."
                ),
                j.worlds,
                points(j.drop),
                j.mark.as_deref().map(kotlin::lowercase).unwrap_or_default(),
                ways
            )),
            cards: Some(course_reading::mentions(&format!("{} {} {}", j.played, j.best, j.line.join(" ")), names)),
            against: some(against.name),
            against_id: some(against.id),
            sources: Some(vec![Source {
                ref_: at.clone(),
                note: format!("review {} at {}", book.version, book.strength),
            }]),
            confidence: Some(Confidence::Shown),
            ..Draft::default()
        };
        Some(Lesson { judged: j.clone(), draft, at })
    };
    book.decisions.iter().filter(teaches).filter_map(lesson).collect()
}
