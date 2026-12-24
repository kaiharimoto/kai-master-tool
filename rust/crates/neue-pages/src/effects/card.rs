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

use super::{Effects, Shelf, coverage, pricing};
use crate::shell::App;

/// The library as a card is read beside it, while Ai is on.
pub(crate) struct Written {
    shelf: Arc<Shelf>,
    /// What one card would take to write.
    cost: String,
}

/// The builder told of the library as it is now. Whether that changed.
pub(super) fn beside(app: &mut App) -> bool {
    let e = app.held::<Effects>().filter(|e| e.loaded && app.settings().ai.enabled);
    let now = e.map(|e| {
        let (per, price) = pricing(app, e.shelf());
        Written { shelf: e.shelf().clone(), cost: cost_words(&estimate(1, per, price)) }
    });
    let was = app.builder.written.as_ref();
    let same = match (&now, was) {
        (Some(now), Some(was)) => Arc::ptr_eq(&now.shelf, &was.shelf) && now.cost == was.cost,
        (None, None) => true,
        _ => false,
    };
    if !same {
        app.builder.written = now;
    }
    !same
}

impl Written {
    /// `CardEffects`.
    pub fn node(&self, kit: &Kit, pool: &CardIndex, card: &Card) -> Node {
        let code = card.id.0;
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
        if status == FxStatus::Missing || wrong {
            let label = if wrong { "Repair its effect" } else { "Write its effect" };
            let act = kit.action(label, ActionStyle::default()).pressing(Press::new(coverage::WRITE));
            parts.push(act.outside(vec![kit.flush_start()]));
            parts.push(kit.words(&self.cost, false, true));
        }
        Node::column(kit.px(8.0), Bias::START, parts).with(Modifier::FillMaxWidth)
    }
}
