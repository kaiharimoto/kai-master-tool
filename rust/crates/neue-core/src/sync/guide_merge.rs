//! `core/sync/GuideMerge.kt`: two devices' copies of a guide's book, or of the reader's marks in it, made one. It works on
//! the file's own JSON, so what a later build added survives a merge on this one. Siblings are matched by id, never by
//! place, and where two edits meet on one field both originals are kept beside the result ([`Merged::recover`]).
//!
//! Parity lanes: `sync-guide-merge`, `sync-engine`.
#![allow(clippy::many_single_char_names)]

use super::sync::{ConflictRule, SyncError};
use crate::ai::distinct;
use crate::ai::report::book::guide_book::{self, guide_name_key};
use crate::json::{self, Element, Object};
use crate::kotlin;

/// `GuideMerge.Result`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Merged {
    /// The file to hold from now on.
    pub bytes: Vec<u8>,
    /// Whether both originals are kept for the person to look at.
    pub recover: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Book,
    Chapter,
    Section,
    Block,
    Notes,
    Mark,
    Names,
    Other,
}

/// A text that says something.
fn label(e: Option<&Element>) -> Option<&str> {
    match e {
        Some(Element::Primitive { content, is_string: true }) if !kotlin::is_blank(content) => Some(content),
        _ => None,
    }
}

fn array(e: Option<&Element>) -> Option<&[Element]> {
    match e {
        Some(Element::Array(items)) => Some(items),
        _ => None,
    }
}

fn object(e: Option<&Element>) -> Option<&Object> {
    e.and_then(Element::as_object)
}

/// `GuideMerge.read(rule, bytes)`: the file, or none when it is not whole: bytes that are no text, a book that does not
/// read, and a block the book's forgiving reader would pass over.
#[must_use]
pub fn read(rule: ConflictRule, bytes: &[u8]) -> Option<Object> {
    let text = std::str::from_utf8(bytes).ok()?;
    let Ok(Element::Object(root)) = json::parse_strict(text) else { return None };
    if rule == ConflictRule::GuideNotes {
        // What a mark holds is not looked at: the marks' own reader keeps those it cannot read.
        array(root.get("marks"))?;
        return Some(root);
    }
    label(root.get("title"))?;
    guide_book::read(Some(text))?;
    for chapter in array(root.get("chapters")).unwrap_or_default() {
        for section in array(chapter.as_object()?.get("sections")).unwrap_or_default() {
            let Some(raw) = section.as_object()?.get("blocks") else { continue };
            let whole = |b: &Element| label(b.as_object().and_then(|b| b.get("type"))).is_some();
            if !array(Some(raw))?.iter().all(whole) {
                return None;
            }
        }
    }
    Some(root)
}

/// `GuideMerge.merge(rule, base, mine, theirs, mineNewer)`.
///
/// # Errors
///
/// Neither copy reads.
pub fn merge(
    rule: ConflictRule,
    base: Option<&[u8]>,
    mine: &[u8],
    theirs: &[u8],
    mine_newer: bool,
) -> Result<Merged, SyncError> {
    let (left, right) = match (read(rule, mine), read(rule, theirs)) {
        (None, None) => {
            return Err(SyncError::said("Neither guide copy could be read. Restore a backup and sync again."));
        }
        (None, _) => return Ok(Merged { bytes: theirs.to_vec(), recover: true }),
        (_, None) => return Ok(Merged { bytes: mine.to_vec(), recover: true }),
        (Some(left), Some(right)) => (left, right),
    };
    let original = base.and_then(|b| read(rule, b));
    // The newer side is always read first, so that two devices that look at the same moment write one file and not two that
    // differ in their order alone, each then taking the other's for ever (B148).
    let ((left, mine), (right, theirs)) =
        if mine_newer { ((left, mine), (right, theirs)) } else { ((right, theirs), (left, mine)) };
    let mut merge = Merge { conflict: false };
    let kind = if rule == ConflictRule::GuideBook { Kind::Book } else { Kind::Notes };
    let out = merge.fields(original.as_ref(), &left, &right, kind);
    let bytes = if out == left {
        mine.to_vec()
    } else if out == right {
        theirs.to_vec()
    } else {
        json::to_text(&Element::Object(out)).into_bytes()
    };
    if read(rule, &bytes).is_none() {
        return Ok(Merged { bytes: mine.to_vec(), recover: true });
    }
    Ok(Merged { bytes, recover: merge.conflict || (base.is_some() && original.is_none()) })
}

/// Entries by a key of their own, in the order they came.
type Keyed = Vec<(String, Element)>;

fn at<'a>(of: &'a Keyed, id: &str) -> Option<&'a Element> {
    of.iter().find(|(k, _)| k == id).map(|(_, v)| v)
}

/// Every id of `left`, then those `right` adds.
fn ids<'a>(left: &'a Keyed, right: &'a Keyed) -> impl Iterator<Item = &'a str> {
    left.iter().chain(right.iter().filter(|(k, _)| at(left, k).is_none())).map(|(k, _)| k.as_str())
}

/// Two sides joined, `mine` the newer.
struct Merge {
    conflict: bool,
}

impl Merge {
    /// Two edits of one thing: the newer stands, an edit before a removal, and both originals are kept.
    fn competing(&mut self, mine: Option<&Element>, theirs: Option<&Element>) -> Option<Element> {
        self.conflict = true;
        mine.or(theirs).cloned()
    }

    fn fields(&mut self, base: Option<&Object>, mine: &Object, theirs: &Object, kind: Kind) -> Object {
        let mut out = Object::default();
        if kind == Kind::Mark {
            self.grades(base, mine, theirs, &mut out);
        }
        if kind == Kind::Notes {
            self.reviews(base, mine, theirs, &mut out);
        }
        for key in distinct(mine.keys().chain(theirs.keys())) {
            if (kind == Kind::Mark && (key == "got" || key == "missed"))
                || (kind == Kind::Notes && (key == "reviews" || key == "reviewScope"))
            {
                continue;
            }
            let was = base.and_then(|b| b.get(key));
            if let Some(value) = self.value(was, mine.get(key), theirs.get(key), kind, key) {
                out.put(key, value);
            }
        }
        out
    }

    /// One side's where the other left it as it was; a decision both made apart is nobody's.
    fn decision(&mut self, b: Option<&Element>, m: Option<&Element>, t: Option<&Element>) -> Option<Element> {
        if m == t || t == b {
            return m.cloned();
        }
        if m == b {
            return t.cloned();
        }
        self.conflict = true;
        None
    }

    /// The reviewer's decisions: each stands whole or is asked for again, never one device's reviewer beside another's
    /// verdict. A build that knew neither field changes neither; only an empty map or text clears one.
    fn reviews(&mut self, base: Option<&Object>, mine: &Object, theirs: &Object, out: &mut Object) {
        let none = Element::Object(Object::default());
        let blank = Element::string("");
        let of_base = |key: &str| base.and_then(|b| b.get(key));
        let before = of_base("reviews").unwrap_or(&none);
        let left = mine.get("reviews").unwrap_or(before);
        let right = theirs.get("reviews").unwrap_or(before);
        let old = of_base("reviewScope").unwrap_or(&blank);
        let of = |side: &Object| side.get("reviewScope").unwrap_or(old).clone();
        let Some(scope) = self.decision(Some(old), Some(&of(mine)), Some(&of(theirs))) else {
            // Neither scope can be taken for the other's: a fresh review is asked for.
            out.put("reviewScope", blank);
            out.put("reviews", none);
            return;
        };
        let said = |key: &str| mine.get(key).or(theirs.get(key)).or(of_base(key)).is_some();
        if said("reviewScope") {
            out.put("reviewScope", scope);
        }
        if !said("reviews") {
            return;
        }
        let (Element::Object(b), Element::Object(l), Element::Object(r)) = (before, left, right) else {
            // A later build's container is kept as it is, and one that two edits met on is opened again whole.
            let kept = self.decision(Some(before), Some(left), Some(right));
            out.put("reviews", kept.unwrap_or(none));
            return;
        };
        let mut rows = Object::default();
        for key in distinct(l.keys().chain(r.keys())) {
            if let Some(row) = self.decision(b.get(key), l.get(key), r.get(key)) {
                rows.put(key, row);
            }
        }
        out.put("reviews", Element::Object(rows));
    }

    fn value(
        &mut self,
        b: Option<&Element>,
        m: Option<&Element>,
        t: Option<&Element>,
        kind: Kind,
        key: &str,
    ) -> Option<Element> {
        if m == t || t == b {
            return m.cloned();
        }
        if m == b {
            return t.cloned();
        }
        if matches!((kind, key), (Kind::Book, "updatedAt") | (Kind::Mark, "at") | (Kind::Notes, "version"))
            && let (Some(mine), Some(theirs)) = (long(m), long(t))
        {
            return if mine > theirs { m } else { t }.cloned();
        }
        if kind == Kind::Book && (key == "cardAliases" || key == "archetypes") {
            return Some(self.names(object(b), object(m), object(t)));
        }
        if [b, m, t].into_iter().flatten().all(|e| matches!(e, Element::Array(_))) {
            let (before, left, right) =
                (array(b).unwrap_or_default(), array(m).unwrap_or_default(), array(t).unwrap_or_default());
            if matches!((kind, key), (Kind::Mark, "ticks") | (Kind::Book, "sources")) {
                let mut all = distinct(left.iter().chain(right).cloned());
                all.retain(|x| !before.contains(x) || (left.contains(x) && right.contains(x)));
                return Some(Element::Array(all));
            }
            let child = match (kind, key) {
                (Kind::Book, "chapters") => Some(Kind::Chapter),
                (Kind::Chapter, "sections") => Some(Kind::Section),
                (Kind::Section, "blocks") => Some(Kind::Block),
                (Kind::Notes, "marks") => Some(Kind::Mark),
                _ => None,
            };
            if let Some(child) = child {
                return self.siblings(before, left, right, child).or_else(|| self.competing(m, t));
            }
        }
        if let (Some(Element::Object(mine)), Some(Element::Object(theirs))) = (m, t)
            && matches!(b, None | Some(Element::Object(_)))
        {
            return Some(Element::Object(self.fields(object(b), mine, theirs, Kind::Other)));
        }
        self.competing(m, t)
    }

    /// The names the guide gives its cards or strategies: one name however its case and quote marks are written.
    fn names(&mut self, b: Option<&Object>, m: Option<&Object>, t: Option<&Object>) -> Element {
        // Each name's key, then the name as it is written and what it stands for.
        let names = |of: Option<&Object>| {
            let mut out: Vec<(String, String, Element)> = Vec::new();
            for (name, value) in of.iter().flat_map(|o| o.entries()) {
                let row = (guide_name_key(name), name.to_string(), value.clone());
                match out.iter_mut().find(|(k, ..)| *k == row.0) {
                    Some(held) => *held = row,
                    None => out.push(row),
                }
            }
            out
        };
        let (before, left, right) = (names(b), names(m), names(t));
        let mut out = Object::default();
        for id in distinct(left.iter().chain(&right).map(|(k, ..)| k.as_str())) {
            let find = |of: &'_ [(String, String, Element)]| of.iter().find(|(k, ..)| k == id).cloned();
            let (was, l, r) = (find(&before), find(&left), find(&right));
            let written = l.as_ref().or(r.as_ref());
            let Some(name) = written.map(|(_, name, _)| name.clone()) else { continue };
            let value = |of: &'_ Option<(String, String, Element)>| of.as_ref().map(|(.., v)| v.clone());
            let (was, l, r) = (value(&was), value(&l), value(&r));
            if let Some(kept) = self.value(was.as_ref(), l.as_ref(), r.as_ref(), Kind::Names, &name) {
                out.put(name, kept);
            }
        }
        Element::Object(out)
    }

    /// Each hand's grade once, so one puzzle is never both right and wrong.
    fn grades(&mut self, base: Option<&Object>, mine: &Object, theirs: &Object, out: &mut Object) {
        const NAMES: [&str; 2] = ["got", "missed"];
        let grades_of = |mark: Option<&Object>| {
            let mut held: Vec<(Element, Element)> = Vec::new();
            for name in NAMES {
                for hand in array(mark.and_then(|m| m.get(name))).unwrap_or_default() {
                    match held.iter_mut().find(|(h, _)| h == hand) {
                        Some(row) => row.1 = Element::string(name),
                        None => held.push((hand.clone(), Element::string(name))),
                    }
                }
            }
            held
        };
        let (a, l, r) = (grades_of(base), grades_of(Some(mine)), grades_of(Some(theirs)));
        let grade = |of: &'_ [(Element, Element)], hand: &Element| {
            of.iter().find(|(h, _)| h == hand).map(|(_, grade)| grade.clone())
        };
        let mut hands: Vec<(Option<Element>, Element)> = Vec::new();
        for hand in distinct(l.iter().chain(&r).map(|(h, _)| h)) {
            let (b, m, t) = (grade(&a, hand), grade(&l, hand), grade(&r, hand));
            hands.push((self.value(b.as_ref(), m.as_ref(), t.as_ref(), Kind::Other, ""), hand.clone()));
        }
        for name in NAMES {
            let named =
                |(g, hand): &(Option<Element>, Element)| (label(g.as_ref()) == Some(name)).then(|| hand.clone());
            let of: Vec<Element> = hands.iter().filter_map(named).collect();
            if !of.is_empty() {
                out.put(name, Element::Array(of));
            }
        }
    }

    /// Siblings matched by their ids; none where one has no id or two share one, which nobody can guess at.
    fn siblings(&mut self, base: &[Element], mine: &[Element], theirs: &[Element], kind: Kind) -> Option<Element> {
        let (a, l, r) = (keyed(base, kind)?, keyed(mine, kind)?, keyed(theirs, kind)?);
        let mut found: Keyed = Vec::new();
        for id in ids(&l, &r) {
            let (b, m, t) = (at(&a, id), at(&l, id), at(&r, id));
            let result = if m == t || t == b {
                m.cloned()
            } else if m == b {
                t.cloned()
            } else if let (Some(mo), Some(to)) = (object(m), object(t))
                && (kind != Kind::Block || mo.get("type") == to.get("type"))
            {
                Some(Element::Object(self.fields(object(b), mo, to, kind)))
            } else {
                self.competing(m, t)
            };
            if let Some(result) = result {
                found.push((id.to_string(), result));
            }
        }
        // One side's new order is kept, and each new sibling stands after the nearest one before it that is still there.
        let shared = |id: &str| at(&a, id).is_some() && at(&l, id).is_some() && at(&r, id).is_some();
        let order = |of: &'_ Keyed| of.iter().map(|(k, _)| k.clone()).filter(|k| shared(k)).collect::<Vec<_>>();
        let (old, left, right) = (order(&a), order(&l), order(&r));
        if left != old && right != old && left != right && kind != Kind::Mark {
            self.conflict = true;
        }
        let use_left = (left == old) == (right == old) || left != old;
        let (main, other) = if use_left { (&l, &r) } else { (&r, &l) };
        let mut extra: Vec<(Option<&str>, &Element)> = Vec::new();
        let mut after: Option<&str> = None;
        for (id, _) in other {
            let Some(e) = at(&found, id) else { continue };
            if at(main, id).is_some() {
                after = Some(id);
            } else {
                extra.push((after, e));
            }
        }
        let behind = |id: Option<&str>| -> Vec<Element> {
            extra.iter().filter(|(a, _)| *a == id).map(|(_, e)| (*e).clone()).collect()
        };
        let mut out: Vec<Element> = behind(None);
        for (id, _) in main {
            let Some(e) = at(&found, id) else { continue };
            out.push(e.clone());
            out.extend(behind(Some(id)));
        }
        Some(Element::Array(out))
    }
}

fn keyed(items: &[Element], kind: Kind) -> Option<Keyed> {
    let mut out: Keyed = Vec::new();
    for item in items {
        let named = |key: &str| label(item.as_object().and_then(|o| o.get(key)));
        let id = if kind == Kind::Mark {
            named("block").map_or_else(|| format!("unread:{}", json::to_text(item)), |b| format!("block:{b}"))
        } else {
            named("id")?.to_string()
        };
        if at(&out, &id).is_some() {
            return None;
        }
        out.push((id, item.clone()));
    }
    Some(out)
}

/// `(e as? JsonPrimitive)?.longOrNull`.
pub(super) fn long(e: Option<&Element>) -> Option<i64> {
    let Some(Element::Primitive { content, .. }) = e else { return None };
    json::decode_long(&Element::literal(content.trim_matches([' ', '\n', '\r', '\t']))).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// B148: two devices that join the same two sides write the same file, whichever of them is the newer.
    #[test]
    fn a_merge_is_the_same_file_on_both_devices() {
        let base = br#"{"title":"T","chapters":[]}"#.as_slice();
        let (left, right) = (br#"{"title":"T","desk":1,"chapters":[]}"#, br#"{"phone":2,"title":"T","chapters":[]}"#);
        let one = |mine: &[u8], theirs: &[u8], newer| {
            merge(ConflictRule::GuideBook, Some(base), mine, theirs, newer).expect("both read").bytes
        };
        for newer in [true, false] {
            assert_eq!(one(left, right, newer), one(right, left, !newer));
        }
        // One guide written in two orders: the newer's own bytes on both.
        let turned = br#"{"chapters":[],"title":"T"}"#.as_slice();
        assert_eq!((one(base, turned, true), one(turned, base, false)), (base.to_vec(), base.to_vec()));
    }
}
