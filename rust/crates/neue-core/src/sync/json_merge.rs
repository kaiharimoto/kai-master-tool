//! `core/sync/JsonMerge.kt`: two edits to one JSON document made one, key by key. A key one side changed keeps that side's
//! value, one both changed goes to the newer, and where both hold an object its keys are compared too, one level down. A list
//! of things with ids (Prep's games and events, the lists of cards) is one by one as well, so what each device added is kept
//! (`docs/rust/BUGS.md`, B143).
//!
//! Parity lanes: `sync-json-merge`, `sync-engine`.

use std::collections::HashMap;

use crate::ai::distinct;
use crate::json::{Element, Object};

/// The levels compared: the document's keys, and those of an object under one.
pub const DEPTH: i32 = 2;

/// `JsonMerge.threeWay(base, local, remote, localNewer, depth)`.
#[must_use]
pub fn three_way(base: Option<&Object>, local: &Object, remote: &Object, local_newer: bool, depth: i32) -> Object {
    let mut out = Object::default();
    for k in distinct(local.keys().chain(remote.keys()).chain(base.iter().flat_map(|b| b.keys()))) {
        let (b, l, r) = (base.and_then(|b| b.get(k)), local.get(k), remote.get(k));
        let value = if l == r || r == b {
            l.cloned()
        } else if l == b {
            r.cloned()
        } else if let (true, Some(Element::Object(l)), Some(Element::Object(r))) = (depth > 1, l, r) {
            Some(Element::Object(three_way(b.and_then(Element::as_object), l, r, local_newer, depth - 1)))
        } else if let (Some(Element::Array(l)), Some(Element::Array(r))) = (l, r) {
            let b = match b {
                Some(Element::Array(b)) => &b[..],
                _ => &[],
            };
            let merged = by_id(b, l, r, local_newer, depth);
            Some(Element::Array(merged.unwrap_or_else(|| if local_newer { l.clone() } else { r.clone() })))
        } else if local_newer {
            l.cloned()
        } else {
            r.cloned()
        };
        if let Some(value) = value {
            out.put(k, value);
        }
    }
    out
}

/// `JsonMerge.shared(ancestors, ours, theirs, depth)`: what two edits both came from, of the contents both were made of, the newest first
/// where it is known. They may be of two lines, neither of which held the other's, so it is told thing by thing: where a side has what
/// one of them had, that side has not touched it since, and the first such is where it stood. To lack a thing is to have it so too, but
/// for one of a list of things with ids: an id does not come again by itself, and what any of them held was in both.
#[must_use]
pub fn shared(ancestors: &[&Object], ours: &Object, theirs: &Object, depth: i32) -> Object {
    let mut out = Object::default();
    for k in distinct(ancestors.iter().flat_map(|a| a.keys())) {
        let held: Vec<Option<&Element>> = ancestors.iter().map(|a| a.get(k)).collect();
        if let Some(value) = stood(&held, ours.get(k), theirs.get(k), depth) {
            out.put(k, value);
        }
    }
    out
}

/// Where one thing stood in what both came from, of what it was in each.
fn stood(held: &[Option<&Element>], ours: Option<&Element>, theirs: Option<&Element>, depth: i32) -> Option<Element> {
    if let (true, Some(Element::Object(o)), Some(Element::Object(t))) = (depth > 1, ours, theirs) {
        let held: Vec<&Object> = held.iter().flatten().filter_map(|a| a.as_object()).collect();
        return Some(Element::Object(shared(&held, o, t, depth - 1)));
    }
    if let (Some(Element::Array(o)), Some(Element::Array(t))) = (ours, theirs)
        && let (Some(o), Some(t)) = (ids(o), ids(t))
    {
        return Some(Element::Array(stood_by_id(held, &o, &t, depth)));
    }
    let untouched = held.iter().find(|a| ours == **a || theirs == **a);
    untouched.or(held.first()).and_then(|a| a.cloned())
}

/// The same of a list of things with ids, each by its own.
fn stood_by_id(
    held: &[Option<&Element>],
    ours: &HashMap<&str, &Object>,
    theirs: &HashMap<&str, &Object>,
    depth: i32,
) -> Vec<Element> {
    let mut lists: Vec<&Vec<Element>> = Vec::new();
    for a in held.iter().flatten() {
        if let Element::Array(list) = a
            && ids(list).is_some()
        {
            lists.push(list);
        }
    }
    let name = |one: &Element| one.as_object().and_then(id_of).unwrap_or_default().to_string();
    let one = |id: &String| {
        let was: Vec<Option<&Element>> =
            lists.iter().filter_map(|list| list.iter().find(|one| name(one) == *id)).map(Some).collect();
        let of = |side: &HashMap<&str, &Object>| side.get(id.as_str()).map(|o| Element::Object((*o).clone()));
        stood(&was, of(ours).as_ref(), of(theirs).as_ref(), depth)
    };
    distinct(lists.iter().flat_map(|list| list.iter().map(name))).iter().filter_map(one).collect()
}

fn id_of(one: &Object) -> Option<&str> {
    match one.get("id") {
        Some(Element::Primitive { content, is_string: true }) => Some(content),
        _ => None,
    }
}

/// The things of a list by their ids; none where one is no object with an id of its own, and the list is one value.
fn ids(of: &[Element]) -> Option<HashMap<&str, &Object>> {
    let mut out = HashMap::new();
    for one in of {
        let one = one.as_object()?;
        if out.insert(id_of(one)?, one).is_some() {
            return None;
        }
    }
    Some(out)
}

/// Two lists of things with ids made one: what either added is there, what one took out and the other left alone is not, and an
/// edit beats a deletion. In the newer's order, each of the other's after what it followed there.
fn by_id(
    base: &[Element],
    local: &[Element],
    remote: &[Element],
    local_newer: bool,
    depth: i32,
) -> Option<Vec<Element>> {
    let (l, r) = (ids(local)?, ids(remote)?);
    // What cannot be told by its id was there for neither: nothing is taken for deleted.
    let b = ids(base).unwrap_or_default();
    let one = |id: &str| -> Option<Element> {
        let (b, l, r) = (b.get(id).copied(), l.get(id).copied(), r.get(id).copied());
        let kept = match (l, r) {
            (Some(l), Some(r)) if l == r || Some(r) == b => l.clone(),
            (Some(l), Some(r)) if Some(l) == b => r.clone(),
            (Some(l), Some(r)) if depth > 1 => three_way(b, l, r, local_newer, depth - 1),
            (Some(l), Some(r)) => if local_newer { l } else { r }.clone(),
            (Some(only), None) | (None, Some(only)) if Some(only) != b => only.clone(),
            _ => return None,
        };
        Some(Element::Object(kept))
    };
    let name = |of: &Element| of.as_object().and_then(id_of).unwrap_or_default().to_string();
    let (first, second) = if local_newer { (local, remote) } else { (remote, local) };
    let mut order: Vec<String> = first.iter().map(name).collect();
    let mut after = 0;
    for id in second.iter().map(name) {
        if let Some(at) = order.iter().position(|held| *held == id) {
            after = at + 1;
        } else {
            order.insert(after, id);
            after += 1;
        }
    }
    Some(order.iter().filter_map(|id| one(id)).collect())
}
