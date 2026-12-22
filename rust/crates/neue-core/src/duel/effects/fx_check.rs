//! `core/duel/effects/FxCheck.kt`: a script judged before it is ever played: its words, its shape, its references and
//! whether it fits the card it is for. An error breaks it; a warning stands until the person accepts it.
//!
//! Parity lane: `fx-check`.

use crate::kotlin;
use crate::kotlinx_class;
use crate::kotlinx_enum;
use crate::model::card::Card;

use super::card_script::{
    CardFrame, CardScript, CardType, Cond, Effect, Filter, FxTag, FxVocab, Kind, Num, Op, Opt, Pick, Proc, ProcKind,
    Step, SummonRule, Where,
};
use super::fx_codec::FxCodec;
use super::fx_facts::{FxCard, FxFacts};
use super::{fx_lints, fx_walk};

/// `MOST_EFFECTS`.
pub const MOST_EFFECTS: usize = 8;
/// `FxCheck.MOST_DEPTH`: how deep a script's steps may nest, less than the engine would run.
pub const MOST_DEPTH: i32 = 6;

kotlinx_enum! {
    /// `FxLevel`.
    pub enum FxLevel {
        /// It breaks the script.
        Error = "ERROR",
        /// It stands until it is accepted.
        Warning = "WARNING",
    }
}

kotlinx_class! {
    /// `FxFinding`: one thing the check found.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FxFinding {
        /// How bad.
        "level" => pub level: FxLevel,
        /// What kind.
        "code" => pub code: String,
        /// In words.
        "message" => pub message: String,
        /// The effect it is about.
        "effect" => pub effect: Option<String> = None,
    }
}

impl FxFinding {
    /// `key`: what an acceptance names.
    #[must_use]
    pub fn key(&self) -> String {
        self.effect.as_ref().map_or_else(|| self.code.clone(), |e| format!("{}@{e}", self.code))
    }

    /// `error`.
    #[must_use]
    pub fn error(&self) -> bool {
        self.level == FxLevel::Error
    }
}

/// `FxReport`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FxReport {
    /// The card.
    pub card: i32,
    /// What was found, in the order it was.
    pub findings: Vec<FxFinding>,
}

impl FxReport {
    /// `errors`.
    #[must_use]
    pub fn errors(&self) -> Vec<&FxFinding> {
        self.findings.iter().filter(|f| f.error()).collect()
    }

    /// `warnings`.
    #[must_use]
    pub fn warnings(&self) -> Vec<&FxFinding> {
        self.findings.iter().filter(|f| !f.error()).collect()
    }

    /// `broken`.
    #[must_use]
    pub fn broken(&self) -> bool {
        self.findings.iter().any(FxFinding::error)
    }

    /// `open(accepted)`: the warnings nobody accepted, by their keys.
    #[must_use]
    pub fn open(&self, accepted: &[&str]) -> Vec<FxFinding> {
        self.warnings().into_iter().filter(|f| !accepted.contains(&f.key().as_str())).cloned().collect()
    }

    /// `words(accepted)`: a line a finding.
    #[must_use]
    pub fn words(&self, accepted: &[&str]) -> String {
        let line = |f: &FxFinding| {
            let head = if f.error() {
                "Error"
            } else if accepted.contains(&f.key().as_str()) {
                "Accepted"
            } else {
                "Warning"
            };
            let effect = f.effect.as_ref().map(|e| format!(" · {e}")).unwrap_or_default();
            format!("{head}{effect}: {}", f.message)
        };
        self.findings.iter().map(line).collect::<Vec<_>>().join("\n")
    }
}

/// The findings as they are made.
#[derive(Default)]
struct Found(Vec<FxFinding>);

impl Found {
    fn add(&mut self, level: FxLevel, code: &str, message: String, effect: Option<&str>) {
        self.0.push(FxFinding { level, code: code.to_string(), message, effect: effect.map(str::to_string) });
    }

    fn err(&mut self, code: &str, message: impl Into<String>, effect: Option<&str>) {
        self.add(FxLevel::Error, code, message.into(), effect);
    }

    fn warn(&mut self, code: &str, message: impl Into<String>, effect: Option<&str>) {
        self.add(FxLevel::Warning, code, message.into(), effect);
    }
}

/// `[A-Za-z][A-Za-z0-9_]{0,15}`, the whole of it.
fn is_id(id: &str) -> bool {
    let bytes = id.as_bytes();
    (1..=16).contains(&bytes.len())
        && bytes[0].is_ascii_alphabetic()
        && bytes.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn procs(script: &CardScript) -> &[Proc] {
    script.summon.as_ref().map_or(&[], |s| &s.procs)
}

/// `check(script, card, canonical, expected, bytes)`; `bytes` none for the script as it is written.
#[must_use]
pub fn check(
    script: &CardScript,
    card: Option<&Card>,
    canonical: &dyn Fn(i32) -> i32,
    expected: Option<i32>,
    bytes: Option<usize>,
) -> FxReport {
    let mut out = Found::default();
    let bytes = bytes.unwrap_or_else(|| FxCodec::encode(script).len());
    if script.vocab > FxVocab::VERSION {
        let reads = FxVocab::VERSION;
        out.err("vocab", format!("Written in vocabulary {}; this build reads {reads}.", script.vocab), None);
    }
    if bytes > FxCodec::MAX_BYTES {
        out.err("size", format!("The script is {} KB; at most 64 KB.", bytes / 1024), None);
    }
    if script.effects.len() > MOST_EFFECTS {
        let n = script.effects.len();
        out.err("effects", format!("{n} effects; a script holds at most {MOST_EFFECTS}."), None);
    }
    script.effects.iter().for_each(|e| shape(e, &mut out));
    for p in procs(script) {
        if fx_walk::unread_proc(p) {
            let what = "A summoning procedure uses a word this build does not know.";
            out.err("unknown-word", what, Some(FxTag::PROC));
        }
    }
    let mut ids: Vec<(&str, usize)> = Vec::new();
    for e in &script.effects {
        match ids.iter_mut().find(|(id, _)| *id == &*e.id) {
            Some((_, n)) => *n += 1,
            None => ids.push((&e.id, 1)),
        }
    }
    for (id, _) in ids.into_iter().filter(|(_, n)| *n > 1) {
        out.err("unique-ids", format!("Two effects are called {id}: each needs its own id."), Some(id));
    }
    script.effects.iter().for_each(|e| references(e, &mut out));
    script.effects.iter().for_each(|e| kinds(e, &mut out));
    for p in procs(script) {
        if let Proc::Inherent(inherent) = p {
            if let Some(Opt::ByName(o)) = &inherent.opt
                && o.group.as_deref().is_some_and(kotlin::is_blank)
            {
                out.err("opt-group", "A once-per-turn group needs a name.", Some(FxTag::PROC));
            }
            let mut refs = Refs::new(FxTag::PROC, &mut out);
            refs.steps(&inherent.cost, None);
        }
    }
    if let Some(expected) = expected.filter(|e| *e != script.card) {
        out.err("card", format!("The file is for {expected}, but the script says card {}.", script.card), None);
    }
    let canon = canonical(script.card);
    if canon != script.card {
        let what = format!(
            "{} is an alternate artwork: the script belongs to its card, {canon} (every printing reads it).",
            script.card
        );
        out.err("canonical", what, None);
    }
    match card {
        None => {
            let what = format!("The card pool does not know {}: its kind and frame are not checked.", script.card);
            out.warn("pool", what, None);
        }
        Some(card) => card_fit(script, &FxFacts::of_card(card), &mut out),
    }
    FxReport { card: script.card, findings: out.0 }
}

/// `full(script, card, canonical, expected, bytes, nameOf)`: [`check`], and the lints against the printed text.
#[must_use]
pub fn full(
    script: &CardScript,
    card: Option<&Card>,
    canonical: &dyn Fn(i32) -> i32,
    expected: Option<i32>,
    bytes: Option<usize>,
    name_of: &dyn Fn(i32) -> Option<String>,
) -> FxReport {
    let mut report = check(script, card, canonical, expected, bytes);
    if let Some(card) = card {
        report.findings.extend(fx_lints::lint(script, card, name_of));
    }
    report
}

/// An effect's own words and shape.
fn shape(e: &Effect, out: &mut Found) {
    let id: &str = &e.id;
    let at = Some(id);
    if !is_id(id) {
        let effect = at.filter(|id| !kotlin::is_blank(id));
        out.err("id", format!("“{id}” is not an effect id: a short word like e1."), effect);
    }
    if fx_walk::unread_effect(e) {
        let what = if fx_walk::too_deep(e) {
            "It nests deeper than the engine reads."
        } else {
            "It uses a word this build does not know."
        };
        out.err("unknown-word", what, at);
    }
    let depth = fx_walk::depth(&e.cost, MOST_DEPTH + 1).max(fx_walk::depth(&e.does, MOST_DEPTH + 1));
    if depth > MOST_DEPTH {
        out.err("depth", format!("Its steps nest {depth} deep; at most {MOST_DEPTH}."), at);
    }
    for p in picks(e) {
        if p.n < 1 || p.n > Pick::MOST {
            out.err("pick-size", format!("A pick of {}; a pick takes 1 to {} cards.", p.n, Pick::MOST), at);
        }
    }
    if e.from.0.is_empty() {
        let what = "It says nowhere it is used from: give from (hand, monster_zone, gy…).";
        out.err("from", what, at);
    }
    let label = kotlin::length(&e.label);
    if label > 40 {
        out.warn("label", format!("Its short name is {label} characters; the table's list shows about 20."), at);
    }
}

/// What an effect's kind asks of it, and its once per turn.
fn kinds(e: &Effect, out: &mut Found) {
    let at = Some(&*e.id);
    if e.kind == Kind::Trigger {
        if e.trigger.is_none() {
            out.err("trigger", "A trigger effect says what sets it off (trigger.on).", at);
        }
    } else if e.trigger.is_some() {
        let kind = e.kind.serial_name().to_lowercase();
        out.err("trigger", format!("Only a trigger effect has a trigger; this one is {kind}."), at);
    }
    if e.respond.is_some() && e.kind != Kind::Quick && e.kind != Kind::Activation {
        out.err("respond", "Only a quick effect or an activation answers a link.", at);
    }
    if e.kind == Kind::Ignition && e.from.0.contains(&Where::Hand) {
        let what = "An ignition effect is never used from the hand: a hand effect is a quick effect, or a summon \
                    (proc.inherent).";
        out.err("place", what, at);
    }
    if e.kind == Kind::Continuous && !(e.cost.is_empty() && e.does.is_empty() && e.targets.is_empty()) {
        let what = "A continuous effect is not activated: it has no cost, targets or steps, only what it forbids \
                    (leaves).";
        out.err("continuous", what, at);
    }
    if e.same_turn && e.kind != Kind::Activation {
        out.warn("same-turn", "sameTurn is for a Trap or a set Quick-Play Spell's activation.", at);
    }
    if let Some(Opt::ByName(o)) = &e.opt {
        if o.group.as_deref().is_some_and(kotlin::is_blank) {
            out.err("opt-group", "A once-per-turn group needs a name.", at);
        }
        if !(1..=9).contains(&o.times) {
            out.err("opt-times", format!("Once per turn {} times? 1 to 9.", o.times), at);
        }
    }
}

/// Whether the script fits the card: its kind, its zones and its frame's procedure.
fn card_fit(script: &CardScript, c: &FxCard, out: &mut Found) {
    if c.normal() && !script.effects.is_empty() {
        out.err("normal", format!("{} is a Normal Monster: it has no effects.", c.name), None);
    }
    for e in &script.effects {
        let at = Some(&*e.id);
        let from = |w: Where| e.from.0.contains(&w);
        let activation = e.kind == Kind::Activation;
        if c.monster() {
            if activation {
                let what = "A monster's effects are ignition, trigger, quick or continuous; activation is a Spell's or \
                            a Trap's own.";
                out.err("kind", what, at);
            }
            if from(Where::SpellZone) && !c.pendulum() {
                out.err("place", "A monster that is not a Pendulum is never in the Spell & Trap Zone.", at);
            }
            if from(Where::FieldZone) {
                out.err("place", "A monster is never in the Field Zone.", at);
            }
            continue;
        }
        if from(Where::MonsterZone) {
            let kind = c.type_.serial_name().to_lowercase();
            out.err("place", format!("A {kind} is never in a Monster Zone."), at);
        }
        if activation && c.type_ == CardType::Trap && !from(Where::SpellZone) {
            let what = "A Trap is activated from the Spell & Trap Zone (set first): from spell_zone.";
            out.err("place", what, at);
        }
        if activation && c.type_ == CardType::Trap && from(Where::Hand) {
            out.warn("place", "A Trap activated from the hand is rare: only when its text allows it.", at);
        }
        if activation && c.is_spell_sub("Field") && from(Where::SpellZone) {
            out.err("place", "A Field Spell lies in the Field Zone: from field_zone.", at);
        }
    }
    let proc = Some(FxTag::PROC);
    if !c.monster() && script.summon.is_some() {
        out.err("summon", "Only a monster has summoning rules.", proc);
    }
    procedure(procs(script), c, out);
    if c.extra_deck() && script.summon.as_ref().is_some_and(|s| s.normal && s.procs.is_empty()) {
        let what = "An Extra Deck monster is never Normal Summoned; its summon says nothing else.";
        out.warn("summon", what, proc);
    }
}

/// The procedure a card's frame asks for.
fn procedure(procs: &[Proc], c: &FxCard, out: &mut Found) {
    let (name, at) = (&c.name, Some(FxTag::PROC));
    match c.frame_proc() {
        Some(ProcKind::Link) => link(procs, c, out),
        Some(ProcKind::Xyz) => {
            if !procs.iter().any(|p| matches!(p, Proc::Xyz(_))) {
                let what = format!("{name} is an Xyz Monster: write its procedure (fx.proc.xyz).");
                out.err("proc", what, at);
            }
            for p in procs {
                if let Proc::Xyz(p) = p
                    && let Some(max) = p.max.filter(|max| *max < p.n)
                {
                    out.err("proc", format!("Xyz materials {} to {max} make no sense.", p.n), at);
                }
            }
        }
        Some(ProcKind::Synchro) => {
            if !procs.iter().any(|p| matches!(p, Proc::Synchro(_))) {
                let what = format!("{name} is a Synchro Monster: write its procedure (fx.proc.synchro).");
                out.err("proc", what, at);
            }
            if c.level.is_none() {
                let what = format!("The pool gives {name} no Level: a Synchro's materials sum to it.");
                out.warn("proc", what, at);
            }
            for p in procs {
                if let Proc::Synchro(p) = p
                    && !mentions_tuner(&p.tuner.where_, 0)
                {
                    let what = "A Synchro's first material is a Tuner: its filter should say fx.tuner().";
                    out.warn("proc", what, at);
                }
            }
        }
        Some(ProcKind::Fusion) => {
            if !procs.iter().any(|p| matches!(p, Proc::Fusion(_))) {
                let what = format!("{name} is a Fusion Monster: write its materials (fx.proc.fusion).");
                out.err("proc", what, at);
            }
        }
        Some(ProcKind::Ritual) => {
            if !procs.iter().any(|p| matches!(p, Proc::Ritual)) {
                let what = format!("{name} is a Ritual Monster: fx.proc.ritual() says a Ritual Spell summons it.");
                out.warn("proc", what, at);
            }
        }
        _ => {
            let extra = |p: &Proc| matches!(p, Proc::Link(_) | Proc::Xyz(_) | Proc::Synchro(_) | Proc::Fusion(_));
            if procs.iter().any(extra) {
                let what = format!(
                    "{name} is a Main Deck monster: Link, Xyz, Synchro and Fusion procedures are an Extra Deck \
                     monster's."
                );
                out.err("proc", what, at);
            }
        }
    }
}

fn link(procs: &[Proc], c: &FxCard, out: &mut Found) {
    let at = Some(FxTag::PROC);
    if !procs.iter().any(|p| matches!(p, Proc::Link(_))) {
        out.err("proc", format!("{} is a Link Monster: write its procedure (fx.proc.link).", c.name), at);
    }
    for p in procs {
        let Proc::Link(p) = p else { continue };
        if p.min < 1 || p.max < p.min {
            out.err("proc", format!("Link materials {}–{} make no sense.", p.min, p.max), at);
        }
        let Some(rating) = c.link else { continue };
        if p.max > rating {
            out.err("proc", format!("Link-{rating} takes at most {rating} materials, not {}.", p.max), at);
        }
        if p.min > rating {
            out.err("proc", format!("Link-{rating} cannot need {} materials.", p.min), at);
        }
    }
}

fn mentions_tuner(f: &Filter, d: i32) -> bool {
    d < fx_walk::DEEPEST
        && match f {
            Filter::Frame(f) => f.frame == CardFrame::Tuner,
            Filter::All(a) => a.all.iter().any(|f| mentions_tuner(f, d + 1)),
            Filter::AnyOf(a) => !a.any.is_empty() && a.any.iter().all(|f| mentions_tuner(f, d + 1)),
            _ => false,
        }
}

/// Every reference of an effect to something bound before it, in the order the engine meets them.
fn references(e: &Effect, out: &mut Found) {
    let mut refs = Refs::new(&e.id, out);
    if let Some(c) = &e.condition {
        refs.cond(c, 0);
    }
    if let Some(f) = e.trigger.as_ref().and_then(|t| t.about.as_ref()) {
        refs.filter(f, 0);
    }
    if let Some(f) = e.respond.as_ref().and_then(|r| r.about.as_ref()) {
        refs.filter(f, 0);
    }
    let mut targets: Vec<&str> = e.targets.iter().filter_map(|t| t.bind.as_deref()).collect();
    targets.push(Pick::TARGETS);
    refs.steps(&e.cost, Some(&targets));
    for p in &e.targets {
        if let Some(r) = p.ref_.as_deref().filter(|r| *r != Pick::SELF) {
            let what = format!("A target is chosen as it is activated: “{r}” cannot be a target's ref.");
            refs.out.err("target-ref", what, Some(refs.id));
        }
        refs.filter(&p.where_, 0);
        if let Some(b) = &p.bind {
            refs.bind(b);
        }
    }
    if !e.targets.is_empty() {
        refs.bind(Pick::TARGETS);
    }
    refs.steps(&e.does, None);
    for f in e.leaves.iter().filter_map(|r| r.except.as_ref()) {
        refs.filter(f, 0);
    }
}

/// A walk over an effect with the names bound so far.
struct Refs<'a> {
    bound: Vec<String>,
    id: &'a str,
    out: &'a mut Found,
}

impl<'a> Refs<'a> {
    fn new(id: &'a str, out: &'a mut Found) -> Self {
        Self { bound: vec![Pick::SELF.to_string()], id, out }
    }

    fn bind(&mut self, name: &str) {
        if !self.holds(name) {
            self.bound.push(name.to_string());
        }
    }

    fn holds(&self, name: &str) -> bool {
        self.bound.iter().any(|b| b == name)
    }

    fn unbound(&mut self, name: &str) {
        if !self.holds(name) {
            let what = format!("“{name}” is used before anything is bound to it.");
            self.out.err("ref", what, Some(self.id));
        }
    }

    /// `stepsRefs(steps, …)`: `targets` the targets' names while the steps are a cost, which may not use one.
    fn steps(&mut self, steps: &[Step], targets: Option<&[&str]>) {
        self.walk(steps, 1, targets);
    }

    fn ref_(&mut self, r: Option<&str>, targets: Option<&[&str]>) {
        let Some(r) = r else { return };
        if targets.is_some_and(|t| t.contains(&r)) {
            let what = format!("A cost refers to “{r}”, a target: costs never target.");
            self.out.err("cost-target", what, Some(self.id));
        }
        self.unbound(r);
    }

    fn walk(&mut self, list: &[Step], depth: i32, targets: Option<&[&str]>) {
        if depth > MOST_DEPTH + 1 {
            return;
        }
        for s in list {
            if let Some(p) = pick_of(&s.op) {
                self.ref_(p.ref_.as_deref(), targets);
                self.filter(&p.where_, 0);
            }
            match &s.op {
                Op::Attach(o) => self.ref_(Some(&o.to), targets),
                Op::Detach(o) => self.ref_(Some(&o.from), targets),
                Op::ChangeLevel(o) => {
                    self.num(o.to.as_ref());
                    self.num(o.by.as_ref());
                }
                Op::Lp(o) => self.num(Some(&o.delta)),
                Op::PayLp(o) => self.num(Some(&o.n)),
                Op::FusionSummon(o) => self.filter(&o.fusion, 0),
                Op::RitualSummon(o) => self.filter(&o.ritual, 0),
                Op::SynchroSummon(o) | Op::XyzSummon(o) | Op::LinkSummon(o) => self.filter(&o.f, 0),
                Op::NormalSummonAgain(o) => self.filter(&o.filter, 0),
                Op::Restrict(o) => o.restriction.except.iter().for_each(|f| self.filter(f, 0)),
                Op::Declare(o) => o.among.iter().for_each(|f| self.filter(f, 0)),
                Op::If(o) => {
                    self.cond(&o.cond, 0);
                    let before = self.bound.clone();
                    self.walk(&o.then, depth + 1, targets);
                    let after = std::mem::replace(&mut self.bound, before.clone());
                    self.walk(&o.otherwise, depth + 1, targets);
                    // What either way binds is bound after it only when both do.
                    self.bound.retain(|b| after.contains(b) || before.contains(b));
                }
                Op::Choose(o) => {
                    let before = self.bound.clone();
                    let mut common: Option<Vec<String>> = None;
                    for option in &o.options {
                        self.bound.clone_from(&before);
                        self.walk(option, depth + 1, targets);
                        match &mut common {
                            Some(c) => c.retain(|b| self.bound.contains(b)),
                            None => common = Some(self.bound.clone()),
                        }
                    }
                    self.bound = common.unwrap_or(before);
                }
                _ => {}
            }
            if let Some(b) = binds(&s.op) {
                self.bind(b);
            }
        }
    }

    fn filter(&mut self, f: &Filter, d: i32) {
        if d > fx_walk::DEEPEST {
            return;
        }
        match f {
            Filter::Same(s) => self.unbound(&s.ref_),
            Filter::Declared(s) if !self.holds(&s.ref_) => {
                let what = format!("“{}” is used before anything is declared under it.", s.ref_);
                self.out.err("ref", what, Some(self.id));
            }
            Filter::All(a) => a.all.iter().for_each(|f| self.filter(f, d + 1)),
            Filter::AnyOf(a) => a.any.iter().for_each(|f| self.filter(f, d + 1)),
            Filter::Not(n) => self.filter(&n.not, d + 1),
            _ => {}
        }
    }

    fn num(&mut self, n: Option<&Num>) {
        match n {
            Some(Num::Of(n)) => self.unbound(&n.ref_),
            Some(Num::Count(n)) => self.filter(&n.where_, 0),
            _ => {}
        }
    }

    fn cond(&mut self, c: &Cond, d: i32) {
        if d > fx_walk::DEEPEST {
            return;
        }
        match c {
            Cond::Controls(c) => {
                self.filter(&c.where_, 0);
                self.num(Some(&c.n));
            }
            Cond::Count(c) => {
                self.filter(&c.where_, 0);
                self.num(Some(&c.n));
            }
            Cond::Lp(c) => self.num(Some(&c.n)),
            Cond::Compare(c) => {
                self.num(Some(&c.left));
                self.num(Some(&c.right));
            }
            Cond::Newest(c) => c.about.iter().for_each(|f| self.filter(f, 0)),
            Cond::All(a) => a.all.iter().for_each(|c| self.cond(c, d + 1)),
            Cond::AnyOf(a) => a.any.iter().for_each(|c| self.cond(c, d + 1)),
            Cond::Not(n) => self.cond(&n.not, d + 1),
            _ => {}
        }
    }
}

/// The name an op binds what it did to.
fn binds(op: &Op) -> Option<&str> {
    match op {
        Op::Negate(o) => o.bind.as_deref(),
        Op::Declare(o) => Some(&o.bind),
        _ => pick_of(op).and_then(|p| p.bind.as_deref()),
    }
}

/// `picks(e)`: every pick of an effect, its targets first.
#[must_use]
pub fn picks(e: &Effect) -> Vec<&Pick> {
    e.targets.iter().chain(fx_walk::effect_steps(e).into_iter().filter_map(|s| pick_of(&s.op))).collect()
}

/// `pickOf(op)`: the cards an op picks.
#[must_use]
pub fn pick_of(op: &Op) -> Option<&Pick> {
    match op {
        Op::Move(o) => Some(&o.pick),
        Op::Add(o) | Op::Send(o) | Op::Discard(o) | Op::Destroy(o) | Op::Tribute(o) | Op::Reveal(o) => Some(&o.pick),
        Op::Banish(o) => Some(&o.pick),
        Op::Return(o) => Some(&o.pick),
        Op::SpecialSummon(o) => Some(&o.pick),
        Op::Attach(o) => Some(&o.pick),
        Op::ChangeLevel(o) => Some(&o.pick),
        Op::NegateEffects(o) => Some(&o.pick),
        Op::Counter(o) => Some(&o.pick),
        _ => None,
    }
}

fn add_filter<'a>(x: Option<&'a Filter>, d: i32, out: &mut Vec<&'a Filter>) {
    let Some(x) = x.filter(|_| d <= fx_walk::DEEPEST) else { return };
    out.push(x);
    match x {
        Filter::All(a) => a.all.iter().for_each(|f| add_filter(Some(f), d + 1, out)),
        Filter::AnyOf(a) => a.any.iter().for_each(|f| add_filter(Some(f), d + 1, out)),
        Filter::Not(n) => add_filter(Some(&n.not), d + 1, out),
        _ => {}
    }
}

fn add_num<'a>(x: Option<&'a Num>, out: &mut Vec<&'a Filter>) {
    if let Some(Num::Count(c)) = x {
        add_filter(Some(&c.where_), 0, out);
    }
}

fn add_cond<'a>(x: Option<&'a Cond>, d: i32, out: &mut Vec<&'a Filter>) {
    let Some(x) = x.filter(|_| d <= fx_walk::DEEPEST) else { return };
    match x {
        Cond::Controls(c) => {
            add_filter(Some(&c.where_), 0, out);
            add_num(Some(&c.n), out);
        }
        Cond::Count(c) => {
            add_filter(Some(&c.where_), 0, out);
            add_num(Some(&c.n), out);
        }
        Cond::Newest(c) => add_filter(c.about.as_ref(), 0, out),
        Cond::All(a) => a.all.iter().for_each(|c| add_cond(Some(c), d + 1, out)),
        Cond::AnyOf(a) => a.any.iter().for_each(|c| add_cond(Some(c), d + 1, out)),
        Cond::Not(n) => add_cond(Some(&n.not), d + 1, out),
        _ => {}
    }
}

/// `filters(e)`: every filter an effect holds, however deep.
#[must_use]
pub fn filters(e: &Effect) -> Vec<&Filter> {
    let mut out = Vec::new();
    add_cond(e.condition.as_ref(), 0, &mut out);
    add_filter(e.trigger.as_ref().and_then(|t| t.about.as_ref()), 0, &mut out);
    add_filter(e.respond.as_ref().and_then(|r| r.about.as_ref()), 0, &mut out);
    for p in picks(e) {
        add_filter(Some(&p.where_), 0, &mut out);
    }
    for s in fx_walk::effect_steps(e) {
        match &s.op {
            Op::FusionSummon(o) => add_filter(Some(&o.fusion), 0, &mut out),
            Op::RitualSummon(o) => add_filter(Some(&o.ritual), 0, &mut out),
            Op::SynchroSummon(o) | Op::XyzSummon(o) | Op::LinkSummon(o) => add_filter(Some(&o.f), 0, &mut out),
            Op::NormalSummonAgain(o) => add_filter(Some(&o.filter), 0, &mut out),
            Op::Restrict(o) => add_filter(o.restriction.except.as_ref(), 0, &mut out),
            Op::Declare(o) => add_filter(o.among.as_ref(), 0, &mut out),
            Op::If(o) => add_cond(Some(&o.cond), 0, &mut out),
            Op::ChangeLevel(o) => {
                add_num(o.to.as_ref(), &mut out);
                add_num(o.by.as_ref(), &mut out);
            }
            _ => {}
        }
    }
    e.leaves.iter().for_each(|r| add_filter(r.except.as_ref(), 0, &mut out));
    out
}

/// `filters(s)`: the materials' filters of a card's procedures, each as it stands.
#[must_use]
pub fn summon_filters(s: Option<&SummonRule>) -> Vec<&Filter> {
    let mut out = Vec::new();
    for p in s.into_iter().flat_map(|s| &s.procs) {
        match p {
            Proc::Fusion(p) => out.extend(p.materials.iter().map(|m| &m.where_)),
            Proc::Synchro(p) => out.extend([&p.tuner.where_, &p.others.where_]),
            Proc::Xyz(p) => out.push(&p.each),
            Proc::Link(p) => out.extend(std::iter::once(&p.each).chain(&p.also)),
            _ => {}
        }
    }
    out
}
