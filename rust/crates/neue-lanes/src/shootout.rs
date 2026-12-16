//! Shootout's lanes (R4): `shootout-math`, `shootout-hands`, `shootout-fit` and `shootout-report`, in the shapes
//! `ParityShootout.kt` wrote Kotlin's answers.
//!
//! A double held exactly is answered as its bits. One that passed through `exp`, `ln` or `pow` is answered
//! [`neue_parity::near`] within the tolerance declared here for its field (`docs/rust/R4.md`): the JVM's `Math` and
//! each platform's maths library may round such a value differently in the last place. Whatever is decided from such
//! a value (a count, an order, a call, a word) is answered exactly.

use neue_core::shootout::Thrown;
use neue_core::shootout::math::logistic::{Logistic, Normal};
use neue_core::shootout::math::matrix::{Cholesky, Matrix};
use neue_core::shootout::model::decks::{Decks, Pool};
use neue_core::shootout::model::fitter::{Fit, Fitter};
use neue_core::shootout::model::hand::{DeckList, Hand};
use neue_core::shootout::model::hand_rates::{HandRates, Rate};
use neue_core::shootout::model::hand_value::{HandValue, Sparse};
use neue_core::shootout::model::likelihood::Likelihood;
use neue_core::shootout::model::model_spec::{CardPair, Layout, ModelSpec, OldPlan, Priors, SpecParts};
use neue_core::shootout::model::posterior::Posterior;
use neue_core::shootout::model::prior::Prior;
use neue_core::shootout::model::ratings::{CardRating, Contrast, Estimate, Target};
use neue_core::shootout::model::reporter::{Change, Reporter};
use neue_core::shootout::model::trial::{Answer, Compared, Rated, Stratum, Trial};
use neue_parity::{Within, double_bits, from_hex};
use serde_json::{Map, Value, json};

/// The tolerance of every field written `near` but the logistic curve's own: R4's starting point (relative 1e-9,
/// absolute 1e-12 near zero), set before these lanes were first run.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

/// The logistic curve's own values in `shootout-math` (`of`, `slope`, `logOf`, `logit`): relative 1e-9, as [`NEAR`],
/// with a floor the size of a subnormal's last place instead of 1e-12, since the curve's tails keep their digits and
/// a floor of 1e-12 would hold nothing there. Set before the lane was first run.
const CURVE: Within = Within { relative: 1e-9, absolute: 1e-300 };

// ---- reading the input --------------------------------------------------------------------------------------------

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn long(v: &Value) -> i64 {
    v.as_i64().unwrap_or_else(|| panic!("not a whole number: {v}"))
}

fn int_of(v: &Value) -> i32 {
    i32::try_from(long(v)).unwrap_or_else(|_| panic!("not an Int: {v}"))
}

fn int(input: &Value, key: &str) -> i32 {
    int_of(field(input, key))
}

fn index(input: &Value, key: &str) -> usize {
    usize::try_from(int(input, key)).unwrap_or_else(|_| panic!("{key:?} is no index: {input}"))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap_or_else(|| panic!("not a list: {v}"))
}

fn ints(v: &Value) -> Vec<i32> {
    list(v).iter().map(int_of).collect()
}

fn indices(v: &Value) -> Vec<usize> {
    list(v).iter().map(|x| usize::try_from(int_of(x)).expect("an index")).collect()
}

/// A double the fixtures hold as its bits.
fn dbl(v: &Value) -> f64 {
    let hex = field(v, "bits").as_str().unwrap_or_else(|| panic!("no bits: {v}"));
    let bytes: [u8; 8] =
        from_hex(hex).and_then(|b| b.try_into().ok()).unwrap_or_else(|| panic!("not 16 hex digits: {v}"));
    f64::from_bits(u64::from_be_bytes(bytes))
}

fn doubles(v: &Value) -> Vec<f64> {
    list(v).iter().map(dbl).collect()
}

fn stratum(name: &str) -> Stratum {
    Stratum::ENTRIES.into_iter().find(|s| s.name() == name).unwrap_or_else(|| panic!("no stratum {name}"))
}

fn hand(v: &Value) -> Hand {
    Hand::new(&ints(field(v, "counts")), int(v, "draw")).unwrap_or_else(|e| panic!("not a hand ({e}): {v}"))
}

fn hand_or_none(v: &Value) -> Option<Hand> {
    (!v.is_null()).then(|| hand(v))
}

fn priors_of(v: &Value) -> Priors {
    let d = |key: &str| dbl(field(v, key));
    Priors {
        role_means: doubles(field(v, "roleMeans")),
        role_sd: d("roleSd"),
        card_sd: d("cardSd"),
        deviation_sd: d("deviationSd"),
        pair_sd: d("pairSd"),
        opponent_sd: d("opponentSd"),
        intercept_sd: d("interceptSd"),
        plan_sd: d("planSd"),
        cut_sd: d("cutSd"),
        judge_card_sd: d("judgeCardSd"),
        precision_log: d("precisionLog"),
        precision_log_sd: d("precisionLogSd"),
        compare_precision_log: d("comparePrecisionLog"),
        compare_precision_log_sd: d("comparePrecisionLogSd"),
        other_precision_drop: d("otherPrecisionDrop"),
    }
}

/// `SpecIn.build`: Kotlin's arguments in their order, the default roles' array made first and the pairs next.
fn spec_of(v: &Value) -> Result<ModelSpec, Thrown> {
    let cards = int(v, "cards");
    let roles = (!field(v, "roles").is_null()).then(|| ints(field(v, "roles")));
    let strata: Vec<Stratum> = list(field(v, "strata")).iter().map(|s| stratum(s.as_str().expect("a name"))).collect();
    let mut parts = SpecParts::of(cards, strata);
    parts.roles = roles;
    if cards >= 0 || parts.roles.is_some() {
        parts.pairs = list(field(v, "pairs"))
            .iter()
            .map(|p| CardPair::new(int_of(&p[0]), int_of(&p[1])))
            .collect::<Result<_, _>>()?;
    }
    parts.opponent_cards = int(v, "opponentCards");
    parts.judges = int(v, "judges");
    if !field(v, "priors").is_null() {
        parts.priors = priors_of(field(v, "priors"));
    }
    parts.copy_decay = dbl(field(v, "copyDecay"));
    parts.lapse = dbl(field(v, "lapse"));
    parts.plans = list(field(v, "plans"))
        .iter()
        .map(|p| OldPlan {
            stratum: stratum(text(p, "stratum")),
            cards: ints(field(p, "cards")),
            label: text(p, "label").to_string(),
        })
        .collect();
    ModelSpec::new(parts)
}

fn spec(v: &Value) -> ModelSpec {
    spec_of(v).unwrap_or_else(|e| panic!("not a model ({e}): {v}"))
}

/// `DecksIn.build`.
fn decks_of(v: &Value) -> Decks {
    let deck = |key: &str| (!field(v, key).is_null()).then(|| DeckList::new(&ints(field(v, key))));
    let own = deck("own").expect("a deck of one's own");
    match deck("theirs") {
        None => Decks::alone(&own),
        Some(theirs) => Decks::matchup(&own, &theirs, deck("sided").as_ref(), deck("theirsSided").as_ref()),
    }
}

fn trial(v: &Value) -> Trial {
    let opponent = hand_or_none(field(v, "opponent"));
    let stratum = stratum(text(v, "stratum"));
    let (judge, plan) = (int(v, "judge"), int(v, "plan"));
    match text(v, "kind") {
        "rated" => Trial::Rated(Rated {
            hand: hand(field(v, "hand")),
            opponent,
            stratum,
            answer: Answer::ENTRIES.into_iter().find(|a| a.name() == text(v, "answer")).expect("an answer"),
            judge,
            plain: flag(v, "plain"),
            plan,
        }),
        "compared" => Trial::Compared(Compared {
            left: hand(field(v, "left")),
            right: hand(field(v, "right")),
            opponent,
            stratum,
            left_preferred: flag(v, "leftPreferred"),
            judge,
            plan,
        }),
        other => panic!("no trial {other:?}"),
    }
}

fn trials(v: &Value) -> Vec<Trial> {
    list(v).iter().map(trial).collect()
}

/// `covariance`: a diagonal and one outer product, `d[i]` on the diagonal plus `u[i] u[j]`.
fn covariance(input: &Value) -> Matrix {
    let diagonal = doubles(field(input, "diagonal"));
    let outer = doubles(field(input, "outer"));
    let n = diagonal.len();
    let mut m = Matrix::zero(n);
    for i in 0..n {
        for j in 0..n {
            m.set(i, j, (if i == j { diagonal[i] } else { 0.0 }) + outer[i] * outer[j]);
        }
    }
    m
}

// ---- writing the answer -------------------------------------------------------------------------------------------

fn bits(x: f64) -> Value {
    double_bits(x)
}

fn near(x: f64) -> Value {
    neue_parity::near(x, NEAR)
}

fn bits_all(xs: &[f64]) -> Value {
    Value::Array(xs.iter().map(|x| bits(*x)).collect())
}

fn near_all(xs: &[f64]) -> Value {
    Value::Array(xs.iter().map(|x| near(*x)).collect())
}

fn valued(x: f64, exact: bool) -> Value {
    if exact { bits(x) } else { near(x) }
}

fn valued_all(xs: &[f64], exact: bool) -> Value {
    if exact { bits_all(xs) } else { near_all(xs) }
}

fn outcome(answer: Result<Value, Thrown>) -> Value {
    match answer {
        Ok(value) => json!({ "ok": value }),
        Err(thrown) => json!({ "throws": thrown.class }),
    }
}

fn hand_json(h: &Hand) -> Value {
    json!({ "counts": h.to_counts(), "draw": h.draw_int() })
}

fn hand_or_null(h: Option<&Hand>) -> Value {
    h.map_or(Value::Null, hand_json)
}

fn pool_json(p: &Pool) -> Value {
    json!({
        "stratum": p.stratum.name(),
        "size": p.size(),
        "hands": p.hands.iter().map(hand_json).collect::<Vec<_>>(),
        "opponents": p.opponents.iter().map(|o| hand_or_null(o.as_ref())).collect::<Vec<_>>(),
    })
}

fn copies(d: &DeckList) -> Value {
    json!((0..d.universe()).map(|c| d.get(c)).collect::<Vec<_>>())
}

/// `changes`: what `after` changed of `before`, `[index, value]` where the bits differ.
fn changes(before: &[f64], after: &[f64], exact: bool) -> Value {
    let changed = before
        .iter()
        .zip(after)
        .enumerate()
        .filter(|(_, (b, a))| b.to_bits() != a.to_bits())
        .map(|(i, (_, a))| json!([i, valued(*a, exact)]))
        .collect();
    Value::Array(changed)
}

/// `entries`: a matrix's entries that are not zero (a -0.0 counted), row by row.
fn entries(m: &Matrix) -> Value {
    let mut out = Vec::new();
    for i in 0..m.n {
        for j in 0..m.n {
            let x = m.get(i, j);
            if x != 0.0 || 1.0 / x < 0.0 {
                out.push(json!([i, j, bits(x)]));
            }
        }
    }
    Value::Array(out)
}

/// `digest`: a long gradient as its sum and its entries weighted by their place from 1, each summed in order.
fn digest(g: &[f64]) -> Value {
    let mut sum = 0.0;
    let mut weighted = 0.0;
    for (i, x) in g.iter().enumerate() {
        sum += x;
        weighted += x * f64::from(u32::try_from(i + 1).expect("a place"));
    }
    json!({ "sum": near(sum), "weighted": near(weighted) })
}

fn none_as(at: Option<usize>) -> i64 {
    at.map_or(-1, |i| i64::try_from(i).expect("an index"))
}

// ---- shootout-math ------------------------------------------------------------------------------------------------

/// `shootout-math`: the logistic curve, the normal quantiles, the matrix and the Cholesky factor.
pub fn shootout_math(input: &Value) -> Value {
    match text(input, "op") {
        "logistic" => {
            let x = dbl(field(input, "x"));
            let curve = |y: f64| neue_parity::near(y, CURVE);
            json!({
                "of": curve(Logistic::of(x)),
                "slope": curve(Logistic::slope(x)),
                "logOf": curve(Logistic::log_of(x)),
                "logit": curve(Logistic::logit(x)),
            })
        }
        "normal" => json!({ "z80": bits(Normal::Z80), "z95": bits(Normal::Z95) }),
        "matrix" => matrix(input),
        "cholesky" => {
            let m = Matrix::of(index(input, "n"), doubles(field(input, "data"))).expect("a matrix");
            let jitter = dbl(field(input, "jitter"));
            let b = doubles(field(input, "b"));
            let factor = |c: &Cholesky| json!({ "n": c.n, "jitter": bits(c.jitter), "solve": bits_all(&c.solve(&b)), "inverse": bits_all(&c.inverse().data) });
            json!({
                "of": Cholesky::of(&m, jitter).map_or(Value::Null, |c| factor(&c)),
                "robust": outcome(Cholesky::robust(&m).map(|c| factor(&c))),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

fn matrix(input: &Value) -> Value {
    let triples = |key: &str| -> Vec<(usize, usize, f64)> {
        list(field(input, key))
            .iter()
            .map(|t| {
                (usize::try_from(int_of(&t[0])).expect("i"), usize::try_from(int_of(&t[1])).expect("j"), dbl(&t[2]))
            })
            .collect()
    };
    let v = doubles(field(input, "v"));
    let at = indices(field(input, "index"));
    let value = doubles(field(input, "value"));
    outcome(Matrix::of(index(input, "n"), doubles(field(input, "data"))).map(|mut m| {
        for (i, j, x) in triples("sets") {
            m.set(i, j, x);
        }
        for (i, j, x) in triples("adds") {
            m.add(i, j, x);
        }
        let n = m.n;
        let all: Vec<f64> = (0..n).flat_map(|i| (0..n).map(move |j| (i, j))).map(|(i, j)| m.get(i, j)).collect();
        json!({
            "entries": bits_all(&all),
            "data": bits_all(&m.data),
            "times": bits_all(&m.times(&v)),
            "quadratic": bits(m.quadratic(&v)),
            "sparse": bits(m.sparse_quadratic(&at, &value)),
            "maxDiagonal": bits(m.max_diagonal()),
        })
    }))
}

// ---- shootout-hands -----------------------------------------------------------------------------------------------

/// `shootout-hands`: the strata and answers, hands, decks, pools, the model's spec, layout and priors, and a hand's
/// value.
pub fn shootout_hands(input: &Value) -> Value {
    match text(input, "op") {
        "strata" => Value::Array(
            Stratum::ENTRIES
                .iter()
                .map(|s| {
                    json!({
                        "name": s.name(), "ordinal": s.ordinal(), "goingFirst": s.going_first(), "sided": s.sided(),
                        "alone": s.alone(), "handSize": s.hand_size(), "opponentHandSize": s.opponent_hand_size(),
                    })
                })
                .collect(),
        ),
        "answers" => Value::Array(
            Answer::ENTRIES
                .iter()
                .map(|a| json!({ "name": a.name(), "ordinal": a.ordinal(), "score": bits(a.score()) }))
                .collect(),
        ),
        "hand-constants" => json!({ "none": Hand::NONE, "opening": Hand::OPENING }),
        "hand" => outcome(Hand::new(&ints(field(input, "counts")), int(input, "draw")).map(|h| hand_answer(&h))),
        "hand-of" => {
            outcome(Hand::of(index(input, "universe"), &indices(field(input, "cards"))).map(|h| hand_json(&h)))
        }
        "deck" => deck(input),
        "pool" => {
            let decks = decks_of(field(input, "decks"));
            let size = usize::try_from(int(input, "size")).expect("a size");
            outcome(
                Pool::deal(&decks, stratum(text(input, "stratum")), size, long(field(input, "seed")))
                    .map(|p| pool_json(&p)),
            )
        }
        "decks" => {
            let decks = decks_of(field(input, "decks"));
            Value::Array(
                Stratum::ENTRIES
                    .iter()
                    .map(|s| {
                        json!({
                            "own": outcome(decks.own(*s).map(copies)),
                            "theirs": decks.theirs(*s).map_or(Value::Null, copies),
                        })
                    })
                    .collect(),
            )
        }
        "pair" => outcome(CardPair::new(int(input, "a"), int(input, "b")).map(|p| json!([p.a, p.b]))),
        "priors" => {
            let given = field(input, "priors");
            if given.is_null() {
                priors_answer(&Priors::default(), false)
            } else {
                priors_answer(&priors_of(given), true)
            }
        }
        "spec" => spec_answer(input),
        "prior" => prior_answer(input),
        "value" => value_answer(input),
        other => panic!("no op {other:?}"),
    }
}

fn hand_answer(h: &Hand) -> Value {
    let u = h.universe();
    let mut swaps = Vec::new();
    for out in 0..u {
        for into in 0..u {
            swaps.push(outcome(h.swap(out, into).map(|s| hand_json(&s))));
        }
    }
    let draws: Vec<i32> = [Hand::NONE, -2].into_iter().chain(0..=i32::try_from(u).expect("an Int")).collect();
    json!({
        "universe": u,
        "size": h.size(),
        "cards": h.cards(),
        "draw": h.draw_int(),
        "get": (0..u).map(|c| h.get(c)).collect::<Vec<_>>(),
        "has": (0..u).map(|c| h.has(c)).collect::<Vec<_>>(),
        "opened": (0..u).map(|c| h.opened(c)).collect::<Vec<_>>(),
        "toCounts": h.to_counts(),
        "hashCode": h.hash_code(),
        "text": h.to_text(),
        "swap": swaps,
        "swapDraw": (0..u).map(|into| outcome(h.swap_draw(into).map(|s| hand_json(&s)))).collect::<Vec<_>>(),
        "withDraw": draws
            .iter()
            .map(|card| {
                outcome(h.with_draw(*card).map(|w| {
                    json!({ "hand": hand_json(&w), "equal": w == *h, "sameHash": w.hash_code() == h.hash_code() })
                }))
            })
            .collect::<Vec<_>>(),
    })
}

fn deck(input: &Value) -> Value {
    let deck = DeckList::new(&ints(field(input, "copies")));
    let pairs: Vec<(usize, usize)> = list(field(input, "pairs"))
        .iter()
        .map(|p| (usize::try_from(int_of(&p[0])).expect("a"), usize::try_from(int_of(&p[1])).expect("b")))
        .collect();
    json!({
        "universe": deck.universe(),
        "size": deck.size(),
        "get": (0..deck.universe()).map(|c| deck.get(c)).collect::<Vec<_>>(),
        "drawnShare": bits_all(&deck.drawn_share()),
        "drawShare": (-1..=9).map(|n| bits_all(&deck.draw_share(n))).collect::<Vec<_>>(),
        "bothShare": pairs
            .iter()
            .map(|(a, b)| Value::Array((0..=7).map(|n| bits(deck.both_share(*a, *b, n))).collect()))
            .collect::<Vec<_>>(),
        "rest": list(field(input, "hands"))
            .iter()
            .map(|c| json!(deck.rest(&Hand::new(&ints(c), Hand::NONE).expect("a hand"))))
            .collect::<Vec<_>>(),
    })
}

fn priors_answer(p: &Priors, exact: bool) -> Value {
    let mut given = json!({
        "roleMeans": bits_all(&p.role_means),
        "roleSd": bits(p.role_sd), "cardSd": bits(p.card_sd), "deviationSd": bits(p.deviation_sd),
        "pairSd": bits(p.pair_sd), "opponentSd": bits(p.opponent_sd), "interceptSd": bits(p.intercept_sd),
        "planSd": bits(p.plan_sd), "cutSd": bits(p.cut_sd), "judgeCardSd": bits(p.judge_card_sd),
        "precisionLog": valued(p.precision_log, exact), "precisionLogSd": bits(p.precision_log_sd),
        "comparePrecisionLog": valued(p.compare_precision_log, exact), "comparePrecisionLogSd": bits(p.compare_precision_log_sd),
        "otherPrecisionDrop": valued(p.other_precision_drop, exact),
    });
    given["roleMeans"] = bits_all(&p.role_means);
    json!({
        "given": given,
        "precisionMean": (-1..=3).map(|j| valued(p.precision_mean(j), exact)).collect::<Vec<_>>(),
        "comparePrecisionMean": (-1..=3).map(|j| valued(p.compare_precision_mean(j), exact)).collect::<Vec<_>>(),
    })
}

fn layout_json(l: &Layout, spec: &ModelSpec) -> Value {
    let judges = usize::try_from(spec.judges).expect("one or more");
    json!({
        "size": l.size, "deviationsPerCard": l.deviations_per_card, "drawnPerCard": l.drawn_per_card, "roles": l.roles,
        "cardBase": l.card_base, "deviationBase": l.deviation_base, "drawnBase": l.drawn_base, "drawnRoleBase": l.drawn_role_base,
        "pairBase": l.pair_base, "opponentMean": l.opponent_mean, "opponentBase": l.opponent_base, "interceptBase": l.intercept_base,
        "judgeBase": l.judge_base,
        "role": (0..spec.role_count()).map(|r| l.role(r)).collect::<Vec<_>>(),
        "card": (0..spec.cards).map(|c| l.card(c)).collect::<Vec<_>>(),
        "deviation": (0..spec.cards).map(|c| (0..spec.strata.len()).map(|s| l.deviation(c, s)).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "drawn": (0..spec.cards).map(|c| none_as(l.drawn(c))).collect::<Vec<_>>(),
        "drawnRole": (0..spec.role_count()).map(|r| none_as(l.drawn_role(r))).collect::<Vec<_>>(),
        "pair": (0..spec.pairs.len()).map(|p| l.pair(p)).collect::<Vec<_>>(),
        "opponent": (0..usize::try_from(spec.opponent_cards).unwrap_or(0)).map(|o| l.opponent(o)).collect::<Vec<_>>(),
        "intercept": (0..spec.strata.len()).map(|s| l.intercept(s)).collect::<Vec<_>>(),
        "precision": (0..judges).map(|j| l.precision(j)).collect::<Vec<_>>(),
        "comparePrecision": (0..judges).map(|j| l.compare_precision(j)).collect::<Vec<_>>(),
        "cut": (0..judges).map(|j| (0..4).map(|k| none_as(l.cut(j, k))).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "judgeCard": (0..judges).map(|j| (0..spec.cards).map(|c| none_as(l.judge_card(j, c))).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "planIntercept": (0..spec.plans.len()).map(|p| l.plan_intercept(p)).collect::<Vec<_>>(),
        "planCard": (0..spec.plans.len())
            .map(|p| (-1..i32::try_from(spec.cards).expect("an Int")).map(|c| none_as(l.plan_card(p, c))).collect::<Vec<_>>())
            .collect::<Vec<_>>(),
    })
}

fn spec_answer(input: &Value) -> Value {
    let near_copies = flag(input, "nearCopies");
    outcome(spec_of(field(input, "spec")).map(|spec| {
        let layout = spec.layout();
        let theta: Vec<f64> =
            (0..layout.size).map(|it| 0.125 * f64::from(u32::try_from(it % 7).expect("below 7")) - 0.25).collect();
        let judges = usize::try_from(spec.judges).expect("one or more");
        json!({
            "roleCount": spec.role_count(),
            "copies": valued_all(&(0..8).map(|it| spec.copies(it - 1)).collect::<Vec<_>>(), !near_copies),
            "stratumIndex": Stratum::ENTRIES.iter().map(|s| none_as(spec.stratum_index(*s))).collect::<Vec<_>>(),
            "layout": layout_json(layout, &spec),
            "cuts": (0..judges).map(|j| near_all(&layout.cuts(&theta, j))).collect::<Vec<_>>(),
        })
    }))
}

fn prior_answer(input: &Value) -> Value {
    let spec = spec(field(input, "spec"));
    let exact = flag(input, "exact");
    let prior = Prior::new(&spec);
    let theta = doubles(field(input, "theta"));
    let mut gradient = doubles(field(input, "gradient"));
    prior.add_gradient(&theta, &mut gradient);
    json!({
        "precision": entries(&prior.precision),
        "shift": valued_all(&prior.shift, exact),
        "start": valued_all(&prior.start, exact),
        "logDensity": valued(prior.log_density(&theta), exact),
        "gradient": valued_all(&gradient, exact),
    })
}

fn sparse_json(x: &Sparse, exact: bool) -> Value {
    json!({ "index": x.index, "value": valued_all(&x.value, exact) })
}

fn value_answer(input: &Value) -> Value {
    let spec = spec(field(input, "spec"));
    let exact = flag(input, "exact");
    let theta = doubles(field(input, "theta"));
    let value = HandValue::new(&spec);
    let item = field(input, "item");
    {
        let s = index(item, "stratum");
        let hand = hand(field(item, "hand"));
        let opp = hand_or_none(field(item, "opponent"));
        let other = self::hand(field(item, "other"));
        let scale = dbl(field(item, "scale"));
        let target = doubles(field(item, "target"));
        let (judge, plan) = (int(item, "judge"), int(item, "plan"));
        let base = value.of(&theta, s, &hand, opp.as_ref());
        let mut added = target.clone();
        value.add_features(&mut added, scale, s, &hand, opp.as_ref());
        let mut swapped = target.clone();
        value.add_swap_features(&mut swapped, scale, s, &hand, &other);
        let features = value.features(s, &hand, opp.as_ref(), judge, plan);
        let other_features = value.features(s, &other, opp.as_ref(), judge, plan);
        let same = hand.with_draw(hand.draw_int()).expect("the same hand");
        json!({
            "of": valued(base, exact),
            "addFeatures": changes(&target, &added, exact),
            "swapped": valued(value.swapped(&theta, s, &hand, base, &other), exact),
            "swappedSame": valued(value.swapped(&theta, s, &hand, base, &same), exact),
            "addSwapFeatures": changes(&target, &swapped, exact),
            "features": sparse_json(&features, exact),
            "dot": valued(features.dot(&theta), exact),
            "minus": sparse_json(&features.minus(&other_features), exact),
            "minusSelf": sparse_json(&features.minus(&features), exact),
        })
    }
}

// ---- shootout-fit -------------------------------------------------------------------------------------------------

/// `shootout-fit`: each answer's likelihood, the posterior and the fit.
pub fn shootout_fit(input: &Value) -> Value {
    let d = |key: &str| dbl(field(input, key));
    match text(input, "op") {
        "ordinal" => {
            let fill = d("fill");
            let (mut dv, mut h) = ([fill; 4], [fill; 16]);
            let ll = Likelihood::ordinal(d("eta"), d("lower"), d("upper"), d("logPrecision"), &mut dv, &mut h);
            json!({ "logL": near(ll), "d": near_all(&dv), "h": near_all(&h) })
        }
        "compared" => {
            let fill = d("fill");
            let (mut dv, mut h) = ([fill; 4], [fill; 16]);
            let ll =
                Likelihood::compared(d("difference"), flag(input, "leftPreferred"), d("logPrecision"), &mut dv, &mut h);
            json!({ "logL": near(ll), "d": near_all(&dv), "h": near_all(&h) })
        }
        "lapse" => {
            let mut dv = doubles(field(input, "d"));
            let mut h = doubles(field(input, "h"));
            let ll = Likelihood::with_lapse(d("logL"), d("chance"), d("lapse"), &mut dv, &mut h, index(input, "m"));
            json!({ "logL": near(ll), "d": near_all(&dv), "h": near_all(&h) })
        }
        "nominal-cuts" => near_all(&ModelSpec::nominal_cuts()),
        "chances" => {
            let (eta, lp) = (d("eta"), d("logPrecision"));
            let cuts = doubles(field(input, "cuts"));
            json!({
                "chances": near_all(&Likelihood::answer_chances(eta, &cuts, lp)),
                "ordinalInformation": near(Likelihood::ordinal_information(eta, &cuts, lp)),
                "compareInformation": near(Likelihood::compare_information(eta, lp)),
            })
        }
        "posterior" => posterior_answer(input),
        "fit" => fit_answer(input),
        other => panic!("no op {other:?}"),
    }
}

fn posterior_answer(input: &Value) -> Value {
    let spec = spec(field(input, "spec"));
    let trials = trials(field(input, "trials"));
    let theta = doubles(field(input, "theta"));
    let cov = covariance(field(input, "covariance"));
    let layout = spec.layout();
    let judges = usize::try_from(spec.judges).expect("one or more");
    let precisions: Vec<usize> = (0..judges).flat_map(|j| [layout.precision(j), layout.compare_precision(j)]).collect();
    outcome(Posterior::new(&spec, &trials).map(|posterior| {
        let start = posterior.start();
        let eval = posterior.evaluate(&theta);
        json!({
            "trialsRead": trials
                .iter()
                .map(|t| json!([t.stratum().name(), t.judge(), t.plan(), t.opponent().is_some()]))
                .collect::<Vec<_>>(),
            "start": near_all(&start),
            "logDensity": near(posterior.log_density(&theta)),
            "logDensityAtStart": near(posterior.log_density(&start)),
            "eval": {
                "logDensity": near(eval.log_density),
                "gradient": near_all(&eval.gradient),
                "negHessian": near_all(&eval.neg_hessian.data),
            },
            "count": precisions.iter().map(|i| posterior.count(*i)).collect::<Vec<_>>(),
            "expected": precisions
                .iter()
                .map(|i| {
                    let e = posterior.expected_log_likelihood(&theta, &cov, *i);
                    near_all(&[-1.0, 0.0, 0.4, 1.5].map(&e))
                })
                .collect::<Vec<_>>(),
        })
    }))
}

fn fit_json(f: &Fit, full: bool) -> Value {
    let mut out = Map::new();
    out.insert("theta".into(), near_all(&f.theta));
    let c = &f.covariance;
    let n = c.n;
    if full {
        out.insert("covariance".into(), near_all(&c.data));
    } else {
        out.insert("covarianceDiagonal".into(), near_all(&(0..n).map(|i| c.get(i, i)).collect::<Vec<_>>()));
        out.insert("covarianceRow".into(), near_all(&(0..n).map(|j| c.get(n / 2, j)).collect::<Vec<_>>()));
        out.insert("covarianceSum".into(), near(c.quadratic(&vec![1.0; n])));
    }
    out.insert("logDensity".into(), near(f.log_density));
    out.insert("iterations".into(), json!(f.iterations));
    out.insert("converged".into(), json!(f.converged));
    out.insert("trials".into(), json!(f.trials));
    out.insert("noiseSd".into(), near_all(&f.noise_sd));
    Value::Object(out)
}

fn fit_answer(input: &Value) -> Value {
    let trials = trials(field(input, "trials"));
    let start = (!field(input, "start").is_null()).then(|| doubles(field(input, "start")));
    let full = flag(input, "full");
    let (max_iterations, noise_rounds) = (int(input, "maxIterations"), int(input, "noiseRounds"));
    outcome(spec_of(field(input, "spec")).and_then(|spec| {
        Fitter::fit(&spec, &trials, start.as_deref(), max_iterations, noise_rounds).map(|f| fit_json(&f, full))
    }))
}

// ---- shootout-report ----------------------------------------------------------------------------------------------

/// `shootout-report`: estimates, the reporter's numbers and ratings, and win rates over chosen hands.
pub fn shootout_report(input: &Value) -> Value {
    match text(input, "op") {
        "estimate" => {
            let e = Estimate { value: dbl(field(input, "value")), sd: dbl(field(input, "sd")) };
            estimate_json(&e, true)
        }
        "reporter" => reporter_answer(input),
        "rates" => rates_answer(input),
        "rates-constants" => json!({ "all": HandRates::ALL }),
        other => panic!("no op {other:?}"),
    }
}

fn estimate_json(e: &Estimate, exact: bool) -> Value {
    let mut out = Map::new();
    out.insert("value".into(), valued(e.value, exact));
    out.insert("sd".into(), valued(e.sd, exact));
    if exact {
        let (r80, r95) = (e.range80(), e.range95());
        out.insert("range80".into(), bits_all(&[r80.0, r80.1]));
        out.insert("range95".into(), bits_all(&[r95.0, r95.1]));
        out.insert("halfWidth95".into(), bits(e.half_width95()));
    }
    out.insert("excludesZero".into(), json!(e.excludes_zero()));
    out.insert("text".into(), json!(e.to_text()));
    Value::Object(out)
}

fn target_json(t: &Target) -> Value {
    let mut out = match t {
        Target::Card { card, .. } => json!({ "kind": "card", "card": card }),
        Target::Drawn { card, .. } => json!({ "kind": "drawn", "card": card }),
        Target::Pair { pair, .. } => json!({ "kind": "pair", "pair": pair }),
        Target::WinRate { .. } => json!({ "kind": "win-rate" }),
        Target::Next { card, .. } => json!({ "kind": "next", "card": card }),
        Target::Variant { from, to, .. } => json!({ "kind": "variant", "from": none_as(*from), "to": none_as(*to) }),
    };
    out["stratum"] = json!(t.stratum().name());
    out
}

fn contrasts_json(cs: &[Contrast], fit: &Fit, whole: bool) -> Value {
    Value::Array(
        cs.iter()
            .map(|c| {
                json!({
                    "target": target_json(&c.target),
                    "value": near(c.value),
                    "sd": near(c.sd(fit)),
                    "gradient": if whole { near_all(&c.gradient) } else { digest(&c.gradient) },
                })
            })
            .collect(),
    )
}

fn rating_json(r: &CardRating) -> Value {
    json!({ "card": r.card, "stratum": r.stratum.name(), "estimate": estimate_json(&r.estimate, false), "drawShare": bits(r.draw_share) })
}

fn reporter_answer(input: &Value) -> Value {
    let spec = spec(field(input, "spec"));
    let decks = decks_of(field(input, "decks"));
    let pool_size = usize::try_from(int(input, "poolSize")).expect("a size");
    let theta = doubles(field(input, "theta"));
    let cov = covariance(field(input, "covariance"));
    let trials = trials(field(input, "trials"));
    let changes: Vec<Change> = list(field(input, "changes"))
        .iter()
        .map(|c| {
            let side = |v: &Value| usize::try_from(int_of(v)).ok();
            Change { from: side(&c[0]), to: side(&c[1]) }
        })
        .collect();
    let whole = flag(input, "whole");
    let part = text(input, "part");
    let fit = Fit {
        theta: theta.clone(),
        covariance: cov,
        log_density: 0.0,
        iterations: 0,
        converged: true,
        trials: trials.len(),
        noise_sd: vec![0.0; theta.len()],
    };
    outcome(Reporter::new(&spec, decks, pool_size, long(field(input, "seed"))).and_then(|r| {
        let last = *spec.strata.last().expect("a stratum");
        Ok(match part {
            "pools" => Value::Array(r.pools().iter().map(|(_, p)| pool_json(p)).collect()),
            "shares" => Value::Array(
                spec.strata
                    .iter()
                    .map(|st| {
                        json!({
                            "stratum": st.name(),
                            "drawShare": outcome(r.draw_share(*st).map(|v| bits_all(&v))),
                            "drawnShare": outcome(r.drawn_share(*st).map(|v| bits_all(&v))),
                            "bothShare": outcome(
                                (0..spec.pairs.len())
                                    .map(|p| r.both_share(*st, p).map(bits))
                                    .collect::<Result<Vec<_>, _>>()
                                    .map(Value::Array)
                            ),
                        })
                    })
                    .collect(),
            ),
            "contrasts" => contrasts_json(&r.contrasts(&theta)?, &fit, whole),
            "next-copy" => contrasts_json(&r.next_copy(&theta, last)?, &fit, whole),
            "variants" => contrasts_json(&r.variants(&theta, last, &changes)?, &fit, whole),
            "variants-first" => contrasts_json(&r.variants(&theta, spec.strata[0], &changes)?, &fit, whole),
            "ratings" => {
                let ratings = r.ratings(&fit, &trials)?;
                json!({
                    "cards": ratings.cards.iter().map(rating_json).collect::<Vec<_>>(),
                    "drawn": ratings.drawn.iter().map(rating_json).collect::<Vec<_>>(),
                    "pairs": ratings.pairs.iter().map(|p| json!({
                        "pair": [p.pair.a, p.pair.b], "stratum": p.stratum.name(), "estimate": estimate_json(&p.estimate, false),
                        "backedBy": p.backed_by, "shown": p.shown(),
                    })).collect::<Vec<_>>(),
                    "winRates": ratings.win_rates.iter().map(|(st, e)| json!({ "stratum": st.name(), "estimate": estimate_json(e, false) })).collect::<Vec<_>>(),
                    "cardsIn": Stratum::ENTRIES.iter().map(|st| ratings.cards_in(*st).iter().map(|c| c.card).collect::<Vec<_>>()).collect::<Vec<_>>(),
                    "drawnIn": Stratum::ENTRIES.iter().map(|st| ratings.drawn_in(*st).iter().map(|c| c.card).collect::<Vec<_>>()).collect::<Vec<_>>(),
                    "shownPairs": ratings.shown_pairs().iter().map(|p| json!([p.pair.a, p.pair.b, p.stratum.name()])).collect::<Vec<_>>(),
                })
            }
            other => panic!("no part {other:?}"),
        })
    }))
}

fn rate_json(r: &Rate, fit: &Fit, whole: bool) -> Value {
    let g = |v: &[f64]| if whole { near_all(v) } else { digest(v) };
    json!({
        "hands": r.hands, "value": near(r.value()), "sum": near(r.sum), "sumSq": near(r.sum_sq), "sampling": near(r.sampling()),
        "gradient": g(&r.gradient), "meanGradient": g(&r.mean_gradient()), "estimate": estimate_json(&r.estimate(fit), false),
    })
}

fn rates_answer(input: &Value) -> Value {
    let spec = spec(field(input, "spec"));
    let decks = decks_of(field(input, "decks"));
    let st = stratum(text(input, "stratum"));
    let size = usize::try_from(int(input, "size")).expect("a size");
    let theta = doubles(field(input, "theta"));
    let cov = covariance(field(input, "covariance"));
    let whole = flag(input, "whole");
    let rules: Vec<(String, Vec<usize>, bool)> = list(field(input, "rules"))
        .iter()
        .map(|r| (text(r, "label").to_string(), indices(field(r, "cards")), flag(r, "theirs")))
        .collect();
    let pairs: Vec<(String, String)> = list(field(input, "pairs"))
        .iter()
        .map(|p| (p[0].as_str().expect("a key").to_string(), p[1].as_str().expect("a key").to_string()))
        .collect();
    let fit = Fit {
        theta: theta.clone(),
        covariance: cov,
        log_density: 0.0,
        iterations: 0,
        converged: true,
        trials: 0,
        noise_sd: vec![0.0; theta.len()],
    };
    let classify = |hand: &Hand, opp: Option<&Hand>| -> Vec<String> {
        rules
            .iter()
            .map(|(label, cards, theirs)| {
                let of = if *theirs { opp } else { Some(hand) };
                if cards.is_empty() {
                    label.clone()
                } else {
                    let count: i32 = cards.iter().map(|c| of.map_or(0, |h| h.get(*c))).sum();
                    format!("{label}{count}")
                }
            })
            .collect()
    };
    outcome(Pool::deal(&decks, st, size, long(field(input, "seed"))).and_then(|pool| {
        let rates = HandRates::new(&spec);
        let sorted = rates.sorted(&theta, st, &pool, &classify)?;
        let get = |key: &str| {
            sorted.iter().find(|(k, _)| k == key).map(|(_, r)| r).ok_or_else(|| Thrown {
                class: "NoSuchElementException",
                message: format!("Key {key} is missing in the map."),
            })
        };
        let mut differences = Vec::new();
        for (a, b) in &pairs {
            let (ra, rb) = (get(a)?, get(b)?);
            let rest = rb.minus(ra);
            differences.push(json!({
                "apart": estimate_json(&HandRates::difference(ra, rb, &fit, false), false),
                "nested": estimate_json(&HandRates::difference(ra, rb, &fit, true), false),
                "minus": {
                    "hands": rest.hands, "sum": near(rest.sum), "sumSq": near(rest.sum_sq),
                    "gradient": if whole { near_all(&rest.gradient) } else { digest(&rest.gradient) },
                },
            }));
        }
        Ok(json!({
            "sorted": sorted.iter().map(|(k, r)| json!([k, rate_json(r, &fit, whole)])).collect::<Vec<_>>(),
            "all": outcome(rates.all(&theta, st, &pool).map(|r| rate_json(&r, &fit, whole))),
            "differences": differences,
        }))
    }))
}
