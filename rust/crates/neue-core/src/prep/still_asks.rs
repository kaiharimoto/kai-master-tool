//! What a record so far still asks of the rounds left, for the cut. Not Kotlin's, whose page goes on saying "8-0 or better makes
//! Top 8" after a loss (`docs/improve/round-mended.md`).

use super::policy::{Swiss, cut_line};
use crate::shootout::double;

/// What a record of `won` and `not_won` rounds still asks of the rest of the Swiss for the cut [`super::policy::cut_record`] names, a draw
/// counted as a loss. That line is an estimate, so nothing here says that a player is in or out. None before the first round, past the
/// last, or where the record says nothing.
#[must_use]
pub fn of(swiss: Swiss, players: i32, won: i32, not_won: i32) -> Option<String> {
    let (rounds, cut) = (swiss.rounds, swiss.top_cut);
    let left = rounds - won - not_won;
    let (safe, fits) = cut_line(swiss, players);
    if won + not_won == 0 || left < 0 || cut == 0 || players <= cut || safe >= rounds {
        return None;
    }
    // One loss past the line, while the cut has places over: the first tie-breakers' names go in ([`super::policy::cut_record`]'s last case).
    let some = safe < 0 || double(cut) - fits >= 0.5;
    let spare = safe - not_won;
    let all = match left {
        1 => "Win the last round".to_string(),
        2 => "Win both rounds left".to_string(),
        _ => format!("Win all {left} left"),
    };
    Some(if spare >= left {
        format!("This record should make Top {cut}")
    } else if spare > 0 {
        format!("Win {} of the {left} left for Top {cut}", left - spare)
    } else if spare == 0 {
        format!("{all} for Top {cut}")
    } else if spare < -1 || !some {
        let misses = format!("his record will probably miss Top {cut}");
        if left == 0 { format!("T{misses}") } else { format!("Play on, though t{misses}") }
    } else if left == 0 {
        format!("Tie-breakers decide whether this record makes Top {cut}")
    } else {
        format!("{all}, and tie-breakers decide Top {cut}")
    })
}
