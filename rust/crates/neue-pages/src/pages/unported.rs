//! A page of the Kotlin app that is not here yet: its place in the window, and plain words for what is missing.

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

    fn commands(&self, _app: &App, _here: bool) -> Vec<Command> {
        rows(self.0)
    }
}

/// What the palette offers of a page before it is here (`NeuePalette.kt`'s `pages`, on another page than their own), so its
/// list reads as Kotlin's does; each row says the page is not here yet. The page's own [`Page::commands`] takes their place
/// when it comes. Ai's rows wait for Ai.
fn rows(page: PageId) -> Vec<Command> {
    let missing = |label: &'static str| {
        Command::new(page.title(), label, move |app: &mut App| app.missing(&format!("\u{201c}{label}\u{201d}")))
    };
    match page {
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
