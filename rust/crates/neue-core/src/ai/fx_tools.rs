//! `core/ai/FxTools.kt`: effects as code, Ai's tools: the library read, a script checked, cards offered, targets named.
//!
//! Parity lane: `ai-catalogue`.

use super::tool_spec::{ToolGroup, ToolSpec, schema};

fn state() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "fx_state",
        &["Effects as code, read-only: the library of written effects (one per card, every printing reads it). With card, that ", "card's status, its script read back in words beside its printed text, and every error and warning of the legality ", "pass (accepted ones marked). With deck_id (or deck: 'open'), each distinct card of the deck's Main and Extra Deck ", "with its status. With neither, the library's counts and the cards that are broken or warned. A script is ", "`lib/effects/<passcode>.js` in any world, built with the prelude's fx.* words."].concat(),
        schema(|b| {
            b.string("card", "A card by name or passcode", false);
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn check() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "fx_check",
        &["Effects as code: compiles lib/effects/<passcode>.js for one card (5-second budget, shut in) and runs the legality ", "pass — its shape, its references, the card it is for, and lints against the card's printed text — and returns ", "the verdict: compiled or the error with its line, then each error and warning. Fix every error; fix a warning or ", "leave it for the person to accept (only the person accepts). Run it after every write."].concat(),
        schema(|b| {
            b.string("card", "The card by name or passcode", true);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

fn request() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "fx_request",
        &["Effects as code: OFFERS cards to have their effects written — it writes nothing and asks for nothing by itself. Name ", "cards, or a deck (deck_id, or 'open') with what of it: its engine (the cards its saved combos use and its engine ", "groups), one of its groups by name, one of its combos by name, or suggested (what to write first). It answers with ", "what is to write, to repair and already done (reused at no cost, every deck reads the one script), and the cost; the ", "person sees a request card with the cards, the cost, Write and Not now. Only their Write puts the cards on the asked ", "list and starts a session that writes them. Use it whenever the person asks for effects in words, and never write a ", "card that is not on the list."].concat(),
        schema(|b| {
            b.strings("cards", "Cards by name or passcode", false, None);
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck", false);
            b.enumeration("scope", "What of the deck: engine, group, combo, suggested (default: engine)", &["engine", "group", "combo", "suggested"], false);
            b.string("name", "The group's or the combo's name, with scope group or combo", false);
        }),
        ToolGroup::Ask,
    );
    spec.phase = 3;
    spec
}

fn target() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "fx_target",
        &["Effects as code, the goldfish: names an end board a deck wants after one turn — a target the goldfish (world_tool ", "goldfish) is run against — kept with the deck and shown as yours (Ai's), beside the person's. Give name and all: ", "conditions on the board once the End Phase is over, each {\"t\": \"controls\", \"where\": <filter>, \"n\": 2} ", "(face-up on the field), set (set Spells/Traps, n), holds (in hand: a hand trap kept), gy, banished, interruptions (n, ", "counted from the written effects: negate, destroy, banish or return, one per once-per-turn group) or any-of ", "{\"any\": [...]}; a filter is the fx vocabulary's own ({\"t\": \"name-has\", \"word\": \"Branded\"}, ", "{\"t\": \"name\", \"card\": <passcode>}). With remove, takes one of yours away; with neither, lists the deck's targets."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
            b.string("name", "The target's name: \"Mirrorjade + one negate\"", false);
            b.any("all", "Its conditions, a list", false);
            b.string("remove", "A target's id or name to take away (only Ai's own)", false);
        }),
        ToolGroup::App,
    );
    spec.phase = 3;
    spec
}

/// `FxTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![state(), check(), request(), target()]
}
