//! `ai-line-check`, in the shapes `ParityAiLineCheck.kt` wrote Kotlin's answers.

use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::brain::decision_check::Outcome;
use neue_core::ai::brain::starter_role::{Role, Table};
use neue_core::ai::brain::{card_check, decision_check, matchup_check, ruling_check, starter_role};
use neue_core::ai::playbook::line_check::{self, Verdict, Verified};
use neue_core::ai::playbook::line_reach::{self, Ran, Reading};
use neue_core::ai::playbook::playbook::Check;
use neue_core::duel::mapper::starter_table::Row;
use neue_core::kotlinx::{self, Config};
use neue_core::stored::generated::TestGame;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::learn::{asked, double_of, field, flag, int, int_of, items, list, long_of, text, text_map, texts};
use crate::learn_line_read::ints;
use crate::learn_playbook::{after, book, plain};
use crate::learn_proposals::games;

const ROLES: [(Role, &str); 4] = [
    (Role::BestStarter, "BEST_STARTER"),
    (Role::Starter, "STARTER"),
    (Role::Extender, "EXTENDER"),
    (Role::Brick, "BRICK"),
];

fn size(v: &Value) -> usize {
    usize::try_from(int_of(v)).expect("a size")
}

fn verified(v: &Value) -> Verified {
    Verified {
        seeds: list(v, "seeds").iter().map(long_of).collect(),
        first: flag(v, "first"),
        steps: int(v, "steps"),
        used: ints(field(v, "used")),
        untested: ints(field(v, "untested")),
        library: text(v, "library").to_string(),
        moves: int(v, "moves"),
        spare: int(v, "spare"),
        extra: ints(field(v, "extra")),
    }
}

fn verdict(v: &Value) -> Verdict {
    let why = || text(v, "why").to_string();
    let cards = || ints(field(v, "cards"));
    match text(v, "is") {
        "verified" => Verdict::Verified(verified(v)),
        "stopped" => Verdict::Stopped { at: int(v, "at"), why: why() },
        "undecided" => Verdict::Undecided { at: int(v, "at"), why: why() },
        "notDecidable" => Verdict::NotDecidable { cards: cards() },
        "unread" => Verdict::Unread { words: texts(v, "words") },
        "warned" => Verdict::Warned { cards: cards() },
        "leans" => Verdict::Leans { why: why() },
        is => panic!("no verdict {is}"),
    }
}

fn ran(v: &Value) -> Ran {
    Ran {
        hands: int_of(&v[0]),
        followed: int_of(&v[1]),
        failed: int_of(&v[2]),
        undecided: int_of(&v[3]),
        failing: items(&v[4]).iter().map(long_of).collect(),
        first: v[5].as_bool().expect("a side"),
    }
}

fn range((low, high): (f64, f64)) -> Value {
    json!([double_bits(low), double_bits(high)])
}

fn reached(v: Option<line_reach::Verdict>) -> Value {
    json!(v.map(|v| match v {
        line_reach::Verdict::All => "ALL",
        line_reach::Verdict::Measured => "MEASURED",
        line_reach::Verdict::Contradicted => "CONTRADICTED",
        line_reach::Verdict::TooFew => "TOO_FEW",
    }))
}

fn state(s: BrainState, why: &str) -> Value {
    json!([s.word(), why])
}

pub fn ai_line_check(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    let known = input.get("names").map(text_map).unwrap_or_default();
    let name = |c: i32| {
        known.iter().find(|(code, _)| *code == c.to_string()).map_or_else(|| format!("#{c}"), |(_, n)| n.clone())
    };
    match text(input, "op") {
        "words" => {
            let play = &book(input).entries[0];
            list(input, "verdicts").iter().map(|v| json!(line_check::words(play, &verdict(v), &name))).collect()
        }
        "check" => {
            let play = &book(input).entries[0];
            let (deck, at) = (text(input, "deck"), long_of(field(input, "at")));
            let one = |v: &Value| plain(&line_check::check(play, &verified(v), deck, at, &name));
            list(input, "verdicts").iter().map(one).collect()
        }
        "limits" => json!([
            line_check::MOST,
            line_check::SECONDS,
            line_check::SEEDS,
            line_reach::HANDS,
            line_reach::CLAIMED,
            matchup_check::FEWEST,
            decision_check::MOST,
            decision_check::FEWEST
        ]),
        "apply" => apply(input),
        "runs" => runs(input),
        "claims" => {
            let one = |p| {
                json!([line_reach::claim(p).map(double_bits), line_reach::hands_for(p), line_reach::conditional(p)])
            };
            book(input).entries.iter().map(one).collect()
        }
        "seeds" => {
            let part = |v: &Value| v.as_str().expect("a text").to_string();
            list(input, "items").iter().map(|i| json!(line_reach::seed(&part(&i[0]), &part(&i[1])))).collect()
        }
        "wilson" => {
            list(input, "counts").iter().map(|c| range(line_reach::wilson(int_of(&c[0]), int_of(&c[1])))).collect()
        }
        "decisions" => decisions(input),
        op => by_kind(op, input, &name),
    }
}

fn by_kind(op: &str, input: &Value, name: &dyn Fn(i32) -> String) -> Value {
    let role = |r: Role| ROLES.iter().find(|(x, _)| *x == r).expect("a role").1;
    match op {
        "cards" => {
            let (known, holds) = (texts(input, "known"), texts(input, "holds"));
            let among = |of: &[String], n: &str| of.iter().any(|x| x == n);
            let one = |p| {
                card_check::read(p, &|n| among(&known, n), &|n| among(&holds, n))
                    .map_or(Value::Null, |r| state(r.state, &r.why))
            };
            book(input).entries.iter().map(one).collect()
        }
        "claimed" => book(input).entries.iter().map(|p| json!(starter_role::claimed(p).map(role))).collect(),
        "roleWords" => ROLES.iter().map(|(r, _)| json!(r.word())).collect(),
        "roles" => roles(input, name),
        "matchups" => {
            let games: Vec<TestGame> = games(input);
            let one = |p| {
                matchup_check::read(p, &games).map_or(Value::Null, |r| json!([r.state.word(), r.why, r.wins, r.games]))
            };
            book(input).entries.iter().map(one).collect()
        }
        "matchupClaims" => {
            book(input).entries.iter().map(|p| json!(matchup_check::claim(p).map(double_bits))).collect()
        }
        "rulings" => {
            let run = |v: &Value| match v {
                Value::Null => None,
                Value::String(why) => Some(Reading::Uncheckable { why: why.clone(), cards: vec![1] }),
                _ => Some(Reading::Ran(ran(v))),
            };
            let runs: Vec<Option<Reading>> = list(input, "runs").iter().map(run).collect();
            let one = |p| {
                let mut out = vec![json!(ruling_check::source(p))];
                out.extend(runs.iter().map(|r| {
                    let read = ruling_check::read(p, r.as_ref());
                    state(read.state, &read.why)
                }));
                Value::Array(out)
            };
            book(input).entries.iter().map(one).collect()
        }
        "positions" => book(input).entries.iter().map(|p| json!(ruling_check::has_position(p))).collect(),
        "always" => book(input).entries.iter().map(|p| json!(decision_check::always(p))).collect(),
        op => panic!("no op {op}"),
    }
}

fn apply(input: &Value) -> Value {
    let book = book(input);
    let verdict = verdict(field(input, "verdict"));
    let check: Check = kotlinx::decode(&field(input, "check").to_string(), &Config::DEFAULT).expect("a check");
    let now = long_of(field(input, "now"));
    let one = |a: &Value| {
        let part = |i: usize| a[i].as_str().expect("a text");
        let with = a[2].as_bool().expect("a choice").then_some(&check);
        let done = line_check::apply(&book, part(0), part(1), &verdict, with, now);
        json!([done.words, done.changed, after(&book, &done.book)])
    };
    list(input, "asked").iter().map(one).collect()
}

fn runs(input: &Value) -> Value {
    let one = |v: &Value| {
        let r = ran(v);
        let judged: Vec<Value> =
            list(input, "claims").iter().map(|c| reached(line_reach::judge_claim(&r, double_of(c)))).collect();
        json!([
            Ran::decided(&r),
            range(r.range()),
            reached(Some(line_reach::verdict(&r, false))),
            reached(Some(line_reach::verdict(&r, true))),
            line_reach::words(&r, false),
            line_reach::words(&r, true),
            judged
        ])
    };
    list(input, "runs").iter().map(one).collect()
}

fn roles(input: &Value, name: &dyn Fn(i32) -> String) -> Value {
    let row = |v: &Value| Row {
        cards: ints(&v[0]),
        ends: (0..size(&v[1])).map(|i| format!("b{i}")).collect(),
        complete: v[2].as_bool().expect("a mark"),
        moves: 0,
        odds: double_of(&v[3]),
        together: (0..size(&v[4])).map(|i| format!("t{i}")).collect(),
        fodder: Vec::new(),
        seeds: 1,
    };
    let rows: Vec<Row> = list(input, "rows").iter().map(row).collect();
    let table = Table { rows: &rows, stopped: flag(input, "stopped"), pairs: flag(input, "pairs") };
    let unwritten = texts(input, "unwritten");
    let of = |card: i32| {
        ROLES
            .iter()
            .map(|(role, _)| {
                starter_role::measure(card, *role, table, name, &unwritten)
                    .map_or(Value::Null, |r| state(r.state, &r.why))
            })
            .collect::<Value>()
    };
    [1, 2, 3, 4, 5, 9].iter().map(|c| of(900_000_000 + c)).collect()
}

fn decisions(input: &Value) -> Value {
    let one = |v: &Value| {
        let outcomes: Vec<Outcome> = v[1]
            .as_str()
            .expect("marks")
            .chars()
            .map(|c| Outcome { within: c == 'w', missed: c == 'm', ..Outcome::default() })
            .collect();
        let of = |always: bool| {
            let r = decision_check::verdict(always, size(&v[0]), &outcomes);
            json!([r.state.word(), r.why, r.found, r.judged, r.within])
        };
        json!([of(false), of(true)])
    };
    list(input, "judged").iter().map(one).collect()
}
