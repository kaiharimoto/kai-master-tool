//! What Ai reads and may do at a duel (R6.6b): the table in words, the moves on offer, the names that may not be said,
//! the watches, combos recorded and redacted, and a table that asks the other seat. The shapes are `ParityDuelAi.kt`'s,
//! the tables `ParityTables.kt`'s. A log has a twin as a table has one: the cards a seat never saw dealt otherwise.

use std::rc::Rc;

use neue_core::ai::playbook::playbook_search::Position;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::Thrown;
use neue_core::duel::action::{DuelAction, Place};
use neue_core::duel::ai::brief::{self, Told};
use neue_core::duel::ai::combo_recorder::{self, Reader};
use neue_core::duel::ai::combos::{self, Combo, ComboRun, Playing};
use neue_core::duel::ai::cue::{self, Standing};
use neue_core::duel::ai::duel_moves::{self, Asked, Group};
use neue_core::duel::ai::duel_triggers::{self as triggers, Happening, Trigger, Watch};
use neue_core::duel::ai::{ai_table, duel_guide, duel_position, secrets};
use neue_core::duel::effects::card_script::FxTag;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_scribe::FactsCatalog;
use neue_core::duel::house_rulings::{self, HouseRuling, HouseRulingBook};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::net::duel_host::{self, How};
use neue_core::duel::net::duel_wire::{self, Line};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::shortcuts::Shortcuts;
use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::tally::DuelTally;
use neue_core::duel::text::Eyes;
use neue_core::duel::verbs::{DuelCatalog, DuelVerb};
use serde_json::{Map, Value, json};

use crate::duel::{field, int, read, record_text, sha, text, text_of};
use crate::duel_tables::{Cards, actions, actions_in, at_table, or, screaming, words};

fn maybe(v: &Value, key: &str) -> Option<i32> {
    v.get(key).and_then(Value::as_i64).map(|n| i32::try_from(n).expect("an Int"))
}

fn size(v: &Value, key: &str) -> usize {
    usize::try_from(int(v, key)).expect("not below 0")
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().expect("a list")
}

fn game(record: &str) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(record).expect("a record")).expect("a duel")
}

/// What is asked of a log: the ask's op, its seat, the game and the line.
type AskedOf<'a> = &'a dyn Fn(&Value, i32, &DuelGame, &Value, &dyn DuelCatalog) -> Result<Value, Thrown>;

/// `ParityDuelAi.atLog`: every ask of a log, and what its twin answers otherwise.
fn at_log(input: &Value, answer: AskedOf<'_>) -> Value {
    let g = game(text(input, "record"));
    let cards = Cards::of(input);
    let mut out = Vec::new();
    for ask in list(input, "asks") {
        let seat = int(ask, "seat");
        let lines = list(ask, "lines");
        let answers: Vec<Value> = lines.iter().map(|l| or(answer(ask, seat, &g, l, &cards))).collect();
        let mut said = Map::new();
        if let Some(twins) = input.get("twins") {
            let other = game(text(twins, &seat.to_string()));
            let mut differ = Map::new();
            for (i, l) in lines.iter().enumerate() {
                let otherwise = or(answer(ask, seat, &other, l, &cards));
                if otherwise != answers[i] {
                    differ.insert(i.to_string(), otherwise);
                }
            }
            said.insert("twin".to_string(), Value::Object(differ));
        }
        said.insert("answers".to_string(), Value::Array(answers));
        out.push(Value::Object(said));
    }
    Value::Array(out)
}

fn lines_json(list: &[Line]) -> Value {
    let shown = |l: &Line| {
        let seat = l.seat.map_or_else(|| "null".to_string(), |s| s.to_string());
        format!("{} {seat} {} {} {} {}", l.i, l.chat, l.turn, l.at, l.text)
    };
    json!(list.iter().map(shown).collect::<Vec<_>>())
}

// ---- duel-brief -----------------------------------------------------------------------------------------------------

fn book() -> HouseRulingBook {
    let ruling = |id: &str, text: &str, about: Option<(i32, &str)>| HouseRuling {
        id: id.to_string(),
        text: text.to_string(),
        code: about.map(|(code, _)| code),
        card: about.map(|(_, name)| name.to_string()).filter(|n| !n.is_empty()),
        at: 0,
    };
    HouseRulingBook {
        rulings: vec![
            ruling("a", "Draw for the turn in the Draw Phase.", None),
            ruling("b", "It misses its timing here.", Some((900_000_302, "Dusk Mage"))),
            ruling("c", "Never answered.", Some((900_000_314, "Blades of Baffling Light"))),
            ruling("d", "A made-up ruling with no name.", Some((900_000_301, ""))),
        ],
    }
}

fn told(
    s: &DuelState,
    g: Option<&DuelGame>,
    l: &Value,
    catalog: &dyn DuelCatalog,
    secret: i64,
) -> Result<Value, Thrown> {
    let viewer = maybe(l, "viewer");
    let rulings = book();
    let tally = g.map(|g| DuelTally::of(g, catalog, viewer)).transpose()?;
    let history = match g {
        Some(g) => brief::turn_lines(g, viewer, catalog, size(l, "cap"))?,
        None => Vec::new(),
    };
    let with = Told {
        seat: maybe(l, "seat"),
        tally: tally.as_ref(),
        rulings: l.get("rulings").map(|_| &rulings),
        history: &history,
    };
    Ok(json!(brief::describe(s, viewer, catalog, secret, &with)?))
}

fn position(p: &Position) -> Value {
    json!({ "hand": p.hand, "mine": p.mine, "theirs": p.theirs, "first": p.first, "against": p.against })
}

fn cues() -> Value {
    let mut out = Vec::new();
    for flags in 0..16 {
        for top_seat in [None, Some(0), Some(1)] {
            for ai_seat in [0, 1] {
                out.push(screaming(&cue::primary(Standing {
                    waiting: flags & 1 != 0,
                    running: flags & 2 != 0,
                    responding: flags & 4 != 0,
                    top_seat,
                    ai_seat,
                    solo: flags & 8 != 0,
                })));
            }
        }
    }
    json!(out)
}

fn budgets(input: &Value) -> (usize, usize) {
    let of = |i: usize| usize::try_from(list(input, "budgets")[i].as_u64().expect("a budget")).expect("a size");
    (of(0), of(1))
}

/// The numbers and words other code reads by name.
fn constants() -> Value {
    json!([
        [duel_guide::GUIDE_BUDGET, duel_guide::ENTRY_CAP, duel_guide::COMBO_BUDGET, duel_guide::COMBO_CAP],
        [duel_moves::CAP, brief::TURN_LINES],
        [triggers::BY_OPPONENT, triggers::BY_SELF, triggers::BY_ANY, triggers::UNTIL_DUEL, triggers::UNTIL_TURN],
        [duel_wire::OFF, duel_wire::ACTIVATIONS, duel_wire::SUMMONS, duel_wire::ALWAYS, duel_wire::FULL],
        [Provenance::PERSON, Provenance::AI, Provenance::GUEST, Provenance::TABLE],
        ai_table::TABLE_TOOLS,
        ai_table::COMBO_ON_TABLE,
        [house_rulings::PATH],
    ])
}

/// `duel-brief`.
pub fn duel_brief(input: &Value) -> Value {
    match text(input, "op") {
        "table" => at_table(input, &|ask, s, eyes, l| {
            if text(ask, "op") == "brief" {
                return told(s, None, l, eyes.catalog, eyes.secret);
            }
            let against = l.get("against").and_then(Value::as_str);
            Ok(position(&duel_position::of(s, eyes.seat, maybe(l, "viewer"), eyes.catalog, against)))
        }),
        "log" => at_log(input, &|ask, seat, g, l, cards| match text(ask, "op") {
            "since" => Ok(lines_json(&brief::since(g, size(l, "from"), int(l, "ai"), Some(seat), cards)?)),
            "own" => {
                Ok(json!(g.entries.iter().map(|e| i32::from(brief::ais_own(e, int(l, "ai")))).collect::<Vec<_>>()))
            }
            _ => told(&g.state, Some(g), l, cards, g.header.seed),
        }),
        "cue" => cues(),
        "constants" => constants(),
        "refusal" => {
            let mut out = Vec::new();
            for tool in words(input, "tools") {
                for action in [None, Some("record"), Some("run"), Some("list")] {
                    out.extend([true, false].map(|net| ai_table::refusal(&tool, action, net)));
                }
            }
            json!(out)
        }
        "guide" => {
            let combos: Vec<Combo> = list(input, "combos").iter().map(read).collect();
            let (guide, theirs) = (text(input, "guide"), field(input, "theirs") == &json!(true));
            let (budget, combo) = budgets(input);
            json!({
                "block": duel_guide::block(text(input, "deck"), guide, &combos, theirs, budget, combo),
                "entries": duel_guide::entries(guide),
            })
        }
        _ => {
            let caps: Vec<usize> = list(input, "caps")
                .iter()
                .map(|c| usize::try_from(c.as_u64().expect("a length")).expect("a size"))
                .collect();
            let cut = |t: &String| caps.iter().map(|c| duel_guide::cut(t, *c)).collect::<Vec<_>>();
            json!(words(input, "texts").iter().flat_map(cut).collect::<Vec<_>>())
        }
    }
}

// ---- duel-moves -----------------------------------------------------------------------------------------------------

fn groups(list: &[Group]) -> Value {
    let one = |g: &Group| {
        let mut out = Map::new();
        out.insert("title".to_string(), json!(g.title));
        if let Some(card) = g.card {
            out.insert("card".to_string(), json!(card));
        }
        let moves: Vec<String> = g.moves.iter().map(|m| format!("{} | {}", m.line, m.what)).collect();
        out.insert("moves".to_string(), json!(moves));
        Value::Object(out)
    };
    Value::Array(list.iter().map(one).collect())
}

/// `ParityDuelAi.lawful`: a made-up table's law.
fn lawful(list: &[DuelAction]) -> bool {
    !list.iter().any(|a| match a {
        DuelAction::Phase(_) => true,
        DuelAction::Move(m) => matches!(&m.to, Place::Pile(p) if p.kind == PileKind::Gy),
        _ => false,
    })
}

fn menu(s: &Rc<DuelState>, eyes: Eyes<'_>, l: &Value) -> Result<Value, Thrown> {
    let law = |a: &[DuelAction]| Ok(lawful(a));
    let ask = Asked { only: maybe(l, "only"), shortcuts: None, allow: l.get("law").map(|_| &law as _) };
    let all = duel_moves::menu(s, eyes.seat, eyes.catalog, eyes.secret, ask)?;
    Ok(if l.get("cap").is_some() { json!(duel_moves::words(&all, size(l, "cap"))) } else { groups(&all) })
}

/// `duel-moves`.
pub fn duel_menu(input: &Value) -> Value {
    match text(input, "op") {
        "table" => at_table(input, &|_, s, eyes, l| menu(s, eyes, l)),
        "written" => {
            let facts = fx_ref::facts();
            let written = Shortcuts::new(fx_ref::book(&facts), facts.clone());
            let games: Vec<DuelGame> = words(input, "records").iter().map(|r| game(r)).collect();
            let mut out = Vec::new();
            for networked in [false, true] {
                for g in &games {
                    let mut sc = written.at(g);
                    sc.networked = networked;
                    let ask = Asked { shortcuts: Some(&sc), ..Asked::default() };
                    let all = duel_moves::menu(&g.state, int(input, "seat"), &FactsCatalog(&facts), 3, ask);
                    out.push(or(all.map(|a| groups(&a))));
                }
            }
            Value::Array(out)
        }
        _ => json!(DuelVerb::ENTRIES.iter().map(|v| duel_moves::word(*v)).collect::<Vec<_>>()),
    }
}

// ---- duel-secrets ---------------------------------------------------------------------------------------------------

/// `duel-secrets`.
pub fn duel_secrets(input: &Value) -> Value {
    match text(input, "op") {
        "table" => at_table(input, &|ask, s, eyes, l| {
            let (other, ai) = (eyes.seat, 1 - eyes.seat);
            Ok(match text(ask, "op") {
                "names" => json!(secrets::names(s, other, int(l, "ai"), eyes.catalog)),
                "redact" => {
                    let said = l.as_str().expect("words");
                    let r = secrets::redact(said, s, other, ai, eyes.catalog);
                    let kept = secrets::redactor(s, other, ai, eyes.catalog);
                    assert!([kept.redact(said), kept.redact(said)].iter().all(|x| *x == r), "kept otherwise");
                    if r.changed() { json!({ "text": r.text, "hidden": r.hidden }) } else { json!({ "text": r.text }) }
                }
                _ => {
                    let options: Vec<String> =
                        l.as_array().expect("options").iter().map(|o| o.as_str().expect("one").to_string()).collect();
                    let o = secrets::options(&options, s, other, ai, eyes.catalog);
                    let all = o.shown.join("; ");
                    let answers = [&all, &o.shown[0], "something else", "Set a card (2); no", ""];
                    json!({
                        "shown": o.shown,
                        "stood": o.stood_for.iter().map(|(k, v)| format!("{k} = {v}")).collect::<Vec<_>>(),
                        "answers": answers.map(|a| secrets::answer(a, &o)),
                    })
                }
            })
        }),
        "head" => json!(words(input, "names").iter().map(|n| secrets::head(n)).collect::<Vec<_>>()),
        "short" => json!(secrets::short_names(&words(input, "secret"), &words(input, "seen"), &words(input, "every"))),
        "common" => json!(secrets::COMMON),
        "over" => json!(secrets::over(&words(input, "names"), &words(input, "seen"))),
        "arriving" => {
            let redactor = secrets::Redactor::new(words(input, "names"), words(input, "over"));
            let text: Vec<char> = text(input, "text").chars().collect();
            let so_far = |n: usize| redactor.arriving(&text[..n].iter().collect::<String>());
            json!((0..=text.len()).map(so_far).collect::<Vec<_>>())
        }
        _ => {
            let r = secrets::Redactor::new(words(input, "names"), words(input, "over")).once(text(input, "text"));
            json!({ "text": r.text, "hidden": r.hidden })
        }
    }
}

// ---- duel-triggers --------------------------------------------------------------------------------------------------

fn watches(input: &Value, key: &str) -> Vec<Watch> {
    list(input, key).iter().map(read).collect()
}

fn happening(h: &Happening) -> String {
    let or_null = |v: Option<String>| v.unwrap_or_else(|| "null".to_string());
    let (uid, name) = (or_null(h.uid.map(|u| u.to_string())), or_null(h.name.clone()));
    format!("{} {} {uid} {name} {} | {}", h.kind.key(), h.seat, h.phase.serial_name(), h.words)
}

fn happened(ask: &Value, seat: i32, g: &DuelGame, l: &Value, cards: &dyn DuelCatalog) -> Result<Value, Thrown> {
    let from = &g.played()[g.floor..];
    let all = triggers::happenings(&g.state_at(g.floor)?, from, cards, seat, maybe(l, "actor"))?;
    let n = triggers::summons_this_turn(g, cards)?;
    let count = |seat: i32| usize::try_from(seat).ok().and_then(|i| n.get(i)).copied().unwrap_or(0);
    let hits = triggers::hits(&watches(ask, "watches"), &all, seat, &count);
    Ok(json!({
        "all": all.iter().map(happening).collect::<Vec<_>>(),
        "hits": hits.iter().map(|h| format!("{}: {}", h.watch.id, happening(&h.happening))).collect::<Vec<_>>(),
        "summons": n,
    }))
}

/// `duel-triggers`.
pub fn duel_triggers(input: &Value) -> Value {
    match text(input, "op") {
        "kinds" => {
            json!(words(input, "kinds").iter().map(|k| Trigger::of(k).map(Trigger::key)).collect::<Vec<_>>())
        }
        "phases" => {
            let one = |p: &String| triggers::phase_of(p).map(DuelPhase::serial_name);
            json!(words(input, "phases").iter().map(one).collect::<Vec<_>>())
        }
        "make" => {
            let made = |w: &Watch| triggers::make(w).map_or_else(|why| format!("no: {why}"), |w| text_of(&w));
            json!(watches(input, "asked").iter().map(made).collect::<Vec<_>>())
        }
        "alive" => {
            let all = watches(input, "watches");
            let at = |w: &Watch| all.iter().position(|x| x == w);
            let one = |turn| triggers::alive(&all, turn).iter().map(at).collect::<Vec<_>>();
            json!((0..=4).map(one).collect::<Vec<_>>())
        }
        "say" => {
            let all = watches(input, "watches");
            json!({
                "each": all.iter().map(triggers::describe).collect::<Vec<_>>(),
                "kinds": triggers::kinds_words(&all),
                "some": triggers::kinds_words(&all[3..5]),
                "known": triggers::known(),
            })
        }
        _ => at_log(input, &happened),
    }
}

// ---- duel-combos ----------------------------------------------------------------------------------------------------

fn recorded(ask: &Value, seat: i32, g: &DuelGame, l: &Value, catalog: &dyn DuelCatalog) -> Result<Value, Thrown> {
    let (from, to) = (size(l, "from"), size(l, "to"));
    let start = g.state_at(from)?;
    let span = &g.entries[from..to];
    let seat = (text(ask, "op") == "record").then_some(seat);
    let steps = combo_recorder::steps(&start, span, Reader { catalog, seat, secret: 5 })?;
    Ok(json!({ "steps": steps, "needs": combo_recorder::needs(&start, seat.unwrap_or(0), span, catalog)? }))
}

fn steps_json(run: &ComboRun) -> Value {
    json!(run.steps.iter().map(|(t, a)| json!({ "text": t, "do": actions(a) })).collect::<Vec<_>>())
}

/// `duel-combos`.
pub fn duel_combos(input: &Value) -> Value {
    if text(input, "op") == "log" {
        return at_log(input, &recorded);
    }
    at_table(input, &|ask, s, eyes, l| {
        if text(ask, "op") == "said" {
            let steps = actions_in(l).into_iter().map(|a| ("Fluffbit".to_string(), vec![a])).collect();
            let run = ComboRun { steps, ..ComboRun::default() };
            return Ok(steps_json(&combos::redacted(s, eyes.seat, &run, eyes.catalog)?));
        }
        let steps: Vec<String> =
            l.as_array().expect("steps").iter().map(|x| x.as_str().expect("a step").to_string()).collect();
        let playing = Playing { catalog: eyes.catalog, secret: eyes.secret, shortcuts: None, guess: None, over: false };
        let run = combos::plan(s, eyes.seat, &steps, playing)?;
        let shown = combos::redacted(s, eyes.seat, &run, eyes.catalog)?;
        Ok(json!({ "ok": run.ok(), "steps": steps_json(&shown), "reach": combos::reach(s, eyes.seat, &run)? }))
    })
}

// ---- duel-table -----------------------------------------------------------------------------------------------------

fn hosted(g: &mut DuelGame, k: i64, step: &Value, cards: &dyn DuelCatalog) -> Result<Value, Thrown> {
    let from = g.cursor;
    let by: Option<Provenance> = step.get("by").map(read);
    let fx: Vec<Option<FxTag>> = step
        .get("fx")
        .and_then(Value::as_array)
        .map_or_else(Vec::new, |fx| fx.iter().map(|f| (!f.is_null()).then(|| read(f))).collect());
    let windows = list(step, "windows");
    let flag = |key: &str| step.get(key) == Some(&json!(true));
    let how = How {
        windows: [windows[0].as_str(), windows[1].as_str()],
        force: flag("force"),
        at: 50 + k,
        by: by.as_ref(),
        fx: &fx,
        engine: flag("engine"),
    };
    let r = duel_host::act(g, int(step, "seat"), &actions_in(field(step, "do")), &how)?;
    *g = r.game;
    let window = g.state.window.as_ref().map(|w| format!("{} {} {} {}", w.opener, w.responder, w.entry, w.what));
    let mut lines = Vec::new();
    for viewer in [None, Some(0), Some(1)] {
        lines.push(lines_json(&duel_host::lines(g, from, viewer, cards)?));
    }
    Ok(json!({ "problem": r.problem, "window": window, "lines": lines }))
}

/// `duel-table`.
pub fn duel_table(input: &Value) -> Value {
    match text(input, "op") {
        "windows" => {
            let moves: Vec<Vec<DuelAction>> = list(input, "moves").iter().map(actions_in).collect();
            let one = |s: &String| moves.iter().map(|m| i32::from(duel_wire::opens(m, s))).collect::<Vec<_>>();
            json!(words(input, "settings").iter().map(one).collect::<Vec<_>>())
        }
        "host" => {
            let mut g = game(text(input, "record"));
            let cards = Cards::of(input);
            let answers: Vec<Value> =
                (0..).zip(list(input, "steps")).map(|(k, step)| or(hosted(&mut g, k, step, &cards))).collect();
            json!({ "answers": answers, "record": sha(&record_text(&g)) })
        }
        _ => {
            let b = HouseRulingBook::decode(text(input, "text"));
            let mage = 900_000_302;
            let added =
                HouseRuling { id: "z".to_string(), text: "added".to_string(), code: Some(mage), card: None, at: 0 };
            let more = b.add(added).remove("a");
            let ids = |list: Vec<&HouseRuling>| list.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
            json!({
                "again": b.encode(),
                "changed": more.encode(),
                "about": ids(b.about(&[mage, 7])),
                "code": ids(more.for_code(mage)),
            })
        }
    }
}
