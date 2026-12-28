//! `ai-predict`, in the shapes `ParityAiPredict.kt` wrote Kotlin's answers.

use neue_core::ai::brain::brain_measure::{self, Reading};
use neue_core::ai::brain::{brain_pairs, brain_series};
use neue_core::ai::feedback::{self, Tap};
use neue_core::ai::predict::predictions::{self, Prediction};
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_core::kotlinx::Typed;
use neue_core::prep::backtest::{self, Call, Score};
use neue_core::prep::prep_plan;
use neue_core::stored::generated::PrepEvent;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::learn::{asked, double_of, field, int, int_of, list, long_of, maybe, text, texts, texts_of};
use crate::learn_proposals::{from_text, games, plain_text};

/// How far a logarithm's or a power's last bits may be from Kotlin's.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

/// The milliseconds of a day, by which the exporter names one.
const DAY: i64 = 86_400_000;

fn read<T: Typed>(input: &Value, key: &str) -> Vec<T> {
    list(input, key).iter().map(from_text).collect()
}

fn written<T: Typed>(of: &[T]) -> Value {
    of.iter().map(|x| json!(plain_text(x))).collect()
}

fn count(v: &Value) -> usize {
    usize::try_from(long_of(v)).expect("a count")
}

pub fn ai_predict(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "stored" => {
            let all = predictions::read(maybe(input, "text"));
            json!([
                written(&all),
                predictions::write(&all).expect("it writes"),
                all.iter().map(Prediction::open).collect::<Vec<_>>(),
                predictions::read_or_none(maybe(input, "text")).is_some()
            ])
        }
        "settle" => {
            let duels: Vec<DuelResult> = read(input, "duels");
            let events: Vec<PrepEvent> = read(input, "events");
            let now = long_of(field(input, "now"));
            written(&predictions::settle(&read(input, "of"), &duels, &games(input), &events, now))
        }
        "days" => list(input, "of").iter().map(|d| json!(prep_plan::epoch_day(d.as_str()))).collect(),
        "round" => json!(predictions::round_target(text(input, "event"), int(input, "round"))),
        "score" => {
            let all: Vec<Prediction> = read(input, "of");
            json!([score(&predictions::score(&all)), predictions::words(&all)])
        }
        "calls" => {
            let word = |v: &Value| v.as_str().expect("a text").to_string();
            let call = |v: &Value| Call {
                event: word(&v[0]),
                round: int_of(&v[1]),
                opponent: word(&v[2]),
                name: word(&v[3]),
                at: long_of(&v[4]),
                said: double_of(&v[5]),
                won: v[6].as_bool().expect("whether it was won"),
                before: usize::try_from(int_of(&v[7])).expect("a count"),
            };
            let calls = list(input, "of").iter().map(call).collect();
            score(&backtest::score(calls, count(field(input, "undecided"))))
        }
        "measured" => json!(brain_measure::predictions(&read(input, "of"))),
        "fixed" => json!([
            predictions::DUEL,
            predictions::ROUND,
            predictions::VERSION,
            predictions::PATH,
            predictions::ROUND_DAYS,
            predictions::ENOUGH,
            backtest::EDGES.iter().map(|e| double_bits(*e)).collect::<Vec<_>>(),
            double_bits(backtest::COIN),
            feedback::FILE,
            feedback::GOOD,
            feedback::NOT_GOOD,
            feedback::NOT_NOW,
            feedback::KINDS,
            feedback::DESK,
            feedback::QUIET_DAYS,
            brain_pairs::COUNTS,
            brain_pairs::MOST,
            duel_results::VERSION,
            duel_results::SET,
            duel_results::LP,
            duel_results::UNKNOWN,
            duel_results::AI_VS_AI,
            duel_results::FOLDER
        ]),
        op => tapped(op, input),
    }
}

fn score(s: &Score) -> Value {
    let call = |c: &Call| {
        json!([
            c.event,
            c.round,
            c.opponent,
            c.name,
            c.at,
            double_bits(c.said),
            c.won,
            c.before,
            double_bits(c.error())
        ])
    };
    let bin = |b: &backtest::Bin| {
        json!([double_bits(b.from), double_bits(b.to), b.n, double_bits(b.said), double_bits(b.won)])
    };
    let matchup = |m: &backtest::Matchup| {
        json!([m.opponent, m.name, m.calls, double_bits(m.brier), double_bits(m.said), double_bits(m.won)])
    };
    json!([
        s.calls.iter().map(call).collect::<Vec<_>>(),
        double_bits(s.brier),
        double_bits(s.skill),
        double_bits(s.ece),
        s.bins.iter().map(bin).collect::<Vec<_>>(),
        s.matchups.iter().map(matchup).collect::<Vec<_>>(),
        s.undecided
    ])
}

fn tapped(op: &str, input: &Value) -> Value {
    match op {
        "taps" => {
            let all = feedback::read(maybe(input, "text"));
            json!([written(&all), feedback::write(&all)])
        }
        "known" => {
            let n = int(input, "n");
            json!([
                feedback::crew(text(input, "crew"), n),
                feedback::swarm(text(input, "swarm"), n),
                texts(input, "of").iter().map(|t| feedback::known(t)).collect::<Vec<_>>()
            ])
        }
        "merge" => written(&feedback::merge(&read(input, "mine"), &read(input, "theirs"))),
        "latest" => {
            let of: Vec<Tap> = read(input, "of");
            feedback::latest(&of).iter().map(|(target, t)| json!([target, plain_text(t)])).collect()
        }
        "digest" => {
            let of: Vec<Tap> = read(input, "of");
            let (from, to) = (long_of(field(input, "from")), long_of(field(input, "to")));
            let day = |at: i64| format!("day {}", at / DAY);
            json!([
                feedback::quiet_days(&of, to),
                feedback::held(&of, to),
                feedback::digest(&of, from, to),
                feedback::report(&of, to, day, count(field(input, "most")))
            ])
        }
        op => brain(op, input),
    }
}

fn brain(op: &str, input: &Value) -> Value {
    match op {
        "plan" => {
            let (base, pairs) = (long_of(field(input, "base")), int(input, "pairs"));
            let games: Vec<Value> =
                brain_pairs::plan(base, pairs).iter().map(|g| json!([g.pair, g.seed, g.no_brain])).collect();
            json!([games, brain_pairs::tag(base, pairs), brain_pairs::words(base, pairs)])
        }
        "planned" => list(input, "of").iter().map(|t| json!(brain_pairs::planned(t.as_str()))).collect(),
        "series" => {
            let results: Vec<DuelResult> = read(input, "of");
            let r = brain_series::read(&results, text(input, "deck"), maybe(input, "playing"));
            let (low, high) = r.range();
            json!([
                [r.pairs, r.both, r.only_with, r.only_without, r.neither, r.unpaired, r.drawn],
                r.short,
                double_bits(r.difference()),
                near(low, NEAR),
                near(high, NEAR),
                near(r.p(), NEAR),
                r.words()
            ])
        }
        "report" => {
            let one = |v: &Value| brain_measure::report(int_of(&v[0]), int_of(&v[1]), int_of(&v[2]));
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "lines" => {
            let one = |v: &Value| Reading {
                exam: v[0].as_str().expect("the exam").to_string(),
                predictions: texts_of(&v[1]),
                report: v[2].as_str().map(str::to_string),
                series: v[3].as_str().expect("the series").to_string(),
            };
            list(input, "of").iter().map(|v| json!(one(v).lines())).collect()
        }
        "record" => {
            json!(duel_results::decode(text(input, "text")).map(|r| json!([plain_text(&r), duel_results::encode(&r)])))
        }
        "places" => texts(input, "of").iter().map(|id| json!(duel_results::path(id))).collect(),
        op => panic!("no op {op}"),
    }
}
