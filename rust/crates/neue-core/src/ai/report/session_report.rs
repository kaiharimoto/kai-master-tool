//! `core/ai/report/SessionReport.kt`: what one Fine Tuning session came to, every report filed for a deck
//! (`reports/<deck>.json`), what Ai asked in a session, and `GuideDoc`, a deck's guide (or the person's profile) sorted
//! under its sections by the label each entry begins with.
//!
//! A deck's reports are a person's data. Kotlin reads a list with one bad report as no reports, and writes back only the
//! fields it knows; so does this.
//!
//! Parity lanes: `session-report`; `ai-memory` for the labels.

use std::sync::LazyLock;

use super::report_measures::Measured;
use crate::ai::chat::{ChatTurn, Part};
use crate::ai::memory::ai_memory;
use crate::json::Element;
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

kotlinx_class! {
    /// `SessionReport.Asked`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Asked {
        /// What Ai asked.
        "question" => pub question: String,
        /// What came back.
        "answer" => pub answer: String,
    }
}

kotlinx_class! {
    /// `SessionReport`: the three scores are Ai's own estimate, 0 to 100.
    #[derive(Debug, Clone, PartialEq)]
    pub struct SessionReport {
        /// The deck.
        "deckId" => pub deck_id: String,
        /// Its name.
        "deckName" => pub deck_name: String,
        /// When it was filed, epoch ms.
        "at" => pub at: i64,
        /// Which kind of session, one of [`MODES`].
        "mode" => pub mode: String,
        /// How hard it worked.
        "intensity" => pub intensity: String = String::new(),
        /// What it came to.
        "summary" => pub summary: String = String::new(),
        /// What it learned.
        "learned" => pub learned: Vec<String> = Vec::new(),
        /// What it would change.
        "insights" => pub insights: Vec<String> = Vec::new(),
        /// What is still open.
        "openQuestions" => pub open_questions: Vec<String> = Vec::new(),
        /// How well it knows the deck.
        "understanding" => pub understanding: i32 = 0,
        /// How well it could pilot it.
        "playing" => pub playing: i32 = 0,
        /// The mirror matches it expects to win.
        "mirror" => pub mirror: i32 = 0,
        /// Why the scores are what they are.
        "why" => pub why: String = String::new(),
        /// What it asked, and the answers.
        "questions" => pub questions: Vec<Asked> = Vec::new(),
        /// When the session began.
        "startedAt" => pub started_at: i64 = 0,
        /// The deck's print when it was filed.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// What had measured it, counted by the app.
        "measured" => pub measured: Vec<Measured> = Vec::new(),
        /// The matchup it studied with the deck.
        "against" => pub against: String = String::new(),
    }
}

/// `SessionReport.TAUGHT`.
pub const TAUGHT: &str = "tune";
/// `SessionReport.STUDIED`.
pub const STUDIED: &str = "study";
/// `SessionReport.PRINCIPLES`.
pub const PRINCIPLES: &str = "principles";
/// `SessionReport.MODES`.
pub const MODES: &[&str] = &[TAUGHT, STUDIED, PRINCIPLES];

/// `SessionReport.modeWords(mode)`.
#[must_use]
pub fn mode_words(mode: &str) -> &'static str {
    match mode {
        TAUGHT => "Taught by you",
        STUDIED => "Studied from the cards and online",
        PRINCIPLES => "Learned from first principles",
        _ => "Fine Tuning",
    }
}

/// `SessionReport.score(raw)`: what a model sent, clamped; only a fraction strictly between 0 and 1 is a share.
#[must_use]
pub fn score(raw: Option<f64>) -> i32 {
    let value = raw.filter(|v| !v.is_nan()).unwrap_or(0.0);
    let percent = if value > 0.0 && value < 1.0 { value * 100.0 } else { value };
    i32::try_from(kotlin::round_to_long(percent.clamp(0.0, 100.0))).unwrap_or(0)
}

impl SessionReport {
    /// `minutes`: how long the session took, 0 when it is not known.
    #[must_use]
    pub fn minutes(&self) -> i32 {
        if self.started_at <= 0 || self.at <= self.started_at {
            return 0;
        }
        // `Long.toInt()`, which keeps the low half.
        let minutes = (self.at.wrapping_sub(self.started_at)) / 60_000;
        i32::try_from(minutes & 0xffff_ffff)
            .unwrap_or_else(|_| i32::try_from((minutes & 0xffff_ffff) - 0x1_0000_0000).unwrap_or(0))
    }
}

const JSON: Config = Config {
    ignore_unknown_keys: true,
    coerce_input_values: true,
    encode_defaults: true,
    is_lenient: true,
    ..Config::DEFAULT
};

/// `ReportLog.path(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("reports/{}.json", ai_memory::safe_id(deck_id))
}

/// `ReportLog.read(text)`: oldest first; none when the file does not read.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<SessionReport> {
    read_or_none(text).unwrap_or_default()
}

/// `ReportLog.readOrNull(text)`: the same, none for a file that does not read: for whoever goes on to write it from what it says.
#[must_use]
pub fn read_or_none(text: Option<&str>) -> Option<Vec<SessionReport>> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Some(Vec::new()) };
    let mut out: Vec<SessionReport> = kotlinx::decode(text, &JSON).ok()?;
    out.sort_by_key(|r| r.at);
    Some(out)
}

/// `ReportLog.write(reports)`.
///
/// # Errors
///
/// Never for what the app filed: kotlinx writes every report.
pub fn write(reports: &[SessionReport]) -> Result<String, Failure> {
    let mut all = reports.to_vec();
    all.sort_by_key(|r| r.at);
    kotlinx::encode(&all, &JSON)
}

/// `ReportLog.add(log, report, keep)`: every report kept, or the newest `keep`.
#[must_use]
pub fn add(log: &[SessionReport], report: SessionReport, keep: Option<usize>) -> Vec<SessionReport> {
    let mut all = log.to_vec();
    all.push(report);
    all.sort_by_key(|r| r.at);
    let from = keep.map_or(0, |keep| all.len().saturating_sub(keep));
    all.split_off(from)
}

/// `ReportLog.change(log, latest, of)`: how a score moved since the report before.
#[must_use]
pub fn change(log: &[SessionReport], latest: &SessionReport, of: fn(&SessionReport) -> i32) -> Option<i32> {
    let mut before: Option<&SessionReport> = None;
    for r in log.iter().filter(|r| r.at < latest.at) {
        if before.is_none_or(|b| r.at > b.at) {
            before = Some(r);
        }
    }
    before.map(|b| of(latest).wrapping_sub(of(b)))
}

const ANSWERED: &str = "The person answered: ";

/// `SessionQuestions.of(turns)`: what Ai asked with `ask_user`, and what came back, in order.
#[must_use]
pub fn questions(turns: &[ChatTurn]) -> Vec<Asked> {
    let parts = || turns.iter().flat_map(|t| &t.parts);
    let answer = |id: &str| {
        let of = |p: &Part| match p {
            Part::ToolResult(r) if r.name == "ask_user" && !r.is_error && r.id == id => Some(r.content.clone()),
            _ => None,
        };
        let said = parts().filter_map(of).next_back().unwrap_or_default();
        kotlin::trim(said.strip_prefix(ANSWERED).unwrap_or(&said)).to_string()
    };
    let asked = |p: &Part| {
        let Part::ToolUse(use_) = p else { return None };
        let question = match use_.input.get("question") {
            Some(Element::Object(_) | Element::Array(_)) | None => return None,
            Some(e) => kotlin::trim(e.content().unwrap_or_default()).to_string(),
        };
        (use_.name == "ask_user" && !question.is_empty()).then(|| Asked { question, answer: answer(&use_.id) })
    };
    parts().filter_map(asked).collect()
}

/// `SessionQuestions.reported(turns)`: whether Ai has filed its report already.
#[must_use]
pub fn reported(turns: &[ChatTurn]) -> bool {
    turns.iter().flat_map(|t| &t.parts).any(|p| matches!(p, Part::ToolUse(u) if u.name == "session_report"))
}

/// `GuideDoc.Section`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Section {
    /// Its name.
    pub name: String,
    /// What follows each entry's label.
    pub entries: Vec<String>,
}

/// `GuideDoc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideDoc {
    /// The file's `# ` title.
    pub title: String,
    /// Its sections, in reading order.
    pub sections: Vec<Section>,
}

impl GuideDoc {
    /// `entryCount`.
    #[must_use]
    pub fn entry_count(&self) -> usize {
        self.sections.iter().map(|s| s.entries.len()).sum()
    }

    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entry_count() == 0
    }

    /// `cardMentions()`: the cards named in `[[…]]`, most mentioned first, then by name.
    #[must_use]
    pub fn card_mentions(&self) -> Vec<String> {
        let mut counts: Vec<(String, i32)> = Vec::new();
        for entry in self.sections.iter().flat_map(|s| &s.entries) {
            for m in CARD.find_all(entry) {
                let name = kotlin::trim(m.group(1));
                match counts.iter_mut().find(|(n, _)| n == name) {
                    Some((_, n)) => *n += 1,
                    None if name.is_empty() => {}
                    None => counts.push((name.to_string(), 1)),
                }
            }
        }
        counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| kotlin::compare(&a.0, &b.0)));
        counts.into_iter().map(|(name, _)| name).collect()
    }
}

static CARD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));

/// `GuideDoc.parse(text)`: a deck's guide under its sections.
#[must_use]
pub fn parse(text: Option<&str>) -> GuideDoc {
    parse_with(text, ORDER, ALIASES)
}

/// `GuideDoc.ORDER`: the sections, in reading order.
pub(crate) const ORDER: &[&str] = &[
    "Goals",
    "Game plan",
    "Lines",
    "Connections",
    "Card roles",
    "Weak points",
    "Side deck",
    "Matchups",
    "Insights",
    "Open questions",
    "Sources",
];

const ALIASES: &[(&str, &str)] = &[
    ("goal", "Goals"),
    ("win conditions", "Goals"),
    ("plan", "Game plan"),
    ("combos", "Lines"),
    ("line", "Lines"),
    ("combo", "Lines"),
    ("connection", "Connections"),
    ("pairs", "Connections"),
    ("synergies", "Connections"),
    ("synergy", "Connections"),
    ("interactions", "Connections"),
    ("roles", "Card roles"),
    ("card role", "Card roles"),
    ("weaknesses", "Weak points"),
    ("weak point", "Weak points"),
    ("siding", "Side deck"),
    ("side", "Side deck"),
    ("insight", "Insights"),
    ("questions", "Open questions"),
    ("open question", "Open questions"),
    ("source", "Sources"),
    ("matchup", "Matchups"),
    ("matchups", "Matchups"),
    ("vs", "Matchups"),
    ("versus", "Matchups"),
];

/// `GuideDoc.PROFILE`: the person's profile, by these labels.
pub(crate) const PROFILE: &[&str] = &["Goals", "Preferences", "Workflow", "How you play", "Decks", "Events", "Notes"];

const PROFILE_ALIASES: &[(&str, &str)] = &[
    ("goal", "Goals"),
    ("aims", "Goals"),
    ("preference", "Preferences"),
    ("likes", "Preferences"),
    ("dislikes", "Preferences"),
    ("style", "Preferences"),
    ("workflow", "Workflow"),
    ("process", "Workflow"),
    ("habits", "Workflow"),
    ("routine", "Workflow"),
    ("play", "How you play"),
    ("playstyle", "How you play"),
    ("play style", "How you play"),
    ("skill", "How you play"),
    ("deck", "Decks"),
    ("event", "Events"),
    ("tournaments", "Events"),
    ("schedule", "Events"),
];

/// `GuideDoc.profile(text)`: the person's profile from USER.md, sectioned as [`PROFILE`].
#[must_use]
pub fn profile(text: Option<&str>) -> GuideDoc {
    parse_with(text, PROFILE, PROFILE_ALIASES)
}

fn parse_with(text: Option<&str>, order: &[&str], aliases: &[(&str, &str)]) -> GuideDoc {
    let doc = ai_memory::parse(text.unwrap_or(""));
    let title = doc
        .preamble
        .iter()
        .find(|l| l.starts_with("# "))
        .map(|l| kotlin::trim(&l[2..]).to_string())
        .unwrap_or_default();
    let mut grouped: Vec<(String, Vec<String>)> = Vec::new();
    for entry in &doc.entries {
        let (section, body) = split_with(entry, order, aliases);
        match grouped.iter_mut().find(|(k, _)| *k == section) {
            Some((_, v)) => v.push(body),
            None => grouped.push((section, vec![body])),
        }
    }
    let mut sections: Vec<Section> = order
        .iter()
        .filter_map(|name| {
            grouped.iter().find(|(k, _)| k == name).map(|(k, v)| Section { name: k.clone(), entries: v.clone() })
        })
        .collect();
    sections.extend(
        grouped
            .iter()
            .filter(|(k, _)| !order.contains(&k.as_str()))
            .map(|(k, v)| Section { name: k.clone(), entries: v.clone() }),
    );
    GuideDoc { title, sections }
}

/// `GuideDoc.split(entry)`: an entry's section and what follows its label; an entry with no known label is a note.
#[must_use]
pub fn split(entry: &str) -> (String, String) {
    split_with(entry, ORDER, ALIASES)
}

fn split_with(entry: &str, order: &[&str], aliases: &[(&str, &str)]) -> (String, String) {
    let t = kotlin::trim(entry);
    let clean = t.strip_prefix("**").unwrap_or(t);
    if let Some(colon) = clean.find(':') {
        let at = kotlin::length(&clean[..colon]);
        if (1..=24).contains(&at) {
            let raw = &clean[..colon];
            let label = kotlin::trim(raw.strip_suffix("**").unwrap_or(raw));
            let after = kotlin::trim(&clean[colon + 1..]);
            let body = kotlin::trim(after.strip_prefix("**").unwrap_or(after));
            let low = kotlin::lowercase(label);
            let known = order
                .iter()
                .find(|o| kotlin::equals_ignore_case(o, label))
                .copied()
                .or_else(|| aliases.iter().find(|(k, _)| *k == low).map(|(_, v)| *v));
            if let Some(known) = known
                && !body.is_empty()
            {
                return (known.to_string(), body.to_string());
            }
        }
    }
    ("Notes".to_string(), kotlin::trim(entry).to_string())
}
