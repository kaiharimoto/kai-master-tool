//! `core/ai/skills/Skills.kt`, borrowed: a skill's file read (`parse`), its name as a file name (`slug`), and whether a
//! memory path is a skill's (`isPath`).

use std::sync::LazyLock;

use crate::ai::take;
use crate::kotlin::{self, regex::Regex};

/// `Skill`: a name, when to use it, and its steps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Skill {
    pub(crate) name: String,
    pub(crate) description: String,
    pub(crate) body: String,
}

/// `Skills.isPath(path)`.
pub(crate) fn is_path(path: &str) -> bool {
    path.starts_with("skills/") && path.ends_with("/SKILL.md")
}

static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z0-9]+", false));

/// `Skills.slug(name)`: lowercase words joined by dashes, at most 60 units.
pub(crate) fn slug(name: &str) -> String {
    let dashed = NOT_SLUG.replace(&kotlin::lowercase(kotlin::trim(name)), "-");
    take(dashed.trim_matches('-'), 60)
}

/// `Skills.parse(text, fallbackName)`: a skill's front matter and body, none without a name.
pub(crate) fn parse(text: &str, fallback_name: Option<&str>) -> Option<Skill> {
    let normalized = text.replace("\r\n", "\n");
    let mut name = fallback_name.map(str::to_string);
    let mut description = String::new();
    let mut body = normalized.clone();
    if normalized.starts_with("---\n")
        && let Some(end) = normalized.get(4..).and_then(|rest| rest.find("\n---")).map(|e| e + 4)
        && end > 0
    {
        for line in kotlin::lines(&normalized[4..end]) {
            let key = kotlin::lowercase(kotlin::trim(line.split(':').next().unwrap_or(line)));
            let value = line.find(':').map_or("", |at| &line[at + 1..]);
            let value = kotlin::trim(value).trim_matches('"');
            match key.as_str() {
                "name" if !kotlin::is_blank(value) => name = Some(value.to_string()),
                "description" => description = value.to_string(),
                _ => {}
            }
        }
        body = normalized[end + 4..].trim_start_matches('\n').to_string();
    }
    let n = name.map(|n| slug(&n)).filter(|n| !kotlin::is_blank(n))?;
    let description = if kotlin::is_blank(&description) { first_line(&body) } else { description };
    Some(Skill { name: n, description, body: kotlin::trim(&body).to_string() })
}

fn first_line(body: &str) -> String {
    kotlin::lines(body)
        .into_iter()
        .find(|l| !kotlin::is_blank(l))
        .map(|l| take(kotlin::trim(l).trim_start_matches(['#', ' ']), 120))
        .unwrap_or_default()
}
