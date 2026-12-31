//! `core/operator/OperatorReach.kt`: what the operator may never do, whoever asks: run code with the disk in reach, widen what
//! Ai may do, or widen itself; and the settings patch it may apply.
//!
//! Parity lane: `operator-reach`.

use super::operator_lock::boolean;
use crate::ai::tool_spec;
use crate::ai::{blind_work, claude_tools, crew_tools, goal_tools, tool_tiers};
use crate::input::desk_shortcuts::DeskAction;
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::Config;
use crate::stored::generated::AiPrefs;
use crate::world::world_codec;

fn widens(what: &str) -> String {
    format!("{what} lets Ai do more: only the person widens what Ai may do, in Settings.")
}

/// Each role's connection by its route, those set by role over those of the preset.
fn routes(p: &AiPrefs) -> Vec<(&str, &str)> {
    let mut out: Vec<(&str, &str)> =
        p.routes.roles.0.iter().map(|(role, r)| (role.as_str(), r.connection.as_str())).collect();
    for (role, id) in &p.route_connections.0 {
        match out.iter_mut().find(|(r, _)| r == role) {
            Some(entry) => entry.1 = id,
            None => out.push((role, id)),
        }
    }
    out
}

/// `widening(before, after)`: why settings would let Ai do more than it does, or none. The operator moves Ai's guards only
/// toward safety.
#[must_use]
pub fn widening(before: &AiPrefs, after: &AiPrefs) -> Option<String> {
    let (b, a) = (before.tiers.clone().sanitised(), after.tiers.clone().sanitised());
    let tiers =
        [("write", b.write, a.write), ("outward", b.outward, a.outward), ("destructive", b.destructive, a.destructive)];
    if let Some((tier, was, now)) = tiers.iter().find(|(_, was, now)| rank(now) < rank(was)) {
        return Some(format!(
            "ai.tiers.{tier} from {was} to {now} lets Ai do more: only the person widens what Ai may do."
        ));
    }
    let guards = [
        ("ai.alwaysAllow on", before.always_allow, after.always_allow),
        ("ai.factCheck off", !before.fact_check, !after.fact_check),
        ("ai.codeProofs on", before.code_proofs, after.code_proofs),
        ("ai.heavySwarm on", before.heavy_swarm, after.heavy_swarm),
    ];
    if let Some((what, ..)) = guards.iter().find(|(_, was, now)| !was && *now) {
        return Some(widens(what));
    }
    // A connection's id given twice is its last, as Kotlin's map of them has it.
    let by_id = |id: &str| after.connections.iter().rev().find(|c| c.id == id);
    let was = before.connection();
    if after.active != before.active
        && let Some(refused) = after.connection().and_then(|to| tool_tiers::switch_refusal(was, to))
    {
        return Some(refused);
    }
    let routes_before = routes(before);
    routes(after).into_iter().find_map(|(role, id)| {
        let old = routes_before.iter().find(|(r, _)| *r == role).map(|(_, id)| *id);
        if old == Some(id) {
            return None;
        }
        let to = by_id(id)?;
        let from = old.and_then(by_id).or(was);
        tool_tiers::switch_refusal(from, to).map(|why| format!("{role}'s route: {why}"))
    })
}

/// `TierPrefs.POLICIES.indexOf(p)`, a word that is none of them the loosest.
fn rank(policy: &str) -> usize {
    [tool_tiers::ALLOW, tool_tiers::ASK, tool_tiers::OFF].iter().position(|p| *p == policy).unwrap_or(0)
}

/// `REFUSED_PREFS`: a setting that names a program or lets code run, and the harness lab's budget.
pub const REFUSED_PREFS: &[&str] = &["world", "mapperTrain", "lab"];
/// `REFUSED_AI_PREFS`: Ai's settings that name a program, or an address reached with a key.
pub const REFUSED_AI_PREFS: &[&str] = &["connections", "courseBrowser"];
/// `REFUSED_SYNC_PREFS`: where sync's password and token are sent.
pub const REFUSED_SYNC_PREFS: &[&str] = &["service", "folder", "webdavUrl", "webdavUser", "account"];
/// `REFUSED_LOUNGE_PREFS`: the Lounge's address: the links friends are given are made from it, and they type the passcode there
/// (B1201).
pub const REFUSED_LOUNGE_PREFS: &[&str] = &["address"];
/// `REFUSED_UNDER`: each settings object with fields the operator may not change, and those fields.
pub const REFUSED_UNDER: &[(&str, &[&str])] =
    &[("ai", REFUSED_AI_PREFS), ("sync", REFUSED_SYNC_PREFS), ("lounge", REFUSED_LOUNGE_PREFS)];

/// `shellRefusal(providers, what)`: why a run may not start on these connections, or none: none may be an app with its own
/// shell.
#[must_use]
pub fn shell_refusal(providers: &[Option<&str>], what: &str) -> Option<String> {
    providers.iter().any(|p| blind_work::refusal(*p, what).is_some()).then(|| {
        format!(
            "{what} is refused for Claude at your desk: a connection it would use is Codex, whose own shell can read this computer's files, keys included. Switch the panel's connection and the agents' routes to Claude Code or an API connection first."
        )
    })
}

/// `PYTHON`.
pub const PYTHON: &str = "A World's Python is refused for Claude at your desk: it runs with your permissions and the disk in reach, keys included. JavaScript (Rhino, shut in) runs.";

/// `toolRefusal(tool, input)`: why one of Ai's tools is refused under the operator, or none.
#[must_use]
pub fn tool_refusal(tool: &str, input: &Object) -> Option<String> {
    let named = |names: Vec<String>| names.iter().any(|n| n == tool);
    match tool {
        "train_start" | "train_gate" => Some(
            "Mapper training runs your own Python with the disk in reach: refused for Claude at your desk.".to_string(),
        ),
        _ if named(crew_tools::names()) => Some(format!(
            "{tool} runs as the root of whatever conversation is open, with no profile: Claude's door to crews is desk_crew."
        )),
        _ if named(claude_tools::names()) => {
            Some(format!("{tool} is Ai's word to you: Claude never writes it for Ai."))
        }
        goal_tools::GOAL => {
            Some("goal is Ai's word on the goal its run works on: yours is desk_goal, in your own name.".to_string())
        }
        "world_run" => {
            let lang = kotlin::lowercase(kotlin::trim(tool_spec::string(input, "lang").unwrap_or_default()));
            let path = tool_spec::string(input, "path").unwrap_or_default();
            let python =
                matches!(lang.as_str(), "py" | "python") || tool_tiers::runs_in(path) == Some(world_codec::LANG_PY);
            python.then(|| PYTHON.to_string())
        }
        _ => None,
    }
}

/// `actionRefusal(action, worldFileIsPython)`: the World editor's Run, when the file open in it is Python.
#[must_use]
pub fn action_refusal(action: DeskAction, world_file_is_python: bool) -> Option<&'static str> {
    (action == DeskAction::WorldRun && world_file_is_python).then_some(PYTHON)
}

/// `OperatorPatch.OWN`: the operator's own switches it may change.
pub const OWN: &[&str] = &["on", "keepRunning"];
/// `OperatorPatch.OWN_WORDS`.
pub const OWN_WORDS: &str = "Claude at your desk cannot widen itself: of its own switches it may only turn itself off ({\"operator\":{\"on\":false}}) and set Keep Neue running ({\"operator\":{\"keepRunning\":true}} or false).";

/// `OperatorPatch.json`: settings read as the app reads them, every default written.
pub const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// `OperatorPatch.apply(current, patch)`.
///
/// # Errors
///
/// Why the patch may not be applied, in words; nothing of it is.
pub fn apply(current: &Object, patch: &Object) -> Result<Object, String> {
    match refusal(patch) {
        Some(why) => Err(why),
        None => Ok(merged(Some(current), patch)),
    }
}

/// A switch given as true or false, never in quotes.
fn switch(e: &Element) -> Option<bool> {
    if matches!(e, Element::Primitive { is_string: true, .. }) { None } else { boolean(e) }
}

/// `OperatorPatch.refusal(patch)`: why a patch may not be applied, or none.
#[must_use]
pub fn refusal(patch: &Object) -> Option<String> {
    if let Some(op) = patch.get("operator") {
        // A list of what it may change, so that a switch added later is the person's alone.
        let allowed = op.as_object().is_some_and(|o| {
            !o.is_empty()
                && o.keys().all(|k| OWN.contains(&k))
                && o.get("on").is_none_or(|e| switch(e) == Some(false))
                && o.get("keepRunning").is_none_or(|e| switch(e).is_some())
        });
        if !allowed {
            return Some(OWN_WORDS.to_string());
        }
    }
    if let Some(name) = REFUSED_PREFS.iter().find(|p| patch.get(p).is_some()) {
        return Some(if *name == "lab" {
            "lab is the owner's alone: the harness lab's budget changes only in Settings, never from here (AUTONOMY A5)."
                .to_string()
        } else {
            format!(
                "{name} is the person's alone: it names a program to run or lets code run (a World's Python, Mapper training)."
            )
        });
    }
    // A parent replaced whole, or reset by a null, touches every refused field under it.
    REFUSED_UNDER.iter().find_map(|(parent, refused)| {
        let hit = match patch.get(parent)? {
            Element::Object(o) => refused.iter().find(|f| o.get(f).is_some())?,
            _ => refused.first()?,
        };
        Some(format!("{parent}.{hit} is the person's alone: it names a program to run or an address a key or a passcode is given to."))
    })
}

/// `OperatorPatch.merge(target, patch)`, RFC 7396: objects merge key by key, a null deletes, anything else replaces.
#[must_use]
pub fn merge(target: &Element, patch: &Element) -> Element {
    match patch {
        Element::Object(patch) => Element::Object(merged(target.as_object(), patch)),
        other => other.clone(),
    }
}

fn merged(target: Option<&Object>, patch: &Object) -> Object {
    let none = Object::default();
    let mut out = Object::default();
    for (k, v) in target.unwrap_or(&none).entries() {
        match patch.get(k) {
            Some(Element::Null) => {}
            Some(p) => out.put(k, merge(v, p)),
            None => out.put(k, v.clone()),
        }
    }
    for (k, v) in patch.entries().filter(|(_, v)| **v != Element::Null) {
        if out.get(k).is_none() {
            out.put(k, merge(&Element::Null, v));
        }
    }
    out
}

/// `OperatorPatch.unkept(patch, decoded, at)`: the first place a patch asked for that the settings do not hold as asked, or
/// none. A deletion is the field's default, and is not checked.
#[must_use]
pub fn unkept(patch: &Object, decoded: &Object, at: &str) -> Option<String> {
    for (k, v) in patch.entries().filter(|(_, v)| **v != Element::Null) {
        let place = if at.is_empty() { k.to_string() } else { format!("{at}.{k}") };
        let Some(got) = decoded.get(k) else { return Some(format!("{place} is not a setting")) };
        if let (Element::Object(v), Element::Object(got)) = (v, got) {
            if let Some(why) = unkept(v, got, &place) {
                return Some(why);
            }
        } else if !same(v, got) {
            return Some(format!("{place} was not taken as given"));
        }
    }
    None
}

/// Equal as JSON, a number by its value.
fn same(a: &Element, b: &Element) -> bool {
    let number = |e: &Element| match e {
        Element::Primitive { content, is_string: false } => kotlin::to_double_or_null(content),
        _ => None,
    };
    if let (Some(x), Some(y)) = (number(a), number(b)) {
        return x.partial_cmp(&y).is_some_and(std::cmp::Ordering::is_eq);
    }
    match (a, b) {
        (Element::Array(a), Element::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        _ => a == b,
    }
}
