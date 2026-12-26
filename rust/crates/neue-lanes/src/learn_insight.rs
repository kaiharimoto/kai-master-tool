//! `ai-insight`, in the shapes `ParityAiInsight.kt` wrote Kotlin's answers.

use neue_core::ai::brain::brain_items::{BrainItem, BrainState};
use neue_core::ai::brain::insight::hypotheses::{self, Hypothesis};
use neue_core::ai::brain::insight::miners::{self, Candidate, Decision, Hand, Lift};
use neue_core::ai::brain::insight::promotion;
use neue_core::prep::prep_model;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::learn::{asked, double_of, field, int_of, items, list, long_of, maybe, text, text_map, texts};
use crate::learn_playbook::{book, draft_json};
use crate::learn_proposals::{from_text, games, plain_text};

/// How far `exp`'s last bits may be from Kotlin's.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn found(of: &[Candidate]) -> Value {
    of.iter().map(|c| json!(plain_text(c))).collect()
}

fn of_text(v: &Value) -> String {
    v.as_str().expect("a text").to_string()
}

fn all(input: &Value) -> Vec<Hypothesis> {
    list(input, "all").iter().map(from_text).collect()
}

pub fn ai_insight(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    let names = input.get("names").map(text_map).unwrap_or_default();
    let name = |c: i32| {
        names.iter().find(|(k, _)| *k == c.to_string()).map_or_else(|| format!("card {c}"), |(_, n)| n.clone())
    };
    match text(input, "op") {
        "counted" => {
            let all = games(input);
            let counted: Vec<&String> = miners::counted(&all, text(input, "deck")).iter().map(|g| &g.id).collect();
            json!([counted, all.iter().map(miners::cards_of).collect::<Vec<_>>()])
        }
        "losses" => found(&miners::losses_by_card(&games(input), text(input, "deck"), &name)),
        "disagreements" => {
            let one = |v: &Value| BrainItem {
                id: of_text(&v[0]),
                layer: "playbook",
                kind: "line".to_string(),
                title: of_text(&v[1]),
                cards: Vec::new(),
                state: *BrainState::ENTRIES.iter().find(|s| v[2] == s.word()).expect("a state"),
                why: of_text(&v[3]),
                source: "ai",
            };
            found(&miners::disagreements(&list(input, "items").iter().map(one).collect::<Vec<_>>()))
        }
        "misplays" => {
            let one = |v: &Value| Decision {
                phase: of_text(&v[0]),
                against: of_text(&v[1]),
                mark: v[2].as_str().map(str::to_string),
                ref_: of_text(&v[3]),
            };
            found(&miners::misplays(&list(input, "decisions").iter().map(one).collect::<Vec<_>>()))
        }
        "deadEnds" => {
            let one = |v: &Value| Hand {
                cards: items(&v[0]).iter().map(int_of).collect(),
                no_line: v[1].as_bool().expect("whether it found none"),
                ref_: of_text(&v[2]),
            };
            found(&miners::dead_ends(&list(input, "hands").iter().map(one).collect::<Vec<_>>(), &name))
        }
        "shootout" => {
            let one = |v: &Value| Lift {
                key: of_text(&v[0]),
                stratum: of_text(&v[1]),
                words: of_text(&v[2]),
                points: double_of(&v[3]),
                trials: int_of(&v[4]),
            };
            found(&miners::shootout(&list(input, "lifts").iter().map(one).collect::<Vec<_>>()))
        }
        "fixed" => json!([
            miners::LOSSES,
            miners::CONTRADICTED,
            miners::MISPLAYS,
            miners::DEAD_ENDS,
            miners::SHOOTOUT,
            miners::MIN_GAMES,
            double_bits(miners::MARGIN),
            miners::MIN_MISPLAYS,
            hypotheses::LEDGER_RATE,
            hypotheses::REGISTERED,
            hypotheses::SUPPORTED,
            hypotheses::REFUTED,
            hypotheses::INCONCLUSIVE,
            double_bits(hypotheses::FAMILY_ALPHA),
            hypotheses::NEED,
            promotion::KIND,
            prep_model::LOSS
        ]),
        op => tested(op, input, &name),
    }
}

fn tested(op: &str, input: &Value, name: &dyn Fn(i32) -> String) -> Value {
    match op {
        "paths" => texts(input, "ids").iter().map(|id| json!(hypotheses::path(id))).collect(),
        "stored" => {
            let all = hypotheses::read(maybe(input, "text"));
            json!([all.len(), hypotheses::write(&all).expect("it writes")])
        }
        "alphas" => list(input, "ks").iter().map(|k| double_bits(hypotheses::alpha_for(int_of(k)))).collect(),
        "register" => {
            let from = hypotheses::read(maybe(input, "all"));
            let now = long_of(field(input, "now"));
            let one = |c: &Value| {
                let c: Option<Candidate> = c.as_str().map(|_| from_text(c));
                let r = hypotheses::register(&from, c.as_ref(), text(input, "statement"), text(input, "shows"), now);
                match r {
                    Ok(all) => {
                        assert_eq!(all[..from.len()], from[..]);
                        json!(all.last().map(plain_text))
                    }
                    Err(why) => json!(why),
                }
            };
            list(input, "candidates").iter().map(one).collect()
        }
        "judge" => {
            let now = long_of(field(input, "now"));
            let judged = hypotheses::judge(&all(input), &games(input), text(input, "deck"), now);
            let one =
                |h: &Hypothesis| json!([plain_text(&Hypothesis { p: None, ..h.clone() }), h.p.map(|p| near(p, NEAR))]);
            judged.iter().map(one).collect()
        }
        "zs" => {
            let one = |v: &Value| hypotheses::z(int_of(&v[0]), int_of(&v[1]), int_of(&v[2]), int_of(&v[3]));
            list(input, "of").iter().map(|v| double_bits(one(v))).collect()
        }
        "words" => all(input).iter().map(|h| json!(hypotheses::words(h, name))).collect(),
        "promote" => {
            let plays = book(input).entries;
            let one = |h: &Hypothesis| {
                let mut out = vec![
                    json!(promotion::refusal(h)),
                    json!(promotion::source_ref(h)),
                    draft_json(&promotion::draft(h, "Ember Fox")),
                ];
                out.extend(plays.iter().map(|p| json!(plain_text(&promotion::record(p, h, 77)))));
                Value::Array(out)
            };
            all(input).iter().map(one).collect()
        }
        op => panic!("no op {op}"),
    }
}
