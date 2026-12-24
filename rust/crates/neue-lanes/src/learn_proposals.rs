//! `ai-proposals`, in the shapes `ParityAiProposals.kt` wrote Kotlin's answers.

use neue_core::ai::meta::field_shares;
use neue_core::ai::proposals::proposal_score::{self, Scored};
use neue_core::ai::proposals::proposals::{self, Proposal, ProposalBook};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::prep::matchup_ledger::{self, Difference};
use neue_core::prep::prep_model;
use neue_core::prep::test_stats::Rate;
use neue_core::stored::generated::TestGame;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::learn::{asked, field, int_of, items, list, maybe, text, texts};

/// How far `exp`'s last bits may be from Kotlin's.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

/// A stored class written as text, its defaults left out.
pub fn plain_text<T: Typed>(value: &T) -> String {
    kotlinx::encode(value, &Config::DEFAULT).expect("it writes")
}

/// One read from it.
pub fn from_text<T: Typed>(v: &Value) -> T {
    kotlinx::decode(v.as_str().expect("a class as text"), &Config::DEFAULT).expect("it reads")
}

fn proposal(input: &Value) -> Proposal {
    from_text(field(input, "proposal"))
}

/// The games a question hands over.
pub fn games(input: &Value) -> Vec<TestGame> {
    kotlinx::decode(&field(input, "games").to_string(), &Config::DEFAULT).expect("games read")
}

fn rate(v: &Value) -> Rate {
    Rate { wins: int_of(&v[0]), games: int_of(&v[1]) }
}

fn rate_json(r: Rate) -> Value {
    json!([r.wins, r.games])
}

fn difference(d: Option<Difference>) -> Value {
    d.map_or(Value::Null, |d| {
        json!([
            double_bits(d.points),
            double_bits(d.low),
            double_bits(d.high),
            d.clear(),
            matchup_ledger::difference_words(d)
        ])
    })
}

fn pair((a, b): (f64, f64)) -> [Value; 2] {
    [double_bits(a), double_bits(b)]
}

fn scored(s: &Scored) -> Value {
    json!([
        s.proposal.id,
        s.expect.metric,
        double_bits(s.predicted),
        double_bits(s.low),
        double_bits(s.high),
        double_bits(s.seen),
        double_bits(s.seen_low),
        double_bits(s.seen_high),
        rate_json(s.before),
        rate_json(s.after),
        s.held(),
        near(s.helps(), NEAR),
        s.helped(),
        near(s.brier(), NEAR),
    ])
}

/// `ai-proposals`.
pub fn ai_proposals(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "read" => {
            let book = proposals::decode(maybe(input, "text"));
            json!([proposals::encode(&book).expect("it writes"), book.proposals.len()])
        }
        "known" => json!(proposals::read_book(text(input, "text")).map(|book| book.proposals.len())),
        "paths" => {
            let mut out = vec![proposals::FOLDER.to_string()];
            out.extend(texts(input, "ids").iter().map(|id| proposals::path(id)));
            json!(out)
        }
        "put" => {
            let book = proposals::decode(maybe(input, "book"));
            let put = |v: &Value| {
                ProposalBook::put(&book, from_text(v)).proposals.iter().map(|p| json!([p.id, p.title])).collect()
            };
            let mut out: Vec<Value> = list(input, "put").iter().map(put).collect();
            out.push(texts(input, "ids").iter().map(|id| json!(book.by_id(id).map(|p| &p.title))).collect());
            Value::Array(out)
        }
        "embed" => {
            let one = |v: &Value| json!(proposals::embed(&from_text(v)).expect("it writes"));
            list(input, "proposals").iter().map(one).collect()
        }
        "carried" => json!(proposals::read(text(input, "text")).as_ref().map(plain_text)),
        "opsWords" => json!(proposals::ops_words(&proposal(input).ops)),
        "expects" => {
            let expect = proposal(input).expect;
            let one = |e: &proposals::Expect| {
                json!([proposals::expect_words(e), proposals::expect_claims(e), proposal_score::scorable(e)])
            };
            expect.iter().map(one).collect()
        }
        "claims" => json!(proposals::claims(&proposal(input))),
        "fixed" => json!([
            proposals::VERSION,
            proposals::OPEN,
            proposals::APPLIED,
            proposals::DECLINED,
            proposals::KINDS,
            proposal_score::MIN_GAMES,
            proposal_score::ENOUGH,
            proposal_score::OWN_GAMES,
            proposals::MARK,
            [
                prep_model::WIN,
                prep_model::DRAW,
                prep_model::SOURCE_PERSON,
                prep_model::SOURCE_LOUNGE,
                prep_model::BY_AI
            ]
        ]),
        "rates" => {
            let one = |v: &Value| {
                let r = rate(v);
                let ([low, high], [low_80, high_80]) = (pair(r.wilson(1.96)), pair(r.wilson(1.28)));
                json!([double_bits(r.pct()), low, high, low_80, high_80, matchup_ledger::rate_words(r)])
            };
            list(input, "rates").iter().map(one).collect()
        }
        "differences" => {
            let one = |v: &Value| {
                let (x, y) = (rate(&items(v)[0]), rate(&items(v)[1]));
                let wide = pair(field_shares::newcombe(x.wins, x.games, y.wins, y.games, 1.0));
                json!([difference(matchup_ledger::difference(x, y)), wide])
            };
            list(input, "pairs").iter().map(one).collect()
        }
        "marks" => games(input).iter().map(|g| json!([matchup_ledger::people(g), proposals::marks(g)])).collect(),
        "outcome" => {
            let games = games(input);
            let one = |v: &Value| {
                proposals::outcome(&from_text(v), &games).map_or(Value::Null, |o| {
                    let words = proposals::outcome_words(&o);
                    json!([rate_json(o.before), rate_json(o.after), difference(o.difference), words])
                })
            };
            list(input, "proposals").iter().map(one).collect()
        }
        "scoreWords" => {
            let all: Vec<Proposal> = list(input, "proposals").iter().map(from_text).collect();
            json!(proposal_score::words(&proposal_score::score(&all, &games(input))))
        }
        "score" => {
            let all: Vec<Proposal> = list(input, "proposals").iter().map(from_text).collect();
            let s = proposal_score::score(&all, &games(input));
            json!({
                "scored": s.scored.iter().map(scored).collect::<Vec<_>>(),
                "waiting": s.waiting.iter().map(|p| &p.id).collect::<Vec<_>>(),
                "held": s.held(),
                "brier": s.brier().map(|b| near(b, NEAR)),
                "words": proposal_score::words(&s),
            })
        }
        op => panic!("no op {op}"),
    }
}
