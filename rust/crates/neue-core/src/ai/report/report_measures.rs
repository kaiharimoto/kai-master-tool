//! `core/ai/report/ReportMeasures.kt`: what measured how well Ai plays a deck, counted by the app beside the scores Ai gives
//! itself: the exam's last sitting, its duels against a person, and its misplays beside theirs.
//!
//! Parity lane: `misplay-words`, for [`of`].

use crate::ai::exam::author_exam::ExamRun;
use crate::duel::coach::ai_beside_you::{self, per};
use crate::duel::coach::review::ReviewBook;
use crate::duel::provenance::Provenance;
use crate::duel::record::duel_results::{AiPlay, DuelResult};
use crate::world::world_stats::wilson;
use crate::{ai, kotlin, kotlinx_class};

kotlinx_class! {
    /// `ReportMeasures.Measured`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Measured {
        /// What it is.
        "what" => pub what: String,
        /// Its number, in words.
        "value" => pub value: String,
        /// What it rests on.
        "detail" => pub detail: String = String::new(),
    }
}

/// `ReportMeasures.NONE`.
pub const NONE: &str = concat!(
    "Nothing has measured how well it plays this deck yet. Its duels with the deck against you on the Duel page ",
    "count here (each side playing only its own seat), and so does its exam when the deck is studied from a course with replays."
);

fn pct(x: f64) -> String {
    format!("{} %", ai::round_to_int(x * 100.0))
}

fn share(n: usize, of: usize) -> f64 {
    let many = |n: usize| f64::from(i32::try_from(n).expect("as many as a folder holds"));
    many(n) / many(of)
}

/// A game the language model played itself, against a person, on `deck`: never the app's own search at its seat.
fn own<'a>(r: &'a DuelResult, deck: &str) -> Option<(&'a DuelResult, &'a AiPlay)> {
    let ai = r.ai.as_ref()?;
    let seat = r.seats.get(usize::try_from(ai.seat).ok()?)?;
    let other = r.player(1_i32.wrapping_sub(ai.seat));
    (r.kind.is_none()
        && !r.what_if
        && seat.deck_id.as_deref() == Some(deck)
        && (other == Provenance::PERSON || other == Provenance::GUEST)
        && ai.clean()
        && ai.engine.is_none())
    .then_some((r, ai))
}

fn duels(what: String, games: &[(&DuelResult, &AiPlay)]) -> Measured {
    let won = games.iter().filter(|(r, ai)| r.winner == Some(ai.seat)).count();
    let decided = games.iter().filter(|(r, _)| r.winner.is_some()).count();
    let mut knows: Vec<&str> = Vec::new();
    for (_, ai) in games {
        if !knows.contains(&ai.knows.as_str()) {
            knows.push(&ai.knows);
        }
    }
    let told = if decided > 0 {
        let count = |n: usize| i32::try_from(n).expect("as many as a folder holds");
        let (low, high) = wilson(count(won), count(decided), 1.2816);
        format!("{} of those decided (80 % range {}\u{2013}{})", pct(share(won, decided)), pct(low), pct(high))
    } else {
        "none decided yet".to_string()
    };
    Measured {
        what,
        value: format!("won {won} of {}", games.len()),
        detail: format!("{told}, knowing {}", knows.join(" / ")),
    }
}

/// `of(deckId, exams, results, againstId, againstName, reviews)`.
#[must_use]
pub fn of(
    deck_id: &str,
    exams: &[ExamRun],
    results: &[DuelResult],
    against: Option<(&str, Option<&str>)>,
    reviews: &[ReviewBook],
) -> Vec<Measured> {
    let mut out = Vec::new();
    let mut last: Option<&ExamRun> = None;
    for run in exams.iter().filter(|r| r.deck_id == deck_id && r.asked() > 0) {
        if last.is_none_or(|l| run.at > l.at) {
            last = Some(run);
        }
    }
    if let Some(run) = last {
        let (low, high) = run.range();
        let model = if kotlin::is_blank(&run.model) { String::new() } else { format!(", {}", run.model) };
        out.push(Measured {
            what: "The exam".to_string(),
            value: format!("{} of {} first plays as the author's", run.firsts(), run.asked()),
            detail: format!(
                "{} (80 % range {}\u{2013}{}), on replays it never studied{model}",
                pct(share(run.firsts(), run.asked())),
                pct(low),
                pct(high)
            ),
        });
    }
    let mine: Vec<(&DuelResult, &AiPlay)> = results.iter().filter_map(|r| own(r, deck_id)).collect();
    if !mine.is_empty() {
        out.push(duels("Its duels against you".to_string(), &mine));
    }
    if let Some((id, name)) = against {
        let theirs = |(r, ai): &&(&DuelResult, &AiPlay)| {
            let seat = usize::try_from(1_i32.wrapping_sub(ai.seat)).ok().and_then(|i| r.seats.get(i));
            seat.is_some_and(|s| s.deck_id.as_deref() == Some(id))
        };
        let met: Vec<_> = mine.iter().filter(theirs).copied().collect();
        if !met.is_empty() {
            let name = name.filter(|n| !kotlin::is_blank(n)).unwrap_or("that deck");
            out.push(duels(format!("Against {name}"), &met));
        }
    }
    if let Some(r) = ai_beside_you::read(reviews) {
        let said = ai_beside_you::words(&r, "Ai");
        let many = if r.replays == 1 { "" } else { "s" };
        out.push(Measured {
            what: "Its misplays beside yours".to_string(),
            value: format!("{} against your {} per 100 decisions", per(r.ai.rate()), per(r.you.rate())),
            detail: format!(
                "{}, over {} reviewed duel{many} of any deck",
                said.split(", over").next().unwrap_or_default(),
                r.replays
            ),
        });
    }
    out
}
