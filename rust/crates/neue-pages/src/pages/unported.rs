//! A page of the Kotlin app that is not here yet: its place in the window, and plain words for what is missing.

use neue_kit::kit::Kit;
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::tokens::tokens;

use crate::shell::{App, Page, PageId, Room};

/// The page it stands in for.
pub(super) struct Unported(pub(super) PageId);

impl Page for Unported {
    fn id(&self) -> PageId {
        self.0
    }

    fn body(&self, kit: &Kit, app: &App, _room: Room) -> Node {
        let grid = tokens().grid;
        let margin = kit.px(if app.builder.form.phone() { grid.phone_margin } else { grid.margin } as f32);
        let words = format!("{} is not in this version yet. The app you have now has it.", self.0.title());
        Node::stack((Bias::START, Bias::START), vec![kit.words(&words, false, false)])
            .with(Modifier::FillMaxSize)
            .with(Modifier::Padding(margin, kit.px(grid.line as f32), margin, margin))
    }
}
