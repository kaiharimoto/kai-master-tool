//! A card's written effect where the card is read (`EffectsViews.kt`'s `CardEffects`): its status, its script in words, what
//! asking for it took, and on a card with none, or one to repair, the way to have it written, with the cost said before it.

use std::sync::Arc;

use neue_core::duel::effects::fx_asks::{asked_words, cost_words, estimate};
use neue_core::duel::effects::fx_library::FxStatus;
use neue_core::model::card::Card;
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;

use super::{Effects, Shelf, asks, pricing};
use crate::ai::slides;
use crate::shell::App;

/// The library as a card is read beside it, while Ai is on.
pub(crate) struct Written {
    shelf: Arc<Shelf>,
    /// What one card would take to write.
    cost: String,
    /// Ai's name, and whether it answers now.
    ai: (String, bool),
    /// The cards it writes now.
    writing: Vec<i32>,
    /// There is a connection it could write with. Without one, what writing would cost is an answer to what nobody asked.
    set_up: bool,
}

/// The builder told of the library as it is now. Whether that changed.
pub(super) fn beside(app: &mut App) -> bool {
    let e = app.held::<Effects>().filter(|e| e.loaded && app.settings().ai.enabled);
    let now = e.map(|e| {
        let (per, price) = pricing(app, e.shelf());
        let ai = (app.assistant().to_string(), slides::answering(app));
        let writing = if ai.1 { e.writing().to_vec() } else { Vec::new() };
        Written {
            shelf: e.shelf().clone(),
            cost: cost_words(&estimate(1, per, price)),
            ai,
            writing,
            set_up: !app.settings().ai.connections.is_empty(),
        }
    });
    let was = app.builder.effect.as_ref();
    let same = match (&now, was) {
        (Some(now), Some(was)) => {
            Arc::ptr_eq(&now.shelf, &was.shelf)
                && (&now.cost, &now.ai, &now.writing, now.set_up) == (&was.cost, &was.ai, &was.writing, was.set_up)
        }
        (None, None) => true,
        _ => false,
    };
    if !same {
        app.builder.effect = now;
    }
    !same
}

impl Written {
    /// Whether there is anything to say of `card`: not where nothing is written of it and Ai is not set up to write it.
    pub fn of(&self, pool: &CardIndex, card: &Card) -> Option<&Self> {
        let code = card.id.0;
        let some = self.set_up || self.shelf.asked.of(code).is_some();
        (some || self.shelf.status(pool, code) != FxStatus::Missing).then_some(self)
    }

    /// `CardEffects`, where the card is read `from`.
    pub fn node(&self, kit: &Kit, pool: &CardIndex, card: &Card, from: &str) -> Node {
        let code = card.id.0;
        // Every printing is asked for as its card.
        let asked = pool.by_id(card.id).map_or(code, |own| own.id.0);
        let status = self.shelf.status(pool, code);
        let words = self.shelf.words(pool, code);
        let wrong = matches!(status, FxStatus::Broken | FxStatus::Warned);
        let mut parts = vec![kit.words(&format!("Effect \u{b7} {}", status.words()), wrong, false)];
        parts
            .extend(words.iter().map(|line| kit.words(&format!("{} \u{2014} {}", line.head, line.text), false, false)));
        if status.usable() && !words.is_empty() {
            let unverified = "Written as code, in our own words above; unverified until it has been tested against your \
                              duels.";
            parts.push(kit.words(unverified, false, true));
        }
        parts.extend(self.shelf.asked.of(code).map(|ask| kit.words(&asked_words(ask), false, true)));
        let (ai, answers) = &self.ai;
        if self.writing.contains(&asked) {
            parts.push(kit.words(&format!("{ai} is writing it now."), false, false));
        } else if self.set_up && (status == FxStatus::Missing || wrong) {
            let label = if wrong { "Repair its effect" } else { "Write its effect" };
            let name = asks::press_name(from, &[code], &format!("{}'s effect", card.name));
            let why = asks::answering(ai);
            let press = Press::new(name).unless(*answers, Some(&why));
            let act = kit.action(label, ActionStyle { disabled: *answers, ..ActionStyle::default() }).pressing(press);
            parts.push(act.outside(vec![kit.flush_start()]));
            parts.push(kit.words(&self.cost, false, true));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}
