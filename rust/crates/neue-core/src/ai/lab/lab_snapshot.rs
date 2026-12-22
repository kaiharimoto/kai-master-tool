//! `core/ai/lab/LabSnapshot.kt`: what every run of a trial starts from, taken once when the trial is made
//! (`trials/<t>/snapshot.json`), and the first message and prompt every run reads off it.
//!
//! Parity lane: `harness-lab`.

use super::guide_measures::Deck;
use crate::ai::memory::ai_memory::{self, MemoryKind};
use crate::ai::memory::memory_budget::{self, Focus};
use crate::ai::prompt::prompt_builder::{self, Setup};
use crate::kotlin;
use crate::kotlinx_class;

kotlinx_class! {
    /// `LabSnapshot`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LabSnapshot {
        /// The deck.
        "deckId" => pub deck_id: String,
        /// Its name.
        "deckName" => pub deck_name: String,
        /// The Main Deck, by printed name, one a copy.
        "main" => pub main: Vec<String>,
        /// The Extra Deck.
        "extra" => pub extra: Vec<String> = Vec::new(),
        /// The Side Deck.
        "side" => pub side: Vec<String> = Vec::new(),
        /// The deck's fingerprint when taken.
        "deckPrint" => pub deck_print: String = String::new(),
        /// The deck's guide notes, whole.
        "notes" => pub notes: String = String::new(),
        /// The deck's or its web's notes as the first message shows them.
        "scopeNotes" => pub scope_notes: String = String::new(),
        /// Their label.
        "scopeLabel" => pub scope_label: String = String::new(),
        /// Their file.
        "scopePath" => pub scope_path: String = String::new(),
        /// The person's profile as the prompt reads it.
        "user" => pub user: String = String::new(),
        /// Ai's notes as the prompt reads them.
        "agent" => pub agent: String = String::new(),
        /// The assistant's name.
        "name" => pub name: String = "Ai".to_string(),
        /// Its soul.
        "soul" => pub soul: String = String::new(),
        /// Chessy's section while she is the assistant.
        "voice" => pub voice: String = String::new(),
        /// The skills.
        "skills" => pub skills: Vec<SkillCopy> = Vec::new(),
        /// The web's other decks, by name.
        "field" => pub field: Vec<String> = Vec::new(),
        /// The tools the shipped write mode offers, by name, in order.
        "tools" => pub tools: Vec<String> = Vec::new(),
        /// The window in tokens of the trial's connection.
        "window" => pub window: i32 = 128_000,
        /// The format played.
        "format" => pub format: String = "TCG".to_string(),
        /// The book the runs start from; none for an empty one.
        "book" => pub book: Option<String> = None,
        /// When it was taken.
        "takenAt" => pub taken_at: i64 = 0,
        /// The day, in words.
        "day" => pub day: String = String::new(),
    }
}

kotlinx_class! {
    /// `LabSnapshot.SkillCopy`: a skill as it stood.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SkillCopy {
        /// Its name.
        "name" => pub name: String,
        /// When to use it.
        "description" => pub description: String,
        /// Its steps.
        "body" => pub body: String,
        /// It ships with the app.
        "builtIn" => pub built_in: bool = false,
    }
}

impl LabSnapshot {
    /// `deck`.
    #[must_use]
    pub fn deck(&self) -> Deck {
        Deck { main: self.main.clone(), extra: self.extra.clone(), side: self.side.clone() }
    }

    /// `shippedPrompt(skillsIndex)`: the shipped write prompt for this snapshot.
    #[must_use]
    pub fn shipped_prompt(&self, skills_index: &str) -> String {
        prompt_builder::system(&Setup {
            mode: "write".to_string(),
            voice: self.voice.clone(),
            ..Setup::new(&self.name, &self.soul, &self.user, &self.agent, skills_index, "desktop")
        })
    }

    /// `context()`: the first message's `<app_context>` as the panel writes it for a write run. `style` is the book's
    /// private writing style in its line (`BookStyle.preference(GuideBook.read(book))`), which the guide's book says
    /// (R6.2); none without a book, or a book without one.
    #[must_use]
    pub fn context(&self, style: Option<&str>) -> String {
        let name = &self.deck_name;
        let mut lines = vec![
            format!("Date: {}", self.day),
            format!("Device: desktop; format {}", self.format),
            "Page: Builder".to_string(),
            format!(
                "Open deck: \u{201c}{name}\u{201d} (id {}) \u{2014} main {}, extra {}, side {}",
                self.deck_id,
                self.main.len(),
                self.extra.len(),
                self.side.len()
            ),
        ];
        let entries = self.notes_entries();
        if !entries.is_empty() {
            let room = memory_budget::chars(MemoryKind::Guide, self.window);
            let focus = Focus { query: String::new(), names: vec![name.clone()] };
            let shown = memory_budget::pick(&entries, room, &focus, MemoryKind::Guide, "guide");
            lines.push(String::new());
            lines.push(format!(
                "Your guide to how \u{201c}{name}\u{201d} plays (memory scope guide; a mark in brackets says whether its number still holds):\n{}",
                memory_budget::tagged(&format!("guides/{}.md", self.deck_id), &shown.lines())
            ));
        }
        lines.extend(style.map(str::to_string));
        let mut out = prompt_builder::context(&lines, None, None, false);
        if !kotlin::is_blank(&self.scope_notes) {
            let kind = if self.scope_label.starts_with("web") { "web" } else { "deck" };
            out.push_str(&format!(
                "\n\nYour notes on the {} (memory scope {kind}):\n{}",
                self.scope_label,
                memory_budget::tagged(&self.scope_path, &self.scope_notes)
            ));
        }
        out
    }

    /// `notesEntries()`: the guide's notes as entries.
    #[must_use]
    pub fn notes_entries(&self) -> Vec<String> {
        if kotlin::is_blank(&self.notes) { Vec::new() } else { ai_memory::parse(&self.notes).entries }
    }
}
