//! The person's go (`EffectsAsk.kt`): wherever the ask starts, their press puts the cards on the asked list and begins a
//! conversation that writes them where they watch. What it would take is said before the press, beside it.

use std::fmt::Write;

use neue_core::ai::chat::MODE_EFFECTS;
use neue_core::duel::effects::fx_asks::{self, FxOffer, FxRequest, cost_words};
use neue_core::duel::effects::fx_library::PERSON;
use neue_core::kotlin;
use neue_core::model::card::CardId;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::{Effects, pricing};
use crate::ai::{AiState, hands, review, slides};
use crate::library::now;
use crate::mapper::runs::name as card_name;
use crate::shell::App;
use crate::tools::Host;

/// What the presses that have cards written begin with: where from, the cards and what for are the rest of the name, so
/// what is asked for is what stood there.
pub(crate) const WRITE: &str = "fx:write:";

/// The press that asks from `from` for `cards`, which are `what`.
pub(crate) fn press_name(from: &str, cards: &[i32], what: &str) -> String {
    let cards: Vec<String> = cards.iter().map(ToString::to_string).collect();
    format!("{WRITE}{from}:{}:{what}", cards.join(","))
}

/// What Ai is said to be doing where it cannot be asked for more.
pub(crate) fn answering(ai: &str) -> String {
    format!("{ai} is answering: wait, or Stop it first")
}

/// `goBlocked(offer)`: why a go cannot start now; none where it can.
pub(crate) fn blocked(app: &App, offer: &FxOffer) -> Option<String> {
    let ai = &app.settings().ai;
    if !ai.enabled {
        Some(
            "Ai is off: turn it on in Settings \u{203a} Assistant \u{203a} Connections to have effects written"
                .to_string(),
        )
    } else if offer.to_write().is_empty() {
        Some("Every card here is already written".to_string())
    } else {
        slides::answering(app).then(|| answering(app.assistant()))
    }
}

/// What the press on an offer says.
pub(crate) fn words(offer: &FxOffer) -> String {
    match offer.to_write().len() {
        0 | 1 => "Write it".to_string(),
        n => format!("Write these {n}"),
    }
}

/// `offerFor(cards, what, deck)`, for the deck on the builder.
pub(crate) fn offer(app: &App, cards: &[i32], what: &str) -> Option<FxOffer> {
    Some(app.held::<Effects>()?.offer(app, cards, what, app.builder.deck_id.as_deref()))
}

/// `WriteThese`: an ask from `from` to have `cards` written, with what it would take beside it.
pub(crate) fn node(kit: &Kit, app: &App, (from, cards, what): (&str, &[i32], &str)) -> Node {
    let Some(offer) = offer(app, cards, what) else { return Node::space() };
    let why = blocked(app, &offer);
    let style = ActionStyle { disabled: why.is_some(), ..ActionStyle::default() };
    let press = Press::new(press_name(from, cards, what)).unless(why.is_some(), why.as_deref());
    let cost = kit.words(&cost_words(&offer.estimate()), false, true).weighted(1.0, true);
    let line = vec![kit.action(&words(&offer), style).pressing(press), cost];
    let gap = kit.px((tokens().grid.unit * 2) as f32);
    Node::row(gap, Bias::CENTER, line).outside(vec![Modifier::FillMaxWidth, kit.flush_start()])
}

/// A press called `name`, when it is one of these. Whether it was.
pub(crate) fn chose(app: &mut App, name: &str) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    let Some(rest) = name.strip_prefix(WRITE) else { return false };
    let mut parts = rest.splitn(3, ':');
    let (Some(from), Some(cards), Some(what)) = (parts.next(), parts.next(), parts.next()) else { return true };
    let cards: Vec<i32> = cards.split(',').filter_map(|card| card.parse().ok()).collect();
    let deck = app.builder.deck_id.clone();
    write(app, &cards, (from, what), deck.as_deref());
    true
}

/// `writeEffects(cards, from, what, deck)`: `cards` offered, asked for and written, by the person's own press. Whether it began.
pub(crate) fn write(app: &mut App, cards: &[i32], (from, what): (&str, &str), deck: Option<&str>) -> bool {
    let offer = app.with(|e: &mut Effects, app| e.offer(app, cards, what, deck));
    go(app, &offer, from)
}

/// `go(offer, from)`: the person's Write on an offer that was shown. Whether it began: not with Ai off, with nothing to write,
/// while Ai answers, or with no connection yet, which the panel is opened for.
pub(crate) fn go(app: &mut App, offer: &FxOffer, from: &str) -> bool {
    if crate::GUESTS_ALONE {
        return false;
    }
    if let Some(why) = blocked(app, offer) {
        app.note(why);
        return false;
    }
    hands::set_open(app, true);
    if app.settings().ai.connection().is_none() {
        return false;
    }
    let request = FxRequest { from: from.to_string(), ..offer.request(now()) };
    let request = match app.with(|e: &mut Effects, app| e.go(app, &request, PERSON)) {
        Ok(Some(request)) => request,
        Ok(None) => return false,
        Err(why) => {
            app.note(why);
            return false;
        }
    };
    let words = brief(app, &request, offer);
    // What a lesson still open taught is put before the person first.
    review::over(app);
    app.with(|ai: &mut AiState, app| {
        let Some(session) = ai.opens(app, MODE_EFFECTS, None, None) else { return false };
        // Measured from before its first round.
        let spent = app.with(|host: &mut Host, _| host.talk.spent.clone());
        app.with(|e: &mut Effects, app| {
            let model = app.settings().ai.connection().map(|c| format!("{}/{}", c.provider, c.model));
            let price = pricing(app, &e.shelf).1;
            e.begin(app, &session, &request, spent, (model, price));
        });
        ai.goes_on_with(app, &words)
    })
}

/// `brief(request, offer)`: the first message of the conversation: the cards in the order asked, each to write or to repair,
/// and the deck.
fn brief(app: &App, r: &FxRequest, offer: &FxOffer) -> String {
    let name = |card: &i32| match app.builder.cards.by_id(CardId(*card)) {
        Some(_) => card_name(app, *card),
        None => card.to_string(),
    };
    let what = if kotlin::is_blank(&r.what) { "cards" } else { &r.what };
    let from = fx_asks::from_words(&r.from);
    let mut said = format!("Write the effects I asked for ({what}, from {from}), in this order:");
    for (i, card) in r.cards.iter().enumerate() {
        let does = if offer.repair.contains(card) { "repair" } else { "write" };
        let _ = write!(said, "\n{}. {} ({card}) \u{2014} to {does}", i + 1, name(card));
    }
    if !offer.reused.is_empty() {
        let reused: Vec<String> = offer.reused.iter().map(name).collect();
        let _ = write!(said, "\nAlready written, leave as they are: {}.", reused.join(", "));
    }
    if let Some(id) = &r.deck {
        let open = app.builder.deck_id.as_ref() == Some(id);
        let deck = if open { format!("{} ({id})", app.builder.named()) } else { id.clone() };
        let _ = write!(said, "\nThe deck: {deck}.");
    }
    let _ = write!(said, "\nEstimated: {}.", cost_words(&offer.estimate()));
    said + "\nRead the effects-author skill first. When every card is checked, tell me in a few lines what each one does."
}

/// "Ask Ai about it": the panel open and its box begun with the card's name.
pub(crate) fn about(app: &mut App, card: i32) {
    let known = app.builder.cards.by_id(CardId(card)).is_some();
    let name = if known { card_name(app, card) } else { card.to_string() };
    hands::set_open(app, true);
    hands::drafts(app, &format!("About the written effect of [[{name}]] ({card}): "));
}
