//! Ai's panel to a screen reader: that it works, what it asks, and its answer as it lands. The keys are in its box all the while,
//! and nothing of this is come to by them.

use neue_core::ai::chat::MODE_DUEL;
use neue_core::ai::providers::setup_steps::SetupStep;
use neue_core::ai::voice::spoken;
use neue_core::model::card::CardId;

use super::notice;
use super::run::Asked;
use super::state::{AiState, Ends};
use crate::pages::duel::{ai_name, as_the_log_says};
use crate::shell::{App, Held};

/// As much of an answer as is said at once, in UTF-16 units: whoever has heard enough silences their reader.
const MOST: usize = 6_000;

/// How far a listener has been told.
#[derive(Default)]
struct Aloud {
    open: bool,
    working: bool,
    ends: Ends,
    asked: Option<u64>,
    notice: Option<String>,
    /// The step of its setup, while that has the window.
    step: Option<SetupStep>,
}

impl Held for Aloud {
    fn make(app: &App) -> Self {
        Self::now(app)
    }
}

impl Aloud {
    fn now(app: &App) -> Self {
        let Some(ai) = app.held::<AiState>() else { return Self::default() };
        let asked = ai.asks.as_ref().map(|ask| ask.id);
        let step = super::hands::setting_up(app).then(|| ai.wizard.at());
        Self {
            step,
            open: super::hands::open(app),
            working: ai.running(),
            ends: ai.ends,
            asked,
            notice: ai.notice.clone(),
        }
    }
}

/// What came since, said. Begun as it stands: nothing that was there before anybody listened is news.
pub(super) fn follow(app: &mut App) {
    if !app.listened {
        if app.held::<Aloud>().is_some() {
            app.with(|told: &mut Aloud, app| *told = Aloud::now(app));
        }
        return;
    }
    let now = Aloud::now(app);
    let was = app.with(|told: &mut Aloud, _| std::mem::replace(told, Aloud::now_of(&now)));
    let name = ai_name(app).to_string();
    // Opened, it is come to in its box; closed, the page is as it was, with nothing to say so.
    if was.open && !now.open {
        app.says(&format!("{name} closed."));
    }
    if now.working && !was.working {
        app.says(&format!("{name} is working."));
    }
    if now.asked.is_some() && now.asked != was.asked {
        app.says(&asked(app, &name));
    }
    if now.ends.landed != was.ends.landed {
        // Talk mode reads the answer aloud itself.
        let reply = if super::hearing::talking(app) { None } else { reply(app) };
        app.says(&reply.map(|words| format!("{name}: {words}")).unwrap_or_default());
    }
    if now.ends.short != was.ends.short {
        let why = app.held::<AiState>().and_then(|ai| ai.problem.as_ref().map(|problem| problem.message.clone()));
        app.says(&why.unwrap_or_else(|| format!("{name} stopped.")));
    }
    if now.step.is_some() && was.step.is_some() && now.step != was.step {
        app.turned_a_step();
    }
    if now.notice != was.notice {
        app.says(now.notice.as_deref().unwrap_or_default());
    }
}

impl Aloud {
    fn now_of(other: &Self) -> Self {
        Self { notice: other.notice.clone(), ..*other }
    }
}

/// What it waits on the person for: of a question what it heard and the cards it shows, as they stand over it, the question, and the answers
/// it offers (LATER 85).
fn asked(app: &App, name: &str) -> String {
    let Some(ask) = app.held::<AiState>().and_then(|ai| ai.asks.as_ref()) else { return String::new() };
    let (question, options, cards, heard) = match &ask.what {
        Asked::Confirm { title, detail, .. } => return format!("{name} asks first: {title}. {detail}"),
        Asked::Question { question, options, cards, heard, .. } => (question, options, cards, heard),
    };
    let of = |id: &CardId| Some(app.builder.cards.by_id(*id)?.name.clone());
    // Each thing heard is a sentence of its own.
    let heard = heard.iter().map(|words| spoken::of(words, MOST)).collect::<Vec<_>>().join(" ");
    let cards = cards.iter().filter_map(of).collect::<Vec<_>>().join(", ");
    let parts = [
        (!heard.is_empty()).then(|| format!("What I heard: {heard}")),
        (!cards.is_empty()).then(|| format!("Cards: {cards}.")),
        Some(spoken::of(question, MOST)),
        Some(options.join(", ")).filter(|all| !all.is_empty()),
    ];
    format!("{name} asks: {}", parts.into_iter().flatten().collect::<Vec<_>>().join(" "))
}

/// Its last answer in the words a voice says. At its own table it says no more than the log writes of its words.
fn reply(app: &mut App) -> Option<String> {
    let (words, at_table) = app.held::<AiState>().and_then(|ai| {
        let session = ai.session()?;
        Some((notice::answer(session)?, session.mode == MODE_DUEL))
    })?;
    let words = if at_table { as_the_log_says(app, words) } else { words };
    Some(spoken::of(&words, MOST))
}
