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

/// The way to a value from the document's top: a key, or in a list the thing of that id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// An object's key.
    Key(String),
    /// A list's thing.
    Id(String),
}

/// What is at `way` in `document`; none where there is nothing.
#[must_use]
pub fn at<'a>(document: &'a Element, way: &[Step]) -> Option<&'a Element> {
    way.iter().try_fold(document, |here, step| match (step, here) {
        (Step::Key(key), Element::Object(object)) => object.get(key),
        (Step::Id(id), Element::Array(list)) => {
            list.iter().find(|one| one.as_object().and_then(id_of) == Some(id.as_str()))
        }
        _ => None,
    })
}

/// Whether, of what both sides changed at a way, the local value is the newer.
pub type Newer<'a> = &'a mut dyn FnMut(&[Step]) -> bool;

/// `JsonMerge.threeWay(base, local, remote, localNewer, depth)`.
#[must_use]
pub fn three_way(base: Option<&Object>, local: &Object, remote: &Object, local_newer: bool, depth: i32) -> Object {
    judged(base, local, remote, &mut Judged { local_newer, newer: &mut |_| local_newer, way: Vec::new() }, depth)
}

/// [`three_way`], where which of two values is the newer is asked of each by itself; the order of a list is the newer document's.
#[must_use]
pub fn three_way_by(
    base: Option<&Object>,
    local: &Object,
    remote: &Object,
    local_newer: bool,
    newer: Newer<'_>,
    depth: i32,
) -> Object {
    judged(base, local, remote, &mut Judged { local_newer, newer, way: Vec::new() }, depth)
}

struct Judged<'a> {
    local_newer: bool,
    newer: Newer<'a>,
    way: Vec<Step>,
}

impl Judged<'_> {
    fn local(&mut self, step: Step) -> bool {
        self.within(step, |it| (it.newer)(&it.way))
    }

    fn within<T>(&mut self, step: Step, of: impl FnOnce(&mut Self) -> T) -> T {
        self.way.push(step);
        let out = of(self);
        self.way.pop();
        out
    }
}

fn judged(base: Option<&Object>, local: &Object, remote: &Object, by: &mut Judged<'_>, depth: i32) -> Object {
    let mut out = Object::default();
    for k in distinct(local.keys().chain(remote.keys()).chain(base.iter().flat_map(|b| b.keys()))) {
        let (b, l, r) = (base.and_then(|b| b.get(k)), local.get(k), remote.get(k));
        let value = if l == r || r == b {
            l.cloned()
        } else if l == b {
            r.cloned()
        } else if let (true, Some(Element::Object(l)), Some(Element::Object(r))) = (depth > 1, l, r) {
            let key = Step::Key(k.to_string());
            Some(Element::Object(by.within(key, |by| judged(b.and_then(Element::as_object), l, r, by, depth - 1))))
        } else if let (Some(Element::Array(l)), Some(Element::Array(r))) = (l, r) {
            let b = match b {
                Some(Element::Array(b)) => &b[..],
                _ => &[],
            };
            let key = Step::Key(k.to_string());
            let merged = by.within(key.clone(), |by| by_id(b, l, r, by, depth));
            Some(Element::Array(merged.unwrap_or_else(|| if by.local(key) { l.clone() } else { r.clone() })))
        } else if by.local(Step::Key(k.to_string())) {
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
    by: &mut Judged<'_>,
    depth: i32,
) -> Option<Vec<Element>> {
    let (l, r) = (ids(local)?, ids(remote)?);
    let local_newer = by.local_newer;
    // What cannot be told by its id was there for neither: nothing is taken for deleted.
    let b = ids(base).unwrap_or_default();
    let mut one = |id: &str| -> Option<Element> {
        let step = || Step::Id(id.to_string());
        let (b, l, r) = (b.get(id).copied(), l.get(id).copied(), r.get(id).copied());
        let kept = match (l, r) {
            (Some(l), Some(r)) if l == r || Some(r) == b => l.clone(),
            (Some(l), Some(r)) if Some(l) == b => r.clone(),
            (Some(l), Some(r)) if depth > 1 => by.within(step(), |by| judged(b, l, r, by, depth - 1)),
            (Some(l), Some(r)) => if by.local(step()) { l } else { r }.clone(),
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
