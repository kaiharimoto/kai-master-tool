//! `core/ai/crew/CrewForm.kt`: the crew start dialog's form, read: a profile the engine can hold, or why not.
//!
//! Parity lane: `crew-profile`.

use super::run_profile::{self, CLOCK, DOLLARS, FREE_HAND, LOOK_ONLY, OVERNIGHT, PLAN, RunBudget, RunProfile, STUDY};
use crate::ai::tool_tiers::{ALLOW, ASK, OFF};
use crate::ai::usage::dollars::{self, Read};
use crate::kotlin;

/// `CrewForm.Fields`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fields {
    /// What the crew should do.
    pub brief: String,
    /// The preset it starts from.
    pub preset: String,
    /// The budget's kind.
    pub kind: String,
    /// Minutes, as typed.
    pub minutes: String,
    /// Dollars, as typed.
    pub dollars: String,
    /// The deck open in the builder.
    pub deck: Option<String>,
    /// The web it belongs to.
    pub deck_web: Option<String>,
    /// Card effects under this crew.
    pub write_effects: String,
    /// With them allowed, how many cards', as typed.
    pub effects_cards: String,
    /// Nothing from outside the app.
    pub inside_only: bool,
}

/// `CrewForm.OFFERED`.
pub const OFFERED: &[&str] = &[LOOK_ONLY, STUDY, FREE_HAND, OVERNIGHT];
/// `CrewForm.MAX_MINUTES`.
pub const MAX_MINUTES: i32 = 24 * 60;
/// `CrewForm.MAX_EFFECT_CARDS`.
pub const MAX_EFFECT_CARDS: i32 = 60;
/// `CrewForm.MAX_DOLLARS`.
pub const MAX_DOLLARS: f64 = 500.0;

const MINUTES: i32 = 30;

/// `CrewForm.minutesFor(preset, kept)`: the minutes the dialog and the phone begin `preset` on: the ones kept from its last start;
/// else a night's for Overnight (B1399), half an hour for the others. A half hour kept for Overnight is what the dialog itself had
/// left there before, not the person's.
#[must_use]
pub fn minutes_for(preset: &str, kept: Option<i32>) -> i32 {
    let night = preset == OVERNIGHT;
    let own = if night { run_profile::preset(preset, ASK, None, None).budget.minutes } else { MINUTES };
    kept.filter(|kept| *kept > 0 && !(night && *kept == MINUTES)).unwrap_or(own)
}

/// `CrewForm.chosen(minutes, from, to, night)`: the minutes in the form once `to` is chosen where `from` was: that preset's own,
/// unless the person typed others. `night`: the ones kept for Overnight.
#[must_use]
pub fn chosen(minutes: &str, from: &str, to: &str, night: Option<i32>) -> String {
    let own = |preset: &str| minutes_for(preset, night.filter(|_| preset == OVERNIGHT)).to_string();
    if kotlin::is_blank(minutes) || kotlin::trim(minutes) == own(from) { own(to) } else { minutes.to_string() }
}

/// `CrewForm.read(f, priced, plan)`: the profile to start.
///
/// # Errors
///
/// Why not, in words.
pub fn read(f: &Fields, priced: bool, plan: bool) -> Result<RunProfile, String> {
    let no = |why: &str| Err(why.to_string());
    if kotlin::is_blank(&f.brief) {
        return no("Say what the swarm should do.");
    }
    if !OFFERED.contains(&f.preset.as_str()) {
        return no("Choose where to start from.");
    }
    if f.preset == STUDY && f.deck.as_deref().is_none_or(kotlin::is_blank) {
        return no("Study this deck needs a saved deck open in the builder.");
    }
    if f.preset == OVERNIGHT && f.kind != CLOCK {
        return no("Overnight runs to a time you set: choose minutes.");
    }
    let budget = match f.kind.as_str() {
        CLOCK => match kotlin::to_int_or_null(kotlin::trim(&f.minutes)).filter(|m| *m > 0) {
            None => return no("Say how many minutes it may take."),
            Some(m) if m > MAX_MINUTES => return Err(format!("At most {} hours.", MAX_MINUTES / 60)),
            Some(m) => RunBudget::of_minutes(m),
        },
        DOLLARS if plan => {
            return no(
                "A plan is not billed by the call: its app's figure is at API prices, not your plan's bill. Choose minutes.",
            );
        }
        DOLLARS if !priced => {
            return no(
                "This connection's model has no price the app knows, so dollars could not be counted. Choose minutes.",
            );
        }
        DOLLARS => match dollars::read(&f.dollars) {
            Read::Unclear => return no(dollars::UNCLEAR),
            Read::Nothing | Read::Sum(0) => return no("Say how many dollars it may spend."),
            Read::Sum(cents) => match dollars::dollars(cents) {
                d if d > MAX_DOLLARS => return no("At most $500."),
                d => RunBudget::of_dollars(d),
            },
        },
        PLAN => {
            return no(
                "A share of a plan's week needs the plan's own reading, which the app cannot make yet. Choose minutes.",
            );
        }
        _ => return no("Choose a budget."),
    };
    // Allow needs a number of cards, never an open end; Ask and Off take none.
    let effects = if [ALLOW, ASK, OFF].contains(&f.write_effects.as_str()) { f.write_effects.as_str() } else { ASK };
    let cards = if effects == ALLOW {
        match kotlin::to_int_or_null(kotlin::trim(&f.effects_cards)).filter(|n| *n > 0) {
            None => return no("Say how many cards' effects it may write."),
            Some(n) if n > MAX_EFFECT_CARDS => {
                return Err(format!("At most {MAX_EFFECT_CARDS} cards' effects per swarm."));
            }
            Some(n) => n,
        }
    } else {
        0
    };
    Ok(RunProfile {
        budget,
        effects_budget: cards,
        inside_only: f.inside_only,
        ..run_profile::preset(&f.preset, effects, f.deck.as_deref(), f.deck_web.as_deref())
    }
    .sanitised())
}
