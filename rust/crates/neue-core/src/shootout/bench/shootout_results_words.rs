//! `core/shootout/bench/ShootoutResultsWords.kt`: the results in words for Ai, every number the page shows and nothing
//! it does not.

use super::shootout_results::{CALL_ALPHA, ShootoutResults, at};
use super::shootout_words as words;
use crate::kotlin;
use crate::layout::double_to_int;
use crate::shootout::model::ratings::Estimate;
use crate::shootout::model::trial::Stratum;
use crate::shootout::whole;

/// `describe(r, deckName, opponent, name)`.
#[must_use]
pub fn describe(r: &ShootoutResults, deck_name: &str, opponent: Option<&str>, name: &dyn Fn(i32) -> String) -> String {
    let mut out = vec![
        format!(
            "Shootout results for “{deck_name}” {}: read from the person's own answers ({} of {} read), every number \
             in points of {}, with its 95 % range.",
            opponent.map_or_else(|| "on its own".to_string(), |o| format!("against “{o}”")),
            r.fitted,
            words::hands(r.kept),
            if opponent.is_none() { "the chance a real hand does what the deck wants" } else { "win chance" }
        ),
        String::new(),
        if opponent.is_none() {
            "How often a real hand does what the deck wants:".to_string()
        } else {
            "Win rate over real hands:".to_string()
        },
    ];
    for s in r.strata.iter().copied().chain(r.waiting.iter().map(|(s, _)| *s)) {
        let said = match (at(&r.waiting, s), at(&r.win_rates, s)) {
            (Some(why), _) => format!("waiting — {why}"),
            (None, None) => "no hands dealt here yet".to_string(),
            (None, Some(e)) => {
                let hands = words::hands(at(&r.counts, s).copied().unwrap_or(0));
                format!("{}% (±{} points, {hands})", whole(e.value), whole(e.half_width95()))
            }
        };
        out.push(format!("- {}: {said}", words::stratum(s)));
    }
    out.extend(r.roll().map(|roll| format!("{}.", words::roll(&roll))));
    let more = r.hands_to_settle().filter(|n| *n > 0 && !r.settled.enough);
    out.push(format!(
        "Settled: {} of {} cards known within ±{} points{}{}",
        r.settled.known,
        r.settled.of,
        double_to_int(r.settled.half_width),
        if r.settled.enough { ", enough to stop." } else { "." },
        more.map_or_else(String::new, |n| format!(" About {} more hands.", words::round_hands(n)))
    ));
    out.push(String::new());
    let calls = r.calls(CALL_ALPHA);
    if calls.is_empty() {
        out.push(
            "Called: none yet. A call is clear of zero at 95 % with every card and situation counted (Holm)."
                .to_string(),
        );
    } else {
        out.push("Called (clear of zero at 95 % with every card and situation counted, Holm):".to_string());
        out.extend(
            calls
                .iter()
                .map(|c| format!("- {}, {}: {}", name(c.card), words::place(c.stratum), words::range(&c.estimate))),
        );
    }
    out.push(String::new());
    out.push(
        "Each card per copy in the opening hand, by situation (as the turn's draw going second; the next copy's \
         worth):"
            .to_string(),
    );
    for row in &r.cards {
        out.push(format!("- {} ×{} [{}]", name(row.card), row.copies, row.role));
        for s in &r.strata {
            let Some(cell) = at(&row.cells, *s) else { continue };
            let rated = |e: &Estimate, n: usize| format!("{}, {}", words::range(e), words::hands(n));
            let mut parts =
                vec![if cell.trials == 0 { "unrated".to_string() } else { rated(&cell.estimate, cell.trials) }];
            let drawn = at(&row.drawn, *s).filter(|d| d.trials > 0);
            parts.extend(drawn.map(|d| format!("as your draw {}", rated(&d.estimate, d.trials))));
            let next = at(&row.next, *s).filter(|_| cell.trials > 0);
            parts.extend(next.map(|n| format!("one more copy {}", words::range(n))));
            out.push(format!("  - {}: {}", words::stratum(*s), parts.join("; ")));
        }
    }
    if !r.pairs.is_empty() {
        out.push(String::new());
        out.push(
            "Pairs whose 95 % range excludes zero (the extra from holding both, beyond the two cards' own):"
                .to_string(),
        );
        out.extend(r.pairs.iter().map(|p| {
            format!(
                "- {} + {}, {}: {}, {}",
                name(p.a),
                name(p.b),
                words::place(p.stratum),
                words::range(&p.estimate),
                words::hands(p.trials)
            )
        }));
    }
    kotlin::trim_end(&out.join("\n")).to_string()
}

/// `whatIf(change, by)`: each situation's change with its range, and what it is read from.
#[must_use]
pub fn what_if(change: &str, by: &[(Stratum, Estimate)]) -> String {
    let mut out = vec![format!(
        "{change}, read off the model of the person's answers on the same hands (keyed dealing: only hands holding the \
         copy that changed differ):"
    )];
    out.extend(by.iter().map(|(s, e)| format!("- {}: {}", words::stratum(*s), words::range(e))));
    out.push(
        "The deck keeps its size: Shootout deals from it. Whether the copy is allowed is the builder's to say."
            .to_string(),
    );
    out.join("\n")
}
