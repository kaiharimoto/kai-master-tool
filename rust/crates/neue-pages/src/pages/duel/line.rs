//! The command line on the table (`DuelLine.kt`): a line typed into the log's box after a `/`, or into the life points' pad,
//! run for the seat at the bottom: moves, several joined with `;`, a house ruling, a question answered to this seat alone, or
//! the chrome's own words.

use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::ai::cue::AiCue;
use neue_core::duel::shortcut_asking::ShortcutAsking;
use neue_core::duel::text::answer;
use neue_core::duel::text::command::{self, Moves, Parsed, Ui, UiKind};

use super::duels::Duels;
use crate::shell::App;

/// `Duels.Ran`: what a line came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ran {
    /// A move made.
    Moved,
    /// A question answered.
    Answered(String),
    /// The chrome's words done.
    Chrome,
    /// Refused, and why.
    Refused(String),
    /// A `;` line stopped after some of its steps.
    Partial {
        /// Steps made.
        made: usize,
        /// Of how many.
        total: usize,
        /// The line still to make.
        rest: String,
        /// The rest waits on Ai.
        waiting: bool,
        /// Why it stopped.
        why: Option<String>,
    },
}

impl Ran {
    /// Everything the line asked was done.
    pub fn ok(&self) -> bool {
        !matches!(self, Ran::Refused(_) | Ran::Partial { .. })
    }

    /// What a line stopped partway says.
    pub fn words(&self) -> Option<String> {
        let Ran::Partial { made, total, why, waiting, .. } = self else { return None };
        if *waiting {
            return Some(format!("{made} of {total} made \u{2014} the rest waits on Ai"));
        }
        let why = why.as_deref().unwrap_or("refused");
        Some(format!("{made} of {total} made \u{2014} move {}: {why}", made + 1))
    }
}

impl Duels {
    /// The Spotlight's line: it shows the refusal or the answer itself, so nothing is said at the window's foot, and a line
    /// that was made is kept in its history.
    pub(super) fn run_quietly(&mut self, app: &App, text: &str) -> Ran {
        let ran = self.run_line(app, text);
        self.problem = None;
        if ran.ok() {
            self.remember_line(text);
        }
        ran
    }

    /// `run(text)`.
    pub fn run_line(&mut self, app: &App, text: &str) -> Ran {
        if self.waits_for_the_deck(app, text) {
            self.looks_in_the_deck(app);
            return Ran::Moved;
        }
        let Some(g) = self.shown() else { return Ran::Refused("No duel".into()) };
        let (s, secret, bottom) = (g.state.clone(), g.header.seed, self.bottom);
        let pool = self.pool(app);
        let parsed = match command::parse(text, &s, bottom, &pool, secret, false) {
            Ok(parsed) => parsed,
            Err(thrown) => Parsed::problem(thrown.what),
        };
        match parsed {
            Parsed::Problem(p) => {
                self.problem = Some(p.text.clone());
                Ran::Refused(p.text)
            }
            Parsed::Actions(moves) => {
                if self.act(app, &moves.actions, Some(bottom)) {
                    Ran::Moved
                } else {
                    self.refused()
                }
            }
            Parsed::Many { parts, lines } => self.many(app, &parts, &lines),
            // A Shortcut with its answers on the line: made, or the window asks for the first it does not give.
            Parsed::Shortcut { ask, .. } => {
                if self.ask(app, ShortcutAsking::new(ask, bottom)) {
                    Ran::Moved
                } else {
                    self.refused()
                }
            }
            Parsed::Ruling { code, card, text } => {
                let r = match self.keep_ruling(code, card, &text) {
                    Ok(r) => r,
                    Err(why) => {
                        self.problem = Some(why);
                        return self.refused();
                    }
                };
                let of = r.card.map(|card| format!("{card} \u{2014} ")).unwrap_or_default();
                let note = action::Note { text: format!("House ruling: {of}{}", r.text), seat: Some(bottom) };
                self.do_one(app, DuelAction::Note(note));
                Ran::Chrome
            }
            // A question is answered to this seat alone: never a chat or a note, which the log keeps for both seats.
            Parsed::Query(q) => {
                let said = answer::answer(&q, &s, bottom, &pool, secret).unwrap_or_else(|t| t.what.to_string());
                self.answer = Some(said.clone());
                self.problem = Some(said.clone());
                if q.uid.is_some() {
                    self.inspected = q.uid;
                }
                Ran::Answered(said)
            }
            Parsed::Ui(ui) => match self.chrome(app, &ui) {
                None => Ran::Chrome,
                Some(why) => {
                    self.problem = Some(why.clone());
                    Ran::Refused(why)
                }
            },
        }
    }

    /// The table's own refusal, which it has said.
    fn refused(&self) -> Ran {
        Ran::Refused(self.problem.clone().unwrap_or_else(|| "The table refused that".into()))
    }

    /// The chrome's words done; why not, when not.
    fn chrome(&mut self, app: &App, ui: &Ui) -> Option<String> {
        match ui.kind {
            UiKind::Open => {
                if let (Some(seat), Some(pile)) = (ui.seat, ui.pile)
                    && self.strip != Some((seat, pile))
                {
                    self.open_pile(seat, pile);
                }
            }
            UiKind::Close => self.close_strip(),
            UiKind::Read => self.inspected = ui.uid,
            UiKind::Cue if self.line_cue(app, ui) => {}
            UiKind::Cue => {
                // No Ai at the table: "pass" and "no response" with a chain open pass priority across it.
                let passes = matches!(ui.cue, Some(AiCue::Pass | AiCue::NoResponse));
                let chain = self.state().is_some_and(|s| !s.solo && !s.chain.is_empty());
                if !(passes && chain) {
                    return Some("No Ai sits at this table.".into());
                }
                let answer = action::Answer { seat: self.bottom, respond: false };
                if !self.do_one(app, DuelAction::Answer(answer)) {
                    return Some(self.problem.clone().unwrap_or_else(|| "The table refused that".into()));
                }
            }
            UiKind::Swap => self.swap(app),
            UiKind::Undo => self.undo(app),
            UiKind::Redo => self.redo(app),
        }
        None
    }

    /// A `;` line, made a step at a time. Into the past with Insert here, the steps go in together, once. Stopped partway,
    /// the steps made stay made, and what is left is the line still to make.
    fn many(&mut self, app: &App, parts: &[Moves], lines: &[String]) -> Ran {
        let bottom = Some(self.bottom);
        if let Some(at) = self.insert_after.filter(|_| !self.networked() && !self.plays_out()) {
            let flat: Vec<DuelAction> = parts.iter().flat_map(|p| p.actions.iter().cloned()).collect();
            if flat.iter().any(|a| !a.social()) {
                self.insert_after = None;
                return if self.insert_past(app, at, &flat, bottom) { Ran::Moved } else { self.refused() };
            }
        }
        let stops = |made: usize, waiting: bool, why: Option<String>| {
            let rest = lines[made.min(lines.len())..].join("; ");
            Ran::Partial { made, total: parts.len(), rest, waiting, why }
        };
        for (k, part) in parts.iter().enumerate() {
            if k > 0 && self.waits_on_ai() {
                return stops(k, true, None);
            }
            if !self.act(app, &part.actions, bottom) {
                if k == 0 {
                    return self.refused();
                }
                return stops(k, self.waits_on_ai(), self.problem.clone());
            }
            // A phase change held for Ai holds the steps after it too.
            if self.ai.answer.held.is_some() && k + 1 < parts.len() {
                return stops(k + 1, true, None);
            }
        }
        Ran::Moved
    }
}
