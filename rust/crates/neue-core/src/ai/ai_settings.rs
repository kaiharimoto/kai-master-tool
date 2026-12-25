//! `core/ai/AiSettings.kt`: every setting of the app as Ai reads and changes it (`get_settings`, `set_setting`), the
//! `NeuePreferences` document by its JSON keys, `ai.…` for the assistant's own, plus the two settings the builder keeps
//! elsewhere ([`FORMAT`], [`SEARCH_EFFECTS`]). A key is described ([`DESCRIBED`]) or listed internal ([`INTERNAL`]),
//! and Ai's own safeguards ([`GUARDS`]) are read, never set.
//!
//! A value that does not decode is refused, as Kotlin refuses it; the words of that refusal are kotlinx's own and are
//! not ported, so [`set`] says only that it was refused ([`Refused::Value`]).
//!
//! Parity lane: `ai-settings`.

use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Typed};
use crate::stored::generated::{NeuePreferences, NeueTheme};

/// `AiSettings.json`: every default written, unknown keys skipped, nulls written.
const JSON: Config =
    Config { encode_defaults: true, ignore_unknown_keys: true, explicit_nulls: true, ..Config::DEFAULT };

/// `AiSettings.FORMAT`: what the builder plays, kept outside the document.
pub const FORMAT: &str = "format";
/// `AiSettings.SEARCH_EFFECTS`: whether searches read the card text, kept outside the document.
pub const SEARCH_EFFECTS: &str = "searchEffects";

/// `NeuePreferences.LOOK_MATERIAL`.
const LOOK_MATERIAL: &str = "material";

/// `AiSettings.described`: what each setting does, in the words Ai reads, in Kotlin's order.
pub const DESCRIBED: &[(&str, &str)] = &[
    ("theme", "PAPER (light) or INK (dark)."),
    (
        "look",
        "Neue UI's look beyond light and dark: null, or \"material\" (a coloured, slowly moving pixel ground between light and dark); light and dark are theme, and Material writes theme as INK for older builds.",
    ),
    ("scale", "Interface scale: 0.875, 1, 1.125, 1.25, 1.5, 1.75 or 2."),
    ("textScale", "Text size apart from the interface: 1, 1.15 or 1.3; null is the device's default."),
    ("contrast", "\"standard\" or \"high\" (darker greys and lines)."),
    ("materialMotion", "Material moves on this device; off, its ground holds one still frame."),
    ("poolVisible", "The card pool beside the deck is shown."),
    ("inspectorVisible", "The inspector (the card read large) is shown."),
    ("poolWidth", "The pool's width in dp (280–960)."),
    ("inspectorWidth", "The inspector's width in dp (320–640)."),
    ("poolColumns", "Cards per row in the pool (2–12); 0 fits them to the pane."),
    ("filtersOpen", "The pool's filters are open."),
    ("foil", "The foil on card faces: \"holo\", \"classic\" or \"off\"."),
    ("foilNames", "How card names are drawn: \"foil\", \"outline\" or \"printed\"."),
    (
        "limitMarks",
        "The 1 and 2 squares on Limited and Semi-Limited cards; off by default. A Forbidden card's 0 always shows.",
    ),
    ("foilTilt", "On a phone or tablet, the foil follows the device's tilt."),
    ("sound", "Sounds on."),
    ("railPinned", "The page rail stays out instead of folding away."),
    ("hdArt", "Download every card's full-size artwork in the background (about 2 GB)."),
    ("groupsPanel", "The Groups panel beside the deck is open."),
    ("extraVisible", "The extra deck is shown under the main deck."),
    ("sideVisible", "The side deck is shown under the main deck."),
    ("groupPalette", "The palette groups are coloured from: prism, bauhaus, pastel, earth, ocean, neon or vintage."),
    ("deckZoom", "How large the desktop deck is drawn, as a share of the size that fills its column (0.4–1)."),
    ("groupGap", "Gap between groups, as a multiple of the standard gap (0.4–3)."),
    ("groupArrangement", "How groups lay out: AS_IS, FITTED or SEPARATE."),
    ("slidesAutoplay", "The Groups column's slides turn by themselves."),
    ("autoSaveOn", "Save the deck by itself a moment after every change."),
    ("shotStyle", "The deck's screenshot: \"picture\" or \"list\"."),
    (
        "sidingExtra",
        "Siding shows the Extra Deck to side out from (offered only when the Side Deck holds Extra Deck cards).",
    ),
    (
        "sidingGroups",
        "Siding shows the deck to side from by its groups, the Main Deck in pieces outlined in each group's colour.",
    ),
    (
        "sidingArrangement",
        "How Siding's Main Deck stands while its groups are on: AS_IS (the deck's order in pieces), FITTED (bands of group blocks) or SEPARATE (each group on rows of its own).",
    ),
    ("sidingTheirs", "Siding shows How they side against you, the opponent's own plan, beside the deck to side from."),
    (
        "sidingView",
        "How Siding and its PDF guide show the cards a plan moves: \"art\" (a picture per copy) or \"list\" (names and counts).",
    ),
    ("autoZen", "In immersive mode, zen comes by itself after idle seconds."),
    ("zenLabels", "Each group's name is written on its piece in zen."),
    ("defaultDeckId", "The deck the builder opens with, by id; null opens the last saved."),
    ("covers", "The cards each deck is shown by in the library: {deckId: [passcodes, up to 3]}."),
    ("arts", "The artwork chosen for a card: {passcode: alternate passcode}."),
    ("poolToSide", "Right-click and Enter in the pool add to the side deck instead of the main."),
    ("cardLists", "Lists of cards kept for consideration: [{id, name, ids: [passcodes]}]."),
    ("poolList", "The list the pool shows instead of every card, by id; null shows every card."),
    ("activeList", "The list a card goes onto with L, by id."),
    (
        "orientation",
        "Which way a phone's or tablet's screen may turn: portrait, landscape or auto; null is the device's default.",
    ),
    ("phoneDockStop", "Where the phone's pool dock rests: PEEK, HALF or FULL."),
    ("phoneOverview", "Fit the full deck on screen on this phone. Turn off to use the last enlarged size."),
    (
        "phoneCardSize",
        "Select a scrolling phone grid and its pool size. Choose STANDARD, LARGE or COMPACT. Turn on phoneOverview to fit the entire deck.",
    ),
    ("ai.enabled", "The assistant is on. Off hides every trace of it (and ends this conversation)."),
    ("ai.name", "The assistant's name."),
    ("ai.active", "The connection in use, by id (see ai.connections in get_settings)."),
    ("ai.effort", "How hard the model thinks where it can be told: \"\", low, medium, high, xhigh, max."),
    ("ai.alwaysAllow", "Deleting decks and webs runs without asking the person first."),
    (
        "ai.tiers",
        "What Ai may do on its own, by tier: write (changing decks, notes, settings, the table), outward (the web, YGOPRODeck, Yugipedia, Gemini) and destructive (deleting), each allow, ask (the person is asked first) or off. Reading the app is always allowed. The person sets it, never Ai.",
    ),
    ("ai.panelOpen", "The assistant's panel is open."),
    ("ai.panelWidth", "The assistant panel's width in dp (320–720)."),
    ("ai.tuneIntensity", "How long and hard Fine Tuning goes: quick, standard or deep."),
    ("ai.showReasoning", "How the model's thinking shows in the chat: folded (first lines), open, or hidden."),
    (
        "ai.voiceModel",
        "The speech model the desktop transcribes the microphone with, on the computer: tiny.en (fast), base.en (standard), small.en (accurate) or base (any language).",
    ),
    ("ai.speakReplies", "Whether replies are spoken aloud: talk (in talk mode) or never."),
    ("ai.speechRate", "How fast replies are spoken aloud, 0.5 to 2; 1 is the voice's own pace."),
    (
        "ai.persona",
        "Who the assistant is: \"ai\", or \"chessy\" (the cat girl who took over, with her own face and voice).",
    ),
    (
        "ai.catMode",
        "Chessy's full cat voice in her replies (nya and all); off, only her greetings and reactions have it.",
    ),
    (
        "ai.takeoverSound",
        "Whether Chessy's takeover plays its sound (the horn, her chime, the glitches); off, it plays silent.",
    ),
    (
        "ai.petSound",
        "Whether Chessy's petting mode plays its sounds (her meows and purrs, the toys, the chimes); off, it is silent.",
    ),
    (
        "ai.routes",
        "Which model each kind of agent runs on — scouts and advisors: the panel's own (the default), Balanced, Best, Cheapest or the person's own routes, resolved against the provider's live list when a run starts. The person sets it, never Ai.",
    ),
    (
        "ai.sleep",
        "Sleep with Ai's own profile: the minutes it may run, a spending cap in dollars at list prices (0 none), its connection (\"\" the panel's), how hard it thinks, and whether it proposes merges and distils. The person sets it, never Ai; every op of a sleep still waits for the person's Keep.",
    ),
    (
        "ai.sleepConnection",
        "Sleep's connection on this device (\"\" the panel's): each device its own, never synced. The person sets it, never Ai.",
    ),
    (
        "ai.routeConnections",
        "Each kind of agent's connection on this device, by role: each device its own, never synced, while the routes' families and models travel. The person sets it, never Ai.",
    ),
    (
        "ai.seminar",
        "Seminars the person records on the desk: the language they speak in them (\"\" the speech model's own guess) and whether a seminar's sound is kept on this computer once it is written out (on by default).",
    ),
    (
        "ai.factCheck",
        "Whether each answer's claims about cards, rulings and numbers are checked against the card text once written, and corrected if wrong.",
    ),
    (
        FORMAT,
        "What the builder plays, as its bar offers it: TCG, OCG or Genesys. Genesys turns genesys on and keeps the region TCG; TCG or OCG turns genesys off.",
    ),
    (
        "legalAsOf",
        "The day the builder checks legality on, yyyy-MM-dd: that day's Forbidden & Limited list and the cards released by then. \"\" is today.",
    ),
    (
        "genesys",
        "The builder checks Konami's Genesys format instead of the Forbidden & Limited list: points under a cap, TCG cards, no Link or Pendulum monsters.",
    ),
    ("genesysCap", "The Genesys points cap the builder checks against (10–1000); 100 unless an event sets another."),
    (SEARCH_EFFECTS, "Card searches read the printed text as well as names."),
];

/// `AiSettings.INTERNAL`: keys Ai may read but not set, or not see.
pub const INTERNAL: &[&str] = &[
    "window",
    "touchIntroSeen",
    "lensKeys",
    "extraSideVisible",
    "inspectorFolded",
    "ai.connections",
    "ai.introSeen",
    "ai.uses",
    "ai.takeover",
    "ai.chessyGifts",
    "sync",
    "start",
    "present",
    "duel",
    "world",
    "record",
    "lounge",
    "mapperTrain",
    "material",
    "logo",
    "operator",
    "lab",
    "ai.courseBrowser",
    "ai.courseCap",
    "ai.codeProofs",
    "ai.brainInsights",
    "ai.brainRetrieval",
    "ai.studyAsCrew",
    "ai.sleepCueCooling",
    "ai.heavySwarm",
    "ai.swarmKeepAwake",
    "ai.swarmLoginStart",
    "renderer",
    "restGiveBack",
];

/// `AiSettings.GUARDS`: safeguards on Ai itself, which Ai reads and never sets.
pub const GUARDS: &[&str] = &[
    "ai.alwaysAllow",
    "ai.factCheck",
    "ai.tiers",
    "ai.routes",
    "ai.sleep",
    "ai.sleepConnection",
    "ai.routeConnections",
    "ai.seminar",
];

/// Why a setting was not set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// One of the reasons Kotlin gives in its own words: no such setting, one Ai does not change, or a safeguard.
    Said(String),
    /// The value does not fit the setting: kotlinx's words, or Kotlin's "That value does not fit".
    Value,
}

/// The document as kotlinx writes it under [`JSON`].
fn root_of(prefs: &NeuePreferences) -> Object {
    match prefs.write(&JSON) {
        Ok(Element::Object(o)) => o,
        _ => Object::default(),
    }
}

/// `AiSettings.flatten(prefs)`: the document's keys as `a` and `a.b`, values as JSON.
#[must_use]
pub fn flatten(prefs: &NeuePreferences) -> Vec<(String, Element)> {
    let mut out: Vec<(String, Element)> = Vec::new();
    let mut put = |k: String, v: &Element| {
        if let Some(at) = out.iter().position(|(o, _)| *o == k) {
            out[at].1 = v.clone();
        } else {
            out.push((k, v.clone()));
        }
    };
    for (k, v) in root_of(prefs).entries() {
        match v {
            Element::Object(ai) if k == "ai" => {
                for (k2, v2) in ai.entries() {
                    put(format!("ai.{k2}"), v2);
                }
            }
            _ => put(k.to_string(), v),
        }
    }
    out
}

/// `AiSettings.describe(prefs, format, searchEffects)`: each key's value, then what it does, and the connections by
/// id, provider and model.
#[must_use]
pub fn describe(prefs: &NeuePreferences, format: &str, search_effects: bool) -> Object {
    let flat = flatten(prefs);
    let mut out = Object::default();
    for (key, words) in DESCRIBED {
        let value = match *key {
            FORMAT => Element::string(format),
            SEARCH_EFFECTS => Element::literal(search_effects.to_string()),
            _ => match flat.iter().find(|(k, _)| k == key) {
                Some((_, v)) => v.clone(),
                None => continue,
            },
        };
        let mut entry = Object::default();
        entry.put("value", value);
        entry.put("means", Element::string(*words));
        out.put(*key, Element::Object(entry));
    }
    let connections: Vec<String> = prefs
        .ai
        .connections
        .iter()
        .map(|c| {
            let model = if kotlin::is_blank(&c.model) { String::new() } else { format!(", {}", c.model) };
            format!("{} ({}{model})", c.id, c.provider)
        })
        .collect();
    out.put("ai.connections", Element::string(connections.join(", ")));
    out
}

/// `AiSettings.set(prefs, key, value)`: `prefs` with `key` set to `value` in the shape the key already has,
/// sanitised, or why not.
///
/// # Errors
///
/// The key is no setting, one Ai does not change or a safeguard ([`Refused::Said`]), or the value does not fit it
/// ([`Refused::Value`]).
pub fn set(prefs: &NeuePreferences, key: &str, value: &Element) -> Result<NeuePreferences, Refused> {
    // `recoverCatching`: Kotlin's own words when they are short, else "That value does not fit".
    let said = |words: String| if kotlin::length(&words) < 300 { Refused::Said(words) } else { Refused::Value };
    let described = DESCRIBED.iter().any(|(k, _)| *k == key);
    if !described || key == FORMAT || key == SEARCH_EFFECTS {
        return Err(said(if INTERNAL.contains(&key) {
            format!("{key} is not a setting Ai changes.")
        } else {
            format!("There is no setting {key}. get_settings lists them.")
        }));
    }
    if GUARDS.contains(&key) {
        return Err(said(format!("{key} is a safeguard on Ai itself: only the person changes it, in Settings.")));
    }
    let mut root = root_of(prefs);
    let coerced = coerce(&root, key, value);
    if let Some(sub) = key.strip_prefix("ai.") {
        let mut ai = match root.get("ai") {
            Some(Element::Object(o)) => o.clone(),
            _ => return Err(Refused::Value),
        };
        ai.put(sub, coerced);
        root.put("ai", Element::Object(ai));
    } else {
        root.put(key, coerced);
    }
    let next =
        kotlinx::from_tree::<NeuePreferences>(&Element::Object(root), &JSON).map_err(|_| Refused::Value)?.sanitised();
    if key == "phoneCardSize" {
        return Ok(NeuePreferences { phone_overview: false, ..next });
    }
    if key == "look" && next.look.as_deref() == Some(LOOK_MATERIAL) {
        return Ok(NeuePreferences { theme: NeueTheme::Ink, ..next });
    }
    Ok(next)
}

/// `coerce`: a value in the shape the key already has, `"true"` for true and `"1.25"` for 1.25, a number or a
/// Boolean as text where the key holds text.
fn coerce(root: &Object, key: &str, value: &Element) -> Element {
    let current = match key.strip_prefix("ai.") {
        Some(sub) => match root.get("ai") {
            Some(Element::Object(ai)) => ai.get(sub),
            _ => None,
        },
        None => root.get(key),
    };
    let p_string = match value {
        Element::Primitive { is_string, .. } => *is_string,
        Element::Null => false,
        _ => return value.clone(),
    };
    let cur_string = match current {
        Some(Element::Primitive { is_string, .. }) => *is_string,
        Some(Element::Null) => false,
        _ => return value.clone(),
    };
    if p_string && !cur_string {
        let Element::Primitive { content, .. } = value else { return value.clone() };
        let s = kotlin::trim(content);
        if s == "true" || s == "false" {
            return Element::literal(s);
        }
        // In plain digits: another script's are no number a setting is written in (B50).
        let plain = s.is_ascii();
        if let Some(n) = kotlin::to_long_or_null(s).filter(|_| plain) {
            return Element::literal(n.to_string());
        }
        if let Some(x) = kotlin::to_double_or_null(s).filter(|_| plain) {
            return Element::literal(kotlin::double_to_string(x));
        }
        if s == "null" {
            return Element::Null;
        }
    }
    if !p_string
        && cur_string
        && !matches!(value, Element::Null)
        && let Element::Primitive { content, .. } = value
    {
        return Element::string(content.clone());
    }
    value.clone()
}
