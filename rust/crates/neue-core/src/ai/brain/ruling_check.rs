//! `core/ai/brain/RulingCheck.kt`: a ruling entry, shown with its source when one is Konami's OCG Q&A or Yugipedia's, and
//! checked only by an engine position that reached on every hand that decided, at least half of its hands deciding. A position
//! that does not reach is never a contradiction: the engine may not encode the ruling.
//!
//! Parity lane: `ai-line-check`.

use crate::ai::playbook::line_reach::{self, Reading as Reach, Verdict};
use crate::ai::playbook::playbook::Play;
use crate::kotlin;

use super::brain_items::BrainState;
use super::card_check::Reading;

/// `RulingCheck.source(p)`: the source a ruling may rest on, and whether it is the OCG's.
#[must_use]
pub fn source(p: &Play) -> Option<(&str, bool)> {
    p.sources.iter().find_map(|s| {
        let r = kotlin::lowercase(&s.ref_);
        if r.contains("ygorganization") || r.contains("ygorg") {
            Some((s.ref_.as_str(), true))
        } else if r.contains("yugipedia") {
            Some((s.ref_.as_str(), false))
        } else {
            None
        }
    })
}

/// `RulingCheck.hasPosition(p)`: whether the entry names a position to play.
#[must_use]
pub fn has_position(p: &Play) -> bool {
    !p.steps.is_empty() && !kotlin::is_blank(&p.end_board)
}

/// `RulingCheck.read(p, ran)`: the entry's state from its source and its position played.
#[must_use]
pub fn read(p: &Play, ran: Option<&Reach>) -> Reading {
    let sourced = source(p).map(|(reference, ocg)| {
        format!("{reference}{}", if ocg { " (Konami's OCG ruling: the TCG may differ)" } else { "" })
    });
    let engine = match ran {
        Some(Reach::Ran(r)) if line_reach::verdict(r, false) == Verdict::All => {
            let also = sourced.map(|s| format!("; {s}")).unwrap_or_default();
            let why = format!("an engine position plays it ({} of {} hands){also}", r.followed, r.decided());
            return Reading::new(BrainState::Checked, why);
        }
        None => String::new(),
        Some(Reach::Uncheckable { why, .. }) => format!("; its position cannot be played ({why})"),
        Some(Reach::Ran(r)) if line_reach::verdict(r, false) == Verdict::TooFew => {
            format!("; too few hands of its position decided to say ({} of {})", r.decided(), r.hands)
        }
        Some(Reach::Ran(r)) => format!(
            "; its position did not play out on the engine ({} of {}), which may not encode this ruling",
            r.followed,
            r.decided()
        ),
    };
    match sourced {
        Some(s) => Reading::new(BrainState::Shown, s + &engine),
        None => Reading::new(BrainState::Said, format!("no YGOrganization or Yugipedia source{engine}")),
    }
}
