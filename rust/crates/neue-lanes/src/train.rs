//! `train-gate`, `train-words`, `train-prior`, `train-loop` and `mapper-files`, in the shapes `ParityTrain.kt` wrote Kotlin's
//! answers. The trainer, the network and the folder are made up here as they are there.

use neue_core::duel::mapper::map_work::Crew;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::duel::action::DuelAction;
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::effects::{fx_engine, fx_rules};
use neue_core::duel::mapper::board_query::{BoardFilter, BoardPreset};
use neue_core::duel::mapper::compare::compare_words;
use neue_core::duel::mapper::compare::paired::Paired;
use neue_core::duel::mapper::compare::version_compare::{Check, Comparison, Diff};
use neue_core::duel::mapper::map_deal::MapDeal;
use neue_core::duel::mapper::map_search::{self, MapSearch, MovePrior};
use neue_core::duel::mapper::mapper::{MapperSetup, Plan};
use neue_core::duel::mapper::train::gate_set::{
    self, Confirmed, GateDeal, GateRun, GateSet, GateSizes, HeldOut, Measured,
};
use neue_core::duel::mapper::train::hardware_plan::{self, HardwarePlan, HardwareProbe, ModelTier};
use neue_core::duel::mapper::train::net_prior::{self, NetBatch, NetOut, NetPosition, NetPrior, PriorNet};
use neue_core::duel::mapper::train::train_gate::{self, GateHand, GateVerdict, Rated};
use neue_core::duel::mapper::train::train_ladder::{self, Against, GateRecord, NetVersion};
use neue_core::duel::mapper::train::train_loop::{
    self, Exported, Kind, NetLoader, Outcome, Progress, TrainHelper, TrainLoop, TrainSizes, TrainStore, Training,
};
use neue_core::duel::mapper::train::train_words;
use neue_core::duel::mapper::train::trainer_link::{self, TrainConfig, TrainCurves, TrainEvent};
use neue_core::duel::mapper::training_export::{self, MapperVocab};
use neue_core::duel::mapper::{map_moves, mapper_files};
use neue_core::duel::rules;
use neue_core::json::{self as tree, Element};
use neue_core::kotlinx::{self, Config, Map, Typed};
use neue_core::stored::generated::MapperTrainPrefs;
use neue_core::sync::sha256;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::learn::{asked, double_of, field, int, int_of, items, list, long_of, maybe, pairs, text, texts, texts_of};
use crate::mapper::kit_of;

/// What a logarithm or a power had a part in: set before the lanes were first run.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };
const LOOSE: Config = Config { ignore_unknown_keys: true, special_floats: true, ..Config::DEFAULT };

fn close(x: f64) -> Value {
    near(x, NEAR)
}

fn doubles(of: &[f64]) -> Value {
    json!(of.iter().map(|x| double_bits(*x)).collect::<Vec<_>>())
}

fn rows(of: &[(String, f64)]) -> Value {
    json!(of.iter().map(|(k, x)| json!([k, double_bits(*x)])).collect::<Vec<_>>())
}

fn rows_of(v: &Value) -> Vec<(String, f64)> {
    items(v).iter().map(|r| (r[0].as_str().expect("a name").to_string(), double_of(&r[1]))).collect()
}

/// A document's own numbers, each decimal held near.
fn near_tree(e: &Element) -> Value {
    match e {
        Element::Null => Value::Null,
        Element::Object(o) => Value::Object(o.entries().map(|(k, v)| (k.to_string(), near_tree(v))).collect()),
        Element::Array(items) => Value::Array(items.iter().map(near_tree).collect()),
        Element::Primitive { content, is_string: true } => json!(content),
        Element::Primitive { content, .. } => match content.parse::<i64>() {
            Ok(n) => json!(n),
            Err(_) if content == "true" || content == "false" => json!(content == "true"),
            Err(_) => close(content.parse().expect("a number")),
        },
    }
}

fn near_text(text: &str) -> Value {
    near_tree(&tree::parse_strict(text).expect("a document of the port's own"))
}

fn written<T: Typed>(of: &T, config: &Config) -> String {
    kotlinx::encode(of, config).expect("it is written")
}

fn verdict(v: &GateVerdict) -> Value {
    json!([
        v.promote,
        v.wins,
        v.losses,
        v.ties,
        close(v.p),
        double_bits(v.bar),
        double_bits(v.score),
        double_bits(v.low),
        double_bits(v.high),
        close(v.elo),
        close(v.elo_low),
        close(v.elo_high),
        v.regressed,
        v.worse_heads,
        v.why
    ])
}

fn ints(v: &Value) -> Vec<i32> {
    items(v).iter().map(int_of).collect()
}

fn deal_of(v: &Value) -> MapDeal {
    MapDeal::new(ints(&v[0]), v[1] == true, long_of(&v[2]), ints(&v[3]))
}

// ---- train-gate -------------------------------------------------------------------------------------------------------

/// `train-gate`.
pub fn train_gate(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "auc" => {
            let budgets = ints(field(input, "budgets"));
            let found = |f: &Value| -> Vec<(String, i32)> {
                items(f).iter().map(|p| (p[0].as_str().expect("a key").to_string(), int_of(&p[1]))).collect()
            };
            let founds: Vec<_> = list(input, "found").iter().map(found).collect();
            let of = |front: &Value| {
                let front = texts_of(front);
                let at = |found: &Vec<(String, i32)>| {
                    doubles(&budgets.iter().map(|b| train_gate::auc(&front, found, *b)).collect::<Vec<_>>())
                };
                founds.iter().map(at).collect::<Vec<_>>()
            };
            json!(list(input, "fronts").iter().map(of).collect::<Vec<_>>())
        }
        "elo" => {
            let of = |key: &str, f: fn(f64) -> f64| {
                list(input, key).iter().map(|s| close(f(double_of(s)))).collect::<Vec<_>>()
            };
            json!([of("shares", train_gate::elo_diff), of("diffs", train_gate::elo_expected)])
        }
        "sign" => {
            let of = |p: &Value| close(train_gate::sign_test(int_of(&p[0]), int_of(&p[1])));
            json!(list(input, "of").iter().map(of).collect::<Vec<_>>())
        }
        "bar" => {
            let bars: Vec<f64> = list(input, "attempts").iter().map(|k| train_gate::spend(int_of(k))).collect();
            let said: Vec<String> = list(input, "chances").iter().map(|p| train_gate::percent(double_of(p))).collect();
            let own = [
                train_gate::ALPHA,
                train_gate::ERROR_SLACK,
                train_gate::ERROR_NEGLIGIBLE,
                train_gate::TIE,
                train_gate::BASE,
            ];
            json!([doubles(&bars), said, doubles(&own), train_gate::MIN_HANDS])
        }
        "judge" => judged(input),
        "held" => {
            let deals: Vec<MapDeal> = list(input, "deals").iter().map(deal_of).collect();
            let held = HeldOut::new(texts(input, "keys"));
            json!([
                deals.iter().map(gate_set::key).collect::<Vec<_>>(),
                deals.iter().map(training_export::hand_id).collect::<Vec<_>>(),
                deals.iter().map(|d| held.holds(d)).collect::<Vec<_>>(),
                held.leaks(&texts(input, "lines")),
                texts(input, "ids").iter().map(|i| gate_set::key_of(i)).collect::<Vec<_>>(),
            ])
        }
        "ladder" => ladder(input),
        "ladderFile" => {
            json!(
                train_ladder::decode(text(input, "text"))
                    .map(|l| json!([l.encode().expect("a ladder is written"), l.next()]))
            )
        }
        "setFile" => json!(gate_set::decode(text(input, "text")).map(|s| {
            json!([
                s.encode().expect("a set is written"),
                s.heads(),
                rows(&s.bare()),
                s.hands.iter().map(GateDeal::key).collect::<Vec<_>>()
            ])
        })),
        "constants" => json!([
            gate_set::VERSION,
            gate_set::GATE_SEED,
            gate_set::GATE_BUDGET,
            gate_set::EXHAUSTIVE_BUDGET,
            gate_set::HANDS,
            gate_set::DEALS,
            train_ladder::VERSION
        ]),
        other => panic!("no such question: {other}"),
    })
}

fn judged(input: &Value) -> Value {
    let hand = |h: &Value| GateHand {
        hand: h[0].as_str().expect("a hand").to_string(),
        candidate: double_of(&h[1]),
        current: double_of(&h[2]),
        budget: int_of(&h[3]),
    };
    let hands: Vec<GateHand> = list(input, "hands").iter().map(hand).collect();
    let v = train_gate::judge(
        &hands,
        &texts(input, "regressed"),
        &rows_of(field(input, "error")),
        &rows_of(field(input, "current")),
        int(input, "attempts"),
        &texts(input, "heads"),
    );
    let parent = Rated { version: 3, elo: 1010.5, low: 990.0, high: 1031.25, parent: None, hands: 0, at: 0 };
    let count = i32::try_from(hands.len()).expect("a count");
    let rated = train_gate::rate(&parent, 4, &v, count, 9);
    let scores: Vec<f64> = hands.iter().map(GateHand::score).collect();
    json!([verdict(&v), doubles(&scores), near_text(&written(&rated, &Config::DEFAULT))])
}

fn ladder(input: &Value) -> Value {
    let (current, error) = (rows_of(field(input, "current")), rows_of(field(input, "error")));
    let mut l = train_ladder::TrainLadder::new("pond");
    let mut out = Vec::new();
    for (i, net) in list(input, "nets").iter().enumerate() {
        let m = Measured { recall: rows_of(&net[0]), value_error: rows_of(&net[1]) };
        let v = l.next();
        l = l.made(NetVersion {
            file: train_loop::net(v),
            vocab_hash: "hash".to_string(),
            heads: training_export::board_heads(),
            tier: "S".to_string(),
            round: v,
            records: 10 * v,
            at: 5,
            ..kotlinx::constant(&format!("{{\"version\":{v}}}"))
        });
        let lost: Vec<String> = if i == 1 { vec!["b".to_string()] } else { Vec::new() };
        let given = gate_set::verdict(&m, &current, &error, &lost, l.attempts + 1, 300);
        let against = Against { version: int_of(&net[2]), recall: current.clone(), error: error.clone() };
        let at = 6 + i64::try_from(i).expect("a time");
        let record = train_ladder::record(v, &against, &given, &m, 300, l.attempts + 1, at);
        l = l.judged(&l.by_version(v).expect("just made").clone(), record, &given);
        let text = l.encode().expect("a ladder is written");
        let again = train_ladder::decode(&text).expect("the port's own ladder").encode();
        out.push(json!([
            verdict(&given),
            near_text(&text.replace("NaN", "null").replace("Infinity", "null")),
            l.next(),
            l.in_use,
            l.last_gate().map(|g| g.candidate),
            l.rated(0).map(|r| double_bits(r.elo)),
            l.rated(99).map(|r| double_bits(r.elo)),
            again.expect("a ladder is written") == text,
        ]));
    }
    json!(out)
}

// ---- train-words ------------------------------------------------------------------------------------------------------

fn event(e: &TrainEvent) -> Value {
    match e {
        TrainEvent::Start { tier, records, skipped } => json!(["start", tier, records, skipped]),
        TrainEvent::Step(s) => json!([
            "step",
            s.step,
            double_bits(s.loss),
            double_bits(s.policy_loss),
            double_bits(s.value_loss),
            double_bits(s.lr),
            double_bits(s.steps_per_second)
        ]),
        TrainEvent::Eval(e) => json!([
            "eval",
            e.step,
            double_bits(e.val_loss),
            double_bits(e.top1),
            rows(&e.value_error),
            double_bits(e.objective),
            rows(&e.baseline),
            e.held_out
        ]),
        TrainEvent::Done(d) => json!(["done", d.checkpoint, d.finished, d.stopped]),
        TrainEvent::Failed(why) => json!(["failed", why]),
        TrainEvent::Other(text) => json!(["other", text]),
    }
}

/// `train-words`.
pub fn train_words(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "config" => json!(
            kotlinx::decode::<TrainConfig>(text(input, "text"), &LOOSE)
                .ok()
                .map(|c| json!([written(&c.bounded(), &LOOSE), c.json()]))
        ),
        "said" => json!([
            trainer_link::LIMITS,
            train_words::INSTALL,
            train_words::MODULES,
            train_words::CHECK,
            double_bits(hardware_plan::SLOW_STEPS),
            hardware_plan::PHONE_INT8
        ]),
        "event" => event(&TrainEvent::parse(text(input, "line"))),
        "export" => {
            let e = Exported::parse(text(input, "line"));
            json!([e.ok, e.vocab_hash, e.heads, e.tier, e.bytes, e.error])
        }
        "curves" => {
            let mut c = TrainCurves::default();
            for line in texts(input, "lines") {
                c.add(TrainEvent::parse(&line));
            }
            json!([
                train_words::curves(&c),
                c.plateaued(3),
                c.plateaued(1),
                c.diverged(),
                c.overfitting(3),
                c.overfitting(1),
                c.done.clone().map(|d| event(&TrainEvent::Done(d))),
                c.failed,
                c.steps.len(),
                c.evals.len()
            ])
        }
        "plans" => {
            let of = |t: &String| {
                let p: HardwareProbe = kotlinx::decode(t, &LOOSE).expect("Kotlin's own probe");
                let own = hardware_plan::of(&p, p.cpu_cores);
                let plans = [own.clone(), hardware_plan::of(&p, 3), hardware_plan::of(&p, i32::MIN)];
                let mut out: Vec<Value> = plans.iter().map(|p| json!(written(p, &Config::DEFAULT))).collect();
                out.extend([json!(train_words::probe(&p)), json!(train_words::plan(&own))]);
                out.push(json!(hardware_plan::gpu(&p)));
                out
            };
            json!(texts(input, "probes").iter().map(of).collect::<Vec<_>>())
        }
        "probe" => json!(hardware_plan::parse(text(input, "text")).map(|p| written(&p, &Config::DEFAULT))),
        "force" => {
            let prefs: Vec<MapperTrainPrefs> = texts(input, "prefs")
                .iter()
                .map(|t| kotlinx::decode(t, &LOOSE).expect("Kotlin's own settings"))
                .collect();
            let mut out: Vec<Value> = prefs
                .iter()
                .map(|p| {
                    let plan = train_words::plan_in_force(p, 6);
                    json!([written(&plan, &Config::DEFAULT), train_words::plan(&plan)])
                })
                .collect();
            let mine = prefs[1].plan.clone().expect("the person's plan");
            let probe = prefs[3].probe.clone().expect("a probe");
            let probed = hardware_plan::of(&probe, probe.cpu_cores);
            let fresh: HardwarePlan = kotlinx::constant("{}");
            for plan in [hardware_plan::next(&mine, &probed), hardware_plan::next(&fresh, &mine)] {
                out.push(json!(written(&plan, &Config::DEFAULT)));
            }
            json!(out)
        }
        "missing" => json!(train_words::missing_of(text(input, "text")).map(|m| json!([m, train_words::missing(&m)]))),
        "gate" => {
            let of = |t: &String| {
                let record: GateRecord = kotlinx::decode(t, &LOOSE).expect("Kotlin's own record");
                train_words::gate(&record)
            };
            json!(texts(input, "records").iter().map(of).collect::<Vec<_>>())
        }
        "ladders" => {
            let sets: Vec<Option<GateSet>> = list(input, "sets")
                .iter()
                .map(|t| t.as_str().map(|t| gate_set::decode(t).expect("Kotlin's own set")))
                .collect();
            let of = |t: &String| {
                let l = train_ladder::decode(t).expect("Kotlin's own ladder");
                let held: Vec<String> = sets.iter().map(|s| train_words::held_out(&l, s.as_ref())).collect();
                json!([train_words::ladder(&l), held])
            };
            json!(texts(input, "ladders").iter().map(of).collect::<Vec<_>>())
        }
        other => panic!("no such question: {other}"),
    })
}

// ---- A network made up ------------------------------------------------------------------------------------------------

type Log = Rc<RefCell<Vec<String>>>;

struct Net {
    version: i32,
    hash: String,
    heads: Vec<String>,
    mean: Vec<f64>,
    value: f64,
    log: Log,
}

fn net(version: i32, hash: &str, heads: Vec<String>, value: f64, log: &Log) -> Rc<dyn PriorNet> {
    let mean = heads.iter().map(|_| 1.0).collect();
    Rc::new(Net { version, hash: hash.to_string(), heads, mean, value, log: log.clone() })
}

impl PriorNet for Net {
    fn version(&self) -> i32 {
        self.version
    }

    fn vocab_hash(&self) -> &str {
        &self.hash
    }

    fn heads(&self) -> &[String] {
        &self.heads
    }

    fn head_mean(&self) -> &[f64] {
        &self.mean
    }

    fn run(&self, b: &NetBatch) -> NetOut {
        if b.size > 1 {
            self.log.borrow_mut().push(format!(
                "net {} asked of {}, {} tokens and {} moves",
                self.version, b.size, b.token_count, b.move_count
            ));
        }
        let score = |i: usize| -> f32 {
            if !b.move_mask[i] {
                return -1e9;
            }
            let mut sum = 0;
            let mut by = i64::from(self.version) * 3 + 5;
            for x in &b.moves[i * 4..i * 4 + 4] {
                sum += x * by;
                by += 6;
            }
            // The position looked at counts too, so an order kept for one is not another's.
            #[allow(clippy::cast_possible_truncation)]
            let step = b.step[i / b.move_count] as i64;
            f32::from(u8::try_from(sum * (1 + step) % 11).expect("under eleven"))
        };
        let mut value = Vec::new();
        for _ in 0..b.size {
            let mut x = self.value;
            for _ in &self.heads {
                value.push(x.to_string().parse().expect("a number"));
                x += 0.125;
            }
        }
        NetOut { policy: (0..b.size * b.move_count).map(score).collect(), value }
    }

    fn close(&self) {
        self.log.borrow_mut().push(format!("net {} closed", self.version));
    }
}

fn deck_of(v: &Value) -> GoldfishDeck {
    let mut deck = GoldfishDeck::new(ints(field(v, "main")), ints(field(v, "extra")));
    deck.id = maybe(v, "id").map(str::to_string);
    deck.fingerprint = text(v, "fingerprint").to_string();
    deck
}

fn plan<'k>(deck: &GoldfishDeck, kit: &'k GoldfishKit, first: bool, hands: i32, seed: i64, budget: i32) -> Plan<'k> {
    let mut setup = MapperSetup::new(deck.clone());
    (setup.first, setup.hands, setup.seed, setup.budget) = (first, hands, seed, budget);
    Plan::new(&setup, kit)
}

// ---- train-prior ------------------------------------------------------------------------------------------------------

fn token(v: &Value) -> [i32; 5] {
    ints(v).try_into().expect("five")
}

/// `train-prior`.
pub fn train_prior(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "vocab" => {
            let cards = ints(field(input, "cards"));
            let of = |previous: &Value| {
                let v = MapperVocab::new(&cards, &ints(previous));
                let at = |c: &Value| v.index_of(c.as_i64().map(|c| i32::try_from(c).expect("a card")));
                json!([v.cards(), v.json(), v.hash(), list(input, "asked").iter().map(at).collect::<Vec<_>>()])
            };
            let mut out: Vec<Value> = list(input, "previous").iter().map(of).collect();
            out.extend([json!(training_export::PAD), json!(training_export::UNKNOWN)]);
            out.extend([json!(training_export::VERSION), json!(training_export::MOST_RECORDS)]);
            json!(out)
        }
        "readVocab" => json!(training_export::read_vocab(text(input, "text"))),
        "readHeads" => json!(training_export::read_heads(text(input, "text"))),
        "heads" => {
            let of = |t: &[&str]| t.iter().map(ToString::to_string).collect::<Vec<_>>();
            json!([
                training_export::grown_heads(&of(&["a", "b", "a", "c"]), &of(&["c", "x", "c"])),
                training_export::grown_heads(&of(&["a", "b"]), &[]),
                training_export::heads(&of(&["a\"", "b"])),
                training_export::heads(&training_export::board_heads())
            ])
        }
        "cut" => {
            let of = |t: &Value| net_prior::cut(items(t).iter().map(token).collect());
            json!(list(input, "of").iter().map(of).collect::<Vec<_>>())
        }
        "batch" => {
            let position = |p: &Value| NetPosition {
                tokens: items(&p[0]).iter().map(token).collect(),
                moves: items(&p[1]).iter().map(|m| ints(m).try_into().expect("four")).collect(),
                step: int_of(&p[2]),
            };
            let of = |all: &Value| {
                let b = net_prior::batch(&items(all).iter().map(position).collect::<Vec<_>>());
                let steps: Vec<f64> = b.step.iter().map(|s| f64::from(*s)).collect();
                json!([
                    b.size,
                    b.token_count,
                    b.move_count,
                    b.tokens,
                    b.token_mask,
                    doubles(&steps),
                    b.moves,
                    b.move_mask
                ])
            };
            json!(list(input, "of").iter().map(of).collect::<Vec<_>>())
        }
        "rank" => {
            let of = |p: &Value| {
                let policy: Vec<f32> = items(&p[0])
                    .iter()
                    .map(|x| double_of(x).to_string().parse().expect("a number a Float holds"))
                    .collect();
                net_prior::rank(&policy, usize::try_from(long_of(&p[1])).expect("a count"))
            };
            json!(list(input, "of").iter().map(of).collect::<Vec<_>>())
        }
        "records" => records(input),
        "placed" => placed(input),
        "tables" => tables(input),
        "refusal" => {
            let hash = text(input, "hash");
            let log = Log::default();
            let of = |t: &[&str]| t.iter().map(ToString::to_string).collect::<Vec<_>>();
            let refused = |its: &str, heads: &[&str], asked: &[&str]| {
                net_prior::refusal(&*net(4, its, of(heads), 0.0, &log), hash, &of(asked))
            };
            let other = net(4, "other", Vec::new(), 0.0, &log);
            // The vocabulary of the lane's own deck, whose hash was handed in: the message is all that is asked.
            let refusal = NetPrior::new(other, Rc::new(MapperVocab::new(&[], &[])), 1).err();
            let empty = MapperVocab::new(&[], &[]).hash();
            json!([
                refused(hash, &["a"], &["a"]),
                refused("other", &["a"], &["a"]),
                refused(hash, &["a", "b"], &["b", "a"]),
                net_prior::fingerprint(&*net(4, "h", Vec::new(), 0.0, &log)),
                refusal.map(|why| why.replace(&empty, hash))
            ])
        }
        other => panic!("no such question: {other}"),
    })
}

fn size(v: &Value) -> usize {
    usize::try_from(long_of(v)).expect("a count")
}

fn records(input: &Value) -> Value {
    let kit = kit_of(&ints(field(input, "withheld")));
    let (deck, deal) = (deck_of(field(input, "deck")), deal_of(field(input, "deal")));
    let (budget, most, version) = (int(input, "budget"), size(field(input, "most")), int(input, "net"));
    let cards: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)).collect();
    let vocab = Rc::new(MapperVocab::new(&cards, &[]));
    let plan = plan(&deck, &kit, true, 1, 1, budget).maps;
    let t = deal.table(&plan.main, &plan.extra, &kit).expect("a deal the deck makes");
    let heads = training_export::board_heads();
    let by = (version > 0).then(|| net(version, &vocab.hash(), heads.clone(), 0.5, &Log::default()));
    let prior: Rc<dyn MovePrior> = by.as_ref().map_or_else(map_search::none, |net| {
        Rc::new(NetPrior::new(net.clone(), vocab.clone(), 8).expect("a network of this vocabulary"))
    });
    let set = map_search::Settings {
        budget,
        depth: plan.depth,
        ordered: plan.ordered,
        zones_matter: plan.zones,
        prior: prior.clone(),
        trace: true,
        trace_most: most,
        ..map_search::Settings::default()
    };
    let m = MapSearch::new(&kit, set).map(&t, &deal.fodder_uids(&t));
    let next = fx_engine::next(&t);
    let moves = map_moves::distinct(&t, next, fx_rules::open(&t), plan.ordered);
    let start = net_prior::encode(&t, next, 2, &moves, &vocab);
    // One position's moves in one order, in the other, and in the first again.
    let turned: Vec<_> = moves.iter().rev().cloned().collect();
    let ordered = by.is_some().then(|| {
        let of = |of: &[_]| {
            let of = prior.order(&t, next, of, 2);
            of.iter().map(|m| training_export::move_row(&t, m, &vocab)).collect::<Vec<_>>()
        };
        let one = net(version, &vocab.hash(), training_export::board_heads(), 0.5, &Log::default());
        let one = NetPrior::new(one, vocab.clone(), 1).expect("a network of this vocabulary");
        let at = |step: i32| {
            let of = one.order(&t, next, &moves, step);
            of.iter().map(|m| training_export::move_row(&t, m, &vocab)).collect::<Vec<_>>()
        };
        [of(&moves), of(&turned), of(&moves), at(0), at(1), at(2), at(0)]
    });
    let name = by.map_or_else(|| "none".to_string(), |net| net_prior::fingerprint(&*net));
    let heads: Vec<String> = heads.into_iter().chain(["through:x".to_string()]).collect();
    let lines = training_export::records(&deal, &m, &vocab, &heads, &name, most);
    json!([lines, m.moves, m.complete, start.tokens, start.moves, start.step, ordered])
}

fn placed(input: &Value) -> Value {
    let kit = kit_of(&ints(field(input, "withheld")));
    let (deck, deal) = (deck_of(field(input, "deck")), deal_of(field(input, "deal")));
    let cards: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)).collect();
    let vocab = MapperVocab::new(&cards, &[]);
    let plan = plan(&deck, &kit, true, 1, 1, 60).maps;
    let mut t = deal.table(&plan.main, &plan.extra, &kit).expect("a deal the deck makes");
    let seen = |t: &FxTable| [0, 1].map(|seat| training_export::tokens(t, seat, &vocab));
    let mut out = vec![seen(&t)];
    for action in texts_of(field(input, "actions")) {
        let action: DuelAction = kotlinx::decode(&action, &Config::DEFAULT).expect("Kotlin's own action");
        if let Ok(next) = rules::apply_all(&t.state, &[action], Some(0)).expect("no throw") {
            t.state = next;
        }
        out.push(seen(&t));
    }
    json!(out)
}

fn tables(input: &Value) -> Value {
    let kit = kit_of(&[]);
    let deck = deck_of(field(input, "deck"));
    let budget = int(input, "budget");
    let vocab = MapperVocab::new(&deck.main.iter().map(|c| kit.canonical(*c)).collect::<Vec<_>>(), &[]);
    let plan = plan(&deck, &kit, true, 3, 11, budget);
    let of = |deal: &MapDeal| {
        let t = deal.table(&plan.main, &plan.extra, &kit).expect("a deal the deck makes");
        let set = map_search::Settings {
            budget,
            depth: 60,
            ordered: plan.maps.ordered,
            zones_matter: plan.maps.zones,
            trace: true,
            trace_most: 300,
            ..map_search::Settings::default()
        };
        let m = MapSearch::new(&kit, set).map(&t, &deal.fodder_uids(&t));
        let node = |n: &map_search::Node| {
            let moves: Vec<_> = n.moves.iter().map(|m| training_export::move_row(&n.table, m, &vocab)).collect();
            let read = format!("{:?}{moves:?}", training_export::tokens(&n.table, n.seat, &vocab));
            sha256::hex_text(&read)[..12].to_string()
        };
        m.nodes.iter().map(node).collect::<Vec<_>>()
    };
    json!(plan.deals.iter().map(of).collect::<Vec<_>>())
}

// ---- train-loop -------------------------------------------------------------------------------------------------------

/// A `LinkedHashMap` of files, and what a step changed of them.
#[derive(Default)]
struct Folder {
    files: RefCell<Vec<(String, String)>>,
    changed: RefCell<HashMap<String, Option<String>>>,
    log: Log,
    /// The write after which the app is closed, how many there were, and what was on the disk then.
    killed: Cell<i32>,
    writes: Cell<i32>,
    disk: RefCell<Option<Vec<(String, String)>>>,
}

fn under(name: &str, rel: &str) -> bool {
    name.strip_prefix(rel).is_some_and(|rest| rest.starts_with('/'))
}

impl TrainStore for Folder {
    fn read(&self, rel: &str) -> Option<String> {
        self.files.borrow().iter().find(|(k, _)| k == rel).map(|(_, t)| t.clone())
    }

    fn write(&self, rel: &str, text: &str) {
        let mut files = self.files.borrow_mut();
        match files.iter_mut().find(|(k, _)| k == rel) {
            Some(held) => held.1 = text.to_string(),
            None => files.push((rel.to_string(), text.to_string())),
        }
        self.changed.borrow_mut().insert(rel.to_string(), Some(text.to_string()));
        // The ladder's ratings may differ in their last place, so what it holds is compared apart.
        let hash = if rel == train_loop::LADDER { String::new() } else { format!(" {}", &sha256::hex_text(text)[..8]) };
        self.log.borrow_mut().push(format!("write {rel}{hash}"));
        self.writes.set(self.writes.get() + 1);
        if self.writes.get() == self.killed.get() {
            *self.disk.borrow_mut() = Some(files.clone());
        }
    }

    fn delete(&self, rel: &str) {
        self.files.borrow_mut().retain(|(k, _)| {
            let gone = k == rel || under(k, rel);
            if gone {
                self.changed.borrow_mut().insert(k.clone(), None);
                self.log.borrow_mut().push(format!("delete {k}"));
            }
            !gone
        });
    }

    fn list(&self, rel: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for (k, _) in self.files.borrow().iter().filter(|(k, _)| under(k, rel)) {
            let name = k[rel.len() + 1..].split('/').next().unwrap_or("").to_string();
            if !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }

    fn path(&self, rel: &str) -> String {
        format!("/made/{rel}")
    }
}

/// What the script says of the trainer and the network's file.
struct Made {
    folder: Rc<Folder>,
    log: Log,
    lines: Vec<String>,
    exported: String,
    load: String,
    value: f64,
}

impl Made {
    fn run(&self) -> (String, Vec<String>) {
        let read = |rel: &str| self.folder.read(rel).unwrap_or_default();
        let heads = training_export::read_heads(&read(train_loop::HEADS)).unwrap_or_default();
        (sha256::hex_text(&read(train_loop::VOCAB))[..16].to_string(), heads)
    }
}

fn made(path: &str) -> &str {
    path.strip_prefix("/made/").expect("a path of the folder's")
}

impl TrainHelper for Made {
    fn train(&self, what: &Training<'_>, _: &gate_set::Stop, told: &mut dyn FnMut(TrainEvent)) -> Option<TrainEvent> {
        let held = self.folder.read(&format!("{}/checkpoint.pt", made(what.out)));
        self.log.borrow_mut().push(format!(
            "train {} {} {} {} {} {}",
            what.data,
            what.out,
            what.tier.serial_name(),
            what.resume,
            held.as_deref().unwrap_or("null"),
            what.config.json()
        ));
        self.folder.write(&format!("{}/checkpoint.pt", made(what.out)), "weights");
        let mut end = None;
        for line in &self.lines {
            let e = TrainEvent::parse(line);
            told(e.clone());
            if matches!(e, TrainEvent::Done(_) | TrainEvent::Failed(_)) {
                end = Some(e);
            }
        }
        end
    }

    fn export(&self, checkpoint: &str, out: &str) -> Exported {
        self.log.borrow_mut().push(format!("export {checkpoint} {out}"));
        self.folder.write(made(out), "onnx");
        let (hash, heads) = self.run();
        Exported::parse(&self.exported.replace("HASH", &hash).replace("HEADS", &heads.join(",")))
    }
}

impl NetLoader for Made {
    fn load(&self, path: &str, version: i32) -> Result<Rc<dyn PriorNet>, Option<String>> {
        self.log.borrow_mut().push(format!("load {path} {version}"));
        let (hash, heads) = self.run();
        let how = match self.load.strip_prefix("old ") {
            Some(how) if version == 1 => how,
            Some(_) => "ok",
            None => &self.load,
        };
        match how {
            "ok" => Ok(net(version, &hash, heads, self.value, &self.log)),
            "other" => Ok(net(version, "other", Vec::new(), self.value, &self.log)),
            "silent" => Err(None),
            why => Err(Some(why.to_string())),
        }
    }
}

fn outcome(o: &Outcome) -> Value {
    let kind = match o.kind {
        Kind::Judged => "JUDGED",
        Kind::Paused => "PAUSED",
        Kind::Failed => "FAILED",
        Kind::Nothing => "NOTHING",
    };
    json!([kind, o.words, o.gate.as_ref().map(|g| near_text(&written(g, &Config::DEFAULT)))])
}

/// A gate set of many hands whose hand-written order found nothing, so that a network can pass at all.
fn easy(deck: &GoldfishDeck, kit: &GoldfishKit, sizes: &GateSizes) -> GateSet {
    let mut deals: Vec<MapDeal> = Vec::new();
    for deal in [true, false].into_iter().flat_map(|first| plan(deck, kit, first, 120, 77, sizes.exhaustive).deals) {
        if deals.len() < 30 && !deals.iter().any(|d| gate_set::key(d) == gate_set::key(&deal)) {
            deals.push(deal);
        }
    }
    let maps = plan(deck, kit, true, 1, 1, sizes.exhaustive).maps;
    let hand = |d: &MapDeal| {
        let t = d.table(&maps.main, &maps.extra, kit).expect("a deal the deck makes");
        let set = map_search::Settings {
            budget: sizes.budget,
            depth: maps.depth,
            ordered: maps.ordered,
            zones_matter: maps.zones,
            ..map_search::Settings::default()
        };
        let m = MapSearch::new(kit, set).map(&t, &d.fodder_uids(&t));
        let mut front = m.front();
        front.sort();
        let most = Map(training_export::board_heads()
            .into_iter()
            .zip([0.5, 0.625, 0.75, 0.875, 1.0, 1.125, 1.25, 1.375, 1.5])
            .collect());
        GateDeal { deal: d.clone(), front, most, moves: m.moves, bare: 0.0 }
    };
    GateSet {
        version: gate_set::VERSION,
        print: gate_set::print(deck, kit, sizes),
        budget: sizes.budget,
        hands: deals.iter().map(hand).collect(),
        skipped: 0,
    }
}

fn told(p: &Progress) -> String {
    let e = p.event.as_ref().map(|e| format!(" {}", event(e))).unwrap_or_default();
    format!("told {} {}/{} {}{e}", p.phase, p.done, p.total, p.words)
}

fn held_out(input: &Value) -> Value {
    let kit = kit_of(&ints(field(input, "withheld")));
    let deck = deck_of(field(input, "deck"));
    let sizes = GateSizes { hands: int(input, "hands"), budget: 40, exhaustive: 260 };
    let never: gate_set::Stop = Rc::new(|| false);
    let set =
        gate_set::build(&deck, &kit, &sizes, (1, &Crew::default()), &never, &mut || {}).expect("nothing stopped it");
    let cards: Vec<i32> = deck.main.iter().chain(&deck.extra).map(|c| kit.canonical(*c)).collect();
    let vocab = Rc::new(MapperVocab::new(&cards, &[]));
    let run = GateRun::new(&set, &deck, &kit, vocab.clone());
    let heads = training_export::board_heads();
    let net = net(2, &vocab.hash(), heads.clone(), 0.5, &Log::default());
    let first = &set.hands[0];
    let kept =
        |key: &str, words: &str| Confirmed { deal: first.deal.clone(), key: key.to_string(), words: words.to_string() };
    let kept = [kept(&first.front[0], "Found"), kept("no such", " "), kept("nor this", "Lost")];
    let m = run.measure(&net, None, &never, &mut || {}).expect("nothing stopped it");
    let nears = |of: &[(String, f64)]| of.iter().map(|(k, x)| json!([k, close(*x)])).collect::<Vec<_>>();
    json!([
        set.encode().expect("a set is written"),
        rows(&m.recall),
        nears(&m.value_error),
        nears(&run.mean_error(&heads, &[1.0, 0.5])),
        run.regressions(&net, None, &kept, &never),
    ])
}

#[allow(clippy::too_many_lines)]
fn script(input: &Value) -> Value {
    let kit = kit_of(&ints(field(input, "withheld")));
    let decks = field(input, "decks");
    let sizes: Vec<i32> = ints(field(input, "sizes"));
    let count = |i: usize| usize::try_from(sizes[i]).expect("a count");
    let gate = GateSizes { hands: sizes[5], budget: sizes[6], exhaustive: sizes[7] };
    let sizes = TrainSizes {
        hands: sizes[0],
        budget: sizes[1],
        records_per_map: count(2),
        records_per_round: count(3),
        window: sizes[4],
        gate,
    };
    let kept = |c: &Value| Confirmed {
        deal: deal_of(&c[0]),
        key: c[1].as_str().expect("a key").to_string(),
        words: c[2].as_str().expect("words").to_string(),
    };
    let confirmed: Vec<Confirmed> = list(input, "confirmed").iter().map(kept).collect();
    let folder = Rc::new(Folder::default());
    *folder.files.borrow_mut() = pairs(input, "start");
    let log = folder.log.clone();
    let mut it = Made {
        folder: folder.clone(),
        log: log.clone(),
        lines: vec![
            r#"{"event":"start","tier":"M","records_train":30}"#.to_string(),
            r#"{"event":"step","step":20,"loss":1.5}"#.to_string(),
            r#"{"event":"done","checkpoint":"c"}"#.to_string(),
        ],
        exported: r#"{"event":"exported","ok":true,"vocab_hash":"HASH","heads":"HEADS","tier":"M","bytes":2600000}"#
            .to_string(),
        load: "ok".to_string(),
        value: 0.5,
    };
    let mut deck = deck_of(field(decks, "scouts"));
    let mut machine: HardwarePlan = kotlinx::constant("{}");
    (machine.tier, machine.batch, machine.workers, machine.minutes) = (ModelTier::M, 96, 1, 7);
    let tick = Cell::new(0);
    let now = || {
        tick.set(tick.get() + 1);
        tick.get()
    };
    let mut out = Vec::new();
    for s in list(input, "steps") {
        folder.changed.borrow_mut().clear();
        folder.writes.set(0);
        folder.killed.set(if s[0] == "killed" { int_of(&s[1]) } else { 0 });
        log.borrow_mut().clear();
        let word = |i: usize| s[i].as_str().unwrap_or_else(|| panic!("no text at {i}: {s}"));
        let mut end = Value::Null;
        let mut other = None;
        match word(0) {
            "write" => folder.write(word(1), word(2)),
            "delete" => folder.delete(word(1)),
            // The step itself is still answered of the deck before it, as Kotlin answers it.
            "deck" => other = Some(deck_of(field(decks, word(1)))),
            "workers" => machine.workers = int_of(&s[1]),
            "trainer" => it.lines = texts_of(&s[1]),
            "export" => it.exported = word(1).to_string(),
            "load" => (it.load, it.value) = (word(1).to_string(), double_of(&s[2])),
            "easy" => {
                let set = easy(&deck, &kit, &sizes.gate).encode().expect("a set is written");
                folder.write(train_loop::GATE, &set);
            }
            _ => {}
        }
        let (count, halt) = (Cell::new(0), Rc::new(Cell::new(false)));
        let at = s.get(1).and_then(Value::as_i64).filter(|_| s[0] == "round");
        let tell = |p: Progress| {
            count.set(count.get() + 1);
            log.borrow_mut().push(told(&p));
            if at == Some(count.get()) {
                halt.set(true);
            }
        };
        let phase = if matches!(word(0), "round" | "gate") { s.get(1).and_then(Value::as_str) } else { None };
        let (phase, halted, files) = (phase.map(str::to_string), halt.clone(), folder.clone());
        let stop: gate_set::Stop = Rc::new(move || {
            let state = || files.read(train_loop::STATE).and_then(|t| train_loop::decode_state(&t));
            halted.get() || phase.is_some() && state().map(|s| s.phase) == phase
        });
        let l = TrainLoop {
            deck: &deck,
            kit: &kit,
            store: &*folder,
            helper: &it,
            loader: &it,
            plan: &machine,
            sizes,
            confirmed: &confirmed,
            now: &now,
            told: &tell,
            crew: Crew::default(),
        };
        match word(0) {
            // Killed: the app closed after a write, so nothing the round does from there is on the disk.
            "round" | "killed" => end = outcome(&l.round(&stop)),
            "renamed" => {
                let mut ladder = l.ladder().expect("a ladder");
                for hand in ladder.versions.iter_mut().filter_map(|v| v.recall.0.first_mut()) {
                    hand.0 = "x".to_string();
                }
                folder.write(train_loop::LADDER, &ladder.encode().expect("a ladder is written"));
            }
            "short" => {
                let mut ladder = l.ladder().expect("a ladder");
                for v in &mut ladder.versions {
                    let of = if word(1) == "recall" { &mut v.recall.0 } else { &mut v.value_error.0 };
                    if !of.is_empty() {
                        of.remove(0);
                    }
                }
                folder.write(train_loop::LADDER, &ladder.encode().expect("a ladder is written"));
            }
            "gate" => end = outcome(&l.gate(&stop)),
            "tune" => {
                let config = kotlinx::decode::<TrainConfig>(word(1), &LOOSE).expect("the case's own settings");
                end = json!(l.tune(&config, word(2)).map(|c| c.json()));
            }
            "note" => l.note(word(1), word(2)),
            "use" => {
                let mut ladder = l.ladder().expect("a ladder");
                ladder.in_use = int_of(&s[1]);
                folder.write(train_loop::LADDER, &ladder.encode().expect("a ladder is written"));
            }
            _ => {}
        }
        let shown = |(k, t): (&String, &Option<String>)| {
            let shown = match t {
                None => Value::Null,
                Some(t) if k == train_loop::LADDER && t.starts_with("{\"v") => near_text(t),
                Some(t) if crate::learn::units(t) > 6_000 => {
                    json!([sha256::hex_text(t)[..16], crate::learn::units(t)])
                }
                Some(t) => json!(t),
            };
            (k.clone(), shown)
        };
        let files: serde_json::Map<String, Value> = folder.changed.borrow().iter().map(shown).collect();
        let state =
            json!([l.state().map(|s| s.phase), l.ladder().map(|l| l.in_use), l.vocab().hash(), l.heads().len()]);
        out.push(json!({ "end": end, "log": *log.borrow(), "files": files, "state": state }));
        deck = other.unwrap_or(deck);
        if let Some(disk) = folder.disk.take() {
            *folder.files.borrow_mut() = disk;
        }
    }
    json!(out)
}

/// `train-loop`.
pub fn train_loop(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "script" => script(input),
        "heldOut" => held_out(input),
        "stateFile" => {
            json!(train_loop::decode_state(text(input, "text")).map(|s| s.encode().expect("a state is written")))
        }
        "names" => {
            let of = |n: i32| {
                json!([train_loop::records(n), train_loop::round_dir(n), train_loop::net(n), train_loop::round_seed(n)])
            };
            let s = TrainSizes::default();
            let sizes = format!(
                "TrainSizes(hands={}, budget={}, recordsPerMap={}, recordsPerRound={}, window={}, gateHands={}, gateBudget={}, exhaustive={})",
                s.hands,
                s.budget,
                s.records_per_map,
                s.records_per_round,
                s.window,
                s.gate.hands,
                s.gate.budget,
                s.gate.exhaustive
            );
            json!([
                (["idle", "mapping", "training", "exporting", "gating", "x"].map(train_loop::words)),
                ([1, 2, -1].map(of)),
                (1..=1000).all(|n| train_loop::round_seed(n) != gate_set::GATE_SEED),
                sizes,
                [
                    train_loop::STATE,
                    train_loop::LADDER,
                    train_loop::GATE,
                    train_loop::RUN,
                    train_loop::VOCAB,
                    train_loop::HEADS,
                    train_loop::ROUNDS,
                    train_loop::NETS,
                    train_loop::CHECKPOINT,
                    train_loop::GATE_BUILD,
                    train_loop::PERSON,
                    train_loop::AI,
                    train_loop::LOOP,
                ],
                [
                    json!(train_loop::NO_PRIOR_EVERY),
                    json!(train_loop::LOG),
                    json!(train_loop::VERSION),
                    json!(net_prior::SLOTS),
                    json!(net_prior::MAX_TOKENS),
                    json!(net_prior::MAX_MOVES),
                ],
            ])
        }
        other => panic!("no such question: {other}"),
    })
}

// ---- mapper-files -----------------------------------------------------------------------------------------------------

/// `mapper-files`.
pub fn mapper_files(input: &Value) -> Value {
    asked(input, |input| match text(input, "op") {
        "names" => {
            let of = |id: &String| {
                json!([
                    mapper_files::deck(id),
                    mapper_files::library(id, true),
                    mapper_files::library(id, false),
                    mapper_files::run(id, true),
                    mapper_files::run(id, false),
                    mapper_files::starters(id, true),
                    mapper_files::starters(id, false),
                    mapper_files::presets(id),
                    mapper_files::suite(id)
                ])
            };
            let mut out: Vec<Value> = texts(input, "of").iter().map(of).collect();
            out.extend([json!(mapper_files::DIR), json!(mapper_files::TRAIN)]);
            json!(out)
        }
        "syncs" => json!(texts(input, "of").iter().map(|r| mapper_files::syncs(r)).collect::<Vec<_>>()),
        "starters" => json!(mapper_files::decode_starters(text(input, "text")).map(|r| {
            let from = |of: &[&str]| of.iter().map(ToString::to_string).collect::<Vec<_>>();
            json!([
                r.encode().expect("a table is written"),
                r.stale("p1", "l"),
                r.stale("p2", "l"),
                r.stale("p1", "m"),
                r.adopted(&from(&["p0", "p1"]), "p9").deck,
                r.adopted(&from(&["p1"]), "").deck,
                r.adopted(&[], "p9").deck
            ])
        })),
        "presets" => json!(mapper_files::decode_presets(text(input, "text")).map(|p| {
            let added = BoardPreset {
                id: "mine".to_string(),
                name: "New".to_string(),
                filters: vec![BoardFilter { head: "negates".to_string(), min: Some(2.0), max: None }],
                weights: Map(vec![("negates".to_string(), 1.0)]),
                ..BoardPreset::default()
            };
            let encoded = |p: &mapper_files::MapperPresets| p.encode().expect("presets are written");
            let name = |id: &str| p.by_id(id).map(|p| p.name);
            json!([
                encoded(&p),
                encoded(&p.put(added)),
                encoded(&p.remove("mine")),
                encoded(&p.remove("none")),
                p.all().into_iter().map(|p| (p.id, p.name)).collect::<Vec<_>>(),
                name("default"),
                name("mine"),
                name("none")
            ])
        })),
        "compared" => compared(input),
        "chances" => {
            json!(list(input, "of").iter().map(|p| compare_words::p_value(double_of(p))).collect::<Vec<_>>())
        }
        other => panic!("no such question: {other}"),
    })
}

fn compared(input: &Value) -> Value {
    let n = ints(field(input, "paired"));
    let p = Paired {
        both: n[0],
        only_a: n[1],
        only_b: n[2],
        neither: n[3],
        undecided_a: n[4],
        undecided_b: n[5],
        swing_a: n[6],
        swing_b: n[7],
    };
    let check = |unwritten: &[i32], questions: &[&str], removed: &[(i32, i32)], added: &[(i32, i32)]| {
        Some(Check {
            unwritten: unwritten.to_vec(),
            questions: questions.iter().map(ToString::to_string).collect(),
            diff: Diff { removed: removed.to_vec(), added: added.to_vec() },
        })
    };
    let guards = [
        None,
        check(&[], &["A hand trap was cut."], &[(1, 1)], &[]),
        check(&[7], &["q"], &[], &[(7, 1)]),
        check(&[7, 8], &[], &[(8, 1)], &[(7, 1)]),
        check(&[], &[], &[], &[]),
    ];
    let mut out = Vec::new();
    for (j, guard) in guards.into_iter().enumerate() {
        let c = Comparison {
            paired: p,
            changed: Vec::new(),
            settled: false,
            stopped: j == 1,
            mapped_a: 0,
            mapped_b: 0,
            cached_a: 0,
            cached_b: 0,
            moves: 0,
            ms: 0,
            rechecked: 0,
            guard,
            kinds_a: Vec::new(),
            kinds_b: Vec::new(),
            held: 0,
            stressed_a: 0,
            stressed_b: 0,
        };
        out.push(if j == 0 {
            let words = compare_words::all(&c, "at least 1 interruption", "the change", &|c| format!("#{c}"));
            let mut words: Vec<Value> = words.into_iter().map(|w| json!(w)).collect();
            words.push(json!(compare_words::undecided(&p)));
            json!(words)
        } else {
            let change = if j == 1 { "élan" } else { "" };
            json!(compare_words::all(&c, "a board", change, &|c| format!("Card {c}")))
        });
    }
    out.push(json!([compare_words::interval(p.interval())]));
    json!(out)
}
