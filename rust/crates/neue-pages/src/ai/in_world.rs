//! Ai's own computer and the panel (`AiState.askInWorld`, `newChat`): what is asked on the World page is the panel's to answer,
//! in a conversation of the World's, and what is said there is shown in Thoughts as it comes. The panel stays as it was.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use neue_core::ai::chat::MODE_WORLD;
use neue_core::kotlin;
use neue_core::world::desk::avatar_status::AiNow;

use super::state::AiState;
use crate::shell::{App, Field};
use crate::tools::Host;
use crate::world::{WorldAi, Worlds};

/// Something the World asks of Ai.
enum Wish {
    /// A question, and whether it is asked in a conversation of its own.
    Ask(String, bool),
    /// Another topic.
    Topic,
}

/// What the World asked since the panel last looked: it has no hold of the panel, which is beside it.
#[derive(Clone, Default)]
struct Wishes(Rc<RefCell<VecDeque<Wish>>>);

impl WorldAi for Wishes {
    fn ask(&mut self, words: &str, fresh: bool) {
        self.0.borrow_mut().push_back(Wish::Ask(words.to_string(), fresh));
    }

    fn new_topic(&mut self) {
        self.0.borrow_mut().push_back(Wish::Topic);
    }
}

/// The World as the panel knows it.
#[derive(Default)]
pub(super) struct InWorld {
    wishes: Wishes,
    /// The conversation as it was last shown there, by [`AiState::told_at`].
    shown: Option<u64>,
    /// What of its asking it has gone to say there: once for each, and again as the page is come back to.
    waits: Option<u64>,
}

/// `words` made what `now` says: as it comes it only ever grows.
fn grows(words: &mut String, now: &str) -> bool {
    if words == now {
        return false;
    }
    match now.strip_prefix(words.as_str()) {
        Some(more) => words.push_str(more),
        None => now.clone_into(words),
    }
    true
}

/// What the World asked answered, and what is said shown there. Whether any of it is drawn.
pub(super) fn hear(app: &mut App) -> bool {
    if app.held::<Worlds>().is_none() || !app.held::<AiState>().is_some_and(AiState::answers) {
        return false;
    }
    let mut heard = false;
    while let Some(wish) = app.with(|ai: &mut AiState, _| ai.in_world.wishes.0.borrow_mut().pop_front()) {
        heard = true;
        match wish {
            Wish::Ask(words, fresh) => ask(app, &words, fresh),
            Wish::Topic => app.with(|ai: &mut AiState, app| ai.new_topic(app, MODE_WORLD)),
        }
    }
    let tool = app.held::<Host>().and_then(|host| host.talk.tool.clone());
    app.with(|ai: &mut AiState, app| {
        app.with(|w: &mut Worlds, app| {
            // `LaunchedEffect(asking)`: a question, or a yes waited for, while the page is on screen.
            let waits = ai.asks.as_ref().map(|ask| ask.id).filter(|_| w.desk.avatar.shown);
            let goes = waits.is_some() && waits != ai.in_world.waits;
            ai.in_world.waits = waits;
            if goes {
                w.waiting(app);
            }
            ai.shows(w, tool) || goes
        })
    }) || heard
}

/// `askInWorld(question)`. With no connection yet the panel opens on its setup, the question in its box.
fn ask(app: &mut App, words: &str, fresh: bool) {
    if app.settings().ai.connection().is_none() {
        app.with(|ai: &mut AiState, _| ai.draft = Field::new(words));
        super::setup::open(app, false);
        return;
    }
    app.with(|ai: &mut AiState, app| {
        if fresh || ai.running() {
            ai.opens_with(app, MODE_WORLD, None, words);
        } else {
            ai.goes_on_with(app, words);
        }
    });
}

impl AiState {
    /// What the World shows made what the panel has. Whether it changed.
    fn shows(&mut self, w: &mut Worlds, tool: Option<String>) -> bool {
        if w.ai.is_none() {
            // A World opened since.
            w.ai = Some(Box::new(self.in_world.wishes.clone()));
            self.in_world.shown = None;
        }
        let (running, talk) = (self.running(), &mut w.talk);
        let mut changed = std::mem::replace(&mut talk.running, running) != running;
        let answering = running && !self.live.written.is_empty();
        let now = AiNow { running, tool: tool.filter(|_| running), asking: self.asks.is_some(), answering };
        if talk.now != now {
            talk.now = now;
            changed = true;
        }
        if self.in_world.shown != Some(self.told_at) {
            self.in_world.shown = Some(self.told_at);
            talk.session = self.session().cloned();
            changed = true;
        }
        // Its last thing done may have come to its end since: each is a line or two.
        let did = self
            .live
            .activity
            .iter()
            .map(|of| (if kotlin::is_blank(&of.summary) { &of.name } else { &of.summary }, of.is_error));
        if !talk.activity.iter().map(|(words, failed)| (words, *failed)).eq(did.clone()) {
            talk.activity = did.map(|(words, failed)| (words.clone(), failed)).collect();
            changed = true;
        }
        let thinks = grows(&mut talk.reasoning, &self.live.reasoning);
        grows(&mut talk.streaming, &self.live.written) || thinks || changed
    }
}
