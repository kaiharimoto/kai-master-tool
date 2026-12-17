//! `core/duel/mapper/puzzle/BoardGoal.kt`: what a puzzle asks of the turn's end, checked on the table the search ends on;
//! `GoalValue`, a turn's end valued by it; and `BoardGoals`, the goals a puzzle is saved with, by name.
//!
//! Parity lane: `mapper-puzzle`.

use crate::duel::effects::fx_state::FxTable;
use crate::duel::search::battle_plan;
use crate::duel::search::turn_value::{self, TurnValue};

use super::super::board_read;

/// `BoardGoal`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum BoardGoal {
    /// `TheirLp(atMost)`.
    TheirLp(i32),
    /// `YourLp(atLeast)`.
    YourLp(i32),
    /// `TheirFieldClear`.
    TheirFieldClear,
    /// `TheirMonsters(atMost)`.
    TheirMonsters(i32),
    /// `TheirAnswers(atMost)`.
    TheirAnswers(i32),
    /// `Interruptions(atLeast)`.
    Interruptions(i32),
    /// `Negates(atLeast)`.
    Negates(i32),
    /// `Bodies(atLeast)`.
    Bodies(i32),
    /// `Control(code)`.
    Control(i32),
    /// `All(all)`.
    All(Vec<BoardGoal>),
}

fn lp(t: &FxTable, seat: i32) -> i32 {
    t.state.seat(seat).expect("a seat of the table").lp
}

fn monsters(t: &FxTable, seat: i32) -> usize {
    battle_plan::monsters(&t.state, seat).len()
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

impl BoardGoal {
    fn answers(t: &FxTable, seat: i32) -> i32 {
        let b = board_read::of(t, 1 - seat, &[]);
        b.interruptions + b.hand_interruptions
    }

    fn has(t: &FxTable, seat: i32, code: i32) -> bool {
        let want = t.book.canonical(code);
        battle_plan::monsters(&t.state, seat)
            .iter()
            .any(|u| t.state.card(*u).is_some_and(|c| c.face_up()) && t.code(*u) == Some(want))
    }

    /// `met(t, seat)`: whether `t`, at the end of `seat`'s turn, meets it.
    #[must_use]
    pub fn met(&self, t: &FxTable, seat: i32) -> bool {
        match self {
            Self::TheirLp(n) => lp(t, 1 - seat) <= *n,
            Self::YourLp(n) => lp(t, seat) >= *n,
            Self::TheirFieldClear => monsters(t, 1 - seat) == 0,
            Self::TheirMonsters(n) => i32::try_from(monsters(t, 1 - seat)).expect("a few") <= *n,
            Self::TheirAnswers(n) => Self::answers(t, seat) <= *n,
            Self::Interruptions(n) => board_read::of(t, seat, &[]).interruptions >= *n,
            Self::Negates(n) => board_read::of(t, seat, &[]).negates >= *n,
            Self::Bodies(n) => board_read::of(t, seat, &[]).bodies >= *n,
            Self::Control(code) => Self::has(t, seat, *code),
            Self::All(all) => all.iter().all(|g| g.met(t, seat)),
        }
    }

    /// `read(t, seat)`: what `t` holds of it, in words.
    #[must_use]
    pub fn read(&self, t: &FxTable, seat: i32) -> String {
        match self {
            Self::TheirLp(_) => format!("their LP {}", lp(t, 1 - seat).max(0)),
            Self::YourLp(_) => format!("your LP {}", lp(t, seat).max(0)),
            Self::TheirFieldClear => {
                let n = monsters(t, 1 - seat);
                if n == 0 { "their field clear".to_string() } else { format!("they keep {}", plural(n, "monster")) }
            }
            Self::TheirMonsters(_) => format!("they keep {}", plural(monsters(t, 1 - seat), "monster")),
            Self::TheirAnswers(_) => {
                format!("they hold {}", plural(usize::try_from(Self::answers(t, seat)).expect("a count"), "answer"))
            }
            Self::Interruptions(_) => {
                plural(usize::try_from(board_read::of(t, seat, &[]).interruptions).expect("a count"), "interruption")
            }
            Self::Negates(_) => {
                plural(usize::try_from(board_read::of(t, seat, &[]).negates).expect("a count"), "negate")
            }
            Self::Bodies(_) => {
                plural(usize::try_from(board_read::of(t, seat, &[]).bodies).expect("a count"), "face-up monster")
            }
            Self::Control(code) => {
                if Self::has(t, seat, *code) {
                    "you control it".to_string()
                } else {
                    "you do not control it".to_string()
                }
            }
            Self::All(all) => all.iter().map(|g| g.read(t, seat)).collect::<Vec<_>>().join("; "),
        }
    }

    /// `words(name)`: the goal in words.
    #[must_use]
    pub fn words(&self, name: &dyn Fn(i32) -> String) -> String {
        let s = |n: i32| if n == 1 { "" } else { "s" };
        match self {
            Self::TheirLp(n) => {
                if *n <= 0 {
                    "reduce them to 0 LP this turn".to_string()
                } else {
                    format!("leave them at {n} LP or less")
                }
            }
            Self::YourLp(n) => format!("keep at least {n} LP yourself"),
            Self::TheirFieldClear => "leave them with no monster".to_string(),
            Self::TheirMonsters(n) => format!("leave them at most {n} monster{}", s(*n)),
            Self::TheirAnswers(n) => {
                if *n <= 0 {
                    "leave them no answer on their field or in their hand".to_string()
                } else {
                    format!("leave them at most {n} answer{}", s(*n))
                }
            }
            Self::Interruptions(n) => format!("end on at least {n} interruption{}", s(*n)),
            Self::Negates(n) => format!("end on at least {n} negate{}", s(*n)),
            Self::Bodies(n) => format!("end with at least {n} face-up monster{}", s(*n)),
            Self::Control(code) => format!("control {} face-up", name(*code)),
            Self::All(all) => all.iter().map(|g| g.words(name)).collect::<Vec<_>>().join(", and "),
        }
    }
}

/// `GoalValue.MET`: a goal met, above a won game.
pub const MET: f64 = 4_000_000.0;

/// `GoalValue.TIE`: how far the board moves a met goal's value.
pub const TIE: f64 = 100_000.0;

/// `GoalValue(goal, base).of(t, seat, fodder)`: met is above anything, the better board breaking a tie; else the base
/// value. Losing the duel never meets a goal.
#[must_use]
pub fn goal_value(goal: &BoardGoal, base: &TurnValue, t: &FxTable, seat: i32, fodder: &[i32]) -> f64 {
    if lp(t, seat) <= 0 {
        turn_value::LOSS
    } else if goal.met(t, seat) {
        MET + base.of_table(t, seat, fodder).clamp(-TIE, TIE)
    } else {
        base.of_table(t, seat, fodder)
    }
}

/// `GoalValue.met(value)`: whether a search's value met the goal.
#[must_use]
pub fn met(value: f64) -> bool {
    value >= MET - TIE
}

/// `BoardGoals.Kind`: a choice, its key, its words and whether it takes a count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    /// `key`.
    pub key: &'static str,
    /// `words`.
    pub words: &'static str,
    /// `counted`.
    pub counted: bool,
}

/// `BoardGoals.kinds`.
pub const KINDS: [Kind; 6] = [
    Kind { key: "lethal", words: "Reduce them to 0 LP", counted: false },
    Kind { key: "clear", words: "Leave them with no monster", counted: false },
    Kind { key: "no-answers", words: "Leave them no answer on their field or in their hand", counted: false },
    Kind { key: "interruptions", words: "End on at least N interruptions", counted: true },
    Kind { key: "negates", words: "End on at least N negates", counted: true },
    Kind { key: "bodies", words: "End with at least N face-up monsters", counted: true },
];

/// `BoardGoals.of(key, count, code)`: the goal a key names; none for a name it does not know.
#[must_use]
pub fn of(key: &str, count: i32, code: Option<i32>) -> Option<BoardGoal> {
    let n = count.clamp(1, 9);
    match crate::kotlin::lowercase(crate::kotlin::trim(key)).as_str() {
        "lethal" => Some(BoardGoal::TheirLp(0)),
        "clear" => Some(BoardGoal::TheirFieldClear),
        "no-answers" => Some(BoardGoal::TheirAnswers(0)),
        "interruptions" => Some(BoardGoal::Interruptions(n)),
        "negates" => Some(BoardGoal::Negates(n)),
        "bodies" => Some(BoardGoal::Bodies(n)),
        "control" => code.map(BoardGoal::Control),
        _ => None,
    }
}
