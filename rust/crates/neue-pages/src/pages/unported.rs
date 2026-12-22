//! A page of the Kotlin app that is not here yet: its place in the window, and plain words for what is missing.

use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use crate::menus::Ask;
use crate::shell::{App, Command, Page, PageId, Room, not_here};

/// The page it stands in for.
pub(super) struct Unported(pub(super) PageId);

impl Page for Unported {
    fn id(&self) -> PageId {
        self.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: Room) -> Node {
        let grid = tokens().grid;
        let margin = kit.px(if app.builder.form.phone() { grid.phone_margin } else { grid.margin } as f32);
        Node::stack((Bias::START, Bias::START), vec![kit.words(&not_here(self.0.title()), false, false)])
            .with(Modifier::FillMaxSize)
            .with(Modifier::Padding(margin, kit.px(grid.line as f32), margin, margin))
    }

    fn commands(&self, app: &App, _here: bool) -> Vec<Command> {
        rows(self.0, app.builder.form.touch())
    }
}

/// What the palette offers of a page before it is here (`NeuePalette.kt`'s `pages`, on another page than their own), so its
/// list reads as Kotlin's does; each row says the page is not here yet. The page's own [`Page::commands`] takes their place
/// when it comes. Ai's rows wait for Ai.
fn rows(page: PageId, touch: bool) -> Vec<Command> {
    let act = |label: &str, action: DeskAction| Command::action(page.title(), label, action);
    let missing = |label: &'static str| {
        Command::new(page.title(), label, move |app: &mut App| app.missing(&format!("\u{201c}{label}\u{201d}")))
    };
    match page {
        PageId::Shootout => vec![
            act("Begin a session, or carry on", DeskAction::ShootoutStart),
            act("The results, or back to the trials", DeskAction::ShootoutResults),
        ],
        PageId::Mapper => {
            let mut rows = vec![
                act("Deal hands and map them", DeskAction::MapperRun).also(&["end boards", "combos"]),
                act("Map the starter table", DeskAction::MapperRunStarters).also(&["starters", "extenders"]),
                act("The library of end boards", DeskAction::MapperLibrary),
                act("The starter table", DeskAction::MapperStarters),
                act("Stress tests", DeskAction::MapperStress).also(&[
                    "stress",
                    "hand traps",
                    "interruptions",
                    "ash",
                    "play through",
                ]),
                act("Puzzles", DeskAction::MapperPuzzles).also(&["puzzle", "position", "lethal", "solve", "goal"]),
            ];
            if !touch {
                // The network is trained on a desk alone.
                rows.push(
                    act("Training: the network that orders the search", DeskAction::MapperTraining)
                        .also(&["train", "network", "gpu", "onnx", "ladder", "gate"]),
                );
            }
            rows.extend([
                act("Going first, or going second", DeskAction::MapperSide),
                act("More boards to a screen", DeskAction::MapperDenser).also(&["density", "compact", "overview"]),
                act("Fewer boards, each drawn larger", DeskAction::MapperLooser).also(&[
                    "density",
                    "comfortable",
                    "cards",
                ]),
                act("Order the boards", DeskAction::MapperOrder).also(&["sort", "most often", "shortest"]),
                act("The weights and filters", DeskAction::MapperTune).also(&["weights", "filters", "fine-tune"]),
                act("Compare with a change or another deck", DeskAction::MapperCompare)
                    .also(&["compare", "versions", "better", "swap", "without"]),
            ]);
            rows
        }
        PageId::World => {
            vec![missing("New world"), missing("Goldfish: how often the open deck reaches an end board")]
        }
        PageId::Duel => vec![
            Command::new("Duel", "Duel Companion \u{b7} life points, timer and cards", |app: &mut App| {
                app.asked.push(Ask::Companion);
            }),
            missing("New duel"),
            missing("Test hand: the builder's deck, one player"),
            missing("Replays: keep this duel, watch one again"),
        ],
        PageId::Present => vec![missing("New deck profile")],
        _ => Vec::new(),
    }
}
