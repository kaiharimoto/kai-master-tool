//! `core/ai/brain/insight/Hypotheses.kt`: a candidate worded by Ai and fixed before it is tested, then read only on the
//! person's games logged after it was registered, so the data that suggested it never confirms it.
//!
//! Parity lane: `ai-insight`.

use crate::ai::memory::ai_memory;
use crate::ai::take;
use crate::everywhere::exp;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::prep::prep_model::LOSS;
use crate::stored::generated::TestGame;

use super::miners::{self, Candidate, LOSSES};

kotlinx_class! {
    /// `Hypothesis`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Hypothesis {
        /// `h1`, `h2`, in the order they were registered.
        "id" => pub id: String,
        /// The candidate it words.
        "candidate" => pub candidate: String,
        /// Its statement.
        "statement" => pub statement: String,
        /// What would show it.
        "shows" => pub shows: String,
        /// Its experiment.
        "experiment" => pub experiment: String = LEDGER_RATE.to_string(),
        /// The card the pattern is about.
        "card" => pub card: i32,
        /// When it was registered.
        "registeredAt" => pub registered_at: i64,
        /// Its share of the deck's 5 %, spent when it was registered.
        "alpha" => pub alpha: f64,
        /// The games needed on each side before a verdict.
        "need" => pub need: i32 = NEED,
        /// Where it stands.
        "status" => pub status: String = REGISTERED.to_string(),
        /// Games with the card that were lost.
        "withLost" => pub with_lost: i32 = 0,
        /// Games with the card.
        "withGames" => pub with_games: i32 = 0,
        /// Games without it that were lost.
        "withoutLost" => pub without_lost: i32 = 0,
        /// Games without it.
        "withoutGames" => pub without_games: i32 = 0,
        /// Its p, once decided.
        "p" => pub p: Option<f64> = None,
        /// When it was decided.
        "decidedAt" => pub decided_at: Option<i64> = None,
        /// The entry the person made of it, empty until then.
        "promoted" => pub promoted: String = String::new(),
    }
}

/// `Hypotheses.LEDGER_RATE`.
pub const LEDGER_RATE: &str = "ledger-rate";
/// `Hypotheses.REGISTERED`.
pub const REGISTERED: &str = "registered";
/// `Hypotheses.SUPPORTED`.
pub const SUPPORTED: &str = "supported";
/// `Hypotheses.REFUTED`.
pub const REFUTED: &str = "refuted";
/// `Hypotheses.INCONCLUSIVE`.
pub const INCONCLUSIVE: &str = "inconclusive";
/// `Hypotheses.FAMILY_ALPHA`: the deck's whole error over every hypothesis it will ever have.
pub const FAMILY_ALPHA: f64 = 0.05;
/// `Hypotheses.NEED`.
pub const NEED: i32 = 20;

/// `Hypotheses.json`.
const JSON: Config = Config { ignore_unknown_keys: true, encode_defaults: true, pretty_print: true, ..Config::DEFAULT };

/// `Hypotheses.path(deck)`.
#[must_use]
pub fn path(deck: &str) -> String {
    format!("brain/{}/hypotheses.json", ai_memory::safe_id(deck))
}

/// `Hypotheses.read(text)`: none for a file that cannot be read.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<Hypothesis> {
    read_or_none(text).unwrap_or_default()
}

/// `Hypotheses.readOrNull(text)`: the same, none for a file that does not read: for whoever writes it back.
#[must_use]
pub fn read_or_none(text: Option<&str>) -> Option<Vec<Hypothesis>> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Some(Vec::new()) };
    kotlinx::decode(text, &JSON).ok()
}

/// `Hypotheses.write(all)`.
///
/// # Errors
///
/// It holds a number that no document can hold.
pub fn write(all: &[Hypothesis]) -> Result<String, Failure> {
    kotlinx::encode(&all.to_vec(), &JSON)
}

/// `Hypotheses.alphaFor(k)`: the share the k-th hypothesis of a deck spends, whose shares never add past the whole.
#[must_use]
pub fn alpha_for(k: i32) -> f64 {
    FAMILY_ALPHA / 2.0_f64.powi(k + 1)
}

/// `Hypotheses.register(all, c, statement, shows, now)`: the list with the candidate registered, or why not.
///
/// # Errors
/// With no candidate, one that cannot be tested, no words, or one already open or found false.
pub fn register(
    all: &[Hypothesis],
    c: Option<&Candidate>,
    statement: &str,
    shows: &str,
    now: i64,
) -> Result<Vec<Hypothesis>, String> {
    let c =
        c.ok_or("A hypothesis starts from a candidate the miners found (brain_candidates): none is tested blind.")?;
    if c.miner != LOSSES || c.card == 0 {
        return Err(format!(
            "Only a card's games can be tested yet (the ledger's rate); “{}” is to look into, not to test.",
            c.miner
        ));
    }
    if kotlin::is_blank(statement) || kotlin::is_blank(shows) {
        return Err("Say the statement, and what would show it.".to_string());
    }
    let of = |open: &[&str]| all.iter().find(|h| h.candidate == c.id && open.contains(&h.status.as_str()));
    if let Some(h) = of(&[REGISTERED, SUPPORTED]) {
        return Err(format!("It is already {}: {}.", h.status, h.id));
    }
    if let Some(h) = of(&[REFUTED]) {
        return Err(format!("It was tested and found false ({}): not tested again.", h.id));
    }
    let words = |w: &str| take(kotlin::trim(w), 600);
    let mut out = all.to_vec();
    out.push(Hypothesis {
        id: format!("h{}", all.len() + 1),
        candidate: c.id.clone(),
        statement: words(statement),
        shows: words(shows),
        experiment: LEDGER_RATE.to_string(),
        card: c.card,
        registered_at: now,
        alpha: alpha_for(i32::try_from(all.len()).unwrap_or(i32::MAX - 1)),
        need: NEED,
        status: REGISTERED.to_string(),
        with_lost: 0,
        with_games: 0,
        without_lost: 0,
        without_games: 0,
        p: None,
        decided_at: None,
        promoted: String::new(),
    });
    Ok(out)
}

/// `Hypotheses.judge(all, games, deck, now)`: each registered hypothesis read on the person's games logged after it, and
/// decided once both sides hold the games it fixed; never judged again.
#[must_use]
pub fn judge(all: &[Hypothesis], games: &[TestGame], deck: &str, now: i64) -> Vec<Hypothesis> {
    let mine = miners::counted(games, deck);
    let one = |h: &Hypothesis| {
        if h.status != REGISTERED {
            return h.clone();
        }
        let after = mine.iter().copied().filter(|g| g.at > h.registered_at);
        let (with, without): (Vec<&TestGame>, Vec<&TestGame>) =
            after.partition(|g| miners::cards_of(g).contains(&h.card));
        let whole = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let lost = |of: &[&TestGame]| whole(of.iter().filter(|g| g.result == LOSS).count());
        let counted = Hypothesis {
            with_lost: lost(&with),
            with_games: whole(with.len()),
            without_lost: lost(&without),
            without_games: whole(without.len()),
            ..h.clone()
        };
        if counted.with_games < h.need || counted.without_games < h.need {
            return counted;
        }
        let z = z(counted.with_lost, counted.with_games, counted.without_lost, counted.without_games);
        let more = 1.0 - normal_cdf(z);
        let less = normal_cdf(z);
        let status = if more < h.alpha {
            SUPPORTED
        } else if less < h.alpha {
            REFUTED
        } else {
            INCONCLUSIVE
        };
        Hypothesis { status: status.to_string(), p: Some(more.min(less)), decided_at: Some(now), ..counted }
    };
    all.iter().map(one).collect()
}

/// `Hypotheses.z(k1, n1, k2, n2)`: the two-proportion z of loss rates, with the pooled standard error.
#[must_use]
pub fn z(k1: i32, n1: i32, k2: i32, n2: i32) -> f64 {
    let (n1f, n2f) = (f64::from(n1), f64::from(n2));
    let p1 = f64::from(k1) / n1f;
    let p2 = f64::from(k2) / n2f;
    let pooled = f64::from(k1.wrapping_add(k2)) / f64::from(n1.wrapping_add(n2));
    let se = (pooled * (1.0 - pooled) * (1.0 / n1f + 1.0 / n2f)).sqrt();
    if se == 0.0 { 0.0 } else { (p1 - p2) / se }
}

/// `WorldStats.normalCdf(z)`, borrowed: the World's own statistics are its slice.
#[allow(clippy::suboptimal_flops, clippy::unreadable_literal)]
fn normal_cdf(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.3275911 * z.abs() / 2.0_f64.sqrt());
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t + 0.254829592)
            * t
            * exp(-z * z / 2.0);
    if z >= 0.0 { 0.5 * (1.0 + y) } else { 0.5 * (1.0 - y) }
}

/// `Hypotheses.words(h, name)`: "the app found this pattern", never "checked".
#[must_use]
pub fn words(h: &Hypothesis, name: &dyn Fn(i32) -> String) -> String {
    let found = if h.status == SUPPORTED {
        ". The app found this pattern in your games; it is not a check of any entry"
    } else {
        ""
    };
    format!(
        "{} ({}): {} — with {}: lost {} of {}; without: {} of {}, games since it was registered, {} needed each \
         side{found}",
        h.id,
        h.status,
        h.statement,
        name(h.card),
        h.with_lost,
        h.with_games,
        h.without_lost,
        h.without_games,
        h.need
    )
}
