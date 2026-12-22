//! `core/ai/brain/sleep/SleepGate.kt`: what "not degraded" means, held by code: a change to a deck's brain is judged by
//! diffing the brain before and after as sets, and by the frozen probes. A breach names its rule and its item; an op with
//! one is refused, never applied. The thirteen rules, by the word a breach of each carries:
//!
//! 1. `kept`: a known item leaves only for a successor that holds its sources and is known as well.
//! 2. `sources`: no source leaves the workspace.
//! 3. `numbers`: no proof leaves the ledger.
//! 4. `ids`: never reused, and a forward always lands on an entry.
//! 5. `pinned`: untouched, and never cooled.
//! 6. `check`: a check stays on the entry it ran, or is archived with it whole.
//! 7. `person`: the person's own words stay byte for byte, still marked theirs.
//! 8. `attribution`: every "(per …)" in the guide stays.
//! 9. `refutation`: a contradicted item is never merged away, archived or cooled.
//! 10. `floor`: nothing checked is cooled, nor the last entry about a card, a matchup or a kind.
//! 11. `guide`: every guide entry stays, or forwards to one that does.
//! 12. `recall`: no probe is lost.
//! 13. `runs`: a check record is only replaced by a newer one, and no state rises with no run behind it.
//!
//! Parity lane: `ai-sleep`.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::ai::brain::brain_items::{self, BrainItem, BrainState, PERSON};
use crate::ai::playbook::playbook::{Play, line_print};
use crate::ai::take;
use crate::kotlin;
use crate::kotlin::regex::Regex;

use super::sleep::{BrainView, PROPOSED, Probes, REFUSED, SleepOp};
use super::sleep_find::{item, last_covering, weight};
use super::sleep_ops::{self, raw};
use super::sleep_probes;

/// `SleepGate.Breach`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breach {
    /// The rule.
    pub rule: &'static str,
    /// The item, or `-`.
    pub id: String,
    /// What it broke.
    pub words: String,
}

impl std::fmt::Display for Breach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} — {}", self.rule, self.id, self.words)
    }
}

/// How a view's states and items are read, as `BrainItems` reads them for the deck.
pub type Reads<'a> = &'a dyn Fn(&BrainView) -> (BrainView, Vec<BrainItem>);

/// Every source's reference, trimmed and in lower case, once, in order.
fn refs<'a>(plays: impl IntoIterator<Item = &'a Play>) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::new();
    let all = plays.into_iter().flat_map(|p| &p.sources).map(|s| kotlin::lowercase(kotlin::trim(&s.ref_)));
    all.filter(|r| seen.insert(r.clone())).collect()
}

struct Held<'a> {
    before: &'a BrainView,
    after: &'a BrainView,
    was: HashMap<&'a str, BrainState>,
    now: HashMap<&'a str, BrainState>,
    entries: HashMap<&'a str, &'a Play>,
    out: Vec<Breach>,
}

impl<'a> Held<'a> {
    fn breach(&mut self, rule: &'static str, id: &str, words: impl Into<String>) {
        self.out.push(Breach { rule, id: id.to_string(), words: words.into() });
    }

    fn cooled(&self, id: &str) -> bool {
        self.after.marks.cold.0.iter().any(|x| x == id) && !self.before.marks.cold.0.iter().any(|x| x == id)
    }

    /// The entry that holds `id` now.
    fn successor(&self, id: &str) -> Option<&'a Play> {
        self.entries.get(self.after.book.forward(id).as_str()).copied()
    }
}

/// `SleepGate.hold(before, after, probes, itemsAfter)`: every breach, in the order the rules are read.
#[must_use]
pub fn hold(before: &BrainView, after: &BrainView, probes: &Probes, items_after: &[BrainItem]) -> Vec<Breach> {
    let mut held = Held {
        before,
        after,
        was: before.by_id(),
        now: after.by_id(),
        entries: after.book.entries.iter().map(|p| (p.id.as_str(), p)).collect(),
        out: Vec::new(),
    };
    for p in &before.book.entries {
        entry(&mut held, p);
    }
    worn(&mut held);
    let archived =
        |v: &'_ BrainView| -> Vec<String> { refs(v.book.entries.iter().chain(v.archive.iter().map(|a| &a.play))) };
    // 2. Sources: on an entry or in the archive.
    let kept: HashSet<String> = archived(after).into_iter().collect();
    for lost in archived(before).into_iter().filter(|r| !kept.contains(r)) {
        held.breach("sources", "-", format!("the source “{lost}” left the workspace"));
    }
    ids(&mut held);
    guide(&mut held);
    floors(&mut held);
    runs(&mut held);
    // 12. The probes.
    for p in probes.table.iter().filter(|p| !sleep_probes::table(after, p)) {
        held.breach("recall", &p.id, "no longer reaches the table at its own position");
    }
    for p in probes.chat.iter().filter(|p| !sleep_probes::chat(after, items_after, p)) {
        held.breach("recall", &p.id, "no longer found in chat by its cards");
    }
    held.out
}

/// Rules 9, 5, 1, 7 and 6, of one entry as it was.
fn entry(held: &mut Held<'_>, p: &Play) {
    let id = item(p);
    let state = held.was.get(id.as_str()).copied();
    let stands = held.entries.get(p.id.as_str()).copied();
    // 9. A refutation stays where it is, warm.
    if state == Some(BrainState::Contradicted) {
        if stands.is_none() {
            held.breach(
                "refutation",
                &id,
                "a contradicted entry left; it is what stops a wrong line being learned again",
            );
        }
        if held.cooled(&id) {
            held.breach("refutation", &id, "a contradicted entry was cooled");
        }
    }
    // 5. Pinned: untouched.
    if held.before.marks.pinned.0.contains(&id) {
        if stands != Some(p) {
            held.breach("pinned", &id, "a pinned entry changed");
        }
        if held.cooled(&id) {
            held.breach("pinned", &id, "a pinned entry was cooled");
        }
    }
    let Some(s) = held.successor(&p.id) else {
        held.breach("kept", &id, "it left with no entry holding it");
        return;
    };
    // 1. Sources on the successor; known as well as before.
    let theirs = refs([s]);
    let missing: Vec<String> = refs([p]).into_iter().filter(|r| !theirs.contains(r)).collect();
    if let Some(first) = missing.first() {
        let words = format!("its successor {} lacks {} of its sources ({first})", s.id, missing.len());
        held.breach("kept", &id, words);
    }
    let now = held.now.get(item(s).as_str()).copied();
    if let Some(known @ (BrainState::Checked | BrainState::Measured | BrainState::Shown)) = state
        && s.id != p.id
        && weight(now) < weight(state)
    {
        let words =
            format!("{} before; its successor {} is only {}", known.word(), s.id, now.map_or("said", BrainState::word));
        held.breach("kept", &id, words);
    }
    // 7. The person's words, verbatim, still theirs.
    let whose = held.before.sources.iter().rfind(|(x, _)| *x == id).map(|(_, w)| *w);
    if whose == Some(PERSON) {
        let lost = [&p.title, &p.body]
            .into_iter()
            .filter(|w| !kotlin::is_blank(w))
            .find(|w| !s.title.contains(w.as_str()) && !s.body.contains(w.as_str()));
        let said = |r: &str| kotlin::equals_ignore_case(&take(kotlin::trim(r), 10), "the person");
        if let Some(lost) = lost {
            let words = format!("the person's own words are not on {} byte for byte: “{}”", s.id, take(lost, 60));
            held.breach("person", &id, words);
        } else if !s.sources.iter().any(|x| said(&x.ref_)) {
            held.breach("person", &id, format!("{} no longer says the words are the person's", s.id));
        }
    }
    // 6. A check stays on the entry it ran, or goes to the archive with it whole.
    if p.check.is_some()
        && s.check != p.check
        && !held.after.archive.iter().any(|a| a.play.id == p.id && a.play.check == p.check)
    {
        held.breach("check", &id, "its check left its entry");
    }
}

/// Rule 6's other half: no entry wears another's check.
fn worn(held: &mut Held<'_>) {
    let before = &held.before.book;
    let after = held.after;
    for p in &after.book.entries {
        let Some(c) = &p.check else { continue };
        let was = before.entries.iter().rfind(|e| e.check.as_ref() == Some(c)).map(|e| &e.id);
        match was {
            Some(was) if *was != p.id => held.breach("check", &item(p), format!("it wears {was}'s check")),
            None if before.entry(&p.id).and_then(|e| e.check.as_ref()) != Some(c)
                && !kotlin::is_blank(&c.entry)
                && c.entry != line_print(p) =>
            {
                held.breach("check", &item(p), "a check of other words was put on it");
            }
            _ => {}
        }
    }
}

/// Rule 4: ids.
fn ids(held: &mut Held<'_>) {
    let (b, a) = (&held.before.book, &held.after.book);
    for (from, to) in &a.forwards.0 {
        if held.entries.contains_key(from.as_str()) {
            held.breach("ids", &format!("p:{from}"), "a forwarded id is an entry again");
        }
        if !held.entries.contains_key(a.forward(from).as_str()) {
            held.breach("ids", &format!("p:{from}"), format!("it forwards to {to}, which is not an entry"));
        }
    }
    if a.next < b.next {
        let words = format!("the next id fell from {} to {}: ids would be reused", b.next, a.next);
        held.breach("ids", "-", words);
    }
}

/// Every "(per …)" in the guide and how often each stands, in the order first met.
fn attributions(entries: &[String]) -> Vec<(String, usize)> {
    static PER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\(per [^)]+\)", false));
    let mut out: Vec<(String, usize)> = Vec::new();
    for found in entries.iter().flat_map(|e| PER.find_all(e)) {
        match out.iter_mut().find(|(w, _)| w == found.value()) {
            Some((_, n)) => *n += 1,
            None => out.push((found.value().to_string(), 1)),
        }
    }
    out
}

/// Rules 3, 8 and 11: the guide's numbers, attributions and entries.
fn guide(held: &mut Held<'_>) {
    let (before, after) = (held.before, held.after);
    // Each proof before, keyed by where its entry lives now; each after, by its own entry.
    let lives = |view: &BrainView, forwarded: bool| -> Vec<(String, String)> {
        let mut seen: HashSet<(String, String)> = HashSet::new();
        let mut out = Vec::new();
        for pr in view.ledger.iter().filter(|pr| !pr.proofs.is_empty()) {
            let id = brain_items::guide_id(&pr.entry);
            let id = if forwarded { sleep_probes::forward_item(after, &id) } else { id };
            for it in &pr.proofs {
                let key = (id.clone(), format!("{}|{}", it.tool, it.input));
                if seen.insert(key.clone()) {
                    out.push(key);
                }
            }
        }
        out
    };
    let stay: HashSet<(String, String)> = lives(after, false).into_iter().collect();
    for (id, key) in lives(before, true).into_iter().filter(|k| !stay.contains(k)) {
        let tool = key.split_once('|').map_or(key.as_str(), |(t, _)| t);
        held.breach("numbers", &id, format!("a proof ({tool}) left the ledger"));
    }
    let now = attributions(&after.guide);
    for (w, n) in attributions(&before.guide) {
        if now.iter().find(|(x, _)| *x == w).map_or(0, |(_, m)| *m) < n {
            held.breach("attribution", "-", format!("“{w}” was dropped"));
        }
    }
    let stands: HashSet<String> = after.guide.iter().map(|e| brain_items::guide_id(e)).collect();
    for e in &before.guide {
        let id = brain_items::guide_id(e);
        if !stands.contains(&sleep_probes::forward_item(after, &id)) {
            held.breach("guide", &id, "a guide entry left with nowhere holding it");
        }
    }
}

/// Rule 10: what may not be cooled.
fn floors(held: &mut Held<'_>) {
    let after = held.after;
    let cold: HashSet<&str> = after.marks.cold.0.iter().map(String::as_str).collect();
    let warm: Vec<&Play> = after.book.entries.iter().filter(|p| !cold.contains(item(p).as_str())).collect();
    for id in after.marks.cold.0.iter().filter(|id| !held.before.marks.cold.0.contains(id)) {
        let Some(p) = held.entries.get(raw(id)).copied() else { continue };
        if let Some(s @ (BrainState::Checked | BrainState::Measured)) = held.was.get(id.as_str()).copied() {
            held.breach("floor", id, format!("a {} entry was cooled", s.word()));
        }
        let others: Vec<&Play> = warm.iter().copied().filter(|o| o.id != p.id).collect();
        if let Some(only) = last_covering(p, &others) {
            held.breach("floor", id, format!("it was {only}"));
        }
    }
}

/// Rule 13: records only ever replaced by newer ones, and a rise only with a run behind it.
fn runs(held: &mut Held<'_>) {
    let (before, after) = (held.before, held.after);
    for c in &before.checks {
        match after.checks.iter().find(|x| x.item == c.item && x.kind == c.kind) {
            None => held.breach("runs", &c.item, format!("its {} check record was taken away", c.kind)),
            Some(now) if now != c && now.at <= c.at => {
                held.breach("runs", &c.item, format!("its {} check record was replaced by one no newer", c.kind));
            }
            _ => {}
        }
    }
    for (id, was) in &before.states {
        let entry = raw(id);
        if !id.starts_with("p:") || after.book.forward(entry) != entry {
            continue;
        }
        let now = held.now.get(id.as_str()).copied();
        if weight(now) <= weight(Some(*was)) {
            continue;
        }
        let stands = held.entries.get(entry).and_then(|p| p.check.as_ref());
        let ran = after.checks.iter().any(|c| c.item == *id && !before.checks.contains(c))
            || stands != before.book.entry(entry).and_then(|p| p.check.as_ref());
        if !ran {
            let to = now.map_or("null", BrainState::word);
            held.breach("runs", id, format!("it rose from {} to {to} with no run behind it", was.word()));
        }
    }
}

/// `SleepGate.judge(before, ops, probes, sleep, read)`: each op judged alone, so a refusal names the op that caused it, then
/// the ones left together; any whose company breaks a rule is refused, last first.
#[must_use]
pub fn judge(before: &BrainView, ops: &[SleepOp], probes: &Probes, sleep: i32, read: Reads<'_>) -> Vec<SleepOp> {
    let breach = |ops: &[&SleepOp]| -> Option<String> {
        let applied = ops.iter().try_fold(before.clone(), |v, op| sleep_ops::apply(&v, op, sleep, 0));
        match applied {
            Ok(view) => {
                let (view, items) = read(&view);
                hold(before, &view, probes, &items).first().map(ToString::to_string)
            }
            Err(why) => Some(why),
        }
    };
    let mut judged: Vec<SleepOp> = ops
        .iter()
        .map(|op| match breach(&[op]) {
            Some(refused) => SleepOp { status: REFUSED.to_string(), refused, ..op.clone() },
            None => op.clone(),
        })
        .collect();
    loop {
        let passing: Vec<&SleepOp> = judged.iter().filter(|op| op.status == PROPOSED).collect();
        let Some(last) = passing.last().map(|op| op.n) else { break };
        let Some(why) = breach(&passing) else { break };
        let refused = passing.last().map(|op| SleepOp {
            status: REFUSED.to_string(),
            refused: format!("with the others: {why}"),
            ..(*op).clone()
        });
        if let (Some(at), Some(refused)) = (judged.iter().position(|op| op.n == last), refused) {
            judged[at] = refused;
        }
    }
    judged
}
