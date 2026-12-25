//! `core/ai/skills/Skills.kt`: a skill, its file read and written, its name as a file name, the prompt's list, and the
//! person's and Ai's own over the app's.
//!
//! Parity lanes: `ai-skills`, `ai-memory`.

use std::sync::LazyLock;

use crate::ai::take;
use crate::kotlin::{self, regex::Regex};

/// `Skill`: know-how for one kind of task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// `name`.
    pub name: String,
    /// `description`: when to use it.
    pub description: String,
    /// `body`: its steps, in markdown.
    pub body: String,
    /// `builtIn`: whether the app ships it.
    pub built_in: bool,
}

impl Skill {
    /// `render()`: its file.
    #[must_use]
    pub fn render(&self) -> String {
        format!("---\nname: {}\ndescription: {}\n---\n\n{}\n", self.name, self.description, kotlin::trim(&self.body))
    }
}

/// `Skills.path(name)`: where one of Ai's own is kept, under its folder.
#[must_use]
pub fn path(name: &str) -> String {
    format!("skills/{}/SKILL.md", slug(name))
}

/// `Skills.index(skills)`: the prompt's list, a line a skill.
#[must_use]
pub fn index(skills: &[Skill]) -> String {
    let line = |s: Skill| format!("- {}: {}{}", s.name, s.description, if s.built_in { "" } else { " (yours)" });
    sorted(skills.to_vec()).into_iter().map(line).collect::<Vec<_>>().join("\n")
}

/// `Skills.merge(builtIn, own)`: the skills in force, the person's and Ai's own over the app's where names meet.
#[must_use]
pub fn merge(built_in: &[Skill], own: &[Skill]) -> Vec<Skill> {
    let kept = built_in.iter().filter(|s| own.iter().all(|o| o.name != s.name));
    sorted(kept.chain(own).cloned().collect())
}

fn sorted(mut skills: Vec<Skill>) -> Vec<Skill> {
    skills.sort_by(|a, b| kotlin::compare(&a.name, &b.name));
    skills
}

/// `Skills.isPath(path)`: in a folder of its own that has a name.
#[must_use]
pub fn is_path(path: &str) -> bool {
    path.starts_with("skills/") && path.ends_with("/SKILL.md") && path.len() > "skills//SKILL.md".len()
}

static NOT_SLUG: LazyLock<Regex> = LazyLock::new(|| Regex::new("[^a-z0-9]+", false));

/// `Skills.slug(name)`: lowercase words joined by dashes, at most 60 units.
#[must_use]
pub fn slug(name: &str) -> String {
    let dashed = NOT_SLUG.replace(&kotlin::lowercase(kotlin::trim(name)), "-");
    take(dashed.trim_matches('-'), 60)
}

/// `Skills.parse(text, fallbackName, builtIn)`: a skill's front matter and body, none without a name; `fallback_name` is
/// its folder's.
#[must_use]
pub fn parse(text: &str, fallback_name: Option<&str>, built_in: bool) -> Option<Skill> {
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
    Some(Skill { name: n, description, body: kotlin::trim(&body).to_string(), built_in })
}

fn first_line(body: &str) -> String {
    kotlin::lines(body)
        .into_iter()
        .find(|l| !kotlin::is_blank(l))
        .map(|l| take(kotlin::trim(l).trim_start_matches(['#', ' ']), 120))
        .unwrap_or_default()
}
