//! `core/sync/JsonMerge.kt`: two edits to one JSON document made one, key by key. A key one side changed keeps that side's
//! value, one both changed goes to the newer, and where both hold an object its keys are compared too, one level down.
//!
//! Parity lanes: `sync-json-merge`, `sync-engine`.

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
