//! Ai's misplays as lessons (`DuelReplay.kt`'s `LessonsDialog`): each the turn, what Ai played, the search's better way and why
//! in its numbers, with Keep and Not now. What is kept is a decision in the playbook of the deck Ai played; nothing is
//! written without the person's click.

use neue_core::duel::coach::misplay_lessons::Lesson;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::duels::Duels;
use super::library::ai_name;
use crate::shell::{After, App, Dialog};

const CLOSE: &str = "duel:lessons:close";
const ALL: &str = "duel:lessons:all";
const KEEP: &str = "duel:lessons:keep:";
const NOT_NOW: &str = "duel:lessons:not:";

struct Lessons {
    ai: String,
    left: Vec<Lesson>,
    said: Option<String>,
}

/// Opens it over the replay on the table.
pub(super) fn open(app: &mut App, duels: &Duels) {
    if crate::GUESTS_ALONE {
        return;
    }
    let (ai, left) = (ai_name(app).to_string(), duels.lessons(app));
    app.open_dialog(Lessons { ai, left, said: None });
}

impl Lessons {
    /// Lessons kept, and gone from here whatever came of it.
    fn keep(&mut self, app: &mut App, chosen: &[Lesson]) {
        self.said = Some(app.with(|duels: &mut Duels, app| duels.teach(app, chosen)));
        self.left.retain(|l| !chosen.iter().any(|c| c.at == l.at));
    }

    /// The lesson a press says by its place in the replay.
    fn called(&self, at: &str) -> Option<Lesson> {
        self.left.iter().find(|l| l.at == at).cloned()
    }
}

fn lesson(kit: &Kit, l: &Lesson) -> Node {
    let d = &l.draft;
    let or = |words: &Option<String>| words.clone().unwrap_or_default();
    let plain = ActionStyle::default;
    let row = vec![
        kit.action("Not now", plain()).pressing(Press::new(format!("{NOT_NOW}{}", l.at))),
        kit.action("Keep", plain()).pressing(Press::new(format!("{KEEP}{}", l.at))),
    ];
    let said = vec![
        kit.words(&or(&d.title), true, false),
        kit.words(&or(&d.situation), false, true),
        kit.words(&format!("Better: {}", or(&d.choice)), false, false),
        kit.words(&or(&d.why), false, true),
        Node::row(0, Bias::START, row).with(kit.flush_start()),
    ];
    Node::column(0, Bias::START, said).with(Modifier::FillMaxWidth)
}

impl Dialog for Lessons {
    fn title(&self, _: &App) -> String {
        format!("Teach {} from this duel", self.ai)
    }

    fn describes(&self, _: &App) -> Option<String> {
        let ai = &self.ai;
        Some(format!(
            "The review's search found these of {ai}'s own decisions a mistake or a blunder. Keep a lesson and it becomes \
             a decision in the playbook of the deck {ai} played, which it reads at the table when the same cards are in \
             play. The search's numbers are its estimate of the turn, not a proof: keep what you agree with."
        ))
    }

    fn width(&self) -> f32 {
        640.0
    }

    fn body(&self, kit: &Kit, _: &App, _room: i32) -> Option<Node> {
        let mut parts: Vec<Node> = self.said.iter().map(|said| kit.words(said, true, false)).collect();
        if self.left.is_empty() {
            parts.push(kit.words("Nothing left: every lesson is kept or put aside.", false, true));
        }
        parts.extend(self.left.iter().map(|l| lesson(kit, l)));
        let gap = kit.px(tokens().grid.line as f32);
        Some(Node::column(gap, Bias::START, parts).with(Modifier::FillMaxWidth))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let none = self.left.is_empty();
        let primary = ActionStyle { primary: true, disabled: none, ..ActionStyle::default() };
        let all = Press::new(ALL).unless(none, Some("Nothing left to keep"));
        vec![
            kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE)),
            kit.action(&format!("Keep all {}", self.left.len()), primary).pressing(all),
        ]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == CLOSE {
            return After::Closes;
        }
        if name == ALL {
            let all = self.left.clone();
            self.keep(app, &all);
        } else if let Some(one) = name.strip_prefix(KEEP).and_then(|at| self.called(at)) {
            self.keep(app, &[one]);
        } else if let Some(at) = name.strip_prefix(NOT_NOW) {
            self.left.retain(|l| l.at != at);
        }
        After::Stays
    }
}
