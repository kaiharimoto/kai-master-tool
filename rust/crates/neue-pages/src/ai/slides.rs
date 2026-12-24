//! Ai on Present (`AiState.buildPresentation`, `AiState.restyle`): a conversation of its own, opened with what the person said
//! in a dialog there, that builds the open talk's slides or changes their look.

use neue_core::ai::chat::{MODE_PRESENT, MODE_RESTYLE};
use neue_core::present::ai::present_brief::PresentBrief;
use neue_core::present::ai::restyle_brief::RestyleBrief;

use super::review;
use super::state::AiState;
use crate::shell::App;

/// The slides built as `brief` says.
pub fn build(app: &mut App, brief: &PresentBrief) {
    opens(app, MODE_PRESENT, &brief.message(), false);
}

/// The look changed as `brief` says, and the pictures in the box sent with it.
pub fn restyle(app: &mut App, brief: &RestyleBrief) {
    opens(app, MODE_RESTYLE, &brief.message(), true);
}

/// The panel open, and in it the conversation; with no connection only the panel, which says how one is made.
fn opens(app: &mut App, mode: &str, words: &str, pictures: bool) {
    app.update_settings(|s| s.ai.panel_open = true);
    if app.settings().ai.connection().is_none() {
        return;
    }
    // What a lesson still open taught is put before the person first.
    review::over(app);
    app.with(
        |ai: &mut AiState, app| {
            if pictures { ai.opens_showing(app, mode, words) } else { ai.opens_with(app, mode, None, words) }
        },
    );
}

/// How many pictures wait for the next message, and whether one is still being read.
pub fn pictures(app: &App) -> (usize, bool) {
    app.held::<AiState>().map_or((0, false), |ai| (ai.attached.len(), ai.pictures.preparing()))
}

/// Whether Ai is answering now.
pub fn answering(app: &App) -> bool {
    app.held::<AiState>().is_some_and(AiState::running)
}
