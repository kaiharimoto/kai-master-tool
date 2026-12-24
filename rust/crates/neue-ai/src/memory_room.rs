//! Memory with no cap, read within a budget (`AiMemoryRoom.kt`): each kind's room on the model in use, the part of a file that
//! goes in front of the model, and what of it is in reach, for `context_status`.

use neue_core::ai::context_windows;
use neue_core::ai::memory::ai_memory::{self, MemoryKind};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::kotlin;
use neue_core::stored::generated::AiConnection;

use crate::remote::Files;
use crate::talk::window;

/// The moment a file is read in.
#[derive(Clone, Copy)]
pub struct MemoryRoom<'a> {
    /// Ai's files.
    pub files: &'a dyn Files,
    /// The connection it is read on (`prefs.connection`).
    pub on: Option<&'a AiConnection>,
    /// The builder's deck's name, when it holds one that is saved.
    pub open: Option<&'a str>,
    /// The deck or web in scope.
    pub scope: Option<&'a MemoryScope>,
}

impl std::fmt::Debug for MemoryRoom<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MemoryRoom").field("scope", &self.scope).finish_non_exhaustive()
    }
}

impl MemoryRoom<'_> {
    /// `memoryRoom(kind)`: its room in the prompt, in characters, on the model it is read on.
    #[must_use]
    pub fn room(&self, kind: MemoryKind) -> i32 {
        memory_budget::chars(kind, self.on.map_or(0, window))
    }

    /// `memoryFocus(query)`: what the moment is about, for choosing entries: the person's words and the names in scope.
    #[must_use]
    pub fn focus(&self, query: &str) -> Focus {
        let mut names: Vec<String> = Vec::new();
        for name in self.open.into_iter().chain(self.scope.map(|s| s.name.as_str())) {
            if !names.iter().any(|n| n == name) {
                names.push(name.to_string());
            }
        }
        Focus { query: query.to_string(), names }
    }

    fn entries(&self, kind: MemoryKind, id: Option<&str>) -> Vec<String> {
        self.files.read(&ai_memory::path(kind, id)).map_or_else(Vec::new, |text| ai_memory::parse(&text).entries)
    }

    /// `promptMemory(kind, id, scope, query)`: a file as the prompt holds it: its entries as `- ` lines within its kind's room,
    /// the most relevant chosen first, and the index line when some were left out.
    #[must_use]
    pub fn prompt(&self, kind: MemoryKind, id: Option<&str>, scope: &str, query: &str) -> String {
        let entries = self.entries(kind, id);
        if entries.is_empty() {
            return String::new();
        }
        memory_budget::pick(&entries, self.room(kind), &self.focus(query), kind, scope).lines()
    }

    /// One line on a file: how much it holds, and how much of it goes in front of Ai.
    fn reach(&self, label: &str, kind: MemoryKind, id: Option<&str>, scope: &str) -> Option<String> {
        let entries = self.entries(kind, id);
        if entries.is_empty() {
            return None;
        }
        let long = |e: &String| i32::try_from(kotlin::length(e)).unwrap_or(i32::MAX).wrapping_add(3);
        let chars = entries.iter().map(long).fold(0, i32::wrapping_add);
        let room = self.room(kind);
        let words = |n: i32| context_windows::words(i64::from(n / 4)) + " tokens";
        let holds = format!("- {label}: {} entries, about {}", entries.len(), words(chars));
        Some(if chars <= room {
            holds + ", all in front of you."
        } else {
            format!(
                "{holds}; its room here is about {}, so you are shown the most relevant and the index line \u{2014} the rest \
                 through memory_read scope {scope} or recall scope memory.",
                words(room)
            )
        })
    }

    /// `memoryReport()`: each file in scope, its size, and how much of it is shown. `deck` is the conversation's own, id and
    /// name, else the builder's.
    #[must_use]
    pub fn report(&self, deck: Option<(&str, &str)>) -> Vec<String> {
        let mut out = vec![
            self.reach("Your profile (user)", MemoryKind::User, None, "user"),
            self.reach("Your notes (agent)", MemoryKind::Agent, None, "agent"),
        ];
        if let Some(MemoryScope { kind, id, name }) = self.scope {
            let word = if *kind == MemoryKind::Web { "web" } else { "deck" };
            out.push(self.reach(&format!("Notes on {name} ({word})"), *kind, Some(id), word));
        }
        if let Some((id, name)) = deck {
            out.push(self.reach(&format!("The guide to {name} (guide)"), MemoryKind::Guide, Some(id), "guide"));
        }
        out.into_iter().flatten().collect()
    }
}
