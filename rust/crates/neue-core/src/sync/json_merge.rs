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
