//! Two Ai sessions playing each other (R6.6b): the law, the referee, the table's tools, what a seat is told, whole
//! matches of scripted players, and the records they leave. The shapes are `ParityDuelMatch.kt`'s: what a player does is
//! written in the case, and played here as it was there. A table, a sitting or a match with a twin is asked again with
//! the cards a seat never saw dealt otherwise.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::ControlFlow;
use std::rc::Rc;

use neue_core::ai::agent_loop::{self, BackendEvent, ModelBackend, ToolRunner, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{AiSession, ChatTurn, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::playbook::playbook;
use neue_core::ai::providers::prices::Price;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::duel::Thrown;
use neue_core::duel::effects::fx_engine::{CANCEL, Decision};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::duel::matches::ai_match::{
    self, AgentPlayer, AiMatch, Asking, CueResult, Cut, MatchEnd, MatchPlayer, Player,
};
use neue_core::duel::matches::match_door::MatchDoor;
use neue_core::duel::matches::match_law;
use neue_core::duel::matches::match_prompt::{self, Playing};
use neue_core::duel::matches::match_referee::{self, Cued, Does, MatchMemo, MatchRules, Next};
use neue_core::duel::matches::match_table::{self, MatchSeat, MatchTable, Reaches};
use neue_core::duel::record::duel_results::{self, DuelResult, Engine};
use neue_core::duel::record::duel_scores::{self, Practised};
use neue_core::duel::search::deciders;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::seat_door::{Choose, CueKind, DoorPlayer, SeatDoor};
use neue_core::duel::state::{DuelState, ResponseWindow};
use neue_core::json::{Element, Object, to_text};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use serde_json::{Map, Value, json};

use crate::duel::{field, int, read, record_text, sha, text, text_of};
use crate::duel_search::move_of;
use crate::duel_tables::{Cards, actions_in, at_table, or, packed, words};
use crate::prep::bits;

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    field(v, key).as_array().expect("a list")
}

fn maybe(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(Value::as_i64)
}

fn small(v: &Value, key: &str) -> Option<i32> {
    maybe(v, key).map(|n| i32::try_from(n).expect("an Int"))
}

fn digest(text: &str) -> String {
    sha(text).as_str().expect("hex").to_string()
}

fn game_of(record: &str) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(record).expect("a record")).expect("a duel")
}

/// `ParityDuelMatch.stateOf`: a record, and the window none keeps.
pub(crate) fn game(v: &Value) -> DuelGame {
    let g = game_of(text(v, "record"));
    let Some(w) = v.get("window").and_then(Value::as_array) else { return g };
    let at = |i: usize| i32::try_from(w[i].as_i64().expect("a number")).expect("an Int");
    let window = ResponseWindow { opener: at(0), responder: at(1), entry: at(2), what: String::new() };
    let mut state = (*g.state).clone();
    state.window = Some(window);
    DuelGame { state: Rc::new(state), ..g }
}

fn kind_of(v: &Value) -> Option<CueKind> {
    v.get("kind").and_then(Value::as_str).map(|k| CueKind::of(k).expect("a cue's kind"))
}

const KINDS: [CueKind; 6] =
    [CueKind::Choose, CueKind::Play, CueKind::Respond, CueKind::Chain, CueKind::Resolve, CueKind::Answer];

// ---- match-law ------------------------------------------------------------------------------------------------------

/// `match-law`.
pub fn match_law(input: &Value) -> Value {
    if text(input, "op") == "table" {
        return at_table(input, &|ask, s, eyes, l| {
            if text(ask, "op") == "resolving" {
                let kind = l.as_str().map(|k| CueKind::of(k).expect("a cue's kind"));
                return Ok(json!(match_law::resolving(s, eyes.seat, kind)));
            }
            Ok(json!(match_law::refusal(s, eyes.seat, kind_of(ask), &actions_in(l), &[])?))
        });
    }
    let all = actions_in(field(input, "actions"));
    let marks = |f: &dyn Fn(&neue_core::duel::action::DuelAction) -> bool| {
        all.iter().map(|a| i32::from(f(a))).collect::<Vec<_>>()
    };
    json!([
        marks(&match_law::talk),
        marks(&match_law::chance),
        [match_law::TALK, match_law::LOCK, match_law::NAME, match_law::TALK_PER_CUE, match_law::ROLLS_PER_CUE],
        match_law::EFFECT_ONLY,
    ])
}

// ---- match-referee --------------------------------------------------------------------------------------------------

pub(crate) fn rules(v: &Value) -> MatchRules {
    let d = MatchRules::default();
    MatchRules {
        turn_cap: small(v, "turnCap").unwrap_or(d.turn_cap),
        cue_moves: small(v, "cueMoves").unwrap_or(d.cue_moves),
        cue_millis: maybe(v, "cueMillis").unwrap_or(d.cue_millis),
        play_cues: small(v, "playCues").unwrap_or(d.play_cues),
        stalls: small(v, "stalls").unwrap_or(d.stalls),
        failures: small(v, "failures").unwrap_or(d.failures),
        windows: v.get("windows").and_then(Value::as_str).map_or(d.windows, str::to_string),
        max_cues: small(v, "maxCues").unwrap_or(d.max_cues),
        token_cap: maybe(v, "tokenCap").unwrap_or(d.token_cap),
        strict: v.get("strict").and_then(Value::as_bool).unwrap_or(d.strict),
        turn_cues: small(v, "turnCues").unwrap_or(d.turn_cues),
        ..MatchRules::default()
    }
}

fn memo(v: &Value) -> MatchMemo {
    let failures = v
        .get("failures")
        .and_then(Value::as_array)
        .map_or([0, 0], |f| [0, 1].map(|i| i32::try_from(f[i].as_i64().expect("a count")).expect("an Int")));
    MatchMemo {
        passed_on: small(v, "passedOn").map(|n| usize::try_from(n).expect("a chain")),
        turn: small(v, "turn").unwrap_or(0),
        play_cues: small(v, "playCues").unwrap_or(0),
        stalls: small(v, "stalls").unwrap_or(0),
        failures,
        cues: small(v, "cues").unwrap_or(0),
        tokens: maybe(v, "tokens").unwrap_or(0),
        read: [None, None],
        turn_cues: small(v, "turnCues").unwrap_or(0),
    }
}

fn or_null<T: ToString>(v: Option<&T>) -> String {
    v.map_or_else(|| "null".to_string(), ToString::to_string)
}

fn memo_text(m: &MatchMemo) -> String {
    format!(
        "{} {} {} {} {}/{} {} {} {}/{} {}",
        or_null(m.passed_on.as_ref()),
        m.turn,
        m.play_cues,
        m.stalls,
        m.failures[0],
        m.failures[1],
        m.cues,
        m.tokens,
        or_null(m.read[0].as_ref()),
        or_null(m.read[1].as_ref()),
        m.turn_cues
    )
}

fn does_text(t: &Does) -> String {
    let actions: Vec<String> = t.actions.iter().map(text_of).collect();
    format!("{} {} | {}", or_null(t.seat.as_ref()), actions.join(", "), or_null(t.note.as_ref()))
}

fn next_text(n: &Next) -> String {
    match n {
        Next::Over { winner, how } => format!("over {} {how}", or_null(winner.as_ref())),
        Next::Limit(why) => format!("limit {why}"),
        Next::Table(t) => format!("table {}", does_text(t)),
        Next::Cue { seat, kind } => format!("cue {seat} {}", kind.name()),
    }
}

/// `match-referee`.
pub fn match_referee(input: &Value) -> Value {
    if text(input, "op") == "numbers" {
        let r = MatchRules::default();
        return json!([
            r.turn_cap.to_string(),
            r.cue_moves.to_string(),
            r.cue_steps.to_string(),
            r.cue_millis.to_string(),
            r.play_cues.to_string(),
            r.stalls.to_string(),
            r.failures.to_string(),
            r.windows,
            r.max_cues.to_string(),
            r.token_cap.to_string(),
            r.strict.to_string(),
            r.turn_cues.to_string(),
            r.pace_ms.to_string(),
        ]);
    }
    let all_rules: Vec<MatchRules> = list(input, "rules").iter().map(rules).collect();
    let memos: Vec<MatchMemo> = list(input, "memos").iter().map(memo).collect();
    if text(input, "op") == "next" {
        let g = game(field(input, "game"));
        let mut next = Vec::new();
        for r in &all_rules {
            next.extend(memos.iter().map(|m| or(match_referee::next(&g, m, r).map(|n| json!(next_text(&n))))));
        }
        let (ahead, how) = match_referee::limit(&g.state);
        return json!({
            "next": packed(next),
            "limit": format!("{} {how}", or_null(ahead.as_ref())),
            "words": match_referee::limit_words(&g.state, "a made-up limit"),
        });
    }
    let before = game(field(input, "before"));
    let mut out = Vec::new();
    for g in list(input, "after").iter().map(game) {
        for kind in KINDS {
            for seat in [0, 1] {
                let down = Some("the provider is down".to_string());
                for (moves, failed, tokens) in [(0, None, 5), (2, down, 0), (2, None, 7)] {
                    let cued = Cued { seat, kind, moves, failed, tokens };
                    for r in all_rules.iter().take(3) {
                        for m in [0, 1, 2, 9].map(|i| &memos[i]) {
                            let (memo, left) = match_referee::after(&before, &g, &cued, m, r);
                            let left: Vec<String> = left.iter().map(does_text).collect();
                            out.push(json!(format!("{} > {}", memo_text(&memo), left.join(" & "))));
                        }
                    }
                }
            }
        }
    }
    packed(out)
}

// ---- match-prompt ---------------------------------------------------------------------------------------------------

/// `ParityDuelMatch.held`.
fn held(said: &str) -> Value {
    json!(format!("{} {}", digest(said), said.encode_utf16().count()))
}

fn specs() -> Vec<ToolSpec> {
    let own = ai_match::tools();
    let all: Vec<ToolSpec> = ai_tools::all().iter().filter(|t| own.contains(&t.name.as_str())).cloned().collect();
    match_prompt::tools(&all)
}

/// `ParityDuelMatch.matchTable`.
fn table(g: DuelGame, input: &Value, rules: MatchRules, clock: i64) -> MatchTable {
    let book = input.get("book").and_then(Value::as_str).map(|b| playbook::read(Some(b), "d0").expect("a playbook"));
    let per_seat = input.get("windows").and_then(Value::as_array).map(|_| words(input, "windows"));
    let reaches = Reaches {
        card_text: Box::new(|n| {
            matches!(n, "Pot of Plums" | "Dusk Mage" | "Made-up").then(|| format!("The printed text of {n}."))
        }),
        now: Box::new(move || clock),
        knowledge: Box::new(|seat, tool, input| {
            (tool == "playbook_read" && seat == 0).then(|| format!("read {}", to_text(&Element::Object(input.clone()))))
        }),
        playbook: Box::new(move |seat| book.clone().filter(|_| seat == 0)),
        seat_windows: per_seat.map(|w| {
            Box::new(move |seat: i32| w[usize::try_from(seat).expect("a seat")].clone()) as Box<dyn Fn(i32) -> String>
        }),
        ..Reaches::default()
    };
    MatchTable::new(g, Rc::new(Cards::of(input)), rules, reaches)
}

/// `match-prompt`.
pub fn match_prompt(input: &Value) -> Value {
    match text(input, "op") {
        "system" => {
            let windows = text(input, "windows");
            let rules = MatchRules { turn_cap: 9, cue_moves: 7, windows: windows.to_string(), ..MatchRules::default() };
            let mut told = Vec::new();
            for against in [None, Some("A Person")] {
                for guide in ["", " my guide\n"] {
                    for deck_name in ["Plums", " "] {
                        let who = Playing { name: "Ai", seat: 1, seat_name: "Seat 2", deck_name, guide, against };
                        told.push(held(&match_prompt::system(&who, &rules)));
                    }
                }
            }
            json!({ "told": packed(told), "windows": match_prompt::windows(windows) })
        }
        "tools" => {
            let tool = |t: &ToolSpec| {
                let schema = to_text(&Element::Object(t.schema.clone()));
                json!({ "name": t.name, "says": held(&t.description), "schema": schema })
            };
            json!({
                "tools": specs().iter().map(tool).collect::<Vec<_>>(),
                "names": ai_match::tools(),
                "doing": KINDS.map(ai_match::words),
                "heads": KINDS.map(|k| match_prompt::head(3, 4, k)),
                "page": ai_match::NEW_PAGE,
            })
        }
        "cue" => {
            let g = game(field(input, "game"));
            let mut out = Vec::new();
            for seat in [0, 1] {
                for kind in KINDS {
                    for from in [None, Some(0), Some(g.cursor)] {
                        let mut t = table(g.clone(), input, MatchRules::default(), 77);
                        t.begin_cue(seat, Some(kind));
                        let nudge = (kind == CueKind::Play).then_some("A nudge.");
                        out.push(or(match_prompt::cue(&t, seat, kind, 4, from, nudge).map(|c| sha(&c))));
                    }
                }
            }
            Value::Array(out)
        }
        "whole" => {
            let g = game(field(input, "game"));
            let seat = int(input, "seat");
            let cue = |kind| {
                let mut t = table(g.clone(), input, MatchRules::default(), 77);
                t.begin_cue(seat, Some(kind));
                match_prompt::cue(&t, seat, kind, 4, Some(3), None).expect("a cue")
            };
            json!(KINDS.map(cue))
        }
        _ => {
            let t = table(game(field(input, "game")), input, MatchRules::default(), 77);
            let from = usize::try_from(int(input, "from")).expect("an entry");
            let said = match_prompt::cue(&t, 1, CueKind::Play, 1, Some(from), None).expect("a cue");
            json!(said.split("\n\n").next())
        }
    }
}

// ---- match-table ----------------------------------------------------------------------------------------------------

/// A tool's input, read as the app reads a model's.
fn input_of(json: &str) -> Object {
    match neue_core::json::parse(json).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("{other:?} is no object"),
    }
}

fn step(t: &mut MatchTable, s: &Value) -> Result<Value, Thrown> {
    match text(s, "do") {
        "begin" => {
            t.begin_cue(int(s, "seat"), kind_of(s));
            Ok(Value::Null)
        }
        "end" => {
            t.end_cue();
            Ok(Value::Null)
        }
        "table" => {
            let note = s.get("note").and_then(Value::as_str);
            Ok(json!(t.table(small(s, "seat"), &actions_in(field(s, "actions")), note)?))
        }
        "resolve" => Ok(json!(t.resolve_for(int(s, "seat"), Some("The table resolves it."))?)),
        "since" => {
            let from = usize::try_from(int(s, "from")).expect("an entry");
            Ok(json!([0, 1].map(|seat| t.moves_since(from, seat))))
        }
        _ => {
            let (said, error) = t.tool(int(s, "seat"), text(s, "name"), &input_of(text(s, "input")))?;
            Ok(json!(format!("{}{said}", if error { "! " } else { "" })))
        }
    }
}

/// `ParityDuelMatch.sat`: a session's steps at a table, and what each was answered.
fn sat(g: DuelGame, input: &Value) -> (Vec<Value>, DuelGame) {
    let mut t = table(g, input, rules(field(input, "rules")), 77);
    let refused: Rc<RefCell<Vec<String>>> = Rc::default();
    let moved: Rc<Cell<i32>> = Rc::default();
    let (heard, counted) = (refused.clone(), moved.clone());
    t.on_refused = Box::new(move |seat, l| heard.borrow_mut().push(format!("{seat} {l}")));
    t.on_move = Box::new(move |_| counted.set(counted.get() + 1));
    let mut out = Vec::new();
    for s in list(input, "steps") {
        refused.borrow_mut().clear();
        let said = or(step(&mut t, s));
        let no = refused.borrow().clone();
        out.push(if no.is_empty() { said } else { json!({ "said": said, "refused": no }) });
    }
    out.push(json!(moved.get()));
    (out, t.game)
}

/// `match-table`.
pub fn match_table(input: &Value) -> Value {
    match input.get("op").and_then(Value::as_str) {
        Some("header") => {
            let one = MatchSeat {
                name: "One".to_string(),
                deck_id: Some("d1".to_string()),
                deck_name: "First".to_string(),
                main: vec![1, 2],
                extra: vec![3],
                connection: "Anywhere".to_string(),
                model: "made-up".to_string(),
                no_brain: false,
            };
            let two = MatchSeat { name: "Two".to_string(), no_brain: true, ..MatchSeat::default() };
            return json!(text_of(&match_table::header("m", 5, &[one, two], 6)));
        }
        Some("split") => {
            let lines = words(input, "lines");
            return json!({
                "split": lines.iter().map(|l| match_table::split(l)).collect::<Vec<_>>(),
                "seats": Vec::from([0, 1, 2].map(match_table::place_name)),
                "pairing": match_table::PAIRING,
            });
        }
        _ => {}
    }
    let (said, after) = sat(game(field(input, "game")), input);
    let window = after.state.window.as_ref().map(|w| [w.opener, w.responder, w.entry]);
    let mut out = Map::new();
    if let Some(twin) = input.get("twin").and_then(Value::as_str) {
        let (other, _) = sat(game_of(twin), input);
        // What the twin's own seat was answered: the other seat knows which cards were dealt otherwise.
        let (steps, seat) = (list(input, "steps"), maybe(input, "seat"));
        let own = |i: usize| steps.get(i).is_some_and(|s| maybe(s, "seat") == seat);
        let differ: Map<String, Value> = said
            .iter()
            .zip(other)
            .enumerate()
            .filter(|(i, (a, b))| *a != b && own(*i))
            .map(|(i, (_, b))| (i.to_string(), b))
            .collect();
        out.insert("twin".to_string(), Value::Object(differ));
    }
    out.insert("said".to_string(), Value::Array(said));
    out.insert("record".to_string(), sha(&record_text(&after)));
    out.insert("window".to_string(), json!(window));
    Value::Object(out)
}

// ---- match-door -----------------------------------------------------------------------------------------------------

/// What a seat answers the engine: the first its effect allows, or nothing at all; and the cards it was shown.
struct Answers {
    cancel: bool,
    asked: Vec<String>,
}

impl Choose for Answers {
    fn choose(&mut self, d: &Decision, cards: &[Option<i32>]) -> Vec<i32> {
        let shown: Vec<String> = cards.iter().map(|c| or_null(c.as_ref())).collect();
        self.asked.push(format!("[{}]", shown.join(", ")));
        if self.cancel { CANCEL.to_vec() } else { deciders::first(d) }
    }
}

/// `match-door`.
pub fn match_door(input: &Value) -> Value {
    let kit = bench::kit();
    let reaches = Reaches { now: Box::new(|| 77), ..Reaches::default() };
    let catalog = Rc::new(kit.catalog.clone());
    let mut t = MatchTable::new(game(field(input, "game")), catalog, rules(field(input, "rules")), reaches);
    let mut said = Vec::new();
    for s in list(input, "steps") {
        let seat = int(s, "seat");
        let kind = kind_of(s).expect("a kind");
        if text(s, "do") == "begin" {
            t.begin_cue(seat, Some(kind));
        }
        let mut door = MatchDoor::new(&mut t, seat, kind, kit.clone());
        said.push(match text(s, "do") {
            "begin" => json!(format!("{} {} {}", door.waits_on_other(), door.kind().name(), door.seat())),
            "ops" => {
                let ops = words(s, "ops");
                let (text, no) = door.ops(&ops.iter().map(String::as_str).collect::<Vec<_>>());
                json!(format!("{no} {}", text.split("The table now").next().unwrap_or_default()))
            }
            "settle" => json!(door.settle()),
            _ => {
                let mut answers = Answers { cancel: text(s, "answers") == "cancel", asked: Vec::new() };
                let no = door.engine(&move_of(field(s, "move")), &mut answers);
                let waits = door.waits_on_other();
                let last = t.game.played().last().and_then(|e| {
                    if let neue_core::duel::action::DuelAction::Note(n) = &e.action {
                        Some(n.text.clone())
                    } else {
                        None
                    }
                });
                json!({
                    "said": no,
                    "asked": answers.asked,
                    "cursor": t.game.cursor,
                    "window": t.state().window.is_some(),
                    "waits": waits,
                    "last": last,
                })
            }
        });
    }
    json!({ "said": said, "record": sha(&record_text(&t.game)) })
}

// ---- match-run ------------------------------------------------------------------------------------------------------

/// `ParityDuelMatch.Bot`: a scripted player, and every word it was told.
struct Bot {
    script: Value,
    heard: Rc<RefCell<Vec<String>>>,
    met: HashMap<String, usize>,
    cues: usize,
    calls: usize,
}

impl Bot {
    fn new(script: &Value, heard: Rc<RefCell<Vec<String>>>) -> Self {
        Self { script: script.clone(), heard, met: HashMap::new(), cues: 0, calls: 0 }
    }
}

impl MatchPlayer for Bot {
    fn cue(&mut self, told: &str, tools: &mut dyn ToolRunner) -> Result<CueResult, Cut> {
        self.heard.borrow_mut().push(told.to_string());
        self.cues += 1;
        let head = told.lines().next().expect("a head");
        let kind = head.rsplit(' ').next().expect("a kind").trim_end_matches(']').to_string();
        let k = self.met.entry(kind.clone()).or_default();
        let at = *k;
        *k += 1;
        let turns = self.script["by"].get(&kind).and_then(Value::as_array).cloned().unwrap_or_default();
        let calls = turns.get(at).or(turns.last()).and_then(Value::as_array).cloned().unwrap_or_default();
        for c in &calls {
            let c = c.as_str().expect("a call");
            if c == "hang" {
                return Err(Cut::TimedOut);
            }
            let (name, rest) = c.split_once(' ').unwrap_or((c, "{}"));
            let (tool, input) = if ["duel_", "card_info", "playbook_"].iter().any(|p| name.starts_with(p)) {
                (name, input_of(rest))
            } else {
                let mut ops = Object::default();
                ops.push("ops", Element::Array(c.split(" + ").map(Element::string).collect()));
                ("duel_act", ops)
            };
            let call = ToolUse {
                id: format!("t{}", self.calls),
                name: tool.to_string(),
                input,
                extra: None,
                extra_from: String::new(),
            };
            self.calls += 1;
            let said = tools.run(&call).map_err(|t| Cut::Threw(t.message.unwrap_or(t.kind)))?;
            let no = if said.is_error { "! " } else { "" };
            self.heard.borrow_mut().push(format!("{no}{}", said.content));
        }
        match self.script["fails"].get(self.cues.to_string()).and_then(Value::as_str) {
            None => {
                let usage = Usage { input: 200, output: 100, cache_read: 700, ..Usage::default() };
                Ok(CueResult { tokens: 1_000, failed: None, usage })
            }
            Some("throw") => Err(Cut::Threw("it broke".to_string())),
            Some("hang") => Err(Cut::TimedOut),
            Some(why) => Ok(CueResult { tokens: 10, failed: Some(why.to_string()), usage: Usage::default() }),
        }
    }

    fn spent_in_cue(&self) -> Usage {
        Usage { input: 3, output: 4, ..Usage::default() }
    }
}

struct Ran {
    heard: [Vec<String>; 2],
    status: Vec<String>,
    spent: Vec<i64>,
    used: Vec<Usage>,
    end: MatchEnd,
    memo: MatchMemo,
    game: DuelGame,
}

fn played(input: &Value, header: &DuelHeader) -> Ran {
    let g = DuelGame::start(header, 0).expect("a duel");
    let t = table(g, input, rules(field(input, "rules")), 77);
    let heard: [Rc<RefCell<Vec<String>>>; 2] = Default::default();
    let bots = ["a", "b"]
        .iter()
        .zip(&heard)
        .map(|(seat, heard)| Player::Told(Box::new(Bot::new(field(input, seat), heard.clone()))));
    let engine = |connection: &str, model: &str, no_brain| Engine {
        connection: connection.to_string(),
        model: model.to_string(),
        no_brain,
    };
    let engines = vec![engine("A Provider", "made-up-one", false), engine("Another", "made-up-two", true)];
    let status: Rc<RefCell<Vec<String>>> = Rc::default();
    let said = status.clone();
    let listens = Rc::new(RefCell::new(move |w: &str| said.borrow_mut().push(w.to_string())));
    let mut m = AiMatch::new(t, bots.collect(), engines, listens, None);
    m.now = Box::new(|| 99);
    let spent: Rc<RefCell<Vec<i64>>> = Rc::default();
    let used: Rc<RefCell<Vec<Usage>>> = Rc::default();
    let (adds, keeps) = (spent.clone(), used.clone());
    m.spent = Box::new(move |n| adds.borrow_mut().push(n));
    m.used = Box::new(move |u| *keeps.borrow_mut() = u.to_vec());
    let end = m.run().expect("a table that holds").expect("nobody stopped it");
    let (status, spent, used) = (status.borrow().clone(), spent.borrow().clone(), used.borrow().clone());
    Ran { heard: heard.map(|h| h.borrow().clone()), status, spent, used, end, memo: m.memo, game: m.table.game }
}

fn usage_text(u: &Usage) -> String {
    format!(
        "Usage(input={}, output={}, cacheRead={}, cacheWrite={}, costUsd=null, advisorRead=0)",
        u.input, u.output, u.cache_read, u.cache_write
    )
}

fn matched(input: &Value) -> Value {
    let r = played(input, &read(field(input, "header")));
    let hashed = |h: &Vec<String>| h.iter().map(|w| digest(w)[..16].to_string()).collect::<Vec<_>>();
    let notes: Vec<String> = r
        .game
        .played()
        .iter()
        .filter(|e| e.seat.is_none())
        .filter_map(|e| {
            if let neue_core::duel::action::DuelAction::Note(n) = &e.action { Some(n.text.clone()) } else { None }
        })
        .collect();
    let mut out = json!({
        "heard": r.heard.iter().map(hashed).collect::<Vec<_>>(),
        "first": r.heard.iter().map(|h| h.first().cloned().unwrap_or_default()).collect::<Vec<_>>(),
        "status": r.status,
        "spent": r.spent.last().copied().unwrap_or(0),
        "cues": r.spent.len(),
        "used": r.used.iter().map(usage_text).collect::<Vec<_>>(),
        "memo": memo_text(&r.memo),
        "words": r.end.words,
        "result": r.end.result.as_ref().map(duel_results::encode),
        "notes": notes,
        "record": sha(&record_text(&r.game)),
    });
    if let Some(twin) = input.get("twin") {
        let seat = usize::try_from(int(input, "seat")).expect("a seat");
        let other = played(input, &read(twin));
        let (one, two) = (&r.heard[seat], &other.heard[seat]);
        let mut differ = Map::new();
        for (i, h) in one.iter().enumerate() {
            if two.get(i) != Some(h) {
                let said: String = two.get(i).map(|x| x.chars().take(900).collect()).unwrap_or_default();
                differ.insert(i.to_string(), json!(said));
            }
        }
        if one.len() != two.len() {
            differ.insert("cues".to_string(), json!(two.len()));
        }
        out["twin"] = Value::Object(differ);
    }
    out
}

/// `ParityDuelMatch.Walker`: a seat the app plays, still thinking at some of its cues when its time runs out.
struct Walker {
    by: Value,
    late: Vec<i64>,
    cues: i64,
    over: Rc<Cell<bool>>,
}

impl DoorPlayer for Walker {
    fn engine(&self) -> String {
        "made-up-walker".to_string()
    }

    fn cue(&mut self, door: &mut dyn SeatDoor) {
        self.cues += 1;
        let moves = self.by.get(door.kind().name().to_lowercase()).and_then(Value::as_array).cloned();
        for op in moves.unwrap_or_default() {
            door.ops(&[op.as_str().expect("an op")]);
        }
        self.over.set(self.late.contains(&self.cues));
    }
}

fn walked(input: &Value) -> Value {
    let g = DuelGame::start(&read(field(input, "header")), 0).expect("a duel");
    let t = table(g, input, rules(field(input, "rules")), 77);
    let heard: Rc<RefCell<Vec<String>>> = Rc::default();
    let over: Rc<Cell<bool>> = Rc::default();
    let late = list(input, "late").iter().filter_map(Value::as_i64).collect();
    let walker = Walker { by: field(input, "by").clone(), late, cues: 0, over: over.clone() };
    let bot = Bot::new(field(input, "a"), heard.clone());
    let engine = |connection: &str, model: &str, no_brain| Engine {
        connection: connection.to_string(),
        model: model.to_string(),
        no_brain,
    };
    let engines = vec![engine("A Provider", "made-up-one", false), engine("Another", "made-up-two", true)];
    let status: Rc<RefCell<Vec<String>>> = Rc::default();
    let said = status.clone();
    let listens = Rc::new(RefCell::new(move |w: &str| said.borrow_mut().push(w.to_string())));
    let players = vec![Player::Told(Box::new(bot)), Player::Door(Box::new(walker))];
    let mut m = AiMatch::new(t, players, engines, listens, Some(bench::kit()));
    m.now = Box::new(|| 99);
    m.cut = Box::new(move || over.take().then_some(Cut::TimedOut));
    let end = m.run().expect("a table that holds").expect("nobody stopped it");
    let heard: Vec<String> = heard.borrow().iter().map(|w| digest(w)[..16].to_string()).collect();
    let status = status.borrow().clone();
    json!({
        "heard": heard,
        "status": status,
        "memo": memo_text(&m.memo),
        "words": end.words,
        "result": end.result.as_ref().map(duel_results::encode),
        "record": sha(&record_text(&m.table.game)),
    })
}

/// `ParityDuelMatch.agent`'s scripted model.
struct Model {
    says: Vec<Value>,
    asked: usize,
    sent: Rc<RefCell<Vec<String>>>,
    /// Set where Kotlin's wait outlasts the cue.
    hung: Rc<Cell<bool>>,
}

impl ModelBackend for Model {
    fn runs_own_loop(&self) -> bool {
        false
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        let s = self.says[self.asked.min(self.says.len() - 1)].clone();
        self.asked += 1;
        let k = self.asked;
        let history: Vec<String> = request.history.iter().map(text_of).collect();
        let hash = &digest(&history.join("|"))[..16];
        let (tools, turns) = (request.tools.len(), request.history.len());
        self.sent
            .borrow_mut()
            .push(format!("{} {} {} {tools} {turns} {hash}", request.system, request.model, request.effort));
        if s.get("nothing").is_some() {
            return ControlFlow::Continue(());
        }
        let said = s.get("text").and_then(Value::as_str).unwrap_or_default();
        if !said.is_empty() {
            for (i, w) in said.split(' ').enumerate() {
                emit(BackendEvent::TextDelta(if i == 0 { w.to_string() } else { format!(" {w}") }))?;
            }
        }
        if s.get("hangs").is_some() {
            self.hung.set(true);
            return ControlFlow::Break(());
        }
        if let Some(why) = s.get("fails").and_then(Value::as_str) {
            return emit(BackendEvent::Failed { message: why.to_string(), auth: false, retryable: false });
        }
        let calls = if s.get("calls").is_some() { words(&s, "calls") } else { Vec::new() };
        let mut parts: Vec<Part> = (!said.is_empty()).then(|| Part::of_text(said)).into_iter().collect();
        for (i, name) in calls.iter().enumerate() {
            let input = input_of(&format!("{{\"n\":{i}}}"));
            let id = format!("c{k}-{i}");
            parts.push(Part::ToolUse(ToolUse {
                id,
                name: name.clone(),
                input,
                extra: None,
                extra_from: String::new(),
            }));
        }
        let input = 10 * i64::try_from(k).expect("a count");
        emit(BackendEvent::Finished {
            stop: if calls.is_empty() { StopReason::End } else { StopReason::ToolUse },
            turn: Some(ChatTurn::new(Role::Assistant, parts, 5)),
            usage: Some(Usage { input, output: 3, cache_read: 2, ..Usage::default() }),
            text: String::new(),
            served: String::new(),
        })
    }
}

struct Echo {
    hung: Rc<Cell<bool>>,
}

impl ToolRunner for Echo {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, agent_loop::Thrown> {
        if call.name == "hang" {
            self.hung.set(true);
        }
        let said = format!("ok {}", to_text(&Element::Object(call.input.clone())));
        Ok(ToolResult::new(&call.id, &call.name, &said))
    }
}

fn agent(input: &Value) -> Value {
    let hung: Rc<Cell<bool>> = Rc::default();
    let sent: Rc<RefCell<Vec<String>>> = Rc::default();
    let model = Model { says: list(input, "says").to_vec(), asked: 0, sent: sent.clone(), hung: hung.clone() };
    let mut session = AiSession::new("s");
    session.usage = Usage { output: 1, ..Usage::default() };
    session.turns = (0..i64::from(int(input, "turns")))
        .map(|i| ChatTurn::user(&format!("before {i}"), None, i, Vec::new()))
        .collect();
    let clock = Rc::new(Cell::new(100));
    let ask = Asking {
        system: "system".to_string(),
        specs: specs().into_iter().take(2).collect(),
        model: "m".to_string(),
        effort: "high".to_string(),
        steps: usize::try_from(int(input, "steps")).expect("rounds"),
        budget: int(input, "budget"),
    };
    let now = Rc::new(move || clock.replace(clock.get() + 1));
    let mut player = AgentPlayer::new(Box::new(model), ask, now, session);
    let said: Rc<RefCell<Vec<String>>> = Rc::default();
    let kept: Rc<Cell<i32>> = Rc::default();
    let (says, keeps) = (said.clone(), kept.clone());
    player.on_text = Some(Box::new(move |w| says.borrow_mut().push(w.to_string())));
    player.keep = Box::new(move |_| keeps.set(keeps.get() + 1));
    let why = if input.get("stop").is_some() { Cut::Stopped } else { Cut::TimedOut };
    let waits = hung.clone();
    player.cut = Box::new(move || waits.replace(false).then(|| why.clone()));
    let mut results = Vec::new();
    for c in words(input, "cues") {
        let answered = match player.cue(&c, &mut Echo { hung: hung.clone() }) {
            Ok(r) => format!("{} {} {}", r.tokens, or_null(r.failed.as_ref()), usage_text(&r.usage)),
            Err(Cut::TimedOut) => "timed out".to_string(),
            Err(_) => "stopped".to_string(),
        };
        let cost = usage_text(&player.spent_in_cue());
        results.push(format!("{answered} | {cost} | sent {}", player.sent().len()));
    }
    let mut session = player.session.clone();
    for part in session.turns.iter_mut().flat_map(|t| &mut t.parts) {
        if let Part::Text(t) = part
            && t.text.encode_utf16().count() > 200
        {
            t.text = digest(&t.text);
        }
    }
    json!({
        "results": results,
        "sent": *sent.borrow(),
        "said": *said.borrow(),
        "kept": kept.get(),
        "session": text_of(&session),
    })
}

fn costs(input: &Value) -> Value {
    let rules: Vec<MatchRules> = list(input, "rules").iter().map(rules).collect();
    let cost = |r: &MatchRules| {
        let c = ai_match::cost(r);
        format!("{} {} {} {}", c.cues, c.estimate, c.tokens, c.capped())
    };
    let price = |input, output, cached, write| Price {
        input,
        output,
        cache_read: cached,
        cache_write: write,
        above: None,
        beyond: None,
    };
    let (cheap, dear) = (price(2.0, 10.0, 0.5, 4.0), price(4.0, 20.0, 1.0, 8.0));
    let c = ai_match::cost(&MatchRules::default());
    let seats: [&[Option<&Price>]; 4] = [&[Some(&cheap), Some(&dear)], &[Some(&cheap)], &[Some(&cheap), None], &[]];
    let used = [Usage { input: 1_000, output: 200, cache_read: 30, cache_write: 4, ..Usage::default() }];
    let mut dollars: Vec<Value> = seats.iter().map(|s| ai_match::dollars(&c, s).map_or(Value::Null, bits)).collect();
    dollars.extend([seats[0], seats[2]].iter().map(|s| ai_match::dollars_spent(&used, s).map_or(Value::Null, bits)));
    json!({
        "cost": rules.iter().map(cost).collect::<Vec<_>>(),
        "budgets": (0..=45).step_by(3).map(|t| ai_match::budget_for(t).to_string()).collect::<Vec<_>>(),
        "stops": Vec::from([0, 18_000, 250_000, 500_000, 1_000_000, 2_000_000, 40_000_000].map(ai_match::stops_at)),
        "dollars": dollars,
    })
}

/// `match-run`.
pub fn match_run(input: &Value) -> Value {
    match text(input, "op") {
        "match" => matched(input),
        "agent" => agent(input),
        "walk" => walked(input),
        _ => costs(input),
    }
}

// ---- duel-records ---------------------------------------------------------------------------------------------------

fn ending_text(s: &DuelState) -> String {
    match duel_results::ending(s) {
        None => "null".to_string(),
        Some((winner, how)) => format!("({}, {how})", or_null(winner.as_ref())),
    }
}

fn recorded(input: &Value) -> Value {
    let g = game_of(text(input, "record"));
    let with = |change: &dyn Fn(&mut DuelState)| {
        let mut s = (*g.state).clone();
        change(&mut s);
        DuelGame { state: Rc::new(s), ..g.clone() }
    };
    let lps = |s: &mut DuelState, lp: [i32; 2]| {
        let seats = s.seats.iter().zip(lp).map(|(x, lp)| {
            let mut x = (**x).clone();
            x.lp = lp;
            Rc::new(x)
        });
        s.seats = Rc::new(seats.collect());
    };
    let ways = [g.clone(), with(&|s| s.conceded = Some(1)), with(&|s| lps(s, [0, 100])), with(&|s| lps(s, [-1, -1]))];
    let mut records: Vec<Value> = ways
        .iter()
        .enumerate()
        .map(|(i, w)| json!(duel_results::of(w, 50, "r", i > 0, None, None).as_ref().map(duel_results::encode)))
        .collect();
    let limit = duel_results::of(&g, 50, &g.header.id, false, Some((None, "limit")), None);
    records.push(json!(limit.as_ref().map(duel_results::encode)));
    let mut practice = Vec::new();
    for w in &ways {
        for me in [0, 1] {
            let with = Practised {
                id: "p",
                at: 9,
                opponent: "opp",
                opponent_name: "Opponent",
                deck_id: (me == 0).then_some("deck"),
                note: "a note",
                deck_print: Some("print"),
                source: (me == 1).then_some("somewhere"),
            };
            practice.push(json!(duel_scores::practice(w, me, &with).map(|t| {
                format!(
                    "{} {} {} {} {} {} {} {} {} {} {}",
                    t.turn,
                    t.result,
                    or_null(t.deck_id.as_ref()),
                    t.opponent,
                    t.opponent_name,
                    t.note,
                    or_null(t.deck_print.as_ref()),
                    or_null(t.source.as_ref()),
                    t.id,
                    t.at,
                    t.game
                )
            })));
        }
    }
    json!({
        "ends": ways.iter().map(|w| ending_text(&w.state)).collect::<Vec<_>>(),
        "first": duel_results::first_seat(&g.header, &g.state),
        "hands": Vec::from([0, 1, 2].map(|s| duel_results::opening_hand(&g, s).unwrap_or_default())),
        "rounds": duel_results::rounds(g.played()),
        "records": packed(records),
        "practice": practice,
    })
}

/// A finished duel's record with the pool to read its Decks by, and without.
fn printed(input: &Value) -> Value {
    let g = game_of(text(input, "record"));
    let pool = list(input, "pool").iter().map(|card| {
        let ids: Vec<CardId> = card.as_array().expect("a card's passcodes").iter().map(passcode).collect();
        Card { id: ids[0], alternate_ids: ids[1..].to_vec(), ..Card::default() }
    });
    let index = CardIndex::build(pool.collect());
    let with = duel_results::of(&g, 50, &g.header.id, false, Some((None, "limit")), Some(&|id| index.by_id(id)));
    let without = duel_results::of(&g, 50, &g.header.id, false, Some((None, "limit")), None);
    let matched = duel_results::ai_vs_ai(&g, 50, "m", &[], (Some((None, "limit")), None), Some(&|id| index.by_id(id)));
    // The second game of a match to which each brought the other's deck.
    let deck = |seat: &SeatSetup| Deck {
        main: seat.main.iter().map(|c| CardId(*c)).collect(),
        extra: seat.extra.iter().map(|c| CardId(*c)).collect(),
        side: Vec::new(),
    };
    let brought: Vec<Deck> = g.header.seats.iter().rev().map(deck).collect();
    let second = with.clone().map(|r| r.of_match(2, &brought, Some(&|id| index.by_id(id))));
    json!({
        "brought": second.as_ref().map(duel_results::encode),
        "match": matched.as_ref().map(duel_results::encode),
        "with": with.as_ref().map(duel_results::encode),
        "without": without.as_ref().map(duel_results::encode),
    })
}

fn passcode(v: &Value) -> CardId {
    CardId(i32::try_from(v.as_i64().expect("a passcode")).expect("an Int"))
}

fn counted(input: &Value) -> Value {
    let all: Vec<DuelResult> =
        words(input, "results").iter().map(|r| duel_results::decode(r).expect("a record")).collect();
    let what_ifs = field(input, "whatIfs") == &json!(true);
    let scores = duel_scores::ai_against(&all, None, what_ifs);
    let score = |s: &duel_scores::Score| {
        let x = &s.settings;
        format!(
            "Score(person={}, settings=Settings(knows={}, eyes={}, net={}, peeked={}, clean={}, rolled={}), won={}, lost={}, drawn={}, peeks={}, wentFirst={}) {}",
            s.person,
            x.knows,
            or_null(x.eyes.as_ref()),
            x.net,
            x.peeked,
            x.clean,
            x.rolled,
            s.won,
            s.lost,
            s.drawn,
            s.peeks,
            s.went_first,
            s.played()
        )
    };
    let cells = |s: &duel_scores::Score| {
        let c = duel_scores::cells(s, "Opal");
        format!(
            "Cells(against={}, result={}, aiSaw={}, theySaw={}, first={}, note={})",
            c.against,
            c.result,
            c.ai_saw,
            c.they_saw,
            c.first,
            or_null(c.note.as_ref())
        )
    };
    let pairing = |p: &duel_scores::Pairing| {
        let wins: Vec<String> = p.wins.iter().map(ToString::to_string).collect();
        format!("Pairing(names=[{}], wins=[{}], draws={}) {}", p.names.join(", "), wins.join(", "), p.draws, p.games())
    };
    let matches = |m: &duel_scores::MatchScore| {
        format!(
            "MatchScore(a={}, b={}, aWon={}, bWon={}, drawn={}, goingFirstWon={}, aDeck={}, bDeck={}) {}",
            m.a,
            m.b,
            m.a_won,
            m.b_won,
            m.drawn,
            m.going_first_won,
            m.a_deck,
            m.b_deck,
            m.played()
        )
    };
    let players = |r: &DuelResult| {
        let mut out: Vec<String> = [0, 1, 2].iter().map(|i| r.player(*i).to_string()).collect();
        out.extend(r.seats.iter().map(|s| s.engine().to_string()));
        out
    };
    json!({
        "scores": scores.iter().map(score).collect::<Vec<_>>(),
        "cells": scores.iter().map(cells).collect::<Vec<_>>(),
        "words": scores.iter().map(|s| duel_scores::words(s, "Ai")).collect::<Vec<_>>(),
        "person": Vec::from(["kai the made-up", " PERSON ONE ", "nobody"]
            .map(|p| duel_scores::summary(&all, Some(p), "Opal", false))),
        "summary": duel_scores::summary(&all, None, "Ai", false),
        "lounge": duel_scores::lounge(&all).iter().map(pairing).collect::<Vec<_>>(),
        "matches": duel_scores::ai_vs_ai(&all).iter().map(matches).collect::<Vec<_>>(),
        "players": all.iter().map(players).collect::<Vec<_>>(),
    })
}

/// `duel-records`.
pub fn duel_records(input: &Value) -> Value {
    match text(input, "op") {
        "of" => recorded(input),
        "printed" => printed(input),
        _ => counted(input),
    }
}
