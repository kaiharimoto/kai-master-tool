//! `core/deck/DeckGroupsCodec.kt`: the groups, the lens, the hand goals and the other sets of groups, each under
//! its key of the `.ydkx` payload.
//!
//! Read tolerantly, a malformed shape as empty, the way kotlinx's tree reads: `null` is a primitive whose text is
//! `null`, so a group with a null id is the group `"null"`. Written by replacing exactly the two keys this codec owns
//! and carrying every other as it was; the `groups` key goes after the others, and `groupSets` after it.

use super::deck_groups::{DeckGroup, DeckGroups};
use super::deck_lens::Lens;
use super::group_sets::{GroupSet, GroupSets};
use crate::hand::hand_goal::{Ask, DEFAULT_HAND, HandGoal};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::model::card::CardId;

const KEY: &str = "groups";
const SETS_KEY: &str = "groupSets";

/// `StoredGroups`: what the payload stores.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredGroups {
    /// The groups in use.
    pub groups: DeckGroups,
    /// The lens the deck was left on.
    pub lens: Lens,
    /// The hand goals.
    pub goals: Vec<HandGoal>,
    /// The deck's other sets of groups.
    pub sets: GroupSets,
}

impl Default for StoredGroups {
    /// `StoredGroups.EMPTY`.
    fn default() -> Self {
        Self { groups: DeckGroups::default(), lens: Lens::Deck, goals: Vec::new(), sets: GroupSets::default() }
    }
}

fn object(element: Option<&Element>) -> Option<&Object> {
    element.and_then(Element::as_object)
}

fn list(element: Option<&Element>) -> Option<&[Element]> {
    match element {
        Some(Element::Array(items)) => Some(items),
        _ => None,
    }
}

/// `DeckGroupsCodec.read`.
#[must_use]
pub fn read(extended: Option<&Object>) -> StoredGroups {
    let sets = read_sets(object(extended.and_then(|e| e.get(SETS_KEY))));
    let Some(node) = object(extended.and_then(|e| e.get(KEY))) else {
        return StoredGroups { sets, ..StoredGroups::default() };
    };
    StoredGroups { groups: read_groups(node), lens: read_lens(node), goals: read_goals(node), sets }
}

fn read_groups(node: &Object) -> DeckGroups {
    let groups = list(node.get("defs"))
        .unwrap_or_default()
        .iter()
        .filter_map(|element| {
            let obj = element.as_object()?;
            Some(DeckGroup {
                id: obj.get("id")?.content()?.to_string(),
                name: obj.get("name").and_then(Element::content).unwrap_or("Group").to_string(),
                color: obj.get("color").and_then(Element::int_or_null).unwrap_or(0),
                order: obj.get("order").and_then(Element::int_or_null).unwrap_or(i32::MAX),
            })
        })
        .collect();
    let mut assignments: Vec<(CardId, String)> = Vec::new();
    for (key, value) in object(node.get("cards")).map(Object::entries).into_iter().flatten() {
        let (Some(passcode), Some(group)) = (kotlin::to_int_or_null(key), value.content()) else { continue };
        // As a map: a card given twice keeps its first place and its last group.
        match assignments.iter_mut().find(|(card, _)| card.0 == passcode) {
            Some(entry) => entry.1 = group.to_string(),
            None => assignments.push((CardId(passcode), group.to_string())),
        }
    }
    let mut fitted: Vec<CardId> = Vec::new();
    for item in list(node.get("fitted")).unwrap_or_default() {
        if let Some(id) = item.content().and_then(kotlin::to_int_or_null).map(CardId)
            && !fitted.contains(&id)
        {
            fitted.push(id);
        }
    }
    DeckGroups { groups, assignments, fitted }
}

fn read_sets(node: Option<&Object>) -> GroupSets {
    let Some(node) = node else { return GroupSets::default() };
    let mut sets: Vec<GroupSet> = Vec::new();
    for element in list(node.get("sets")).unwrap_or_default() {
        let Some(obj) = element.as_object() else { continue };
        let Some(id) = obj.get("id").and_then(Element::content).filter(|id| !kotlin::is_blank(id)) else { continue };
        if sets.iter().any(|s| s.id == id) {
            continue;
        }
        let name = obj.get("name").and_then(Element::content).filter(|n| !kotlin::is_blank(n)).unwrap_or(id);
        sets.push(GroupSet { id: id.to_string(), name: name.to_string(), groups: read_groups(obj) });
    }
    let Some(first) = sets.first() else { return GroupSets::default() };
    let active = node
        .get("active")
        .and_then(Element::content)
        .filter(|a| sets.iter().any(|s| s.id == *a))
        .unwrap_or(&first.id)
        .to_string();
    GroupSets { sets, active }
}

fn read_goals(node: &Object) -> Vec<HandGoal> {
    let Some(goals) = list(node.get("goals")) else { return Vec::new() };
    goals
        .iter()
        .filter_map(|element| {
            let obj = element.as_object()?;
            let mut asks: Vec<(String, Ask)> = Vec::new();
            for (group, value) in object(obj.get("asks")).map(Object::entries).into_iter().flatten() {
                let Some(ask) = value.content().and_then(|n| Ask::ENTRIES.into_iter().find(|a| a.name() == n)) else {
                    continue;
                };
                asks.push((group.to_string(), ask));
            }
            let condition = match obj.get("condition") {
                Some(Element::Primitive { content, is_string: true }) => content.clone(),
                _ => String::new(),
            };
            Some(HandGoal {
                id: obj.get("id")?.content()?.to_string(),
                name: obj.get("name").and_then(Element::content).unwrap_or_default().to_string(),
                hand_size: obj.get("hand").and_then(Element::int_or_null).unwrap_or(DEFAULT_HAND),
                asks,
                condition,
            })
        })
        .collect()
}

fn read_lens(node: &Object) -> Lens {
    if let Some(lens) =
        node.get("lens").and_then(Element::content).and_then(|n| Lens::ENTRIES.into_iter().find(|l| l.name() == n))
    {
        return lens;
    }
    if node.get("breakdown").and_then(Element::content) == Some("true") { Lens::Roles } else { Lens::Deck }
}

/// `DeckGroupsCodec.write`: `extended` with the groups key rewritten, or removed when there is nothing to store;
/// none when nothing at all is left.
#[must_use]
pub fn write(extended: Option<&Object>, stored: &StoredGroups) -> Option<Object> {
    let mut out = Object::default();
    for (key, value) in extended.map(Object::entries).into_iter().flatten() {
        if key != KEY && key != SETS_KEY {
            out.put(key, value.clone());
        }
    }
    let sets = (!stored.sets.is_plain()).then(|| write_sets(&stored.sets));
    if !(stored.groups.is_empty() && stored.lens == Lens::Deck && stored.goals.is_empty()) {
        let mut node = Object::default();
        put_groups(&mut node, &stored.groups, Some(stored.lens));
        if !stored.goals.is_empty() {
            let goals = stored.goals.iter().map(write_goal).collect();
            node.put("goals", Element::Array(goals));
        }
        out.put(KEY, Element::Object(node));
    }
    if let Some(sets) = sets {
        out.put(SETS_KEY, Element::Object(sets));
    }
    (!out.is_empty()).then_some(out)
}

fn write_goal(goal: &HandGoal) -> Element {
    let mut obj = Object::default();
    obj.put("id", Element::string(&goal.id));
    obj.put("name", Element::string(&goal.name));
    obj.put("hand", Element::literal(goal.hand_size.to_string()));
    let mut asks = Object::default();
    for (group, ask) in &goal.asks {
        asks.put(group, Element::string(ask.name()));
    }
    obj.put("asks", Element::Object(asks));
    if !kotlin::is_blank(&goal.condition) {
        obj.put("condition", Element::string(&goal.condition));
    }
    Element::Object(obj)
}

/// One set's groups: `defs`, `cards`, the lens when one is given, and `fitted` once a card has been moved there.
fn put_groups(node: &mut Object, groups: &DeckGroups, lens: Option<Lens>) {
    let defs = groups
        .ordered()
        .into_iter()
        .map(|g| {
            let mut def = Object::default();
            def.put("id", Element::string(&g.id));
            def.put("name", Element::string(&g.name));
            def.put("color", Element::literal(g.color.to_string()));
            def.put("order", Element::literal(g.order.to_string()));
            Element::Object(def)
        })
        .collect();
    node.put("defs", Element::Array(defs));
    let mut cards = Object::default();
    for (card, group) in &groups.assignments {
        cards.put(card.0.to_string(), Element::string(group));
    }
    node.put("cards", Element::Object(cards));
    if let Some(lens) = lens {
        node.put("lens", Element::string(lens.name()));
    }
    if !groups.fitted.is_empty() {
        node.put("fitted", Element::Array(groups.fitted.iter().map(|id| Element::literal(id.0.to_string())).collect()));
    }
}

fn write_sets(sets: &GroupSets) -> Object {
    let current = &sets.current().id;
    let mut node = Object::default();
    node.put("active", Element::string(current));
    let list = sets
        .sets
        .iter()
        .map(|set| {
            let mut obj = Object::default();
            obj.put("id", Element::string(&set.id));
            obj.put("name", Element::string(&set.name));
            if set.id != *current {
                put_groups(&mut obj, &set.groups, None);
            }
            Element::Object(obj)
        })
        .collect();
    node.put("sets", Element::Array(list));
    node
}
