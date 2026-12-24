//! The Puzzles tab (`PuzzleTab.kt`): the positions saved from the Duel page beside the one chosen, its answer, and the ways
//! back to that page; and *Save as puzzle*, the dialog that page opens.

use neue_core::duel::ai::brief;
use neue_core::duel::mapper::puzzle::board_goal::{self, Kind};
use neue_core::duel::mapper::puzzle::map_puzzle::{self, MapPuzzle};
use neue_core::duel::mapper::puzzle::puzzle_solve::{self, Verdict};
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{BODY, SUITE_BODY, Sheet};
use crate::cursor;
use crate::desk::Input;
use crate::mapper::puzzles::{self, Puzzles};
use crate::pages::duel::duels::Duels;
use crate::pages::sheet::{GOES, PLAIN, PRIMARY};
use crate::parts::{self, Writing, Wrote};
use crate::shell::{After, App, Dialog, PageId};

/// Every press of the tab.
pub(super) const PUZZLE: &str = "mapper:puzzle:";
const ROW: &str = "mapper:puzzle:row:";
const TO_DUEL: &str = "mapper:puzzle:duel";
const POSITION: &str = "mapper:puzzle:position";
const LINE: &str = "mapper:puzzle:line";
const SOLVE: &str = "mapper:puzzle:solve";
const STOP: &str = "mapper:puzzle:stop";
const RENAME: &str = "mapper:puzzle:rename";
const RENAMED: &str = "mapper:puzzle:renamed";
const KEEP_NAME: &str = "mapper:puzzle:as-it-was";
const DELETE: &str = "mapper:puzzle:delete";
/// The name being given.
pub(super) const TITLE_FIELD: &str = "mapper:in:puzzle";

/// Whether a press puts the keys in the name's field.
pub(super) fn names(press: &str) -> bool {
    press == RENAME
}

/// The name typed kept, or let go.
pub(super) fn renamed(app: &mut App, keep: bool) {
    app.with(|z: &mut Puzzles, _| {
        if let Some((id, title)) = z.renaming.take()
            && keep
        {
            z.rename(&id, &title);
        }
    });
}

/// `stepPuzzle(h, by)`: the puzzle above or below the one on show.
pub(super) fn step(app: &mut App, by: isize) {
    app.with(|z: &mut Puzzles, _| {
        let Some(shown) = z.chosen().map(|p| p.id.clone()) else { return };
        let at = z.all().iter().position(|p| p.id == shown).unwrap_or(0);
        let next = at.saturating_add_signed(by).min(z.all().len() - 1);
        z.selected = Some(z.all()[next].id.clone());
    });
}

/// The one on show opened on the duel's page: the line that solves it, where one was found since the app opened, else the
/// position.
pub(super) fn open(app: &mut App) {
    let Some(z) = app.held::<Puzzles>() else { return };
    let Some(id) = z.chosen().map(|p| p.id.clone()) else { return };
    if z.plays(&id) { puzzles::play_line(app, &id) } else { puzzles::open_position(app, &id) }
}

/// The one on show solved.
pub(super) fn solve(app: &mut App) {
    chose(app, SOLVE);
}

/// What a press on the tab does. Whether it was one of its.
pub(super) fn chose(app: &mut App, name: &str) -> bool {
    let chosen = app.held::<Puzzles>().and_then(|z| z.chosen()).map(|p| (p.id.clone(), p.title.clone()));
    let Some((id, title)) = chosen else {
        if name == TO_DUEL {
            app.go(PageId::Duel, None);
        }
        return name == TO_DUEL;
    };
    match name {
        POSITION => puzzles::open_position(app, &id),
        LINE => puzzles::play_line(app, &id),
        SOLVE => app.with(|z: &mut Puzzles, app| z.solve(app, &id)),
        STOP => app.with(|z: &mut Puzzles, _| z.stop()),
        RENAME => app.with(|z: &mut Puzzles, _| z.renaming = Some((id, title))),
        RENAMED => renamed(app, true),
        KEEP_NAME => renamed(app, false),
        DELETE => app.with(|z: &mut Puzzles, _| z.delete(&id)),
        _ => {
            let Some(row) = name.strip_prefix(ROW) else { return false };
            app.with(|z: &mut Puzzles, _| {
                z.renaming = z.renaming.take().filter(|(id, _)| id == row);
                z.selected = Some(row.to_string());
            });
        }
    }
    true
}

impl Sheet<'_> {
    /// `PuzzlesTab`.
    pub fn puzzles_tab(&self) -> Node {
        let Some(z) = self.app.held::<Puzzles>() else { return Node::space() };
        let chosen = z.chosen();
        let Some(chosen) = chosen else {
            let line = "Save a position from the Duel page — the duel in play, a replay at its step, a DuelingBook replay \
                        — with Table › Save as puzzle, and a goal: lethal, their field clear, no answer left, or a \
                        board to end on. The search solves it against every card of theirs you could see.";
            let act = self.flush(self.act("Go to the Duel page", GOES, TO_DUEL));
            let mut parts = vec![parts::empty_in(self.kit, "No puzzles yet.", line, Some(act), 0.0)];
            if z.unreadable > 0 {
                let were = if z.unreadable == 1 { " was" } else { "s were" };
                parts.push(self.quiet(&format!(
                    "{} puzzle file{were} written by a newer version: update the app to read them.",
                    z.unreadable
                )));
            }
            let pad = if self.phone { 16.0 } else { 32.0 };
            let page = self.padded(self.column(0.0, parts), pad, pad);
            return self.scrolled(page, BODY).outside(vec![Modifier::FillMaxWidth]);
        };
        let rows = z.all().iter().map(|p| self.puzzle_row(z, p, p.id == chosen.id));
        if self.phone {
            let mut parts: Vec<Node> = rows.collect();
            parts.push(self.gap(tokens().grid.line as f32 / 2.0));
            parts.extend(self.puzzle_view(z, chosen));
            let page = self.scrolled(self.padded(self.column(12.0, parts), 16.0, 16.0), BODY);
            return page.outside(vec![Modifier::FillMaxWidth]);
        }
        let words = "Positions saved from the Duel page, each with its goal. Table › Save as puzzle adds one.";
        let mut list = vec![self.label("Your puzzles"), self.quiet(words)];
        list.extend(rows);
        if z.unreadable > 0 {
            list.push(self.quiet(&format!("{} written by a newer version, left as they are.", z.unreadable)));
        }
        let pane = |parts: Vec<Node>, gap: f32, pad: f32, name: &str| {
            let pad = self.px(pad);
            let inside = self.column(gap, parts).outside(vec![Modifier::Padding(pad, pad, pad, pad)]);
            self.scrolled(inside, name)
        };
        let panes = vec![
            pane(list, 12.0, 20.0, SUITE_BODY).outside(vec![Modifier::Width(self.px(300.0))]),
            pane(self.puzzle_view(z, chosen), 16.0, 24.0, BODY).weighted(1.0, true),
        ];
        // Panes a gutter apart, no rule between them.
        Node::row(self.px(tokens().grid.gutter as f32), Bias::START, panes).with(Modifier::FillMaxSize)
    }

    fn goal(&self, puzzle: &MapPuzzle) -> String {
        puzzle.goal.words(&|code| puzzles::name(&self.app.builder.cards, code))
    }

    /// `PuzzleRow`: its title, its goal, and where its last solve stands.
    fn puzzle_row(&self, z: &Puzzles, puzzle: &MapPuzzle, chosen: bool) -> Node {
        let title = if chosen { self.medium(&puzzle.title, Some(2)) } else { self.lines(&puzzle.title, false, 2) };
        let said = vec![title, self.lines(&self.goal(puzzle), false, 2), self.faint(&self.verdict(z, puzzle))];
        let down = self.px(8.0);
        let mark = cursor::focus_mark(self.kit, chosen);
        let mark = mark.outside(vec![Modifier::Padding(0, self.px(4.0), self.px(8.0), 0)]);
        let row = Node::row(0, Bias::START, vec![mark, self.column(4.0, said).weighted(1.0, true)]);
        row.outside(vec![
            Modifier::FillMaxWidth,
            Modifier::Press(Press::new(format!("{ROW}{}", puzzle.id)).caption("Show")),
            Modifier::Padding(0, down, 0, down),
        ])
    }

    /// `verdictTag`.
    fn verdict(&self, z: &Puzzles, puzzle: &MapPuzzle) -> String {
        if z.solving() == Some(&puzzle.id) {
            return "Solving\u{2026}".to_string();
        }
        let Some(answer) = &puzzle.answer else { return "Not solved yet".to_string() };
        let all = [Verdict::Solved, Verdict::None, Verdict::Unknown];
        let words = all.into_iter().find(|v| v.name() == answer.verdict).map_or("Not solved yet", Verdict::words);
        let end = if z.stale(self.app, puzzle) { " · effects changed" } else { "" };
        format!("{words}{end}")
    }

    /// `PuzzleView`: the position and goal, the answer, and the ways to the Duel page.
    fn puzzle_view(&self, z: &Puzzles, p: &MapPuzzle) -> Vec<Node> {
        let mut parts = Vec::new();
        if let Some((_, typed)) = z.renaming.as_ref().filter(|(id, _)| *id == p.id) {
            let width = Modifier::WidthIn(0, self.px(360.0));
            parts.push(self.row(
                8.0,
                vec![
                    self.field(TITLE_FIELD, typed, None, "", width),
                    self.act("Cancel", PLAIN, KEEP_NAME),
                    self.act("Keep", PRIMARY, RENAMED),
                ],
            ));
        } else {
            parts.push(self.title(&p.title, 2));
        }
        parts.push(self.words(&format!("Goal: {}, by the end of the turn.", self.goal(p))));
        parts.push(self.words(&map_puzzle::position(p)));
        let known = if p.knows == brief::FULL { "both seats' cards known" } else { "their hidden cards unknown" };
        let from = Some(p.from.as_str()).filter(|from| !kotlin::is_blank(from));
        parts.push(self.quiet(&from.into_iter().chain([known]).collect::<Vec<_>>().join(" · ")));
        parts.push(self.flush(self.flow((8.0, 8.0), self.puzzle_actions(z, p))));
        if let Some(problem) = z.problem.as_ref().filter(|_| z.selected.as_ref().is_none_or(|id| *id == p.id)) {
            parts.push(self.medium(problem, None));
        }
        parts.push(self.gap(tokens().grid.line as f32 / 2.0));
        if let Some(a) = &p.answer {
            parts.extend([self.label("The answer"), self.words(&puzzle_solve::words(a))]);
            if z.stale(self.app, p) {
                let words = "The written effects of these cards have changed since: solve again for an answer that \
                             holds now.";
                parts.push(self.medium(words, None));
            }
            for (i, step) in a.line.iter().enumerate() {
                let n = self.faint(&format!("{:02}", i + 1)).outside(vec![Modifier::Width(self.px(20.0))]);
                // Their moves are the other seat's: quiet, as the other seat's lines in a log are.
                let step = self.kit.words(step, false, step.starts_with("They: "));
                parts.push(Node::row(self.px(10.0), Bias::START, vec![n, step.weighted(1.0, false)]));
            }
            if !a.line.is_empty() && !z.solved_now(&p.id) {
                parts.push(self.quiet("Solve again to play the line on the Duel page."));
            }
            let searched = if a.complete { "Every line searched" } else { "Cut short" };
            parts.push(self.faint(&format!("{searched} · {} moves · {} tables", a.moves, a.positions)));
        } else {
            parts.push(self.quiet(
                "Not solved yet. Solve searches every line the written effects allow from here, with their cards \
                 answering at the worst moment.",
            ));
        }
        parts.push(self.quiet(&puzzle_solve::assumes(p)));
        let row = self.row(0.0, vec![self.act("Rename", PLAIN, RENAME), self.act("Delete", PLAIN, DELETE)]);
        parts.push(self.flush(row.outside(vec![Modifier::Padding(0, self.px(8.0), 0, 0)])));
        parts
    }

    fn puzzle_actions(&self, z: &Puzzles, p: &MapPuzzle) -> Vec<Node> {
        let mut row = vec![self.act("Open the position", GOES, POSITION)];
        if z.plays(&p.id) {
            row.push(self.act("Play the line", GOES, LINE));
        }
        if z.solving() == Some(&p.id) {
            row.push(self.kit.working("Solving", None));
            row.push(self.unless("Stop", PLAIN, STOP, z.stopping().then_some("Stopping")));
        } else {
            let other = z.solving().map(|_| "Another puzzle is being solved.".to_string());
            let why = puzzle_solve::refusal(p).or(other);
            let words = if p.answer.is_none() { "Solve" } else { "Solve again" };
            row.push(self.unless(words, PRIMARY, SOLVE, why.as_deref()));
        }
        row
    }
}

const SAVE: &str = "puzzle:save";
const CANCEL: &str = "puzzle:cancel";
const KIND: &str = "puzzle:kind:";
const COUNT: &str = "puzzle:count:";
const NAME: &str = "puzzle:in:name";

/// *Save as puzzle* (`SavePuzzleDialog`): the table on show kept with a goal and a name.
pub(crate) struct SavePuzzle {
    name: String,
    kind: Kind,
    count: i32,
    writing: Option<Writing>,
}

/// It opened over the duel on the table.
pub fn save(app: &mut App) {
    if crate::GUESTS_ALONE {
        return;
    }
    if !app.dialog_is::<SavePuzzle>() {
        app.open_dialog(SavePuzzle { name: String::new(), kind: board_goal::KINDS[0], count: 2, writing: None });
    }
}

impl SavePuzzle {
    fn wrote(&mut self, input: &Input<'_>) -> bool {
        let Some(w) = &mut self.writing else { return false };
        match w.takes(input) {
            Wrote::Nothing => return false,
            Wrote::Moved => {}
            Wrote::Done => self.writing = None,
            Wrote::Changed => self.name = w.field.text().to_string(),
        }
        true
    }
}

impl Dialog for SavePuzzle {
    fn title(&self, _: &App) -> String {
        "Save as puzzle".into()
    }

    fn describes(&self, _: &App) -> Option<String> {
        let words = "The table as it stands, kept with a goal for the seat whose turn it is. Solve it on the Mapper's \
                     Puzzles tab.";
        Some(words.into())
    }

    fn width(&self) -> f32 {
        520.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: i32) -> Option<Node> {
        let act = |words: &str, on: bool, name: String| {
            let style = ActionStyle { toggled: Some(on), ..PLAIN };
            let press = Press::new(name).caption("Choose");
            kit.action(words, style).pressing(press).outside(vec![kit.flush_start()])
        };
        let mut form = Vec::new();
        form.extend(puzzles::save_refusal(app).map(|why| kit.words(&why, true, false)));
        let turn = app.held::<Duels>().and_then(Duels::shown).map(|g| format!("Turn {}", g.state.turn));
        let (said, caret) = parts::written(self.writing.as_ref(), NAME, &self.name);
        let field = kit.field_typed(said, Some("Its name"), &turn.unwrap_or_default(), caret, None);
        form.push(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(NAME))]).named(NAME));
        let mut goals = vec![kit.label("The goal, by the end of the turn", false)];
        for kind in board_goal::KINDS {
            let words = kind.words.replace(" N ", &format!(" {} ", self.count));
            goals.push(act(&words, kind.key == self.kind.key, format!("{KIND}{}", kind.key)));
        }
        form.push(Node::column(0, Bias::START, goals));
        if self.kind.counted {
            let one = |n: i32| {
                let on = n == self.count;
                kit.chosen_word(&n.to_string(), on, on).pressing(Press::new(format!("{COUNT}{n}")))
            };
            let row = Node::row(0, Bias::CENTER, (1..=5).map(one).collect()).outside(vec![kit.flush_start()]);
            form.push(Node::column(0, Bias::START, vec![kit.label("At least", false), row]));
        }
        form.push(kit.words("What the search will know of their cards is what you see of them now.", false, true));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, form).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, app: &App) -> Vec<Node> {
        let why = puzzles::save_refusal(app);
        let style = ActionStyle { disabled: why.is_some(), ..PRIMARY };
        vec![
            kit.action("Cancel", PLAIN).pressing(Press::new(CANCEL)),
            kit.action("Save puzzle", style).pressing(Press::new(SAVE).unless(why.is_some(), why.as_deref())),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        self.writing = None;
        match name {
            CANCEL => return After::Closes,
            SAVE => {
                let goal = board_goal::of(self.kind.key, self.count, None);
                if goal.is_some_and(|goal| puzzles::save(app, goal, &self.name)) {
                    return After::Closes;
                }
            }
            NAME => self.writing = Some(Writing::new(NAME, &self.name, false)),
            _ => {
                if let Some(key) = name.strip_prefix(KIND) {
                    self.kind = board_goal::KINDS.into_iter().find(|k| k.key == key).unwrap_or(self.kind);
                } else if let Some(n) = name.strip_prefix(COUNT).and_then(|n| n.parse().ok()) {
                    self.count = n;
                }
            }
        }
        After::Stays
    }

    fn typed(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Typed(words))
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        self.wrote(&Input::Key(key, false, false, false))
    }

    fn said(&mut self, _: &mut App, words: &str) -> bool {
        self.wrote(&Input::Query(words))
    }

    fn edits(&mut self, change: &mut dyn FnMut(&mut crate::shell::Field)) -> bool {
        parts::edits(&mut self.writing, change)
    }

    fn field(&self) -> Option<&str> {
        self.writing.as_ref().map(|w| w.field.text())
    }
}
