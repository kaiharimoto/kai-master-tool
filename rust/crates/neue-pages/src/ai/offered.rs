//! The models a connection's provider offers, by its own list: asked for once each time a dialog shows another connection
//! (`ModelPicker.kt`), on a thread of its own. A plan's own app has no list, and offers the ones the app knows it by.

use neue_core::ai::providers::providers::{self, Provider, Wire};
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;

use super::setup;
use super::state::AiState;
use crate::shell::App;
use crate::work::{Came, Work};

/// What the picker of a model has to choose from.
#[derive(Default)]
pub(super) struct Offered {
    /// The connection it is of, by its id.
    of: Option<String>,
    listed: Vec<String>,
    asking: Option<Work<Vec<String>>>,
}

impl Offered {
    /// Asked for when the connection in use is another one, and heard when it comes. Whether any of it is drawn.
    pub fn lives(&mut self, app: &App) -> bool {
        let connection = app.settings().ai.connection();
        let on = connection.map(|c| c.id.clone());
        if self.of != on {
            *self = Offered { of: on, listed: Vec::new(), asking: connection.and_then(|c| asks(app, c)) };
            return true;
        }
        let Some(came) = self.asking.as_ref().and_then(Work::next) else { return false };
        self.asking = None;
        if let Came::Found(listed) = came {
            self.listed = listed;
        }
        true
    }

    /// Whether the provider is being asked.
    pub fn asking(&self) -> bool {
        self.asking.is_some()
    }

    /// The provider's list once it came with any in it, else the ones the app knows it by.
    pub fn models(&self, provider: &Provider) -> Vec<String> {
        if !self.listed.is_empty() {
            return self.listed.clone();
        }
        provider.preset_models.iter().filter(|model| !kotlin::is_blank(model)).map(ToString::to_string).collect()
    }
}

/// `connection`'s provider asked for its list with the connection's own key, at its own address when it has one. What it answers
/// when it cannot say is an empty list: the picker then offers what it did.
fn asks(app: &App, connection: &AiConnection) -> Option<Work<Vec<String>>> {
    let provider = providers::by_id(Some(&connection.provider))?;
    if matches!(provider.wire, Wire::ClaudeCli | Wire::CodexCli) {
        return None;
    }
    let ai = app.held::<AiState>()?;
    let ways = ai.ways.clone()?;
    let key = setup::secret(ai.secrets.as_ref(), connection).unwrap_or_default();
    let base = connection.base_url.clone().or_else(|| provider.base_url.map(str::to_string));
    // Opening a dialog asks by itself, so a key goes nowhere the setup would not have sent it.
    if !base.as_deref().is_some_and(providers::plain_http_allowed) {
        return None;
    }
    let asked = Work::begin("ai-models", app.waker.clone(), move |_, tell| {
        let listed = ways.models(provider, &key, base.as_deref()).unwrap_or_default();
        tell.say(if provider.wire == Wire::Anthropic { listed } else { providers::chat_models(&listed) });
    });
    asked.ok()
}
