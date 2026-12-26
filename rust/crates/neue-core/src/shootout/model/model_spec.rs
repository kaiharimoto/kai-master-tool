//! `core/shootout/model/ModelSpec.kt`: what one model instance holds ([`ModelSpec`]), where its ratings start
//! ([`Priors`]), the pairs in play ([`CardPair`]), the older siding plans ([`OldPlan`]), and where each parameter sits
//! in the fit's one vector ([`Layout`]).
//!
//! Parity lane: `shootout-hands`.

use crate::shootout::math::everywhere::{ln, pow};
use std::sync::LazyLock;

use crate::shootout::math::logistic::Logistic;
use crate::shootout::{Thrown, double};

use super::trial::Stratum;

/// `ModelSpec.NOMINAL_CUTS`, worked out once.
static NOMINAL_CUTS: LazyLock<[f64; 4]> = LazyLock::new(|| [0.2, 0.4, 0.6, 0.8].map(Logistic::logit));

/// `CardPair`: two of your cards whose being held together may be worth more or less than apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CardPair {
    /// The lower card.
    pub a: i32,
    /// The higher card.
    pub b: i32,
}

impl CardPair {
    /// `CardPair(a, b)`: Kotlin requires the lower card first.
    pub fn new(a: i32, b: i32) -> Result<Self, Thrown> {
        if a >= b {
            return Err(Thrown::argument(format!("a pair names its lower card first ({a}, {b})")));
        }
        Ok(Self { a, b })
    }

    /// The lower card as an index. Every pair a model holds names two of its cards.
    pub(crate) fn first(self) -> usize {
        usize::try_from(self.a).expect("a card of the model")
    }

    /// The higher card as an index.
    pub(crate) fn second(self) -> usize {
        usize::try_from(self.b).expect("a card of the model")
    }
}

/// `Priors`: where the ratings start, in log-odds of a win. Each is a plain number with a plain meaning.
#[derive(Debug, Clone, PartialEq)]
pub struct Priors {
    /// Each role's average card before any trial. Missing roles are 0.
    pub role_means: Vec<f64>,
    /// How far a role's average may plausibly sit from its mean.
    pub role_sd: f64,
    /// How far one card may sit from its role's average.
    pub card_sd: f64,
    /// How far a card's worth in one stratum may sit from its worth across the matchup.
    pub deviation_sd: f64,
    /// How far a pair is held at zero.
    pub pair_sd: f64,
    /// How far an opponent's card may sit from their cards' average.
    pub opponent_sd: f64,
    /// How far a stratum's starting point may sit from an even game.
    pub intercept_sd: f64,
    /// How far an older siding plan's starting point may sit from the plan as it stands.
    pub plan_sd: f64,
    /// How far a judge other than the reference may sit from the bands they name.
    pub cut_sd: f64,
    /// How far a judge other than the reference may read one card differently, per copy.
    pub judge_card_sd: f64,
    /// A judge's precision on the five-point scale, as its log: the middle.
    pub precision_log: f64,
    /// And its spread.
    pub precision_log_sd: f64,
    /// A judge's precision between two hands, as its log: the middle.
    pub compare_precision_log: f64,
    /// And its spread.
    pub compare_precision_log_sd: f64,
    /// How much less precise a judge other than the reference is taken to be before its answers are measured, as a log.
    pub other_precision_drop: f64,
}

impl Default for Priors {
    /// `Priors()`: the defaults the simulation tuned. Three are logs, the platform's `ln`.
    fn default() -> Self {
        Self {
            role_means: Vec::new(),
            role_sd: 0.8,
            card_sd: 0.6,
            deviation_sd: 0.25,
            pair_sd: 0.5,
            opponent_sd: 0.6,
            intercept_sd: 1.5,
            plan_sd: 0.5,
            cut_sd: 0.8,
            judge_card_sd: 0.5,
            precision_log: ln(1.5),
            precision_log_sd: 0.5,
            compare_precision_log: ln(1.2),
            compare_precision_log_sd: 0.5,
            other_precision_drop: ln(2.0),
        }
    }
}

impl Priors {
    /// `precisionMean`: judge `judge`'s prior middle for its five-point precision, as a log.
    pub fn precision_mean(&self, judge: i32) -> f64 {
        if judge == 0 { self.precision_log } else { self.precision_log - self.other_precision_drop }
    }

    /// `comparePrecisionMean`: judge `judge`'s prior middle for its precision between two hands, as a log.
    pub fn compare_precision_mean(&self, judge: i32) -> f64 {
        if judge == 0 { self.compare_precision_log } else { self.compare_precision_log - self.other_precision_drop }
    }

    /// `roleMeans.getOrElse(r) { 0.0 }`.
    pub(crate) fn role_mean(&self, r: usize) -> f64 {
        self.role_means.get(r).copied().unwrap_or(0.0)
    }
}

/// `OldPlan`: a siding plan older trials of `stratum` were dealt under; `cards` are the deck's cards whose copies it
/// deals differently from the plan as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OldPlan {
    /// The stratum its trials were dealt in.
    pub stratum: Stratum,
    /// The cards it changed.
    pub cards: Vec<i32>,
    /// Its fingerprint, for the words.
    pub label: String,
}

impl OldPlan {
    /// `changed`: the cards it changed, each once however often it is named (B36).
    pub(crate) fn changed(&self) -> Vec<i32> {
        let mut once: Vec<i32> = Vec::with_capacity(self.cards.len());
        for card in &self.cards {
            if !once.contains(card) {
                once.push(*card);
            }
        }
        once
    }
}

/// `ModelSpec`: what one model instance holds: the deck's cards and their roles, the opponent's cards, the pairs in
/// play, the strata, and how many judges.
#[derive(Debug, Clone, PartialEq)]
pub struct ModelSpec {
    /// How many cards the deck's numbering has.
    pub cards: usize,
    /// The strata it holds, in order.
    pub strata: Vec<Stratum>,
    /// Each card's role.
    pub roles: Vec<i32>,
    /// How many cards the opponent's numbering has; 0 for the deck alone. Kotlin requires nothing of it: a negative
    /// count builds a model whose starting points sit that much lower.
    pub opponent_cards: i32,
    /// The pairs in play.
    pub pairs: Vec<CardPair>,
    /// How many judges.
    pub judges: i32,
    /// Where the ratings start.
    pub priors: Priors,
    /// Each copy beyond the first is worth this fraction of the one before.
    pub copy_decay: f64,
    /// The share of answers taken to be slips.
    pub lapse: f64,
    /// The siding plans older trials were dealt under.
    pub plans: Vec<OldPlan>,
    role_count: usize,
    layout: Layout,
}

/// What a [`ModelSpec`] is made from, every parameter Kotlin's constructor takes.
#[derive(Debug, Clone, PartialEq)]
pub struct SpecParts {
    /// `cards`.
    pub cards: i32,
    /// `strata`.
    pub strata: Vec<Stratum>,
    /// `roles`: one per card; Kotlin's default is every card role 0.
    pub roles: Option<Vec<i32>>,
    /// `opponentCards`.
    pub opponent_cards: i32,
    /// `pairs`.
    pub pairs: Vec<CardPair>,
    /// `judges`.
    pub judges: i32,
    /// `priors`.
    pub priors: Priors,
    /// `copyDecay`.
    pub copy_decay: f64,
    /// `lapse`.
    pub lapse: f64,
    /// `plans`.
    pub plans: Vec<OldPlan>,
}

impl SpecParts {
    /// Kotlin's defaults for everything but the cards and the strata.
    pub fn of(cards: i32, strata: Vec<Stratum>) -> Self {
        Self {
            cards,
            strata,
            roles: None,
            opponent_cards: 0,
            pairs: Vec::new(),
            judges: 1,
            priors: Priors::default(),
            copy_decay: 0.5,
            lapse: 0.0,
            plans: Vec::new(),
        }
    }
}

impl ModelSpec {
    /// `ModelSpec(…)`, with Kotlin's requirements, in its order.
    pub fn new(parts: SpecParts) -> Result<Self, Thrown> {
        let SpecParts { cards, strata, roles, opponent_cards, pairs, judges, priors, copy_decay, lapse, plans } = parts;
        let count = usize::try_from(cards).unwrap_or(0);
        // `IntArray(cards)`: Kotlin throws for a negative size before the first requirement is read.
        if cards < 0 && roles.is_none() {
            return Err(Thrown { class: "NegativeArraySizeException", message: format!("{cards}") });
        }
        let roles = roles.unwrap_or_else(|| vec![0; count]);
        if cards <= 0 {
            return Err(Thrown::argument("a model needs cards"));
        }
        if roles.len() != count {
            return Err(Thrown::argument("every card needs a role"));
        }
        let distinct = strata.iter().enumerate().all(|(i, s)| !strata[..i].contains(s));
        if strata.is_empty() || !distinct {
            return Err(Thrown::argument("strata must be distinct and present"));
        }
        if !(strata.iter().all(|s| s.alone()) || strata.iter().all(|s| !s.alone())) {
            return Err(Thrown::argument("the deck alone and a matchup are separate models (S.md \u{a7}1\u{bd})"));
        }
        let pairs_distinct = pairs.iter().enumerate().all(|(i, p)| !pairs[..i].contains(p));
        if !(pairs.iter().all(|p| p.b < cards) && pairs_distinct) {
            return Err(Thrown::argument("pairs must be distinct cards"));
        }
        if !(judges >= 1 && (0.0..=1.0).contains(&copy_decay) && (0.0..=0.5).contains(&lapse)) {
            return Err(Thrown::argument("Failed requirement."));
        }
        if !plans.iter().all(|p| strata.contains(&p.stratum) && p.cards.iter().all(|c| (0..cards).contains(c))) {
            return Err(Thrown::argument("an older plan must be of a stratum and cards this model holds"));
        }
        let role_count = usize::try_from(roles.iter().copied().max().unwrap_or(0) + 1).expect("roles are 0 or more");
        let judges_count = usize::try_from(judges).expect("one or more");
        let layout = Layout::new(count, &strata, role_count, opponent_cards, pairs.len(), judges_count, &plans);
        Ok(Self {
            cards: count,
            strata,
            roles,
            opponent_cards,
            pairs,
            judges,
            priors,
            copy_decay,
            lapse,
            plans,
            role_count,
            layout,
        })
    }

    /// `roleCount`: how many roles the cards are sorted into.
    pub fn role_count(&self) -> usize {
        self.role_count
    }

    /// `layout`: where each parameter sits.
    pub fn layout(&self) -> &Layout {
        &self.layout
    }

    /// `copies`: the worth of `n` copies, in units of the first: 1, 1 + d, 1 + d + d², …
    pub fn copies(&self, n: i32) -> f64 {
        match n {
            0 => 0.0,
            1 => 1.0,
            _ => {
                #[allow(clippy::float_cmp)] // Kotlin's `copyDecay == 1.0`.
                if self.copy_decay == 1.0 {
                    double(n)
                } else {
                    (1.0 - pow(self.copy_decay, double(n))) / (1.0 - self.copy_decay)
                }
            }
        }
    }

    /// `stratumIndex`: where `stratum` sits in the strata, or none (Kotlin's -1).
    pub fn stratum_index(&self, stratum: Stratum) -> Option<usize> {
        self.strata.iter().position(|s| *s == stratum)
    }

    /// `role` of card `c` as an index.
    pub(crate) fn role_of(&self, c: usize) -> usize {
        usize::try_from(self.roles[c]).expect("roles are 0 or more")
    }

    /// `NOMINAL_CUTS`: the log-odds of 20 %, 40 %, 60 % and 80 %, where a judge with no lean puts the five answers'
    /// cut-offs. The platform's `ln`.
    pub fn nominal_cuts() -> [f64; 4] {
        *NOMINAL_CUTS
    }
}

/// `Layout`: where each parameter sits in the fit's one vector. Blocks in this order, so a hand's parameters come
/// out sorted when walked block by block: role averages, cards, per-stratum deviations (only with more than one
/// stratum), each card and each role as the turn's draw (only when a stratum goes second), pairs, the opponent's
/// average and cards, the strata's starting points, each judge's two precisions, the cut-offs of every judge but the
/// first, each such judge's reading of each card, and each older plan's block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    k: usize,
    /// `deviationsPerCard`: one per stratum when there is more than one, else none.
    pub deviations_per_card: usize,
    /// `drawnPerCard`: 1 when a stratum goes second.
    pub drawn_per_card: usize,
    /// `roles`: where the role averages start, 0.
    pub roles: usize,
    /// `cardBase`.
    pub card_base: usize,
    /// `deviationBase`.
    pub deviation_base: usize,
    /// `drawnBase`.
    pub drawn_base: usize,
    /// `drawnRoleBase`.
    pub drawn_role_base: usize,
    /// `pairBase`.
    pub pair_base: usize,
    /// `opponentMean`.
    pub opponent_mean: usize,
    /// `opponentBase`.
    pub opponent_base: usize,
    /// `interceptBase`.
    pub intercept_base: usize,
    /// `judgeBase`.
    pub judge_base: usize,
    cut_base: usize,
    judge_card_base: usize,
    plan_starts: Vec<usize>,
    /// `size`: how many parameters the model fits.
    pub size: usize,
    plan_cards: Vec<Vec<(i32, usize)>>,
}

impl Layout {
    fn new(
        k: usize,
        strata: &[Stratum],
        role_count: usize,
        opponent_cards: i32,
        pairs: usize,
        judges: usize,
        plans: &[OldPlan],
    ) -> Self {
        let s = strata.len();
        let deviations_per_card = if s > 1 { s } else { 0 };
        let drawn_per_card = usize::from(strata.iter().any(|it| !it.going_first()));
        let roles = 0;
        let card_base = roles + role_count;
        let deviation_base = card_base + k;
        let drawn_base = deviation_base + k * deviations_per_card;
        let drawn_role_base = drawn_base + k * drawn_per_card;
        let pair_base = drawn_role_base + role_count * drawn_per_card;
        let opponent_mean = pair_base + pairs;
        let opponent_base = opponent_mean + usize::from(opponent_cards > 0);
        // `opponentBase + opponentCards` as Kotlin's `Int`s: a negative count moves the blocks after it down.
        let intercept_base = i64::try_from(opponent_base).expect("an Int") + i64::from(opponent_cards);
        let intercept_base =
            usize::try_from(intercept_base).expect("Kotlin's places past here are below 0, which no array holds");
        let judge_base = intercept_base + s;
        let cut_base = judge_base + 2 * judges;
        let judge_card_base = cut_base + 4 * (judges - 1);
        let changed: Vec<Vec<i32>> = plans.iter().map(OldPlan::changed).collect();
        let mut plan_starts = Vec::with_capacity(plans.len());
        let mut at = judge_card_base + k * (judges - 1);
        for cards in &changed {
            plan_starts.push(at);
            at += 1 + cards.len();
        }
        let size = judge_card_base + k * (judges - 1) + changed.iter().map(|cards| 1 + cards.len()).sum::<usize>();
        let places = |cards: &Vec<i32>| cards.iter().enumerate().map(|(index, card)| (*card, index)).collect();
        let plan_cards = changed.iter().map(places).collect();
        Self {
            k,
            deviations_per_card,
            drawn_per_card,
            roles,
            card_base,
            deviation_base,
            drawn_base,
            drawn_role_base,
            pair_base,
            opponent_mean,
            opponent_base,
            intercept_base,
            judge_base,
            cut_base,
            judge_card_base,
            plan_starts,
            size,
            plan_cards,
        }
    }

    /// `planIntercept`: older plan `plan`'s offset of its stratum's starting point.
    pub fn plan_intercept(&self, plan: usize) -> usize {
        self.plan_starts[plan]
    }

    /// `planCard`: older plan `plan`'s own reading of card `c`, or none (Kotlin's -1) when the plan did not change it.
    pub fn plan_card(&self, plan: usize, c: i32) -> Option<usize> {
        self.plan_cards[plan].iter().find(|(card, _)| *card == c).map(|(_, index)| self.plan_starts[plan] + 1 + index)
    }

    /// `judgeCard`: judge `judge`'s own reading of card `c`, or none (Kotlin's -1) for the reference judge.
    pub fn judge_card(&self, judge: usize, c: usize) -> Option<usize> {
        (judge != 0).then(|| self.judge_card_base + (judge - 1) * self.k + c)
    }

    /// `role`.
    pub fn role(&self, r: usize) -> usize {
        self.roles + r
    }

    /// `card`.
    pub fn card(&self, c: usize) -> usize {
        self.card_base + c
    }

    /// `deviation`: card `c`'s deviation in stratum number `stratum`.
    pub fn deviation(&self, c: usize, stratum: usize) -> usize {
        self.deviation_base + c * self.deviations_per_card + stratum
    }

    /// `drawn`: card `c`'s worth as the turn's draw, or none (Kotlin's -1) when no stratum goes second.
    pub fn drawn(&self, c: usize) -> Option<usize> {
        (self.drawn_per_card != 0).then(|| self.drawn_base + c)
    }

    /// `drawnRole`: role `r`'s average as the turn's draw, or none (Kotlin's -1) when no stratum goes second.
    pub fn drawn_role(&self, r: usize) -> Option<usize> {
        (self.drawn_per_card != 0).then(|| self.drawn_role_base + r)
    }

    /// `pair`.
    pub fn pair(&self, p: usize) -> usize {
        self.pair_base + p
    }

    /// `opponent`.
    pub fn opponent(&self, o: usize) -> usize {
        self.opponent_base + o
    }

    /// `intercept`: stratum number `stratum`'s starting point.
    pub fn intercept(&self, stratum: usize) -> usize {
        self.intercept_base + stratum
    }

    /// `precision`: judge `judge`'s five-point precision, as a log.
    pub fn precision(&self, judge: usize) -> usize {
        self.judge_base + 2 * judge
    }

    /// `comparePrecision`: judge `judge`'s precision between two hands, as a log.
    pub fn compare_precision(&self, judge: usize) -> usize {
        self.judge_base + 2 * judge + 1
    }

    /// `cut`: judge `judge`'s offset of cut-off `k`, or none (Kotlin's -1) for the reference judge.
    pub fn cut(&self, judge: usize, k: usize) -> Option<usize> {
        (judge != 0).then(|| self.cut_base + 4 * (judge - 1) + k)
    }

    /// `cuts`: judge `judge`'s four cut-offs under `theta`.
    pub fn cuts(&self, theta: &[f64], judge: usize) -> [f64; 4] {
        let nominal = ModelSpec::nominal_cuts();
        std::array::from_fn(|it| nominal[it] + self.cut(judge, it).map_or(0.0, |i| theta[i]))
    }
}
