//! Shootout from the app's own decks (R7.4a), in the shape `ParityShootoutBench.kt` wrote Kotlin's answers:
//! `shootout-bench`, `shootout-run`, `shootout-results`, `shootout-versus`, `shootout-words` and `shootout-sim`.
//!
//! A number a fit is under is answered `near`, within R4's tolerance; a hand dealt, an order, a call or a word exactly.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::json::{self as text_json, Element};
use neue_core::kotlin::random::Random;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::shootout::bench::deck_bench::{Bench, BenchInput, CardSwap, Given, Opponent, PERSON};
use neue_core::shootout::bench::shootout_patterns::{
    self, HandPattern, PatternCell, PatternFamily, PatternRow, PatternSorter, PlanResult,
};
use neue_core::shootout::bench::shootout_reasons::{self, ReasonCounts, TrialMarks};
use neue_core::shootout::bench::shootout_results::{
    self, Behind, CALL_ALPHA, Call, CardCell, Roll, ShootoutResults, Sorting,
};
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::bench::shootout_trust::{Moved, TrustReport};
use neue_core::shootout::bench::shootout_write_up::{self, About};
use neue_core::shootout::bench::trial_draws::{self, MINE, MY_DRAWS, Ordered, SeenDraws, THEIR_DRAWS, THEIRS};
use neue_core::shootout::bench::{
    shootout_pin, shootout_results_words, shootout_trust, shootout_trust_words, shootout_words,
};
use neue_core::shootout::model::decks::{Decks, Pool};
use neue_core::shootout::model::fitter::Fit;
use neue_core::shootout::model::hand::Hand;
use neue_core::shootout::model::ratings::{CardRating, Estimate, Ratings};
use neue_core::shootout::model::trial::{Answer, Stratum, Trial};
use neue_core::shootout::select::picker::Picker;
use neue_core::shootout::select::proposal::{Compare, PickerSettings, Proposal, Rate, Reason};
use neue_core::shootout::select::real_world::Check;
use neue_core::shootout::select::stop_rule::{Settled, StopRule};
use neue_core::shootout::sim::sim_judge::{Judging, SimJudge};
use neue_core::shootout::sim::study;
use neue_core::shootout::sim::synthetic_deck::{Matchup, PAIR_EFFECTS, SyntheticDeck};
use neue_core::shootout::sim::trust_study::TrustStudy;
use neue_core::shootout::store::shootout_log::{self, AiVerdict, ShootoutLog, StoredTrial, TrialNote, TrustSettings};
use neue_core::shootout::store::shootout_priors::{self, ShootoutPriors};
use neue_core::shootout::teach::example_bank::Example;
use neue_core::shootout::teach::hand_kinds::HandKind;
use neue_core::shootout::teach::judge_brief::{self, Answered, Handed, Prediction};
use neue_core::shootout::teach::trust::Calibration;
use neue_core::shootout::teach::{calibration_set, priors_brief, teach_steps, trust};
use neue_core::shootout::versus::versus_results::{self, VersusPartner, VersusResults, VersusSide};
use neue_core::shootout::versus::versus_run::{FOCUS, VersusRun};
use neue_core::shootout::versus::versus_words;
use neue_core::siding::deck_siding::SidePlan;
use neue_core::siding::side_chooser;
use serde_json::{Value, json};

use crate::prep::{
    bits, cards, dbl, dbl_of, deck, field, flag, int, int_of, ints, list, long, near, text, text_of, text_or_none,
    texts,
};
use crate::shootout_teach::{doc, log, log_json, steps, stratum, typed_text};

/// `ParityShootoutBench.BASE`.
const BASE: i32 = 900_000_000;

fn name(card: i32) -> String {
    format!("Made-up {}", card - BASE)
}

fn near_of(x: f64) -> Value {
    if x.is_nan() { bits(x) } else { near(x) }
}

fn near_or_none(x: Option<f64>) -> Value {
    x.map_or(Value::Null, near_of)
}

fn each<T>(xs: impl IntoIterator<Item = T>, to: impl FnMut(T) -> Value) -> Value {
    Value::Array(xs.into_iter().map(to).collect())
}

pub(crate) fn size(input: &Value, key: &str) -> usize {
    usize::try_from(int(input, key)).unwrap_or_else(|_| panic!("{key:?} is under 0: {input}"))
}

fn optional_int(input: &Value, key: &str) -> Option<i32> {
    field(input, key).as_i64().map(|_| int(input, key))
}

fn pin(input: &Value) -> Option<Stratum> {
    text_or_none(input, "pin").map(stratum)
}

fn hand_text(h: Option<&Hand>) -> String {
    h.map_or_else(|| "null".to_string(), Hand::to_text)
}

fn tell(p: &Proposal) -> String {
    let (at, against, why) = (p.stratum().name(), hand_text(p.opponent()), p.reason().word());
    match p {
        Proposal::Rate(r) => format!("rate {at} {} vs {against} {why}", r.hand.to_text()),
        Proposal::Compare(c) => {
            format!("compare {at} {} or {} vs {against} {why}", c.left.to_text(), c.right.to_text())
        }
    }
}

fn tell_trial(t: &Trial) -> String {
    match t {
        Trial::Rated(r) => format!(
            "rated {} {} vs {} {} judge {} plain {} plan {}",
            r.stratum.name(),
            r.hand.to_text(),
            hand_text(r.opponent.as_ref()),
            r.answer.name(),
            r.judge,
            r.plain,
            r.plan
        ),
        Trial::Compared(c) => format!(
            "compared {} {} or {} vs {} left {} judge {} plan {}",
            c.stratum.name(),
            c.left.to_text(),
            c.right.to_text(),
            hand_text(c.opponent.as_ref()),
            c.left_preferred,
            c.judge,
            c.plan
        ),
    }
}

fn est(e: &Estimate) -> Value {
    json!([near(e.value), near(e.sd)])
}

fn est_or_none(e: Option<&Estimate>) -> Value {
    e.map_or(Value::Null, est)
}

/// A kept trial, its surprise apart.
fn kept(t: &StoredTrial) -> Value {
    let plain = StoredTrial { surprised: None, ..t.clone() };
    json!({ "trial": doc(&plain), "surprised": near_or_none(t.surprised) })
}

fn digest(f: &Fit) -> Value {
    let (mut sum, mut weighted, mut place, mut variance) = (0.0, 0.0, 0.0, 0.0);
    for (i, x) in f.theta.iter().enumerate() {
        place += 1.0;
        sum += x;
        weighted += x * place;
        variance += f.covariance.get(i, i);
    }
    json!([near(sum), near(weighted), near(variance)])
}

// ---- the decks ------------------------------------------------------------------------------------------------------

/// `Setup`: a bench's input, read once and lent.
struct Setup {
    deck: Deck,
    pool: Vec<Card>,
    groups: DeckGroups,
    theirs: Option<Deck>,
    mine: [Option<SidePlan>; 2],
    answer: [Option<SidePlan>; 2],
    swap: Option<CardSwap>,
    priors: Option<ShootoutPriors>,
    trials: Vec<StoredTrial>,
}

fn plans(v: &[Value]) -> [Option<SidePlan>; 2] {
    let plan = |v: &Value| {
        let side = |at: usize| v[at].as_array().expect("cards").iter().map(|c| CardId(int_of(c))).collect();
        v.is_array().then(|| SidePlan { out: side(0), into: side(1), note: text_of(&v[2]), ..SidePlan::default() })
    };
    [plan(&v[0]), plan(&v[1])]
}

impl Setup {
    fn read(input: &Value) -> Self {
        let v = field(input, "setup");
        let pool = list(v, "cards")
            .iter()
            .map(|c| Card {
                id: CardId(int(c, "id")),
                name: text(c, "name").to_string(),
                type_name: text(c, "type").to_string(),
                frame_type: text(c, "frame").to_string(),
                description: text(c, "text").to_string(),
                alternate_ids: cards(c, "alternates"),
                ..Card::default()
            })
            .collect();
        let group = |g: &Value| DeckGroup {
            id: text_of(&g[0]),
            name: text_of(&g[1]),
            color: int_of(&g[2]),
            order: int_of(&g[3]),
        };
        let swap = field(v, "swap")
            .as_array()
            .map(|s| CardSwap { card: CardId(int_of(&s[0])), substitute: CardId(int_of(&s[1])) });
        Self {
            deck: deck(field(v, "deck")),
            pool,
            groups: DeckGroups {
                groups: list(v, "groups").iter().map(group).collect(),
                assignments: list(v, "assigned").iter().map(|a| (CardId(int_of(&a[0])), text_of(&a[1]))).collect(),
                ..DeckGroups::default()
            },
            theirs: Some(field(v, "theirs")).filter(|t| t.is_object()).map(deck),
            mine: plans(list(v, "mine")),
            answer: plans(list(v, "answer")),
            swap,
            priors: field(v, "priors").as_str().map(|p| shootout_priors::decode(Some(p)).expect("a reading")),
            // A run's trials are its log's, written once.
            trials: log(if field(v, "log").is_null() { input } else { v }).trials,
        }
    }

    fn find(&self, id: CardId) -> Option<&Card> {
        self.pool.iter().find(|c| c.id == id || c.alternate_ids.contains(&id))
    }

    fn with<R>(&self, then: impl FnOnce(&BenchInput<'_>) -> R) -> R {
        let find = |id: CardId| self.find(id);
        then(&BenchInput {
            deck: &self.deck,
            cards: &find,
            groups: &self.groups,
            opponent: self.theirs.as_ref().map(|deck| Opponent { id: "o-2", name: "Made-up Two", deck }),
            mine: [self.mine[0].as_ref(), self.mine[1].as_ref()],
            theirs: [self.answer[0].as_ref(), self.answer[1].as_ref()],
            trials: &self.trials,
            swap: self.swap,
            priors: self.priors.as_ref(),
        })
    }

    fn bench<R>(&self, then: impl FnOnce(&Bench<'_>) -> R) -> R {
        self.with(|input| then(&Bench::of(input).expect("a bench")))
    }

    fn card_text(&self, id: i32) -> Option<String> {
        self.find(CardId(id)).map(|c| c.description.clone())
    }
}

fn names(strata: &[Stratum]) -> Value {
    each(strata, |s| json!(s.name()))
}

fn sorted(xs: &[i32]) -> Vec<i32> {
    let mut out = xs.to_vec();
    out.sort_unstable();
    out.dedup();
    out
}

pub fn shootout_bench(input: &Value) -> Value {
    let setup = Setup::read(input);
    match text(input, "op") {
        "bench" => setup.with(|given| match Bench::problem(given) {
            Some(problem) => json!({ "problem": problem }),
            None => described(&setup, &Bench::of(given).expect("a bench")),
        }),
        "shown" => setup.bench(|b| {
            let trial = setup.trials.iter().find(|t| t.id == text(input, "trial")).expect("the trial");
            shown(&setup, b, trial)
        }),
        "reading" => setup.bench(|b| {
            let Ok(Element::Object(answer)) = text_json::parse(text(input, "answer")) else { panic!("no object") };
            let index = usize::from(field(input, "model").is_null());
            let model = (index == 0).then_some("m");
            match priors_brief::read(&answer, b, &name, model, 77).expect("a reading") {
                Ok(p) => json!({ "done": shootout_priors::encode(&p).expect("written") }),
                Err(problem) => json!({ "problem": problem }),
            }
        }),
        "calibration" => setup.bench(|b| {
            let doubt = |p: &Rate| {
                let sum: i32 = p.hand.cards().iter().map(|c| i32::try_from(*c).expect("a card") * p.hand.get(*c)).sum();
                f64::from(sum % 7)
            };
            let none = |_: &Rate| 0.0;
            let size = size(input, "size");
            let told = |set: Result<Vec<Rate>, _>| {
                let set: Vec<Rate> = set.unwrap_or_else(|e: neue_core::shootout::Thrown| panic!("{e}"));
                each(set, |p| json!(tell(&Proposal::Rate(p))))
            };
            let new = || Random::new(1);
            let last = &b.strata[b.strata.len() - 1..];
            let elsewhere = [if b.alone() { Stratum::G1First } else { Stratum::AloneFirst }];
            json!({
                "pick": told(calibration_set::pick(b, size, &mut new(), &none, &b.strata)),
                "doubted": told(calibration_set::pick(b, size, &mut new(), &doubt, &b.strata)),
                "short": told(calibration_set::short(b, &mut new(), &doubt, &b.strata)),
                "one": told(calibration_set::pick(b, size, &mut new(), &none, last)),
                "elsewhere": told(calibration_set::pick(b, size, &mut new(), &none, &elsewhere)),
            })
        }),
        op => panic!("shootout-bench does not know {op:?}"),
    }
}

fn decks_json(decks: &Decks, b: &Bench<'_>) -> Value {
    each(&b.strata, |s| {
        let own = decks.own(*s).expect("a deck");
        json!([
            each(0..b.own.len(), |c| json!(own.get(c))),
            decks.theirs(*s).map(|t| each(0..b.theirs.len(), |c| json!(t.get(c)))),
        ])
    })
}

fn described(setup: &Setup, b: &Bench<'_>) -> Value {
    let asked: Vec<i32> = b.own.iter().copied().chain([BASE + 199]).collect();
    let spec = &b.spec;
    let plan = |p: &neue_core::shootout::model::model_spec::OldPlan| {
        let mut out = vec![p.stratum.name().to_string(), p.label.clone()];
        out.extend(p.cards.iter().map(ToString::to_string));
        json!(out)
    };
    let told = |trials: Vec<Trial>| trials.iter().map(tell_trial).collect::<Vec<_>>();
    let trials = each(&setup.trials, |t| {
        json!({
            "read": b.trial(t).as_ref().map(tell_trial),
            "all": told(b.observations(t, true)),
            "person": told(b.observations(t, false)),
            "kind": b.kind_of_trial(t).map(HandKind::key),
            "again": b.proposal(t).as_ref().map(tell),
            "older": b.under_older_plan(t),
        })
    });
    json!({
        "problem": null,
        "own": b.own,
        "theirs": b.theirs,
        "roles": b.role_names,
        "strata": names(&b.strata),
        "alone": b.alone(),
        "waiting": each(&b.waiting, |(s, why)| json!([s.name(), why])),
        "prints": each(&b.prints, |(s, p)| json!([s.name(), p.mine, p.theirs])),
        "starters": sorted(&b.kinds.starters),
        "interaction": sorted(&b.kinds.interaction),
        "print": b.print,
        "deckPrint": b.deck_print,
        "aiRoles": b.ai_roles,
        "ownRoles": priors_brief::own_roles(b),
        "decks": decks_json(&b.decks, b),
        "swap": b.swap.as_ref().map(|w| json!({
            "card": w.card, "substitute": w.substitute, "decks": decks_json(&w.decks, b),
        })),
        "spec": {
            "cards": spec.cards,
            "opponentCards": spec.opponent_cards,
            "roles": spec.roles,
            "pairs": each(&spec.pairs, |p| json!(format!("{}-{}", p.a, p.b))),
            "judges": spec.judges,
            "means": each(&spec.priors.role_means, |m| bits(*m)),
            "plans": each(&spec.plans, plan),
        },
        "roleOf": each(&asked, |c| json!(b.role_of(*c))),
        "copies": each(&b.strata, |s| each(&asked, |c| json!(b.copies(*c, *s).expect("a deck")))),
        "canonical": each([1, 101, 141, 90, 199], |c| json!(b.canonical(BASE + c))),
        "trials": trials,
        "reading": priors_brief::text(b, "Made-up Deck", &name, &|c| setup.card_text(c)).expect("a brief"),
    })
}

fn ordered(o: &Ordered) -> Value {
    let mut out: Vec<Option<String>> = o.opening.iter().map(|c| Some(c.to_string())).collect();
    out.push(Some("|".to_string()));
    out.push(o.draw.map(|d| d.to_string()));
    json!(out)
}

fn hand_json(b: &Bench<'_>, at: Stratum, h: &Hand) -> Value {
    let rest = b.rest_ids(at, h, false).expect("the rest");
    let shown = b.shown(h);
    let after = each([-1, 0, 1, 3, 99], |n| {
        let x = trial_draws::shown(&shown, &rest, n, 5);
        let mut out: Vec<String> = x.opening.iter().map(ToString::to_string).collect();
        out.push("|".to_string());
        out.extend(x.drawn.iter().map(ToString::to_string));
        out.push("|".to_string());
        let mut out: Vec<Option<String>> = out.into_iter().map(Some).collect();
        out.push(x.draw.map(|d| d.to_string()));
        out.push(Some(x.shifted.to_string()));
        json!(out)
    });
    json!({
        "ids": b.ids(h),
        "draw": b.draw_id(h),
        "shown": ordered(&shown),
        "size": trial_draws::deck_size(&shown, &rest),
        "swapped": b.swap.as_ref().map(|_| b.rest_ids(at, h, true).expect("the rest")),
        "after": after,
        "drawn": each([-1, 0, 2, 99], |n| json!(trial_draws::drawn(&rest, n, 6))),
        "twin": b.swap.as_ref().map(|w| w.twin(h).expect("a twin").to_text()),
        "rest": rest,
    })
}

fn shown(setup: &Setup, b: &Bench<'_>, trial: &StoredTrial) -> Value {
    let p = b.proposal(trial).expect("a hand");
    let at = b.situation(&p);
    let hands = match &p {
        Proposal::Rate(r) => vec![&r.hand],
        Proposal::Compare(c) => vec![&c.left, &c.right],
    };
    let theirs = p.opponent().map(|o| {
        let last = i32::try_from(*o.cards().last().expect("a card")).expect("a few");
        let marked = o.with_draw(last).expect("held");
        json!({
            "ids": b.opponent_ids(o),
            "shown": ordered(&b.their_shown(o, 9)),
            "marked": ordered(&b.their_shown(&marked, 9)),
            "rest": b.their_rest_ids(p.stratum(), Some(o)),
        })
    });
    let verdict = AiVerdict {
        answer: Some("LEAN_LOSS".to_string()),
        prefer: Some("left".to_string()),
        sure: Some(0.75),
        why: Some("a line".to_string()),
        model: Some("m".to_string()),
        examples: vec!["x".to_string()],
        rubric: Some("r".to_string()),
        predicted: Some(0.5),
        kind: Some("k".to_string()),
        print: Some("p".to_string()),
        asked: Some(5),
        question: Some("Is it?".to_string()),
        rubric_at: Some(4),
    };
    let draws = SeenDraws {
        turn_draw: Some(BASE + 2),
        their_turn_draw: Some(BASE + 43),
        drew: vec![BASE + 5],
        they_drew: vec![BASE + 44, BASE + 45],
    };
    let marks = |tags: &[&str], decisive: i32| TrialMarks {
        tags: tags.iter().map(ToString::to_string).collect(),
        decisive: Some(BASE + decisive),
    };
    let whole = Given {
        id: "x",
        at: 8,
        ms: Some(900),
        session: Some("s"),
        saw_ai: true,
        mode: Some("audit"),
        draws,
        marks: marks(&["tired", "bricked"], 101),
    };
    let bare = |decisive: i32| Given {
        id: "x",
        at: 8,
        ms: None,
        session: None,
        saw_ai: false,
        mode: None,
        draws: SeenDraws::default(),
        marks: marks(&[], decisive),
    };
    let (full, plain) = match &p {
        Proposal::Rate(r) => {
            (b.rated(r, Answer::ClearWin, &whole, Some(0.05)), b.rated(r, Answer::ClearLoss, &bare(30), None))
        }
        Proposal::Compare(c) => (b.compared(c, true, &whole, Some(0.05)), b.compared(c, false, &bare(7), None)),
    };
    json!({
        "told": tell(&p),
        "offered": trust::offered_alone(&p),
        "seeds": each([MINE, THEIRS, MY_DRAWS, THEIR_DRAWS], |w| json!(trial_draws::seed_for(&p, w).to_string())),
        "trialSeed": trial_draws::seed(&trial.id, MINE).to_string(),
        "situation": [at.stratum.name(), at.hand, at.opponent, at.draw, at.other, at.other_draw],
        "kind": b.kind_of(&p).key(),
        "hands": each(hands, |h| hand_json(b, p.stratum(), h)),
        "theirs": theirs,
        "theirDeck": b.their_rest_ids(p.stratum(), None),
        "ordered": ordered(&trial_draws::ordered(&[1, 2, 3, 4, 5, 6].map(|c| BASE + c), 11)),
        "ai": kept(&b.ai_answer(&p, verdict, ("a", 7), Some("p"), "exam", Some("s"))),
        "bare": kept(&b.ai_answer(&p, AiVerdict::default(), ("a", 7), None, "solo", None)),
        "kept": kept(&full),
        "plain": kept(&plain),
        "briefs": briefs(setup, b, &p),
    })
}

fn briefs(setup: &Setup, b: &Bench<'_>, p: &Proposal) -> Value {
    let note = |text: String| TrialNote { trial: "plain".to_string(), text, at: 0, question: None };
    let examples: Vec<Example> = setup
        .trials
        .iter()
        .filter(|t| ["plain", "seen", "c", "never", "odd answer"].contains(&t.id.as_str()))
        .enumerate()
        .map(|(i, t)| {
            let mut trial = t.clone();
            if i == 1 {
                trial.tags = vec!["bricked".to_string(), "tired".to_string()];
                trial.decisive = Some(BASE + 2);
            }
            let notes = if i == 0 { vec![note("n".repeat(250)), note("two".to_string())] } else { Vec::new() };
            Example { trial, similarity: 0.5, notes }
        })
        .collect();
    let rating = matches!(p, Proposal::Rate(_));
    let prediction = |win: f64, sd: f64, answer: Answer, left: bool| Prediction {
        win,
        sd,
        likeliest: rating.then_some(answer),
        chances: Vec::new(),
        prefers_left: (!rating).then_some(left),
    };
    let (likely, unlikely) =
        (prediction(0.625, 0.9, Answer::LeanWin, true), prediction(0.375, 0.8, Answer::ClearLoss, false));
    let unprinted = |_: i32| None;
    let printed = |c: i32| setup.card_text(c);
    let long = |_: i32| Some("x\n".repeat(400));
    let handed = |prediction, rubric, examples, fitted, card_text, rubric_at| Handed {
        prediction,
        rubric,
        examples,
        deck_name: "Made-up Deck",
        name: &name,
        asked: 50,
        fitted,
        card_text,
        rubric_at,
    };
    let three = [
        handed(None, None, &[], 0, &unprinted, None),
        handed(Some(&likely), Some("- One rule.\n- Two."), &examples, 12, &printed, Some(40)),
        handed(Some(&unlikely), Some(" "), &examples[..examples.len().min(1)], 1, &long, Some(40)),
    ];
    each(&three, |h| {
        let j = judge_brief::brief(b, p, h);
        let (why, question) = ("w".repeat(300), "q".repeat(300));
        let said = |answer, prefers_left, sure, why, model, question| {
            doc(&j.verdict(&Answered { answer, prefers_left, sure, why, model, question }))
        };
        let verdicts = [
            said(Some(Answer::CoinFlip), None, Some(1.5), Some(" because "), Some("m"), Some(" ")),
            said(None, Some(false), Some(-0.5), Some(&why), None, Some(&question)),
            said(None, Some(true), None, None, None, None),
        ];
        json!({
            "text": j.text,
            "examples": j.examples,
            "rubric": j.rubric,
            "predicted": j.predicted.map(bits),
            "kind": j.kind.key(),
            "print": j.print,
            "asked": j.asked,
            "alone": j.alone,
            "compare": j.compare,
            "rubricAt": j.rubric_at,
            "verdicts": verdicts,
        })
    })
}

// ---- sessions -------------------------------------------------------------------------------------------------------

fn predicted(p: &Prediction) -> Value {
    json!({
        "win": near(p.win),
        "sd": near(p.sd),
        "likeliest": p.likeliest.map(Answer::name),
        "chances": each(&p.chances, |c| near(*c)),
        "left": p.prefers_left,
    })
}

pub fn shootout_run(input: &Value) -> Value {
    match text(input, "op") {
        "session" => Setup::read(input).bench(|b| session(input, b)),
        "asked" => Setup::read(input).bench(|b| asked(input, b)),
        "stop" => stop(input),
        op => panic!("shootout-run does not know {op:?}"),
    }
}

/// One kept hand answered again by a run of its own.
fn asked(input: &Value, b: &Bench<'_>) -> Value {
    let mut run = ShootoutRun::new(b, log(input), None, 5, true).expect("a run");
    let read = run.trials_read();
    let shown = run.log().trials.iter().find(|t| t.id == text(input, "trial")).expect("a kept hand").clone();
    let Some(Proposal::Rate(p)) = b.proposal(&shown) else { panic!("a hand rated") };
    let answer = Answer::ENTRIES.into_iter().find(|a| a.name() == text(input, "given")).expect("an answer");
    let given = Given {
        id: "n",
        at: 9000,
        ms: Some(700),
        session: Some("s"),
        saw_ai: flag(input, "seen"),
        mode: None,
        draws: SeenDraws::default(),
        marks: TrialMarks::default(),
    };
    json!({ "read": read, "kept": kept(&run.answer(&p, answer, &given).expect("a fit")) })
}

fn stop(input: &Value) -> Value {
    let cards = list(input, "ratings")
        .iter()
        .map(|r| CardRating {
            card: usize::try_from(r[0].as_u64().expect("a card")).expect("small"),
            stratum: stratum(r[1].as_str().expect("a stratum")),
            estimate: Estimate { value: dbl_of(&r[2]), sd: dbl_of(&r[3]) },
            draw_share: dbl_of(&r[4]),
        })
        .collect();
    let ratings = Ratings { cards, pairs: Vec::new(), win_rates: Vec::new(), drawn: Vec::new() };
    let strata: Vec<Stratum> = texts(input, "strata").iter().map(|s| stratum(s)).collect();
    let settled = StopRule { half_width: dbl(input, "half"), share: dbl(input, "share") }.read(&ratings, &strata);
    json!({ "words": settled.to_text(), "enough": settled.enough })
}

fn session(input: &Value, b: &Bench<'_>) -> Value {
    let mut run =
        ShootoutRun::new(b, log(input), pin(input), long(input, "seed"), flag(input, "withAi")).expect("a run");
    let mut dealt = Vec::new();
    for (i, a) in ints(input, "answers").into_iter().enumerate() {
        let p = run.next_proposal().expect("a hand");
        let (before, surer) = (run.predict(&p, 0.0), run.predict(&p, 1.0));
        let id = format!("n{i}");
        let saw_ai = i % 5 == 4;
        let given = Given {
            id: &id,
            at: 9000 + i64::try_from(i).expect("few"),
            ms: Some(700),
            session: Some("s"),
            saw_ai,
            mode: saw_ai.then_some("supervised"),
            draws: SeenDraws::default(),
            marks: TrialMarks::default(),
        };
        let answer = Answer::ENTRIES[usize::try_from(a).expect("one of five")];
        let trial = match &p {
            Proposal::Rate(r) => run.answer(r, answer, &given),
            Proposal::Compare(c) => run.prefer(c, a % 2 == 0, &given),
        }
        .expect("a fit");
        dealt.push(json!({
            "dealt": tell(&p),
            "before": predicted(&before),
            "surer": predicted(&surer),
            "kept": kept(&trial),
            "fit": digest(run.fit()),
        }));
    }
    let settled = run.settled().expect("numbers");
    let mut out = json!({
        "pinned": run.pinned.map(Stratum::name),
        "steps": dealt,
        "read": run.trials_read(),
        "fitted": run.fitted(),
        "inPlay": names(&run.strata_in_play()),
        "noise": near(run.noise()),
        "judges": each(0..3, |j| {
            json!([near(run.noise_of(j)), near(run.weight_of(j)), near(run.lean_of(j)), run.answers_of(j)])
        }),
        "settled": settled.to_text(),
        "enough": settled.enough,
    });
    let first = run.log().trials.iter().rfind(|t| t.id == "n0").expect("answered").hands()[0][0];
    let bricked = ["bricked".to_string()];
    run.mark("n0", &bricked, Some(first));
    run.mark("none", &bricked, None);
    let note = TrialNote { trial: "n0".to_string(), text: "n".to_string(), at: 1, question: None };
    run.amend(|l| ShootoutLog {
        trials: Vec::new(),
        opponent_name: Some("Made-up Renamed".to_string()),
        notes: vec![note],
        ..l
    });
    let mut amended = run.log().clone();
    for t in &mut amended.trials {
        t.surprised = None;
    }
    out["amended"] = log_json(&amended);
    out["same"] = digest(run.fit());
    run.record_all(Vec::new()).expect("a fit");
    let again = run.log().trials.iter().find(|t| t.judge == shootout_log::PERSON).expect("the person's").clone();
    run.record_all(vec![
        StoredTrial { ..StoredTrial::new("junk", "NEVER") },
        StoredTrial { id: "again".to_string(), ..again },
    ])
    .expect("a fit");
    out["recorded"] = digest(run.fit());
    out["readThen"] = json!(run.trials_read());
    run.rewrite(|l| l.erased(&["n1", "t0", "again"]).log).expect("a fit");
    out["rewritten"] = digest(run.fit());
    out["readLast"] = json!(run.trials_read());
    out["ids"] = each(&run.log().trials, |t| json!(t.id));
    out
}

// ---- results --------------------------------------------------------------------------------------------------------

fn cell(at: Stratum, c: &CardCell) -> Value {
    json!([at.name(), est(&c.estimate), bits(c.draw_share), c.trials])
}

fn placed(at: Stratum, e: &Estimate) -> Value {
    json!([at.name(), est(e)])
}

fn rows(rows: &[PatternRow]) -> Value {
    each(rows, |r| {
        json!({
            "key": r.pattern.key,
            "family": r.pattern.family.name(),
            "words": r.pattern.words,
            "cells": each(&r.cells, |(s, c)| json!([s.name(), est(&c.rate), est(&c.lift), bits(c.share), c.trials])),
            "shares": each(&r.shares, |(s, x)| json!([s.name(), bits(*x)])),
        })
    })
}

fn calls(r: &ShootoutResults, alpha: f64) -> Value {
    each(r.calls(alpha), |k| {
        let who = name(k.card);
        json!([
            k.card.to_string(),
            k.stratum.name(),
            k.gains().to_string(),
            shootout_words::call(&who, &k, true),
            shootout_words::call(&who, &k, false)
        ])
    })
}

fn called(rows: &[PatternRow], alpha: f64) -> Vec<String> {
    let mut out: Vec<String> =
        shootout_patterns::called(rows, alpha).iter().map(|(k, s)| format!("{k} {}", s.name())).collect();
    out.sort();
    out
}

fn behind(v: &Value) -> Behind {
    let at = || stratum(text(v, "stratum"));
    match text(v, "kind") {
        "card" => Behind::Card(int(v, "card"), at()),
        "drawn" => Behind::Drawn(int(v, "card"), at()),
        "deciding" => Behind::Deciding(int(v, "card"), at()),
        "pair" => Behind::Pair(int(v, "a"), int(v, "b"), at()),
        "win" => Behind::WinRate(at()),
        "all" => Behind::All,
        "ai" => Behind::Ai,
        "tagged" => {
            let card = v.get("card").map(|_| (int(v, "card"), flag(v, "holding")));
            Behind::Tagged(text(v, "tag").to_string(), at(), card)
        }
        "pattern" => Behind::Pattern(text(v, "key").to_string(), at()),
        "plan" => Behind::Plan(at(), ints(v, "cards"), flag(v, "theirs")),
        "kind" => Behind::Kind(text(v, "key").to_string(), flag(v, "audits")),
        kind => panic!("no number is {kind}"),
    }
}

pub fn shootout_results(input: &Value) -> Value {
    Setup::read(input).bench(|b| {
        let run = ShootoutRun::new(b, log(input), pin(input), 7, true).expect("a run");
        let classes: Vec<(String, String)> =
            list(input, "classes").iter().map(|c| (text_of(&c[0]), text_of(&c[1]))).collect();
        let r = run.results(&classes).expect("results");
        let mut out = numbers(&r);
        let more = said(b, &run, &r, &classes, list(input, "behind"));
        let (Value::Object(out_map), Value::Object(more)) = (&mut out, more) else { panic!("two objects") };
        out_map.extend(more);
        out
    })
}

fn numbers(r: &ShootoutResults) -> Value {
    let card = |c: &shootout_results::CardResult| {
        json!({
            "card": c.card,
            "role": c.role,
            "copies": c.copies,
            "cells": each(&c.cells, |(s, x)| cell(*s, x)),
            "drawn": each(&c.drawn, |(s, x)| cell(*s, x)),
            "next": each(&c.next, |(s, e)| placed(*s, e)),
        })
    };
    let check = |k: &Check| {
        json!([
            k.stratum.name(),
            near(k.model_score),
            near_of(k.residual),
            near_of(k.residual_sd),
            k.plain_trials,
            near_of(k.corrected()),
            shootout_words::random_check(k)
        ])
    };
    let plan = |p: &PlanResult| {
        json!({
            "stratum": p.stratum.name(),
            "yours": est_or_none(p.yours.as_ref()),
            "theirs": est_or_none(p.theirs.as_ref()),
            "yourCards": sorted(&p.your_cards),
            "theirCards": sorted(&p.their_cards),
            "trials": [p.your_trials, p.their_trials],
        })
    };
    let roll = r.roll().map(|o| {
        json!([
            o.first.name(),
            o.second.name(),
            near(o.difference),
            near(o.half95()),
            o.choice(),
            shootout_words::roll(&o)
        ])
    });
    json!({
        "strata": names(&r.strata),
        "waiting": each(&r.waiting, |(s, why)| json!([s.name(), why])),
        "inPlay": names(&r.in_play),
        "cards": each(&r.cards, card),
        "pairs": each(&r.pairs, |p| json!([p.a, p.b, p.stratum.name(), est(&p.estimate), p.trials])),
        "winRates": each(&r.win_rates, |(s, e)| placed(*s, e)),
        "checks": each(&r.checks, check),
        "worth": side_chooser::from_shootout(r, "them")
            .iter()
            .map(|w| json!([w.card, w.opponent, near(w.points), near(w.low), near(w.high), w.source, w.n, w.first]))
            .collect::<Vec<_>>(),
        "counts": each(&r.counts, |(s, n)| json!([s.name(), n.to_string()])),
        "tallies": [r.kept, r.fitted, r.older_plans],
        "settled": r.settled.to_text(),
        "noise": near(r.noise),
        "steadiness": near_or_none(r.steadiness),
        "patterns": rows(&r.patterns),
        "classPatterns": rows(&r.class_patterns),
        "plans": each(&r.plans, plan),
        "calls0.05": calls(r, CALL_ALPHA),
        "calls0.4": calls(r, 0.4),
        "called": called(&r.patterns, CALL_ALPHA),
        "roll": roll,
        "toSettle": r.hands_to_settle(),
    })
}

/// The guide's lines from a session's results, and again with each siding plan a hundred times as sure.
fn written_up(r: &ShootoutResults, about: &About<'_>) -> (Value, Value) {
    let write_up = each(shootout_write_up::entries(r, about), |e| {
        let proven = e.proven(5);
        json!([
            e.text,
            e.proof.tool,
            e.proof.input,
            e.proof.excerpt,
            e.proof.deck,
            e.proof.at.to_string(),
            shootout_write_up::is_ours(&e.text, about.opponent).to_string(),
            format!("{:?}", proven.status).to_uppercase(),
            proven.checked_at.to_string(),
            proven.proofs.len().to_string()
        ])
    });
    // The siding plans again, each a hundred times as sure, so that they are called.
    let sharp = |e: Option<Estimate>| e.map(|e| Estimate { value: e.value, sd: e.sd / 100.0 });
    let mut sure = r.clone();
    for p in &mut sure.plans {
        (p.yours, p.theirs) = (sharp(p.yours), sharp(p.theirs));
    }
    let write_up_sure =
        each(shootout_write_up::entries(&sure, about), |e| json!([e.text, e.proof.input, e.proof.excerpt]));
    (write_up, write_up_sure)
}

fn said(
    b: &Bench<'_>,
    run: &ShootoutRun<'_, '_>,
    r: &ShootoutResults,
    classes: &[(String, String)],
    asked: &[Value],
) -> Value {
    let log = run.log();
    let against = (!b.alone()).then_some("Made-up Two");
    let what_if = each(
        [
            (Some(1), Some(4)),
            (Some(4), None),
            (None, Some(101)),
            (Some(1), Some(101)),
            (Some(199), Some(1)),
            (Some(1), Some(21)),
            (None, None),
        ],
        |(from, to)| {
            let by = run.what_if(from.map(|c| BASE + c), to.map(|c| BASE + c)).expect("numbers");
            by.map_or(Value::Null, |by| {
                json!({
                    "by": each(&by, |(s, e)| placed(*s, e)),
                    "words": shootout_results_words::what_if("a change", &by),
                })
            })
        },
    );
    let about = About {
        opponent: against,
        name: &name,
        deck: "d",
        opponent_deck: against.map(|_| "o-2"),
        print: "print",
        at: 88,
    };
    let (write_up, write_up_sure) = written_up(r, &about);
    let canon = |c: i32| b.canonical(c);
    let counts = ReasonCounts::of(&log.trials, &canon);
    let bricks = |c: i32, s: Stratum| {
        counts.bricks(BASE + c, s).map(|q| {
            json!([[q.with, q.with_of, q.without, q.without_of], bits(q.with_share()), bits(q.without_share())])
        })
    };
    let sorter = PatternSorter::new(b, classes);
    let kind_of = |t: &StoredTrial| b.kind_of_trial(t).map(HandKind::key);
    let by = Sorting { kind_of: &kind_of, canon: &canon, patterns: Some(&sorter) };
    let trials_behind = each(asked, |v| {
        let mine = shootout_results::trials_behind(&log.trials, &behind(v), &by);
        // The bench's own way asks the same, but for the classes.
        if !matches!(behind(v), Behind::Pattern(..)) {
            assert_eq!(b.behind(&log.trials, &behind(v), &[]), mine);
        }
        each(&mine, |t| json!(t.id))
    });
    let keys = each(log.trials.iter().take(12), |t| {
        let mut keys = sorter.keys_of(t);
        keys.sort();
        keys.dedup();
        json!(keys)
    });
    json!({
        "later": each(
            [
                Settled { known: 22, of: 24, half_width: 5.0, enough: true },
                Settled { known: 3, of: 24, half_width: 1000.0, enough: false },
            ],
            |s| later(r, s, against),
        ),
        "described": shootout_results_words::describe(r, "Made-up Deck", against, &name),
        "patternWords": shootout_patterns::describe(&r.patterns, &r.plans, &r.strata, b.alone(), against),
        "whatIf": what_if,
        "writeUp": write_up,
        "writeUpSure": write_up_sure,
        "reasons": {
            "any": counts.any(),
            "words": counts.words(name),
            "named": each(&b.strata, |s| each([1, 2, 4, 6], |c| json!(counts.named(BASE + c, *s)))),
            "bricks": each(&b.strata, |s| each([1, 2, 6], |c| json!(bricks(c, *s)))),
        },
        "behind": trials_behind,
        "toClassify": to_classify(&shootout_patterns::hands_to_classify(run, &log.trials).expect("hands")),
        "sorter": {
            "roleful": sorter.roleful(),
            "kinds": sorter.kinds(),
            "counts": sorter.role_counts(),
            "classes": sorter.class_keys(),
        },
        "keys": keys,
        "trust": trust_report(b, run),
        "steps": steps(&teach_steps::of(b, log, "Ai"))["steps"],
    })
}

/// The first of them, the last, and what the rest come to.
/// The results with what a long log would say made up: enough known, and both plans of both turns worth something.
fn later(r: &ShootoutResults, settled: Settled, against: Option<&str>) -> Value {
    let e = |value: f64, sd: f64| Estimate { value, sd };
    let plan = |stratum: Stratum, yours: Estimate, theirs: Option<Estimate>| PlanResult {
        stratum,
        yours: Some(yours),
        theirs,
        your_cards: Vec::new(),
        their_cards: Vec::new(),
        your_trials: 9,
        their_trials: 9,
    };
    let (first, second) = (Stratum::SidedFirst, Stratum::SidedSecond);
    let patterns = [9.25, -12.25, 6.25, 0.25]
        .into_iter()
        .enumerate()
        .map(|(i, x)| {
            let cell = |lift: f64| PatternCell { rate: e(50.0 + x, 1.0), lift: e(lift, 1.0), share: 0.25, trials: 3 };
            PatternRow {
                pattern: HandPattern {
                    key: format!("k{i}"),
                    family: PatternFamily::Role,
                    words: format!("pattern {i}"),
                },
                cells: [(first, cell(x)), (second, cell(0.25))].into_iter().take(1 + i % 2).collect(),
                shares: Vec::new(),
            }
        })
        .collect();
    let l = ShootoutResults {
        strata: vec![first, second],
        waiting: Vec::new(),
        win_rates: vec![(first, e(55.25, 3.0)), (second, e(44.125, 3.0))],
        checks: Vec::new(),
        counts: Vec::new(),
        kept: 90,
        fitted: 80,
        older_plans: 0,
        settled,
        in_play: r.strata.clone(),
        patterns,
        plans: vec![
            plan(first, e(8.25, 2.0), Some(e(-7.25, 2.0))),
            plan(second, e(-9.25, 2.0), Some(e(6.25, 2.0))),
            plan(second, e(1.0, 2.0), None),
        ],
        class_patterns: Vec::new(),
        ..r.clone()
    };
    let about = About { opponent: against, name: &name, deck: "d", opponent_deck: None, print: "print", at: 88 };
    let written = shootout_write_up::entries(&l, &about);
    json!({
        "toSettle": l.hands_to_settle(),
        "roll": l.roll().map(|o| shootout_words::roll(&o)),
        "described": shootout_results_words::describe(&l, "Made-up Deck", against, &name),
        "writeUp": each(written.iter().flat_map(|w| [json!(w.text), json!(w.proof.input)]), |x| x),
    })
}

fn to_classify(hands: &[(String, Vec<i32>)]) -> Value {
    let from = hands.len().saturating_sub(5);
    let sum: i64 =
        (1..).zip(hands).map(|(i, (_, cards))| i * cards.iter().map(|c| i64::from(c - BASE)).sum::<i64>()).sum();
    let shown = hands.iter().take(30).chain(&hands[from..]);
    json!({ "count": hands.len(), "sum": sum, "hands": each(shown, |(k, cards)| json!([k, cards])) })
}

fn trust_report(b: &Bench<'_>, run: &ShootoutRun<'_, '_>) -> Value {
    let t = shootout_trust::read(run).expect("a report");
    let made = (1..).zip([9.0, -8.0, 7.0, 6.0, -5.0, 4.0, 3.0, 2.5, 2.0, 1.9, 0.0]).map(|(k, by)| Moved {
        card: BASE + k,
        stratum: b.strata[0],
        with: Estimate { value: 1.0 + by, sd: 1.0 },
        without: Estimate { value: 1.0, sd: if k == 8 { 3.0 } else { 1.0 } },
    });
    // And a state made up: how many kinds are open, and what the rest still need.
    let state = |closed: usize, sure_pairs: f64, solo: bool| {
        let mut s = t.state.clone();
        for (i, k) in s.kinds.iter_mut().enumerate() {
            (k.open, k.sure_pairs) = (i >= closed, sure_pairs);
        }
        s.settings = TrustSettings { bar: 0.8, sure: 0.8, solo };
        s.calibration = Calibration { n: 60, brier: 0.1, ece: 0.05, bins: Vec::new() };
        (s.self_agree, s.repeats) = (Some(0.75), 12);
        s
    };
    let headlines = each([0, 1, 2, t.state.kinds.len()], |n| {
        each([(3.0, true), (3.0, false), (9.5, true), (9.5, false), (12.0, true), (12.0, false)], |(sure, solo)| {
            json!(shootout_trust_words::headline(&state(n, sure, solo), "Ai"))
        })
    });
    let much = TrustReport { state: state(1, 3.0, true), moved: made.collect(), ..t.clone() };
    json!({
        "share": bits(t.ai_share),
        "weighted": near(t.ai_weighted),
        "weight": near(t.ai_weight),
        "lean": near(t.ai_lean),
        "noise": near(t.ai_noise),
        "seenWeight": near_or_none(t.seen_weight),
        "seenLean": near_or_none(t.seen_lean),
        "moved": each(&t.moved, |m| json!([m.card, m.stratum.name(), est(&m.with), est(&m.without)])),
        "flagged": each(t.flagged(), |m| json!(format!("{} {}", m.card, m.stratum.name()))),
        "words": shootout_trust_words::share_words(&t, "Ai"),
        "said": shootout_trust_words::share(&t),
        "described":
            shootout_trust_words::describe("Made-up Deck", b, run.log(), Some("- One rule."), &t, &name),
        "headlines": headlines,
        "muchFlagged": each(much.flagged(), |m| json!(m.card)),
        "muchDescribed": shootout_trust_words::describe("Made-up Deck", b, run.log(), None, &much, &name),
    })
}

// ---- card against card ----------------------------------------------------------------------------------------------

fn side(r: &VersusResults) -> Value {
    json!({
        "cards": [r.card, r.substitute, count(r.with_card), count(r.with_substitute), count(r.answered)],
        "alone": est(&r.alone),
        "overall": est(&r.overall),
        "sides": each(&r.sides, |x| {
            let mut telling: Vec<f64> =
                x.partners.iter().map(|p| p.synergy.value.abs() / (p.synergy.sd + 1e-9)).collect();
            telling.sort_by(f64::total_cmp);
            let sorted = telling.windows(2).all(|w| w[1] - w[0] > 1e-7);
            let mut partners = x.partners.clone();
            if !sorted {
                partners.sort_by_key(|p| p.partner);
            }
            let partner = |p: &VersusPartner| {
                let words = versus_words::partner(p, "A", "B", &name(p.partner));
                json!([p.partner, est(&p.both), est(&p.synergy), p.hands, p.shown(), words])
            };
            json!({
                "stratum": x.stratum.name(),
                "alone": est(&x.alone),
                "aloneHands": x.alone_hands,
                "drawn": est_or_none(x.drawn.as_ref()),
                "drawnHands": x.drawn_hands,
                "overall": est(&x.overall),
                "withCard": est(&x.with_card),
                "withSubstitute": est(&x.with_substitute),
                "held": bits(x.held_share),
                "sorted": sorted,
                "partners": each(&partners, partner),
            })
        }),
        "telling": each(r.telling(), |(s, p)| json!(format!("{} {}", s.name(), p.partner))),
        "verdict": versus_words::verdict(&r.alone, "A", "B"),
        "overallWords": versus_words::verdict(&r.overall, "A", "B"),
    })
}

fn count(n: usize) -> i32 {
    i32::try_from(n).expect("a few")
}

fn telling(input: &Value) -> Value {
    let none = Estimate { value: 0.0, sd: 1.0 };
    let mut by = 0.0;
    let sides = [Stratum::G1First, Stratum::G1Second].map(|stratum| {
        let partners = (1..)
            .zip(list(input, "synergy"))
            .map(|(k, x)| VersusPartner {
                partner: BASE + k,
                both: none,
                synergy: Estimate { value: dbl_of(x) + by, sd: 1.0 },
                hands: 3,
            })
            .collect();
        by += 0.25;
        VersusSide {
            stratum,
            alone: none,
            alone_hands: 0,
            drawn: None,
            drawn_hands: 0,
            partners,
            overall: none,
            with_card: none,
            with_substitute: none,
            held_share: 0.5,
        }
    });
    let r = VersusResults {
        card: BASE + 1,
        substitute: BASE + 2,
        sides: sides.into(),
        alone: none,
        overall: none,
        with_card: 0,
        with_substitute: 0,
        answered: 0,
    };
    each(r.telling(), |(s, p)| json!(format!("{} {}", s.name(), p.partner)))
}

pub fn shootout_versus(input: &Value) -> Value {
    if text(input, "op") == "telling" {
        return telling(input);
    }
    Setup::read(input).bench(|b| {
        let seed = long(input, "seed");
        let mut run = VersusRun::new(b, log(input), pin(input), seed, FOCUS).expect("a run");
        let held = |run: &VersusRun<'_, '_>| {
            let (card, substitute) = run.held();
            json!([card, substitute])
        };
        let mut out = json!({
            "pinned": run.pinned.map(Stratum::name),
            "strata": names(&run.strata),
            "fitted": run.fitted(),
            "held": held(&run),
            "before": side(&run.progress().expect("numbers")),
        });
        let dealt = run.strata.iter().all(|s| b.strata.contains(s));
        let answers = if dealt { ints(input, "answers") } else { Vec::new() };
        out["steps"] = each(answers.into_iter().enumerate(), |(i, a)| {
            let d = run.next_deal().expect("a hand");
            let id = format!("n{i}");
            let given = Given {
                id: &id,
                at: 9000 + i64::try_from(i).expect("few"),
                ms: Some(60),
                session: Some("s"),
                saw_ai: false,
                mode: None,
                draws: SeenDraws { turn_draw: Some(BASE + 2), ..SeenDraws::default() },
                marks: TrialMarks::default(),
            };
            let t = run.answer(&d, Answer::ENTRIES[usize::try_from(a).expect("one of five")], &given).expect("a fit");
            json!({
                "dealt": tell(&Proposal::Rate(d.proposal)),
                "substituted": d.substituted,
                "kept": kept(&t),
                "fit": digest(run.fit()),
            })
        });
        out["thrown"] = if dealt { Value::Null } else { json!(run.next_deal().expect_err("no deck").to_string()) };
        out["heldThen"] = held(&run);
        if seed < 33 {
            out["after"] = side(&run.results(1200).expect("numbers"));
        }
        run.rewrite(|l| l.erased(&["n0", "t1"]).log).expect("a fit");
        out["rewritten"] = digest(run.fit());
        out["count"] = json!(run.log().trials.len());
        out["fittedThen"] = json!(run.fitted());
        out
    })
}

// ---- words round given numbers --------------------------------------------------------------------------------------

pub fn shootout_words(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => {
            let labels = |alone: bool| shootout_words::SCALE.map(|a| shootout_words::label(a, alone));
            json!({
                "labelstrue": labels(true),
                "labelsfalse": labels(false),
                "questiontrue": shootout_words::question(true),
                "questionfalse": shootout_words::question(false),
                "bands": shootout_words::SCALE.map(shootout_words::band),
                "keys": each(-1..=6, |k| json!(shootout_words::by_key(k).map(Answer::name))),
                "keyOf": each(Answer::ENTRIES, |a| json!(shootout_words::key_of(a))),
                "strata": each(Stratum::ENTRIES, |s| {
                    json!([shootout_words::stratum(s), shootout_words::situation(s), shootout_words::place(s)])
                }),
            })
        }
        "constants" => constants(),
        "count" => json!({
            "hands": shootout_words::hands(size(input, "n")),
            "round": shootout_words::round_hands(int(input, "n")),
        }),
        "number" => {
            let x = dbl(input, "x");
            json!([
                shootout_words::certainty(x),
                shootout_words::in_ten(x),
                shootout_words::steadiness(x),
                shootout_words::points(x),
                shootout_words::percent(x),
                shootout_words::chance(x),
                shootout_reasons::surprise_words(x),
                versus_words::points(x.abs())
            ])
        }
        "estimate" => estimate(&Estimate { value: dbl(input, "value"), sd: dbl(input, "sd") }),
        "called" => patterns_called(input),
        "early" => {
            let known = size(input, "known");
            let s = Settled { known, of: 24, half_width: 5.0, enough: known >= 21 };
            json!({ "words": shootout_words::too_early(&s, optional_int(input, "more")), "said": s.to_text() })
        }
        "check" => {
            let k = Check {
                stratum: Stratum::G1First,
                model_score: 50.0,
                residual: dbl(input, "residual"),
                residual_sd: dbl(input, "sd"),
                plain_trials: size(input, "n"),
            };
            json!({ "words": shootout_words::random_check(&k), "corrected": bits(k.corrected()) })
        }
        "swipe" => {
            let single = |key: &str| f32::from_bits(int(input, key).cast_unsigned());
            json!({ "text": shootout_words::swipe(single("x"), single("y")).map(Answer::name) })
        }
        "pin" => {
            let strata: Vec<Stratum> = texts(input, "strata").iter().map(|s| stratum(s)).collect();
            let waiting = [(Stratum::SidedFirst, "Waiting.".to_string())];
            let waiting: &[(Stratum, String)] = if flag(input, "waits") { &waiting } else { &[] };
            let (pin, said) = shootout_pin::carry(pin(input), &strata, waiting);
            json!([pin.map(Stratum::name), said])
        }
        "ours" => {
            let opponent = text_or_none(input, "opponent");
            json!({
                "mark": shootout_write_up::mark(opponent),
                "ours": shootout_write_up::is_ours(text(input, "entry"), opponent),
            })
        }
        "surprise" => surprise(input),
        "may-ask" => json!({ "ask": shootout_reasons::may_ask(optional_int(input, "since")) }),
        "tired" => {
            let ms: Vec<Option<i64>> = list(input, "ms").iter().map(Value::as_i64).collect();
            let surprised: Vec<bool> = list(input, "surprised").iter().map(|s| s.as_bool().expect("a flag")).collect();
            match shootout_reasons::fatigue(&ms, &surprised) {
                Some((kind, words)) => json!([kind.name(), words]),
                None => json!([null, null]),
            }
        }
        op => panic!("shootout-words does not know {op:?}"),
    }
}

fn estimate(e: &Estimate) -> Value {
    let call = Call { card: BASE + 1, stratum: Stratum::G1Second, estimate: *e };
    let roll = Roll { first: Stratum::G1First, second: Stratum::G1Second, difference: e.value, sd: e.sd };
    let partner = VersusPartner { partner: BASE + 1, both: *e, synergy: *e, hands: 30 };
    let beside = PatternCell { rate: Estimate { value: 50.0 + e.value, sd: 2.0 }, lift: *e, share: 0.125, trials: 7 };
    let pattern =
        HandPattern { key: "k".to_string(), family: PatternFamily::Kind, words: "with a starter".to_string() };
    let cells: Vec<String> = [true, false]
        .into_iter()
        .flat_map(|alone| {
            [shootout_patterns::cell_words(&pattern, &beside, alone), shootout_patterns::lift_words(&beside, alone)]
        })
        .collect();
    let plan = |stratum: Stratum| {
        let one = |yours, theirs| {
            let p = PlanResult {
                stratum,
                yours,
                theirs,
                your_cards: Vec::new(),
                their_cards: Vec::new(),
                your_trials: 0,
                their_trials: 0,
            };
            shootout_patterns::plan_words(&p, "Made-up Two")
        };
        let mut out = one(Some(*e), None);
        out.extend(one(None, Some(*e)));
        out
    };
    let next = [
        shootout_words::next_copy(Some(e), 0),
        shootout_words::next_copy(Some(e), 3),
        shootout_words::next_copy(None, 3),
    ];
    json!({
        "range": shootout_words::range(e),
        "next": next,
        "call": [
            shootout_words::call("Made-up", &call, true),
            shootout_words::call("Made-up", &call, false),
        ],
        "roll": shootout_words::roll(&roll),
        "choice": roll.choice(),
        "half": bits(roll.half95()),
        "p": near(shootout_results::p_value(e)),
        "versus": [
            versus_words::call(e).name(),
            versus_words::verdict(e, "A", "B"),
            versus_words::range(e),
            versus_words::percent(e),
            versus_words::known(e),
            versus_words::partner(&partner, "A", "B", "C"),
        ],
        "cell": cells,
        "planSIDED_FIRST": plan(Stratum::SidedFirst),
        "planSIDED_SECOND": plan(Stratum::SidedSecond),
    })
}

fn patterns_called(input: &Value) -> Value {
    let cell = |rate: f64, lift: f64, sd: f64| PatternCell {
        rate: Estimate { value: rate, sd: 1.0 },
        lift: Estimate { value: lift, sd },
        share: 0.2,
        trials: 3,
    };
    let rows: Vec<PatternRow> = list(input, "lifts")
        .iter()
        .map(dbl_of)
        .enumerate()
        .map(|(i, lift)| {
            let mut cells = vec![(Stratum::G1First, cell(50.0 + lift, lift, 1.0))];
            if i % 2 == 0 {
                cells.push((Stratum::G1Second, cell(40.0, -lift, 4.0)));
            }
            let pattern =
                HandPattern { key: format!("k{i}"), family: PatternFamily::Role, words: format!("pattern {i}") };
            PatternRow { pattern, cells, shares: Vec::new() }
        })
        .collect();
    let alpha = dbl(input, "alpha");
    let keys = shootout_patterns::called(&rows, alpha);
    let headlines: Vec<Option<String>> = Stratum::ENTRIES
        .into_iter()
        .flat_map(|s| [true, false].map(|alone| shootout_patterns::headline(&rows, s, &keys, alone)))
        .collect();
    json!({
        "called": called(&rows, alpha),
        "headlines": headlines,
        "described": shootout_patterns::describe(&rows, &[], &Stratum::ENTRIES, false, None),
    })
}

fn surprise(input: &Value) -> Value {
    let even = [0.05, 0.079, 0.08, 0.3, 0.491];
    let reading =
        |win: f64, sd: f64, chances: Vec<f64>| Prediction { win, sd, likeliest: None, chances, prefers_left: None };
    let all = [
        reading(0.95, 0.1, even.to_vec()),
        reading(0.93, dbl(input, "sd"), even.map(|c| c * 1.005).to_vec()),
        reading(0.99, 0.2, even.iter().rev().map(|c| c / 7.0).collect()),
    ];
    let (given, answers) = (text(input, "given"), size(input, "answers"));
    let chance = |readings: &[Prediction]| shootout_reasons::surprise(readings, given, answers).map(bits);
    let low = [(0.03, 0.1), (0.06, 0.2), (0.01, 0.1)].map(|(win, sd)| reading(win, sd, even.to_vec()));
    json!({ "chance": chance(&all), "low": chance(&low), "none": chance(&[]), "short": chance(&[reading(0.5, 0.1, Vec::new())]) })
}

// ---- the made-up matchup --------------------------------------------------------------------------------------------

fn settings(v: &Value) -> PickerSettings {
    PickerSettings {
        plain_share: dbl(v, "plain"),
        repeat_share: dbl(v, "repeat"),
        repeat_age: size(v, "age"),
        compare_share: dbl(v, "compare"),
        hand_candidates: size(v, "hands"),
        compare_candidates: size(v, "compares"),
        climb: size(v, "climb"),
        pair_weight: dbl(v, "pairWeight"),
        drawn_weight: dbl(v, "drawnWeight"),
        win_rate_weight: dbl(v, "winRateWeight"),
        target_pool: size(v, "pool"),
        skip_certainty: dbl(v, "certainty"),
        skip_sd: dbl(v, "sd"),
        balance_slack: size(v, "slack"),
        pinned: text_or_none(v, "pinned").map(stratum),
    }
}

pub fn shootout_sim(input: &Value) -> Value {
    let seed = long(input, "seed");
    match text(input, "op") {
        "matchup" => {
            let how = Matchup { win_rate: dbl(input, "win"), ..Matchup::default() };
            let w = SyntheticDeck::matchup(seed, how).expect("a matchup");
            json!({ "truth": each(&w.truth, |x| near(*x)), "real": PAIR_EFFECTS.len() })
        }
        "study" => studied(input, seed),
        "trust" => trusted(input, seed),
        "judge" => judged(seed),
        op => panic!("shootout-sim does not know {op:?}"),
    }
}

/// The judge the studies call the odd one.
fn odd_judge() -> Judging {
    Judging {
        context_noise: 0.2,
        hand_noise: 0.1,
        slips: 0.4,
        fatigue: 0.9,
        lean: 0.5,
        fatigue_over: 20,
        offset: 0.6,
        favour: vec![(0, 1.5), (9, -1.0)],
        judge: 0,
    }
}

fn judged(seed: i64) -> Value {
    let world = SyntheticDeck::matchup(seed, Matchup::default()).expect("a matchup");
    let mut judge = SimJudge::new(&world, seed, odd_judge());
    let pool = Pool::deal(&world.decks, Stratum::G1Second, 80, seed).expect("hands");
    let asked = each(pool.hands.chunks(2).zip(pool.opponents.chunks(2)).enumerate(), |(i, (hands, theirs))| {
        let (stratum, opponent) = (Stratum::G1Second, theirs[0].clone());
        let p = if i % 2 == 0 {
            Proposal::Compare(Compare {
                left: hands[0].clone(),
                right: hands[1].clone(),
                opponent,
                stratum,
                reason: Reason::Chosen,
            })
        } else {
            Proposal::Rate(Rate { hand: hands[0].clone(), opponent, stratum, reason: Reason::Chosen })
        };
        let t = judge.answer(&p, i * 7);
        json!([tell_trial(&t), near(judge.last_read())])
    });
    json!({ "asked": asked })
}

fn studied(input: &Value, seed: i64) -> Value {
    let world = SyntheticDeck::matchup(seed, Matchup::default()).expect("a matchup");
    let how = if int(input, "judge") == 0 { Judging::default() } else { odd_judge() };
    let mut judge = SimJudge::new(&world, seed * 101 + 3, how);
    let given = settings(field(input, "settings"));
    let (trials, every) = (size(input, "trials"), size(input, "every"));
    let r = study::run(&world, given, trials, seed, every, &mut judge, 60).expect("a study");
    let check = |k: &study::Checkpoint| {
        json!([k.trials, near(k.card_error), bits(k.covered80), bits(k.covered95), near(k.noise)])
    };
    let rates = r.win_rates().expect("checks");
    let picker = Picker::new(&world.spec, &world.decks, given, 1).expect("a picker");
    let lagging = [1, 3, 9, trials].map(|k| names(&picker.lagging(&r.trials[..k.min(trials)])));
    json!({
        "plain": given == study::plain(),
        "strata": names(picker.strata()),
        "lagging": lagging,
        "shown": each(&r.proposals, |p| json!(tell(p))),
        "answers": each(&r.trials, |t| json!(tell_trial(t))),
        "checks": each(&r.checkpoints, check),
        "fit": digest(&r.fit),
        "to": each([1.0, 15.0, 100.0], |t| json!({ "at": r.trials_to(t) })),
        "pairs": each(r.pair_calls(), |(real, shown)| json!(format!("{real} {shown}"))),
        "rates": each(&rates, |k| each([k.truth, k.model, k.sd, k.naive, k.residual], near_of)),
    })
}

fn trusted(input: &Value, seed: i64) -> Value {
    let world = SyntheticDeck::matchup(seed, Matchup::default()).expect("a matchup");
    let quiet = |seed: i64, judge: i32, offset: f64| {
        let how = Judging {
            context_noise: 0.05,
            hand_noise: 0.05,
            slips: 0.0,
            fatigue: 0.0,
            lean: 0.0,
            fatigue_over: 300,
            offset,
            favour: Vec::new(),
            judge,
        };
        SimJudge::new(&world, seed, how)
    };
    let given = typed_text(field(input, "settings"));
    let mut study = TrustStudy::new(&world, quiet(5, 0, 0.0), quiet(6, 1, 0.0), 9 + long(input, "n"), given);
    study.apprentice(70).expect("hands");
    study.solo(50, 5).expect("hands");
    if !flag(input, "alike") {
        study.ai = quiet(7, 1, 3.0);
    }
    study.solo(60, 9).expect("hands");
    let joined = |cards: &[i32]| cards.iter().map(ToString::to_string).collect::<Vec<_>>().join(",");
    let row = |t: &StoredTrial| {
        let ai = t.ai.as_ref();
        json!([
            t.id,
            t.at.to_string(),
            t.stratum,
            joined(&t.hand),
            t.opponent.as_deref().map(joined),
            t.answer,
            t.judge,
            t.of,
            t.mode,
            t.reason,
            ai.and_then(|v| v.kind.clone()),
            ai.and_then(|v| v.answer.clone()),
            ai.and_then(|v| v.asked).map_or_else(|| "null".to_string(), |at| at.to_string()),
        ])
    };
    json!({
        "kept": each(&study.stored, row),
        "sure": each(study.stored.iter().filter_map(|t| t.ai.as_ref().and_then(|v| v.sure)), near),
        "solos": study.solos,
        "audits": study.audits,
        "closed": each(&study.closed, |(k, n)| json!([k, n.to_string()])),
        "read": each(&study.model, |t| json!(tell_trial(t))),
        "open": each(study.trust().open(), |k| json!(k.kind.key())),
    })
}

/// The person's number, so the runner says where it came from.
const _: () = assert!(PERSON == 0 && versus_results::POOL == 3000);

/// The constants themselves, some of which only a screen reads.
fn constants() -> Value {
    use neue_core::shootout::bench::{deck_bench, shootout_run};
    use neue_core::shootout::sim::{synthetic_deck, trust_study};
    use neue_core::shootout::versus::versus_run;

    let mut out = json!({});
    out["deck_bench.PAIRS"] = json!(deck_bench::PAIRS);
    out["deck_bench.SMALLEST"] = json!(deck_bench::SMALLEST);
    out["deck_bench.PERSON"] = json!(deck_bench::PERSON);
    out["deck_bench.AI"] = json!(deck_bench::AI);
    out["deck_bench.SEEN"] = json!(deck_bench::SEEN);
    out["deck_bench.JUDGES"] = json!(deck_bench::JUDGES);
    out["deck_bench.UNGROUPED"] = json!(deck_bench::UNGROUPED);
    out["deck_bench.OTHER"] = json!(deck_bench::OTHER);
    out["deck_bench.ALL_CARDS"] = json!(deck_bench::ALL_CARDS);
    out["deck_bench.ALONE"] = json!(deck_bench::ALONE.map(Stratum::name));
    out["deck_bench.MATCHUP"] = json!(deck_bench::MATCHUP.map(Stratum::name));
    out["shootout_patterns.POOL"] = json!(shootout_patterns::POOL);
    out["shootout_patterns.MIXES"] = json!(shootout_patterns::MIXES);
    out["shootout_patterns.MIN_SHARE"] = json!(bits(shootout_patterns::MIN_SHARE));
    out["shootout_patterns.MIN_LIFT"] = json!(bits(shootout_patterns::MIN_LIFT));
    out["shootout_reasons.BRICKED"] = json!(shootout_reasons::BRICKED);
    out["shootout_reasons.INTERRUPTED"] = json!(shootout_reasons::INTERRUPTED);
    out["shootout_reasons.OUT_RESOURCED"] = json!(shootout_reasons::OUT_RESOURCED);
    out["shootout_reasons.THEY_BRICKED"] = json!(shootout_reasons::THEY_BRICKED);
    out["shootout_reasons.SURPRISE_CHANCE"] = json!(bits(shootout_reasons::SURPRISE_CHANCE));
    out["shootout_reasons.SURPRISE_SURE"] = json!(bits(shootout_reasons::SURPRISE_SURE));
    out["shootout_reasons.SURPRISE_MIN_ANSWERS"] = json!(shootout_reasons::SURPRISE_MIN_ANSWERS);
    out["shootout_reasons.SURPRISE_EVERY"] = json!(shootout_reasons::SURPRISE_EVERY);
    out["shootout_reasons.NOTE_MAX"] = json!(shootout_reasons::NOTE_MAX);
    out["shootout_reasons.FATIGUE_MIN_ANSWERS"] = json!(shootout_reasons::FATIGUE_MIN_ANSWERS);
    out["shootout_reasons.WARM_UP"] = json!(shootout_reasons::WARM_UP);
    out["shootout_reasons.SPAN"] = json!(shootout_reasons::SPAN);
    out["shootout_reasons.PAUSE_MS"] = json!(shootout_reasons::PAUSE_MS);
    out["shootout_reasons.RECENT"] = json!(shootout_reasons::RECENT);
    out["shootout_reasons.SURPRISES"] = json!(shootout_reasons::SURPRISES);
    out["shootout_reasons.SLOWER"] = json!(bits(shootout_reasons::SLOWER));
    out["shootout_reasons.FASTER"] = json!(bits(shootout_reasons::FASTER));
    out["shootout_reasons.MIN_HANDS"] = json!(shootout_reasons::MIN_HANDS);
    out["shootout_run.SESSION_MS"] = json!(shootout_run::SESSION_MS);
    out["shootout_run.REPORT_POOL"] = json!(shootout_run::REPORT_POOL);
    out["shootout_run.REPORT_SEED"] = json!(shootout_run::REPORT_SEED);
    out["shootout_run.STOP"] =
        json!([format!("{:.1}", shootout_run::STOP.half_width), shootout_run::STOP.share.to_string()]);
    out["shootout_trust.FLAG_POINTS"] = json!(bits(shootout_trust::FLAG_POINTS));
    out["shootout_words.SWIPE_LEAN"] = json!(shootout_words::SWIPE_LEAN.to_bits().cast_signed());
    out["shootout_words.SWIPE_CLEAR"] = json!(shootout_words::SWIPE_CLEAR.to_bits().cast_signed());
    out["shootout_write_up.TOOL"] = json!(shootout_write_up::TOOL);
    out["shootout_write_up.CARDS"] = json!(shootout_write_up::CARDS);
    out["trial_draws.OPENING"] = json!(trial_draws::OPENING);
    out["trial_draws.MINE"] = json!(trial_draws::MINE);
    out["trial_draws.THEIRS"] = json!(trial_draws::THEIRS);
    out["trial_draws.MY_DRAWS"] = json!(trial_draws::MY_DRAWS);
    out["trial_draws.THEIR_DRAWS"] = json!(trial_draws::THEIR_DRAWS);
    out["versus_results.POOL"] = json!(versus_results::POOL);
    out["versus_results.QUICK_POOL"] = json!(versus_results::QUICK_POOL);
    out["versus_results.MIN_PARTNER_HANDS"] = json!(versus_results::MIN_PARTNER_HANDS);
    out["versus_run.BALANCE"] = json!(versus_run::BALANCE);
    out["versus_run.MAX_TRIES"] = json!(versus_run::MAX_TRIES);
    out["versus_run.SESSION_MS"] = json!(versus_run::SESSION_MS);
    out["versus_run.FOCUS"] = json!(bits(versus_run::FOCUS));
    out["versus_words.EVEN_POINTS"] = json!(bits(versus_words::EVEN_POINTS));
    out["calibration_set.MIN"] = json!(calibration_set::MIN);
    out["calibration_set.MAX"] = json!(calibration_set::MAX);
    out["calibration_set.SIZE"] = json!(calibration_set::SIZE);
    out["calibration_set.SHORT_PER_KIND"] = json!(calibration_set::SHORT_PER_KIND);
    out["calibration_set.DEALT"] = json!(calibration_set::DEALT);
    out["judge_brief.CARD_TEXT"] = json!(judge_brief::CARD_TEXT);
    out["judge_brief.WHY"] = json!(judge_brief::WHY);
    out["priors_brief.ROLE_NAME"] = json!(priors_brief::ROLE_NAME);
    out["priors_brief.MAX_ROLES"] = json!(priors_brief::MAX_ROLES);
    out["priors_brief.WHY"] = json!(priors_brief::WHY);
    out["synthetic_deck.COPIES"] = json!(synthetic_deck::COPIES);
    out["synthetic_deck.OPPONENT_COPIES"] = json!(synthetic_deck::OPPONENT_COPIES);
    out["synthetic_deck.ROLES"] = json!(synthetic_deck::ROLES);
    out["synthetic_deck.ROLE_MEANS"] = json!(synthetic_deck::ROLE_MEANS.map(bits));
    out["synthetic_deck.PAIR_EFFECTS"] = json!(synthetic_deck::PAIR_EFFECTS.map(bits));
    out["trust_study.PRINT"] = json!(trust_study::PRINT);
    out["synthetic_deck.PAIRS"] = json!(synthetic_deck::PAIRS.map(|(a, b)| format!("({a}, {b})")));
    out
}
