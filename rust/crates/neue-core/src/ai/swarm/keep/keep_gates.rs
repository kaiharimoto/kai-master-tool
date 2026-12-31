//! `core/ai/swarm/keep/KeepGates.kt`: the code gates before the advisor, each a pure function of the draft and the stores. A
//! refusal is final for that draft: the advisor never sees it, and no model's words lift it. An entry that fails alone is
//! refused alone, in a draft of its own ([`apart`]).
//!
//! Parity lane: `swarm-keep`.

use super::draft::{Draft, DraftKind, DraftOp, EDIT, item, play};
use super::injection_signs::{self, URL};
use super::{keep_apply, seminar_cite};
use crate::ai::brain::brain_items::{BrainState, PERSON, said_by_person, source_of};
use crate::ai::brain::sleep::sleep::{BrainView, Probes, rev};
use crate::ai::brain::sleep::sleep_gate::{self, Reads};
use crate::ai::evidence::evidence::{Source, Verdict};
use crate::ai::playbook::matchup_words::{self, Held};
use crate::ai::playbook::play_numbers;
use crate::ai::playbook::playbook::{Confidence, Play, Playbook};
use crate::ai::playbook::playbook_edits;
use crate::ai::providers::providers::{self, Wire};
use crate::ai::seminar::seminar::Seminar;
use crate::ai::take;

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
/// `KeepGates.G12`: siding the deck cannot play.
pub const G12: &str = "G12 Siding";
/// `KeepGates.G13`: an opponent known from nothing that was read.
pub const G13: &str = "G13 Grounded";
/// The person's rules for the deck, each made of a mistake (`ai/lint`). No Kotlin has it.
pub const G14: &str = "G14 Rule";
/// `KeepGates.REFUSED_PART`: what the refused part of a draft is called after it.
const REFUSED_PART: &str = "-refused";

/// `KeepGates.Refusal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The gate.
    pub gate: &'static str,
    /// Why.
    pub words: String,
    /// The one entry it is about; none where it is of the draft as a whole.
    pub op: Option<String>,
}

impl Refusal {
    /// Of the draft as a whole.
    fn whole(gate: &'static str, words: impl Into<String>) -> Self {
        Refusal { gate, words: words.into(), op: None }
    }

    /// Of the entry called `op`.
    pub(super) fn of(gate: &'static str, op: &str, words: impl Into<String>) -> Self {
        Refusal { gate, words: words.into(), op: Some(op.to_string()) }
    }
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

/// What the deck's rules say of an entry, by its id in the draft: a sentence a rule that refuses it.
pub type Rules<'a> = &'a dyn Fn(&str) -> Vec<String>;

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
    /// What a matchup's words are held to: the desk always gives it.
    pub matchups: Option<Held<'a>>,
    /// What the deck's rules say of an entry by its id in the draft, a sentence a rule: the desk always gives it.
    pub rules: Option<Rules<'a>>,
}

/// `KeepGates.judge(draft, c)`: every gate's refusals; none, and it passes to the advisor.
#[must_use]
pub fn judge(draft: &Draft, c: &Context<'_>) -> Vec<Refusal> {
    // Every op with its entry read, or the draft holds nothing.
    let read: Option<Vec<(&DraftOp, Play)>> =
        draft.ops.iter().map(|op| play(Some(&op.after)).map(|p| (op, p))).collect();
    let Some(ops) = read.filter(|ops| !ops.is_empty()) else {
        return vec![Refusal::whole(G4, "the draft holds nothing that can be read as an entry")];
    };
    // A draft outside the campaign's scope is read no further.
    if let Some(words) = scope(draft, c) {
        return vec![Refusal::whole(G8, words)];
    }
    let mut out = Vec::new();
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| Some(Refusal::of(gate, &op.id, why(op, p)?))));
    };
    each(G1, &|op, p| number(draft, c, op, p));
    each(G2, &state);
    out.extend(held_out(draft, c, &ops));
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| Some(Refusal::of(gate, &op.id, why(op, p)?))));
    };
    each(G4, &|op, p| playbook_edits::refusal(p, true).map(|why| format!("{}: {why}", op.id)));
    each(G7, &|op, _| moved(c, op));
    if draft.outside_sourced() {
        // Only what the host recorded as read outside declares an address: a draft's own references are a model's.
        out.extend(ops.iter().flat_map(|(op, p)| {
            let signs = injection_signs::find(&shape_text(p), &draft.outside);
            signs.into_iter().map(|s| Refusal::of(G9, &op.id, format!("{}: {s}", op.id)))
        }));
    }
    let mut each = |gate: &'static str, why: &dyn Fn(&DraftOp, &Play) -> Option<String>| {
        out.extend(ops.iter().filter_map(|(op, p)| Some(Refusal::of(gate, &op.id, why(op, p)?))));
    };
    each(G10, &|op, p| unchecked(draft, op, p));
    each(G6, &|op, p| persons(c, op, p));
    out.extend(seminar_cite::judge(draft, c.seminars));
    if let Some(held) = &c.matchups {
        out.extend(ops.iter().flat_map(|(op, p)| matchup(held, op, p)));
    }
    if let Some(rules) = c.rules {
        let changed = |op: &DraftOp, p: &Play| matchup_words::changed(play(op.before.as_deref()).as_ref(), p);
        out.extend(ops.iter().filter(|(op, p)| changed(op, p)).flat_map(|(op, _)| {
            rules(&op.id).into_iter().map(|why| Refusal::of(G14, &op.id, format!("{}: {why}", op.id)))
        }));
    }
    // The store before and after: only where every op could be placed.
    if !out.iter().any(|r| r.gate == G7) {
        out.extend(set_diff(draft, c));
    }
    out
}

/// A plan the deck can play, and what an opponent plays resting on something read.
fn matchup(held: &Held<'_>, op: &DraftOp, p: &Play) -> Vec<Refusal> {
    if !matchup_words::changed(play(op.before.as_deref()).as_ref(), p) {
        return Vec::new();
    }
    let said = [
        (G12, matchup_words::missided(p, held)),
        (G13, matchup_words::unnamed(p, held)),
        (G13, matchup_words::unsourced(p)),
    ];
    let of = |(gate, why): (_, Option<String>)| Some(Refusal::of(gate, &op.id, format!("{}: {}", op.id, why?)));
    said.into_iter().filter_map(of).collect()
}

/// `KeepGates.apart(draft, refusals)`: the entries the refusals are about in a draft of their own, and the rest under its id
/// (B1394). None where a refusal is of the whole, or nothing would be left. The refused draft is settled as any refused one is and
/// no advisor sees it; the rest goes through every gate again.
#[must_use]
pub fn apart(draft: &Draft, refusals: &[Refusal]) -> Option<(Draft, Draft)> {
    let bad: Vec<&str> = refusals.iter().map(|r| r.op.as_deref()).collect::<Option<_>>()?;
    let (out, stays): (Vec<DraftOp>, Vec<DraftOp>) =
        draft.ops.iter().cloned().partition(|op| bad.contains(&op.id.as_str()));
    if out.is_empty() || stays.is_empty() {
        return None;
    }
    let of = |id: String, ops: Vec<DraftOp>| {
        let kind =
            ops.iter().find_map(|op| play(Some(&op.after))).map_or_else(String::new, |p| p.kind.word().to_string());
        let runs = draft.runs.iter().filter(|r| ops.iter().any(|op| op.id == r.key)).cloned().collect();
        Draft { id, ops, kind, runs, ..draft.clone() }
    };
    Some((of(format!("{}{REFUSED_PART}", draft.id), out), of(draft.id.clone(), stays)))
}

/// `KeepGates.text(p)`: the words a number may hide in.
#[must_use]
pub fn text(p: &Play) -> String {
    fields(p).join("\n")
}

/// The same, field by field.
pub(crate) fn fields(p: &Play) -> [String; 9] {
    let steps: Vec<String> = p.steps.iter().map(|s| format!("{} {}", s.action, s.result)).collect();
    let own = [&p.title, &p.body, &p.situation, &p.choice, &p.why, &p.end_board].map(String::clone);
    let [title, body, situation, choice, why, end_board] = own;
    [title, body, situation, choice, why, end_board, p.through.join(" "), p.weak_to.join(" "), steps.join(" ")]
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
    let mut pool = c.sources.to_vec();
    pool.extend(draft.evidence.iter().map(|s| Source::new(&s.tool, &s.input, &s.content)));
    // Only words that are new: an edit keeps what was proven.
    match play_numbers::judge(p, play(op.before.as_deref()).as_ref(), &pool, &draft.deck, c.now) {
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
    let mut refuse = |words: String, op: Option<&str>| {
        out.push(Refusal { gate: G3, words, op: op.map(String::from) });
    };
    let writer = providers::by_id(Some(&draft.writer.provider));
    if draft.blind && writer.is_some_and(|p| p.wire == Wire::CodexCli) {
        refuse("blind work written on Codex, which can read the held-out answers on this computer".to_string(), None);
    }
    if let Some(shown) = draft.read.iter().find(|r| (c.held_out)(r)) {
        refuse(format!("its task was shown {shown}, which is held out"), None);
    }
    for (op, p) in ops {
        let notes: Vec<&str> = p.sources.iter().map(|s| s.note.as_str()).collect();
        let named = URL.find_all(&format!("{} {}", text(p), notes.join(" ")));
        let refs = p.sources.iter().map(|s| s.ref_.clone()).chain(named.iter().map(|f| f.value().to_string()));
        if let Some(held) = refs.into_iter().find(|r| (c.held_out)(r)) {
            refuse(format!("{} names {}, which is held out", op.id, take(&held, 80)), Some(&op.id));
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
    said_by_person(reference)
}

fn set_diff(draft: &Draft, c: &Context<'_>) -> Vec<Refusal> {
    let applied = match keep_apply::apply(c.stored, draft, c.now) {
        Ok(applied) => applied,
        Err(words) => return vec![Refusal::whole(G7, words)],
    };
    let after = applied.book;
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
        op: applied.ids.iter().find(|(_, id)| item(id) == b.id).map(|(op, _)| op.clone()),
    };
    breaches.into_iter().map(refused).collect()
}
