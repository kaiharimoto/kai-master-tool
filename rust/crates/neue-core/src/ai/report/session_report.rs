//! `core/ai/report/SessionReport.kt`, borrowed: `GuideDoc`, a deck's guide (or the person's profile) sorted under its
//! sections by the label each entry begins with, which memory's budget, its reads and the profile's coverage read.

use crate::ai::memory::ai_memory;
use crate::kotlin;

/// `GuideDoc.Section`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Section {
    /// Its name.
    pub(crate) name: String,
    /// What follows each entry's label.
    pub(crate) entries: Vec<String>,
}

/// `GuideDoc`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuideDoc {
    /// The file's `# ` title.
    pub(crate) title: String,
    /// Its sections, in reading order.
    pub(crate) sections: Vec<Section>,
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
pub(crate) fn profile(text: Option<&str>) -> GuideDoc {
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
pub(crate) fn split(entry: &str) -> (String, String) {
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
