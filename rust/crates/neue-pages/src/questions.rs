//! The deck's questions (`Questions.kt`): what an opening hand must hold, counted exactly on every edit. They stand over the
//! groups, each going first and going second with what the last edit did to it; one is beside a card's copies at a copy
//! fewer and one more; the first is on the deck's row; and one is written in a dialog.

use std::cell::RefCell;

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::goal_count::{self, Odds, Over};
use neue_core::hand::hand_goal::{self, Ask, HandGoal};
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::world::goals;
use neue_kit::kit::{ActionStyle, Kit, Role};
use neue_kit::layout::{Along, Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;
use skia_safe::textlayout::TextAlign;

use crate::builder::BuilderState;
use crate::desk::Input;
use crate::groups::pct_bare;
use crate::library;
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, Field};

/// What a question's line begins with, and a new one.
pub const QUESTION: &str = "question:";
/// A new question.
pub const NEW: &str = "question-new";

/// `QUESTION_FIGURE`: a figure's column under `1st` and `2nd`.
const FIGURE: f32 = 32.0;
/// A column of the questions beside a card's copies.
const STEP: f32 = 56.0;

/// The questions as they were last counted, and the odds before the deck last changed.
#[derive(Default)]
pub struct Counted {
    /// What they were counted over: the deck, its groups, the questions and the pool.
    of: Option<(Deck, DeckGroups, Vec<HandGoal>, usize)>,
    odds: Vec<Option<Odds>>,
    /// What each says of the cards it names that the deck has none of.
    gone: Vec<String>,
    /// The deck the odds now are of, what they are, and what they were before it (`Since`).
    deck: Option<Deck>,
    now: Vec<(HandGoal, Option<f64>)>,
    before: Vec<(HandGoal, Option<f64>)>,
}

impl BuilderState {
    fn asking<T>(&self, ask: impl FnOnce(Over<'_>) -> T) -> T {
        let name = |id: CardId| self.cards.by_id(id).map(|card| card.name.clone());
        // A Main Deck card of the pool: one the deck has lost is counted as nought copies, and named (B601).
        let known = |said: &str| {
            let card = self.cards.by_name(said).filter(|card| kotlin::equals_ignore_case(&card.name, said));
            card.is_some_and(|card| card.required_section() == DeckSection::Main)
        };
        let known: Option<&dyn Fn(&str) -> bool> = Some(&known);
        ask(Over { main: &self.deck.main, groups: &self.groups.groups, name: &name, searchers: None, known })
    }

    /// What a question says of the cards it names that the deck has none of (`gone`); nothing where it has them all.
    fn gone(&self, goal: &HandGoal) -> String {
        let gone = self.asking(|over| goal_count::absent(goal, over));
        gone.iter().fold(String::new(), |said, name| said + " \u{b7} " + name + ": no copy in this deck")
    }

    /// Each question's odds over the deck as it stands, none for one whose condition no longer reads (`goalOdds`).
    fn questions(&self) -> Vec<Option<Odds>> {
        let mut kept = self.counted.borrow_mut();
        let pool = std::sync::Arc::as_ptr(&self.cards).addr();
        let (groups, goals) = (&self.groups.groups, &self.groups.goals);
        let same = |(deck, of, asked, from): &(Deck, DeckGroups, Vec<HandGoal>, usize)| {
            (deck, of, asked, *from) == (&self.deck, groups, goals, pool)
        };
        if !kept.of.as_ref().is_some_and(same) {
            kept.odds = goals.iter().map(|goal| self.asking(|over| goal_count::odds(goal, over).ok())).collect();
            kept.gone = goals.iter().map(|goal| self.gone(goal)).collect();
            kept.of = Some((self.deck.clone(), groups.clone(), goals.clone(), pool));
        }
        kept.odds.clone()
    }

    /// What each of `odds` was going first before the deck's last edit, while the questions have been in view.
    fn before(&self, odds: &[Option<Odds>]) -> Vec<Option<f64>> {
        let (kept, goals) = (&mut *self.counted.borrow_mut(), &self.groups.goals);
        let now = || goals.iter().zip(odds).map(|(goal, odds)| (goal.clone(), odds.map(|o| o.first))).collect();
        if kept.deck.as_ref() != Some(&self.deck) {
            kept.before = std::mem::replace(&mut kept.now, now());
            kept.deck = Some(self.deck.clone());
        } else if !kept.now.iter().map(|(goal, _)| goal).eq(goals) {
            // Asked, or asked otherwise, since the last edit: what it comes to now is what the next one is measured from (B602).
            kept.now = now();
        }
        // One asked otherwise since has nothing before it that is its own.
        let before = |goal: &HandGoal| kept.before.iter().find(|(was, _)| was == goal).and_then(|(_, odds)| *odds);
        goals.iter().map(before).collect()
    }

    /// The questions out of view: what they were before is forgotten with them.
    pub(crate) fn questions_away(&self) {
        let kept = &mut *self.counted.borrow_mut();
        (kept.deck, kept.now, kept.before) = (None, Vec::new(), Vec::new());
    }

    /// `goal` asked of the deck, in the place of the one with its id, as one step of undo.
    pub fn ask(&mut self, goal: &HandGoal) {
        self.update_goals(hand_goal::upsert(&self.groups.goals, goal));
    }

    /// `updateGoals`: the questions changed, as one step of undo.
    pub(crate) fn update_goals(&mut self, goals: Vec<HandGoal>) {
        if goals != self.groups.goals {
            self.push_groups_undo();
            self.groups.goals = goals;
        }
    }
}

/// `57 · 65`: going first, then going second.
pub(crate) fn pair(odds: &Odds) -> String {
    format!("{} \u{b7} {}", pct_bare(odds.first), pct_bare(odds.second))
}

/// To a tenth of a point, a half up, as Kotlin writes it.
fn tenths(p: f64) -> f64 {
    (p * 1000.0 + 0.5).floor() / 10.0
}

/// How far the odds moved, in points, signed; nothing where they did not.
fn moved(now: f64, before: Option<f64>) -> Option<String> {
    let by = tenths(now - before?);
    if by >= 0.1 {
        Some(format!("+{by:?}"))
    } else if by <= -0.1 {
        Some(format!("\u{2212}{:?}", -by))
    } else {
        None
    }
}

fn named<'a>(goal: &'a HandGoal, or: &'a str) -> &'a str {
    if kotlin::is_blank(&goal.name) { or } else { &goal.name }
}

/// Each question's name, and what it comes out at (`goalOdds`).
#[cfg(test)]
pub(crate) fn counted(state: &BuilderState) -> Vec<(String, Option<Odds>)> {
    state.groups.goals.iter().map(|goal| goal.name.clone()).zip(state.questions()).collect()
}

/// The deck's first question that can be counted, for its row (`headline`): `Opens 57 · 65`.
pub(crate) fn headline(state: &BuilderState) -> Option<String> {
    let counted = state.questions();
    let mut asked = state.groups.goals.iter().zip(&counted);
    asked.find_map(|(goal, odds)| odds.map(|odds| format!("{} {}", named(goal, "Question"), pair(&odds))))
}

/// Words in a column of their own, at its end or its start.
fn column(kit: &Kit, words: &str, (role, quiet): (Role, bool), width: f32, align: TextAlign) -> Node {
    let colour = if quiet { kit.colors.quiet } else { kit.colors.ink };
    kit.nu_text(words, role, colour, Some(1), align).with(Modifier::Width(kit.px(width)))
}

/// The questions over the groups (`QuestionsStrip`): their name, `trailing` at the end of its line, a line each, what a
/// question is for while the deck has none, and a new one.
pub(crate) fn strip(kit: &Kit, state: &BuilderState, trailing: Option<Node>) -> Node {
    let goals = &state.groups.goals;
    let mut head = vec![kit.section("Questions").weighted(1.0, true)];
    if !goals.is_empty() {
        head.extend(["1st", "2nd"].map(|w| column(kit, w, (Role::Label, true), FIGURE, TextAlign::Right)));
    }
    head.extend(trailing);
    let mut rows = vec![Node::row(0, Bias::CENTER, head)];
    if goals.is_empty() {
        let what = "Ask what an opening hand must hold \u{2014} a starter and a hand trap, no more than one brick \u{2014} \
                    and it is counted on every edit.";
        rows.push(kit.words(what, false, true));
    }
    let grid = tokens().grid;
    let counted = state.questions();
    let before = state.before(&counted);
    let gone = state.counted.borrow().gone.clone();
    for (((goal, odds), before), gone) in goals.iter().zip(counted).zip(before).zip(gone) {
        let name = named(goal, "A question");
        let name = if gone.is_empty() {
            kit.words_line(name, false, TextAlign::Left)
        } else {
            kit.words(&format!("{name}{gone}"), false, false)
        };
        let mut line = vec![name.weighted(1.0, true)];
        match odds {
            None => line.push(column(kit, "\u{2013}", (Role::Text, true), FIGURE * 2.0, TextAlign::Right)),
            Some(odds) => {
                line.extend(moved(odds.first, before).map(|step| kit.label(&step, true)));
                let figure = |p| column(kit, &pct_bare(p), (Role::Text, false), FIGURE, TextAlign::Right);
                line.extend([figure(odds.first), figure(odds.second)]);
            }
        }
        rows.push(Node::row(kit.px(grid.unit as f32), Bias::CENTER, line).outside(vec![
            Modifier::FillMaxWidth,
            Modifier::HeightIn(kit.px(grid.line as f32), INFINITY),
            Modifier::Press(Press::new(format!("{QUESTION}{}", goal.id)).caption("Edit")),
        ]));
    }
    let opens = ActionStyle { opens: true, ..ActionStyle::default() };
    rows.push(kit.action("New question", opens).pressing(Press::new(NEW)));
    Node::column(0, Bias::START, rows).with(Modifier::FillMaxWidth)
}

/// Each question with a copy of `card` fewer, as the deck is, and with one more (`InThisDeck`): the questions are of the
/// opening hand, so of a Main Deck card alone.
pub(crate) fn in_this_deck(kit: &Kit, state: &BuilderState, card: &Card) -> Option<Node> {
    let main = &state.deck.main;
    if card.required_section() != DeckSection::Main || state.groups.goals.is_empty() {
        return None;
    }
    // The copy the deck holds, by whichever printing it holds it as.
    let printings = card.passcodes();
    let id = main.iter().rev().find(|id| printings.contains(id)).copied().unwrap_or(card.id);
    let goals = &state.groups.goals;
    let steps: Vec<_> =
        goals.iter().filter_map(|g| state.asking(|over| goal_count::steps(g, id, over).ok()).map(|s| (g, s))).collect();
    if steps.is_empty() {
        return None;
    }
    let cell = |words: &str, role, quiet| column(kit, words, (role, quiet), STEP, TextAlign::Left);
    let mut head = vec![kit.section("Questions").weighted(1.0, true)];
    head.extend(["\u{2212}1", "Now", "+1"].map(|words| cell(words, Role::Label, true)));
    let mut rows = vec![Node::row(0, Bias::CENTER, head)];
    for (goal, at) in steps {
        let mut line = vec![kit.words_line(named(goal, "A question"), false, TextAlign::Left).weighted(1.0, true)];
        let odds = [at.less.as_ref(), Some(&at.now), Some(&at.more)];
        line.extend(odds.map(|odds| cell(&odds.map(pair).unwrap_or_default(), Role::Text, false)));
        rows.push(Node::row(0, Bias::CENTER, line));
    }
    let foot = format!(
        "Going first \u{b7} going second, in a Main Deck of {}; \u{2212}1 and +1 change its size, as the stepper does.",
        main.len()
    );
    rows.push(kit.words(&foot, false, true));
    Some(Node::column(kit.px(6.0), Bias::START, rows))
}

const NAME: &str = "goal:name";
const CONDITION: &str = "goal:condition";
/// What a group's five asks begin with, then its place among the groups and the ask's among the five.
const ASK: &str = "goal:ask:";
const ADD: &str = "goal:add:";
const CANCEL: &str = "goal:cancel";
const DELETE: &str = "goal:delete";
const SAVE: &str = "goal:save";

/// The question called `id` opened to be edited, or a new one (`openGoal`, `newGoal`).
pub fn write(app: &mut App, id: Option<&str>) {
    let kept = id.and_then(|id| app.builder.groups.goals.iter().find(|goal| goal.id == id)).cloned();
    let stored = kept.is_some();
    let goal = kept.unwrap_or_else(|| HandGoal::blank(&format!("q-{}", library::new_id().replace('-', ""))));
    app.open_dialog(Goal { asked: goal, stored, writing: None, said: RefCell::new(None) });
}

/// A question, and the deck and the groups it is counted over.
type Asked = (HandGoal, Deck, DeckGroups);

/// What a question comes out at, or why it cannot be counted.
type Said = Result<Option<Odds>, String>;

/// A question being written (`GoalDialog`): its name, an ask a group, a condition, and what it comes out at as it is.
struct Goal {
    asked: HandGoal,
    stored: bool,
    writing: Option<Writing>,
    /// What it came to when it was last counted, and the question, the deck and the groups that was of: the deck may be
    /// edited in the other window while it is open.
    said: RefCell<Option<(Asked, Said)>>,
}

impl Goal {
    fn comes_to(&self, state: &BuilderState) -> Said {
        let mut said = self.said.borrow_mut();
        let now = (&self.asked, &state.deck, &state.groups.groups);
        if said.as_ref().is_none_or(|((goal, deck, groups), _)| (goal, deck, groups) != now) {
            let counted = state.asking(|over| match goal_count::problem(&self.asked, over) {
                Some(why) => Err(why),
                None => Ok(goal_count::odds(&self.asked, over).ok()),
            });
            *said = Some(((now.0.clone(), now.1.clone(), now.2.clone()), counted));
        }
        said.as_ref().map_or(Ok(None), |(_, said)| said.clone())
    }

    /// The groups that may be asked of, and the cards in none.
    fn asked_of(app: &App) -> Vec<(String, String)> {
        let mut of: Vec<(String, String)> =
            app.builder.groups.groups.ordered().into_iter().map(|g| (g.id.clone(), g.name.clone())).collect();
        if !of.is_empty() {
            of.push((hand_goal::UNGROUPED.into(), goal_count::UNGROUPED.into()));
        }
        of
    }

    fn takes(&mut self, input: &Input<'_>) -> bool {
        let Some(writing) = &mut self.writing else { return false };
        match writing.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => {
                let words = writing.field.text().to_string();
                if writing.name == NAME { self.asked.name = words } else { self.asked.condition = words }
            }
        }
        true
    }
}

impl Dialog for Goal {
    fn title(&self, _: &App) -> String {
        if self.stored { "Edit the question".into() } else { "A new question".into() }
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "What an opening hand must hold, counted exactly over the Main Deck going first (five cards) and going \
                     second (six).";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        560.0
    }

    fn body(&self, kit: &Kit, app: &App, _: i32) -> Option<Node> {
        let field = |name: &str, label: &str, value: &str, placeholder: &str| {
            let (said, caret) = parts::written(self.writing.as_ref(), name, value);
            let field = kit.field_typed(said, Some(label), placeholder, caret, None);
            field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(name))])
        };
        let mut form = vec![field(NAME, "Name", &self.asked.name, "\u{201c}Opens\u{201d}, \u{201c}No brick\u{201d}")];
        let asked_of = Self::asked_of(app);
        if !asked_of.is_empty() {
            let mut rows = vec![kit.section("Each group")];
            rows.extend(asked_of.iter().enumerate().map(|(i, (id, name))| {
                let now = self.asked.ask(id);
                let asks = Ask::ENTRIES.iter().enumerate().map(|(n, ask)| {
                    let press = Press::new(format!("{ASK}{i}:{n}"));
                    kit.chosen_word(ask.label(), *ask == now, *ask == now).pressing(press)
                });
                let name = kit.words_line(name, false, TextAlign::Left);
                if kit.large() {
                    return Node::column(0, Bias::START, vec![name, kit.across(0, asks.collect())]);
                }
                Node::row(
                    kit.px(8.0),
                    Bias::CENTER,
                    vec![name.weighted(1.0, true), Node::row(0, Bias::CENTER, asks.collect())],
                )
            }));
            form.push(Node::column(0, Bias::START, rows));
        }
        let label = "Or a condition, for overlap, or and at most";
        let mut condition = vec![field(CONDITION, label, &self.asked.condition, goals::EXAMPLE)];
        if !asked_of.is_empty() {
            // Each group's name adds it, the first flush with the field above.
            let groups = &asked_of[..asked_of.len() - 1];
            let names = groups.iter().enumerate().map(|(i, (_, name))| {
                kit.action(name, ActionStyle::default()).pressing(Press::new(format!("{ADD}{i}")).caption("Add"))
            });
            condition.push(Node::flow(0, Along::Start, 0, names.collect()).outside(vec![kit.flush_start()]));
            let how =
                "A group's name adds it; write | for or, <=1 for at most, a card by its name, any(a, b)>=1 for either.";
            condition.push(kit.words(how, false, true));
        }
        form.push(Node::column(0, Bias::START, condition));
        let full = |p: f64| format!("{:?} %", tenths(p));
        form.push(match self.comes_to(&app.builder) {
            Err(why) => kit.words(&why, false, false),
            Ok(Some(odds)) if !self.asked.is_empty() => {
                let gone = app.builder.gone(&self.asked);
                let words = format!("{} going first \u{b7} {} going second{gone}", full(odds.first), full(odds.second));
                kit.words(&words, true, false)
            }
            Ok(_) => kit.words("Ask something to see what it comes out at.", false, true),
        });
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let problem = self.comes_to(&app.builder).err();
        let off = self.asked.is_empty() || problem.is_some();
        let why = problem.unwrap_or_else(|| "Ask something of a group, or write a condition".into());
        let style = ActionStyle { primary: true, disabled: off, ..ActionStyle::default() };
        let plain = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
        let mut actions = Vec::new();
        if self.stored {
            actions.push(plain("Delete the question", DELETE));
        }
        actions.push(plain("Cancel", CANCEL));
        actions.push(kit.action("Save the question", style).pressing(Press::new(SAVE).unless(off, Some(&why))));
        actions
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            NAME => self.writing = Some(Writing::new(NAME, &self.asked.name, false)),
            CONDITION => self.writing = Some(Writing::new(CONDITION, &self.asked.condition, false)),
            CANCEL => return After::Closes,
            DELETE => {
                let left = app.builder.groups.goals.iter().filter(|goal| goal.id != self.asked.id).cloned().collect();
                app.builder.update_goals(left);
                return After::Closes;
            }
            SAVE => {
                let goal = HandGoal { name: kotlin::trim(&self.asked.name).to_string(), ..self.asked.clone() };
                app.builder.ask(&goal);
                return After::Closes;
            }
            _ => {
                let of = Self::asked_of(app);
                if let Some((group, ask)) = name.strip_prefix(ASK).and_then(|at| at.split_once(':')) {
                    let group = group.parse::<usize>().ok().and_then(|i| of.get(i));
                    let ask = ask.parse::<usize>().ok().and_then(|n| Ask::ENTRIES.get(n));
                    if let (Some((id, _)), Some(ask)) = (group, ask) {
                        self.asked = self.asked.with(id, *ask);
                    }
                } else if let Some((_, group)) =
                    name.strip_prefix(ADD).and_then(|at| at.parse::<usize>().ok()).and_then(|i| of.get(i))
                {
                    let clause = format!("\"{group}\">=1");
                    let said = &self.asked.condition;
                    self.asked.condition =
                        if kotlin::is_blank(said) { clause } else { format!("{} & {clause}", kotlin::trim_end(said)) };
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.takes(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.takes(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_step_is_said_to_a_tenth_and_only_when_it_is_one() {
        assert_eq!(moved(0.5, None), None);
        assert_eq!(moved(0.512, Some(0.5)).as_deref(), Some("+1.2"));
        assert_eq!(moved(0.496, Some(0.5)).as_deref(), Some("\u{2212}0.4"));
        assert_eq!(moved(0.51247, Some(0.5)).as_deref(), Some("+1.2"), "a half up, and no less than a half");
        assert_eq!(moved(0.6, Some(0.5)).as_deref(), Some("+10.0"));
        assert_eq!((moved(0.5, Some(0.5)), moved(0.5004, Some(0.5))), (None, None));
    }
}
