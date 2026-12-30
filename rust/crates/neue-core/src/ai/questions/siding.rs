//! A siding plan that Ai wants in place of the one that stands, as a question's change ([`super::tray::Deed`]): both plans whole, and the
//! key by which two such changes are one (`docs/improve/asking-before-a-siding-plan.md`).
//!
//! **The key has three parts**: the moves; the plan they would replace, in the deck it was asked of; and how many yeses to those two were
//! tried already, done or failed. The tray takes two changes for one where the whole key is one, so a yes is spent once it is tried, and the
//! same moves over another plan or in a deck changed since are asked anew. A no is
//! to the moves alone, whatever they replace: [`no_to`] looks for it by the first part, wherever it came from.
//!
//! Held by `tests/questions.rs`: no Kotlin came before it.

use crate::ai::questions::asking;
use crate::ai::questions::tray::{self, Asker, DONE, Deed, Event, FAILED, Question, State, Tray};
use crate::ai::{distinct, take};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::model::card::CardId;
use crate::siding::deck_siding::SidePlan;
use crate::sync::sha256;

/// The kind of change.
pub const KIND: &str = "siding";

kotlinx_class! {
    /// The copies picked of a card.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Copies {
        /// The card.
        "card" => pub card: i32,
        /// Which of its copies.
        "at" => pub at: Vec<i32> = Vec::new(),
    }
}

kotlinx_class! {
    /// A plan whole.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Planned {
        /// What goes out, a card a copy.
        "out" => pub out: Vec<i32> = Vec::new(),
        /// What comes in.
        "in" => pub into: Vec<i32> = Vec::new(),
        /// Why.
        "note" => pub note: String = String::new(),
        /// The copies picked to go out.
        "outCopies" => pub out_copies: Vec<Copies> = Vec::new(),
        /// The copies picked to come in.
        "inCopies" => pub in_copies: Vec<Copies> = Vec::new(),
        /// Whether it stood as Ai saved it.
        "ais" => pub ais: bool = false,
    }
}

impl Planned {
    /// `plan`, which stood as Ai saved it or not.
    #[must_use]
    pub fn of(plan: &SidePlan, ais: bool) -> Self {
        let ids = |all: &[CardId]| all.iter().map(|id| id.0).collect();
        let copies = |all: &[(CardId, Vec<i32>)]| {
            all.iter().map(|(card, at)| Copies { card: card.0, at: at.clone() }).collect::<Vec<_>>()
        };
        Self {
            out: ids(&plan.out),
            into: ids(&plan.into),
            note: plan.note.clone(),
            out_copies: copies(&plan.out_copies),
            in_copies: copies(&plan.in_copies),
            ais,
        }
    }

    /// The plan again.
    #[must_use]
    pub fn plan(&self) -> SidePlan {
        let ids = |all: &[i32]| all.iter().map(|id| CardId(*id)).collect();
        let copies = |all: &[Copies]| all.iter().map(|c| (CardId(c.card), c.at.clone())).collect();
        SidePlan {
            out: ids(&self.out),
            into: ids(&self.into),
            note: self.note.clone(),
            out_copies: copies(&self.out_copies),
            in_copies: copies(&self.in_copies),
        }
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// As it stands in a question.
///
/// # Errors
///
/// Never, for what the class holds.
pub fn encode(plan: &Planned) -> Result<String, Failure> {
    kotlinx::encode(plan, &JSON)
}

/// None where it says nothing this version can read.
#[must_use]
pub fn read(text: &str) -> Option<Planned> {
    kotlinx::decode(text, &JSON).ok()
}

/// Any printing's own card.
pub type Canonical<'a> = &'a dyn Fn(CardId) -> CardId;

fn moves(plan: &SidePlan, canonical: Canonical<'_>) -> [Vec<i32>; 2] {
    [&plan.out, &plan.into].map(|all| {
        let mut all: Vec<i32> = all.iter().map(|id| canonical(*id).0).collect();
        all.sort_unstable();
        all
    })
}

fn reason(plan: &SidePlan) -> Vec<String> {
    tray::words(&plan.note)
}

/// Whether two plans make the same moves and give the same reason: then there is nothing to ask.
#[must_use]
pub fn same(a: &SidePlan, b: &SidePlan, canonical: Canonical<'_>) -> bool {
    moves(a, canonical) == moves(b, canonical) && reason(a) == reason(b)
}

/// The first part of a key: the moves `next` makes, or its reason where it makes those of `was`.
#[must_use]
pub fn wants(next: &SidePlan, was: &SidePlan, canonical: Canonical<'_>) -> String {
    let made = moves(next, canonical);
    if made == moves(was, canonical) { print(&format!("why {:?}", reason(next))) } else { print(&format!("{made:?}")) }
}

fn print(text: &str) -> String {
    take(&sha256::hex_text(text), 16)
}

fn of_this<'a>(tray: &'a Tray, of: &'a str) -> impl Iterator<Item = (&'a Question, &'a Deed)> {
    tray.all().filter_map(move |q| Some((q, q.does.as_ref().filter(|d| d.kind == KIND && d.of == of)?)))
}

/// What came of the yes to `q`, on whatever device it was tried: done, or why not. None before it is.
#[must_use]
pub fn tried<'a>(tray: &'a Tray, q: &'a Question) -> Option<&'a Event> {
    let all: Vec<&Event> = std::iter::once(q).chain(tray.twins(q)).filter_map(Question::became).collect();
    let of = |kind: &str| all.iter().find(|e| e.kind == kind).copied();
    of(DONE).or_else(|| of(FAILED))
}

/// The key of the change of `of`, a matchup's turn, from `was` to `next`, in the deck of the print `deck`.
#[must_use]
pub fn key(tray: &Tray, of: &str, (was, next, deck): (&SidePlan, &SidePlan, &str), canonical: Canonical<'_>) -> String {
    let stood = print(&format!("{:?} {:?} {deck}", moves(was, canonical), reason(was)));
    let both = format!("{}/{stood}/", wants(next, was, canonical));
    let spent = |(q, d): &(&Question, &Deed)| {
        d.key.starts_with(&both) && tray.state(q) == State::Yes && tried(tray, q).is_some()
    };
    let done = distinct(of_this(tray, of).filter(spent).map(|(_, d)| d.key.clone())).len();
    format!("{both}{done}")
}

/// The person's no to these moves for `of`, whatever plan they would have replaced and on whatever device it was said.
#[must_use]
pub fn no_to<'a>(tray: &'a Tray, of: &'a str, wants: &str) -> Option<&'a Question> {
    of_this(tray, of)
        .find(|(q, d)| d.key.split('/').next() == Some(wants) && tray.state(q) == State::No)
        .map(|(q, _)| q)
}

/// `tray` once `stands` is the plan of `of` in the deck of the print `deck`: every question over another plan or another list is dropped, for
/// its yes could only fail. `but`: one that is left alone.
#[must_use]
pub fn moved(tray: &Tray, of: &str, (stands, deck): (&SidePlan, &str), but: Option<&str>, now: i64) -> Tray {
    let stale = |d: &Deed| d.deck != deck || read(&d.was).is_none_or(|was| was.plan() != *stands);
    let gone: Vec<String> =
        of_this(tray, of).filter(|(q, d)| Some(q.id.as_str()) != but && stale(d)).map(|(q, _)| q.id.clone()).collect();
    let why = "The plan it would have changed, or the deck, is another now.";
    gone.iter().fold(tray.clone(), |tray, id| asking::drop(&tray, id, why, now))
}

/// `tray` once `id` waits for `by`: what the same run asked of `of` before is dropped, for it has thought again. Who asks is said, for a
/// question that waited already goes on being the first one's.
#[must_use]
pub fn thought_again(tray: &Tray, of: &str, (id, by): (&str, &Asker), now: i64) -> Tray {
    let own = |q: &Question| (&q.by.who, &q.by.run) == (&by.who, &by.run);
    let gone: Vec<String> =
        of_this(tray, of).filter(|(q, _)| q.id != id && own(q)).map(|(q, _)| q.id.clone()).collect();
    let why = "Another plan was asked for in its place.";
    gone.iter().fold(tray.clone(), |tray, id| asking::drop(&tray, id, why, now))
}
