//! `core/shootout/store/ShootoutLog.kt`: one file of trials, every answer kept as it was given, and what the person may
//! change of it. Read forgivingly: a trial that will not read is dropped alone.

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;
use crate::shootout::bench::shootout_reasons;
use crate::shootout::model::trial::Answer;

/// `StoredTrial.RATE`.
pub const RATE: &str = "rate";
/// `StoredTrial.COMPARE`.
pub const COMPARE: &str = "compare";
/// `StoredTrial.LEFT`.
pub const LEFT: &str = "left";
/// `StoredTrial.RIGHT`.
pub const RIGHT: &str = "right";
/// `StoredTrial.PERSON`.
pub const PERSON: &str = "person";
/// `StoredTrial.AI`.
pub const AI: &str = "ai";
/// `ShootoutLog.VERSION`.
pub const VERSION: i32 = 1;

kotlinx_class! {
    /// `PlanPrints`: the two siding plans a sided trial was dealt under, as fingerprints.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PlanPrints {
        /// Yours.
        "mine" => pub mine: String = String::new(),
        /// Theirs.
        "theirs" => pub theirs: String = String::new(),
    }
}

kotlinx_class! {
    /// `AiVerdict`: Ai's answer to a trial, and what it had been shown.
    #[derive(Debug, Clone, PartialEq)]
    pub struct AiVerdict {
        /// A rating's answer.
        "answer" => pub answer: Option<String> = None,
        /// A comparison's.
        "prefer" => pub prefer: Option<String> = None,
        /// How sure it said it was.
        "sure" => pub sure: Option<f64> = None,
        /// Its reason.
        "why" => pub why: Option<String> = None,
        /// The model that answered.
        "model" => pub model: Option<String> = None,
        /// The person's trials it was shown.
        "examples" => pub examples: Vec<String> = Vec::new(),
        /// The rubric it was shown, by its hash.
        "rubric" => pub rubric: Option<String> = None,
        /// The fit's win chance it was shown.
        "predicted" => pub predicted: Option<f64> = None,
        /// The kind of hand.
        "kind" => pub kind: Option<String> = None,
        /// The decks it answered on.
        "print" => pub print: Option<String> = None,
        /// When it was asked.
        "asked" => pub asked: Option<i64> = None,
        /// The question it would ask the person.
        "question" => pub question: Option<String> = None,
        /// When the rubric it was shown last changed.
        "rubricAt" => pub rubric_at: Option<i64> = None,
    }
}

impl Default for AiVerdict {
    fn default() -> Self {
        kotlinx::constant("{}")
    }
}

kotlinx_class! {
    /// `StoredTrial`: one answered trial, its hands as passcodes, one a copy.
    #[derive(Debug, Clone, PartialEq)]
    pub struct StoredTrial {
        /// Unique within its file.
        "id" => pub id: String,
        /// When it was answered.
        "at" => pub at: i64 = 0,
        /// The stratum's name.
        "stratum" => pub stratum: String,
        /// [`RATE`] or [`COMPARE`].
        "kind" => pub kind: String = RATE.to_string(),
        /// A rating's hand.
        "hand" => pub hand: Vec<i32> = Vec::new(),
        /// A comparison's left hand.
        "left" => pub left: Vec<i32> = Vec::new(),
        /// Its right.
        "right" => pub right: Vec<i32> = Vec::new(),
        /// The opponent's hand, in a matchup.
        "opponent" => pub opponent: Option<Vec<i32>> = None,
        /// A rating's answer.
        "answer" => pub answer: Option<String> = None,
        /// A comparison's: [`LEFT`] or [`RIGHT`].
        "prefer" => pub prefer: Option<String> = None,
        /// Who answered.
        "judge" => pub judge: String = PERSON.to_string(),
        /// The person had seen Ai's answer first.
        "sawAi" => pub saw_ai: bool = false,
        /// Ai's answer to it.
        "ai" => pub ai: Option<AiVerdict> = None,
        /// Why the picker showed it.
        "reason" => pub reason: String = "chosen".to_string(),
        /// The plans a sided trial was dealt under.
        "plans" => pub plans: Option<PlanPrints> = None,
        /// How long the answer took.
        "ms" => pub ms: Option<i64> = None,
        /// The session.
        "session" => pub session: Option<String> = None,
        /// The card the person said decided it.
        "decisive" => pub decisive: Option<i32> = None,
        /// The person's reasons.
        "tags" => pub tags: Vec<String> = Vec::new(),
        /// A note.
        "note" => pub note: Option<String> = None,
        /// The person's trial an answer of Ai's is to.
        "of" => pub of: Option<String> = None,
        /// How the answer was given (`TeachModes`).
        "mode" => pub mode: Option<String> = None,
        /// Your turn's draw as shown.
        "turnDraw" => pub turn_draw: Option<i32> = None,
        /// Theirs.
        "theirTurnDraw" => pub their_turn_draw: Option<i32> = None,
        /// Cards turned up for your draws by effects.
        "drew" => pub drew: Vec<i32> = Vec::new(),
        /// For theirs.
        "theyDrew" => pub they_drew: Vec<i32> = Vec::new(),
        /// The one of the hand dealt sixth, rated as the draw.
        "sixth" => pub sixth: Option<i32> = None,
        /// A comparison's left hand's.
        "leftSixth" => pub left_sixth: Option<i32> = None,
        /// Its right hand's.
        "rightSixth" => pub right_sixth: Option<i32> = None,
        /// When the person changed the answer.
        "adjusted" => pub adjusted: Option<i64> = None,
        /// The answer as first given.
        "first" => pub first: Option<String> = None,
        /// The deck's print when it was answered.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// The chance the model gave an answer that surprised it.
        "surprised" => pub surprised: Option<f64> = None,
    }
}

impl StoredTrial {
    /// `StoredTrial(id, stratum = …)`: everything else at its default.
    #[must_use]
    pub fn new(id: impl Into<String>, stratum: impl Into<String>) -> Self {
        let blank: Self = kotlinx::constant(r#"{"id":"","stratum":""}"#);
        Self { id: id.into(), stratum: stratum.into(), ..blank }
    }

    /// `hands`: every hand of yours it shows.
    #[must_use]
    pub fn hands(&self) -> Vec<&[i32]> {
        if self.kind == COMPARE { vec![&self.left, &self.right] } else { vec![&self.hand] }
    }

    /// Each hand of yours it shows, with the turn's draw it names.
    pub(crate) fn dealt(&self) -> Vec<(&[i32], Option<i32>)> {
        if self.kind == COMPARE {
            vec![(&self.left, self.left_sixth), (&self.right, self.right_sixth)]
        } else {
            vec![(&self.hand, self.sixth)]
        }
    }

    /// `holds(card)`.
    #[must_use]
    pub fn holds(&self, card: i32) -> bool {
        self.hands().iter().any(|h| h.contains(&card))
    }

    /// `holdsBoth(a, b)`: in one hand.
    #[must_use]
    pub fn holds_both(&self, a: i32, b: i32) -> bool {
        self.hands().iter().any(|h| h.contains(&a) && h.contains(&b))
    }

    /// `given`: the answer as it stands.
    #[must_use]
    pub fn given(&self) -> Option<&str> {
        if self.kind == COMPARE { self.prefer.as_deref() } else { self.answer.as_deref() }
    }

    /// `blind`: the person's own answer, Ai's not seen: the reference judge.
    #[must_use]
    pub fn blind(&self) -> bool {
        self.judge == PERSON && !self.saw_ai
    }
}

kotlinx_class! {
    /// `TrialNote`: the person's note on a trial, kept beside the trials.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrialNote {
        /// The trial.
        "trial" => pub trial: String,
        /// The words.
        "text" => pub text: String,
        /// When.
        "at" => pub at: i64 = 0,
        /// Ai's question it answers.
        "question" => pub question: Option<String> = None,
    }
}

kotlinx_class! {
    /// `TrustSettings`: how far the person trusts Ai on this matchup.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct TrustSettings {
        /// The bar the bottom of its agreement range must clear.
        "bar" => pub bar: f64 = 0.9,
        /// How sure it must say it is.
        "sure" => pub sure: f64 = 0.8,
        /// Whether it may judge alone.
        "solo" => pub solo: bool = false,
    }
}

impl Default for TrustSettings {
    fn default() -> Self {
        Self { bar: 0.9, sure: 0.8, solo: false }
    }
}

kotlinx_class! {
    /// `VersusPick`: card against card's two cards, as canonical passcodes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct VersusPick {
        /// The deck's.
        "card" => pub card: i32,
        /// The one in its place.
        "substitute" => pub substitute: i32,
    }
}

kotlinx_class! {
    /// `ShootoutLog`: one file of trials.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ShootoutLog {
        /// The format's version.
        "version" => pub version: i32 = VERSION,
        /// The deck's id.
        "deck" => pub deck: String,
        /// The opponent deck's id.
        "opponent" => pub opponent: Option<String> = None,
        /// Its name when last seen.
        "opponentName" => pub opponent_name: Option<String> = None,
        /// The trials.
        "trials" => pub trials: Vec<StoredTrial> = Vec::new(),
        /// The person's notes on them.
        "notes" => pub notes: Vec<TrialNote> = Vec::new(),
        /// The gate's settings; none is the defaults.
        "trust" => pub trust: Option<TrustSettings> = None,
        /// The two cards a card-against-card log compares.
        "versus" => pub versus: Option<VersusPick> = None,
    }
}

/// `Erasure`: trials erased, each with the place it stood in, and the notes on them.
#[derive(Debug, Clone, PartialEq)]
pub struct Erasure {
    /// The log without them.
    pub log: ShootoutLog,
    /// What went.
    pub trials: Vec<(usize, StoredTrial)>,
    /// Their notes.
    pub notes: Vec<TrialNote>,
}

impl Erasure {
    /// `hands`: how many of the person's went.
    #[must_use]
    pub fn hands(&self) -> usize {
        self.trials.iter().filter(|(_, t)| t.judge == PERSON).count()
    }
}

impl ShootoutLog {
    /// Every hand that was judged, once: an answer of Ai's to a hand of the person's is another answer and no other hand (B1759).
    pub(crate) fn hands(&self) -> Vec<StoredTrial> {
        let ids: HashSet<&str> = self.trials.iter().map(|t| t.id.as_str()).collect();
        let again = |t: &StoredTrial| t.judge == AI && t.of.as_deref().is_some_and(|of| ids.contains(of));
        self.trials.iter().filter(|t| !again(t)).cloned().collect()
    }

    /// `ShootoutLog(deck = …)`.
    #[must_use]
    pub fn new(deck: impl Into<String>) -> Self {
        Self {
            version: VERSION,
            deck: deck.into(),
            opponent: None,
            opponent_name: None,
            trials: Vec::new(),
            notes: Vec::new(),
            trust: None,
            versus: None,
        }
    }

    /// `plus(trial)`.
    #[must_use]
    pub fn plus(&self, trial: StoredTrial) -> Self {
        let mut out = self.clone();
        out.trials.push(trial);
        out
    }

    /// The person's trial `id`, if the first with that id is theirs.
    fn mine(&self, id: &str) -> Option<usize> {
        self.trials.iter().position(|t| t.id == id).filter(|i| self.trials[*i].judge == PERSON)
    }

    fn with(&self, at: usize, trial: StoredTrial) -> Self {
        let mut out = self.clone();
        out.trials[at] = trial;
        out
    }

    /// `adjusted(id, to, at)`: the person's answer changed, the first one kept, and a reason that
    /// spoke for it alone gone with it; one changed once Ai had answered the
    /// hand counts from then on as given having seen Ai's.
    #[must_use]
    pub fn adjusted(&self, id: &str, to: &str, at: i64) -> Option<Self> {
        let i = self.mine(id)?;
        let t = &self.trials[i];
        let compare = t.kind == COMPARE;
        let valid = if compare { to == LEFT || to == RIGHT } else { Answer::ENTRIES.iter().any(|a| a.name() == to) };
        if !valid {
            return None;
        }
        if t.given() == Some(to) {
            return Some(self.clone());
        }
        let answered = t.ai.is_some() || self.trials.iter().any(|a| a.judge == AI && a.of.as_deref() == Some(id));
        let named = |name: Option<&str>| Answer::ENTRIES.into_iter().find(|a| Some(a.name()) == name);
        let mut next = StoredTrial {
            adjusted: Some(at),
            tags: shootout_reasons::after_change(&t.tags, named(t.given()), named(Some(to))),
            first: t.first.clone().or_else(|| t.given().map(ToString::to_string)),
            saw_ai: t.saw_ai || answered,
            ..t.clone()
        };
        *(if compare { &mut next.prefer } else { &mut next.answer }) = Some(to.to_string());
        Some(self.with(i, next))
    }

    /// `marked(id, tags, decisive)`: the person's reasons, the answer never touched.
    #[must_use]
    pub fn marked(&self, id: &str, tags: &[String], decisive: Option<i32>) -> Option<Self> {
        let i = self.mine(id)?;
        let t = &self.trials[i];
        let next = StoredTrial {
            tags: shootout_reasons::clean(tags),
            decisive: decisive.filter(|d| t.holds(*d)),
            ..t.clone()
        };
        Some(self.with(i, next))
    }

    /// `erased(ids)`: with the trials go the notes on them and Ai's answers to them.
    #[must_use]
    pub fn erased(&self, ids: &[&str]) -> Erasure {
        let goes =
            |t: &StoredTrial| ids.contains(&t.id.as_str()) || t.of.as_deref().is_some_and(|of| ids.contains(&of));
        let trials: Vec<(usize, StoredTrial)> =
            self.trials.iter().enumerate().filter(|(_, t)| goes(t)).map(|(i, t)| (i, t.clone())).collect();
        let on_gone = |n: &TrialNote| trials.iter().any(|(_, t)| t.id == n.trial);
        let (notes, kept) = self.notes.iter().cloned().partition(on_gone);
        let log =
            Self { trials: self.trials.iter().filter(|t| !goes(t)).cloned().collect(), notes: kept, ..self.clone() };
        Erasure { log, trials, notes }
    }

    /// `restored(e)`: an erasure's trials back in their places, one already there again left.
    #[must_use]
    pub fn restored(&self, e: &Erasure) -> Self {
        let mut out = self.clone();
        for (i, t) in e.trials.iter().filter(|(_, t)| !self.trials.iter().any(|here| here.id == t.id)) {
            out.trials.insert((*i).min(out.trials.len()), t.clone());
        }
        out.notes.extend(e.notes.iter().filter(|n| !self.notes.contains(n)).cloned());
        out
    }

    /// `joined(base, theirs, erased)`: this log and `theirs`, both changed since `base`, as one (B681). A hand judged on either
    /// side is kept; one that only one side answered again, marked or erased is as that side left it; one that both changed
    /// goes to the answer changed last. `erased` is whether a hand missing from `theirs` was erased there.
    #[must_use]
    pub fn joined(&self, base: Option<&Self>, theirs: &Self, erased: bool) -> Self {
        let was = by_id(base.map_or(&[], |b| &b.trials));
        let (here, there) = (by_id(&self.trials), by_id(&theirs.trials));
        let known = || here.keys().chain(there.keys().filter(|id| !here.contains_key(*id))).copied();
        let left = |id: &str| {
            let (b, m, t) = (was.get(id), here.get(id), there.get(id));
            match (m, t) {
                (None, _) => t.filter(|_| t != b),
                (_, None) => m.filter(|_| !erased || m != b),
                (Some(mine), Some(other)) => match () {
                    () if m == t || t == b => m,
                    () if m == b => t,
                    () => Some(if last(mine, other) == Ordering::Less { other } else { mine }),
                },
            }
            .copied()
        };
        let mut left: Vec<&StoredTrial> = known().filter_map(left).collect();
        left.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| kotlin::compare(&a.id, &b.id)));
        // An answer of Ai's, or a note, to a hand that was erased has nothing left to be about.
        let ids: HashSet<&str> = left.iter().map(|t| t.id.as_str()).collect();
        let ever = |id: &str| was.contains_key(id) || here.contains_key(id) || there.contains_key(id);
        let about = |t: &&StoredTrial| t.of.as_deref().is_none_or(|of| ids.contains(of) || !ever(of));
        let trials: Vec<StoredTrial> = left.iter().copied().filter(about).cloned().collect();
        let stays = |id: &str| !ever(id) || trials.iter().any(|t| t.id == id);
        let old = |n: &TrialNote| base.is_some_and(|b| b.notes.contains(n));
        let mut notes: Vec<TrialNote> = Vec::new();
        for n in self.notes.iter().chain(&theirs.notes) {
            let both = self.notes.contains(n) && (!erased || theirs.notes.contains(n));
            if stays(&n.trial) && (!old(n) || both) && !notes.contains(n) {
                notes.push(n.clone());
            }
        }
        notes.sort_by(|a, b| {
            let trial = || kotlin::compare(&a.trial, &b.trial);
            a.at.cmp(&b.at).then_with(trial).then_with(|| kotlin::compare(&a.text, &b.text))
        });
        let name = |of: &Self| of.opponent_name.clone();
        let said = |t: &TrustSettings| kotlinx::encode(t, &CODEC).unwrap_or_default();
        Self {
            version: self.version.max(theirs.version),
            opponent_name: either(base.and_then(|b| b.opponent_name.as_ref()), name(self), name(theirs), Clone::clone),
            trials,
            notes,
            trust: either(base.and_then(|b| b.trust.as_ref()), self.trust, theirs.trust, said),
            ..self.clone()
        }
    }

    /// `notesOn(trial)`, oldest first.
    #[must_use]
    pub fn notes_on(&self, trial: &str) -> Vec<&TrialNote> {
        self.notes.iter().filter(|n| n.trial == trial).collect()
    }

    /// `trusted`: the trust settings, the defaults when none were chosen.
    #[must_use]
    pub fn trusted(&self) -> TrustSettings {
        self.trust.unwrap_or_default()
    }
}

/// The trials by their ids.
fn by_id(trials: &[StoredTrial]) -> HashMap<&str, &StoredTrial> {
    trials.iter().map(|t| (t.id.as_str(), t)).collect()
}

/// Which of two answers to a hand was changed last; of two changed at once, the one whose words come last.
fn last(mine: &StoredTrial, theirs: &StoredTrial) -> Ordering {
    let words = |t: &StoredTrial| kotlinx::encode(t, &CODEC).unwrap_or_default();
    let changed = |t: &StoredTrial| t.adjusted.unwrap_or(0);
    changed(mine).cmp(&changed(theirs)).then_with(|| kotlin::compare(&words(mine), &words(theirs)))
}

/// A setting three ways: the side that changed it, and of two that did the one whose words come last.
fn either<T: PartialEq>(
    base: Option<&T>,
    mine: Option<T>,
    theirs: Option<T>,
    words: impl Fn(&T) -> String,
) -> Option<T> {
    if mine.as_ref() == base {
        return theirs;
    }
    if theirs.as_ref() == base {
        return mine;
    }
    match (mine, theirs) {
        (Some(m), Some(t)) => Some(if kotlin::compare(&words(&m), &words(&t)) == Ordering::Less { t } else { m }),
        (m, t) => m.or(t),
    }
}

/// `ShootoutCodec.json`: forgiving, defaults and nulls left out.
pub const CODEC: Config = Config {
    ignore_unknown_keys: true,
    is_lenient: true,
    coerce_input_values: true,
    explicit_nulls: false,
    ..Config::DEFAULT
};

/// `ShootoutCodec.encode(log)`.
///
/// # Errors
///
/// A number that is not finite.
pub fn encode(log: &ShootoutLog) -> Result<String, Failure> {
    kotlinx::encode(log, &CODEC)
}

/// `ShootoutCodec.decode(text)`: none when it is not a log at all.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<ShootoutLog> {
    let text = text.filter(|t| !kotlin::is_blank(t))?;
    let Ok(Element::Object(root)) = json::parse(text) else { return None };
    let words = |key: &str| match root.get(key) {
        Some(Element::Primitive { content, is_string: true }) => Some(content.clone()),
        _ => None,
    };
    Some(ShootoutLog {
        version: root.get("version").and_then(Element::int_or_null).unwrap_or(VERSION),
        deck: words("deck")?,
        opponent: words("opponent"),
        opponent_name: words("opponentName"),
        trials: each(&root, "trials"),
        notes: each(&root, "notes"),
        trust: one(&root, "trust"),
        versus: one(&root, "versus"),
    })
}

/// A list's entries that read, the rest dropped alone.
fn each<T: Typed>(root: &Object, key: &str) -> Vec<T> {
    match root.get(key) {
        Some(Element::Array(items)) => items.iter().filter_map(|e| kotlinx::from_tree(e, &CODEC).ok()).collect(),
        _ => Vec::new(),
    }
}

fn one<T: Typed>(root: &Object, key: &str) -> Option<T> {
    root.get(key).and_then(|e| kotlinx::from_tree(e, &CODEC).ok())
}
