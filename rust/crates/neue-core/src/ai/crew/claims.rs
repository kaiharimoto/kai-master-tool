//! `core/ai/crew/Claims.kt`: one holder of a thing at a time, the next waiting its turn. Kotlin's `take` suspends until the
//! task holds it; here it says whether it does, and [`Claims::release_all`] says who holds what it let go of.
//!
//! Parity lane: `crew-claims`.

use std::collections::VecDeque;

/// `Claims.BROWSER`: the study's browser, driven by one task at a time.
pub const BROWSER: &str = "browser";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Turn {
    resource: String,
    holder: String,
    waiting: VecDeque<String>,
}

/// `Claims`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Claims(Vec<Turn>);

impl Claims {
    /// `take(resource, task)`: whether the task holds it now; else it waits its turn.
    pub fn take(&mut self, resource: &str, task: &str) -> bool {
        match self.0.iter_mut().find(|t| t.resource == resource) {
            Some(turn) if turn.holder == task => true,
            Some(turn) => {
                turn.waiting.push_back(task.to_string());
                false
            }
            None => {
                self.0.push(Turn {
                    resource: resource.to_string(),
                    holder: task.to_string(),
                    waiting: VecDeque::new(),
                });
                true
            }
        }
    }

    /// `releaseAll(task)`: everything it holds let go of, each to the next waiting: the resource, and its new holder.
    pub fn release_all(&mut self, task: &str) -> Vec<(String, String)> {
        let mut next = Vec::new();
        self.0.retain_mut(|turn| {
            if turn.holder != task {
                return true;
            }
            let Some(to) = turn.waiting.pop_front() else { return false };
            next.push((turn.resource.clone(), to.clone()));
            turn.holder = to;
            true
        });
        next
    }

    /// A task stopped while it waited: it waits no longer.
    pub fn give_up(&mut self, resource: &str, task: &str) {
        for turn in self.0.iter_mut().filter(|t| t.resource == resource) {
            turn.waiting.retain(|t| t != task);
        }
    }

    /// `holder(resource)`.
    #[must_use]
    pub fn holder(&self, resource: &str) -> Option<&str> {
        self.0.iter().find(|t| t.resource == resource).map(|t| t.holder.as_str())
    }
}
