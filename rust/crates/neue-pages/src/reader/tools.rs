//! `Guide tools`, the reader's More (`BookReader.kt`): what can be done with a guide besides reading it.

use neue_core::ai::report::book::guide_book;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Along, Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::page::Reader;
use crate::menus::Ask;
use crate::shell::{After, App, Dialog, Drawn};

const CLOSE: &str = "tools:close";
const JSON: &str = "tools:json";

/// What needs Ai, which is not here yet.
pub fn not_here(app: &mut App, what: &str) {
    app.missing(what);
}

/// `Publish`: the person's own site is not here yet.
pub fn publish(app: &mut App) {
    app.missing("Your site");
}

/// The dialog, for the guide open now.
pub struct Tools {
    deck: String,
}

impl Tools {
    /// For `reader`'s guide.
    pub fn new(reader: &Reader, _: &Drawn<'_>) -> Self {
        Tools { deck: reader.deck.clone() }
    }
}

impl Dialog for Tools {
    fn title(&self, _: &App) -> String {
        "Guide tools".into()
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let line = |words: Vec<Node>| Node::flow(0, Along::At(Bias::START), 0, words).with(Modifier::FillMaxWidth);
        let action = |words: &str, name: &str| kit.action(words, ActionStyle::default()).pressing(Press::new(name));
        let export = Node::column(0, Bias::START, vec![kit.label("Export", true), line(vec![action("JSON", JSON)])]);
        Some(Node::column(kit.px(tokens().grid.line as f32), Bias::START, vec![export]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Close", ActionStyle::default()).pressing(Press::new(CLOSE))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == JSON {
            let text = super::shelf::read(app, &guide_book::path(&self.deck)).unwrap_or_default();
            app.asked.push(Ask::Keep { name: "guide.json".into(), text });
            return After::Stays;
        }
        After::Closes
    }
}
