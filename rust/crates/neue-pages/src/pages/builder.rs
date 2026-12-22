//! The builder (`BuilderPage.kt`, `BuilderBar.kt`) as the window's first page: what [`crate::builder`] draws and
//! [`crate::desk`] does, through the seam.

use neue_kit::kit::Kit;
use neue_kit::layout::Node;

use crate::builder;
use crate::desk::{Input, Outcome, View};
use crate::shell::{App, Bar, Drawn, Page, PageId, Room};

/// The builder. Its state is the app's own ([`App::builder`], [`App::desk`]), which every page may read.
pub(super) struct Builder;

impl Page for Builder {
    fn id(&self) -> PageId {
        PageId::Builder
    }

    fn body(&self, kit: &Kit, app: &App, room: Room) -> Node {
        builder::body(kit, &app.builder, &app.faces, (room.width, room.height))
    }

    fn bar<'a>(&'a self, kit: &'a Kit, app: &'a App, room: Room) -> Bar<'a> {
        Bar::Own {
            // The deck's name stands on the deck's own edge (NEUE-UI §7).
            edge: Some(room.left + app.builder.frame().map_or(0, |frame| frame.deck_left + frame.inset)),
            items: Box::new(move |room| builder::bar(kit, &app.builder, room)),
            switches: true,
        }
    }

    fn phone_bar(&self, kit: &Kit, app: &App) -> Option<Vec<Node>> {
        Some(builder::phone_bar(kit, &app.builder))
    }

    fn over(&self, kit: &Kit, app: &App, window: (i32, i32)) -> Vec<Node> {
        builder::over(kit, &app.builder, &app.faces, window)
    }

    fn input(&mut self, app: &mut App, drawn: &Drawn<'_>, input: Input<'_>, time: i64) -> Outcome {
        let Some(frame) = app.builder.frame() else { return Outcome::default() };
        app.desk.dispatch(&mut app.builder, &View { page: drawn.placed, frame: &frame }, input, time)
    }

    fn settle(&mut self, app: &mut App, drawn: &Drawn<'_>) -> bool {
        let Some(frame) = app.builder.frame() else { return false };
        app.desk.settle(&mut app.builder, &View { page: drawn.placed, frame: &frame })
    }

    fn waits(&self, app: &App) -> bool {
        app.desk.pressing()
    }
}
