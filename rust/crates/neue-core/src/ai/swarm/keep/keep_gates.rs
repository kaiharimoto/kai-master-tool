//! `core/ai/swarm/keep/KeepGates.kt`: the code gates before the advisor, each a pure function of the draft and the stores. A
//! refusal is final for that draft: the advisor never sees it, and no model's words lift it.
//!
//! Parity lane: `swarm-keep`.

use super::draft::{Draft, DraftKind, DraftOp, EDIT, item, play};
use super::injection_signs::{self, URL};
use super::{keep_apply, seminar_cite};
use crate::ai::brain::brain_items::{BrainState, PERSON, source_of};
use crate::ai::brain::sleep::sleep::{BrainView, Probes, rev};
use crate::ai::brain::sleep::sleep_gate::{self, Reads};
use crate::ai::evidence::evidence::{self, Source, Verdict};
use crate::ai::playbook::playbook::{Confidence, Play, Playbook};
use crate::ai::playbook::playbook_edits;
use crate::ai::providers::providers::{self, Wire};
use crate::ai::seminar::seminar::Seminar;
use crate::ai::take;
use crate::kotlin;

/// `KeepGates.G1`: a number without a proof.
pub const G1: &str = "G1 Numbers";
/// `KeepGates.G2`: a check or a word only a run gives.
pub const G2: &str = "G2 States";
/// `KeepGates.G3`: held-out material.
pub const G3: &str = "G3 Held-out";
/// `KeepGates.G4`: too thin to play from.
pub const G4: &str = "G4 Thin";
/// `KeepGates.G5`: the brain degraded.
pub const G5: &str = "G5 Set-diff";
/// `KeepGates.G6`: the person's own words.
pub const G6: &str = "G6 Person's words";
/// `KeepGates.G7`: an entry changed since it was read.
pub const G7: &str = "G7 Rev";
/// `KeepGates.G8`: outside the campaign.
pub const G8: &str = "G8 Scope";
/// `KeepGates.G9`: an instruction's shape.
pub const G9: &str = "G9 Shape";
/// `KeepGates.G10`: a line, a decision or a ruling no run passed.
pub const G10: &str = "G10 Checked";
/// `KeepGates.G11`: a seminar not found where it is cited.
pub const G11: &str = "G11 Cited";

/// `KeepGates.Refusal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The gate.
    pub gate: &'static str,
    /// Why.
    pub words: String,
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.gate, self.words)
    }
}

/// The deck's brain as Sleep reads it, and the reader that gives any view of it its states and items.
#[derive(Clone, Copy)]
pub struct Brain<'a> {
    /// The view, its playbook aside.
    pub view: &'a BrainView,
    /// The reader.
    pub read: Reads<'a>,
}

/// `KeepGates.Context`: what the gates read beside the draft.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    /// The draft's store as kept now.
    pub stored: &'a Playbook,
    /// What the unit's tools computed, or the person said in it.
    pub sources: &'a [Source],
    /// Whether a reference names held-out material.
    pub held_out: &'a dyn Fn(&str) -> bool,
    /// The resources the campaign may write.
    pub scope: &'a [String],
    /// The stored items' states, where no brain is given.
    pub states: &'a [(String, BrainState)],
    /// When.
    pub now: i64,
    /// The person's seminars, by id.
    pub seminars: &'a dyn Fn(&str) -> Option<&'a Seminar>,
    /// The deck's brain: the desk always gives it.
    pub brain: Option<Brain<'a>>,
}

/// `KeepGates.judge(draft, c)`: every gate's refusals; none, and it passes to the advisor.
#[must_use]
pub fn judge(draft: &Draft, c: &Context<'_>) -> Vec<Refusal> {
    // Every op with its entry read, or the draft holds nothing.
    let read: Option<Vec<(&DraftOp, Play)>> =
        draft.ops.iter().map(|op| play(Some(&op.after)).map(|p| (op, p))).collect();
    let Some(ops) = read.filter(|ops| !ops.is_empty()) else {
        return vec![Refusal { gate: G4, words: "the draft holds nothing that can be read as an entry".to_string() }];
    };
    // A draft outside the campaign's scope is read no further.
    if let Some(words) = scope(draft, c) {
        return vec![Refusal { gate: G8, words }];
    }
    let mut out = Vec::new();
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| why(op, p)).map(|words| Refusal { gate, words }));
    };
    each(G1, &|op, p| number(draft, c, op, p));
    each(G2, &state);
    out.extend(held_out(draft, c, &ops));
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| why(op, p)).map(|words| Refusal { gate, words }));
    };
    each(G4, &|op, p| playbook_edits::refusal(p, true).map(|why| format!("{}: {why}", op.id)));
    each(G7, &|op, _| moved(c, op));
    if draft.outside_sourced() {
        // Only what the host recorded as read outside declares an address: a draft's own references are a model's.
        out.extend(ops.iter().flat_map(|(op, p)| {
            let signs = injection_signs::find(&shape_text(p), &draft.outside);
            signs.into_iter().map(|s| Refusal { gate: G9, words: format!("{}: {s}", op.id) })
        }));
    }
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| why(op, p)).map(|words| Refusal { gate, words }));
    };
    each(G10, &|op, p| unchecked(draft, op, p));
    each(G6, &|op, p| persons(c, op, p));
    out.extend(seminar_cite::judge(draft, c.seminars));
    // The store before and after: only where every op could be placed.
    if !out.iter().any(|r| r.gate == G7) {
        out.extend(set_diff(draft, c));
    }
    out
}

/// `KeepGates.text(p)`: the words a number may hide in.
#[must_use]
pub fn text(p: &Play) -> String {
    let steps: Vec<String> = p.steps.iter().map(|s| format!("{} {}", s.action, s.result)).collect();
    [
        p.title.as_str(),
        &p.body,
        &p.situation,
        &p.choice,
        &p.why,
        &p.end_board,
        &p.through.join(" "),
        &p.weak_to.join(" "),
        &steps.join(" "),
    ]
    .join("\n")
}

/// `KeepGates.shapeText(p)`: all of an entry an instruction may hide in.
#[must_use]
pub fn shape_text(p: &Play) -> String {
    let notes: Vec<&str> = p.sources.iter().map(|s| s.note.as_str()).collect();
    let acting: Vec<&str> = p.steps.iter().map(|s| s.card.as_str()).collect();
    [text(p), notes.join("\n"), p.against_id.clone(), p.needs.join(" "), p.cards.join(" "), acting.join(" ")].join("\n")
}

fn scope(draft: &Draft, c: &Context<'_>) -> Option<String> {
    let r = &draft.resource;
    match r.strip_prefix("playbook:") {
        None => Some(format!("{r} is not a store a campaign writes in this version (playbooks only)")),
        Some(deck) if deck != draft.deck => Some(format!("{r} is not the draft's own deck's playbook")),
        Some(_) => (!c.scope.contains(r)).then(|| format!("{r} is outside the campaign's scope")),
    }
}

fn number(draft: &Draft, c: &Context<'_>, op: &DraftOp, p: &Play) -> Option<String> {
    let words = text(p);
    // Only words that are new: an edit keeps what was proven.
    if play(op.before.as_deref()).is_some_and(|was| text(&was) == words) {
        return None;
    }
    let mut pool = c.sources.to_vec();
    pool.extend(draft.evidence.iter().map(|s| Source::new(&s.tool, &s.input, &s.content)));
    match evidence::judge(&words, &pool, &draft.deck, c.now, &[], &|_| false) {
        Verdict::Refused(why) => Some(format!("{}: {why}", op.id)),
        Verdict::Words | Verdict::Proved(_) => None,
    }
}

fn state(op: &DraftOp, p: &Play) -> Option<String> {
    let before = play(op.before.as_deref());
    let verified = |p: &Play| p.confidence == Confidence::Verified;
    // An edit that leaves a kept check out lets it go; one that brings a check sets it, which only a run does.
    if p.check.is_some() && p.check != before.as_ref().and_then(|b| b.check.clone()) {
        Some(format!("{} writes a check: a check is set by a run of the app, never by a draft", op.id))
    } else {
        (verified(p) && !before.as_ref().is_some_and(verified))
            .then(|| format!("{} says verified: only a run says that", op.id))
    }
}

fn held_out(draft: &Draft, c: &Context<'_>, ops: &[(&DraftOp, Play)]) -> Vec<Refusal> {
    let mut out = Vec::new();
    let mut refuse = |words: String| out.push(Refusal { gate: G3, words });
    let writer = providers::by_id(Some(&draft.writer.provider));
    if draft.blind && writer.is_some_and(|p| p.wire == Wire::CodexCli) {
        refuse("blind work written on Codex, which can read the held-out answers on this computer".to_string());
    }
    if let Some(shown) = draft.read.iter().find(|r| (c.held_out)(r)) {
        refuse(format!("its task was shown {shown}, which is held out"));
    }
    for (op, p) in ops {
        let notes: Vec<&str> = p.sources.iter().map(|s| s.note.as_str()).collect();
        let named = URL.find_all(&format!("{} {}", text(p), notes.join(" ")));
        let refs = p.sources.iter().map(|s| s.ref_.clone()).chain(named.iter().map(|f| f.value().to_string()));
        if let Some(held) = refs.into_iter().find(|r| (c.held_out)(r)) {
            refuse(format!("{} names {}, which is held out", op.id, take(&held, 80)));
        }
    }
    out
}

fn moved(c: &Context<'_>, op: &DraftOp) -> Option<String> {
    if op.op != EDIT {
        return None;
    }
    match c.stored.entry(&op.id) {
        None => Some(format!("{} is no longer in the playbook: the unit goes again", op.id)),
        Some(now) => {
            (rev(now) != op.rev).then(|| format!("{} changed since the unit read it: the unit goes again", op.id))
        }
    }
}

fn unchecked(draft: &Draft, op: &DraftOp, p: &Play) -> Option<String> {
    if !DraftKind::of_play(p.kind).checked() {
        None
    } else if !draft.runs.iter().any(|r| r.key == op.id) {
        Some(format!("{} is a {} with no run behind it: check it in the unit", op.id, p.kind.word()))
    } else {
        draft.passing(op).is_empty().then(|| format!("{}'s run did not pass on the entry as written", op.id))
    }
}

fn persons(c: &Context<'_>, op: &DraftOp, p: &Play) -> Option<String> {
    let kept = c.stored.entry(&op.id).filter(|_| op.op == EDIT);
    if kept.is_some_and(|k| source_of(k) == PERSON) {
        Some(format!("{} is the person's own words: a unit never edits them", op.id))
    } else {
        p.sources
            .iter()
            .any(|s| person_ref(&s.ref_))
            .then(|| format!("{} names the person as its source: only the person's own act writes that", op.id))
    }
}

/// `KeepGates.personRef(ref)`: whether a source says the person said it.
#[must_use]
pub fn person_ref(reference: &str) -> bool {
    let start: String = kotlin::trim(reference).chars().take(evidence::PERSON.len()).collect();
    kotlin::equals_ignore_case(&start, evidence::PERSON)
}

fn set_diff(draft: &Draft, c: &Context<'_>) -> Vec<Refusal> {
    let after = match keep_apply::apply(c.stored, draft, c.now) {
        Ok(applied) => applied.book,
        Err(words) => return vec![Refusal { gate: G7, words }],
    };
    let breaches = if let Some(brain) = c.brain {
        let on = |book: &Playbook| (brain.read)(&BrainView { book: book.clone(), ..brain.view.clone() });
        let (before, _) = on(c.stored);
        let (then, items) = on(&after);
        sleep_gate::hold(&before, &then, &Probes::default(), &items)
    } else {
        let view = |book: &Playbook| BrainView {
            states: c.states.to_vec(),
            sources: book.entries.iter().map(|p| (item(&p.id), source_of(p))).collect(),
            ..BrainView::new(book.clone())
        };
        sleep_gate::hold(&view(c.stored), &view(&after), &Probes::default(), &[])
    };
    let refused = |b: sleep_gate::Breach| Refusal {
        gate: if b.rule == "person" { G6 } else { G5 },
        words: format!("{}: {} — {}", b.rule, b.id, b.words),
    };
    breaches.into_iter().map(refused).collect()
}
