//! The effects engine's lanes (R4.2): `fx-codec`, `fx-book`, `fx-facts`, `fx-filters`, `fx-rules`, `fx-state` and
//! `fx-moves`, in the shapes `ParityEffects.kt` wrote Kotlin's answers.
//!
//! A table is handed over as a duel file and the scripts that stand in for the reference ones: it is read back, and
//! the engine's state folded from its log, as the exporter folds it. `FxState` has no file of its own, so it is written
//! here in the exporter's shape (`fx`), its lists in their order and its look-up sets and maps sorted.

use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{DuelAction, Place, Zone};
use neue_core::duel::effects::card_script::{
    Area, Ban, CardAttribute, CardFrame, CardScript, CardType, Cause, Cmp, Cond, DeclareKind, Declared, Dest, Effect,
    Event, Filter, FxTag, FxVocab, Includes, Join, Kind, LevelRule, LinkRef, NegWhat, Num, Opt, Pick, Pos, Proc,
    ProcKind, Rel, Restriction, Spot, Stat, SummonRule, Timing, Where, opt,
};
use neue_core::duel::effects::fx_codec::{FxCodec, FxRead};
use neue_core::duel::effects::fx_engine::{
    self, Cards, Chooser, Decision, First, FxMove, FxPlay, FxSource, Landing, StepKind,
};
use neue_core::duel::effects::fx_facts::{FxCard, FxFacts, LinkArrow};
use neue_core::duel::effects::fx_filters::{self, FxScope};
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_procs;
use neue_core::duel::effects::fx_ref::{self, Layout, Side, Slot};
use neue_core::duel::effects::fx_rules;
use neue_core::duel::effects::fx_scribe::FactsCatalog;
use neue_core::duel::effects::fx_state::{FxEvent, FxState, FxTable, Pending};
use neue_core::duel::effects::fx_steps::{self, FxAct, FxRun};
use neue_core::duel::effects::fx_walk;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::{DuelCodec, DuelEntry, DuelGame, DuelSetup};
use neue_core::duel::rules::{self, Outcome};
use neue_core::duel::state::{CardInst, PileKind, ZoneKind};
use neue_core::duel::verbs::{CardKind, DuelCardInfo, DuelCatalog};
use neue_core::duel::word::Word;
use neue_core::json::Element;
use neue_core::kotlinx::{self, Typed};
use neue_core::model::card::{Attribute, Card, CardId};
use serde_json::{Map, Value, json};

use crate::duel::{diff, object, out, place_word, value, written};

// ---- reading an input ---------------------------------------------------------------------------------------------

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text"))
}

fn int(input: &Value, key: &str) -> i32 {
    num(field(input, key))
}

fn num(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap_or_else(|| panic!("no number: {v}"))).expect("an Int")
}

fn opt_int(v: &Value) -> Option<i32> {
    if v.is_null() { None } else { Some(num(v)) }
}

fn opt_text(v: &Value) -> Option<String> {
    v.as_str().map(str::to_string)
}

fn list<'a>(input: &'a Value, key: &str) -> &'a Vec<Value> {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is no list"))
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    list(input, key).iter().map(num).collect()
}

/// `ParityEffects.MOST_NODES`: an answer of more nodes has its small parts packed.
const MOST_NODES: usize = 400;
/// `ParityEffects.MOST_PACKED`: a part of at most so many nodes is written as one value, its canonical text.
const MOST_PACKED: usize = 64;

fn nodes(v: &Value) -> usize {
    match v {
        Value::Object(m) => 1 + m.iter().map(|(_, v)| nodes(v)).sum::<usize>(),
        Value::Array(a) => 1 + a.iter().map(nodes).sum::<usize>(),
        _ => 1,
    }
}

/// `ParityEffects.packed`: an answer too large for the controls to copy node by node, its parts of at most
/// [`MOST_PACKED`] nodes written as their canonical text (keys sorted, no spaces), as the exporter writes them.
pub(crate) fn packed(answer: Value) -> Value {
    fn pack(v: &Value) -> Value {
        match v {
            Value::Object(_) | Value::Array(_) if nodes(v) <= MOST_PACKED => Value::String(v.to_string()),
            Value::Object(m) => Value::Object(m.iter().map(|(k, x)| (k.clone(), pack(x))).collect()),
            Value::Array(a) => Value::Array(a.iter().map(pack).collect()),
            other => other.clone(),
        }
    }
    if nodes(&answer) <= MOST_NODES { answer } else { pack(&answer) }
}

/// `fx-codec`, packed as the exporter packs it.
pub fn fx_codec(input: &Value) -> Value {
    packed(fx_codec_whole(input))
}

/// `fx-book`, packed as the exporter packs it.
pub fn fx_book(input: &Value) -> Value {
    packed(fx_book_whole(input))
}

/// `fx-facts`, packed as the exporter packs it.
pub fn fx_facts(input: &Value) -> Value {
    packed(fx_facts_whole(input))
}

/// `fx-filters`, packed as the exporter packs it.
pub fn fx_filters(input: &Value) -> Value {
    packed(fx_filters_whole(input))
}

/// `fx-rules`, packed as the exporter packs it.
pub fn fx_rules(input: &Value) -> Value {
    packed(fx_rules_whole(input))
}

/// `fx-state`, packed as the exporter packs it.
pub fn fx_state(input: &Value) -> Value {
    packed(fx_state_whole(input))
}

/// `fx-moves`, packed as the exporter packs it.
pub fn fx_moves(input: &Value) -> Value {
    packed(fx_moves_whole(input))
}

/// A script as the exporter wrote it, whatever its vocabulary: a book is handed scripts, not files.
pub(crate) fn script(text: &str) -> CardScript {
    kotlinx::decode(text, &FxCodec::JSON).unwrap_or_else(|e| panic!("the port does not read the script {text}: {e}"))
}

fn scripts(input: &Value, key: &str) -> Vec<CardScript> {
    list(input, key).iter().map(|v| script(v.as_str().expect("a script's text"))).collect()
}

fn typed<T: Typed>(v: &Value) -> T {
    let element = neue_core::json::parse(&v.to_string()).expect("JSON");
    T::read(&element, &FxCodec::JSON).unwrap_or_else(|e| panic!("the port does not read {v}: {e}"))
}

fn book_of(facts: &Rc<FxFacts>, variants: &[CardScript]) -> Rc<ScriptBook> {
    if variants.is_empty() { fx_ref::book(facts) } else { fx_ref::book_with(facts, variants) }
}

/// A table as the exporter hands it over: the duel file, read back, and the engine's state folded from its log.
fn table(input: &Value) -> (FxTable, DuelGame, Vec<CardScript>) {
    let variants = scripts(input, "book");
    let facts = fx_ref::facts();
    let book = book_of(&facts, &variants);
    let record = DuelCodec::decode(text(input, "record")).expect("a duel file");
    let game = DuelGame::of(&record).expect("a game");
    let fx = fx_fold::fold(&game.header, game.played(), &book, &facts, &game.state);
    let t = FxTable { state: game.state.clone(), fx: Rc::new(fx), book, facts, seed: game.header.seed };
    (t, game, variants)
}

// ---- the engine's values, in the exporter's shapes -------------------------------------------------------------

fn place_el(p: Option<Place>) -> Value {
    p.map_or(Value::Null, |p| Value::String(place_word(Some(p))))
}

fn zones_el(zs: &[Zone]) -> Value {
    Value::Array(zs.iter().map(|z| place_el(Some(Place::Zone(*z)))).collect())
}

fn element(e: &Element) -> Value {
    serde_json::from_str(&neue_core::json::to_text(e)).expect("JSON")
}

fn el<T: Typed>(v: &T) -> Value {
    element(&v.write(&FxCodec::JSON).expect("writes"))
}

fn filter_el(f: Option<&Filter>) -> Value {
    f.map_or(Value::Null, el)
}

fn card_el(c: Option<&FxCard>) -> Value {
    let Some(c) = c else { return Value::Null };
    let mut frames = c.frames.clone();
    frames.sort_by_key(|f| neue_core::duel::effects::card_script::CardFrame::ENTRIES.iter().position(|x| x == f));
    let mut arrows = c.arrows.clone();
    arrows.sort_by_key(|a| LinkArrow::ENTRIES.iter().position(|x| x == a));
    json!({
        "code": c.code, "name": c.name, "type": c.type_.serial_name(),
        "frames": frames.iter().map(|f| f.serial_name()).collect::<Vec<_>>(),
        "sub": c.sub, "level": c.level, "rank": c.rank, "link": c.link,
        "arrows": arrows.iter().map(|a| a.name()).collect::<Vec<_>>(),
        "attribute": c.attribute.map(CardAttribute::serial_name), "race": c.race, "atk": c.atk, "def": c.def, "scale": c.scale,
    })
}

fn event_el(e: &FxEvent) -> Value {
    json!({
        "event": e.event.serial_name(), "uid": e.uid, "seat": e.seat, "from": place_el(e.from), "to": place_el(e.to),
        "cause": e.cause.map(Cause::serial_name), "summon": e.summon.map(ProcKind::serial_name), "source": e.source, "batch": e.batch,
    })
}

fn pending_el(p: &Pending) -> Value {
    json!({ "uid": p.uid, "card": p.card, "effect": p.effect.as_str(), "seat": p.seat, "mandatory": p.mandatory, "event": event_el(&p.event), "last": p.last })
}

fn declared_el(d: &Declared) -> Value {
    json!({ "kind": d.kind.serial_name(), "value": d.value, "word": d.word })
}

fn pairs(bound: &[(Word, Vec<i32>)]) -> Value {
    Value::Array(bound.iter().map(|(k, v)| json!([k.as_str(), v])).collect())
}

/// `ParityEffects.fxEl`.
pub(crate) fn fx_el(fx: &FxState) -> Map<String, Value> {
    let sorted = |m: &std::collections::BTreeMap<i32, i32>| {
        Value::Object(m.iter().map(|(k, v)| (k.to_string(), json!(v))).collect())
    };
    object(json!({
        "turn": fx.turn,
        "normals": sorted(&fx.normals),
        "grants": fx.grants.iter().map(|g| json!({ "seat": g.seat, "source": g.source, "filter": filter_el(Some(&g.filter)), "used": g.used })).collect::<Vec<_>>(),
        "uses": fx.uses.iter().map(|u| json!({
            "seat": u.seat, "card": u.card, "effect": u.effect.as_str(), "key": u.key, "uid": u.uid, "life": u.life, "turn": u.turn,
            "duel": u.duel, "link": u.link, "refunds": u.refunds,
        })).collect::<Vec<_>>(),
        "summoned": Value::Object(fx.summoned.iter().map(|(k, v)| (k.to_string(), json!(v.serial_name()))).collect()),
        "sent": fx.sent.iter().collect::<Vec<_>>(),
        "setCards": fx.set_cards.iter().collect::<Vec<_>>(),
        "specials": Value::Object(fx.specials.iter().map(|(k, v)| (k.to_string(), json!(v.iter().collect::<Vec<_>>()))).collect()),
        "restrictions": fx.restrictions.iter().map(|r| json!({
            "restriction": el(&r.restriction), "seat": r.seat, "source": r.source, "turn": r.turn, "lock": r.lock, "link": r.link,
        })).collect::<Vec<_>>(),
        "deeds": fx.deeds.iter().map(|d| json!({ "seat": d.seat, "uid": d.uid, "ban": d.ban.serial_name(), "extra": d.extra, "link": d.link })).collect::<Vec<_>>(),
        "links": fx.links.iter().map(|l| json!({
            "link": l.link, "seat": l.seat, "uid": l.uid, "card": l.card, "effect": l.effect.as_str(), "speed": l.speed,
            "bound": pairs(&l.bound), "effectNegated": l.effect_negated, "script": l.script.as_str(), "verified": l.verified,
            "lives": sorted(&l.lives),
            "declared": l.declared.iter().map(|(k, d)| json!([k.as_str(), declared_el(d)])).collect::<Vec<_>>(),
            "life": l.life,
        })).collect::<Vec<_>>(),
        "pending": fx.pending.iter().map(pending_el).collect::<Vec<_>>(),
        "levels": fx.levels.iter().map(|c| json!({ "uid": c.uid, "life": c.life, "to": c.to, "by": c.by, "until": c.until })).collect::<Vec<_>>(),
        "negated": fx.negated.iter().map(|n| json!({ "uid": n.uid, "life": n.life, "until": n.until })).collect::<Vec<_>>(),
        "proper": fx.proper.iter().collect::<Vec<_>>(),
        "lives": sorted(&fx.lives),
        "tokens": Value::Object(fx.tokens.iter().map(|(k, v)| (k.to_string(), card_el(Some(v)))).collect()),
        "inferred": fx.inferred, "rolls": fx.rolls, "batch": fx.batch, "since": fx.since, "priority": fx.priority,
        "passes": fx.passes, "resolving": fx.resolving,
    }))
}

fn source_el(s: Option<&FxSource>) -> Value {
    s.map_or(Value::Null, |s| json!({ "uid": s.uid, "effect": s.effect.as_str(), "label": s.label.as_str() }))
}

fn landing_el(l: Option<&Landing>) -> Value {
    l.map_or(Value::Null, |l| json!({ "dest": l.dest.serial_name(), "seat": l.seat, "positions": l.positions.iter().map(|p| p.serial_name()).collect::<Vec<_>>() }))
}

fn positions_el(ps: &[CardPosition]) -> Value {
    json!(ps.iter().map(|p| p.serial_name()).collect::<Vec<_>>())
}

/// `ParityEffects.decisionEl`.
pub(crate) fn decision_el(d: &Decision) -> Value {
    match d {
        Decision::Cards(c) => json!({
            "t": "cards", "why": c.why, "among": c.among, "min": c.min, "max": c.max, "purpose": c.purpose.name(),
            "to": landing_el(c.to.as_ref()), "from": c.from.iter().map(|p| place_el(*p)).collect::<Vec<_>>(),
            "effect": source_el(c.effect.as_ref()), "step": c.step, "hidden": c.hidden,
            "looked": c.looked.iter().map(|s| json!({ "rel": s.rel.serial_name(), "area": s.area.serial_name() })).collect::<Vec<_>>(),
            "by": c.by, "refused": c.refused.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "stepKind": c.step_kind.map(StepKind::name),
        }),
        Decision::Zone { among, card, positions, effect, closed } => json!({
            "t": "zone", "among": zones_el(among), "card": card, "positions": positions_el(positions), "effect": source_el(effect.as_ref()),
            "closed": closed.iter().map(|(z, why)| json!([place_el(Some(Place::Zone(*z))), why])).collect::<Vec<_>>(),
        }),
        Decision::Position { card, among, effect } => {
            json!({ "t": "position", "card": card, "among": positions_el(among), "effect": source_el(effect.as_ref()) })
        }
        Decision::Order { triggers, labels, by } => {
            json!({ "t": "order", "triggers": triggers.iter().map(pending_el).collect::<Vec<_>>(), "labels": labels, "by": by })
        }
        Decision::YesNo { why, effect, by } => {
            json!({ "t": "yesno", "why": why, "effect": source_el(effect.as_ref()), "by": by })
        }
        Decision::Option { among, effect, .. } => {
            json!({ "t": "option", "among": among, "effect": source_el(effect.as_ref()) })
        }
        Decision::Declare { kind, among, effect, open } => {
            json!({ "t": "declare", "kind": kind.serial_name(), "among": among, "effect": source_el(effect.as_ref()), "open": open })
        }
    }
}

pub(crate) fn move_el(m: &FxMove) -> Value {
    match m {
        FxMove::Activate { uid, effect } => json!({ "t": "activate", "uid": uid, "effect": effect.as_str() }),
        FxMove::NormalSummon { uid, set } => json!({ "t": "normal", "uid": uid, "set": set }),
        FxMove::Procedure { uid, proc } => json!({ "t": "proc", "uid": uid, "proc": proc }),
        FxMove::Phase(to) => json!({ "t": "phase", "to": to.serial_name() }),
        FxMove::Pass => json!({ "t": "pass" }),
        FxMove::Resolve => json!({ "t": "resolve" }),
    }
}

fn action_el(a: &DuelAction) -> Value {
    written(a)
}

fn tag_el(t: &FxTag) -> Value {
    value(&kotlinx::encode(t, &DuelCodec::JSON).expect("writes"))
}

// ---------------------------------------------------------------------------------------------------------------
// fx-codec
// ---------------------------------------------------------------------------------------------------------------

fn read_el(source: &str) -> Value {
    match FxCodec::read(source) {
        // `FxCodec.decode` is `read`'s script: the script written is the one decode gives.
        FxRead::Script(s) => json!({
            "script": FxCodec::decode(source).map_or(Value::Null, |d| value(&FxCodec::encode(&d))),
            "file": value(&FxCodec::file(&s)),
            "hash": FxCodec::hash(&s),
        }),
        FxRead::Newer { vocab, raw } => json!({ "newer": vocab, "raw": out(&Element::Object(raw)) }),
        FxRead::Bad(why) => {
            json!({ "bad": if why.starts_with("The script") || why.starts_with("A script") { why } else { "bad".to_string() } })
        }
    }
}

/// `fx-codec`: a compiled script read and written, its hashes, and a tag as a duel file reads it.
fn fx_codec_whole(input: &Value) -> Value {
    match text(input, "op") {
        "read" => read_el(text(input, "text")),
        "long" => {
            let n = usize::try_from(int(input, "n")).expect("a length");
            let source = format!("{{\"card\":1,\"name\":\"{}\"}}", "x".repeat(n));
            match FxCodec::read(&source) {
                FxRead::Script(s) => json!({ "hash": FxCodec::hash(&s) }),
                _ => read_el(&source),
            }
        }
        "words" => {
            fn words<T: Typed + Clone>(all: &[T]) -> Value {
                value(&kotlinx::encode(&all.to_vec(), &FxCodec::JSON).expect("writes"))
            }
            json!({
                "Kind": words(Kind::ENTRIES), "Where": words(Where::ENTRIES), "Rel": words(Rel::ENTRIES),
                "Timing": words(Timing::ENTRIES), "Event": words(Event::ENTRIES), "Cause": words(Cause::ENTRIES),
                "ProcKind": words(ProcKind::ENTRIES), "Includes": words(Includes::ENTRIES), "Area": words(Area::ENTRIES),
                "CardType": words(CardType::ENTRIES), "CardFrame": words(CardFrame::ENTRIES), "Stat": words(Stat::ENTRIES),
                "Join": words(Join::ENTRIES), "Dest": words(Dest::ENTRIES), "Pos": words(Pos::ENTRIES),
                "LevelRule": words(LevelRule::ENTRIES), "NegWhat": words(NegWhat::ENTRIES), "LinkRef": words(LinkRef::ENTRIES),
                "DeclareKind": words(DeclareKind::ENTRIES), "Ban": words(Ban::ENTRIES), "Cmp": words(Cmp::ENTRIES),
                "Attribute": words(CardAttribute::ENTRIES),
            })
        }
        "hashes" => {
            let t = text(input, "text");
            json!({ "short": FxCodec::short(t), "textOf": FxCodec::text_of(t) })
        }
        "tag" => kotlinx::decode::<FxTag>(text(input, "text"), &DuelCodec::JSON).map_or(Value::Null, |t| tag_el(&t)),
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// fx-book
// ---------------------------------------------------------------------------------------------------------------

fn walk_el(e: &Effect) -> Value {
    let steps = fx_walk::effect_steps(e);
    let mut includes = fx_walk::includes(e);
    includes.sort_by_key(|i| neue_core::duel::effects::card_script::Includes::ENTRIES.iter().position(|x| x == i));
    json!({
        "steps": steps.iter().map(|s| json!({ "op": el(&s.op), "link": s.link.serial_name() })).collect::<Vec<_>>(),
        "depthCost": fx_walk::depth(&e.cost, fx_walk::DEEPEST), "depthDoes": fx_walk::depth(&e.does, fx_walk::DEEPEST),
        "depthCapped": fx_walk::depth(&e.does, 3),
        "tooDeep": fx_walk::too_deep(e), "unread": fx_walk::unread_effect(e),
        "includes": includes.iter().map(|i| i.serial_name()).collect::<Vec<_>>(),
        "firstPart": fx_walk::steps(fx_steps::first_part(&e.does)).len(),
        "andRuns": (0..e.does.len()).map(|i| fx_steps::and_run(&e.does, i)).collect::<Vec<_>>(),
    })
}

fn codes() -> Vec<i32> {
    let mut out: Vec<i32> = fx_ref::cards().iter().flat_map(Card::passcodes).map(|c| c.0).collect();
    out.extend([1, 0, -5, 900_000_999]);
    out
}

fn book_el(b: &ScriptBook, codes: &[i32]) -> Value {
    let mut triggers = b.triggers().to_vec();
    triggers.sort_unstable();
    json!({
        "size": b.size(), "verifiedOnly": b.verified_only, "trustedOnly": b.trusted_only, "cards": b.cards(), "triggers": triggers,
        "awaited": Event::ENTRIES.iter().filter(|e| b.awaited().contains(e)).map(|e| e.serial_name()).collect::<Vec<_>>(),
        "codes": codes.iter().map(|code| {
            let s = b.script(*code);
            let effects: Vec<&str> = s.map(|s| s.effects.iter().map(|e| e.id.as_str()).collect()).unwrap_or_default();
            let procs = s.and_then(|s| s.summon.as_ref()).map_or(0, |r| r.procs.len());
            json!({
                "code": code, "canonical": b.canonical(*code), "has": b.has(*code), "hash": b.hash(*code).as_str(), "name": s.map(|s| s.name.clone()),
                "effects": effects, "unread": effects.iter().filter(|id| b.unread(*code, id)).collect::<Vec<_>>(),
                "unreadProcs": (0..procs).filter(|i| b.unread_proc(*code, *i)).collect::<Vec<_>>(), "procs": procs,
                "watches": b.watches(*code), "e1": b.effect(*code, "e1").map(|e| e.label.as_str()),
            })
        }).collect::<Vec<_>>(),
    })
}

/// `fx-book`: books of scripts, the walks of the vocabulary, the reference cards as the port has them.
fn fx_book_whole(input: &Value) -> Value {
    let facts = fx_ref::facts();
    let canonical = || -> Rc<dyn Fn(i32) -> i32> {
        let f = facts.clone();
        Rc::new(move |c| f.canonical(c))
    };
    let codes = codes();
    match text(input, "op") {
        "all" => book_el(&ScriptBook::all(&scripts(input, "scripts"), canonical()), &codes),
        "plain" => book_el(&ScriptBook::all(&scripts(input, "scripts"), Rc::new(|c| c)), &codes),
        "trusted" => book_el(&ScriptBook::trusted(&scripts(input, "scripts"), canonical()), &codes),
        "verified" => {
            let v: Vec<(i32, Vec<String>)> = field(input, "verified")
                .as_object()
                .expect("an object")
                .iter()
                .map(|(k, ids)| {
                    (
                        k.parse().expect("a passcode"),
                        ids.as_array().expect("ids").iter().map(|i| i.as_str().expect("an id").to_string()).collect(),
                    )
                })
                .collect();
            book_el(&ScriptBook::verified(&scripts(input, "scripts"), &v, canonical()), &codes)
        }
        "empty" => book_el(&ScriptBook::empty(), &codes),
        "walk" => {
            let s = script(text(input, "script"));
            walk_el(s.effect(text(input, "effect")).expect("the effect"))
        }
        "proc" => {
            let s = script(text(input, "script"));
            let i = usize::try_from(int(input, "proc")).expect("an index");
            json!({ "unread": fx_walk::unread_proc(&s.summon.expect("a rule").procs[i]) })
        }
        "reserved" => {
            let c = int(input, "code");
            json!({ "reserved": FxVocab::reserved(c), "version": FxVocab::VERSION, "engine": FxVocab::ENGINE })
        }
        "reference" => {
            let book = fx_ref::book(&facts);
            let (_, full) = fx_ref::full(3);
            let uids: Vec<Value> = fx_ref::cards()
                .iter()
                .map(|c| json!([fx_ref::uids(&full, c.id.0, 0), fx_ref::uids(&full, c.id.0, 1)]))
                .collect();
            json!({
                "scripts": book.cards().iter().map(|c| { let s = book.script(*c).expect("held"); json!([FxCodec::file(s), FxCodec::hash(s)]) }).collect::<Vec<_>>(),
                "cards": fx_ref::cards().iter().map(|c| card_el(facts.get(c.id.0).as_deref())).collect::<Vec<_>>(),
                "book": book_el(&book, &codes),
                "script": fx_ref::cards().iter().map(|c| fx_ref::script_of(c.id.0).map_or(Value::Null, |s| json!(FxCodec::hash(&s)))).collect::<Vec<_>>(),
                "uids": uids,
            })
        }
        "table" => {
            let spec = field(input, "laid");
            let t = fx_ref::table(&layout_in(spec), &fx_ref::book(&facts), &facts);
            json!({ "state": written(&*t.state), "fx": fx_el(&t.fx), "seed": t.seed })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// fx-facts
// ---------------------------------------------------------------------------------------------------------------

fn derived(c: &FxCard) -> Value {
    json!({
        "card": card_el(Some(c)), "monster": c.monster(), "tuner": c.tuner(), "pendulum": c.pendulum(), "extraDeck": c.extra_deck(),
        "normal": c.normal(), "frameProc": c.frame_proc().map(ProcKind::serial_name),
        "subs": (["Normal", "quick-play", "Field", "COUNTER", "Ritual", ""]).iter().filter(|w| c.is_spell_sub(w)).collect::<Vec<_>>(),
    })
}

pub(crate) fn card_in(v: &Value) -> Card {
    let attribute = Attribute::value_of(text(v, "attribute")).expect("an attribute");
    Card {
        id: CardId(int(v, "id")),
        name: text(v, "name").to_string(),
        type_name: text(v, "type").to_string(),
        frame_type: text(v, "frameType").to_string(),
        race: opt_text(field(v, "race")),
        attribute,
        atk: opt_int(field(v, "atk")),
        def: opt_int(field(v, "def")),
        level: opt_int(field(v, "level")),
        link_value: opt_int(field(v, "linkValue")),
        link_markers: list(v, "linkMarkers").iter().map(|m| m.as_str().expect("a marker").to_string()).collect(),
        pendulum_scale: opt_int(field(v, "pendulumScale")),
        alternate_ids: ints(v, "alternateIds").into_iter().map(CardId).collect(),
        ..Card::default()
    }
}

fn info_in(v: &Value) -> DuelCardInfo {
    let kind = match text(v, "kind") {
        "MONSTER" => CardKind::Monster,
        "EXTRA_MONSTER" => CardKind::ExtraMonster,
        "SPELL" => CardKind::Spell,
        "FIELD_SPELL" => CardKind::FieldSpell,
        "TRAP" => CardKind::Trap,
        "TOKEN" => CardKind::Token,
        other => panic!("no kind {other:?}"),
    };
    DuelCardInfo {
        pendulum: field(v, "pendulum").as_bool().expect("a flag"),
        link: field(v, "link").as_bool().expect("a flag"),
        sub: opt_text(field(v, "sub")),
        atk: opt_int(field(v, "atk")),
        def: opt_int(field(v, "def")),
        level: opt_int(field(v, "level")),
        xyz: field(v, "xyz").as_bool().expect("a flag"),
        link_rating: opt_int(field(v, "linkRating")),
        attribute: opt_text(field(v, "attribute")),
        race: opt_text(field(v, "race")),
        type_line: opt_text(field(v, "typeLine")),
        scale: opt_int(field(v, "scale")),
        ..DuelCardInfo::new(text(v, "name"), kind)
    }
}

fn kind_name(k: CardKind) -> &'static str {
    match k {
        CardKind::Monster => "MONSTER",
        CardKind::ExtraMonster => "EXTRA_MONSTER",
        CardKind::Spell => "SPELL",
        CardKind::FieldSpell => "FIELD_SPELL",
        CardKind::Trap => "TRAP",
        CardKind::Token => "TOKEN",
    }
}

fn info_el(i: Option<DuelCardInfo>) -> Value {
    i.map_or(Value::Null, |i| {
        json!({
            "name": i.name, "kind": kind_name(i.kind), "pendulum": i.pendulum, "link": i.link, "sub": i.sub, "atk": i.atk, "def": i.def,
            "level": i.level, "xyz": i.xyz, "linkRating": i.link_rating, "attribute": i.attribute, "race": i.race, "typeLine": i.type_line,
            "scale": i.scale, "leavesOnResolve": i.leaves_on_resolve(),
        })
    })
}

/// `fx-facts`: a card's facts from the pool and from the catalog, and the facts read as the catalog.
fn fx_facts_whole(input: &Value) -> Value {
    let pool = fx_ref::facts();
    match text(input, "op") {
        "card" => derived(&FxFacts::of_card(&card_in(field(input, "card")))),
        "over" => {
            let code = int(input, "code");
            json!({ "canonical": pool.canonical(code), "card": card_el(pool.get(code).as_deref()) })
        }
        "inst" => {
            let inst: CardInst = kotlinx::decode(&field(input, "inst").to_string(), &DuelCodec::JSON).expect("a card");
            json!({ "of": card_el(pool.of_inst(&inst).as_deref()), "token": card_el(Some(&FxFacts::token(&inst))) })
        }
        "info" => {
            let info = info_in(field(input, "info"));
            let code = int(input, "code");
            let held = info.clone();
            let cat = FxFacts::catalog(Box::new(move |c| (c == code).then(|| held.clone())));
            json!({
                "facts": derived(&FxFacts::of_info(code, &info)),
                "leaves": info.leaves_on_resolve(),
                "catalog": [card_el(cat.get(code).as_deref()), card_el(cat.get(code + 1).as_deref()), cat.canonical(code)],
            })
        }
        "catalog" => {
            let card = card_in(field(input, "card"));
            let code = card.id.0;
            let facts = FxFacts::of_cards(&[card]);
            info_el(FactsCatalog(&facts).info(code))
        }
        "reference catalog code" => info_el(FactsCatalog(&pool).info(int(input, "code"))),
        "catalog none" => info_el(FactsCatalog(&FxFacts::none()).info(fx_ref::SCOUT)),
        "reference catalog" => {
            json!(fx_ref::cards().iter().map(|c| info_el(FactsCatalog(&pool).info(c.id.0))).collect::<Vec<_>>())
        }
        "arrow" => LinkArrow::parse(text(input, "word")).map_or(Value::Null, |a| json!(a.name())),
        "arrows" => json!(
            LinkArrow::ENTRIES
                .iter()
                .map(|a| {
                    let (dx, dy) = a.step();
                    json!([a.name(), dx, dy])
                })
                .collect::<Vec<_>>()
        ),
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// fx-filters
// ---------------------------------------------------------------------------------------------------------------

fn probes<T: Typed>(input: &Value, key: &str) -> Vec<T> {
    list(input, key).iter().map(typed).collect()
}

/// `ParityEffects.scopes`: each probe judged from seat 0 with a binding, seat 1 without, seat 1 with.
/// What choosing targets came to: the bindings after, in their order, and whether every pick was met.
fn target_el(r: &FxRun) -> Value {
    match r {
        FxRun::Done { bound, whole, declared, .. } => json!({
            "bound": bound.iter().map(|(k, v)| json!([k.as_str(), v])).collect::<Vec<_>>(),
            "whole": whole,
            "declared": declared.iter().map(|(k, _)| k.as_str()).collect::<Vec<_>>(),
        }),
        FxRun::Refused(why) => json!({ "r": why }),
        FxRun::Cancelled => json!("c"),
    }
}

fn scopes(t: &FxTable) -> Vec<(Value, FxScope<'_>)> {
    let s = &t.state;
    let mut uids = s.cards.uids().to_vec();
    uids.sort_unstable();
    let bound: Vec<i32> =
        uids.iter().copied().filter(|u| matches!(s.place_of(*u), Some(Place::Zone(_)))).take(2).collect();
    let declared: Vec<(Word, Declared)> = vec![
        ("a".into(), Declared { kind: DeclareKind::Attribute, value: 0, word: "light".to_string() }),
        ("n".into(), Declared { kind: DeclareKind::Name, value: fx_ref::SCOUT_ALT, word: "Example Scout".to_string() }),
        ("lv".into(), Declared { kind: DeclareKind::Level, value: 4, word: "4".to_string() }),
        ("ty".into(), Declared { kind: DeclareKind::Type, value: 0, word: "WARRIOR".to_string() }),
    ];
    [(0, true), (1, false), (1, true)]
        .into_iter()
        .map(|(seat, with_bound)| {
            let me = uids.iter().copied().find(|u| {
                matches!(s.place_of(*u), Some(Place::Zone(_))) && fx_filters::controller(*u, s) == Some(seat)
            });
            let scope_in = json!({ "seat": seat, "self": me, "bound": with_bound });
            let scope = if with_bound {
                FxScope {
                    t,
                    seat,
                    self_: me,
                    bound: vec![("b".into(), bound.clone())].into(),
                    declared: declared.clone().into(),
                }
            } else {
                FxScope::new(t, seat, me)
            };
            (scope_in, scope)
        })
        .collect()
}

/// `fx-filters`: filters, conditions, numbers and picks judged on a table, from each scope; and printed facts alone.
fn fx_filters_whole(input: &Value) -> Value {
    let filters: Vec<Filter> = probes(input, "filters");
    if input.get("op").and_then(Value::as_str) == Some("printed") {
        let (_, t) = fx_ref::full(3);
        let variants = input.get("book").map(|_| scripts(input, "book")).unwrap_or_default();
        let book = if variants.is_empty() { t.book.clone() } else { book_of(&t.facts, &variants) };
        let t = FxTable { book: book.clone(), ..t };
        let scope = FxScope::new(&t, 0, None);
        return json!(
            fx_ref::cards()
                .iter()
                .map(|c| {
                    let facts = t.facts.get(c.id.0).expect("a reference card");
                    (0..filters.len())
                        .filter(|i| fx_filters::printed(&filters[*i], &facts, book.script(c.id.0), &scope))
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        );
    }
    let conds: Vec<Cond> = probes(input, "conds");
    let nums: Vec<Num> = probes(input, "nums");
    let picks: Vec<Pick> = probes(input, "picks");
    let (t, _, _) = table(input);
    let s = &t.state;
    let mut uids = s.cards.uids().to_vec();
    uids.sort_unstable();
    let scoped: Vec<Value> = scopes(&t)
        .into_iter()
        .enumerate()
        .map(|(k, (scope_in, scope))| {
            json!({
                "scope": scope_in,
                // What matches, for every scope; what `among` keeps, in its order, for the first.
                "filters": filters.iter().map(|f| {
                    let mut lists = vec![json!(uids.iter().filter(|u| fx_filters::matches(f, **u, &scope)).collect::<Vec<_>>())];
                    if k == 0 {
                        lists.push(json!(fx_filters::among(f, &uids, &scope)));
                        lists.push(json!(fx_filters::among(f, &fx_filters::area(Area::Field, scope.seat, s), &scope)));
                    }
                    json!(lists)
                }).collect::<Vec<_>>(),
                "conds": conds.iter().map(|c| fx_filters::holds(c, &scope)).collect::<Vec<_>>(),
                "nums": nums.iter().map(|n| fx_filters::value(n, &scope)).collect::<Vec<_>>(),
                "picks": picks.iter().map(|p| {
                    let c = fx_filters::candidates(p, &scope);
                    let (lo, hi) = fx_filters::bounds(p, i32::try_from(c.len()).expect("a few"));
                    json!([c, lo, hi])
                }).collect::<Vec<_>>(),
                "seats": Rel::ENTRIES.iter().map(|r| scope.seats(*r)).collect::<Vec<_>>(),
                "refs": ([Pick::SELF, "b", "none"]).iter().map(|r| scope.ref_(r)).collect::<Vec<_>>(),
                "targets": picks.iter().map(|p| {
                    let me = scope.self_.unwrap_or(0);
                    let act = FxAct {
                        bound: scope.bound.clone(),
                        declared: scope.declared.clone(),
                        ..FxAct::new(scope.seat, me, scope.self_.and_then(|u| t.code(u)).unwrap_or(0), "e1", FxTag::ACTIVATE)
                    };
                    target_el(&fx_steps::target(&t, &act, std::slice::from_ref(p), &mut First))
                }).collect::<Vec<_>>(),
            })
        })
        .collect();
    let s0 = FxScope::new(&t, 0, None);
    let s1 = FxScope::new(&t, 1, None);
    json!({
        "scopes": scoped,
        "areas": ([0, 1]).iter().flat_map(|seat| Area::ENTRIES.iter().map(|a| fx_filters::area(*a, *seat, s)).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "spots": ([0, 1]).iter().map(|seat| {
            let spots = [Spot::new(Rel::Them, Area::Hand), Spot::new(Rel::Any, Area::Gy), Spot::new(Rel::You, Area::Gy), Spot::new(Rel::Any, Area::Field)];
            fx_filters::cards(&spots, &FxScope::new(&t, *seat, None))
        }).collect::<Vec<_>>(),
        "cards": uids.iter().map(|u| {
            let mut row = vec![json!(u), json!(fx_filters::controller(*u, s))];
            row.extend(Stat::ENTRIES.iter().map(|st| json!(fx_filters::stat(*st, *u, &s0))));
            row.push(json!(fx_filters::named(*u, " Example ", &s0)));
            row.push(json!(fx_filters::named(*u, "kin", &s1)));
            row.push(if t.inst(*u).is_some_and(|c| c.token) { card_el(t.card(*u).as_deref()) } else { json!(t.card(*u).map_or_else(|| "-".to_string(), |c| c.name.clone())) });
            row.push(json!(t.code(*u)));
            row.push(json!(t.level(*u)));
            row.push(json!(t.negated(*u)));
            row.push(json!(t.script(*u).map(|s| s.card)));
            Value::Array(row)
        }).collect::<Vec<_>>(),
        "compare": Cmp::ENTRIES.iter().map(|c| [(-1, 0), (0, 0), (1, 0)].iter().map(|(a, b)| fx_filters::compare(*a, *c, *b)).collect::<Vec<_>>()).collect::<Vec<_>>(),
    })
}

// ---------------------------------------------------------------------------------------------------------------
// fx-rules
// ---------------------------------------------------------------------------------------------------------------

#[allow(clippy::too_many_lines)]
fn rules_case(input: &Value) -> Value {
    let (t0, _, _) = table(input);
    let t = t0.current();
    let s = &t.state;
    let mut uids = s.cards.uids().to_vec();
    uids.sort_unstable();
    let outside: Vec<i32> = uids
        .iter()
        .copied()
        .filter(|u| !matches!(s.place_of(*u), Some(Place::Pile(p)) if p.kind == PileKind::Deck))
        .collect();
    let seats = [0, 1];
    let in_force = fx_rules::in_force(&t);
    let opt_s = |o: Option<&str>| o.map_or(Value::Null, |w| json!(w));
    let gone: Vec<i32> =
        uids.iter().copied().filter(|u| matches!(s.place_of(*u), Some(Place::Zone(_)))).take(3).collect();
    let free = |seat, kind| s.free_zones(seat, kind).expect("a seat");
    json!({
        "next": fx_engine::next(&t), "nextChain": neue_core::duel::effects::fx_chain::next(&t), "open": fx_rules::open(&t),
        "phases": seats.iter().map(|seat| fx_rules::phases(&t, *seat).iter().map(|p| p.serial_name()).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "phaseWords": DuelPhase::ENTRIES.iter().flat_map(|p| [fx_rules::phase_refusal(s, *p, s.chain.is_empty()), fx_rules::phase_refusal(s, *p, false)]).collect::<Vec<_>>(),
        "inForce": in_force.iter().map(|r| json!([el(&r.restriction), r.seat, r.source, r.turn, r.lock, r.link, fx_rules::words(r)])).collect::<Vec<_>>(),
        "activate": seats.iter().flat_map(|seat| outside.iter().filter(|u| t.script(**u).is_some()).flat_map(|u| {
            let mut ids: Vec<String> = t.script(*u).expect("a script").effects.iter().map(|e| e.id.to_string()).collect();
            ids.push("e9".to_string());
            ids.into_iter().map(|e| json!([seat, u, e, fx_engine::refusal(&t, *seat, *u, &e)])).collect::<Vec<_>>()
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "normal": seats.iter().flat_map(|seat| outside.iter().filter(|u| matches!(s.place_of(**u), Some(Place::Pile(p)) if p.kind == PileKind::Hand)).map(|u| {
            json!([seat, u, fx_rules::normal_summon_refusal(&t, *seat, *u), fx_rules::normal_slot(&t, *seat, *u)])
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "special": seats.iter().flat_map(|seat| outside.iter().filter(|u| t.card(**u).is_some_and(|c| c.monster())).map(|u| {
            let mut row = vec![json!(seat), json!(u)];
            row.extend(ProcKind::ENTRIES.iter().map(|k| json!(fx_rules::special_refusal(&t, *seat, *u, *k))));
            Value::Array(row)
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "restricted": seats.iter().flat_map(|seat| Ban::ENTRIES.iter().map(|b| {
            outside.iter().map(|u| json!(fx_rules::restricted(&t, *seat, *b, *u).map(|r| r.source))).collect::<Vec<_>>()
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "cards": outside.iter().map(|u| {
            let e = t.script(*u).and_then(|s| s.effects.first());
            json!([
                u,
                opt_s(e.and_then(|e| fx_rules::set_turn_refusal(&t, *u, e))),
                opt_s(fx_rules::quick_play_refusal(&t, 0, *u)), opt_s(fx_rules::quick_play_refusal(&t, 1, *u)),
                zones_el(&fx_rules::spell_zones(&t, 0, *u)), zones_el(&fx_rules::points_to(&t, *u, 0)), zones_el(&fx_rules::points_to(&t, *u, 1)),
                zones_el(&fx_rules::summon_zones(&t, 0, *u, &[])), zones_el(&fx_rules::summon_zones(&t, 1, *u, &[])),
                zones_el(&fx_rules::summon_zones(&t, 0, *u, &gone)),
                e.and_then(|e| fx_rules::condition_refusal(&t, 0, *u, e)), e.and_then(|e| fx_rules::condition_refusal(&t, 1, *u, e)),
                opt_s(e.and_then(|e| fx_rules::opt_refusal(&t, 0, *u, &e.id, e.opt.as_ref()))),
                e.map_or(-1, |e| fx_rules::speed(e, t.card(*u).as_deref())),
                Where::ENTRIES.iter().enumerate().filter(|(_, w)| fx_procs::at(s.place_of(*u).as_ref(), **w, 0)).map(|(i, _)| i).collect::<Vec<_>>(),
            ])
        }).collect::<Vec<_>>(),
        "linked": seats.iter().map(|seat| {
            let mut z = fx_rules::linked_zones(&t, *seat, &[]);
            z.sort_by_key(|z| (ZoneKind::ENTRIES.iter().position(|k| *k == z.kind), z.index));
            zones_el(&z)
        }).collect::<Vec<_>>(),
        "closed": seats.iter().flat_map(|seat| {
            let mut mixed = free(*seat, ZoneKind::Monster).into_iter().take(1).collect::<Vec<_>>();
            mixed.extend(free(*seat, ZoneKind::Emz));
            [free(*seat, ZoneKind::Monster), free(*seat, ZoneKind::Spell), free(*seat, ZoneKind::Emz), mixed, Vec::new()]
                .into_iter()
                .map(|open| json!(fx_rules::closed_zones(&t, *seat, &open).iter().map(|(z, why)| json!([place_el(Some(Place::Zone(*z))), why])).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        }).collect::<Vec<_>>(),
        "free": seats.iter().flat_map(|seat| ZoneKind::ENTRIES.iter().map(|k| zones_el(&free(*seat, *k))).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "procs": seats.iter().flat_map(|seat| outside.iter().filter(|u| t.script(**u).and_then(|s| s.summon.as_ref()).is_some_and(|r| !r.procs.is_empty())).map(|u| {
            let rule = t.script(*u).and_then(|s| s.summon.clone()).expect("a rule");
            json!({
                "seat": seat, "uid": u, "open": fx_procs::open(&t, *seat, *u),
                "options": fx_procs::options(&t, *seat, *u).iter().map(|o| {
                    let z = o.zones[0][0];
                    json!({
                        "index": o.index, "kind": o.kind.serial_name(), "sets": o.sets, "zones": o.zones.iter().map(|z| zones_el(z)).collect::<Vec<_>>(),
                        "actions": fx_procs::actions(&t, o.kind, *u, &o.sets[0], z, CardPosition::FaceUpDef).iter().map(action_el).collect::<Vec<_>>(),
                        "events": fx_procs::events(&t, *seat, o.kind, *u, &o.sets[0], z).iter().map(event_el).collect::<Vec<_>>(),
                    })
                }).collect::<Vec<_>>(),
                "sets": rule.procs.iter().map(|p| match p {
                    Proc::Link(l) => json!(fx_procs::link_sets(&t, *seat, *u, l)),
                    Proc::Synchro(x) => json!(fx_procs::synchro_sets(&t, *seat, *u, x)),
                    Proc::Xyz(x) => json!(fx_procs::xyz_sets(&t, *seat, *u, x)),
                    Proc::Fusion(f) => {
                        let from = fx_filters::cards(&[Spot::new(Rel::You, Area::Hand), Spot::new(Rel::You, Area::Monsters), Spot::new(Rel::You, Area::Deck)], &FxScope::new(&t, *seat, None));
                        json!(fx_procs::fusion_sets(&t, *seat, *u, f, &from, None))
                    }
                    Proc::Ritual => {
                        let from = fx_filters::cards(&[Spot::new(Rel::You, Area::Hand), Spot::new(Rel::You, Area::Monsters)], &FxScope::new(&t, *seat, None));
                        json!(LevelRule::ENTRIES.iter().map(|r| fx_procs::ritual_sets(&t, *seat, *u, &from, *r, None)).collect::<Vec<_>>())
                    }
                    _ => Value::Null,
                }).collect::<Vec<_>>(),
            })
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "materials": seats.iter().map(|seat| fx_procs::field_materials(&t, *seat)).collect::<Vec<_>>(),
        "able": seats.iter().flat_map(|seat| outside.iter().filter(|u| t.script(**u).is_some() && matches!(s.place_of(**u), Some(Place::Zone(_) | Place::Pile(neue_core::duel::action::Pile { kind: PileKind::Hand, .. })))).flat_map(|u| {
            t.script(*u).expect("a script").effects.iter().map(|e| {
                let act = FxAct {
                    link: Some(i32::try_from(s.chain.len()).expect("a few") + 1),
                    bound: vec![(Pick::SELF.into(), vec![*u])].into(),
                    ..FxAct::new(*seat, *u, t.code(*u).unwrap_or(0), &e.id, FxTag::COST)
                };
                let all = fx_walk::effect_steps(e);
                json!([
                    seat, u, e.id.as_str(),
                    fx_steps::able(&t, &act, &e.cost), fx_steps::able_targets(&t, &act, &e.targets), fx_steps::able(&t, &act, fx_steps::first_part(&e.does)),
                    (0..all.len()).filter(|i| fx_steps::able_op(&t, &act, &all[*i].op)).collect::<Vec<_>>(),
                ])
            }).collect::<Vec<_>>()
        }).collect::<Vec<_>>()).collect::<Vec<_>>(),
    })
}

fn pend(uid: i32) -> Pending {
    Pending {
        uid,
        card: fx_ref::ECHO,
        effect: "e1".into(),
        seat: 0,
        mandatory: false,
        event: FxEvent::of(Event::SentToGy, uid, 0),
        last: true,
    }
}

/// `fx-rules`: every rule and its words on each table, the procedures' sets, what could happen; and the choosers'
/// legal answers.
#[allow(clippy::too_many_lines)] // The exporter's one case a table, every rule asked in the order it writes them.
fn fx_rules_whole(input: &Value) -> Value {
    match input.get("op").and_then(Value::as_str) {
        Some("rules") => rules_case(input),
        Some("positions") => json!(
            Pos::ENTRIES
                .iter()
                .flat_map(|p| [false, true].map(|link| {
                    json!([
                        p.serial_name(),
                        link,
                        positions_el(&fx_steps::positions(*p, link)),
                        fx_procs::position(*p, link).serial_name()
                    ])
                }))
                .collect::<Vec<_>>()
        ),
        Some("words") => {
            let facts = fx_ref::facts();
            let rule3 = SummonRule { tributes: Some(3), ..SummonRule::default() };
            let not_normal = SummonRule { normal: false, ..SummonRule::default() };
            let bare = |kind| Effect::of("e", kind);
            let opts = [
                Opt::by_name(),
                Opt::ByName(opt::ByName { times: 1, group: Some("g".to_string()), activate: false }),
                Opt::ByName(opt::ByName { times: 1, group: Some(Opt::CARD.to_string()), activate: false }),
                Opt::PerCopy,
                Opt::PerDuel,
                Opt::Unknown(neue_core::json::Object::default()),
            ];
            let mut tribute_words: Vec<Option<String>> =
                (3..=8).flat_map(|lv| (0..=3).map(move |paid| fx_rules::tribute_refusal(lv, None, paid))).collect();
            tribute_words.push(fx_rules::tribute_refusal(
                4,
                Some(&SummonRule { tributes: Some(1), ..SummonRule::default() }),
                0,
            ));
            let mut normal_kind: Vec<Option<&str>> = fx_ref::cards()
                .iter()
                .flat_map(|c| {
                    [None, Some(&not_normal)]
                        .map(|rule| fx_rules::normal_kind_refusal(facts.get(c.id.0).as_deref(), rule))
                })
                .collect();
            normal_kind.push(fx_rules::normal_kind_refusal(None, None));
            let mut speeds: Vec<i32> = fx_ref::cards()
                .iter()
                .flat_map(|c| {
                    Kind::ENTRIES
                        .iter()
                        .map(|k| fx_rules::speed(&bare(*k), facts.get(c.id.0).as_deref()))
                        .collect::<Vec<_>>()
                })
                .collect();
            speeds.extend(Kind::ENTRIES.iter().map(|k| fx_rules::speed(&bare(*k), None)));
            json!({
                "tributes": (0..=13).map(|lv| [fx_rules::tributes(lv, None), fx_rules::tributes(lv, Some(&rule3)), fx_rules::tributes(lv, Some(&SummonRule::default()))]).collect::<Vec<_>>(),
                "tributeWords": tribute_words,
                "procWords": ProcKind::ENTRIES.iter().map(|k| fx_rules::proc_word(*k)).collect::<Vec<_>>(),
                "optKeys": opts.iter().map(|o| fx_rules::opt_key(9, "e1", o, 4, 2)).collect::<Vec<_>>(),
                "seatsOf": Rel::ENTRIES.iter().flat_map(|r| [0, 1].map(|o| fx_rules::seats_of(*r, o))).collect::<Vec<_>>(),
                "lockWords": Ban::ENTRIES.iter().flat_map(|b| [None, Some(Filter::Any)].map(|e| {
                    fx_steps::lock_words(&Restriction { ban: *b, except: e, seat: Rel::You, until: neue_core::duel::state::UNTIL_TURN.to_string() }, "Example Edict")
                })).collect::<Vec<_>>(),
                "normalRefusal": DuelPhase::ENTRIES.iter().flat_map(|ph| [0, 1, 2].map(|used| fx_rules::normal_refusal(facts.get(fx_ref::SCOUT).as_deref(), None, *ph, used, 1))).collect::<Vec<_>>(),
                "normalKind": normal_kind,
                "speeds": speeds,
                "targetKeys": (0..=3).map(fx_steps::target_key).collect::<Vec<_>>(),
                "main": DuelPhase::ENTRIES.iter().map(|p| fx_rules::main(*p)).collect::<Vec<_>>(),
            })
        }
        Some("still legal") => {
            let d = Cards::new("Pick", vec![5, 6, 7, 8], 1, 2);
            let picked: [&[i32]; 6] = [&[], &[0], &[0, 1], &[3, 3], &[9], &[-1, 2]];
            json!(picked.iter().map(|p| fx_engine::still_legal(&d, p)).collect::<Vec<_>>())
        }
        Some("legal") => {
            let zone = |i| Zone { seat: 0, kind: ZoneKind::Monster, index: i };
            let decisions = vec![
                Decision::Cards(Cards::new("Pick", vec![5, 6, 7, 8], 1, 2)),
                Decision::Cards(Cards::new("None", Vec::new(), 0, 0)),
                Decision::Cards(Cards::new("Two of two", vec![1, 2], 2, 2)),
                Decision::Zone {
                    among: vec![zone(1), zone(3)],
                    card: None,
                    positions: Vec::new(),
                    effect: None,
                    closed: Vec::new(),
                },
                Decision::Zone {
                    among: Vec::new(),
                    card: None,
                    positions: Vec::new(),
                    effect: None,
                    closed: Vec::new(),
                },
                Decision::Position {
                    card: 1,
                    among: vec![CardPosition::FaceUpAtk, CardPosition::FaceUpDef],
                    effect: None,
                },
                Decision::Position { card: 1, among: Vec::new(), effect: None },
                Decision::Order { triggers: vec![pend(1), pend(2), pend(3)], labels: Vec::new(), by: None },
                Decision::YesNo { why: "Use?".to_string(), effect: None, by: None },
                Decision::Option { among: vec!["A".to_string(), "B".to_string()], effect: None, by: None },
                Decision::Option { among: Vec::new(), effect: None, by: None },
                Decision::Declare {
                    kind: DeclareKind::Level,
                    among: vec!["1".to_string(), "2".to_string()],
                    effect: None,
                    open: false,
                },
                Decision::Declare { kind: DeclareKind::Name, among: Vec::new(), effect: None, open: true },
            ];
            let answers: [&[i32]; 11] =
                [&[], &[0], &[1], &[0, 1], &[1, 0], &[2, 1, 0], &[0, 0], &[-1], &[4], &[1, 3], &[0, 2, 1]];
            json!(
                decisions
                    .iter()
                    .map(|d| json!({
                        "d": decision_el(d),
                        "legal": answers.iter().map(|a| fx_engine::legal(d, a)).collect::<Vec<_>>(),
                        "first": First.choose(d),
                    }))
                    .collect::<Vec<_>>()
            )
        }
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// fx-state
// ---------------------------------------------------------------------------------------------------------------

fn folding(game: &DuelGame, book: &Rc<ScriptBook>, facts: &Rc<FxFacts>, strip: bool) -> Value {
    let entries: Vec<DuelEntry> =
        game.played().iter().map(|e| if strip { DuelEntry { fx: None, ..e.clone() } } else { e.clone() }).collect();
    let header = &game.header;
    let mut s = Rc::new(DuelSetup::initial(header));
    let mut fx = FxState::at(&s);
    let mut was = fx_el(&fx);
    let mut steps = Vec::new();
    for e in &entries {
        let Ok(Outcome::Ok(next)) = rules::apply(&s, &e.action, e.seat) else {
            steps.push(json!("skipped"));
            continue;
        };
        let r = fx_fold::read(&fx, &s, e, &next, book, facts);
        fx = r.fx;
        s = next;
        let now = fx_el(&fx);
        steps.push(json!({ "fx": Value::Object(diff(&was, &now)), "events": r.events.iter().map(event_el).collect::<Vec<_>>() }));
        was = now;
    }
    let folded = fx_fold::fold(header, &entries, book, facts, &game.state);
    json!({ "steps": steps, "folded": Value::Object(fx_el(&folded)), "forTurn": Value::Object(fx_el(&folded.for_turn(folded.turn + 1))) })
}

/// `fx-state`: the engine's state folded from a log an entry at a time, its tags kept and taken away; and the state
/// on its own.
fn fx_state_whole(input: &Value) -> Value {
    match text(input, "op") {
        "fold" => {
            let (t, game, _) = table(input);
            json!({ "tagged": folding(&game, &t.book, &t.facts, false), "byHand": folding(&game, &t.book, &t.facts, true) })
        }
        "state" => {
            let (_, t) = fx_ref::full(5);
            let places = [
                None,
                Some(Place::Void),
                Some(Place::pile(0, PileKind::Hand, None)),
                Some(Place::pile(0, PileKind::Deck, None)),
                Some(Place::pile(1, PileKind::Extra, None)),
                Some(Place::pile(0, PileKind::Gy, None)),
                Some(Place::pile(0, PileKind::Banished, None)),
                Some(Place::zone(0, ZoneKind::Monster, 1)),
                Some(Place::Under(neue_core::duel::action::Under { host: 3, index: -1 })),
            ];
            let base = FxState {
                proper: [5, 6].into_iter().collect(),
                lives: [(5, 2)].into_iter().collect(),
                ..FxState::new()
            };
            let normals = FxState { normals: [(1, 2)].into_iter().collect(), ..FxState::new() };
            json!({
                "at": Value::Object(fx_el(&FxState::at(&t.state))),
                "moved": places.iter().map(|p| {
                    let st = base.moved(5, p.as_ref());
                    json!([st.proper.iter().collect::<Vec<_>>(), st.life(5), st.life(6)])
                }).collect::<Vec<_>>(),
                "normalsUsed": ([0, 1, 2]).map(|s| normals.normals_used(s)),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---------------------------------------------------------------------------------------------------------------
// fx-moves
// ---------------------------------------------------------------------------------------------------------------

/// Answers from the walk's record, in order; told decisions and every decision put, noted.
struct Replay {
    answers: Vec<Vec<i32>>,
    next: usize,
    seen: Vec<Value>,
}

impl Chooser for Replay {
    fn choose(&mut self, d: &Decision) -> Vec<i32> {
        let a = self.answers.get(self.next).cloned().unwrap_or_else(|| fx_engine::CANCEL.to_vec());
        self.next += 1;
        self.seen.push(json!({ "d": decision_el(d), "put": a }));
        a
    }

    fn told(&mut self, d: &Decision, answer: &[i32]) {
        self.seen.push(json!({ "d": decision_el(d), "told": answer }));
    }
}

fn side_in(v: &Value) -> Side {
    let pos = |w: &str| *CardPosition::ENTRIES.iter().find(|p| p.serial_name() == w).expect("a position");
    let kind = |w: &str| *ZoneKind::ENTRIES.iter().find(|k| k.serial_name() == w).expect("a zone");
    Side {
        hand: ints(v, "hand"),
        gy: ints(v, "gy"),
        banished: ints(v, "banished"),
        deck: ints(v, "deck"),
        extra: ints(v, "extra"),
        field: list(v, "field")
            .iter()
            .map(|f| {
                let f = f.as_array().expect("a slot");
                Slot {
                    code: num(&f[0]),
                    index: num(&f[1]),
                    pos: pos(f[2].as_str().expect("a position")),
                    kind: kind(f[3].as_str().expect("a zone")),
                }
            })
            .collect(),
    }
}

/// `ParityEffects.Laid.make`: the reference table the spec names, as `fx-moves`' input and the engine trace's walks off
/// the full table hold it (`cargo xtask trace-gate`).
#[must_use]
pub fn laid(spec: &Value) -> (DuelGame, FxTable) {
    if let Some(seed) = spec.get("full") {
        return fx_ref::full(seed.as_i64().expect("a seed"));
    }
    let facts = fx_ref::facts();
    let variants = scripts(spec, "book");
    let book = book_of(&facts, &variants);
    fx_ref::game(&layout_in(spec), &book, &facts, field(spec, "seed").as_i64().expect("a seed"))
}

/// A spec's layout: its two sides, the turn, the seat whose turn it is, and the phase.
fn layout_in(spec: &Value) -> Layout {
    let phase = *DuelPhase::ENTRIES.iter().find(|p| p.serial_name() == text(spec, "phase")).expect("a phase");
    Layout {
        you: side_in(field(spec, "you")),
        them: side_in(field(spec, "them")),
        turn: int(spec, "turn"),
        active: int(spec, "active"),
        phase,
    }
}

fn play_el(p: &FxPlay) -> Value {
    match p {
        FxPlay::Done(d) => json!({ "a": d.actions.iter().map(action_el).collect::<Vec<_>>() }),
        FxPlay::Refused(why) => json!({ "r": why }),
        FxPlay::Cancelled => json!("c"),
    }
}

/// `fx-moves`: along a walk, every legal move listed and made with the first answers, then the walk's own move
/// played with the walk's answers: its decisions, actions, tags, events, and the table and state after.
#[allow(clippy::many_single_char_names)] // The exporter's names: the table, the play, the move.
fn fx_moves_whole(input: &Value) -> Value {
    let spec = field(input, "table");
    let (mut game, mut t) = laid(spec);
    let (_, fresh) = laid(spec);
    let mut was = object(written(&*t.state));
    let mut fx_was = fx_el(&t.fx);
    let mut walk = Vec::new();
    for step in list(input, "steps") {
        let seat = fx_engine::next(&t);
        let all = fx_engine::moves(&t, seat);
        if all.is_empty() {
            break;
        }
        let k = usize::try_from(int(step, "pick")).expect("a pick");
        let listed: Vec<Value> =
            all.iter().map(|m| json!([move_el(m), play_el(&fx_engine::play(&t, seat, m, &mut First))])).collect();
        let answers =
            list(step, "answers").iter().map(|a| a.as_array().expect("an answer").iter().map(num).collect()).collect();
        let mut replay = Replay { answers, next: 0, seen: Vec::new() };
        let Some(m) = all.get(k) else {
            walk.push(json!({ "seat": seat, "moves": listed, "pick": "out of the list" }));
            break;
        };
        let p = fx_engine::play(&t, seat, m, &mut replay);
        let mut out = Map::new();
        out.insert("seat".to_string(), json!(seat));
        out.insert("moves".to_string(), Value::Array(listed));
        out.insert("decisions".to_string(), Value::Array(replay.seen));
        let mut ended = false;
        match &p {
            FxPlay::Done(d) => {
                out.insert("tags".to_string(), json!(d.tags.iter().map(tag_el).collect::<Vec<_>>()));
                out.insert("events".to_string(), json!(d.events.iter().map(event_el).collect::<Vec<_>>()));
                let now = object(written(&*d.state));
                let fx_now = fx_el(&d.fx);
                out.insert("table".to_string(), Value::Object(diff(&was, &now)));
                out.insert("fx".to_string(), Value::Object(diff(&fx_was, &fx_now)));
                was = now;
                fx_was = fx_now;
                let tags: Vec<Option<FxTag>> = d.tags.iter().cloned().map(Some).collect();
                let acted = game.act(&d.actions, Some(seat), 0, false, None, &tags).expect("the walk's commit");
                assert!(acted.problem.is_none(), "the walk's commit was refused: {:?}", acted.problem);
                game = acted.game;
                t = FxTable { state: d.state.clone(), fx: Rc::new(d.fx.clone()), ..t };
                ended = d.state.phase == DuelPhase::End;
            }
            FxPlay::Refused(why) => {
                out.insert("refused".to_string(), json!(why));
            }
            FxPlay::Cancelled => {
                out.insert("cancelled".to_string(), json!(true));
            }
        }
        walk.push(Value::Object(out));
        if ended {
            break;
        }
    }
    let folded = fx_fold::fold(&game.header, game.played(), &t.book, &t.facts, &game.state);
    json!({
        "start": hex_text(&kotlinx::encode(&*fresh.state, &DuelCodec::JSON).expect("writes")),
        "fx": Value::Object(fx_el(&fresh.fx)),
        "walk": walk,
        "folded": fx_el(&folded) == fx_el(&t.fx),
    })
}
