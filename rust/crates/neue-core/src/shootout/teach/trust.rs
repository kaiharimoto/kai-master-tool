//! `core/shootout/teach/Trust.kt`: the confidence score, the gate and the audits, read from the trials alone. Agreement
//! is counted a kind of hand at a time, on pairs Ai never learned from; two audits missed beyond its range close a kind;
//! a change of decks must be earned again.

use super::agreement::{AUDIT, JudgedPair, Range, SOLO, agrees, answer_named, wilson80};
use super::hand_kinds::HandKind;
use crate::kotlin::double_to_string;
use crate::kotlin::random::Random;
use crate::layout::double_to_int;
use crate::shootout::select::proposal::{Proposal, Reason};
use crate::shootout::store::shootout_log::{AI, RATE, StoredTrial, TrustSettings};
use crate::shootout::{double, double_of};

/// `STALE`: a pair from older decks counts for this much of one.
pub const STALE: f64 = 0.5;
/// `RECHECK`: pairs on today's decks a kind needs after a change.
pub const RECHECK: usize = 3;
/// `MIN_SURE`: hands Ai was sure of that a kind needs before it can open at all.
pub const MIN_SURE: i32 = 10;
/// `EARLY`: solo hands of a kind audited at the early rate.
pub const EARLY: usize = 20;
/// `EARLY_RATE`.
pub const EARLY_RATE: f64 = 1.0 / 3.0;
/// `RATE`: the audits' share after that.
pub const AUDIT_RATE: f64 = 1.0 / 10.0;
/// `CALIBRATION_MIN`.
pub const CALIBRATION_MIN: usize = 20;
/// `CALIBRATION_ECE`.
pub const CALIBRATION_ECE: f64 = 0.1;
/// `BARS`: those the person can choose.
pub const BARS: [f64; 4] = [0.8, 0.85, 0.9, 0.95];

/// `KindTrust`: how far Ai has earned one kind of hand.
#[derive(Debug, Clone, PartialEq)]
pub struct KindTrust {
    /// The kind.
    pub kind: HandKind,
    /// Agreements, weighted.
    pub agree: f64,
    /// Pairs, weighted.
    pub pairs: f64,
    /// The 80 % range of the agreement.
    pub range: Range,
    /// Agreements on the hands it said it was sure of.
    pub sure_agree: f64,
    /// Those hands.
    pub sure_pairs: f64,
    /// Their range: what the gate reads.
    pub sure_range: Range,
    /// Pairs on today's decks since the last closing.
    pub current: usize,
    /// It holds evidence from decks as they were.
    pub stale: bool,
    /// Ai may judge it alone.
    pub open: bool,
    /// Why not.
    pub why: Option<String>,
    /// Its audits since it was last closed.
    pub audits: usize,
    /// The misses among them.
    pub misses: usize,
    /// When the audits last closed it.
    pub closed_at: Option<i64>,
    /// Ai's solo hands since then.
    pub solo: usize,
}

impl KindTrust {
    /// `share`: none with nothing to count.
    #[must_use]
    pub fn share(&self) -> Option<f64> {
        (self.pairs > 0.0).then(|| self.agree / self.pairs)
    }
}

/// `Calibration.Bin`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CertaintyBin {
    /// From.
    pub from: f64,
    /// To.
    pub to: f64,
    /// How many.
    pub n: usize,
    /// The mean certainty said.
    pub said: f64,
    /// The share agreed.
    pub agreed: f64,
}

/// `Calibration`: how well Ai's stated certainty matches how often it agreed.
#[derive(Debug, Clone, PartialEq)]
pub struct Calibration {
    /// Pairs with a stated certainty.
    pub n: usize,
    /// The mean squared gap.
    pub brier: f64,
    /// How far, on average, the certainty sits from the agreement it buys.
    pub ece: f64,
    /// The bins.
    pub bins: Vec<CertaintyBin>,
}

impl Calibration {
    /// `calibrated`: it can be routed by what it is sure of.
    #[must_use]
    pub fn calibrated(&self) -> bool {
        self.n >= CALIBRATION_MIN && self.ece <= CALIBRATION_ECE
    }
}

/// `Audit`: an Ai solo hand sent back to the person blind.
#[derive(Debug, Clone, PartialEq)]
pub struct Audit {
    /// The kind of hand.
    pub kind: Option<String>,
    /// When the person answered.
    pub at: i64,
    /// Whether they agreed.
    pub agrees: bool,
    /// The person's trial.
    pub person: StoredTrial,
    /// Ai's.
    pub ai: Option<StoredTrial>,
}

/// `SeenDrift`: how the person's answers move once they have seen Ai's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeenDrift {
    /// Seen pairs.
    pub seen: usize,
    /// How often the person gave exactly Ai's answer there.
    pub same_seen: Option<f64>,
    /// Held-out blind pairs.
    pub blind: usize,
    /// The same there.
    pub same_blind: Option<f64>,
}

impl SeenDrift {
    /// `drift`: the anchoring, in points.
    #[must_use]
    pub fn drift(self) -> Option<f64> {
        self.same_seen.zip(self.same_blind).map(|(seen, blind)| 100.0 * (seen - blind))
    }
}

/// `TrustState`: everything the trust panel shows that the trials alone decide.
#[derive(Debug, Clone, PartialEq)]
pub struct TrustState {
    /// The gate's settings.
    pub settings: TrustSettings,
    /// Every kind, in the panel's order.
    pub kinds: Vec<KindTrust>,
    /// Ai's certainty, scored.
    pub calibration: Calibration,
    /// Every audit.
    pub audits: Vec<Audit>,
    /// The drift.
    pub seen: SeenDrift,
    /// Every pair.
    pub pairs: usize,
    /// Those that count.
    pub counted: usize,
    /// Ai's solo hands.
    pub solo: usize,
    /// Its answers in all.
    pub ai_answers: usize,
    /// The person's own consistency on hands shown again.
    pub self_agree: Option<f64>,
    /// How many of those.
    pub repeats: usize,
}

impl TrustState {
    /// `kind(key)`.
    #[must_use]
    pub fn kind(&self, key: Option<&str>) -> Option<&KindTrust> {
        self.kinds.iter().find(|k| Some(k.kind.key().as_str()) == key)
    }

    /// `open`.
    #[must_use]
    pub fn open(&self) -> Vec<&KindTrust> {
        self.kinds.iter().filter(|k| k.open).collect()
    }
}

/// `Route`: where a hand goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// To the person.
    Person,
    /// To Ai alone.
    Solo,
    /// To Ai, and then to the person blind.
    Audit,
}

/// `Trust.read(trials, settings, alone, print, kindOf)`.
#[must_use]
pub fn read(
    trials: &[StoredTrial],
    settings: TrustSettings,
    alone: bool,
    print: Option<&str>,
    kind_of: &dyn Fn(&StoredTrial) -> Option<String>,
) -> TrustState {
    let pairs = JudgedPair::all(trials, kind_of);
    let counting: Vec<&JudgedPair> = pairs.iter().filter(|p| p.counts()).collect();
    let audits: Vec<Audit> = pairs
        .iter()
        .filter(|p| p.person.mode.as_deref() == Some(AUDIT) && !p.seen())
        .map(|p| Audit {
            kind: p.kind.clone(),
            at: p.at(),
            agrees: p.agrees,
            person: p.person.clone(),
            ai: p.ai_trial.clone(),
        })
        .collect();
    let solos: Vec<(Option<String>, i64)> = trials
        .iter()
        .filter(|t| t.judge == AI && t.mode.as_deref() == Some(SOLO))
        .map(|t| (t.ai.as_ref().and_then(|v| v.kind.clone()).or_else(|| kind_of(t)), t.at))
        .collect();
    let kinds = HandKind::all(alone)
        .into_iter()
        .map(|kind| {
            let key = Some(kind.key());
            let solo: Vec<i64> = solos.iter().filter(|(k, _)| *k == key).map(|(_, at)| *at).collect();
            let mine: Vec<&JudgedPair> = counting.iter().copied().filter(|p| p.kind == key).collect();
            let audited: Vec<&Audit> = audits.iter().filter(|a| a.kind == key).collect();
            kind_trust(kind, &mine, audited, &solo, settings, print)
        })
        .collect();
    let own = self_agreement(trials);
    let said = |t: &StoredTrial| t.ai.as_ref().is_some_and(|v| v.answer.is_some() || v.prefer.is_some());
    TrustState {
        settings,
        kinds,
        calibration: calibration(&counting),
        seen: drift(&pairs),
        pairs: pairs.len(),
        counted: counting.len(),
        solo: solos.len(),
        ai_answers: trials.iter().filter(|t| t.judge == AI || said(t)).count(),
        self_agree: own.map(|(share, _)| share),
        repeats: own.map_or(0, |(_, n)| n),
        audits,
    }
}

fn kind_trust(
    kind: HandKind,
    mine: &[&JudgedPair],
    mut audits: Vec<&Audit>,
    solos: &[i64],
    settings: TrustSettings,
    print: Option<&str>,
) -> KindTrust {
    // The audits in order, each judged against the range as it stood just before it, since the last closing.
    audits.sort_by_key(|a| a.at);
    let mut epoch = i64::MIN;
    let (mut n, mut missed) = (0, 0);
    let mut closed_at = None;
    for a in audits {
        n += 1;
        missed += usize::from(!a.agrees);
        let before =
            mine.iter().copied().filter(|p| p.at() > epoch && p.at() < a.at && p.person.mode.as_deref() != Some(AUDIT));
        let lower = sure_part(before, settings, print).2.lower;
        if missed >= 2 && double_of(missed) > double_of(n) * (1.0 - lower) {
            epoch = a.at;
            closed_at = Some(a.at);
            (n, missed) = (0, 0);
        }
    }
    let since: Vec<&JudgedPair> = mine.iter().copied().filter(|p| p.at() > epoch).collect();
    let (agree, pairs) = weighted(since.iter().copied(), print);
    let (sure_agree, sure_pairs, sure_range) = sure_part(since.iter().copied(), settings, print);
    let stale = since.iter().any(|p| older(p, print));
    let current_sure: Vec<&&JudgedPair> = since
        .iter()
        .filter(|p| (print.is_none() || p.verdict.print.as_deref() == print) && sure(p, settings))
        .collect();
    let agreed = current_sure.iter().filter(|p| p.agrees).count();
    let why = if sure_pairs < double(MIN_SURE) {
        let s = if sure_pairs.total_cmp(&1.0).is_eq() { "" } else { "s" };
        Some(format!("{} hand{s} it was sure of; it needs {MIN_SURE}", fmt(sure_pairs)))
    } else if sure_range.lower < settings.bar {
        let (lower, bar) = (pct(sure_range.lower), pct(settings.bar));
        Some(format!("the bottom of its range, {lower}, is under your bar of {bar}"))
    } else if stale && current_sure.len() < RECHECK {
        Some(format!("the decks changed: {} of {RECHECK} hands on today's decks", current_sure.len()))
    } else if stale && double_of(agreed) < double_of(current_sure.len()) * settings.bar {
        Some(format!("on today's decks it agreed {agreed} of {}", current_sure.len()))
    } else {
        None
    };
    KindTrust {
        kind,
        agree,
        pairs,
        range: wilson80(agree, pairs),
        sure_agree,
        sure_pairs,
        sure_range,
        current: since.iter().filter(|p| !older(p, print)).count(),
        stale,
        open: why.is_none(),
        why,
        audits: n,
        misses: missed,
        closed_at,
        solo: solos.iter().filter(|at| **at > epoch).count(),
    }
}

/// Answered on decks other than today's.
fn older(p: &JudgedPair, print: Option<&str>) -> bool {
    print.is_some() && p.verdict.print.is_some() && p.verdict.print.as_deref() != print
}

fn sure(p: &JudgedPair, settings: TrustSettings) -> bool {
    p.sure().unwrap_or(0.0) >= settings.sure
}

fn weighted<'p>(pairs: impl Iterator<Item = &'p JudgedPair>, print: Option<&str>) -> (f64, f64) {
    pairs.fold((0.0, 0.0), |(agree, all), p| {
        let w = if older(p, print) { STALE } else { 1.0 };
        (agree + if p.agrees { w } else { 0.0 }, all + w)
    })
}

fn sure_part<'p>(
    pairs: impl Iterator<Item = &'p JudgedPair>,
    settings: TrustSettings,
    print: Option<&str>,
) -> (f64, f64, Range) {
    let (k, n) = weighted(pairs.filter(|p| sure(p, settings)), print);
    (k, n, wilson80(k, n))
}

/// `Trust.calibration(pairs)`: the certainty stated against how often it agreed, in four bins.
#[must_use]
pub fn calibration(pairs: &[&JudgedPair]) -> Calibration {
    let rated: Vec<(f64, bool)> = pairs.iter().filter_map(|p| p.sure().map(|s| (s, p.agrees))).collect();
    if rated.is_empty() {
        return Calibration { n: 0, brier: 0.0, ece: 0.0, bins: Vec::new() };
    }
    let all = double_of(rated.len());
    let brier = rated.iter().fold(0.0, |sum, (s, agrees)| {
        let gap = s.clamp(0.0, 1.0) - if *agrees { 1.0 } else { 0.0 };
        sum + gap * gap
    }) / all;
    let edges = [0.0, 0.5, 0.7, 0.85, 1.000_000_1];
    let bins: Vec<CertaintyBin> = edges
        .iter()
        .zip(&edges[1..])
        .map(|(from, to)| {
            let inside: Vec<&(f64, bool)> = rated.iter().filter(|(s, _)| s >= from && s < to).collect();
            let n = double_of(inside.len());
            let mean = |sum: f64| if inside.is_empty() { 0.0 } else { sum / n };
            CertaintyBin {
                from: *from,
                to: if *to > 1.0 { 1.0 } else { *to },
                n: inside.len(),
                said: mean(inside.iter().fold(0.0, |sum, (s, _)| sum + s)),
                agreed: mean(double_of(inside.iter().filter(|(_, agrees)| *agrees).count())),
            }
        })
        .collect();
    let ece = bins.iter().fold(0.0, |sum, b| sum + double_of(b.n) / all * (b.said - b.agreed).abs());
    Calibration { n: rated.len(), brier, ece, bins }
}

/// `Trust.drift(pairs)`: exact matches seen against held-out blind.
#[must_use]
pub fn drift(pairs: &[JudgedPair]) -> SeenDrift {
    let same = |of: &dyn Fn(&JudgedPair) -> bool| {
        let among: Vec<&JudgedPair> = pairs.iter().filter(|p| of(p)).collect();
        let same = among.iter().filter(|p| p.same()).count();
        (among.len(), (!among.is_empty()).then(|| double_of(same) / double_of(among.len())))
    };
    let (seen, same_seen) = same(&JudgedPair::seen);
    let (blind, same_blind) = same(&JudgedPair::counts);
    SeenDrift { seen, same_seen, blind, same_blind }
}

fn sorted(cards: &[i32]) -> Vec<i32> {
    let mut out = cards.to_vec();
    out.sort_unstable();
    out
}

/// `Trust.selfAgreement(trials)`: the person's agreement with themselves on hands shown again, and how many: the ceiling
/// any judge meets.
#[must_use]
pub fn self_agreement(trials: &[StoredTrial]) -> Option<(f64, usize)> {
    let blind: Vec<&StoredTrial> =
        trials.iter().filter(|t| t.blind() && t.kind == RATE && t.answer.is_some()).collect();
    let (mut n, mut k) = (0, 0);
    for r in blind.iter().filter(|t| t.reason == "repeat") {
        let first = blind.iter().find(|t| {
            t.at < r.at
                && t.stratum == r.stratum
                && sorted(&t.hand) == sorted(&r.hand)
                && t.opponent.as_deref().map(sorted) == r.opponent.as_deref().map(sorted)
        });
        let Some(first) = first else { continue };
        let (Some(a), Some(b)) = (answer_named(first.answer.as_deref()), answer_named(r.answer.as_deref())) else {
            continue;
        };
        n += 1;
        k += usize::from(agrees(a, b));
    }
    (n > 0).then(|| (double_of(k) / double_of(n), n))
}

/// `Trust.route(state, kind, sure, random)`: to the person unless Ai has earned the kind and is sure; then to Ai alone,
/// some of them back to the person blind.
pub fn route(state: &TrustState, kind: Option<&str>, sure: Option<f64>, random: &mut Random) -> Route {
    let earned = state.kind(kind).filter(|k| k.open && sure.unwrap_or(0.0) >= state.settings.sure);
    match earned.filter(|_| state.settings.solo) {
        None => Route::Person,
        Some(k) if random.next_double() < audit_rate(k.solo + k.audits) => Route::Audit,
        Some(_) => Route::Solo,
    }
}

/// `Trust.auditRate(soloSoFar)`.
#[must_use]
pub fn audit_rate(solo_so_far: usize) -> f64 {
    if solo_so_far < EARLY { EARLY_RATE } else { AUDIT_RATE }
}

/// Whole percent, cut down.
fn pct(x: f64) -> String {
    format!("{}%", double_to_int(x * 100.0))
}

fn fmt(x: f64) -> String {
    let whole = double_to_int(x);
    if x.to_bits() == double(whole).to_bits() {
        whole.to_string()
    } else {
        double_to_string(double(double_to_int(x * 10.0)) / 10.0)
    }
}

/// `TrustRefresh.EVERY`: answers of Ai's before the panel's state is read again.
pub const REFRESH_EVERY: i32 = 10;

/// `TrustRefresh.due(audit, since)`.
#[must_use]
pub fn refresh_due(audit: bool, since: i32) -> bool {
    audit || since >= REFRESH_EVERY
}

/// `SoloHands.offered(p)`: never a plain shuffled hand, which is the random-hands check's sample.
#[must_use]
pub fn offered_alone(p: &Proposal) -> bool {
    p.reason() != Reason::Plain
}
