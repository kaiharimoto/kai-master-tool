//! `core/ai/swarm/keep/KeeperVerdict.kt`: the advisor's one tool, accepted once a draft and of a fixed shape. Anything else is a
//! Hold, and nothing in free text is ever read for a verdict.
//!
//! Parity lane: `swarm-keep`.

use std::sync::LazyLock;

use super::draft::Who;
use crate::ai::take;
use crate::ai::tool_spec::{self, ToolGroup, ToolSpec, schema};
use crate::json::Object;
use crate::kotlin::{self, java_hash_map::in_java_order};
use crate::kotlinx::Map;
use crate::{kotlinx_class, kotlinx_enum};

kotlinx_enum! {
    /// `Outcome`: the advisor's answer on one draft.
    pub enum Outcome {
        /// `KEEP`.
        Keep = "KEEP",
        /// `UNDO`.
        Undo = "UNDO",
        /// `HOLD`.
        Hold = "HOLD",
    }
}

impl Outcome {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Undo => "undo",
            Self::Hold => "hold",
        }
    }
}

kotlinx_class! {
    /// `Verdict`: one keeper's, as code read it; `void` says why it was read as a Hold whatever it said.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Verdict {
        /// What it comes to.
        "outcome" => pub outcome: Outcome,
        /// How sure it is, 1 to 5.
        "sure" => pub sure: i32 = 0,
        /// Its reasons, for the person and no prompt.
        "reasons" => pub reasons: Vec<String> = Vec::new(),
        /// The runs and proofs it relied on.
        "relied" => pub relied: Vec<String> = Vec::new(),
        /// What it said of each item the draft may contradict.
        "contradicts" => pub contradicts: Map<String, bool> = Map::default(),
        /// Why it was read as a Hold.
        "void" => pub void: String = String::new(),
        /// Who said it.
        "keeper" => pub keeper: Who = Who::default(),
        /// The label a three-way pick kept.
        "pick" => pub pick: String = String::new(),
    }
}

/// `KeeperVerdict.TOOL`.
pub const TOOL: &str = "swarm_verdict";
/// `KeeperVerdict.UNREAD`.
pub const UNREAD: &str = "the advisor's answer could not be read";
/// `KeeperVerdict.ONE_MAKER`: why a single maker's Keep of an outside-sourced draft waits, and what lets drafts through.
pub const ONE_MAKER: &str = "It read from outside the app, and every advisor here is of one maker: an outside-sourced draft needs two advisors of different makers to keep it. None is marked so while Reaching outside the app is Off in Settings › Assistant › Permissions";
/// `KeeperVerdict.MOST_REASONS`.
pub const MOST_REASONS: usize = 4;
/// `KeeperVerdict.REASON_CHARS`.
pub const REASON_CHARS: usize = 300;

/// `KeeperVerdict.SPEC`.
pub static SPEC: LazyLock<ToolSpec> = LazyLock::new(|| {
    let input = schema(|s| {
        s.string("draft", "The draft's id, as the brief gives it", true);
        s.enumeration("verdict", "keep, undo or hold", &["keep", "undo", "hold"], true);
        s.integer("sure", "How sure you are, 1 (a guess) to 5 (certain)", true, Some(1), Some(5));
        let reasons = format!("Up to {MOST_REASONS} reasons, each a sentence the person will read");
        s.strings("reasons", &reasons, true, None);
        s.strings("relied", "The run and proof ids from the brief your verdict rests on", false, None);
        s.objects(
            "contradicts",
            "One answer for every item the brief lists under 'May contradict the person'",
            false,
            |o| {
                o.string("id", "The item's id", true);
                o.enumeration("answer", "yes if the draft contradicts it, else no", &["yes", "no"], true);
            },
        );
        s.enumeration(
            "pick",
            "Only when the brief shows three drafts: the one to keep, or none",
            &["A", "B", "C", "none"],
            false,
        );
    });
    ToolSpec {
        phase: 3,
        ..ToolSpec::new(
            TOOL,
            "Your verdict on the draft in the brief: keep it, undo it, or hold it for the person. One call; nothing else is yours to do.",
            input,
            ToolGroup::Meta,
        )
    }
});

/// `KeeperVerdict.Facts`: the brief a verdict is checked against.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Facts {
    /// The draft's id.
    pub draft: String,
    /// The runs and proofs the brief listed.
    pub refs: Vec<String>,
    /// The items it may contradict, every one to be answered.
    pub candidates: Vec<String>,
    /// Whether a passing run settles a contradiction.
    pub settled: bool,
}

fn word<'a>(call: &'a Object, key: &str) -> Option<&'a str> {
    tool_spec::string(call, key).map(kotlin::trim)
}

/// `KeeperVerdict.read(calls, facts, keeper)`: what every call the keeper made comes to.
#[must_use]
pub fn read(calls: &[Object], facts: &Facts, keeper: &Who) -> Verdict {
    let said = Verdict {
        outcome: Outcome::Hold,
        sure: 0,
        reasons: Vec::new(),
        relied: Vec::new(),
        contradicts: Map::default(),
        void: String::new(),
        keeper: keeper.clone(),
        pick: String::new(),
    };
    let unread = |why: &str| Verdict { void: format!("{UNREAD}{why}"), ..said.clone() };
    let call = match calls {
        [] => return unread(""),
        [call] => call,
        _ => return unread(": it answered more than once"),
    };
    if word(call, "draft") != Some(facts.draft.as_str()) {
        return unread(": it named another draft");
    }
    let outcome = match word(call, "verdict").map(kotlin::lowercase).as_deref() {
        Some("keep") => Outcome::Keep,
        Some("undo") => Outcome::Undo,
        Some("hold") => Outcome::Hold,
        _ => return unread(": no verdict"),
    };
    let Some(sure) = tool_spec::int(call, "sure").filter(|n| (1..=5).contains(n)) else {
        return unread(": no sureness from 1 to 5");
    };
    let trimmed = |key: &str| tool_spec::strings(call, key).into_iter().map(|s| kotlin::trim(&s).to_string());
    let reasons = trimmed("reasons").map(|r| take(&r, REASON_CHARS)).filter(|r| !r.is_empty()).take(MOST_REASONS);
    let mut v = Verdict {
        outcome,
        sure,
        reasons: reasons.collect(),
        relied: trimmed("relied").filter(|r| !r.is_empty()).collect(),
        pick: word(call, "pick").map(kotlin::uppercase).unwrap_or_default(),
        ..said
    };
    let held = |v: Verdict, why: String| Verdict { outcome: Outcome::Hold, void: why, ..v };
    if let Some(other) = v.relied.iter().find(|r| !facts.refs.contains(r)) {
        let why = format!("it relied on {other}, which is not this draft's");
        return held(v, why);
    }
    let mut answers: Vec<(String, bool)> = Vec::new();
    for o in tool_spec::objects(call, "contradicts") {
        let Some(id) = word(o, "id") else { continue };
        let yes = match word(o, "answer").map(kotlin::lowercase).as_deref() {
            Some("yes") => true,
            Some("no") => false,
            _ => continue,
        };
        match answers.iter_mut().find(|(was, _)| was == id) {
            Some((_, answer)) => *answer = yes,
            None => answers.push((id.to_string(), yes)),
        }
    }
    let answers = in_java_order(answers);
    let unanswered = facts.candidates.iter().find(|c| !answers.iter().any(|(id, _)| id == *c));
    v.contradicts = Map(answers.iter().filter(|(id, _)| facts.candidates.contains(id)).cloned().collect());
    if let Some(id) = unanswered {
        return held(v, format!("it did not say whether the draft contradicts {id}"));
    }
    // A contradiction of the person's own words that no run settles is theirs to decide.
    if v.contradicts.0.iter().any(|(_, yes)| *yes) && !facts.settled {
        return held(v, "it contradicts the person's own words and no run settles it".to_string());
    }
    if outcome == Outcome::Keep && sure <= 2 {
        return held(v, format!("a keep at sureness {sure} is read as a hold"));
    }
    v
}

/// `KeeperVerdict.combine(verdicts, outside)`: two keepers on an outside-sourced draft: both must keep, a split holds, any Hold
/// holds. One keeper's verdict is itself, but for a Keep of a draft that read from outside: that waits for the person.
#[must_use]
pub fn combine(verdicts: &[Verdict], outside: bool) -> (Outcome, String) {
    match verdicts {
        [] => (Outcome::Hold, UNREAD.to_string()),
        [one] if outside && one.outcome == Outcome::Keep => (Outcome::Hold, ONE_MAKER.to_string()),
        [one] => (one.outcome, one.void.clone()),
        [first, ..] => {
            if verdicts.iter().any(|v| v.outcome == Outcome::Hold) {
                let void = verdicts.iter().find(|v| !kotlin::is_blank(&v.void)).map(|v| v.void.clone());
                (Outcome::Hold, void.unwrap_or_else(|| "an advisor held it".to_string()))
            } else if verdicts.iter().any(|v| v.outcome != first.outcome) {
                (Outcome::Hold, "the two advisors split".to_string())
            } else {
                (first.outcome, String::new())
            }
        }
    }
}
