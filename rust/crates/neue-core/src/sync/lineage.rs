//! What a version of a file was made of, and what that was made of: enough of the past to tell what two edits truly both began from
//! (`docs/rust/BUGS.md`, B901 and B1006). Rust's own: the Kotlin app passes over a version's `line` and writes none.
//!
//! A version is known by who made it and when, which no device says twice of one file ([`last_said`]). Every time in here is only
//! ever held against another of the same line, where the later always has the later time, so no clock can put them in a wrong order.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::rc::Rc;

use super::json_merge::{self, Step};
use super::sync::{ConflictRule, Manifest, Version, rule};
use crate::json::Element;
use crate::kotlinx::Map;
use crate::kotlinx_class;

kotlinx_class! {
    /// `Past`: one version in the line of another.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Past {
        /// Its content; empty for a deletion.
        "hash" => pub hash: String = String::new(),
        /// When it was made, by its device's clock.
        "at" => pub at: i64,
        /// Who made it.
        "by" => pub by: String,
        /// Which others of the line it was made of, by their places.
        "of" => pub of: Vec<i32> = Vec::new(),
        /// Of one an app of before made, which says nothing of its line: the last it held of each writer. Which others those are is told
        /// anew by each that knows more of them.
        "seen" => pub seen: Option<Map<String, i64>> = None,
    }
}

/// Who made a version, and when.
pub type Key = (String, i64);

/// How many of the newest a line keeps, beside those some device still stands on.
const LONG: usize = 16;

/// Whether two edits of `path` are made one, so that what both began from is worth knowing.
#[must_use]
pub fn keeps(path: &str) -> bool {
    !matches!(rule(path), ConflictRule::KeepBoth | ConflictRule::Newer)
}

/// No clock says this, the year 10000, or later. A list that does was spoilt, and what is made next is not held to it.
const NEVER: i64 = 253_402_300_800_000;

/// A version's own key.
#[must_use]
pub fn key(v: &Version) -> Key {
    (v.device.clone(), v.at)
}

/// Whether `r`, which holds the same as is here, was made without something that `b`, which this device agreed, was made of; or without
/// `b` itself, where what is here was `changed` since.
#[must_use]
pub fn forgets(path: &str, b: Option<&Version>, changed: bool, r: &Version) -> bool {
    let line = b.filter(|b| keeps(path) && *b != r).and_then(|b| b.guide.as_ref()?.line.as_ref());
    let (Some(line), Some(theirs)) = (line, &r.guide) else { return false };
    let held = |past: &Past| theirs.has(&past.by, past.at) || past.by == r.device && past.at == r.at;
    !line.iter().skip(usize::from(!changed)).all(held)
}

/// The latest time `device` has said of `path` anywhere: what it says next is later, or whoever saw the first would take it for known.
#[must_use]
pub fn last_said<'a>(known: impl Iterator<Item = &'a Version>, device: &str) -> i64 {
    let own = known.flat_map(|v| {
        let seen = v.guide.iter().flat_map(|g| &g.seen.0).map(|(d, at)| (d, *at));
        seen.chain([(&v.device, v.at)]).filter(|(d, at)| *d == device && *at < NEVER)
    });
    own.map(|(_, at)| at).fold(i64::MIN, i64::max)
}

/// One version as the line holds it.
#[derive(Debug, Default)]
struct Held {
    hash: String,
    made: BTreeSet<Key>,
    seen: Option<Map<String, i64>>,
}

/// Every version of one file that is told of, each with its content and what it was made of.
#[derive(Debug, Default)]
pub struct Lines(BTreeMap<Key, Held>);

impl Lines {
    /// What `known` tell. Of one that says nothing of its line, made by an app of before, what it holds of the others' says it.
    #[must_use]
    pub fn of<'a>(known: impl Iterator<Item = &'a Version>) -> Self {
        let mut out = Self::default();
        for v in known {
            let Some(guide) = &v.guide else { continue };
            let Some(line) = &guide.line else {
                let held = out.0.entry(key(v)).or_default();
                v.content().unwrap_or_default().clone_into(&mut held.hash);
                held.seen = Some(guide.seen.clone());
                continue;
            };
            let name = |at: i32| line.get(usize::try_from(at).ok()?).map(|p| (p.by.clone(), p.at));
            for past in line {
                let held = out.0.entry((past.by.clone(), past.at)).or_default();
                held.hash.clone_from(&past.hash);
                held.made.extend(past.of.iter().filter_map(|at| name(*at)));
                if held.seen.is_none() {
                    held.seen.clone_from(&past.seen);
                }
            }
        }
        // The earliest first, so that what one was made of is known by the time another is asked of.
        let mut untold: Vec<Key> =
            out.0.iter().filter(|(_, held)| held.seen.is_some()).map(|(own, _)| own.clone()).collect();
        untold.sort_by_key(|(_, at)| *at);
        for own in untold {
            let Some(seen) = out.0.get(&own).and_then(|held| held.seen.as_ref()) else { continue };
            let within = |(by, at): &Key| *at < own.1 && seen.0.iter().any(|(device, last)| device == by && last >= at);
            let within: Vec<Key> = out.0.keys().filter(|one| within(one)).cloned().collect();
            let made = out.nearest(within);
            out.0.entry(own).or_default().made = made;
        }
        out
    }

    /// `key` with `hash`, made of `parents`.
    pub fn put(&mut self, key: Key, hash: String, parents: Vec<Key>) {
        let parents = parents.into_iter().filter(|p| self.0.contains_key(p)).collect();
        let made = self.nearest(parents);
        self.0.insert(key, Held { hash, made, seen: None });
    }

    /// A version's content; none for one that is not known.
    #[must_use]
    pub fn content(&self, key: &Key) -> Option<&str> {
        self.0.get(key).map(|held| held.hash.as_str())
    }

    /// What `key` was made of.
    fn made(&self, key: &Key) -> impl Iterator<Item = &Key> {
        self.0.get(key).into_iter().flat_map(|held| &held.made)
    }

    /// `of`, and all they were made of.
    #[must_use]
    pub fn past(&self, of: &[Key]) -> HashSet<Key> {
        let (mut out, mut left) = (HashSet::new(), of.to_vec());
        while let Some(one) = left.pop() {
            if let Some(held) = self.0.get(&one)
                && out.insert(one)
            {
                left.extend(held.made.iter().cloned());
            }
        }
        out
    }

    /// Those of `keys` that none of the others was made of.
    fn nearest(&self, keys: Vec<Key>) -> BTreeSet<Key> {
        let under: HashSet<Key> = keys
            .iter()
            .flat_map(|key| {
                let made: Vec<Key> = self.made(key).cloned().collect();
                self.past(&made)
            })
            .collect();
        keys.into_iter().filter(|key| !under.contains(key)).collect()
    }

    /// What both `one` and `other` were made of, and nothing newer was: the earliest first.
    #[must_use]
    pub fn meet(&self, one: &HashSet<Key>, other: &HashSet<Key>) -> Vec<Key> {
        let mut out: Vec<Key> = self.nearest(one.intersection(other).cloned().collect()).into_iter().collect();
        out.sort_by_key(|(by, at)| (*at, by.clone()));
        out
    }

    /// The line of `key`: the newest, and those of `stood`. One left out is passed over: what was made of it is of what it was made of.
    #[must_use]
    pub fn line(&self, key: &Key, stood: &HashSet<Key>) -> Vec<Past> {
        let mut all: Vec<Key> = self.past(std::slice::from_ref(key)).into_iter().collect();
        // What another was made of has an earlier time than it.
        all.sort_by_key(|(by, at)| (Reverse(*at), by.clone()));
        let mut n = 0;
        all.retain(|one| {
            n += 1;
            n <= LONG || stood.contains(one)
        });
        let places: BTreeMap<&Key, usize> = all.iter().enumerate().map(|(at, one)| (one, at)).collect();
        let made = |one: &Key| {
            let (mut found, mut seen) = (Vec::new(), HashSet::new());
            let mut left: Vec<Key> = self.made(one).cloned().collect();
            while let Some(p) = left.pop() {
                if !seen.insert(p.clone()) {
                    continue;
                }
                if places.contains_key(&p) {
                    found.push(p);
                } else {
                    left.extend(self.made(&p).cloned());
                }
            }
            let mut of: Vec<i32> = self.nearest(found).iter().filter_map(|p| i32::try_from(places[p]).ok()).collect();
            of.sort_unstable();
            of
        };
        all.iter()
            .map(|one| {
                let held = &self.0[one];
                Past { hash: held.hash.clone(), at: one.1, by: one.0.clone(), of: made(one), seen: held.seen.clone() }
            })
            .collect()
    }
}

/// One side of two edits: what it holds, which versions that is made of, and when it was changed here since, where it was.
pub struct Side {
    /// What it holds.
    pub holds: Element,
    /// The versions it is made of.
    pub of: Vec<Key>,
    /// When it was changed since, and by nobody told yet.
    pub since: Option<i64>,
}

/// When a side's value was set.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Set {
    /// Here, since the last sync, and at that time.
    Now(i64),
    /// By that version.
    By(Key),
}

/// Which of two values that both sides changed is the newer: each was set by the first of its line that has it, and that one's time
/// counts, not that of an edit made of it since (`docs/rust/BUGS.md`, B1007).
pub struct Judge<'a> {
    /// What was made of which.
    pub lines: &'a Lines,
    /// What a version of a content held, asked of the store once and only where two values are held against each other.
    pub contents: &'a dyn Fn(&str) -> Option<Rc<Element>>,
    /// This device: what it changes now is later than all it said before, whatever its clock says (B1005).
    pub me: &'a str,
}

impl Judge<'_> {
    /// Whether what `one` has at `way` was set later than what `other` has there.
    #[must_use]
    pub fn later(&self, one: &Side, other: &Side, way: &[Step]) -> bool {
        match (self.set(one, way), self.set(other, way)) {
            (Set::Now(at), Set::By(key)) => key.0 == self.me || at > key.1,
            (Set::By(key), Set::Now(at)) => !(key.0 == self.me || at > key.1),
            (Set::Now(one), Set::Now(other)) => one > other,
            (Set::By(one), Set::By(other)) => {
                if self.lines.past(std::slice::from_ref(&one)).contains(&other) {
                    return true;
                }
                if self.lines.past(std::slice::from_ref(&other)).contains(&one) {
                    return false;
                }
                (one.1, one.0) > (other.1, other.0)
            }
        }
    }

    fn set(&self, side: &Side, way: &[Step]) -> Set {
        let value = json_merge::at(&side.holds, way);
        let made =
            side.of.iter().filter_map(|key| self.first(key, way, value)).max_by_key(|key| (key.1, key.0.clone()));
        match (made, side.since, side.of.iter().max_by_key(|key| key.1)) {
            (Some(key), _, _) => Set::By(key),
            (None, Some(at), _) => Set::Now(at),
            (None, None, Some(key)) => Set::By(key.clone()),
            (None, None, None) => Set::Now(i64::MIN),
        }
    }

    /// The first in the line of `key` to hold `value` at `way`, where `key` itself does; of several that set it by themselves the latest.
    fn first(&self, key: &Key, way: &[Step], value: Option<&Element>) -> Option<Key> {
        let holds = |key: &Key| {
            let held = self.lines.content(key).and_then(self.contents);
            held.is_some_and(|held| json_merge::at(&held, way) == value)
        };
        if !holds(key) {
            return None;
        }
        let (mut out, mut seen, mut left) = (Vec::new(), HashSet::new(), vec![key.clone()]);
        while let Some(one) = left.pop() {
            if !seen.insert(one.clone()) {
                continue;
            }
            let from: Vec<Key> = self.lines.made(&one).filter(|made| holds(made)).cloned().collect();
            if from.is_empty() {
                out.push(one);
            }
            left.extend(from);
        }
        out.into_iter().max_by_key(|key| (key.1, key.0.clone()))
    }
}

/// `manifests` with the line of each version that an app of before handed on without it, as `agreed` or another list has it.
#[must_use]
pub fn told_again(mut manifests: Vec<Manifest>, agreed: &[(String, Version)]) -> Vec<Manifest> {
    let mut lines: BTreeMap<(String, Key, String), Vec<Past>> = BTreeMap::new();
    let mut lacks = false;
    for (path, v) in agreed.iter().chain(manifests.iter().flat_map(|m| &m.items.0)).filter(|(path, _)| keeps(path)) {
        match v.guide.as_ref().map(|g| &g.line) {
            Some(Some(line)) => {
                lines.entry((path.clone(), key(v), v.hash.clone())).or_insert_with(|| line.clone());
            }
            _ => lacks = true,
        }
    }
    if !lacks || lines.is_empty() {
        return manifests;
    }
    for (path, v) in manifests.iter_mut().flat_map(|m| &mut m.items.0).filter(|(path, _)| keeps(path)) {
        let own = (path.clone(), key(v), v.hash.clone());
        if let Some(guide) = v.guide.as_mut().filter(|g| g.line.is_none()) {
            guide.line = lines.get(&own).cloned();
        }
    }
    manifests
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::guide_history::GuideHistory;

    fn made(by: &str, at: i64, seen: &[(&str, i64)], line: Option<Vec<Past>>) -> Version {
        let seen = Map(seen.iter().map(|(d, at)| ((*d).to_string(), *at)).collect());
        let guide = Some(GuideHistory { seen, bases: Vec::new(), line });
        Version { hash: format!("{by}{at}"), at, device: by.to_string(), deleted: false, guide }
    }

    fn own(by: &str, at: i64) -> Key {
        (by.to_string(), at)
    }

    #[test]
    fn a_device_says_no_time_twice_and_no_spoilt_one_is_gone_by() {
        let all = [made("a", 5, &[("b", 9)], None), made("b", 7, &[], None), made("c", 3, &[("b", NEVER)], None)];
        assert_eq!(last_said(all.iter(), "b"), 9);
        assert_eq!(last_said(all.iter(), "a"), 5);
        assert_eq!(last_said(all.iter(), "nobody"), i64::MIN);
        let late = made("c", 3, &[("b", NEVER - 1)], None);
        assert_eq!(last_said(all.iter().chain([&late]), "b"), NEVER - 1);
    }

    /// What an app of before made is told of by one that knew less, and then by one that knows what it was made of.
    #[test]
    fn what_an_app_of_before_was_made_of_is_told_anew_by_who_knows_more() {
        let (first, second) = (made("old", 1, &[], None), made("old", 4, &[("old", 1)], None));
        let third = made("old", 6, &[("old", 4)], None);
        // It had not seen the second.
        let mut little = Lines::of([&first, &third].into_iter());
        little.put(own("new", 8), "new8".into(), vec![own("old", 6)]);
        let line = little.line(&own("new", 8), &HashSet::new());
        assert_eq!(line.iter().map(|p| p.at).collect::<Vec<_>>(), [8, 6, 1]);
        let said = made("new", 8, &[("old", 6)], Some(line));
        let more = Lines::of([&said, &second].into_iter());
        let past = |of: Key| more.past(&[of]);
        assert!(past(own("new", 8)).contains(&own("old", 4)));
        assert_eq!(more.meet(&past(own("new", 8)), &past(own("old", 4))), [own("old", 4)]);
    }
}
