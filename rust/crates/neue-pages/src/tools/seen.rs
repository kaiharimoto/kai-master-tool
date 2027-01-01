//! The deck on the builder, as Claude at the desk last saw it: it works beside the person, who opens another whenever they like, and what it changes is
//! to be the deck it looked at (B1848).

use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::ai::web::one_line;
use neue_core::ai::{ai_tools, tool_spec};
use neue_core::json::Object;
use neue_core::kotlin;

use crate::shell::App;

/// A deck on the builder, as somebody who works beside the person last saw it: its id, once it has one, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Its id.
    pub id: Option<String>,
    /// Its name.
    pub name: String,
}

impl Seen {
    /// The one there now.
    pub fn now(app: &App) -> Self {
        Self { id: app.builder.deck_id.clone(), name: app.builder.named() }
    }

    /// It as it is told: its name, and its id where it has one.
    pub fn called(&self) -> String {
        let name = one_line::quoted(&self.name, one_line::MAX);
        self.id.as_ref().map_or_else(|| name.clone(), |id| format!("{name} ({id})"))
    }

    /// Why what would change the deck on the builder is not done: it is another than this one (B1848).
    pub fn moved(&self, app: &App) -> Option<String> {
        let now = Self::now(app);
        // One that was never saved has its id from the save on.
        let same = self.id == now.id || self.id.is_none() && self.name == now.name;
        (!same).then(|| {
            format!(
                "Not done: {} is on the builder now, and you last saw {} there. Make the call again if it is meant for the one there now, or \
                 open the other with open_deck.",
                now.called(),
                self.called()
            )
        })
    }
}

/// Ai's tools that work on the deck on the builder, or write beside it, and are never told which: the others name theirs, or may. hunt/ai's `OPEN_ALONE`
/// in `policy.rs` is the same list for another question; where the two meet this one reads it, with `reader_guide` and `session_report` beside it.
const ON_THE_BUILDER: &[&str] = &[
    "edit_deck",
    "set_groups",
    "rename_deck",
    "save_deck",
    "undo",
    "reader_guide",
    "session_report",
    "deck_compare",
    "deck_ratios",
    "mapper_ablate",
    "mapper_stress",
    "mapper_preset",
    "match_request",
    "train_tune",
];
/// Those that read it, or put another there.
const SHOW_THE_BUILDER: &[&str] =
    &["app_state", "list_decks", "open_deck", "new_deck", "import_deck", "import_ygopro_deck", "export_deck"];

/// Whether a call that changes something works on whatever deck is on the builder.
fn on_the_builder(name: &str, input: &Object) -> bool {
    let unnamed = || tool_spec::string(input, "deck_id").is_none_or(|id| kotlin::is_blank(id) || id == "open");
    let takes = || {
        let spec = ai_tools::named(name).and_then(|spec| tool_spec::obj(&spec.schema, "properties"));
        spec.is_some_and(|fields| fields.get("deck_id").is_some()) && !super::policy::DECK_OF_ITS_OWN.contains(&name)
    };
    // A note of a deck's or its web's; one about the person or for Ai itself is of no deck.
    let noted = || {
        let scope = tool_spec::string(input, "scope").unwrap_or_default();
        name == "memory" && ["guide", "web", "deck"].contains(&scope) && tool_spec::string(input, "id").is_none()
    };
    ON_THE_BUILDER.contains(&name) || noted() || takes() && unnamed()
}

/// Whether a call writes there: some of these tools read by one action and write by another.
pub fn changes_the_builder(name: &str, input: &Object) -> bool {
    let reads = |spec| tool_tiers::tiers_of(spec, Some(input)) == [ToolTier::Read];
    on_the_builder(name, input) && !ai_tools::named(name).is_some_and(reads)
}

/// Whether Claude knows by a call, once it is answered, which deck is on the builder.
pub fn shows_the_builder(name: &str, input: &Object) -> bool {
    SHOW_THE_BUILDER.contains(&name) || on_the_builder(name, input)
}
