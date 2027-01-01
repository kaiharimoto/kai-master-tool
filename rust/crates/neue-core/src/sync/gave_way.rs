//! What gave way where two devices changed one field of a document since they last agreed. [`super::json_merge`] lets the later stand, and the
//! other was gone with no word and no copy (B1751): here it is found again, for whoever syncs to keep it and to say so.
//!
//! Only what is a person's work is worth that: [`WORTH`]. A width, or the page a tablet opens at, is [`QUIET`]. Every field that travels stands in
//! one of the two, which `tests/gave_way.rs` holds.

use crate::json::{Element, Object};

/// The fields of the settings and of Prep that are worth telling of.
pub const WORTH: &[&str] = &["cardLists", "material", "events", "games", "profile"];

/// The fields of the same two of which nothing is said.
pub const QUIET: &[&str] = &[
    "theme",
    "look",
    "logo",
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
    "activeList",
    "ai",
    "present",
    "duel",
    "legalAsOf",
    "genesys",
    "genesysCap",
    "drills",
    "active",
    "sources",
    "earlier",
];

/// What the app itself writes as it goes, where it stands in the document: at a first meeting it is nothing a person had.
pub const THE_APPS: &[&str] =
    &["activeList", "active", "ai.chessyGifts", "ai.persona", "present.open", "duel.deckId", "duel.opponentDeckId"];

/// The names that the first new duel gives the two seats unasked, over the ones every device begins with. Any other is the person's.
const SEATS: [&str; 2] = ["Player 1", "Player 2"];

/// What a sync says of one thing that gave way and was kept.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SaidOf {
    /// The field of the document it stands in.
    pub field: String,
    /// What the person calls it; empty where it has no name.
    pub name: String,
    /// The other device's name.
    pub device: String,
    /// Whether this device's gave way, or the other's.
    pub mine: bool,
    /// Of a list of cards: those that what gave way had and the one in use has not.
    pub also: Vec<i32>,
    /// And those in use that were in the list both began from, which what gave way had no more.
    pub without: Vec<i32>,
}

/// One thing that two devices changed the same field of.
#[derive(Debug, Clone, PartialEq)]
pub struct GaveWay {
    /// The field of the document it stands in: "cardLists".
    pub field: String,
    /// What the person calls it; empty where it has no name.
    pub name: String,
    /// Whether what gave way is this device's own.
    pub mine: bool,
    /// The whole of what gave way, as it was on its device.
    pub value: Element,
    /// [`SaidOf::also`].
    pub also: Vec<i32>,
    /// [`SaidOf::without`].
    pub without: Vec<i32>,
}

/// What of `mine` and `theirs`, both changed since `base`, is not in `made`, which was made of the two.
#[must_use]
pub fn found(base: &Object, mine: &Object, theirs: &Object, made: &Object) -> Vec<GaveWay> {
    let mut out = Vec::new();
    for field in WORTH {
        let (Some(m), Some(t), Some(now)) = (mine.get(field), theirs.get(field), made.get(field)) else { continue };
        let was = base.get(field);
        let mut one = |was: Option<&Object>, m: &Object, t: &Object, now: &Object| {
            let Some(mine) = lost(was, m, t, now) else { return };
            let gone = if mine { m } else { t };
            let (before, had, has) = (was.map(cards).unwrap_or_default(), cards(gone), cards(now));
            out.push(GaveWay {
                also: had.iter().filter(|id| !has.contains(id)).copied().collect(),
                without: before.iter().filter(|id| has.contains(id) && !had.contains(id)).copied().collect(),
                field: (*field).to_string(),
                name: name(gone),
                mine,
                value: Element::Object(gone.clone()),
            });
        };
        match (m, t, now) {
            (Element::Object(m), Element::Object(t), Element::Object(now)) => {
                one(was.and_then(Element::as_object), m, t, now);
            }
            (Element::Array(m), Element::Array(t), Element::Array(now)) => {
                let was = match was {
                    Some(Element::Array(was)) => was.as_slice(),
                    _ => &[],
                };
                for m in m.iter().filter_map(Element::as_object) {
                    let Some(id) = m.get("id") else { continue };
                    if let (Some(t), Some(now)) = (by_id(t, id), by_id(now, id)) {
                        one(by_id(was, id), m, t, now);
                    }
                }
            }
            _ => {}
        }
    }
    out
}

/// Whether a field that both sides changed since `was`, each to another value, stands as one side has it: then the other's gave way, and this
/// is whether that is `m`'s. None where there is no such field, or what was made of it is of both.
fn lost(was: Option<&Object>, m: &Object, t: &Object, now: &Object) -> Option<bool> {
    let was = |key: &str| was.and_then(|was| was.get(key));
    let both = |key: &&str| m.get(key) != t.get(key) && m.get(key) != was(key) && t.get(key) != was(key);
    let keys = crate::ai::distinct(m.keys().chain(t.keys()).map(String::from));
    keys.iter().map(String::as_str).filter(both).find_map(|key| match now.get(key) {
        now if now == t.get(key) => Some(true),
        now if now == m.get(key) => Some(false),
        _ => None,
    })
}

fn by_id<'a>(of: &'a [Element], id: &Element) -> Option<&'a Object> {
    of.iter().filter_map(Element::as_object).find(|one| one.get("id") == Some(id))
}

/// What a list and an event are called, and the opponent of a game.
fn name(of: &Object) -> String {
    let said = ["name", "opponentName"].iter().find_map(|key| of.get(key)?.content());
    said.unwrap_or_default().to_string()
}

/// The cards of a list of cards, each once.
fn cards(of: &Object) -> Vec<i32> {
    let Some(Element::Array(ids)) = of.get("ids") else { return Vec::new() };
    crate::ai::distinct(ids.iter().filter_map(|id| id.content()?.parse().ok()))
}

/// The fields in which this device had something of its own before it met the others, which `made` has not: `mine` beside what every new
/// device begins with, `fresh`.
#[must_use]
pub fn at_first(fresh: &Object, mine: &Object, made: &Object) -> Vec<String> {
    let gone = mine.entries().filter(|(field, had)| gone(field, fresh.get(field), had, made.get(field)));
    gone.map(|(field, _)| field.to_string()).collect()
}

fn gone(at: &str, fresh: Option<&Element>, had: &Element, now: Option<&Element>) -> bool {
    if THE_APPS.contains(&at) || now == Some(had) || fresh == Some(had) {
        return false;
    }
    if let ("duel.names", Element::Array(names)) = (at, had)
        && names.iter().map(Element::content).eq(SEATS.map(Some))
    {
        return false;
    }
    let within = |fresh: Option<&Object>, had: &Object, now: &Object| {
        had.entries()
            .any(|(key, had)| gone(&format!("{at}.{key}"), fresh.and_then(|of| of.get(key)), had, now.get(key)))
    };
    match (had, now) {
        (Element::Object(had), Some(Element::Object(now))) => within(fresh.and_then(Element::as_object), had, now),
        (Element::Array(had), Some(Element::Array(now))) => had.iter().any(|one| {
            let there = one.as_object().and_then(|one| Some((one, by_id(now, one.get("id")?)?)));
            there.map_or_else(|| !now.contains(one), |(one, now)| within(None, one, now))
        }),
        _ => true,
    }
}
