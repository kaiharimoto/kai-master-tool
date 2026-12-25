//! The duel's words, the box's half (R7.3a): a line completed, the Spotlight, what is said aloud, and whole duels typed.
//! The shapes are `ParityDuelText.kt`'s.

use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::duel::Thrown;
use neue_core::duel::battle::BattleOutcome;
use neue_core::duel::effects::script_book::ScriptBook;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::state::{Attack, DuelState};
use neue_core::duel::text::command::{self, Parsed};
use neue_core::duel::text::complete::{self, Suggestion};
use neue_core::duel::text::hand_words;
use neue_core::duel::text::preview::preview;
use neue_core::duel::text::spotlight::{self, Mode, Row, State, View};
use neue_core::duel::text::{Eyes, words as log};
use neue_core::duel::voice::duel_speech::{self, Spoken};
use serde_json::{Map, Value, json};

use crate::duel::{field, read, text, written};
use crate::duel_tables::{Cards, actions_in, at_table, or, screaming, typed, words};
use crate::duel_words::{held, parsed, preview_json, query_json, why};

fn int(v: &Value) -> i32 {
    i32::try_from(v.as_i64().expect("a number")).expect("an Int")
}

// ---- duel-complete --------------------------------------------------------------------------------------------------

const COMPLETIONS: [complete::Kind; 7] = {
    use complete::Kind::{Card, Cue, History, Phase, Query, Verb, Zone};
    [History, Verb, Card, Zone, Phase, Cue, Query]
};

fn completed(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, line: &Value) -> Result<Value, Thrown> {
    if text(ask, "op") == "reach" {
        return Ok(json!(complete::reach(s, eyes)?));
    }
    let (typed, cursor) = typed(line);
    let history = words(ask, "history");
    let all = complete::suggest(typed, cursor, s, eyes, &history, 60)?;
    let mut cuts = Vec::new();
    for most in [8, 2] {
        let cut = complete::suggest(typed, cursor, s, eyes, &history, most)?;
        assert!(all.starts_with(&cut), "{typed:?} cut to {most} is no cut of the whole list");
        cuts.push(cut.len());
    }
    let shown: Vec<String> =
        all.iter().map(|x| format!("{} {} {} | {}", screaming(&x.kind), x.from, x.insert, x.label)).collect();
    Ok(json!([shown, cuts, [complete::suggest(typed, cursor, s, eyes, &[], 8)?.len()]]))
}

/// `duel-complete`: what a line may go on with, and a suggestion taken.
pub fn duel_complete(input: &Value) -> Value {
    if text(input, "op") != "apply" {
        return at_table(input, &completed);
    }
    let taken: Vec<Suggestion> = field(input, "taken")
        .as_array()
        .expect("taken")
        .iter()
        .map(|t| {
            let kind = COMPLETIONS.iter().find(|k| screaming(*k) == t[2].as_str().expect("a kind")).expect("a kind");
            let word = |i: usize| t[i].as_str().expect("words").to_string();
            // Kotlin's place may be below 0 and is held at 0 where it is used: the port's is a count.
            let from = usize::try_from(int(&t[3])).unwrap_or(0);
            Suggestion { insert: word(0), label: word(1), kind: *kind, from }
        })
        .collect();
    let taking = |l: &Value| -> Value {
        let (line, cursor) = typed(l);
        taken.iter().map(|x| complete::apply(line, cursor, x)).map(|(next, at)| json!(format!("{at} {next}"))).collect()
    };
    field(input, "lines").as_array().expect("lines").iter().map(taking).collect()
}

// ---- duel-spotlight -------------------------------------------------------------------------------------------------

fn row_json(r: &Row) -> Value {
    let mut out = Map::new();
    let mut put = |key: &str, v: Value| out.insert(key.to_string(), v);
    put("kind", json!(screaming(&r.kind)));
    put("words", why(&r.words));
    if let Some(c) = &r.consequence {
        put("consequence", why(c));
    }
    if !r.coords.is_empty() {
        put("coords", json!(r.coords));
    }
    put("line", json!(r.line));
    if usize::try_from(r.cursor).ok() != Some(r.line.encode_utf16().count()) {
        put("cursor", json!(r.cursor));
    }
    if let Some(uid) = r.uid {
        put("uid", json!(uid));
    }
    if let Some(n) = r.number {
        put("number", json!(n));
    }
    if !r.makes {
        put("makes", json!(false));
    }
    Value::Object(out)
}

fn view_json(v: &View) -> Value {
    let mut out = Map::new();
    let mut put = |key: &str, v: Value| out.insert(key.to_string(), v);
    put("label", json!(v.label));
    put("rows", v.rows.iter().map(row_json).collect());
    if let Some(a) = &v.answer {
        put("answer", why(a));
    }
    if let Some(p) = &v.problem {
        put("problem", why(p));
    }
    put("preview", json!(v.preview.as_ref().map(|p| p.ok)));
    if !v.recent.is_empty() {
        put("recent", json!(v.recent));
    }
    if !v.tries.is_empty() {
        put("tries", v.tries.iter().map(row_json).collect());
    }
    put("counts", json!([v.fixes().len(), v.choosable().len(), i32::from(v.asks())]));
    Value::Object(out)
}

/// `battleJson`, read back: who was hurt, by how much, what died, and the attack it was.
fn battle(v: &Value) -> BattleOutcome {
    let ints = |v: &Value| v.as_array().expect("a list").iter().map(int).collect::<Vec<i32>>();
    let attack = ints(&v[3]);
    BattleOutcome {
        attack: Attack { seat: attack[0], attacker: attack[1], target: Some(attack[2]).filter(|t| *t != 0) },
        damaged: (!v[0].is_null()).then(|| int(&v[0])),
        damage: int(&v[1]),
        destroyed: ints(&v[2]),
    }
}

fn spotlit(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, line: &Value) -> Result<Value, Thrown> {
    match text(ask, "op") {
        "view" => {
            let (typed, cursor) = typed(line);
            let history = words(ask, "history");
            let battle = ask.get("battle").map(battle);
            let shown = spotlight::view(typed, cursor, s, eyes, &history, spotlight::MOST, battle.as_ref())?;
            let mut sizes = Vec::new();
            for most in [1, 9] {
                sizes.push(spotlight::view(typed, cursor, s, eyes, &[], most, None)?.rows.len());
            }
            Ok(json!([view_json(&shown), sizes]))
        }
        "moves" => {
            let list = actions_in(line);
            Ok(json!([
                spotlight::coords(&list, s, eyes),
                or(spotlight::consequence(&list, s, eyes).map(|c| json!(c))),
                spotlight::sentence(&list, "=", s, eyes),
            ]))
        }
        "asks" => {
            let line = line.as_str().expect("a line");
            let shown = preview(line, s, Eyes { secret: 0, ..eyes })?;
            Ok(json!([spotlight::asks(line, None), spotlight::asks(line, Some(&shown.parsed))]))
        }
        "battle" => {
            let o = battle(line);
            let mut out = Vec::new();
            for seat in [0, 1] {
                let eyes = Eyes { seat, ..eyes };
                let rows: Value = spotlight::tries(s, eyes, 3, Some(&o))?.iter().map(row_json).collect();
                let mut sizes = Vec::new();
                for most in [0, 1, 9] {
                    sizes.push(spotlight::tries(s, eyes, most, Some(&o))?.len());
                }
                out.push(json!([spotlight::battle_line(s, &o, eyes), rows, sizes]));
            }
            Ok(json!(out))
        }
        other => panic!("no op {other:?}"),
    }
}

fn state_json(s: &State) -> Value {
    json!([s.text, s.cursor, s.chosen, screaming(&s.mode), s.heard, s.answer, s.history_at, s.problem, s.shown_at])
}

fn state(v: &Value) -> State {
    let words = |i: usize| v[i].as_str().map(str::to_string);
    let number = |i: usize| (!v[i].is_null()).then(|| int(&v[i]));
    let mode = [Mode::Typing, Mode::Listening, Mode::Heard, Mode::Answer]
        .into_iter()
        .find(|m| screaming(m) == v[3].as_str().expect("a mode"))
        .expect("a mode");
    State {
        text: words(0).expect("a line"),
        cursor: int(&v[1]),
        chosen: int(&v[2]),
        mode,
        heard: words(4),
        answer: words(5),
        history_at: number(6),
        problem: words(7),
        shown_at: number(8),
    }
}

fn boxes(input: &Value) -> Value {
    let history = words(input, "history");
    let steps = words(input, "steps");
    let starts: Vec<State> = field(input, "starts").as_array().expect("starts").iter().map(state).collect();
    let walked = |past: &[String]| -> Value {
        starts
            .iter()
            .map(|start| {
                let mut s = start.clone();
                steps
                    .iter()
                    .map(|step| {
                        let mut parts = step.splitn(3, ' ');
                        let what = parts.next().expect("a step");
                        let n = parts.next().and_then(|n| n.parse().ok()).expect("a number");
                        s = match what {
                            "up" => spotlight::up(&s, n, past),
                            "down" => spotlight::down(&s, n, past),
                            _ => s.typed(parts.next().expect("a line"), n),
                        };
                        state_json(&s)
                    })
                    .collect::<Value>()
            })
            .collect()
    };
    let mut kept: Vec<String> = Vec::new();
    let mut sizes = Vec::new();
    for line in words(input, "lines") {
        kept = spotlight::remember(&kept, &line);
        sizes.push(json!([kept.len()]));
    }
    sizes.push(json!(kept));
    let recents: Vec<_> = [0, 1, 3, 99].iter().map(|most| spotlight::recent(&history, *most)).collect();
    let fresh: Value = ["", "s h1", " "].iter().map(|t| state_json(&State::new(t))).collect();
    let modes = [Mode::Typing, Mode::Listening, Mode::Heard, Mode::Answer];
    let reopened: Value =
        starts.iter().map(|s| modes.iter().map(|m| state_json(&s.clone().reopened(*m))).collect::<Value>()).collect();
    let mut hand: Vec<String> = Vec::new();
    for touch in [true, false] {
        hand.push(hand_words::read(touch).into());
        hand.extend([hand_words::roll(touch, None), hand_words::roll(touch, Some("Shift R"))]);
    }
    hand.extend([0, 1, 2, 21].map(hand_words::steps));
    json!({
        "walked": walked(&history),
        "with no history": walked(&[]),
        "kept": sizes,
        "recent": recents,
        "recent of three": spotlight::recent(&kept, 3),
        "words": [spotlight::DO, spotlight::ASK],
        "sizes": [spotlight::MOST, spotlight::HISTORY],
        "fresh": fresh,
        "reopened": reopened,
        "a hand's words": hand,
    })
}

/// `duel-spotlight`: the box over the table, its rows, and the keys that walk it.
pub fn duel_spotlight(input: &Value) -> Value {
    match text(input, "op") {
        "box" => boxes(input),
        "digits" => field(input, "lines")
            .as_array()
            .expect("lines")
            .iter()
            .map(|l| {
                let (line, cursor) = typed(l);
                let picks = (0..4).flat_map(|fixes| (0..5).map(move |digit| (digit, fixes)));
                json!(
                    picks
                        .map(|(digit, fixes)| if spotlight::digit_picks(line, cursor, digit, fixes) {
                            '1'
                        } else {
                            '0'
                        })
                        .collect::<String>()
                )
            })
            .collect(),
        _ => at_table(input, &spotlit),
    }
}

// ---- duel-speech ----------------------------------------------------------------------------------------------------

fn spoken_json(p: &Spoken) -> Value {
    match p {
        Spoken::Command(line) => json!(format!("does {line}")),
        Spoken::Confirm => json!("confirms"),
        Spoken::Cancel => json!("cancels"),
        Spoken::Undo => json!("undoes"),
        Spoken::Cue(cue) => json!(format!("cues {}", screaming(cue))),
        Spoken::Query(q) => {
            let mut out = query_json(q);
            out.insert("kind".to_string(), json!(screaming(&q.kind)));
            Value::Object(out)
        }
        Spoken::ToAi(said) => json!(format!("tells Ai {said}")),
        Spoken::Unknown(said) => json!(format!("is unknown {said}")),
    }
}

fn spoken(ask: &Value, s: &Rc<DuelState>, eyes: Eyes<'_>, line: &Value) -> Result<Value, Thrown> {
    if text(ask, "op") == "hints" {
        let most = usize::try_from(int(line)).expect("a size");
        return Ok(held(&duel_speech::hints(s, eyes, most)?));
    }
    let line = line.as_str().expect("a line");
    let alone = spoken_json(&duel_speech::classify(line, s, eyes, false)?);
    let ai = spoken_json(&duel_speech::classify(line, s, eyes, true)?);
    Ok(if alone == ai { alone } else { json!([alone, ai]) })
}

/// `duel-speech`: what was said, in the line's language, and what it is.
pub fn duel_speech(input: &Value) -> Value {
    match text(input, "op") {
        "normalize" => words(input, "heard").iter().map(|h| json!(duel_speech::normalize(h))).collect(),
        "words" => json!({ "commands": duel_speech::COMMANDS.to_vec(), "words": duel_speech::WORDS.to_vec() }),
        _ => at_table(input, &spoken),
    }
}

// ---- duel-typed -----------------------------------------------------------------------------------------------------

/// `duel-typed`: whole duels made by typed lines alone, entry by entry, and every gesture's typed form.
pub fn duel_typed(input: &Value) -> Value {
    if text(input, "op") != "duel" {
        return at_table(input, &parsed);
    }
    let cards = Cards::of(input);
    let header: DuelHeader = read(field(input, "header"));
    let fresh: DuelRecord =
        DuelCodec::decode(&format!(r#"{{"header":{}}}"#, field(input, "header").as_str().expect("text")))
            .expect("reads");
    let mut g = DuelGame::of(&fresh).expect("a duel");
    let mut answers = Vec::new();
    for l in field(input, "lines").as_array().expect("lines") {
        let (line, seat) = typed(l);
        let eyes = Eyes { seat, catalog: &cards, secret: header.seed };
        let shown = preview_json(&preview(line, &g.state, eyes).expect("no throw"));
        let read = command::parse(line, &g.state, seat, &cards, header.seed, false).expect("no throw");
        let parts = match read {
            Parsed::Actions(a) => vec![a.actions],
            Parsed::Many { parts, .. } => parts.into_iter().map(|p| p.actions).collect(),
            _ => Vec::new(),
        };
        let from = g.entries.len();
        let mut problems = Vec::new();
        for actions in parts {
            let at = i64::try_from(from).expect("a time");
            let acted = g.act(&actions, Some(seat), at, false, None, &[]).expect("no throw");
            problems.push(json!(acted.problem));
            g = acted.game;
        }
        let since = from.min(g.entries.len())..g.entries.len();
        let said: Vec<String> = since
            .clone()
            .map(|k| {
                let (before, after) = (g.state_at(k).expect("a table"), g.state_at(k + 1).expect("a table"));
                let book = ScriptBook::empty();
                log::say(&before, &after, &g.entries[k], Some(1 - seat), &cards, &book).expect("no throw")
            })
            .collect();
        answers.push(json!({
            "shown": shown,
            "problems": problems,
            "entries": g.entries[since].iter().map(written).collect::<Vec<_>>(),
            "said": said,
        }));
    }
    json!({
        "answers": answers,
        "record": hex_text(&DuelCodec::encode(&g.record("", None, None, 0)).expect("writes")),
        "lp": g.state.seats.iter().map(|s| s.lp).collect::<Vec<_>>(),
    })
}
