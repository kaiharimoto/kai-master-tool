//! What Claude at the desk hears of the questions held for the person (improvement 130, over 126's tray), and what the decision
//! log says of their answers. Code writes every line; a claim is a model's words, so it is quoted and one line.
//!
//! Claude only hears. The tray is the person's to answer, and nothing here writes one.

use super::decision_log::{DecidedWho, Decision, QUESTION};
use crate::ai::questions::telling;
use crate::ai::questions::tray::{BACK, Event, FAILED, NO, Question, State, Tray, WROTE, YES};
use crate::ai::web::one_line;
use crate::kotlin;

/// Who a question of Claude's own is asked by, in the tray.
pub const CLAUDE: &str = "claude";

/// The most of a claim, and of a deck's name, in a line of the inbox: what the app says after them is always there.
const CLAIM: usize = 240;
const NAME: usize = 60;

/// A line for the inbox, of the kind `question`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told {
    /// What is said.
    pub words: String,
    /// What it is about: the question, and its deck.
    pub about: Vec<String>,
}

/// Said with a no: the thirty days' law has nothing to compare a call with.
const HOLD_TO_IT: &str = " Nothing checks your calls against it: hold to it yourself.";
/// The same of a question about what a crew wrote, which a Keep is held against.
const NO_KEEP: &str = " You cannot keep that write. Nothing else checks your calls against it: hold to it yourself.";

/// What came of a yes, or of its being taken back, where that is not as was to be expected: it failed, or went after having failed.
fn came_of(was: &Question, next: &Question, state: State, claim: &str) -> Option<String> {
    let (before, now) = (was.became(), next.became()?);
    let failed = |e: &Event| e.kind == FAILED;
    let known = before.is_some_and(|b| b == now || failed(b) && failed(now) && b.words == now.words);
    if known {
        return None;
    }
    let did = if state == State::Yes { "done" } else { "undone" };
    if failed(now) {
        let what = if state == State::Yes { "asked for" } else { "had done" };
        let why = one_line::flat(&now.words, CLAIM);
        return Some(format!("What the owner's yes to {claim} {what} could not be {did}: {why}"));
    }
    before.is_some_and(failed).then(|| format!("What the owner's yes to {claim} was for has been {did} now."))
}

/// What Claude is told as the tray of the deck called `name` goes from `was` to `next` on this device: a question held, answered, its
/// answer taken back or no longer counting, none any more, or what a yes was for failing. What it asked itself it knows.
#[must_use]
pub fn told(name: &str, was: &Tray, next: &Tray) -> Vec<Told> {
    let on = one_line::quoted(name, NAME);
    let line = |q: &Question| {
        let before = was.get(&q.id).map(|q| was.state(q));
        let claim = format!("{} ({})", one_line::quoted(&q.claim, CLAIM), q.id);
        let words = match (before, next.state(q)) {
            (before, after) if before == Some(after) => return came_of(was.get(&q.id)?, q, after, &claim),
            (None | Some(State::Dropped), State::Open) if q.by.who == CLAUDE => return None,
            (None | Some(State::Dropped), State::Open) => {
                let n = next.open().len();
                let outside = if q.outside.is_empty() { "" } else { " Whoever asks had read from outside the app." };
                format!(
                    "Ai holds a question for the owner on {on}: {claim}.{outside} {} wait{} there. Only the owner answers it.",
                    telling::count(n),
                    if n == 1 { "s" } else { "" }
                )
            }
            (Some(_), State::Open) if q.lapsed().is_some() => {
                format!(
                    "The owner's yes to {claim}, on {on}, no longer counts: more was found since, and it is asked again."
                )
            }
            (Some(State::No), State::Open) if next.refused(q) => {
                let keep = if q.does.as_ref().is_some_and(|deed| deed.kind == WROTE) { NO_KEEP } else { HOLD_TO_IT };
                format!(
                    "The owner's no to {claim}, on {on}, could not be carried out, so it is asked again. It is a no until they say another word.{keep}"
                )
            }
            (Some(_), State::Open) => format!("The owner took back the answer to {claim}, on {on}: it waits again."),
            (_, State::Dropped) => format!("The question {claim}, on {on}, needs no answer any more."),
            (_, answer) => {
                let word = if answer == State::Yes { YES } else { NO };
                let more = next.answer(q).is_some_and(|a| !kotlin::is_blank(&a.words));
                let more = if more { " held_questions has what the owner wrote with it." } else { "" };
                let wrote = q.does.as_ref().is_some_and(|deed| deed.kind == WROTE);
                let hold = match answer {
                    State::No if wrote => NO_KEEP,
                    State::No => HOLD_TO_IT,
                    _ => "",
                };
                format!("The owner said {word} to {claim}, on {on}.{more}{hold}")
            }
        };
        Some(words)
    };
    let one = |q: &Question| {
        let words = line(q)?;
        let deck = (!next.deck_id.is_empty()).then(|| format!("deck:{}", next.deck_id));
        Some(Told { words, about: std::iter::once(format!("question:{}", q.id)).chain(deck).collect() })
    };
    next.all().filter_map(one).collect()
}

/// The person's answers in the tray read at `source`, each a decision of theirs, and each they took back.
#[must_use]
pub fn decisions(tray: &Tray, source: &str) -> Vec<Decision> {
    let of = |q: &Question| {
        let said = q.events.iter().filter_map(|e| match e.kind.as_str() {
            YES | NO => Some((e.at, e.kind.clone())),
            BACK => Some((e.at, "answer taken back".to_string())),
            _ => None,
        });
        let one = |(at, outcome)| Decision {
            at,
            kind: QUESTION,
            subject: format!("question:{}", q.id),
            what: q.claim.clone(),
            outcome,
            who: DecidedWho::Person,
            source: source.to_string(),
            id: q.id.clone(),
            reason: String::new(),
            ops: Vec::new(),
            value: None,
            print: None,
            deck: tray.deck_id.clone(),
        };
        said.map(one).collect::<Vec<_>>()
    };
    tray.all().flat_map(of).collect()
}
