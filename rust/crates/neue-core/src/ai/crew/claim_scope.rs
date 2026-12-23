//! `core/ai/crew/ClaimScope.kt`: where a task's claims meet what it writes. A claim only inside the crew's scope, and a
//! worker writes only inside its claims.
//!
//! Parity lane: `crew-claims`.

use super::claim_board::Claim;
use super::run_profile::RunProfile;
use super::scope_targets;
use crate::ai::tool_spec;
use crate::json::Object;
use crate::kotlin;

/// `ClaimScope.target(resource)`: the scope target a claim's resource is about; none for `ui`, never a task's.
#[must_use]
pub fn target(resource: &str) -> Option<String> {
    let (kind, rest) = resource.split_once(':').unwrap_or((resource, ""));
    match (resource, kind) {
        ("ui", _) => None,
        ("prefs", _) => Some(scope_targets::SETTINGS.to_string()),
        (_, "deck" | "playbook" | "guide" | "notes" | "brain") => Some(format!("deck:{rest}")),
        (_, "web") => Some(format!("web:{rest}")),
        (_, "world") => Some(scope_targets::WORLD.to_string()),
        (_, "effects") => Some(scope_targets::EFFECTS.to_string()),
        _ => None,
    }
}

/// `ClaimScope.spawnRefusal(claims, profile)`: why claims may not be granted under a crew's profile. Reads are never
/// refused, `ui` always.
#[must_use]
pub fn spawn_refusal(claims: &[Claim], profile: Option<&RunProfile>) -> Option<String> {
    if claims.iter().any(|c| c.resource == "ui") {
        return Some(
            "The screen is the conversation's alone: an agent works headless, and never claims ui.".to_string(),
        );
    }
    let profile = profile?;
    claims.iter().filter(|c| c.write).find_map(|c| match target(&c.resource) {
        None => Some(format!("\u{201c}{}\u{201d} is not a thing a task can write.", c.resource)),
        Some(t) => profile.scope_refusal(Some(&[t])).map(|why| format!("Not claimed: {}. {why}", c.resource)),
    })
}

/// `ClaimScope.HEADLESS`: tools a task never calls, since they drive the screen.
pub const HEADLESS: &[&str] =
    &["open_deck", "save_deck", "undo", "run_action", "navigate", "show_in_pool", "world_open", "world_show"];

/// `ClaimScope.PINNED`: the key the host puts on an agent's `memory` write, the resource it was judged on.
pub const PINNED: &str = "_target";

/// `ClaimScope.DECK_WRITES`: writes that take a `deck_id`, which the host fills in when it is none or "open".
pub const DECK_WRITES: &[&str] = &[
    "playbook_write",
    "playbook_check",
    "brain_check",
    "code_propose",
    "code_admit",
    "code_apply",
    "deck_propose",
    "brain_hypothesis",
];

/// `ClaimScope.DECK_CARDS`: changes to a deck's cards, the person's to apply under a crew.
pub const DECK_CARDS: &[&str] = &["edit_deck"];

/// `ClaimScope.PERSONS_UNDER_A_CREW`.
pub const PERSONS_UNDER_A_CREW: &[&str] = &["undo", "run_action"];

/// `ClaimScope.PROPOSE`.
pub const PROPOSE: &str = "Under a swarm a change to a deck's cards is the person's: propose it with deck_propose, and say it in your report. The person applies proposals in order.";

fn on(kind: &str, id: Option<&str>) -> Option<Vec<String>> {
    id.map(|id| vec![format!("{kind}:{id}")])
}

/// `ClaimScope.needed(name, input, openDeck, webInView, world)`: the resources a write needs a claim on, none of them for a
/// proposal; no answer when no claim can hold it.
#[must_use]
pub fn needed(
    name: &str,
    input: &Object,
    open_deck: Option<&str>,
    web_in_view: Option<&str>,
    world: Option<&str>,
) -> Option<Vec<String>> {
    let open_deck = open_deck.filter(|d| !kotlin::is_blank(d));
    let web_in_view = web_in_view.filter(|w| !kotlin::is_blank(w));
    let given = |key: &str| tool_spec::string(input, key).map(kotlin::trim);
    let deck = given("deck_id").filter(|d| *d != "open").or(open_deck);
    let web = given("web_id").or(web_in_view);
    match name {
        // An ask, not a write.
        "deck_propose" | "brain_propose" | "value_propose" | "fx_request" => Some(Vec::new()),
        "playbook_write" | "playbook_check" => on("playbook", deck),
        "brain_check" | "code_propose" | "code_admit" | "code_apply" | "brain_hypothesis" => on("brain", deck),
        "memory" => match given("scope") {
            Some("deck") => on("notes", open_deck),
            Some("guide") => on("guide", open_deck),
            Some("web") => on("web", web_in_view),
            _ => None,
        },
        "set_setting" => Some(vec!["prefs".to_string()]),
        "world_write" => {
            let path = given("path").unwrap_or_default().trim_start_matches('/');
            world.map(|w| vec![format!("world:{w}/{path}")])
        }
        "world_new" | "world_run" | "world_tool" | "world_show" => on("world", world),
        _ => {
            let targets = scope_targets::of(name, input, open_deck, web_in_view)?;
            let [only] = targets.as_slice() else { return None };
            match only.split(':').next() {
                Some("deck") => on("deck", deck),
                Some("web") => on("web", web),
                _ => None,
            }
        }
    }
}

/// `ClaimScope.writeRefusal(name, needed, claims)`: why the claims do not hold what a write needs.
#[must_use]
pub fn write_refusal(name: &str, needed: Option<&[String]>, claims: &[Claim]) -> Option<String> {
    let Some(needed) = needed else {
        return Some(format!(
            "{name} changes what no claim can hold: an agent may not make it. Say it in your report instead."
        ));
    };
    let holds = |n: &str, c: &Claim| {
        c.write && n.strip_prefix(c.resource.as_str()).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    let missing = needed.iter().find(|n| !claims.iter().any(|c| holds(n, c)))?;
    Some(format!(
        "{name} writes {missing}, which this agent did not claim: it writes only what it claimed at its start (write {missing})."
    ))
}
