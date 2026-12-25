//! `core/sync/SyncedPrefs.kt`: the settings that travel: what is about the person, not the machine. Every field of the
//! settings and of Ai's stands in one list or the other, and only those of the first are ever sent.
//!
//! Parity lane: `sync-items`.

use super::sync::JSON;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Failure, Typed};
use crate::stored::generated::{NeuePreferences, UiPreferences};

/// `SyncPrefs.OFF`: nothing syncs.
pub const OFF: &str = "off";
/// `SyncPrefs.FOLDER`.
pub const FOLDER: &str = "folder";
/// `SyncPrefs.WEBDAV`.
pub const WEBDAV: &str = "webdav";
/// `SyncPrefs.GOOGLE_DRIVE`.
pub const GOOGLE_DRIVE: &str = "gdrive";
/// `SyncPrefs.SERVICES`.
pub const SERVICES: &[&str] = &[OFF, FOLDER, WEBDAV, GOOGLE_DRIVE];

/// `SyncedPrefs.PATH`.
pub const PATH: &str = "prefs/neue.json";
/// `SyncedPrefs.FORMAT_PATH`.
pub const FORMAT_PATH: &str = "prefs/format.json";

/// `SyncedPrefs.SYNCED`: the settings that are about the person, not the machine.
pub const SYNCED: &[&str] = &[
    "theme",
    "look",
    "logo",
    "material",
    "foil",
    "foilNames",
    "limitMarks",
    "contrast",
    "groupPalette",
    "groupArrangement",
    "slidesAutoplay",
    "autoSaveOn",
    "shotStyle",
    "sidingView",
    "sidingExtra",
    "sidingGroups",
    "sidingArrangement",
    "sidingTheirs",
    "autoZen",
    "zenLabels",
    "poolToSide",
    "defaultDeckId",
    "covers",
    "arts",
    "cardLists",
    "activeList",
    "ai",
    "present",
    "duel",
    "legalAsOf",
    "genesys",
    "genesysCap",
];

/// `SyncedPrefs.DEVICE`: the settings that stay on this device.
pub const DEVICE: &[&str] = &[
    "scale",
    "poolVisible",
    "inspectorVisible",
    "poolWidth",
    "inspectorWidth",
    "poolColumns",
    "filtersOpen",
    "sound",
    "railPinned",
    "hdArt",
    "lensKeys",
    "groupsPanel",
    "inspectorFolded",
    "window",
    "extraSideVisible",
    "extraVisible",
    "sideVisible",
    "deckZoom",
    "groupGap",
    "touchIntroSeen",
    "poolList",
    "textScale",
    "orientation",
    "phoneDockStop",
    "phoneCardSize",
    "phoneOverview",
    "foilTilt",
    "sync",
    "start",
    "world",
    "record",
    "lounge",
    "mapperTrain",
    "operator",
    "renderer",
    "materialMotion",
    "lab",
    "restGiveBack",
];

/// `SyncedPrefs.AI_SYNCED`: Ai's settings that travel.
pub const AI_SYNCED: &[&str] = &[
    "enabled",
    "name",
    "effort",
    "alwaysAllow",
    "tiers",
    "routes",
    "showReasoning",
    "tuneIntensity",
    "speakReplies",
    "speechRate",
    "factCheck",
    "persona",
    "catMode",
    "takeoverSound",
    "petSound",
    "chessyGifts",
    "courseCap",
    "codeProofs",
    "brainInsights",
    "brainRetrieval",
    "studyAsCrew",
    "sleepCueCooling",
    "sleep",
    "seminar",
];

/// `SyncedPrefs.AI_DEVICE`: Ai's settings that stay, its connections among them: a key never leaves its device.
pub const AI_DEVICE: &[&str] = &[
    "connections",
    "active",
    "panelOpen",
    "panelWidth",
    "introSeen",
    "voiceModel",
    "uses",
    "takeover",
    "courseBrowser",
    "sleepConnection",
    "routeConnections",
    "heavySwarm",
    "swarmKeepAwake",
    "swarmLoginStart",
];

/// `SyncedPrefs.FORMAT_SYNCED`: of the builder's shared document, what is about the deck.
pub const FORMAT_SYNCED: &[&str] = &["format", "searchEffects"];

/// The settings that may be empty, each with one that every app that knows it writes always. An empty one is not written: where the
/// other is there it was cleared, and where neither is, the document is an older app's, which never knew it (B1088).
pub const MAY_BE_EMPTY: &[(&str, &str)] =
    &[("look", "logo"), ("defaultDeckId", "cardLists"), ("activeList", "cardLists")];

/// `synced` with those of `ours` that may be empty and that its sender never knew.
#[must_use]
pub fn with_unknown(mut synced: Object, ours: &Object) -> Object {
    for (key, beside) in MAY_BE_EMPTY {
        if synced.get(key).is_none()
            && synced.get(beside).is_none()
            && let Some(mine) = ours.get(key)
        {
            synced.put(*key, mine.clone());
        }
    }
    synced
}

/// `SyncedPrefs.extract(prefs)`: what travels of the settings.
///
/// # Errors
///
/// A size that is no finite number, which kotlinx refuses to write.
pub fn extract(prefs: &NeuePreferences) -> Result<String, Failure> {
    let mut out = kept(&tree(prefs)?, SYNCED);
    if let Some(Element::Object(ai)) = out.get("ai") {
        let ai = kept(ai, AI_SYNCED);
        out.put("ai", Element::Object(ai));
    }
    text(&out)
}

/// `SyncedPrefs.apply(prefs, synced)`: this device's settings with what travelled put in; as they were when it does not
/// read. A field that stays is never taken from another device, whatever its file says.
///
/// # Errors
///
/// A size of this device's own that is no finite number.
pub fn apply(prefs: &NeuePreferences, synced: &[u8]) -> Result<NeuePreferences, Failure> {
    Ok(applied(prefs, synced)?.unwrap_or_else(|| prefs.clone()))
}

/// `SyncedPrefs.applied(prefs, synced)`: none for settings that do not read here.
///
/// # Errors
///
/// A size of this device's own that is no finite number.
pub fn applied(prefs: &NeuePreferences, synced: &[u8]) -> Result<Option<NeuePreferences>, Failure> {
    let Some(incoming) = object(synced) else { return Ok(None) };
    let mut all = tree(prefs)?;
    for (k, v) in incoming.entries() {
        if k == "ai" {
            let mut mine = all.get("ai").and_then(Element::as_object).cloned().unwrap_or_default();
            for (k, v) in v.as_object().iter().flat_map(|ai| ai.entries()).filter(|(k, _)| AI_SYNCED.contains(k)) {
                mine.put(k, v.clone());
            }
            all.put("ai", Element::Object(mine));
        } else if SYNCED.contains(&k) {
            all.put(k, v.clone());
        }
    }
    let read = kotlinx::from_tree::<NeuePreferences>(&Element::Object(all), &JSON);
    Ok(read.ok().map(NeuePreferences::sanitised))
}

/// This device's settings with what travelled put in, and with what was cleared there cleared (B1088); as they were when it does not
/// read. Rust's own: Kotlin's app has neither this nor what tells a setting cleared from one stripped (B117), and with this alone it
/// would lose what was chosen, beside an app of before the looks.
///
/// # Errors
///
/// A size of this device's own that is no finite number.
pub fn taken(prefs: &NeuePreferences, synced: &[u8]) -> Result<NeuePreferences, Failure> {
    let Some(incoming) = object(synced) else { return Ok(prefs.clone()) };
    let cleared = |k: &str| {
        let is =
            |(key, beside): &(&str, &str)| *key == k && incoming.get(key).is_none() && incoming.get(beside).is_some();
        MAY_BE_EMPTY.iter().any(is)
    };
    let left = Element::Object(without(&tree(prefs)?, cleared));
    let left = kotlinx::from_tree::<NeuePreferences>(&left, &JSON).ok();
    let next = left.map(|left| applied(&left, synced)).transpose()?.flatten();
    Ok(next.unwrap_or_else(|| prefs.clone()))
}

/// `SyncedPrefs.extractFormat(ui)`.
///
/// # Errors
///
/// A size that is no finite number.
pub fn extract_format(ui: &UiPreferences) -> Result<String, Failure> {
    text(&kept(&tree(ui)?, FORMAT_SYNCED))
}

/// `SyncedPrefs.applyFormat(ui, synced)`.
///
/// # Errors
///
/// A size of this device's own that is no finite number.
pub fn apply_format(ui: &UiPreferences, synced: &[u8]) -> Result<UiPreferences, Failure> {
    Ok(applied_format(ui, synced)?.unwrap_or_else(|| ui.clone()))
}

/// `SyncedPrefs.appliedFormat(ui, synced)`: none for a format that does not read here.
///
/// # Errors
///
/// A size of this device's own that is no finite number.
pub fn applied_format(ui: &UiPreferences, synced: &[u8]) -> Result<Option<UiPreferences>, Failure> {
    let Some(incoming) = object(synced) else { return Ok(None) };
    let mut all = tree(ui)?;
    for (k, v) in incoming.entries().filter(|(k, _)| FORMAT_SYNCED.contains(k)) {
        all.put(k, v.clone());
    }
    Ok(kotlinx::from_tree(&Element::Object(all), &JSON).ok())
}

fn tree<T: Typed>(of: &T) -> Result<Object, Failure> {
    match of.write(&JSON)? {
        Element::Object(o) => Ok(o),
        _ => Err(Failure::new("settings that are no object")),
    }
}

fn kept(of: &Object, keys: &[&str]) -> Object {
    without(of, |k| !keys.contains(&k))
}

fn without(of: &Object, not: impl Fn(&str) -> bool) -> Object {
    let mut out = Object::default();
    for (k, v) in of.entries().filter(|(k, _)| !not(k)) {
        out.put(k, v.clone());
    }
    out
}

fn object(bytes: &[u8]) -> Option<Object> {
    match json::parse_strict(&kotlin::decode_to_string(bytes)) {
        Ok(Element::Object(o)) => Some(o),
        _ => None,
    }
}

/// The keys in order, so the same settings are always the same bytes.
fn text(of: &Object) -> Result<String, Failure> {
    let mut entries: Vec<(&str, &Element)> = of.entries().collect();
    entries.sort_by(|a, b| kotlin::compare(a.0, b.0));
    let mut out = Object::default();
    for (k, v) in entries {
        out.put(k, v.clone());
    }
    json::write(&Element::Object(out)).map_err(|e| Failure::new(e.to_string()))
}
