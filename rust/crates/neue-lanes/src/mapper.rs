//! Gameplay Mapper's lanes (R4.4): `mapper-run`, `mapper-library`, `mapper-stress`, `mapper-compare`, `mapper-puzzle` and `mapper-view`, in the shapes `ParityMapper.kt` wrote Kotlin's answers.
//!
//! A kit is the bench's less the scripts a case withholds, built from the reference cards on both sides, so a withheld
//! card is played as inert here as there.

use neue_core::duel::mapper::map_work::Crew;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use neue_core::ai::meta::field_profile::{CardCopies, FieldProfile, Opens, StrategyProfile};
use neue_core::ai::playbook::playbook::{Confidence, Going, Playbook};
use neue_core::ai::playbook::playbook_edits;
use neue_core::duel::ai::brief;
use neue_core::duel::effects::fx_engine::FxMove;
use neue_core::duel::effects::fx_fold;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::goldfish::deck::{GoldfishDeck, GoldfishReduce};
use neue_core::duel::effects::goldfish::goldfish_search::LineStep;
use neue_core::duel::effects::goldfish::kit::BLANK;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::goldfish::table_key::{Key, TableKey};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::mapper::board_library::{self, BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_query::{self, BoardFilter, BoardPreset, pareto};
use neue_core::duel::mapper::board_read::{self, BoardCards, BoardTraits};
use neue_core::duel::mapper::compare::ablation::{self, Copies};
use neue_core::duel::mapper::compare::deck_coverage::DeckCoverage;
use neue_core::duel::mapper::compare::field_hold::{self, FieldHold};
use neue_core::duel::mapper::compare::paired::{self, HandAnswer, Paired, Verdict};
use neue_core::duel::mapper::compare::ratio_search::{self, Call, Swap};
use neue_core::duel::mapper::compare::version_compare::{
    self, CompareAsk, CompareSetup, Comparison, DeckChange, MapCache,
};
use neue_core::duel::mapper::elite_archive::{self, EliteArchive, EliteAxis};
use neue_core::duel::mapper::map_deal::MapDeal;
use neue_core::duel::mapper::map_line::{MapLine, MapStep};
use neue_core::duel::mapper::map_replay::{self, Replay};
use neue_core::duel::mapper::map_search::{self, MapSearch};
use neue_core::duel::mapper::map_work::{MapEnd, MapPlan};
use neue_core::duel::mapper::mapper::{self, MapperRun, MapperSetup, RunPart};
use neue_core::duel::mapper::mapper_lines;
use neue_core::duel::mapper::mapper_report;
use neue_core::duel::mapper::mapper_view::{self, Density, Moment, Order};
use neue_core::duel::mapper::mapper_words;
use neue_core::duel::mapper::puzzle::board_goal::{self, BoardGoal};
use neue_core::duel::mapper::puzzle::map_puzzle::{self, MapPuzzle};
use neue_core::duel::mapper::puzzle::puzzle_solve;
use neue_core::duel::mapper::starter_odds;
use neue_core::duel::mapper::starter_table::{self, Row};
use neue_core::duel::mapper::stress::stress_deal::StressDeal;
use neue_core::duel::mapper::stress::stress_run;
use neue_core::duel::mapper::stress::stress_search::{self, StressResult, StressSearch, StressStep};
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet, StressSuite};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::turn_search::TurnStep;
use neue_core::duel::search::turn_value::{self, TurnValue};
use neue_core::model::card::CardId;
use neue_core::shootout::bench::shootout_results;
use neue_core::sync::sha256::hex_text;
use neue_parity::{Within, near};
use serde_json::{Value, json};

// ---- reading an input -----------------------------------------------------------------------------------------

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn num(v: &Value) -> i32 {
    i32::try_from(v.as_i64().unwrap_or_else(|| panic!("no number: {v}"))).expect("an Int")
}

fn int(input: &Value, key: &str) -> i32 {
    num(field(input, key))
}

fn long(input: &Value, key: &str) -> i64 {
    field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a Long"))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not a flag"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text"))
}

fn ints_of(v: &Value) -> Vec<i32> {
    v.as_array().unwrap_or_else(|| panic!("no list: {v}")).iter().map(num).collect()
}

fn ints(input: &Value, key: &str) -> Vec<i32> {
    ints_of(field(input, key))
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

fn join(v: &[i32], by: &str) -> String {
    v.iter().map(i32::to_string).collect::<Vec<_>>().join(by)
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

fn answers(a: &[Vec<i32>]) -> String {
    a.iter().map(|x| join(x, ",")).collect::<Vec<_>>().join(";")
}

fn traits(b: &BoardTraits) -> String {
    let mut out = join(
        &[b.interruptions, b.negates, b.removal, b.bodies, b.set, b.hand, b.gy, b.banished, b.hand_interruptions],
        ",",
    );
    for (k, v) in &b.through {
        out.push_str(&format!(";{k}={v}"));
    }
    out
}

fn cards(c: &BoardCards) -> String {
    board_read::text(c, &BoardTraits::default())
}

fn line_step(s: &LineStep) -> String {
    format!(
        "{}:{}:{}:{}:{}",
        s.seat,
        mv(&s.mv),
        answers(&s.answers),
        s.card.map_or("-".to_string(), |c| c.to_string()),
        join(&s.effects, ",")
    )
}

fn line(l: &MapLine) -> String {
    format!("{}@{}#{}", l.text(), l.deck, l.cost())
}

fn key_text(k: Key) -> String {
    format!("{}:{}", hex(f64::from_bits(k.a.cast_unsigned())), hex(f64::from_bits(k.b.cast_unsigned())))
}

// ---- kits and decks -------------------------------------------------------------------------------------------

thread_local! {
    static KITS: RefCell<BTreeMap<Vec<i32>, Rc<GoldfishKit>>> = const { RefCell::new(BTreeMap::new()) };
}

/// The bench's kit less the scripts of `withheld`.
pub fn kit_of(withheld: &[i32]) -> Rc<GoldfishKit> {
    let mut key = withheld.to_vec();
    key.sort_unstable();
    KITS.with(|k| {
        k.borrow_mut()
            .entry(key.clone())
            .or_insert_with(|| {
                let cards = fx_ref::cards();
                let scripts: Vec<_> =
                    cards.iter().filter_map(|c| fx_ref::script_of(c.id.0)).filter(|s| !key.contains(&s.card)).collect();
                Rc::new(GoldfishKit::of(&scripts, &cards))
            })
            .clone()
    })
}

fn deck_of(v: &Value) -> GoldfishDeck {
    GoldfishDeck {
        main: ints(v, "main"),
        extra: ints(v, "extra"),
        id: v.get("id").and_then(Value::as_str).map(ToString::to_string),
        fingerprint: text(v, "fingerprint").to_string(),
        name: String::new(),
        also: Vec::new(),
        key_as: v.get("keyAs").map(ints_of),
    }
}

fn deal_of(v: &Value) -> MapDeal {
    MapDeal::new(ints(v, "hand"), flag(v, "first"), long(v, "seed"), ints(v, "fodder"))
}

fn deal_el(d: &MapDeal) -> Value {
    json!({ "hand": d.hand, "first": d.first, "seed": d.seed, "fodder": d.fodder })
}

// ---- mapper-run -----------------------------------------------------------------------------------------------

/// `mapper-run`: a map read whole, or runs folded into one library.
pub fn mapper_run(input: &Value) -> Value {
    packed(match text(input, "op") {
        "map" => map_case(input),
        "run" => run_case(input),
        "constants" => constants_case(),
        op => panic!("no such op {op}"),
    })
}

fn map_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let deal = deal_of(field(input, "deal"));
    let (budget, depth) = (int(input, "budget"), int(input, "depth"));
    let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
    let extra: Vec<i32> = deck.extra.iter().map(|c| kit.canonical(*c)).collect();
    let plan = MapPlan::new(main.clone(), extra.clone(), &kit, budget, depth, map_search::none());
    let t = deal.table(&main, &extra, &kit).expect("a deal the deck makes");
    let fodder = deal.fodder_uids(&t);
    let set = map_search::Settings {
        budget,
        depth,
        ordered: plan.ordered,
        zones_matter: plan.zones,
        trace: flag(input, "trace"),
        ..map_search::Settings::default()
    };
    let m = MapSearch::new(&kit, set).map(&t, &fodder);
    let ends: Vec<Value> = m
        .ends
        .iter()
        .map(|e| {
            json!({
                "key": e.key,
                "cards": cards(&e.cards),
                "traits": traits(&e.traits),
                "line": e.line.iter().map(line_step).collect::<Vec<_>>(),
                "sets": e.sets,
                "at": e.at,
                "kept": line(&MapLine::of(&deal, e, "")),
            })
        })
        .collect();
    let nodes: Vec<Value> = m
        .nodes
        .iter()
        .map(|n| {
            json!({
                "table": key_text(TableKey::new(&n.table, plan.ordered).key()),
                "seat": n.seat,
                "step": n.step,
                "moves": n.moves.iter().map(mv).collect::<Vec<_>>(),
                "reach": n.reach.iter().map(|r| r.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "order": deal.order(&main).expect("a deal the deck holds"),
        "fodder": fodder,
        "ordered": plan.ordered,
        "zones": plan.zones,
        "ends": ends,
        "complete": m.complete,
        "moves": m.moves,
        "positions": m.positions,
        "refused": m.prior_refused,
        "exact": m.reach_exact,
        "front": m.front(),
        "found": m.found().iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>(),
        "nodes": nodes,
    })
}

fn library_el(l: &BoardLibrary) -> Value {
    let boards: Vec<Value> = l
        .boards
        .iter()
        .map(|b| {
            json!({
                "key": b.key,
                "cards": cards(&b.cards),
                "traits": traits(&b.traits),
                "lines": b.lines.iter().map(line).collect::<Vec<_>>(),
                "starters": b.starters.iter().map(|s| join(s, ",")).collect::<Vec<_>>(),
                "found": b.found,
                "run": b.run,
                "stale": b.stale,
            })
        })
        .collect();
    json!({
        "deckId": l.deck_id,
        "deck": l.deck,
        "library": l.library,
        "first": l.first,
        "runs": l.runs,
        "keys": l.keys,
        "boards": boards,
    })
}

fn run_el(r: &MapperRun, ask: &[i32]) -> Value {
    let parts: Vec<String> = r
        .parts
        .iter()
        .map(|p| {
            let ends: Vec<String> = p.ends.iter().map(ToString::to_string).collect();
            format!(
                "{}+{}x{}>{}:{}:{}",
                join(&p.cards, ","),
                join(&p.fodder, ","),
                p.hands,
                ends.join(","),
                p.complete,
                p.moves
            )
        })
        .collect();
    let shares: Vec<String> = ask
        .iter()
        .map(|n| {
            let s = r.share(&|t| t.interruptions >= *n);
            let (lo, hi) = s.range();
            format!(
                "{n}:{}/{}={}:{}:{}",
                r.reaching(&|t| t.interruptions >= *n),
                s.of,
                hex(s.share()),
                hex(lo),
                hex(hi)
            )
        })
        .collect();
    json!({
        "deckId": r.deck_id,
        "deck": r.deck,
        "library": r.library,
        "first": r.first,
        "hands": r.hands,
        "seed": r.seed,
        "budget": r.budget,
        "deal": r.deal,
        "stopped": r.stopped,
        "moves": r.moves,
        "at": r.at,
        "traits": r.traits.iter().map(traits).collect::<Vec<_>>(),
        "added": r.added,
        "parts": parts,
        "dealt": r.dealt,
        "incomplete": r.incomplete(),
        "shares": shares,
        "atLeast": r.traits.iter().map(|t| { let s = r.at_least(t); format!("{}/{}", s.hits, s.of) }).collect::<Vec<_>>(),
        "stale": [r.stale(&r.deck, &r.library), r.stale(&format!("{}x", r.deck), &r.library)],
    })
}

fn run_case(input: &Value) -> Value {
    let now = long(input, "now");
    let mut lib = BoardLibrary::default();
    let mut out: Vec<Value> = Vec::new();
    for s in field(input, "setups").as_array().expect("setups") {
        let kit = kit_of(&ints(s, "withheld"));
        let deck = deck_of(field(s, "deck"));
        let setup = MapperSetup {
            first: flag(s, "first"),
            hands: int(s, "hands"),
            seed: long(s, "seed"),
            budget: int(s, "budget"),
            depth: int(s, "depth"),
            deal: int(s, "deal"),
            start: int(s, "start"),
            ..MapperSetup::new(deck.clone())
        };
        let plan = mapper::Plan::new(&setup, &kit);
        let reduce = GoldfishReduce::new(&kit, &GoldfishDeck::new(plan.main.clone(), plan.extra.clone()));
        let (run, after) = match s.get("stop") {
            None => mapper::run_here(&setup, &kit, &lib, now),
            Some(n) => {
                let most = num(n);
                let count = Rc::new(RefCell::new(0));
                let stop: Rc<dyn Fn() -> bool> = Rc::new(move || {
                    let mut c = count.borrow_mut();
                    *c += 1;
                    *c > most
                });
                mapper::run(&setup, &kit, &lib, &stop, now)
            }
        }
        .expect("a run the library takes");
        lib = after;
        let mut blanks: Vec<i32> = plan.main.clone();
        blanks.sort_unstable();
        blanks.dedup();
        blanks.retain(|c| reduce.blank(*c));
        out.push(json!({
            "ordered": plan.maps.ordered,
            "zones": plan.maps.zones,
            "dealt": plan.dealt,
            "deals": plan.deals.iter().map(deal_el).collect::<Vec<_>>(),
            "counts": plan.counts,
            "blanks": blanks,
            "scripts": mapper::scripts(&deck, &kit),
            "run": run_el(&run, &[1, 2]),
            "library": library_el(&lib),
        }));
    }
    json!({ "runs": out })
}

/// The Mapper's constants, each named where the port declares it.
fn constants_case() -> Value {
    use neue_core::duel::effects::goldfish::{hands, kit};
    use neue_core::duel::mapper::stress::stress_deal;
    use neue_core::world::hand_math;
    let ints: Vec<i64> = vec![
        i64::from(hands::DEAL),
        i64::from(kit::BLANK),
        i64::try_from(board_library::LINES).expect("a count"),
        i64::from(board_read::VERSION),
        i64::from(map_search::DEFAULT_BUDGET),
        i64::from(mapper::DESK_HANDS),
        i64::from(mapper::PHONE_HANDS),
        i64::from(mapper::MOST_HANDS),
        i64::from(starter_table::ORDER_SEEDS),
        i64::from(field_hold::DECK),
        i64::from(field_hold::OPENING),
        i64::try_from(ratio_search::MOST).expect("a count"),
        i64::from(ratio_search::HANDS),
        i64::try_from(ratio_search::CAP).expect("a count"),
        i64::from(version_compare::STRESS_BUDGET),
        i64::from(stress_run::BOARD_BUDGET),
        i64::try_from(stress_run::MOST_BOARDS).expect("a count"),
        i64::from(stress_search::DEFAULT_BUDGET),
        i64::from(stress_search::DEFAULT_DEPTH),
        i64::from(stress_search::THEM),
        i64::from(stress_search::YOU),
        i64::try_from(hand_math::MAX_SETS).expect("a count"),
    ];
    json!({
        "ints": ints,
        "doubles": [hex(field_hold::COPIES), hex(shootout_results::CALL_ALPHA)],
        "texts": [
            board_query::PERSON, board_query::AI, board_read::THROUGH, stress_deal::THEM, stress_search::DEFAULT_TRAIT, stress_suite::PERSON,
        ],
        "heads": board_read::HEADS,
        "better": board_read::MORE_IS_BETTER,
        "parts": elite_archive::PARTS.iter().map(|(a, b)| format!("{a}/{b}")).collect::<Vec<_>>(),
    })
}

// ---- mapper-library -------------------------------------------------------------------------------------------

fn strs_of(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap_or_else(|| panic!("no list: {v}"))
        .iter()
        .map(|s| s.as_str().expect("text").to_string())
        .collect()
}

fn double(v: &Value) -> f64 {
    f64::from_bits(u64::from_str_radix(v.as_str().expect("hex"), 16).expect("hex digits"))
}

fn cards_of(v: &Value) -> BoardCards {
    let a = v.as_array().expect("cards");
    BoardCards {
        monsters: ints_of(&a[0]),
        set_monsters: ints_of(&a[1]),
        spells: ints_of(&a[2]),
        set: ints_of(&a[3]),
        hand: ints_of(&a[4]),
        gy: ints_of(&a[5]),
        banished: ints_of(&a[6]),
        under: strs_of(&a[7]),
        lp: num(&a[8]),
        tokens: strs_of(&a[9]),
    }
}

fn traits_of(v: &Value) -> BoardTraits {
    let n = ints(v, "n");
    BoardTraits {
        interruptions: n[0],
        negates: n[1],
        removal: n[2],
        bodies: n[3],
        set: n[4],
        hand: n[5],
        gy: n[6],
        banished: n[7],
        hand_interruptions: n[8],
        through: field(v, "through").as_object().expect("through").iter().map(|(k, x)| (k.clone(), num(x))).collect(),
    }
}

fn line_of(v: &Value) -> MapLine {
    let steps = field(v, "steps")
        .as_array()
        .expect("steps")
        .iter()
        .map(|s| {
            let a = s.as_array().expect("a step");
            MapStep {
                seat: num(&a[0]),
                kind: a[1].as_str().expect("a kind").to_string(),
                uid: num(&a[2]),
                what: a[3].as_str().expect("what").to_string(),
                answers: a[4].as_array().expect("answers").iter().map(ints_of).collect(),
                card: if a[5].is_null() { None } else { Some(num(&a[5])) },
            }
        })
        .collect();
    MapLine { deal: deal_of(field(v, "deal")), steps, sets: ints(v, "sets"), deck: text(v, "deck").to_string() }
}

fn entry_of(v: &Value) -> BoardEntry {
    BoardEntry {
        key: text(v, "key").to_string(),
        cards: cards_of(field(v, "cards")),
        traits: traits_of(field(v, "traits")),
        lines: field(v, "lines").as_array().expect("lines").iter().map(line_of).collect(),
        starters: field(v, "starters").as_array().expect("starters").iter().map(ints_of).collect(),
        found: long(v, "found"),
        run: int(v, "run"),
        stale: flag(v, "stale"),
    }
}

fn library_of(v: &Value) -> BoardLibrary {
    BoardLibrary {
        deck_id: text(v, "deckId").to_string(),
        deck: text(v, "deck").to_string(),
        library: text(v, "library").to_string(),
        first: flag(v, "first"),
        runs: int(v, "runs"),
        keys: int(v, "keys"),
        boards: field(v, "boards").as_array().expect("boards").iter().map(entry_of).collect(),
        ..BoardLibrary::default()
    }
}

fn end_of(v: &Value) -> MapEnd {
    MapEnd {
        key: text(v, "key").to_string(),
        cards: cards_of(field(v, "cards")),
        traits: traits_of(field(v, "traits")),
        line: line_of(field(v, "line")),
        at: int(v, "at"),
    }
}

fn preset_of(v: &Value) -> BoardPreset {
    let filters = field(v, "filters")
        .as_array()
        .expect("filters")
        .iter()
        .map(|f| BoardFilter {
            head: text(f, "head").to_string(),
            min: f.get("min").map(double),
            max: f.get("max").map(double),
        })
        .collect();
    let weights = field(v, "weights")
        .as_array()
        .expect("weights")
        .iter()
        .map(|w| {
            let a = w.as_array().expect("a weight");
            (a[0].as_str().expect("a head").to_string(), double(&a[1]))
        })
        .collect::<Vec<_>>();
    let weights = neue_core::kotlinx::Map(weights);
    BoardPreset {
        id: text(v, "id").to_string(),
        name: text(v, "name").to_string(),
        filters,
        weights,
        uses: ints(v, "uses"),
        avoids: ints(v, "avoids"),
        stale: flag(v, "stale"),
        ..BoardPreset::default()
    }
}

/// `mapper-library`: the library's folds, queries, elites, the starter table and the starter odds.
pub fn mapper_library(input: &Value) -> Value {
    packed(match text(input, "op") {
        "fold" => fold_case(input),
        "query" => query_case(input),
        "elite" => elite_case(input),
        "starters" => starter_case(input),
        "odds" => odds_case(input),
        op => panic!("no such op {op}"),
    })
}

fn fold_case(input: &Value) -> Value {
    let lib = library_of(field(input, "library"));
    let ends: Vec<MapEnd> = field(input, "ends").as_array().expect("ends").iter().map(end_of).collect();
    let deal = deal_of(field(input, "deal"));
    let other = library_of(field(input, "other"));
    let rekey = library_of(field(input, "rekey"));
    let keys = |e: &[MapEnd]| e.iter().map(|x| x.key.clone()).collect::<Vec<_>>();
    let admitted = lib.admits(&ends, true);
    let second = MapDeal { first: false, ..deal.clone() };
    json!({
        "admits": keys(&admitted),
        "admitsAlone": keys(&lib.admits(&ends, false)),
        "added": library_el(&lib.add(&deal, &admitted, 5, 9).expect("a side the library takes")),
        "addedAll": library_el(&lib.add(&deal, &ends, 3, 4).expect("a side the library takes")),
        "refused": lib.add(&second, &ends, 3, 4).is_err(),
        "adopted": library_el(&lib.adopted(&["deck-a".to_string(), "x".to_string()], "deck-c")),
        "adoptedNot": library_el(&lib.adopted(&["deck-z".to_string()], "deck-c")),
        "rebased": library_el(&lib.rebased("deck-a", "lib-b")),
        "same": library_el(&lib.rebased("deck-a", "lib-a")),
        "through": library_el(&lib.through(&lib.boards[0].key, "z", 2)),
        "merged": library_el(&lib.merged(&other)),
        "mergedSide": library_el(&lib.merged(&BoardLibrary { first: false, ..other.clone() })),
        "rekeyed": library_el(&rekey.rekeyed()),
        "live": lib.live().iter().map(|b| b.key.clone()).collect::<Vec<_>>(),
        "byKey": lib.boards.iter().map(|b| lib.by_key(&b.key).expect("a board").key.clone()).collect::<Vec<_>>(),
        "judged": lib.boards.iter().map(|b| board_library::judged(&b.cards, &b.traits).iter().map(|x| hex(*x)).collect::<Vec<_>>().join(",")).collect::<Vec<_>>(),
        "field": lib.boards.iter().map(|b| cards(&board_library::field(&b.cards))).collect::<Vec<_>>(),
    })
}

fn query_case(input: &Value) -> Value {
    let lib = library_of(field(input, "library"));
    let presets: Vec<BoardPreset> =
        field(input, "presets").as_array().expect("presets").iter().map(preset_of).collect();
    let ranked: Vec<Vec<String>> = presets
        .iter()
        .map(|p| {
            board_query::rank(&lib.boards, p)
                .iter()
                .map(|x| {
                    let parts: Vec<String> = x.parts.iter().map(|(h, v)| format!("{h}={}", hex(*v))).collect();
                    format!(
                        "{}:{}:{}:{}:{}",
                        x.entry.key,
                        hex(x.score),
                        x.front,
                        parts.join(","),
                        x.unmeasured.join(",")
                    )
                })
                .collect()
        })
        .collect();
    let passes: Vec<Vec<String>> = presets
        .iter()
        .map(|p| lib.boards.iter().filter(|b| board_query::passes(b, p)).map(|b| b.key.clone()).collect())
        .collect();
    let pareto: Vec<Vec<String>> = presets.iter().map(|p| board_query::pareto(&lib.boards, &p.weights.0)).collect();
    let judged: Vec<Vec<f64>> = lib.boards.iter().map(|b| board_library::judged(&b.cards, &b.traits)).collect();
    let filters: Vec<String> = presets
        .iter()
        .flat_map(|p| p.filters.iter())
        .map(|f| lib.boards.iter().map(|b| if f.passes(&b.traits) { "1" } else { "0" }).collect::<String>())
        .collect();
    let heads: Vec<String> = lib
        .boards
        .iter()
        .map(|b| {
            let hs = b.traits.heads();
            let vals: Vec<String> = hs.iter().map(|h| b.traits.get(h).map_or("-".to_string(), hex)).collect();
            format!("{}={}", hs.join(","), vals.join(","))
        })
        .collect();
    json!({
        "ranked": ranked,
        "passes": passes,
        "pareto": pareto,
        "plainly": board_query::plainly_better(&lib.boards),
        "front": pareto::front(&judged),
        "filters": filters,
        "heads": heads,
    })
}

fn axes_of(v: &Value) -> Vec<EliteAxis> {
    if v.as_str() == Some("default") {
        return elite_archive::default_axes();
    }
    v.as_array()
        .expect("axes")
        .iter()
        .map(|a| {
            let a = a.as_array().expect("an axis");
            EliteAxis { head: a[0].as_str().expect("a head").to_string(), cap: num(&a[1]) }
        })
        .collect()
}

fn elite_case(input: &Value) -> Value {
    let lib = library_of(field(input, "library"));
    let axes = axes_of(field(input, "axes"));
    let a = EliteArchive::of(&lib, axes.clone());
    let mut after = EliteArchive::of(&lib, axes.clone());
    let offers: Vec<BoardEntry> = field(input, "offers").as_array().expect("offers").iter().map(entry_of).collect();
    let took: Vec<bool> = offers.iter().map(|o| after.offer(o)).collect();
    let filled =
        |x: &EliteArchive| x.filled().iter().map(|(c, e)| format!("{}={}", join(c, ","), e.key)).collect::<Vec<_>>();
    let possible: Vec<String> = [vec![0, 0, 0, 0], vec![1, 2, 0, 0], vec![5, 3, 1, 1], vec![2, 3, 1, 1]]
        .iter()
        .filter(|c| c.len() == axes.len())
        .map(|c| format!("{}={}", join(c, ","), a.possible(c)))
        .collect();
    json!({
        "filled": filled(&a),
        "size": a.size(),
        "coverage": hex(a.coverage()),
        "frontier": a.frontier().iter().map(|(c, s)| format!("{}={}", join(c, ","), s.iter().map(|x| join(x, ",")).collect::<Vec<_>>().join(";"))).collect::<Vec<_>>(),
        "cells": lib.boards.iter().map(|b| a.cell_of(b).map_or("-".to_string(), |c| join(&c, ","))).collect::<Vec<_>>(),
        "took": took,
        "filledAfter": filled(&after),
        "possible": possible,
    })
}

fn row_el(r: &Row) -> String {
    format!(
        "{}>{}:{}:{}:{}:{}:{}:{}",
        join(&r.cards, ","),
        r.ends.join(","),
        r.complete,
        r.moves,
        hex(r.odds),
        r.together.join(","),
        join(&r.fodder, ","),
        r.seeds
    )
}

fn starter_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let first = flag(input, "first");
    let pairs = flag(input, "pairs");
    let stop = input.get("stop").map(num);
    let count = Rc::new(RefCell::new(0));
    let cancelled: Rc<dyn Fn() -> bool> = Rc::new(move || {
        let Some(most) = stop else { return false };
        let mut c = count.borrow_mut();
        *c += 1;
        *c > most
    });
    let set = starter_table::Settings {
        first,
        seed: 3,
        budget: int(input, "budget"),
        pairs,
        with_fodder: flag(input, "withFodder"),
        seeds: int(input, "seeds"),
        at: 11,
        cancelled,
        ..starter_table::Settings::default()
    };
    let t = starter_table::run(&deck.main, &deck.extra, &kit, &BoardLibrary::default(), &set).expect("a table");
    let main: Vec<i32> = deck.main.iter().map(|c| kit.canonical(*c)).collect();
    let engine = starter_table::engine(&main, &kit);
    let mut distinct = main.clone();
    distinct.sort_unstable();
    distinct.dedup();
    let all = starter_table::starters(&main, &kit, pairs);
    let odds: Vec<String> = [
        starter_odds::of(&t.rows, &t.library, &main, &|x| x.interruptions >= 1),
        starter_odds::of(&t.rows, &t.library, &main, &|x| x.bodies + x.set + x.interruptions > 0),
    ]
    .iter()
    .flatten()
    .map(|o| {
        format!(
            "{}:{}:{}",
            hex(o.first),
            hex(o.second),
            o.starters.iter().map(|s| join(s, ",")).collect::<Vec<_>>().join(";")
        )
    })
    .collect();
    let passing = starter_odds::passing(&t.rows, &t.library, &|x| x.bodies >= 1);
    let sweep: Vec<String> = engine
        .iter()
        .take(2)
        .flat_map(|c| {
            starter_odds::sweep(&passing, &main, *c, 3)
                .into_iter()
                .map(move |(k, f, s)| format!("{c}:{k}:{}:{}", hex(f), hex(s)))
        })
        .collect();
    let scout = fx_ref::SCOUT;
    let group_of = move |c: i32| -> Option<String> {
        if c == scout {
            Some("Starters".to_string())
        } else if c % 3 == 0 {
            Some("Extenders".to_string())
        } else if c % 3 == 1 {
            Some("Starter pieces".to_string())
        } else {
            None
        }
    };
    let audit =
        starter_odds::audit(&t.rows, &t.library, &|x| x.interruptions >= 1, &group_of, &|c| format!("card {c}"));
    json!({
        "engine": engine,
        "answerOnly": distinct.iter().copied().filter(|c| starter_table::answer_only(*c, &kit)).collect::<Vec<_>>(),
        "starters": all.iter().map(|s| join(s, ",")).collect::<Vec<_>>(),
        "fodder": all.iter().map(|s| join(&starter_table::fodder(s, &main, &kit, first), ",")).collect::<Vec<_>>(),
        "rows": t.rows.iter().map(row_el).collect::<Vec<_>>(),
        "library": library_el(&t.library),
        "odds": odds,
        "passing": passing.iter().map(|s| join(s, ",")).collect::<Vec<_>>(),
        "sweep": sweep,
        "audit": audit,
    })
}

fn odds_case(input: &Value) -> Value {
    let starters: Vec<Vec<i32>> = field(input, "starters").as_array().expect("starters").iter().map(ints_of).collect();
    let main = ints(input, "main");
    let mut cards: Vec<i32> = Vec::new();
    for c in starters.iter().flatten() {
        if !cards.contains(c) {
            cards.push(*c);
        }
    }
    let sweep: Vec<String> = cards
        .iter()
        .take(2)
        .flat_map(|c| {
            starter_odds::sweep(&starters, &main, *c, 4)
                .into_iter()
                .map(move |(k, f, s)| format!("{c}:{k}:{}:{}", hex(f), hex(s)))
        })
        .collect();
    json!({
        "hands": (0..=7).map(|h| starter_odds::probability(&starters, &main, h).map_or("-".to_string(), hex)).collect::<Vec<_>>(),
        "sweep": sweep,
    })
}

// ---- mapper-stress --------------------------------------------------------------------------------------------

fn name_of(c: i32) -> String {
    kit_of(&[]).name(c)
}

fn opt_int(v: Option<i32>) -> Value {
    v.map_or(Value::Null, |x| json!(x))
}

fn stress_step(s: &StressStep) -> String {
    format!(
        "{}:{}:{}:{}:{}:{}",
        s.seat,
        mv(&s.mv),
        answers(&s.answers),
        s.card.map_or("-".to_string(), |c| c.to_string()),
        s.effect,
        s.choke()
    )
}

fn game_of(record: &str) -> DuelGame {
    DuelGame::of(&DuelCodec::decode(record).expect("a duel")).expect("folds")
}

fn fx_table(g: &DuelGame, kit: &GoldfishKit) -> FxTable {
    FxTable {
        state: g.state.clone(),
        fx: Rc::new(fx_fold::fold(&g.header, g.played(), &kit.book, &kit.facts, &g.state)),
        book: kit.book.clone(),
        facts: kit.facts.clone(),
        seed: g.header.seed,
    }
}

/// A test from a table laid out, not dealt.
fn position_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let t = fx_table(&game_of(text(input, "record")), &kit);
    let set = stress_search::Settings {
        budget: int(input, "budget"),
        trait_: text(input, "trait").to_string(),
        ..stress_search::Settings::default()
    };
    let mut search = StressSearch::new(&kit, set);
    let r = search.test(&t, &[], None);
    json!({ "result": result_el(&r, "Example Set"), "spent": search.spent_moves() })
}

fn result_el(r: &StressResult, set: &str) -> Value {
    let mut words = vec![stress_run::guarantee(r, set)];
    words.extend(stress_run::line(r, &name_of));
    words.extend(stress_run::chokes(r, &name_of));
    words.extend(stress_run::cost(r));
    json!({
        "trait": r.trait_,
        "guarantee": r.guarantee,
        "complete": r.complete,
        "line": r.line.iter().map(stress_step).collect::<Vec<_>>(),
        "end": r.end.as_ref().map_or(Value::Null, |c| json!(cards(c))),
        "endTraits": r.end_traits.as_ref().map_or(Value::Null, |t| json!(traits(t))),
        "unopposed": opt_int(r.unopposed),
        "ifTheyPass": opt_int(r.if_they_pass),
        "moves": r.moves,
        "positions": r.positions,
        "chokes": r.chokes(),
        "cost": opt_int(r.cost()),
        "words": words,
    })
}

// ---- mapper-replay --------------------------------------------------------------------------------------------

/// `mapper-replay`: kept lines made again on a deck, and a library whose deck changed.
pub fn mapper_replay(input: &Value) -> Value {
    packed(match text(input, "op") {
        "replay" => replay_case(input),
        "again" => again_case(input),
        op => panic!("no such op {op}"),
    })
}

fn replay_el(r: &Replay) -> Value {
    json!({
        "problem": r.problem,
        "key": r.key(),
        "log": r.game.as_ref().map(|g| {
            hex_text(&DuelCodec::encode(&g.record("", None, None, 0)).expect("a record"))
        }),
        "table": r.table.as_ref().map(|t| key_text(TableKey::new(t, true).key())),
        "set": r.table.as_ref().map(|t| {
            let mut set: Vec<i32> = t.fx.set_cards.iter().copied().collect();
            set.sort_unstable();
            set
        }),
    })
}

fn mains_of(input: &Value) -> Vec<Vec<i32>> {
    field(input, "mains").as_array().expect("mains").iter().map(ints_of).collect()
}

fn replay_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let (mains, extra) = (mains_of(input), ints(input, "extra"));
    let lines: Vec<MapLine> = field(input, "lines").as_array().expect("lines").iter().map(line_of).collect();
    let on = |main: &[i32], lines: &[MapLine]| {
        lines.iter().map(|l| replay_el(&map_replay::of(l, main, &extra, &kit))).collect::<Vec<_>>()
    };
    json!({ "whole": on(&mains[0], &lines), "less": on(&mains[1], &lines[..2]) })
}

fn again_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let (mains, extra) = (mains_of(input), ints(input, "extra"));
    let lib = library_of(field(input, "library"));
    json!({
        "same": library_el(&lib.revalidated(&mains[0], &extra, &kit)),
        "changed": library_el(&lib.revalidated(&mains[1], &extra, &kit)),
    })
}

/// `mapper-stress`: the suite, stress tests, a board's lines answered at their worst point, and a run.
pub fn mapper_stress(input: &Value) -> Value {
    packed(match text(input, "op") {
        "suite" => suite_case(input),
        "words" => words_case(input),
        "position" => position_case(input),
        "test" => test_case(input),
        "through" => through_case(input),
        "run" => stress_run_case(input),
        op => panic!("no such op {op}"),
    })
}

fn canonical_deck(deck: &GoldfishDeck, kit: &GoldfishKit) -> (Vec<i32>, Vec<i32>) {
    (deck.main.iter().map(|c| kit.canonical(*c)).collect(), deck.extra.iter().map(|c| kit.canonical(*c)).collect())
}

/// A made-up line's words: its steps given as `[seat, kind, uid, card]`.
fn words_case(input: &Value) -> Value {
    let line: Vec<StressStep> = field(input, "steps")
        .as_array()
        .expect("steps")
        .iter()
        .map(|s| {
            let v = ints_of(s);
            let (kind, uid) = (v[1], v[2]);
            let mv = match kind {
                0 => FxMove::NormalSummon { uid, set: false },
                1 => FxMove::Activate { uid, effect: "e1".into() },
                2 => FxMove::Pass,
                3 => FxMove::Resolve,
                _ => FxMove::Phase(neue_core::board::board_card::DuelPhase::End),
            };
            StressStep {
                seat: v[0],
                mv,
                answers: Vec::new(),
                card: (v[3] != 0).then_some(v[3]),
                effect: if kind == 1 { "e1" } else { "" }.to_string(),
            }
        })
        .collect();
    let r = StressResult {
        trait_: stress_search::DEFAULT_TRAIT.to_string(),
        guarantee: 1,
        complete: true,
        line,
        end: None,
        end_traits: None,
        unopposed: Some(3),
        if_they_pass: Some(2),
        moves: 10,
        positions: 5,
    };
    let mut words = vec![stress_run::guarantee(&r, "Example Set")];
    words.extend(stress_run::line(&r, &name_of));
    words.extend(stress_run::chokes(&r, &name_of));
    words.extend(stress_run::cost(&r));
    json!({ "chokes": r.chokes(), "words": words })
}

fn suite_case(input: &Value) -> Value {
    let (ward, veil, echo) = (900_000_047, 900_000_052, fx_ref::ECHO);
    let show = |x: &StressSuite| {
        x.sets
            .iter()
            .map(|s| {
                let cards = s.cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
                format!("{}/{cards}/{}/{}/{}", s.key(), s.by, s.why, s.share.map_or("-".to_string(), hex))
            })
            .collect::<Vec<_>>()
            .join(";")
    };
    let steps = [
        StressSet::new(vec![ward]),
        StressSet { by: stress_suite::AI.to_string(), why: "a pair".to_string(), ..StressSet::new(vec![veil, ward]) },
        StressSet { why: "again".to_string(), share: Some(0.25), ..StressSet::new(vec![ward]) },
        StressSet::new(vec![echo, veil, ward]),
    ];
    let mut s = StressSuite::default();
    let mut log: Vec<String> = Vec::new();
    for x in &steps {
        s = StressSuite::put(&s, x);
        log.push(show(&s));
    }
    s = s.remove(&stress_suite::key_of(&[ward, veil]));
    log.push(show(&s));
    s = s.remove("nothing");
    log.push(show(&s));
    let keys = strs_of(field(input, "keys"));
    let copies = strs_of(field(input, "field"));
    let copies = copies.iter().filter_map(|c| c.split_once(':')).map(|(card, share)| CardCopies {
        card: CardId(card.parse().expect("a card")),
        share: double(&json!(share)),
        mean: 2.0,
    });
    let strategy = StrategyProfile {
        name: "Example".to_string(),
        share: 100,
        lists: 4,
        hand_traps: copies.collect(),
        negates: Vec::new(),
        opens: Opens::default(),
        side: Vec::new(),
    };
    let profile = FieldProfile { strategies: vec![strategy], field: Opens::default() };
    let proposed = [(5, 0), (2, 0), (1, 0), (5, veil)].map(|(top, but)| {
        let known = |id: CardId| id.0 != 900_000_999 && id.0 != but;
        let sets = stress_suite::from_field(&profile, &known, top, 7);
        let at: Vec<i64> = stress_suite::from_field(&profile, &|_| true, top, 7).iter().map(|s| s.at).collect();
        format!("{}@{at:?}", show(&StressSuite { sets, ..StressSuite::default() }))
    });
    json!({
        "log": log,
        "proposed": proposed,
        "byKey": keys.iter().map(|k| s.by_key(k).map_or("-".to_string(), StressSet::key)).collect::<Vec<_>>(),
        "cardsOf": keys.iter().map(|k| join(&stress_suite::cards_of(k), ",")).collect::<Vec<_>>(),
        "words": keys.iter().map(|k| stress_suite::words(k, &name_of)).collect::<Vec<_>>(),
        "short": keys.iter().map(|k| stress_suite::short(k, &name_of)).collect::<Vec<_>>(),
    })
}

fn test_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let deal = deal_of(field(input, "deal"));
    let (main, extra) = canonical_deck(&deck, &kit);
    let sd = StressDeal { deal: deal.clone(), against: ints(input, "against") };
    let t = sd.table(&main, &extra, &kit).expect("a stress deal");
    let fodder = deal.fodder_uids(&deal.table(&main, &extra, &kit).expect("a deal"));
    let set = stress_search::Settings {
        trait_: text(input, "trait").to_string(),
        budget: int(input, "budget"),
        depth: int(input, "depth"),
        ..stress_search::Settings::default()
    };
    let mut search = StressSearch::new(&kit, set);
    let r = search.test(&t, &fodder, input.get("ceiling").map(num));
    let hands: Vec<String> = t
        .state
        .seats
        .iter()
        .map(|s| {
            s.hand
                .iter()
                .map(|u| t.code(*u).map_or("null".to_string(), |c| c.to_string()))
                .collect::<Vec<_>>()
                .join(",")
        })
        .collect();
    json!({
        "table": key_text(TableKey::new(&t, false).key()),
        "hands": hands,
        "first": sd.game(&main, &extra, "").expect("a stress deal").header.first,
        "result": result_el(&r, "Example Set"),
        "spent": search.spent_moves(),
        "trait": search.trait_(),
    })
}

fn through_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let deal = deal_of(field(input, "deal"));
    let (main, extra) = canonical_deck(&deck, &kit);
    let map_budget = int(input, "mapBudget");
    let plan =
        MapPlan::new(main.clone(), extra.clone(), &kit, map_budget, map_search::DEFAULT_DEPTH, map_search::none());
    let mt = deal.table(&main, &extra, &kit).expect("a deal");
    let fodder = deal.fodder_uids(&mt);
    let set = map_search::Settings {
        budget: map_budget,
        ordered: plan.ordered,
        zones_matter: plan.zones,
        ..map_search::Settings::default()
    };
    let m = MapSearch::new(&kit, set).map(&mt, &fodder);
    let mut search = StressSearch::new(
        &kit,
        stress_search::Settings {
            budget: int(input, "budget"),
            depth: int(input, "depth"),
            ..stress_search::Settings::default()
        },
    );
    let t = StressDeal { deal: deal.clone(), against: ints(input, "against") }
        .table(&main, &extra, &kit)
        .expect("a stress deal");
    let lines = usize::try_from(int(input, "lines")).expect("a count");
    let out: Vec<String> = m
        .ends
        .iter()
        .take(lines)
        .map(|e| {
            let th = search.through(&t, &MapLine::of(&deal, e, ""), &fodder);
            format!(
                "{}={}:{}:{}:{}:{}",
                e.key,
                th.keeps,
                th.complete,
                th.at.map_or("-".to_string(), |a| a.to_string()),
                th.answer.as_ref().map_or("-".to_string(), stress_step),
                th.replayed
            )
        })
        .collect();
    let unread = m.ends.first().map(|e| {
        let mut l = MapLine::of(&deal, e, "");
        l.steps.push(MapStep {
            seat: 0,
            kind: "q".to_string(),
            uid: 0,
            what: String::new(),
            answers: Vec::new(),
            card: None,
        });
        let th = search.through(&t, &l, &fodder);
        format!("{}:{}:{}", th.keeps, th.complete, th.replayed)
    });
    json!({ "through": out, "unread": unread.map_or(Value::Null, Value::String), "spent": search.spent_moves() })
}

fn stress_run_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let set_cards = ints(input, "set");
    let starter_set = starter_table::Settings {
        seed: 3,
        budget: int(input, "starterBudget"),
        pairs: flag(input, "pairs"),
        at: 1,
        ..starter_table::Settings::default()
    };
    let table =
        starter_table::run(&deck.main, &deck.extra, &kit, &BoardLibrary::default(), &starter_set).expect("a table");
    let boards = usize::try_from(int(input, "boards")).expect("a count");
    let multi = input.get("multi").is_some_and(|m| m.as_bool() == Some(true));
    let keys: Vec<String> = table
        .library
        .boards
        .iter()
        .filter(|b| !multi || b.lines.len() > 1)
        .take(boards)
        .map(|b| b.key.clone())
        .collect();
    let graft = input.get("graft").is_some_and(|m| m.as_bool() == Some(true));
    let mut library = table.library.clone();
    if graft {
        let other = table
            .library
            .boards
            .iter()
            .find(|b| b.traits.interruptions == 0 && !b.lines.is_empty())
            .expect("a board")
            .lines[0]
            .clone();
        for b in &mut library.boards {
            if b.key == keys[0] {
                b.lines.push(other.clone());
            }
        }
    }
    let rows: &[Row] = match input.get("rows") {
        Some(n) => &table.rows[..usize::try_from(num(n)).expect("a count").min(table.rows.len())],
        None => &table.rows,
    };
    let stop = input.get("stop").map(num);
    let count = Rc::new(RefCell::new(0));
    let halt: Rc<dyn Fn() -> bool> = Rc::new(move || {
        let Some(most) = stop else { return false };
        let mut c = count.borrow_mut();
        *c += 1;
        *c > most
    });
    let (main, extra) = canonical_deck(&deck, &kit);
    let gd = GoldfishDeck::new(main, extra);
    let set = StressSet::new(set_cards);
    let (lib, report) = stress_run::run(&library, rows, &gd, &set, &kit, &keys, int(input, "budget"), 3, &halt);
    let hands: Vec<Value> = report
        .hands
        .iter()
        .map(|h| json!({ "starter": h.starter, "fodder": h.fodder, "result": result_el(&h.result, &report.set) }))
        .collect();
    let only = report.hands.first().and_then(|h| h.starter.first().copied());
    json!({
        "library": library_el(&lib),
        "set": report.set,
        "hands": hands,
        "counts": [report.boards, report.tested, report.settled],
        "moves": report.moves,
        "stopped": report.stopped,
        "missing": report.missing,
        "words": stress_run::report(&report, &lib, "Example Set", &name_of, None),
        "only": stress_run::report(&report, &lib, "Example Set", &name_of, only),
        "kept": stress_run::kept(&lib, &report.set),
    })
}

// ---- mapper-compare -------------------------------------------------------------------------------------------

/// The tolerance a value through `pow`, `ln` or `exp` is held to: the ceiling, set before the lane first ran.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn answer_name(a: HandAnswer) -> &'static str {
    match a {
        HandAnswer::Yes => "YES",
        HandAnswer::No => "NO",
        HandAnswer::Undecided => "UNDECIDED",
    }
}

fn verdict_name(v: Verdict) -> &'static str {
    match v {
        Verdict::Nothing => "NOTHING",
        Verdict::BBetter => "B_BETTER",
        Verdict::ABetter => "A_BETTER",
        Verdict::Alike => "ALIKE",
        Verdict::Unsure => "UNSURE",
    }
}

fn paired_el(p: &Paired) -> Value {
    let (lo, hi) = p.interval();
    let interval =
        if p.discordant() == 0 { json!([near(lo, NEAR), near(hi, NEAR)]) } else { json!([hex(lo), hex(hi)]) };
    let (b0, b1) = p.bounds();
    json!({
        "counts": [p.both, p.only_a, p.only_b, p.neither, p.undecided_a, p.undecided_b, p.swing_a, p.swing_b],
        "shares": [hex(p.a()), hex(p.b()), hex(p.difference()), hex(b0), hex(b1)],
        "interval": interval,
        "p": near(p.p_value(), NEAR),
        "settled": [p.settled(paired::CLOSE, paired::FIRST_LOOK), p.settled(0.05, 10), p.settled(0.2, 0), p.settled(0.2, p.hands())],
        "verdict": verdict_name(p.verdict()),
    })
}

fn answers_of(text: &str) -> Vec<HandAnswer> {
    text.chars()
        .map(|c| match c {
            'y' => HandAnswer::Yes,
            'n' => HandAnswer::No,
            _ => HandAnswer::Undecided,
        })
        .collect()
}

/// `mapper-compare`: the paired counts, the guard, comparisons, the field held, ablation, the ratios and a run's
/// answers.
pub fn mapper_compare(input: &Value) -> Value {
    packed(match text(input, "op") {
        "paired" => paired_case(input),
        "counts" => {
            let c = ints(input, "counts");
            json!({ "paired": paired_el(&Paired { both: c[0], only_a: c[1], only_b: c[2], neither: c[3], ..Paired::default() }) })
        }
        "guard" => guard_case(input),
        "compare" => compare_case(input),
        "hold" => hold_case(input),
        "ablation" => ablation_case(input),
        "ratio" => ratio_case(input),
        "answers" => answers_case(input),
        "calls" => calls_case(input),
        op => panic!("no such op {op}"),
    })
}

fn call_name(c: Call) -> &'static str {
    match c {
        Call::Better => "BETTER",
        Call::Worse => "WORSE",
        Call::Alike => "ALIKE",
        Call::Unsure => "UNSURE",
        Call::NotRun => "NOT_RUN",
    }
}

/// Calls and words on made-up comparisons, and Holm's step-down on its own.
fn calls_case(input: &Value) -> Value {
    let made: Vec<Option<Vec<i32>>> =
        field(input, "steps").as_array().expect("steps").iter().map(|c| (!c.is_null()).then(|| ints_of(c))).collect();
    let steps: Vec<ratio_search::Step> = made
        .iter()
        .enumerate()
        .map(|(i, c)| ratio_search::Step {
            swap: Swap { add: 900_000_002, cut: fx_ref::SCOUT },
            comparison: c.as_ref().map(|c| Comparison {
                paired: Paired { both: c[0], only_a: c[1], only_b: c[2], neither: c[3], ..Paired::default() },
                changed: Vec::new(),
                settled: false,
                stopped: i == 6,
                mapped_a: 0,
                mapped_b: 0,
                cached_a: 0,
                cached_b: 0,
                moves: 0,
                ms: 0,
                rechecked: 0,
                guard: None,
                kinds_a: Vec::new(),
                kinds_b: Vec::new(),
                held: 0,
                stressed_a: 0,
                stressed_b: 0,
            }),
            refused: c.is_none().then(|| "nothing differs".to_string()),
        })
        .collect();
    let holm: Vec<Vec<bool>> = field(input, "holm")
        .as_array()
        .expect("holm")
        .iter()
        .map(|l| {
            let p: Vec<f64> = l.as_array().expect("ps").iter().map(double).collect();
            shootout_results::holm(&p, ratio_search::ALPHA)
        })
        .collect();
    json!({
        "calls": ratio_search::calls(&steps, steps.len() + 2).iter().copied().map(call_name).collect::<Vec<_>>(),
        "callsAll": ratio_search::calls(&steps, steps.len()).iter().copied().map(call_name).collect::<Vec<_>>(),
        "numbers": steps.iter().map(ratio_search::numbers).collect::<Vec<_>>(),
        "holm": holm,
    })
}

fn paired_case(input: &Value) -> Value {
    let (a, b) = (answers_of(text(input, "a")), answers_of(text(input, "b")));
    let Ok(p) = Paired::of(&a, &b) else { return json!({ "refused": true }) };
    let (u0, u1) = paired::unpaired(p.both + p.only_a, p.both + p.only_b, p.hands(), 1.96);
    let d = p.difference();
    let points: Vec<String> = [d, -d, d * 7.3, 0.0004, -0.0006, 0.123_456].iter().map(|x| paired::points(*x)).collect();
    json!({
        "paired": paired_el(&p),
        "plus": paired_el(&p.plus(&p)),
        "unpaired": [hex(u0), hex(u1)],
        "points": points,
    })
}

fn changes_of(v: &Value) -> Vec<DeckChange> {
    v.as_array()
        .expect("changes")
        .iter()
        .map(|c| {
            let a = c.as_array().expect("a change");
            let opt = |x: &Value| if x.is_null() { None } else { Some(num(x)) };
            DeckChange::new(opt(&a[0]), opt(&a[1]), num(&a[2])).expect("a change")
        })
        .collect()
}

fn guard_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let a = deck_of(field(input, "deck"));
    let extra_cards = ints(input, "extraCards");
    let b = version_compare::apply(&a, &changes_of(field(input, "changes")), &|c| extra_cards.contains(&c));
    let check = b.as_ref().map(|b| version_compare::check(&a, b, &kit));
    let cov = DeckCoverage::of(&a, &kit);
    let mut out = json!({
        "variant": b.as_ref().map_or(Value::Null, |v| json!({ "main": v.main, "extra": v.extra, "keyAs": v.key_as })),
        "check": check.as_ref().map_or(Value::Null, |c| json!({
            "unwritten": c.unwritten,
            "questions": c.questions,
            "ok": c.ok(),
            "removed": c.diff.removed.iter().map(|(k, n)| format!("{k}x{n}")).collect::<Vec<_>>(),
            "added": c.diff.added.iter().map(|(k, n)| format!("{k}x{n}")).collect::<Vec<_>>(),
            "cards": c.diff.cards(),
        })),
        "coverage": { "cards": cov.cards, "playing": cov.playing, "inert": cov.inert, "words": cov.words(), "inertCopies": cov.inert_copies() },
    });
    if let Some(v) = &b {
        let cv = DeckCoverage::of(v, &kit);
        out["coverageB"] = json!({ "inert": cv.inert, "words": cv.words(), "inertCopies": cv.inert_copies() });
    }
    out
}

fn sorted_traits(v: &[BoardTraits]) -> Vec<String> {
    let mut out: Vec<String> = v.iter().map(traits).collect();
    out.sort_by(|a, b| neue_core::kotlin::compare(a, b));
    out
}

fn comparison_el(c: &Comparison) -> Value {
    json!({
        "paired": paired_el(&c.paired),
        "changed": c.changed.iter().map(|h| format!(
            "{}:{}:{}:{}:{}:{}",
            h.k,
            answer_name(h.a),
            answer_name(h.b),
            join(&h.hand_a, ","),
            join(&h.hand_b, ","),
            h.held.map_or("-".to_string(), |x| x.to_string())
        )).collect::<Vec<_>>(),
        "flags": [c.settled, c.stopped],
        "counts": [c.mapped_a, c.mapped_b, c.cached_a, c.cached_b, c.rechecked, c.held, c.stressed_a, c.stressed_b],
        "moves": c.moves,
        "guard": c.guard.as_ref().map_or(Value::Null, |g| json!(format!("{}:{}:{}", g.ok(), join(&g.unwritten, ","), g.questions.len()))),
        "kindsA": sorted_traits(&c.kinds_a),
        "kindsB": sorted_traits(&c.kinds_b),
        "lost": sorted_traits(&c.kinds_lost()),
    })
}

fn ask_of(name: &str) -> CompareAsk {
    match name {
        "any" => CompareAsk::any(),
        "one" => CompareAsk::interruptions(1),
        "two" => CompareAsk::interruptions(2),
        _ => CompareAsk::of(&BoardPreset {
            filters: vec![
                BoardFilter { head: "bodies".to_string(), min: Some(1.0), max: None },
                BoardFilter { head: "hand".to_string(), min: None, max: Some(3.0) },
            ],
            ..BoardPreset::default()
        }),
    }
}

fn hold_of(kit: &GoldfishKit, against: Option<&Value>) -> Option<FieldHold> {
    let list = against?.as_array().expect("against");
    let mut sets: Vec<StressSet> = list
        .iter()
        .map(|x| {
            let a = x.as_array().expect("a held card");
            StressSet { share: Some(double(&a[1])), ..StressSet::new(vec![num(&a[0])]) }
        })
        .collect();
    sets.push(StressSet::new(vec![fx_ref::ECHO, 900_000_047]));
    let veil = 900_000_052;
    FieldHold::of(&StressSuite { sets, ..StressSuite::default() }, &|c| kit.book.has(c), &move |c| {
        if c == veil { Some(2.0) } else { None }
    })
}

fn never() -> Rc<dyn Fn() -> bool> {
    Rc::new(|| false)
}

fn counted_stop(input: &Value) -> Rc<dyn Fn() -> bool> {
    let stop = input.get("stop").map(num);
    let once = input.get("once").is_some_and(|o| o.as_bool() == Some(true));
    let count = Rc::new(RefCell::new(0));
    Rc::new(move || {
        let Some(most) = stop else { return false };
        let mut c = count.borrow_mut();
        *c += 1;
        if once { *c - 1 == most } else { *c > most }
    })
}

fn compare_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let a = deck_of(field(input, "deck"));
    let b = version_compare::apply(&a, &changes_of(field(input, "changes")), &|_| false).expect("a variant");
    let setup = CompareSetup {
        first: flag(input, "first"),
        seed: long(input, "seed"),
        batch: int(input, "batch"),
        most: int(input, "most"),
        budget: int(input, "budget"),
        recheck: int(input, "recheck"),
        sequential: flag(input, "sequential"),
        against: hold_of(&kit, input.get("against")),
        stress_budget: int(input, "stressBudget"),
        ..CompareSetup::new(a, b, ask_of(text(input, "ask")))
    }
    .validated()
    .expect("a setup");
    let mut cache = MapCache::default();
    let first = version_compare::run(&setup, &kit, &mut cache, &counted_stop(input));
    let again = version_compare::run(&setup, &kit, &mut cache, &never());
    let size = cache.size();
    cache.clear();
    json!({ "first": comparison_el(&first), "again": comparison_el(&again), "cache": size, "cleared": cache.size() })
}

fn hold_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let holds: Vec<Value> = field(input, "shares")
        .as_array()
        .expect("shares")
        .iter()
        .map(|l| {
            let h = hold_of(&kit, Some(l));
            json!({
                "sets": h.as_ref().map_or_else(Vec::new, |h| h.sets.iter().map(|s| format!("{}={}:{}:{}", s.key(), hex(s.chance), hex(s.share), hex(s.copies))).collect()),
                "unwritten": h.as_ref().map_or_else(Vec::new, |h| h.unwritten.iter().map(|s| format!("{}={}", s.key(), hex(s.chance))).collect()),
                "chance": h.as_ref().map_or(Value::Null, |h| json!(hex(h.chance()))),
                "on": (0..24).map(|k| h.as_ref().and_then(|h| FieldHold::on(h, 7 + i64::from(k), k)).map_or("-".to_string(), |x| x.card.to_string())).collect::<Vec<_>>(),
                "words": ratio_search::held_words(h.as_ref(), &name_of),
            })
        })
        .collect();
    let opens: Vec<String> = [0.0, 0.4, 1.0, 1.5, 2.6, 3.0, 7.0].iter().map(|x| hex(field_hold::opens(*x))).collect();
    let uniform: Vec<String> = [(0_i64, 0), (1, 1), (-5, 77), (i64::MAX, -3), (123_456_789, 100_000)]
        .iter()
        .map(|(s, k)| hex(field_hold::uniform(*s, *k)))
        .collect();
    json!({
        "holds": holds,
        "none": FieldHold::of(&StressSuite::default(), &|_| true, &|_| None).is_none(),
        "opens": opens,
        "uniform": uniform,
    })
}

fn ablation_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let card = int(input, "card");
    let copies = if text(input, "copies") == "ALL" { Copies::All } else { Copies::One };
    let ask = ask_of(text(input, "ask"));
    let set = ablation::Settings {
        first: true,
        seed: 1,
        hands: int(input, "hands"),
        budget: int(input, "budget"),
        stop: never(),
        crew: Crew::default(),
    };
    let mut cache = MapCache::default();
    let rows: Vec<ablation::Row> = if flag(input, "engine") {
        ablation::engine(&deck, copies, &ask, &kit, &mut cache, &set)
    } else {
        ablation::run(&deck, card, copies, &ask, &kit, &mut cache, &set).into_iter().collect()
    };
    let v = ablation::variant(&deck, card, copies, &kit, BLANK);
    json!({
        "variant": v.as_ref().map_or(Value::Null, |d| json!({ "main": d.main, "extra": d.extra, "keyAs": d.key_as.clone().unwrap_or_default() })),
        "rows": rows.iter().map(|r| json!({
            "card": r.card,
            "worth": hex(r.worth()),
            "bricks": r.bricks().iter().map(|h| h.k).collect::<Vec<_>>(),
            "comparison": comparison_el(&r.comparison),
        })).collect::<Vec<_>>(),
    })
}

fn ratio_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let deck = deck_of(field(input, "deck"));
    let scout = fx_ref::SCOUT;
    let allowed = move |c: i32| if c == scout { 2 } else { 3 };
    let most = usize::try_from(int(input, "most")).expect("a count");
    let swaps = ratio_search::swaps(&deck, &kit, &allowed, most);
    let mut asked: Vec<Swap> = field(input, "asked")
        .as_array()
        .expect("asked")
        .iter()
        .map(|s| {
            let a = ints_of(s);
            Swap { add: a[0], cut: a[1] }
        })
        .collect();
    asked.extend(swaps.iter().take(1).copied());
    let admitted = ratio_search::admit(&asked, &deck, &kit, &allowed, 3);
    let set = ratio_search::Settings {
        against: hold_of(&kit, input.get("against")),
        first: true,
        seed: 1,
        hands: int(input, "hands"),
        budget: int(input, "budget"),
        stop: counted_stop(input),
        crew: Crew::default(),
    };
    let result = ratio_search::run(&deck, &swaps, &ask_of(text(input, "ask")), &kit, &mut MapCache::default(), &set);
    json!({
        "swaps": swaps.iter().map(|s| format!("{}>{}", s.add, s.cut)).collect::<Vec<_>>(),
        "admitted": admitted.swaps.iter().map(|s| format!("{}>{}", s.add, s.cut)).collect::<Vec<_>>(),
        "refused": admitted.refused.iter().map(|r| ratio_search::refused_words(r, &name_of)).collect::<Vec<_>>(),
        "steps": result.steps.iter().map(|s| json!({
            "swap": format!("{}>{}", s.swap.add, s.swap.cut),
            "complete": s.complete(),
            "refused": s.refused.clone().unwrap_or_else(|| "-".to_string()),
            "comparison": s.comparison.as_ref().map_or(Value::Null, comparison_el),
        })).collect::<Vec<_>>(),
        "calls": result.calls.iter().copied().map(call_name).collect::<Vec<_>>(),
        "better": result.better().iter().map(|s| format!("{}>{}", s.swap.add, s.swap.cut)).collect::<Vec<_>>(),
        "stopped": result.stopped,
        "words": ratio_search::words(&result, &name_of),
    })
}

fn answers_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let setup = MapperSetup {
        first: true,
        hands: 6,
        seed: 4,
        budget: 80,
        depth: 60,
        ..MapperSetup::new(deck_of(&json!({
            "main": neue_core::duel::search::ladder::bench::decks()[0].main,
            "extra": neue_core::duel::search::ladder::bench::decks()[0].extra,
            "id": "scouts",
            "fingerprint": "print-scouts",
        })))
    };
    let (run, _) = mapper::run_here(&setup, &kit, &BoardLibrary::default(), 0).expect("a run");
    let count = Rc::new(RefCell::new(0));
    let stop: Rc<dyn Fn() -> bool> = Rc::new(move || {
        let mut c = count.borrow_mut();
        *c += 1;
        *c > 120
    });
    let (stopped, _) = mapper::run(&setup, &kit, &BoardLibrary::default(), &stop, 0).expect("a run");
    let asks = ["any", "one", "two", "preset"];
    let each = |r: &MapperRun| {
        asks.iter()
            .map(|a| {
                version_compare::answers(r, &ask_of(a))
                    .iter()
                    .map(|x| x.map_or("-", answer_name).to_string())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>()
    };
    json!({ "run": each(&run), "stopped": each(&stopped), "asks": asks.iter().map(|a| ask_of(a).name).collect::<Vec<_>>() })
}

// ---- mapper-puzzle --------------------------------------------------------------------------------------------

fn goal_of(v: &Value) -> BoardGoal {
    let n = || int(v, "n");
    match text(v, "kind") {
        "their-lp" => BoardGoal::TheirLp(n()),
        "your-lp" => BoardGoal::YourLp(n()),
        "their-field-clear" => BoardGoal::TheirFieldClear,
        "their-monsters" => BoardGoal::TheirMonsters(n()),
        "their-answers" => BoardGoal::TheirAnswers(n()),
        "interruptions" => BoardGoal::Interruptions(n()),
        "negates" => BoardGoal::Negates(n()),
        "bodies" => BoardGoal::Bodies(n()),
        "control" => BoardGoal::Control(n()),
        "all" => BoardGoal::All(field(v, "all").as_array().expect("goals").iter().map(goal_of).collect()),
        k => panic!("no goal {k}"),
    }
}

fn goal_el(g: &BoardGoal) -> Value {
    match g {
        BoardGoal::TheirLp(n) => json!({ "kind": "their-lp", "n": n }),
        BoardGoal::YourLp(n) => json!({ "kind": "your-lp", "n": n }),
        BoardGoal::TheirFieldClear => json!({ "kind": "their-field-clear" }),
        BoardGoal::TheirMonsters(n) => json!({ "kind": "their-monsters", "n": n }),
        BoardGoal::TheirAnswers(n) => json!({ "kind": "their-answers", "n": n }),
        BoardGoal::Interruptions(n) => json!({ "kind": "interruptions", "n": n }),
        BoardGoal::Negates(n) => json!({ "kind": "negates", "n": n }),
        BoardGoal::Bodies(n) => json!({ "kind": "bodies", "n": n }),
        BoardGoal::Control(n) => json!({ "kind": "control", "n": n }),
        BoardGoal::All(all) => json!({ "kind": "all", "all": all.iter().map(goal_el).collect::<Vec<_>>() }),
    }
}

fn turn_step(s: &TurnStep) -> String {
    match s {
        TurnStep::Move { seat, mv: m, answers: a, card } => {
            format!("M{seat}:{}:{}:{}", mv(m), answers(a), card.map_or("-".to_string(), |c| c.to_string()))
        }
        TurnStep::Sets(uids) => format!("S{}", join(uids, ",")),
        TurnStep::Attack(step) => format!(
            "A{}>{}:{}",
            step.attack.attacker,
            step.attack.target.map_or("d".to_string(), |t| t.to_string()),
            step.actions.len()
        ),
    }
}

/// `mapper-puzzle`: goals on tables, the goals by name, puzzles made and refused, and solves.
pub fn mapper_puzzle(input: &Value) -> Value {
    packed(match text(input, "op") {
        "goals" => goals_case(input),
        "names" => names_case(),
        "refusal" => refusal_case(input),
        "solve" => solve_case(input),
        "constants" => puzzle_constants_case(),
        op => panic!("no such op {op}"),
    })
}

fn goals_case(input: &Value) -> Value {
    let kit = bench::kit();
    let g = game_of(text(input, "record"));
    let t = fx_table(&g, &kit);
    let goals: Vec<BoardGoal> = field(input, "goals").as_array().expect("goals").iter().map(goal_of).collect();
    let base = TurnValue::default();
    let first: Vec<i32> = t.state.seats[0].hand.iter().take(1).copied().collect();
    let mut out = serde_json::Map::new();
    for seat in 0..2 {
        let rows: Vec<String> = goals
            .iter()
            .map(|goal| {
                format!(
                    "{}:{}:{}:{}",
                    goal.met(&t, seat),
                    goal.read(&t, seat),
                    hex(board_goal::goal_value(goal, &base, &t, seat, &[])),
                    hex(board_goal::goal_value(goal, &base, &t, seat, &first))
                )
            })
            .collect();
        out.insert(format!("seat {seat}"), json!(rows));
    }
    out.insert("words".to_string(), json!(goals.iter().map(|g| g.words(&name_of)).collect::<Vec<_>>()));
    let lines = [
        0.0,
        board_goal::MET - board_goal::TIE,
        board_goal::MET - board_goal::TIE - 1.0,
        turn_value::WIN,
        board_goal::MET,
    ];
    out.insert("met".to_string(), json!(lines.iter().map(|v| board_goal::met(*v).to_string()).collect::<Vec<_>>()));
    Value::Object(out)
}

fn names_case() -> Value {
    let scout = fx_ref::SCOUT;
    let asks: [(&str, i32, Option<i32>); 9] = [
        ("lethal", 1, None),
        (" Clear ", 3, None),
        ("NO-ANSWERS", 0, None),
        ("interruptions", 0, None),
        ("negates", 12, None),
        ("bodies", 4, None),
        ("control", 1, Some(scout)),
        ("control", 1, None),
        ("nothing", 1, None),
    ];
    let safe: Vec<String> = ["p-1", "a b/c", "", "\u{dc}n\u{ef}code_ok", "...."]
        .iter()
        .map(|x| format!("{}={}", map_puzzle::safe(x), map_puzzle::path(x)))
        .collect();
    json!({
        "kinds": board_goal::KINDS.iter().map(|k| format!("{}:{}:{}", k.key, k.words, k.counted)).collect::<Vec<_>>(),
        "of": asks.iter().map(|(k, n, c)| board_goal::of(k, *n, *c).as_ref().map_or(Value::Null, goal_el)).collect::<Vec<_>>(),
        "safe": safe,
    })
}

fn puzzle_of(g: &DuelGame, knows: &str, goal: BoardGoal, title: &str) -> Option<MapPuzzle> {
    map_puzzle::of(g, knows, goal, "p-1", title, "The duel in play", 5)
}

fn refusal_case(input: &Value) -> Value {
    let g = game_of(text(input, "record"));
    let p = puzzle_of(&g, brief::SELF, BoardGoal::TheirLp(0), "  ");
    json!({
        "refusal": map_puzzle::refusal(&g).unwrap_or_else(|| "-".to_string()),
        "puzzle": p.as_ref().map_or(Value::Null, |p| json!(format!("{}:{}:{}:{}:{}", p.title, p.seat, p.record.entries.len(), p.record.cursor, p.record.name))),
        "position": p.as_ref().map_or(Value::Null, |p| json!(map_puzzle::position(p))),
        "solveRefusal": p.as_ref().map_or(Value::Null, |p| json!(puzzle_solve::refusal(p).unwrap_or_else(|| "-".to_string()))),
    })
}

fn solve_case(input: &Value) -> Value {
    let kit = bench::kit();
    let g = game_of(text(input, "record"));
    let knows = text(input, "knows");
    let p = puzzle_of(&g, knows, goal_of(field(input, "goal")), "A made-up puzzle").expect("a puzzle");
    let s = puzzle_solve::solve(&p, &kit, int(input, "budget"), None, never());
    let a = s.as_ref().map(|s| puzzle_solve::answer(s, &kit, &name_of, 9));
    let fork = puzzle_solve::position(&p);
    let mut cards = map_puzzle::cards(&p);
    cards.sort_unstable();
    let other = kit_of(&[900_000_004, 900_000_034]);
    json!({
        "puzzle": format!("{}:{}:{}:{}", p.title, p.seat, p.knows, p.record.entries.len()),
        "cards": cards,
        "position": map_puzzle::position(&p),
        "fork": fork.as_ref().map_or(Value::Null, |f| json!(key_text(TableKey::new(&fx_table(f, &kit), false).key()))),
        "verdict": s.as_ref().map_or("-", |s| s.verdict.name()),
        "value": s.as_ref().map_or(Value::Null, |s| json!(hex(s.turn.result.value))),
        "steps": s.as_ref().map_or_else(Vec::new, |s| s.turn.result.steps.iter().map(turn_step).collect::<Vec<_>>()),
        "problem": s.as_ref().and_then(|s| s.turn.problem.clone()).unwrap_or_else(|| "-".to_string()),
        "game": s.as_ref().map_or(Value::Null, |s| json!(format!("{}:{}", s.turn.game.played().len(), key_text(TableKey::new(&fx_table(&s.turn.game, &kit), false).key())))),
        "answer": a.as_ref().map_or(Value::Null, |a| json!({
            "verdict": a.verdict, "line": a.line, "read": a.read, "moves": a.moves, "positions": a.positions, "complete": a.complete, "effects": a.effects,
        })),
        "words": a.as_ref().map_or(Value::Null, |a| json!(puzzle_solve::words(a))),
        "stale": a.as_ref().map_or(Value::Null, |a| json!(puzzle_solve::stale(&p, a, &kit))),
        "staleOther": a.as_ref().map_or(Value::Null, |a| json!(puzzle_solve::stale(&p, a, &other))),
        "assumes": puzzle_solve::assumes(&p),
        "goalWords": p.goal.words(&name_of),
        "forkSeed": fork.as_ref().map(|g| g.header.seed),
    })
}

/// The puzzles' constants, each named where the port declares it.
fn puzzle_constants_case() -> Value {
    use neue_core::duel::search::turn_solve;
    json!({
        "ints": [map_puzzle::VERSION, puzzle_solve::BUDGET],
        "texts": [map_puzzle::FOLDER, puzzle_solve::ASSUMES, puzzle_solve::HIDDEN, turn_solve::ASSUMES, turn_solve::ASSUMES_SEEN],
        "seats": map_puzzle::SEATS,
    })
}

// ---- mapper-view ----------------------------------------------------------------------------------------------

fn run_of(v: &Value) -> MapperRun {
    MapperRun {
        deck: text(v, "deck").to_string(),
        library: text(v, "library").to_string(),
        hands: int(v, "hands"),
        seed: long(v, "seed"),
        moves: long(v, "moves"),
        first: flag(v, "first"),
        stopped: flag(v, "stopped"),
        traits: field(v, "traits").as_array().expect("traits").iter().map(traits_of).collect(),
        parts: field(v, "parts")
            .as_array()
            .expect("parts")
            .iter()
            .map(|p| RunPart {
                cards: ints(p, "cards"),
                fodder: Vec::new(),
                hands: int(p, "hands"),
                ends: ints(p, "ends"),
                complete: flag(p, "complete"),
                moves: int(p, "moves"),
            })
            .collect(),
        dealt: ints(v, "dealt"),
        added: strs_of(field(v, "added")),
        ..MapperRun::default()
    }
}

/// Kotlin's `String.hashCode()`.
fn string_hash(s: &str) -> i32 {
    s.encode_utf16().fold(0_i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

fn share_of(e: &BoardEntry) -> Option<f64> {
    let k = string_hash(&e.key) & 7;
    if k == 0 {
        return None;
    }
    let scale = if e.key.starts_with(|c: char| c < '8') { 0.1 } else { 1.0 };
    Some(f64::from(k - 1) / 6.0 * scale)
}

fn order_name(o: Order) -> &'static str {
    match o {
        Order::Asked => "ASKED",
        Order::Often => "OFTEN",
        Order::Shortest => "SHORTEST",
    }
}

fn kotlin_list(v: &[String]) -> String {
    format!("[{}]", v.join(", "))
}

/// `mapper-view`: the page's moment, densities and orders, a library seen through each ask, and the report.
pub fn mapper_view(input: &Value) -> Value {
    packed(match text(input, "op") {
        "moment" => moment_case(),
        "view" => view_case(input),
        "report" => report_case(input),
        op => panic!("no such op {op}"),
    })
}

fn moment_name(m: Moment) -> &'static str {
    match m {
        Moment::NoDeck => "NO_DECK",
        Moment::Loading => "LOADING",
        Moment::Unreadable => "UNREADABLE",
        Moment::FirstRun => "FIRST_RUN",
        Moment::Uncounted => "UNCOUNTED",
        Moment::Ready => "READY",
    }
}

fn density_name(d: Density) -> &'static str {
    match d {
        Density::Overview => "OVERVIEW",
        Density::Rows => "ROWS",
        Density::Cards => "CARDS",
    }
}

fn moment_case() -> Value {
    let moments: Vec<&str> = (0..32)
        .map(|i| {
            moment_name(mapper_view::moment(
                i & 1 != 0,
                i & 2 != 0,
                i & 4 != 0,
                if i & 8 != 0 { 3 } else { 0 },
                i & 16 != 0,
            ))
        })
        .collect();
    let densities: Vec<String> = [Density::Overview, Density::Rows, Density::Cards]
        .iter()
        .map(|d| format!("{}:{}:{}", d.words(), density_name(d.denser()), density_name(d.looser())))
        .collect();
    let auto: Vec<&str> = [0, 39, 40, 41, 100]
        .iter()
        .flat_map(|n| [true, false].map(|p| density_name(mapper_view::auto_density(*n, p))))
        .collect();
    let orders: Vec<String> = Order::ENTRIES.iter().map(|o| format!("{}:{}", o.words(), o.help())).collect();
    let heads = [
        "interruptions".to_string(),
        "negates".to_string(),
        "removal".to_string(),
        "bodies".to_string(),
        "set".to_string(),
        "hand".to_string(),
        "gy".to_string(),
        "banished".to_string(),
        "handInterruptions".to_string(),
        format!("through:{}+{}", 900_000_047, 900_000_052),
        "through:x".to_string(),
        "other".to_string(),
    ];
    let labels: Vec<String> = heads
        .iter()
        .flat_map(|h| (0..3).map(move |n| (h.clone(), n)))
        .map(|(h, n)| format!("{}|{}", mapper_view::unit(&h, n, Some(&name_of)), mapper_view::label(&h, n, None)))
        .collect();
    let pct: Vec<String> = [0.0, 0.0004, 0.05, 0.0999, 0.1, 0.287, 1.0]
        .iter()
        .map(|x| format!("{}|{}", mapper_view::pct(*x), mapper_view::often(Some(*x))))
        .collect();
    let asks: Vec<String> = mapper_view::asks()
        .iter()
        .map(|p| {
            format!(
                "{}:{}:{}",
                p.id,
                p.name,
                p.weights.0.iter().map(|(h, w)| format!("{h}={}", hex(*w))).collect::<Vec<_>>().join(",")
            )
        })
        .collect();
    let w = |pairs: &[(&str, f64)]| pairs.iter().map(|(h, x)| ((*h).to_string(), *x)).collect::<Vec<_>>();
    let tried = [
        w(&[("interruptions", 1.0)]),
        w(&[("interruptions", 1.0), ("hand", 1.0)]),
        w(&[("hand", 1.0), ("interruptions", 1.0), ("gy", 0.0)]),
        w(&[("interruptions", 2.0)]),
    ];
    json!({
        "moments": moments,
        "densities": densities,
        "auto": auto,
        "autoOverview": mapper_view::AUTO_OVERVIEW,
        "orders": orders,
        "labels": labels,
        "shorts": heads
            .iter()
            .map(|h| format!("{}|{}", mapper_words::short(h, None), mapper_words::short(h, Some(&name_of))))
            .collect::<Vec<_>>(),
        "pct": pct,
        "asks": asks,
        "askOf": tried.iter().map(|t| mapper_view::ask_of(t).map_or("-".to_string(), |p| p.id)).collect::<Vec<_>>(),
    })
}

fn sections_text(s: &[mapper_view::Section]) -> Vec<String> {
    s.iter().map(|x| format!("{}={}", x.title, x.boards.len())).collect()
}

/// The starters report over made-up rows of `lib`'s boards (every board both ways, and the first beside a twin with one
/// more body), and the first board with eight starters.
fn made_starters(lib: &BoardLibrary) -> (String, String, String) {
    let keys: Vec<String> = lib.boards.iter().map(|b| b.key.clone()).collect();
    let reversed: Vec<String> = keys.iter().rev().cloned().collect();
    let row = |cards: Vec<i32>, ends: Vec<String>, odds: f64| Row {
        cards,
        ends,
        complete: true,
        moves: 0,
        odds,
        together: Vec::new(),
        fodder: Vec::new(),
        seeds: 1,
    };
    let rows = [row(vec![fx_ref::SCOUT], keys, 0.25), row(vec![900_000_002], reversed, 0.5)];
    let starters = mapper_report::starters(&rows, lib.first, false, lib, None, &name_of);
    let many = BoardEntry { starters: (0..8).map(|k| vec![fx_ref::SCOUT + k]).collect(), ..lib.boards[0].clone() };
    let first = &lib.boards[0];
    let twin = BoardEntry {
        key: "twin".to_string(),
        traits: BoardTraits { bodies: first.traits.bodies + 1, ..first.traits.clone() },
        ..first.clone()
    };
    let mut tied = lib.clone();
    tied.boards.push(twin);
    let tied_row = [row(vec![fx_ref::SCOUT], vec![first.key.clone(), "twin".to_string()], 0.25)];
    let tied_words = mapper_report::starters(&tied_row, lib.first, false, &tied, None, &name_of);
    (starters, mapper_report::board(&many, None, &name_of), tied_words)
}

fn view_case(input: &Value) -> Value {
    let lib = library_of(field(input, "library"));
    let run = run_of(field(input, "run"));
    let presets: Vec<BoardPreset> =
        field(input, "presets").as_array().expect("presets").iter().map(preset_of).collect();
    let asks: Vec<Value> = presets
        .iter()
        .map(|p| {
            let ranked = board_query::rank(&lib.boards, p);
            let mut out = serde_json::Map::new();
            for o in [Order::Asked, Order::Often, Order::Shortest] {
                let ordered = mapper_view::order(&ranked, o, &share_of);
                let n = order_name(o);
                out.insert(n.to_string(), json!(ordered.iter().map(|x| x.entry.key.clone()).collect::<Vec<_>>()));
                out.insert(
                    format!("{n} sections"),
                    json!(sections_text(&mapper_view::sections(&ordered, o, &p.weights.0, false, &share_of))),
                );
                out.insert(
                    format!("{n} coarse"),
                    json!(sections_text(&mapper_view::sections(&ordered, o, &p.weights.0, true, &share_of))),
                );
            }
            let leads: Vec<String> = ranked
                .iter()
                .map(|x| {
                    let l = mapper_view::leads(&x.entry.traits, &p.weights.0, 3);
                    let two = mapper_view::leads(&x.entry.traits, &p.weights.0, 2);
                    format!(
                        "{}|{}",
                        l.iter().map(|y| format!("{}={}:{}", y.head, y.value, y.asked)).collect::<Vec<_>>().join(";"),
                        mapper_view::rest(&x.entry.traits, &two, Some(&name_of))
                    )
                })
                .collect();
            out.insert("leads".to_string(), json!(leads));
            let versus: Vec<String> = ranked
                .iter()
                .map(|x| mapper_view::versus(&x.entry.traits, &ranked[0].entry.traits, &p.weights.0).join(";"))
                .collect();
            out.insert("versus".to_string(), json!(versus));
            out.insert("askOf".to_string(), json!(mapper_view::ask_of(&p.weights.0).map_or("-".to_string(), |a| a.id)));
            let share = run.share_of(p);
            out.insert("share".to_string(), json!(format!("{}/{}", share.hits, share.of)));
            out.insert("report".to_string(), json!(mapper_report::library(&lib, Some(&run), p, 3, &name_of)));
            out.insert("query".to_string(), json!(mapper_report::query(p, &name_of)));
            Value::Object(out)
        })
        .collect();
    let lines: Vec<String> = lib
        .boards
        .iter()
        .flat_map(|e| {
            e.lines.iter().map(|l| {
                mapper_lines::draft(e, l, &name_of).map_or("-".to_string(), |d| {
                    format!(
                        "{}|{}|{}|{}|{}|{}|{}|{}",
                        said(d.title),
                        said(d.body),
                        kotlin_list(&d.needs.unwrap_or_default()),
                        d.steps
                            .iter()
                            .flatten()
                            .map(|s| format!("{}>{}", s.card, s.action))
                            .collect::<Vec<_>>()
                            .join(";"),
                        said(d.end_board),
                        if d.going == Some(Going::First) { "FIRST" } else { "SECOND" },
                        d.sources
                            .iter()
                            .flatten()
                            .map(|s| format!("{}>{}", s.ref_, s.note))
                            .collect::<Vec<_>>()
                            .join(";"),
                        if d.confidence == Some(Confidence::Verified) { "VERIFIED" } else { "-" }
                    )
                })
            })
        })
        .collect();
    let (starters, many, tied_words) = made_starters(&lib);
    json!({
        "asks": asks,
        "boards": lib.boards.iter().map(|b| mapper_report::board(b, if b.run % 2 == 0 { Some(&run) } else { None }, &name_of)).collect::<Vec<_>>(),
        "shortest": lib.boards.iter().map(|e| format!(
            "{}:[{}]",
            mapper_view::shortest(e).map_or("-".to_string(), |x| x.to_string()),
            e.lines.iter().map(|l| mapper_view::moves(l).to_string()).collect::<Vec<_>>().join(", ")
        )).collect::<Vec<_>>(),
        "pct": lib.boards.iter().map(|e| share_of(e).map_or_else(|| mapper_view::often(None).to_string(), |s| format!("{}|{}", mapper_view::pct(s), mapper_view::often(Some(s))))).collect::<Vec<_>>(),
        "lines": lines,
        "proofs": proofs(&lib),
        "refs": lib.boards.iter().map(|b| mapper_lines::reference(&b.key, b.run % 2 == 0)).collect::<Vec<_>>(),
        "runWords": mapper_report::run(&run),
        "starters": starters,
        "manyStarters": many,
        "tied": tied_words,
    })
}

fn said(words: Option<String>) -> String {
    words.unwrap_or_else(|| "null".to_string())
}

/// The proof each line that can be taught carries, of the entry as the playbook keeps it.
fn proofs(lib: &BoardLibrary) -> Vec<String> {
    let lines = lib.boards.iter().flat_map(|e| e.lines.iter().map(move |l| (e, l)));
    let proof = |(e, l): (&BoardEntry, &MapLine)| {
        let book = Playbook::new("example");
        let kept = playbook_edits::add(&book, &[mapper_lines::draft(e, l, &name_of)?], 5, true).book;
        let c = mapper_lines::check(kept.entries.first()?, l, "scripts", 7, "print");
        let (seed, first) = (c.seed.expect("a seed"), c.first.expect("a side"));
        Some(format!(
            "{}|{}|{seed}|{}|{}|{}|{}|{first}|{:?}",
            c.tool, c.at, c.note, c.entry, c.deck, c.library, c.cards
        ))
    };
    lines.filter_map(proof).collect()
}

fn report_case(input: &Value) -> Value {
    let kit = kit_of(&ints(input, "withheld"));
    let scouts = &bench::decks()[0];
    let deck = GoldfishDeck {
        main: scouts.main.clone(),
        extra: scouts.extra.clone(),
        id: Some("scouts".to_string()),
        fingerprint: "print-scouts".to_string(),
        ..GoldfishDeck::default()
    };
    let setup = MapperSetup { first: true, hands: 4, seed: 2, budget: 60, depth: 60, ..MapperSetup::new(deck.clone()) };
    let (run, lib) = mapper::run_here(&setup, &kit, &BoardLibrary::default(), 0).expect("a run");
    let set = starter_table::Settings { seed: 3, budget: 40, at: 1, ..starter_table::Settings::default() };
    let table = starter_table::run(&deck.main, &deck.extra, &kit, &lib, &set).expect("a table");
    let other = MapperRun { deck: "elsewhere".to_string(), ..run.clone() };
    let bodies = BoardPreset {
        filters: vec![BoardFilter { head: "bodies".to_string(), min: Some(1.0), max: Some(3.0) }],
        ..BoardPreset::default()
    };
    let empty = BoardLibrary { first: false, ..BoardLibrary::default() };
    json!({
        "run": mapper_report::run(&run),
        "library": mapper_report::library(&table.library, Some(&run), &BoardPreset::default_preset(), 4, &name_of),
        "other": mapper_report::library(&table.library, Some(&other), &bodies, 2, &name_of),
        "empty": mapper_report::library(&empty, None, &BoardPreset::default_preset(), 4, &name_of),
        "starters": mapper_report::starters(&table.rows, true, true, &table.library, None, &name_of),
        "starter": mapper_report::starters(&table.rows, false, false, &table.library, Some(900_000_034), &name_of),
    })
}
