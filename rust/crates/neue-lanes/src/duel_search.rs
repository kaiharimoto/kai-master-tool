//! The duel's search's lanes (R4.3): `search-moves`, `search-value`, `search-battle`, `search-turn`, `search-worlds`,
//! `search-versions`, `search-words`, `search-ladder` and `search-ratings`, in the shapes `ParityDuelSearch.kt` wrote Kotlin's answers.
//!
//! A table is handed over as a duel file and read back through the bench's kit, as the exporter reads it. The
//! ladder's games are replayed cue by cue: each of the port's players is cued through a door that answers from
//! Kotlin's record, and what it asks of the door is its answer.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::board::board_card::CardPosition;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::effects::card_script::{Ban, DeclareKind, Event, LevelChange, Negation, ProcKind};
use neue_core::duel::effects::fx_engine::{self, CANCEL, Cards, Chooser, Decision, FxMove, FxPlay, FxSource};
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_rules;
use neue_core::duel::effects::fx_state::{Deed, FxEvent, FxLink, FxState, FxTable, OptUse, Pending};
use neue_core::duel::effects::goldfish::end_board;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::goldfish::table_key::{Key, Options, TableKey};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader};
use neue_core::duel::mapper::board_read::{self, BoardTraits};
use neue_core::duel::mapper::map_moves;
use neue_core::duel::matches::{match_referee, match_table};
use neue_core::duel::record::duel_results;
use neue_core::duel::search::battle_plan;
use neue_core::duel::search::deciders;
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::ladder::greedy_player::GreedyPlayer;
use neue_core::duel::search::ladder::ladder::{self as ladder_of, LadderBook, LadderGame, LadderRoster};
use neue_core::duel::search::ladder::ladder_ratings::{self as ratings, LadderRating, LadderVerdict};
use neue_core::duel::search::play_around;
use neue_core::duel::search::regret::{self, Weighed};
use neue_core::duel::search::search_player::{self, SearchPlayer, Strength};
use neue_core::duel::search::search_version::{self, GateRecord, SearchVersion};
use neue_core::duel::search::search_words;
use neue_core::duel::search::seat_door::{Choose, CueKind, DoorPlayer, SeatDoor};
use neue_core::duel::search::seen::{self, Seen};
use neue_core::duel::search::table_cue;
use neue_core::duel::search::turn_line;
use neue_core::duel::search::turn_search::{Root, Settings, TurnOption, TurnSearch, TurnStep};
use neue_core::duel::search::turn_value::{Parts, TurnValue, ValueWeights};
use neue_core::duel::search::worlds::{self, Prior, Strategy, World};
use neue_core::duel::state::{DuelState, ResponseWindow, SeatState, UNTIL_TURN};
use neue_core::duel::verbs::DuelCatalog;
use neue_core::duel::view::DuelSight;
use neue_core::kotlinx;
use neue_parity::{Within, near};
use serde_json::{Map, Value, json};

use crate::effects::fx_el;

// ---- reading an input ---------------------------------------------------------------------------------------------

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text"))
}

fn num(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap_or_else(|| panic!("no number: {v}"))).expect("an Int")
}

fn int(input: &Value, key: &str) -> i32 {
    num(field(input, key))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not a flag"))
}

fn opt_int(v: &Value) -> Option<i32> {
    if v.is_null() { None } else { Some(num(v)) }
}

fn list<'a>(input: &'a Value, key: &str) -> &'a Vec<Value> {
    field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is no list"))
}

fn ints_of(v: &Value) -> Vec<i32> {
    v.as_array().unwrap_or_else(|| panic!("no list: {v}")).iter().map(num).collect()
}

fn strs_of(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("no list: {v}"))
        .iter()
        .map(|s| s.as_str().expect("text").to_string())
        .collect()
}

/// A double from its bits in hex.
fn double(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(v.as_str().expect("hex"), 16).expect("hex digits"))
}

// ---- packing, as the exporter packs ---------------------------------------------------------------------------

const MOST_NODES: usize = 400;
const MOST_PACKED: usize = 64;

fn nodes(v: &Value) -> usize {
    match v {
        Value::Object(m) => 1 + m.iter().map(|(_, v)| nodes(v)).sum::<usize>(),
        Value::Array(a) => 1 + a.iter().map(nodes).sum::<usize>(),
        _ => 1,
    }
}

fn packed(answer: Value) -> Value {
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

// ---- words, as the exporter writes them -----------------------------------------------------------------------

fn hex(x: f64) -> String {
    let bits = if x.is_nan() { 0x7ff8_0000_0000_0000 } else { x.to_bits() };
    format!("{bits:016x}")
}

fn mv(m: &FxMove) -> String {
    match m {
        FxMove::Activate { uid, effect } => format!("a{uid}:{effect}"),
        FxMove::NormalSummon { uid, set } => format!("{}{uid}", if *set { "s" } else { "n" }),
        FxMove::Procedure { uid, proc } => format!("p{uid}:{proc}"),
        FxMove::Phase(to) => format!("f{}", to.serial_name()),
        FxMove::Pass => "x".to_string(),
        FxMove::Resolve => "r".to_string(),
    }
}

fn join<T: ToString>(xs: &[T], by: &str) -> String {
    xs.iter().map(ToString::to_string).collect::<Vec<_>>().join(by)
}

fn answers(a: &[Vec<i32>]) -> String {
    a.iter().map(|x| join(x, ",")).collect::<Vec<_>>().join(";")
}

fn opt_word(n: Option<i32>, none: &str) -> String {
    n.map_or_else(|| none.to_string(), |n| n.to_string())
}

fn step(s: &TurnStep) -> String {
    match s {
        TurnStep::Move { seat, mv: m, answers: a, card } => {
            format!("M{seat}:{}:{}:{}", mv(m), answers(a), opt_word(*card, "-"))
        }
        TurnStep::Sets(uids) => format!("S{}", join(uids, ",")),
        TurnStep::Attack(st) => {
            format!("A{}>{}:{}", st.attack.attacker, opt_word(st.attack.target, "d"), st.actions.len())
        }
    }
}

pub(crate) fn root(r: &Root) -> String {
    match r {
        Root::Move(m) => format!("m:{}", mv(m)),
        Root::End(sets) => format!("e:{}", join(sets, ",")),
        Root::Battle => "b".to_string(),
        Root::LetGo => "l".to_string(),
        Root::Attack { attacker, target } => format!("t:{attacker}>{}", opt_word(*target, "d")),
    }
}

fn traits(b: &BoardTraits) -> String {
    join(&[b.interruptions, b.negates, b.removal, b.bodies, b.set, b.hand, b.gy, b.banished, b.hand_interruptions], ",")
}

fn parts(p: &Parts) -> String {
    format!(
        "{}|{}|{},{}",
        traits(&p.mine),
        join(&[p.their_bodies, p.their_interruptions, p.dealt, p.taken], ","),
        p.won,
        p.lost
    )
}

fn key_text(k: Key) -> String {
    format!("{:016x}:{:016x}", k.a.cast_unsigned(), k.b.cast_unsigned())
}

// ---- tables ---------------------------------------------------------------------------------------------------

thread_local! {
    static KIT: GoldfishKit = bench::kit();
}

fn kit() -> GoldfishKit {
    KIT.with(Clone::clone)
}

fn game_of(record: &str) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(record).expect("a duel")).expect("folds")
}

fn table_of(g: &DuelGame, kit: &GoldfishKit) -> FxTable {
    FxTable {
        state: g.state.clone(),
        fx: Rc::new(fx_fold::fold(&g.header, g.played(), &kit.book, &kit.facts, &g.state)),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: g.header.seed,
    }
}

fn record_text(g: &DuelGame) -> String {
    DuelCodec::encode(&g.record("", None, None, 0)).expect("writes")
}

fn state_sha(s: &DuelState) -> String {
    hex_text(&kotlinx::encode(s, &DuelCodec::JSON).expect("writes"))
}

// ---- search-moves -----------------------------------------------------------------------------------------------

/// The exporter's tape: every move played with each decision's first answer, each decision's answers noted.
fn tapes(t: &FxTable, kit: &GoldfishKit, seat: i32, moves: &[FxMove]) -> Value {
    struct Noting<'a> {
        options: &'a mut Options,
        key: &'a TableKey<'a>,
        kit: &'a GoldfishKit,
        t: &'a FxTable,
        seat: i32,
        asked: Vec<String>,
    }
    impl Chooser for Noting<'_> {
        fn choose(&mut self, d: &Decision) -> Vec<i32> {
            let (kit, t) = (self.kit, self.t);
            let inert = move |u: i32| kit.inert_uid(u, t);
            let opts = self.options.of(self.key, d, &inert);
            let a = opts.first().cloned().unwrap_or_else(|| CANCEL.to_vec());
            self.asked.push(format!(
                "{}{}@{}:{}",
                opts.iter().map(|o| join(o, ",")).collect::<Vec<_>>().join("/"),
                if Options::inert_use(d, &a, &inert) { "!" } else { "" },
                deciders::of(d, &self.t.state, self.seat),
                join(&deciders::first(d), ",")
            ));
            a
        }
        fn told(&mut self, d: &Decision, answer: &[i32]) {
            let (kit, t) = (self.kit, self.t);
            let inert = move |u: i32| kit.inert_uid(u, t);
            self.asked.push(format!(
                "told {}{}",
                join(answer, ","),
                if Options::inert_use(d, answer, &inert) { "!" } else { "" }
            ));
        }
    }
    let mut options = Options::new(false);
    let key = TableKey::new(t, false);
    let mut out = Vec::new();
    for m in moves {
        let mut noting = Noting { options: &mut options, key: &key, kit, t, seat, asked: Vec::new() };
        let p = fx_engine::play(t, seat, m, &mut noting);
        out.push(json!({ "move": mv(m), "asked": noting.asked, "done": matches!(p, FxPlay::Done(_)) }));
    }
    out.push(json!({ "truncated": options.truncated }));
    Value::Array(out)
}

/// `search-moves`, packed as the exporter packs it.
pub fn search_moves(input: &Value) -> Value {
    packed(search_moves_whole(input))
}

/// The exporter's decisions made by hand, in its order: `mine` a card of seat 0's, `theirs` one of seat 1's, `gone` no card's.
fn deciders_made(mine: i32, theirs: i32, gone: i32) -> Vec<Decision> {
    let src = |u: i32| Some(FxSource { uid: u, effect: "e1".into(), label: "".into() });
    let cards = |why: &str, among: Vec<i32>, min: i32, max: i32, effect: Option<FxSource>, by: Option<i32>| {
        let mut c = Cards::new(why, among, min, max);
        c.effect = effect;
        c.by = by;
        Decision::Cards(c)
    };
    let pend = |uid: i32| Pending {
        uid,
        card: fx_ref::ECHO,
        effect: "e1".into(),
        seat: 1,
        mandatory: false,
        event: FxEvent::of(Event::SentToGy, theirs, 1),
        last: true,
    };
    vec![
        cards("Up to", vec![5, 6, 7], 0, 2, None, None),
        cards("None there", Vec::new(), 0, 1, None, None),
        cards("Too few", vec![5], 2, 2, None, None),
        cards("Three", vec![5, 6, 7, 8], 3, 4, None, None),
        cards("Theirs, by you", vec![5, 6], 1, 1, src(theirs), Some(0)),
        cards("Theirs", vec![5, 6], 1, 1, src(theirs), None),
        cards("Gone", vec![5, 6], 1, 1, src(gone), None),
        Decision::Zone {
            among: Vec::new(),
            card: None,
            positions: Vec::new(),
            effect: src(theirs),
            closed: Vec::new(),
        },
        Decision::Position { card: mine, among: vec![CardPosition::FaceUpAtk, CardPosition::FaceUpDef], effect: None },
        Decision::Order { triggers: vec![pend(theirs), pend(mine)], labels: Vec::new(), by: Some(1) },
        Decision::Order { triggers: vec![pend(theirs)], labels: Vec::new(), by: None },
        Decision::YesNo { why: "Use?".to_string(), effect: src(theirs), by: None },
        Decision::YesNo { why: "Use?".to_string(), effect: src(theirs), by: Some(0) },
        Decision::Option { among: vec!["A".to_string(), "B".to_string()], effect: src(gone), by: None },
        Decision::Declare {
            kind: DeclareKind::Attribute,
            among: vec!["LIGHT".to_string()],
            effect: src(mine),
            open: false,
        },
    ]
}

fn search_moves_whole(input: &Value) -> Value {
    let kit = kit();
    let g = game_of(text(input, "record"));
    let t = table_of(&g, &kit);
    let open = fx_rules::open(&t);
    if text(input, "op") == "key" {
        let mut uids = t.state.cards.uids().to_vec();
        uids.sort_unstable();
        let mut out = Map::new();
        for ordered in [false, true] {
            let k = TableKey::new(&t, ordered);
            out.insert(
                (if ordered { "ordered" } else { "plain" }).to_string(),
                json!({
                    "text": hex_text(&k.build()),
                    "stored": key_text(k.stored()),
                    "key": key_text(k.key()),
                    "tokens": hex_text(&uids.iter().map(|u| k.token(*u)).collect::<Vec<_>>().join(";")),
                }),
            );
        }
        out.insert("inert".to_string(), json!(uids.iter().filter(|u| kit.inert_uid(**u, &t)).collect::<Vec<_>>()));
        let mut codes: Vec<i32> = uids.iter().filter_map(|u| t.state.card(*u).map(|c| c.code)).collect();
        codes.sort_unstable();
        codes.dedup();
        out.insert("known".to_string(), json!(codes.into_iter().filter(|c| kit.known(*c)).collect::<Vec<_>>()));
        return Value::Object(out);
    }
    if text(input, "op") == "deciders" {
        let uids = ints_of(&input["uids"]);
        let s = &t.state;
        let made: Vec<String> = deciders_made(uids[0], uids[1], uids[2])
            .iter()
            .map(|d| {
                let first: Vec<String> = deciders::first(d).iter().map(i32::to_string).collect();
                format!("{}@{}/{}", first.join(","), deciders::of(d, s, 0), deciders::of(d, s, 1))
            })
            .collect();
        return json!({ "decisions": made });
    }
    let seat = int(input, "seat");
    let plain = map_moves::distinct(&t, seat, open, false);
    let flipped = map_moves::distinct(&t, seat, !open, true);
    let sets = map_moves::set_choices(&t, &kit, seat);
    json!({
        "distinct": plain.iter().map(mv).collect::<Vec<_>>(),
        "flipped": flipped.iter().map(mv).collect::<Vec<_>>(),
        "sets": sets.ways.iter().map(|(s, table)| format!("{}={}", join(s, ","), key_text(TableKey::new(table, false).key()))).collect::<Vec<_>>(),
        "cut": sets.cut,
        "tapes": tapes(&t, &kit, seat, &plain),
    })
}

// ---- search-value -----------------------------------------------------------------------------------------------

fn weights_tried() -> Vec<(String, ValueWeights)> {
    let mut out = vec![("v0".to_string(), ValueWeights::default())];
    for s in search_version::steps().into_iter().take(8) {
        let w = search_version::apply(&search_version::v0(), &s, 2, 0).weights;
        out.push((s, w));
    }
    out.push((
        "odd".to_string(),
        ValueWeights {
            version: 0,
            interruptions: 0.1,
            negates: 0.7,
            bodies: 1.3,
            set: 2.9,
            hand: 0.3,
            hand_traps: 1.7,
            damage: 0.9,
            taken: 1.1,
            their_bodies: 0.3,
            their_interruptions: 7.0,
        },
    ));
    out
}

/// `search-value`, packed as the exporter packs it.
pub fn search_value(input: &Value) -> Value {
    packed(search_value_whole(input))
}

fn search_value_whole(input: &Value) -> Value {
    let tried = weights_tried();
    if input.get("op").and_then(Value::as_str) == Some("parts") {
        let m = ints_of(field(input, "mine"));
        let th = ints_of(field(input, "theirs"));
        let p = Parts {
            mine: BoardTraits {
                interruptions: m[0],
                negates: m[1],
                removal: m[2],
                bodies: m[3],
                set: m[4],
                hand: m[5],
                gy: m[6],
                banished: m[7],
                hand_interruptions: m[8],
                ..BoardTraits::default()
            },
            their_bodies: th[0],
            their_interruptions: th[1],
            dealt: th[2],
            taken: th[3],
            won: flag(input, "won"),
            lost: flag(input, "lost"),
        };
        return json!({
            "words": TurnValue::words(&p),
            "values": tried.iter().map(|(n, w)| format!("{n}={}", hex(TurnValue::new(*w).of(&p)))).collect::<Vec<_>>(),
        });
    }
    let kit = kit();
    let g = game_of(text(input, "record"));
    let t = table_of(&g, &kit);
    let seat = int(input, "seat");
    let fodder = ints_of(field(input, "fodder"));
    let p = TurnValue::default().parts(&t, seat, &fodder);
    json!({
        "parts": parts(&p),
        "words": TurnValue::words(&p),
        "theirs": traits(&board_read::of(&t, 1 - seat, &[])),
        "groups": end_board::groups(&t, seat).iter().map(|(k, (u, e))| format!("{k}={u}:{e}")).collect::<Vec<_>>(),
        "values": tried.iter().map(|(n, w)| format!("{n}={}", hex(TurnValue::new(*w).of_table(&t, seat, &fodder)))).collect::<Vec<_>>(),
    })
}

// ---- search-battle ------------------------------------------------------------------------------------------------

fn plan_value(s: &DuelState, seat: i32) -> f64 {
    let lp = s.seat(1 - seat).expect("two seats").lp;
    let count = |n: usize| f64::from(u32::try_from(n).expect("a few"));
    f64::from(8000 - lp) * 1.0 - count(battle_plan::monsters(s, 1 - seat).len()) * 250.0
        + count(battle_plan::monsters(s, seat).len()) * 100.0
        + count(s.attacks.len()) * 0.5
}

fn action_text(a: &neue_core::duel::action::DuelAction) -> String {
    kotlinx::encode(a, &DuelCodec::JSON).expect("writes")
}

/// `search-battle`, packed as the exporter packs it.
pub fn search_battle(input: &Value) -> Value {
    packed(search_battle_whole(input))
}

fn search_battle_whole(input: &Value) -> Value {
    let kit = kit();
    let g = game_of(text(input, "record"));
    let s = table_of(&g, &kit).state;
    let seat = int(input, "seat");
    let most = int(input, "most");
    let catalog: &dyn DuelCatalog = &kit.catalog;
    let attacks: Vec<Value> = battle_plan::attacks_now(&s, seat, catalog)
        .iter()
        .map(|st| {
            json!({
                "attack": format!("{}:{}>{}", st.attack.seat, st.attack.attacker, opt_word(st.attack.target, "d")),
                "actions": st.actions.iter().map(action_text).collect::<Vec<_>>(),
            })
        })
        .collect();
    let plan = battle_plan::best(&s, seat, catalog, &|x| plan_value(x, seat), most);
    let mine = battle_plan::monsters(&s, seat);
    let mut theirs: Vec<Option<i32>> = battle_plan::monsters(&s, 1 - seat).into_iter().map(Some).collect();
    theirs.push(None);
    let mut steps: Vec<String> = Vec::new();
    for a in &mine {
        for tgt in &theirs {
            let n = battle_plan::step(&s, seat, *a, *tgt, catalog)
                .map_or(-1, |st| i32::try_from(st.actions.len()).expect("a few"));
            steps.push(format!("{a}>{}={n}", opt_word(*tgt, "d")));
        }
    }
    json!({
        "monsters": battle_plan::monsters(&s, seat),
        "attacks": attacks,
        "plan": plan.steps.iter().map(|st| format!("{}>{}", st.attack.attacker, opt_word(st.attack.target, "d"))).collect::<Vec<_>>(),
        "value": hex(plan.value),
        "end": state_sha(&plan.end),
        "steps": steps,
    })
}

// ---- search-turn --------------------------------------------------------------------------------------------------

fn settings_of(ask: &Value) -> Settings {
    let hold = field(ask, "hold");
    Settings {
        budget: int(ask, "budget"),
        depth: int(ask, "depth"),
        answers: flag(ask, "answers"),
        soft: flag(ask, "soft"),
        hold: if hold.is_null() { None } else { Some(double(hold)) },
        ..Settings::default()
    }
}

fn option_el(o: &TurnOption) -> String {
    format!("{}={}|{}", root(&o.root), hex(o.value), o.steps.iter().map(step).collect::<Vec<_>>().join(" "))
}

/// `search-turn`, packed as the exporter packs it.
pub fn search_turn(input: &Value) -> Value {
    packed(search_turn_whole(input))
}

fn search_turn_whole(input: &Value) -> Value {
    let kit = kit();
    if text(input, "op") == "around" {
        let p = play_around::all().into_iter().find(|p| p.id == text(input, "id")).expect("a position");
        let mut search = TurnSearch::new(
            &kit,
            Settings { budget: 300, answers: true, soft: true, hold: Some(worlds::HOLD_BACK), ..Settings::default() },
        );
        let r = search.search(&p.table, 0, &[]);
        return json!({
            "about": p.about,
            "cards": [p.bait, p.key, p.answer],
            "bait": mv(&p.lead(p.bait)),
            "key": mv(&p.lead(p.key)),
            "steps": r.steps.iter().map(step).collect::<Vec<_>>(),
            "plays": [
                play_around::Position::plays(&r.steps, p.bait, 0),
                play_around::Position::plays(&r.steps, p.key, 0),
                play_around::Position::plays(&r.steps, p.answer, 1),
            ],
            "value": hex(r.value),
            "moves": r.moves,
            "complete": r.complete,
        });
    }
    let g = game_of(text(input, "record"));
    let t = table_of(&g, &kit).current();
    let seat = int(input, "seat");
    let settings = settings_of(field(input, "ask"));
    if text(input, "op") == "options" {
        let mut o = TurnSearch::new(&kit, settings);
        let opts = o.options(&t, seat, int(input, "decider"), &[]);
        return json!({
            "ways": opts.iter().map(option_el).collect::<Vec<_>>(),
            "complete": o.complete(),
            "moves": o.spent_moves(),
            "refused": o.prior_refused(),
        });
    }
    let mut search = TurnSearch::new(&kit, settings);
    let r = search.search(&t, seat, &[]);
    let line = turn_line::play(&g, &table_of(&g, &kit), seat, &r.steps, None);
    let same = line.problem.is_none()
        && r.end.as_ref().is_some_and(|e| TableKey::new(&line.table, false).key() == TableKey::new(e, false).key());
    json!({
        "steps": r.steps.iter().map(step).collect::<Vec<_>>(),
        "value": hex(r.value),
        "parts": r.parts.as_ref().map(parts),
        "end": r.end.as_ref().map(|e| key_text(TableKey::new(e, false).key())),
        "complete": r.complete,
        "moves": r.moves,
        "positions": r.positions,
        "played": hex_text(&record_text(&line.game)),
        "problem": line.problem,
        "same": same,
    })
}

// ---- search-worlds ------------------------------------------------------------------------------------------------

pub(crate) fn prior_of(v: &Value) -> Prior {
    match v {
        Value::String(s) if s == "blank" => Prior::Blank,
        Value::Array(strategies) => Prior::Field(
            strategies
                .iter()
                .map(|s| Strategy {
                    share: double(field(s, "share")),
                    lists: list(s, "lists").iter().map(ints_of).collect(),
                })
                .collect(),
        ),
        Value::Object(m) if m.contains_key("main") => {
            Prior::Decklist { main: ints_of(field(v, "main")), extra: ints_of(field(v, "extra")) }
        }
        Value::Object(_) => Prior::Interaction(
            list(v, "interaction")
                .iter()
                .map(|pair| {
                    let pair = pair.as_array().expect("a pair");
                    (num(&pair[0]), double(&pair[1]))
                })
                .collect(),
        ),
        other => panic!("no prior: {other}"),
    }
}

fn world_el(w: &World) -> String {
    let cards: Vec<String> = w
        .game
        .state
        .cards
        .values()
        .map(|c| format!("{}={}{}", c.uid, c.code, if c.extra_deck { "x" } else { "" }))
        .collect();
    format!(
        "{}:{}:{}:{}:{}:{}",
        w.k,
        hex(w.weight),
        w.held_back,
        join(&w.guessed, ","),
        hex_text(&cards.join(";")),
        state_sha(&w.game.state)
    )
}

fn weighed_el(w: &Weighed) -> String {
    format!(
        "{}={},{},{},{}",
        regret::key(&w.root),
        hex(w.regret),
        hex(w.mean),
        w.worlds,
        w.values.iter().map(|(a, b)| format!("{}/{}", hex(*a), hex(*b))).collect::<Vec<_>>().join(";")
    )
}

fn fx_text(fx: &neue_core::duel::effects::fx_state::FxState) -> String {
    Value::Object(fx_el(fx)).to_string()
}

fn root_of(v: &Value) -> Root {
    match text(v, "t") {
        "move" => Root::Move(move_of(field(v, "move"))),
        "end" => Root::End(ints_of(field(v, "sets"))),
        "battle" => Root::Battle,
        "letgo" => Root::LetGo,
        "attack" => Root::Attack { attacker: int(v, "attacker"), target: opt_int(field(v, "target")) },
        other => panic!("no root {other}"),
    }
}

pub(crate) fn move_of(v: &Value) -> FxMove {
    match text(v, "t") {
        "activate" => FxMove::Activate { uid: int(v, "uid"), effect: text(v, "effect").into() },
        "normal" => FxMove::NormalSummon { uid: int(v, "uid"), set: flag(v, "set") },
        "proc" => FxMove::Procedure { uid: int(v, "uid"), proc: int(v, "proc") },
        "phase" => FxMove::Phase(
            DuelPhase::ENTRIES[DuelPhase::NAMES.iter().position(|n| *n == text(v, "to")).expect("a phase")],
        ),
        "pass" => FxMove::Pass,
        "resolve" => FxMove::Resolve,
        other => panic!("no move {other}"),
    }
}

/// `search-worlds`, packed as the exporter packs it.
pub fn search_worlds(input: &Value) -> Value {
    packed(search_worlds_whole(input))
}

/// The exporter's engine state made by hand, every field the cut reads holding each of `uids`.
fn cut_fx(s: &DuelState, uids: &[i32]) -> FxState {
    let code = |u: i32| s.card(u).map_or(0, |c| c.code);
    let mut fx = FxState::new();
    fx.uses = uids
        .iter()
        .map(|u| OptUse {
            seat: 0,
            card: code(*u),
            effect: "e1".into(),
            key: format!("k{u}"),
            uid: *u,
            life: 1,
            turn: 4,
            duel: false,
            link: None,
            refunds: false,
        })
        .collect();
    fx.summoned = uids.iter().map(|u| (*u, ProcKind::Normal)).collect();
    fx.sent = uids.iter().copied().collect();
    fx.set_cards = uids.iter().copied().collect();
    fx.deeds =
        uids.iter().map(|u| Deed { seat: 0, uid: *u, ban: Ban::NormalSummon, extra: false, link: None }).collect();
    fx.links = vec![FxLink {
        link: 1,
        seat: 0,
        uid: uids[0],
        card: code(uids[0]),
        effect: "e1".into(),
        speed: 1,
        bound: vec![("t".into(), uids.to_vec()), ("self".into(), vec![uids[1]])].into(),
        effect_negated: false,
        script: "".into(),
        verified: false,
        lives: BTreeMap::new(),
        declared: Vec::new().into(),
        life: 0,
    }]
    .into();
    fx.pending = uids
        .iter()
        .map(|u| Pending {
            uid: *u,
            card: code(*u),
            effect: "e1".into(),
            seat: 0,
            mandatory: false,
            event: FxEvent::of(Event::SentToGy, *u, 0),
            last: true,
        })
        .collect();
    fx.levels = uids
        .iter()
        .map(|u| LevelChange { uid: *u, life: 1, to: Some(4), by: None, until: UNTIL_TURN.to_string() })
        .collect();
    fx.negated = uids.iter().map(|u| Negation { uid: *u, life: 1, until: UNTIL_TURN.to_string() }).collect();
    fx.proper = uids.iter().copied().collect();
    fx.lives = uids.iter().map(|u| (*u, 2)).collect();
    fx
}

/// How a game ends, on the exporter's table changed by hand: each way solo or not, who conceded, each seat's LP.
fn ends(input: &Value) -> Value {
    let g = game_of(text(input, "record"));
    let made: Vec<String> = list(input, "ways")
        .iter()
        .map(|w| {
            let w = ints_of(w);
            let mut s = (*g.state).clone();
            s.solo = w[0] == 1;
            s.conceded = (w[1] >= 0).then_some(w[1]);
            let mut seats: Vec<Rc<SeatState>> = (*s.seats).clone();
            for (i, x) in seats.iter_mut().enumerate() {
                Rc::make_mut(x).lp = if i == 0 { w[2] } else { w[3] };
            }
            s.seats = Rc::new(seats);
            let e = duel_results::ending(&s)
                .map_or_else(|| "on".to_string(), |(who, how)| format!("{}:{how}", opt_word(who, "-")));
            let (who, how) = match_referee::limit(&s);
            format!("{e} / {}:{how}", opt_word(who, "-"))
        })
        .collect();
    json!({ "ends": made })
}

fn search_worlds_whole(input: &Value) -> Value {
    let op = text(input, "op");
    if op == "cut" {
        let g = game_of(text(input, "record"));
        let fx = cut_fx(&g.state, &ints_of(field(input, "uids")));
        let viewer = field(input, "viewer").as_i64().map(|v| i32::try_from(v).expect("a seat"));
        return json!({ "fx": fx_text(&seen::cut(&fx, &g.state, viewer)) });
    }
    if op == "choose" {
        let ways: Vec<Weighed> = list(input, "ways")
            .iter()
            .map(|w| Weighed {
                root: root_of(field(w, "root")),
                regret: double(field(w, "regret")),
                mean: double(field(w, "mean")),
                worlds: int(w, "worlds"),
                values: Vec::new(),
            })
            .collect();
        let searched = int(input, "searched");
        return json!({
            "first": regret::choose(&ways, searched, false).map(|w| regret::key(&w.root)),
            "canonical": regret::choose(&ways, searched, true).map(|w| regret::key(&w.root)),
            "keys": ways.iter().map(|w| regret::key(&w.root)).collect::<Vec<_>>(),
        });
    }
    let kit = kit();
    let g = game_of(text(input, "record"));
    let seat = int(input, "seat");
    match op {
        "seen" => {
            let seen = Seen::of(&g, seat, &kit, text(input, "knows"));
            json!({
                "seed": seen.seed.to_string(),
                "view": hex_text(&kotlinx::encode(seen.view(), &DuelCodec::JSON).expect("writes")),
                "fx": hex_text(&fx_text(&seen.fx)),
                "passes": seen.passes.iter().map(|m| {
                    let hands: Vec<String> = m.view.seats.iter().map(|s| s.hand.len().to_string()).collect();
                    format!("{}/[{}]", hex_text(&fx_text(&m.fx)), hands.join(", "))
                }).collect::<Vec<_>>(),
            })
        }
        "worlds" => {
            let seen = Seen::of(&g, seat, &kit, "self");
            let prior = prior_of(field(input, "prior"));
            let ws = worlds::deal(&seen, &prior, 3, &kit, double(field(input, "hold")));
            json!({
                "worlds": ws.iter().map(world_el).collect::<Vec<_>>(),
                "held": ws.iter().map(|w| worlds::held_back(&seen, &w.guessed, &kit)).collect::<Vec<_>>(),
            })
        }
        _ => {
            let seen = Seen::of(&g, seat, &kit, "self");
            let prior = if flag(input, "bench") { bench::prior() } else { Prior::Blank };
            let chance = flag(input, "chance");
            let ask = regret::Ask { chance, canonical: chance, ..regret::Ask::new(3, 150) };
            let d = regret::decide(&seen, &prior, &kit, &ask);
            json!({
                "choice": d.choice.as_ref().map(weighed_el),
                "all": d.all.iter().map(weighed_el).collect::<Vec<_>>(),
                "lines": d.lines.iter().map(|(k, o)| format!("{k}={}", option_el(o))).collect::<Vec<_>>(),
                "complete": d.complete,
                "moves": d.moves,
                "worlds": d.worlds.iter().map(|w| format!("{}:{}:{}", w.k, hex(w.weight), w.held_back)).collect::<Vec<_>>(),
            })
        }
    }
}

// ---- search-versions ----------------------------------------------------------------------------------------------

fn weights_text(w: &ValueWeights) -> String {
    let mut parts = vec![w.version.to_string()];
    for x in [
        w.interruptions,
        w.negates,
        w.bodies,
        w.set,
        w.hand,
        w.hand_traps,
        w.damage,
        w.taken,
        w.their_bodies,
        w.their_interruptions,
    ] {
        parts.push(hex(x));
    }
    parts.join(",")
}

fn weights_of(text: &str) -> ValueWeights {
    let p: Vec<&str> = text.split(',').collect();
    let d = |i: usize| f64::from_bits(u64::from_str_radix(p[i], 16).expect("hex"));
    ValueWeights {
        version: neue_core::kotlin::to_int_or_null(p[0]).expect("a version"),
        interruptions: d(1),
        negates: d(2),
        bodies: d(3),
        set: d(4),
        hand: d(5),
        hand_traps: d(6),
        damage: d(7),
        taken: d(8),
        their_bodies: d(9),
        their_interruptions: d(10),
    }
}

fn version_el(v: &SearchVersion) -> String {
    let verdict = v.verdict.as_ref().map_or_else(
        || "-".to_string(),
        |g| format!("{}/{}/{}/{}/{}/{}/{}/{}", g.wins, g.losses, g.ties, hex(g.p), hex(g.bar), g.pass, g.bench, g.at),
    );
    [
        v.n.to_string(),
        v.name(),
        weights_text(&v.weights),
        hex(v.hold),
        v.chance.to_string(),
        opt_word(v.parent, "-"),
        v.source.clone(),
        v.step.clone().unwrap_or_else(|| "-".to_string()),
        v.note.clone(),
        verdict,
        v.at.to_string(),
        v.ties.clone(),
    ]
    .join("|")
}

fn version_of(v: &Value) -> SearchVersion {
    let verdict = field(v, "verdict");
    SearchVersion {
        n: int(v, "n"),
        weights: weights_of(text(v, "weights")),
        hold: double(field(v, "hold")),
        chance: flag(v, "chance"),
        parent: opt_int(field(v, "parent")),
        source: text(v, "source").to_string(),
        step: field(v, "step").as_str().map(str::to_string),
        note: text(v, "note").to_string(),
        verdict: if verdict.is_null() {
            None
        } else {
            Some(GateRecord {
                wins: int(verdict, "wins"),
                losses: int(verdict, "losses"),
                ties: int(verdict, "ties"),
                p: double(field(verdict, "p")),
                bar: double(field(verdict, "bar")),
                pass: flag(verdict, "pass"),
                bench: text(verdict, "bench").to_string(),
                at: field(verdict, "at").as_i64().expect("a time"),
                pairing: match_table::PAIRING,
            })
        },
        at: field(v, "at").as_i64().expect("a time"),
        ties: text(v, "ties").to_string(),
    }
}

/// `search-versions`, packed as the exporter packs it.
pub fn search_versions(input: &Value) -> Value {
    packed(search_versions_whole(input))
}

fn search_versions_whole(input: &Value) -> Value {
    match text(input, "op") {
        "built" => json!({
            "versions": search_version::built_in().iter().map(version_el).collect::<Vec<_>>(),
            "steps": search_version::steps(),
            "strengths": ([Strength::Fast, Strength::Strong, Strength::Max]).iter().map(|s| {
                format!("{}:{}:{}:{}", s.name(), s.moves(), s.worlds(), s.label())
            }).collect::<Vec<_>>(),
            "of": (["fast", "strong", "max", "", "Fast"]).iter().map(|x| Strength::of(x).name()).collect::<Vec<_>>(),
            "names": ([0, 1, 7, -2]).iter().map(|n| search_player::name(*n)).collect::<Vec<_>>(),
            "next": search_version::tuning_next(&search_version::built_in(), 9).map(|v| version_el(&v)),
            "canonical": version_el(&search_version::canonical_ties(&search_version::v1(), 4, 5)),
        }),
        "apply" => {
            let from = version_of(field(input, "from"));
            let mut steps = search_version::steps();
            steps.extend(["hold", "damage", "nothing up", ""].iter().map(|s| (*s).to_string()));
            json!({ "steps": steps.iter().map(|s| version_el(&search_version::apply(&from, s, 11, 3))).collect::<Vec<_>>() })
        }
        "file" => {
            let v = search_version::decode(text(input, "text"));
            json!({ "version": v.as_ref().map(version_el), "written": v.as_ref().map(|v| search_version::encode(v).expect("it writes")) })
        }
        _ => {
            let files: Vec<SearchVersion> = list(input, "files").iter().map(version_of).collect();
            let all = search_version::all(&files);
            let tried = if flag(input, "tried") {
                let mut t = all.clone();
                t.push(search_version::apply(&search_version::in_use(&all), "interruptions up", 20, 0));
                t
            } else {
                all.clone()
            };
            json!({
                "all": all.iter().map(version_el).collect::<Vec<_>>(),
                "inUse": version_el(&search_version::in_use(&all)),
                "anew": search_version::asked_anew(&all, 1).map(|v| version_el(&v)),
                "next": search_version::next(&all),
                "attempts": all.iter().map(|v| search_version::attempts(v, &all)).collect::<Vec<_>>(),
                "tuning": search_version::tuning_next(&tried, 1).map(|v| version_el(&v)),
            })
        }
    }
}

// ---- search-words -------------------------------------------------------------------------------------------------

/// `search-words`, packed as the exporter packs it.
pub fn search_words(input: &Value) -> Value {
    let kit = kit();
    let g = game_of(text(input, "record"));
    let s = table_of(&g, &kit).current().state;
    let ways: Vec<Root> = list(input, "ways").iter().map(root_of).collect();
    let mut out = serde_json::Map::new();
    for seat in 0..2 {
        let said = |kit: Option<&GoldfishKit>, catalog: &GoldfishKit, secret: i64| -> Value {
            ways.iter().map(|w| search_words::root(w, &s, seat, &catalog.catalog, kit, secret)).collect()
        };
        out.insert(format!("seat {seat}"), said(Some(&kit), &kit, g.header.seed));
        out.insert(format!("seat {seat}, no kit"), said(None, &kit, 0));
    }
    packed(Value::Object(out))
}

// ---- table-cue ----------------------------------------------------------------------------------------------------

/// `table-cue`: what waits on each seat, by its Kotlin name.
pub fn table_cues(input: &Value) -> Value {
    let kit = kit();
    let t = table_of(&game_of(text(input, "record")), &kit);
    let mut s = (*t.state).clone();
    let window = list_or_none(input, "window");
    s.window = window.map(|w| ResponseWindow { opener: w[0], responder: w[1], entry: 0, what: String::new() });
    s.solo |= flag(input, "solo");
    let t = FxTable { state: Rc::new(s), ..t };
    (0..2).map(|seat| table_cue::of(&t, seat).map_or("-", CueKind::name)).collect()
}

/// Whole numbers, where there are any.
fn list_or_none(v: &Value, key: &str) -> Option<Vec<i32>> {
    let held = field(v, key).as_array()?;
    Some(held.iter().map(|n| i32::try_from(n.as_i64().expect("a number")).expect("an Int")).collect())
}

// ---- search-ladder ------------------------------------------------------------------------------------------------

/// A point of a game: where its log stood, and the window the table held.
#[derive(Clone)]
struct Point {
    cursor: usize,
    window: Option<ResponseWindow>,
}

fn point_of(v: &Value) -> Point {
    let w = field(v, "window");
    Point {
        cursor: usize::try_from(int(v, "cursor")).expect("not below 0"),
        window: if w.is_null() {
            None
        } else {
            Some(ResponseWindow {
                opener: int(w, "opener"),
                responder: int(w, "responder"),
                entry: int(w, "entry"),
                what: text(w, "what").to_string(),
            })
        },
    }
}

/// The whole game: its header and log, read once, and each point rebuilt from them.
struct Log {
    header: DuelHeader,
    full: DuelGame,
    floor: usize,
}

impl Log {
    fn at(&self, p: &Point) -> DuelGame {
        let entries = self.full.entries[..p.cursor].to_vec();
        let state = self.full.state_at(p.cursor).expect("a log the physics reads");
        let mut state = (*state).clone();
        state.window.clone_from(&p.window);
        let state = Rc::new(state);
        DuelGame { header: self.header.clone(), entries, cursor: p.cursor, state, floor: self.floor }
    }
}

/// A door that answers from Kotlin's record: each call takes the next reply, and the table stands where it said.
struct Replay<'a> {
    seat: i32,
    kind: CueKind,
    kit: &'a GoldfishKit,
    log: &'a Log,
    point: Point,
    game: Option<DuelGame>,
    replies: &'a [Value],
    next: usize,
    calls: Rc<RefCell<Vec<String>>>,
}

/// What a reply says: made, the engine asked, and where the table stood after.
struct Reply {
    ok: bool,
    ran: bool,
    at: Option<Point>,
}

impl Replay<'_> {
    fn game(&mut self) -> DuelGame {
        if self.game.is_none() {
            self.game = Some(self.log.at(&self.point));
        }
        self.game.clone().expect("just made")
    }

    fn take(&mut self) -> Reply {
        let Some(r) = self.replies.get(self.next) else { return Reply { ok: false, ran: false, at: None } };
        self.next += 1;
        Reply { ok: flag(r, "ok"), ran: flag(r, "ran"), at: Some(point_of(field(r, "at"))) }
    }

    fn moved(&mut self, r: &Reply) {
        if let Some(p) = &r.at {
            self.point = p.clone();
            self.game = None;
        }
    }
}

/// `MatchTable.seenCodes`: the codes of a card choice's cards `seat` may see, none for the rest.
fn seen_codes(d: &Decision, s: &DuelState, seat: i32) -> Vec<Option<i32>> {
    let Decision::Cards(c) = d else { return Vec::new() };
    c.among
        .iter()
        .map(|u| {
            let card = s.card(*u)?;
            (card.token || DuelSight::sees(s, *u, Some(seat)) || (c.hidden && card.owner == seat)).then_some(card.code)
        })
        .collect()
}

impl SeatDoor for Replay<'_> {
    fn seat(&self) -> i32 {
        self.seat
    }

    fn kind(&self) -> CueKind {
        self.kind
    }

    fn kit(&self) -> &GoldfishKit {
        self.kit
    }

    fn waits_on_other(&self) -> bool {
        self.point.window.as_ref().is_some_and(|w| w.opener == self.seat)
    }

    fn seen(&mut self) -> Seen {
        let g = self.game();
        Seen::of(&g, self.seat, self.kit, "self")
    }

    fn engine(&mut self, m: &FxMove, choose: &mut dyn Choose) -> Option<String> {
        struct Table<'c> {
            seat: i32,
            s: Rc<DuelState>,
            choose: &'c mut dyn Choose,
            answers: Vec<String>,
        }
        impl Chooser for Table<'_> {
            fn choose(&mut self, d: &Decision) -> Vec<i32> {
                if deciders::of(d, &self.s, self.seat) != self.seat {
                    return deciders::first(d);
                }
                let cards = seen_codes(d, &self.s, self.seat);
                let a = self.choose.choose(d, &cards);
                let shown: Vec<String> =
                    cards.iter().map(|c| c.map_or_else(|| "?".to_string(), |c| c.to_string())).collect();
                self.answers.push(format!("{}<{}", join(&a, ","), shown.join(",")));
                a
            }
        }
        let reply = self.take();
        let mut answers = Vec::new();
        if reply.ran {
            let g = self.game();
            let s = g.state.clone();
            let t = FxTable {
                state: s.clone(),
                fx: Rc::new(fx_fold::fold(&g.header, g.played(), &self.kit.book, &self.kit.facts, &s)),
                book: self.kit.book.clone(),
                facts: self.kit.facts.clone(),
                seed: g.header.seed,
            }
            .current();
            let mut table = Table { seat: self.seat, s, choose, answers: Vec::new() };
            let _ = fx_engine::play(&t, self.seat, m, &mut table);
            answers = table.answers;
        }
        self.calls.borrow_mut().push(format!("engine {} {}", mv(m), answers.join(" ")));
        self.moved(&reply);
        if reply.ok { None } else { Some("refused".to_string()) }
    }

    fn ops(&mut self, ops: &[&str]) -> (String, bool) {
        self.calls.borrow_mut().push(format!("ops {}", ops.join("|")));
        let reply = self.take();
        self.moved(&reply);
        (String::new(), !reply.ok)
    }

    fn settle(&mut self) -> bool {
        self.calls.borrow_mut().push("settle".to_string());
        let reply = self.take();
        self.moved(&reply);
        reply.ok
    }
}

pub(crate) fn decision_text(d: &regret::Decision) -> String {
    format!(
        "decide {} all {} lines {} moves {} complete {}",
        d.choice.as_ref().map_or_else(|| "none".to_string(), weighed_el),
        d.all.len(),
        join(&d.lines.iter().map(|(k, _)| *k).collect::<Vec<_>>(), ","),
        d.moves,
        d.complete
    )
}

/// A player of the ladder's, as the exporter makes it: its effort cut by a count of its checks a decision.
fn player_of(id: &str, checks: i32, calls: &Rc<RefCell<Vec<String>>>) -> Box<dyn DoorPlayer> {
    let count = Rc::new(Cell::new(0_i32));
    let c = count.clone();
    let cancelled: Rc<dyn Fn() -> bool> = Rc::new(move || {
        c.set(c.get() + 1);
        c.get() > checks
    });
    let noted = calls.clone();
    let decided: search_player::Decided = Box::new(move |d, _| {
        count.set(0);
        noted.borrow_mut().push(decision_text(d));
    });
    let field_prior: Rc<dyn Fn(&Seen) -> Prior> = Rc::new(|_| bench::prior());
    match id {
        ladder_of::GREEDY => Box::new(GreedyPlayer),
        ladder_of::BLANK_FAST => Box::new(SearchPlayer::new(
            Rc::new(|_| Prior::Blank),
            Strength::Fast,
            cancelled,
            search_version::v0(),
            decided,
        )),
        ladder_of::FAST => {
            Box::new(SearchPlayer::new(field_prior, Strength::Fast, cancelled, search_version::v0(), decided))
        }
        ladder_of::STRONG => {
            Box::new(SearchPlayer::new(field_prior, Strength::Strong, cancelled, search_version::v0(), decided))
        }
        ladder_of::V1_FAST => {
            Box::new(SearchPlayer::new(field_prior, Strength::Fast, cancelled, search_version::v1(), decided))
        }
        other => panic!("no ladder player {other} in the lane"),
    }
}

/// `search-ladder`: every cue of a game replayed through Kotlin's record, packed as the exporter packs it.
pub fn search_ladder(input: &Value) -> Value {
    packed(search_ladder_whole(input))
}

fn search_ladder_whole(input: &Value) -> Value {
    if input.get("op").and_then(Value::as_str) == Some("ends") {
        return ends(input);
    }
    let kit = kit();
    let full = game_of(text(input, "record"));
    let log = Log { header: full.header.clone(), floor: usize::try_from(int(input, "floor")).expect("a floor"), full };
    let checks = int(input, "checks");
    let calls: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let mut players: Vec<Box<dyn DoorPlayer>> =
        strs_of(field(input, "players")).iter().map(|id| player_of(id, checks, &calls)).collect();
    let mut cues = Vec::new();
    for c in list(input, "cues") {
        let seat = int(c, "seat");
        let kind = CueKind::of(text(c, "kind")).expect("a cue");
        let mut door = Replay {
            seat,
            kind,
            kit: &kit,
            log: &log,
            point: point_of(field(c, "at")),
            game: None,
            replies: list(c, "replies"),
            next: 0,
            calls: calls.clone(),
        };
        players[usize::try_from(seat).expect("a seat")].cue(&mut door);
        cues.push(json!(std::mem::take(&mut *calls.borrow_mut())));
    }
    let end = &log.full.state;
    let (winner, how) = duel_results::ending(end).unwrap_or_else(|| match_referee::limit(end));
    json!({ "cues": cues, "result": format!("{}:{how}:{}", opt_word(winner, "-"), end.turn) })
}

// ---- search-ratings -----------------------------------------------------------------------------------------------

/// The ratings' tolerance, declared before the lane first ran: a fit and a test through `exp` and `ln`.
const RATINGS: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn rating_el(r: &LadderRating) -> Value {
    json!({
        "player": r.player,
        "elo": near(r.elo, RATINGS),
        "low": near(r.low, RATINGS),
        "high": near(r.high, RATINGS),
        "games": r.games,
        "score": hex(r.score),
    })
}

fn verdict_el(v: &LadderVerdict) -> Value {
    json!({
        "counts": [v.seeds, v.wins, v.losses, v.ties],
        "p": near(v.p, RATINGS),
        "bar": hex(v.bar),
        "pass": v.pass,
        "why": v.why,
        "words": v.words(),
    })
}

fn game_in(v: &Value) -> LadderGame {
    LadderGame {
        seed: int(v, "seed"),
        players: strs_of(field(v, "players")),
        winner: opt_int(field(v, "winner")),
        how: text(v, "how").to_string(),
        turns: int(v, "turns"),
        bench: text(v, "bench").to_string(),
        at: 0,
        pairing: int(v, "pairing"),
    }
}

fn tuned() -> Vec<SearchVersion> {
    let v0 = search_version::v0();
    search_version::all(&[
        search_version::apply(&v0, "damage up", 2, 0),
        SearchVersion {
            verdict: Some(GateRecord {
                wins: 9,
                losses: 2,
                ties: 13,
                p: 0.03,
                bar: 0.05,
                pass: true,
                bench: String::new(),
                at: 0,
                pairing: match_table::PAIRING,
            }),
            ..search_version::apply(&v0, "hold down", 3, 0)
        },
        search_version::canonical_ties(&v0, 4, 0),
        SearchVersion {
            parent: Some(3),
            source: search_version::PROPOSED.to_string(),
            note: "  ".to_string(),
            ..SearchVersion::new(5)
        },
    ])
}

/// `search-ratings`, packed as the exporter packs it.
pub fn search_ratings(input: &Value) -> Value {
    packed(search_ratings_whole(input))
}

fn search_ratings_whole(input: &Value) -> Value {
    let kit = kit();
    let print = bench::print(&kit);
    match text(input, "op") {
        "bench" => json!({
            "print": print,
            "coverage": hex(bench::coverage(&kit)),
            "decks": bench::decks().iter().map(|d| format!("{}:{}:{}|{}", d.id, d.name, join(&d.main, ","), join(&d.extra, ","))).collect::<Vec<_>>(),
            "prior": prior_el(&bench::prior()),
            "seeds": ladder_of::seeds().iter().map(|s| format!("{}:{}:{}/{}", s.n, s.seed, s.decks.0, s.decks.1)).collect::<Vec<_>>(),
            "of": ([0, 1, 24, 25]).iter().map(|n| ladder_of::seed_of(*n).map_or_else(|| "-".to_string(), |s| s.seed.to_string())).collect::<Vec<_>>(),
        }),
        "roster" => {
            let versions: Vec<SearchVersion> = list(input, "versions").iter().map(version_of).collect();
            let roster = LadderRoster::new(versions);
            let mut ids: Vec<String> = roster.all().into_iter().map(|p| p.id).collect();
            ids.extend(
                ["search-v9/field/fast", "search-v/field/fast", "search-v01/field/fast", "nobody"]
                    .iter()
                    .map(|s| (*s).to_string()),
            );
            json!({
                "all": roster.all().iter().map(|p| format!("{}|{}|{}|{}", p.id, p.name, p.engine, p.model)).collect::<Vec<_>>(),
                "inUse": roster.in_use(),
                "questions": roster.questions().iter().map(|q| format!("{}|{}|{}|{}|{}", q.candidate, q.parent, q.label, q.gate, q.attempts)).collect::<Vec<_>>(),
                "pairs": roster.pairs().iter().map(|p| format!("{}|{}|{}", p.a, p.b, p.seeds)).collect::<Vec<_>>(),
                "make": ids.iter().map(|id| format!("{id}={}", roster.make(id).map_or_else(|| "-".to_string(), |p| p.engine()))).collect::<Vec<_>>(),
            })
        }
        "sign" => json!({ "p": near(ratings::sign_test(int(input, "wins"), int(input, "losses")), RATINGS) }),
        "book" => {
            let mut book = LadderBook::default();
            for g in list(input, "games") {
                book = book.with(game_in(g));
            }
            let roster = if flag(input, "tuned") { LadderRoster::new(tuned()) } else { LadderRoster::built_in() };
            let reading = ratings::reading(&book, &roster, &print);
            let ids = [ladder_of::GREEDY, ladder_of::FAST, ladder_of::BLANK_FAST];
            json!({
                "ratings": reading.ratings.iter().map(rating_el).collect::<Vec<_>>(),
                "verdicts": reading.verdicts.iter().map(|(q, v)| json!({ "q": q.label, "v": verdict_el(v) })).collect::<Vec<_>>(),
                "counts": [reading.games, reading.owed, reading.older],
                "overlaps": reading.ratings.windows(2).map(|w| format!("{}/{}={}", w[0].player, w[1].player, w[0].overlaps(&w[1]))).collect::<Vec<_>>(),
                "scores": book.games.iter().take(6).flat_map(|g| ids.iter().map(|p| g.score(p).map_or_else(|| "-".to_string(), hex)).collect::<Vec<_>>()).collect::<Vec<_>>(),
            })
        }
        "fit" => {
            let players = strs_of(field(input, "players"));
            let games: Vec<(String, String, f64)> = list(input, "games")
                .iter()
                .map(|g| {
                    let g = g.as_array().expect("a game");
                    (g[0].as_str().expect("a").to_string(), g[1].as_str().expect("b").to_string(), double(&g[2]))
                })
                .collect();
            json!({ "ratings": ratings::fit(&players, &games, "a").iter().map(rating_el).collect::<Vec<_>>() })
        }
        _ => {
            let m: Vec<Vec<f64>> = list(input, "m")
                .iter()
                .map(|row| row.as_array().expect("a row").iter().map(double).collect())
                .collect();
            json!({ "inverse": ratings::invert(&m).map(|inv| inv.iter().map(|row| row.iter().map(|x| hex(*x)).collect::<Vec<_>>()).collect::<Vec<_>>()) })
        }
    }
}

fn prior_el(p: &Prior) -> Value {
    match p {
        Prior::Blank => json!("blank"),
        Prior::Decklist { main, extra } => json!({ "main": main, "extra": extra }),
        Prior::Field(strategies) => {
            Value::Array(strategies.iter().map(|s| json!({ "share": hex(s.share), "lists": s.lists })).collect())
        }
        Prior::Interaction(chance) => {
            json!({ "interaction": chance.iter().map(|(k, v)| json!([k, hex(*v)])).collect::<Vec<_>>() })
        }
    }
}
