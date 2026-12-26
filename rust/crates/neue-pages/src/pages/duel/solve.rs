//! Solve this turn (`SolveTurn.kt`): the best whole turn the written effects allow for the seat whose turn it is, searched on a
//! thread of its own over a fork of the table as that seat sees it. What it finds is said in a dialog, and its line opens as
//! a replay of the fork, unsaved, never on the duel in play.
//!
//! Only a seat the table shows is solved for: a line in words names what that seat holds.

use std::rc::Rc;
use std::sync::Arc;

use neue_core::duel::ai::brief;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::turn_line;
use neue_core::duel::search::turn_search::Settings;
use neue_core::duel::search::turn_solve::{self, ASSUMES};
use neue_core::duel::search::turn_value::TurnValue;
use neue_core::duel::text::words;
use neue_core::model::card::CardId;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use neue_profile::DataRoot;

use super::duels::Duels;
use crate::effects;
use crate::shell::{After, App, Dialog};
use crate::work::{Asked, Came, Work};

const TITLE: &str = "Solve this turn";
const STOP: &str = "duel:solve:stop";
const AGAIN: &str = "duel:solve:again";
const CLOSE: &str = "duel:solve:close";
const PLAY: &str = "duel:solve:play";

/// What a search found, in words, with the line made on its fork.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// The turn it was searched on.
    pub turn: i32,
    /// What it comes to.
    pub comes_to: String,
    /// The line, a step a row.
    pub line: Vec<String>,
    /// There is something in it to play.
    pub plays: bool,
    /// Why it could not be made to its end on the fork.
    pub problem: Option<String>,
    /// Every line was searched.
    pub complete: bool,
    /// How many moves were made, and tables met.
    pub counted: (i32, i32),
    /// The fork with the line made on it, as it is written.
    pub game: String,
}

/// The search and what came of it (`TurnSolver`).
#[derive(Default)]
pub struct Solver {
    work: Option<Work<Option<Found>>>,
    /// What it found.
    pub found: Option<Found>,
    /// Why there is nothing.
    pub problem: Option<String>,
}

impl Solver {
    /// Whether it searches.
    pub fn running(&self) -> bool {
        self.work.is_some()
    }

    /// `stop()`: what it found so far stands.
    pub fn stop(&self) {
        if let Some(work) = &self.work {
            work.stop();
        }
    }
}

/// A search's own input: the duel as it is written and how far it is played, the seat, the pool and the library's folder.
struct Input {
    game: String,
    seat: i32,
    cards: Arc<CardIndex>,
    root: Option<DataRoot>,
}

/// A duel read back from its words, standing where its cursor does.
pub(crate) fn read_back(text: &str) -> Result<DuelGame, String> {
    let record = DuelCodec::decode(text).ok_or("the duel does not read")?;
    DuelGame::of(&record).map_err(|thrown| thrown.what.to_string())
}

/// `TurnSolve.solve` in words; none for a turn that cannot be solved.
fn solve(input: Input, asked: &Asked) -> Option<Found> {
    let game = read_back(&input.game).unwrap_or_else(|why| panic!("{why}"));
    let pool = input.cards;
    let kit = effects::kit(input.root.as_ref(), &pool);
    let asked = asked.clone();
    let settings = Settings { cancelled: Rc::new(move || asked.stopped()), ..Settings::default() };
    let by = Provenance { by: Provenance::TABLE.to_string(), ..Provenance::default() };
    let s = turn_solve::solve(&game, input.seat, &kit, brief::SELF, settings, Some(&by))?;
    let name = |code: i32| pool.by_id(CardId(code)).map_or_else(|| format!("#{code}"), |c| c.name.clone());
    let on = |uid: i32| s.fork.state.card(uid).map_or_else(|| "a card".to_string(), |c| name(c.code));
    Some(Found {
        turn: s.fork.state.turn,
        comes_to: s.result.parts.as_ref().map_or_else(|| "nothing to measure".to_string(), TurnValue::words),
        line: turn_line::words(&s.result.steps, s.seat, &name, &on, false),
        plays: !s.result.steps.is_empty(),
        problem: s.problem.clone(),
        complete: s.result.complete,
        counted: (s.result.moves, s.result.positions),
        game: DuelCodec::encode(&s.game.record("", None, None, 0)).unwrap_or_default(),
    })
}

impl Duels {
    /// `refusal()`: why the turn on the table cannot be solved now.
    pub fn solve_refusal(&self, app: &App) -> Option<String> {
        let Some(g) = self.shown() else { return Some("No duel is on the table.".to_string()) };
        if self.spectating() {
            return Some("An Ai vs Ai match is on the table.".to_string());
        }
        if self.between_two() {
            return Some("A table with another player is theirs and yours: nothing is solved there.".to_string());
        }
        let seat = g.state.active;
        if self.replay.is_none() && self.ai_engaged(app) == Some(seat) {
            return Some(format!("It is {}'s turn, and its hand is its own.", super::library::ai_name(app)));
        }
        if !self.viewers(app).contains(&seat) {
            // Kotlin's answer names what the seat across holds; here it is that seat's to ask.
            let who = words::seat_name(&g.state, seat);
            return Some(format!("It is {who}'s turn, and its hand is its own."));
        }
        turn_solve::refusal(g, seat)
    }

    /// `start()`: the search begun again from the table shown, or why it cannot be.
    pub(super) fn solve(&mut self, app: &App) {
        if crate::GUESTS_ALONE {
            return;
        }
        self.solver = Solver { problem: self.solve_refusal(app), ..Solver::default() };
        let Some(g) = self.shown().filter(|_| self.solver.problem.is_none()) else { return };
        let input = Input {
            seat: g.state.active,
            game: DuelCodec::encode(&g.record("", None, None, 0)).unwrap_or_default(),
            cards: app.builder.cards.clone(),
            root: app.folder.clone(),
        };
        let begun = Work::begin(TITLE, app.waker.clone(), |asked, tell| tell.say(solve(input, asked)));
        match begun {
            Ok(work) => self.solver.work = Some(work),
            Err(why) => self.solver.problem = Some(format!("The search failed: {why}")),
        }
    }

    /// What the search has told since it was last asked. Whether it told anything.
    pub(super) fn hear_the_solver(&mut self) -> bool {
        if crate::GUESTS_ALONE {
            return false;
        }
        let mut heard = false;
        while let Some(came) = self.solver.work.as_ref().and_then(Work::next) {
            heard = true;
            match came {
                Came::Found(Some(found)) => self.solver.found = Some(found),
                Came::Found(None) => {
                    let why = self.shown().and_then(|g| turn_solve::refusal(g, g.state.active));
                    self.solver.problem = why.or_else(|| Some("There is nothing to solve here.".to_string()));
                }
                Came::Died(why) => self.solver.problem = Some(format!("The search failed: {why}")),
                Came::Over => self.solver.work = None,
            }
        }
        heard
    }

    /// `close()`: the search is over with, and what it found let go.
    pub(super) fn close_solver(&mut self) {
        self.solver = Solver::default();
    }

    /// `play()`: the line opened as a replay of its fork, unsaved. Whether it was.
    fn play_solved(&mut self) -> bool {
        let Some(found) = self.solver.found.clone() else { return false };
        match read_back(&found.game) {
            Ok(game) => {
                self.close_solver();
                self.open_game(&format!("Solved: turn {}", found.turn), &game)
            }
            Err(why) => {
                self.problem = Some(format!("The line could not be opened: {why}"));
                false
            }
        }
    }
}

/// The search begun and its dialog opened, once.
pub(super) fn open(app: &mut App, duels: &mut Duels) {
    if crate::GUESTS_ALONE {
        return;
    }
    duels.solve(app);
    let titled = |d: &dyn Dialog| d.title(app) == TITLE;
    if !app.top_dialog().is_some_and(titled) {
        app.open_dialog(SolveTurn);
    }
}

/// `SolveTurnDialog`.
struct SolveTurn;

fn labelled(kit: &Kit, label: &str, inside: Vec<Node>) -> Node {
    let mut said = vec![kit.label(label, false)];
    said.extend(inside);
    Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
}

/// `SolvedLine`: what it comes to, the line, and what it assumes.
fn solved(kit: &Kit, found: &Found) -> Vec<Node> {
    let mut line: Vec<Node> = Vec::new();
    if found.line.is_empty() {
        line.push(kit.words(turn_solve::nothing(found.complete), false, false));
    }
    for (i, step) in found.line.iter().enumerate() {
        let n = kit.label(&format!("{:0>2}", i + 1), true).outside(vec![Modifier::Width(kit.px(20.0))]);
        line.push(Node::row(kit.px(10.0), Bias::START, vec![n, kit.words(step, false, false)]));
    }
    if let Some(why) = &found.problem {
        line.push(kit.words(&format!("It could not be played out to the end: {why}"), false, false));
    }
    let searched = match (found.complete, found.line.is_empty()) {
        (true, _) => "Every line searched",
        (false, true) => "Not every line searched",
        (false, false) => "The search was cut short: the best line found",
    };
    let (moves, tables) = found.counted;
    let foot = vec![
        kit.words(ASSUMES, false, true),
        kit.label(&format!("{searched} \u{b7} {moves} moves \u{b7} {tables} tables"), true),
    ];
    vec![
        labelled(kit, "It comes to", vec![kit.words(&found.comes_to, false, false)]),
        Node::space(),
        labelled(kit, "The line", line),
        Node::space(),
        Node::column(0, Bias::START, foot).with(Modifier::FillMaxWidth),
    ]
}

impl Dialog for SolveTurn {
    fn title(&self, _: &App) -> String {
        TITLE.into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("The best whole turn the written effects allow, as the turn player sees the table.".into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let solver = &app.held::<Duels>()?.solver;
        let parts = match (&solver.problem, &solver.found) {
            (Some(problem), _) => vec![kit.words(problem, false, false)],
            (None, Some(found)) if !solver.running() => solved(kit, found),
            _ => vec![kit.words("Searching every line the written effects allow\u{2026}", false, false)],
        };
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let Some(duels) = app.held::<Duels>() else { return Vec::new() };
        let plain = ActionStyle::default;
        let mut row = Vec::new();
        if duels.solver.running() {
            row.push(kit.action("Stop", plain()).pressing(Press::new(STOP)));
        } else {
            let why = duels.solve_refusal(app);
            let style = ActionStyle { disabled: why.is_some(), ..plain() };
            let press = Press::new(AGAIN).unless(why.is_some(), why.as_deref());
            row.push(kit.action("Search again", style).pressing(press));
        }
        row.push(kit.action("Close", plain()).pressing(Press::new(CLOSE)));
        if !duels.solver.running() && duels.solver.found.as_ref().is_some_and(|f| f.plays) {
            let primary = ActionStyle { primary: true, ..plain() };
            row.push(kit.action("Play it as a replay", primary).pressing(Press::new(PLAY)));
        }
        row
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        app.with(|duels: &mut Duels, app| match name {
            STOP => {
                duels.solver.stop();
                After::Stays
            }
            AGAIN => {
                duels.solve(app);
                After::Stays
            }
            PLAY if duels.play_solved() => After::Closes,
            CLOSE => {
                duels.close_solver();
                After::Closes
            }
            _ => After::Stays,
        })
    }

    fn put_away(&mut self, app: &mut App) {
        app.with(|duels: &mut Duels, _| duels.close_solver());
    }
}
