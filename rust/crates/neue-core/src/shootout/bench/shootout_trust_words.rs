//! `core/shootout/bench/ShootoutTrustWords.kt`: the trust panel in words, every number one the panel shows.

use super::deck_bench::Bench;
use super::shootout_trust::TrustReport;
use super::shootout_words as words;
use crate::kotlin::{self, double_to_string};
use crate::layout::double_to_int;
use crate::prep::pct;
use crate::shootout::store::shootout_log::{AI, PERSON, ShootoutLog};
use crate::shootout::teach::rubric;
use crate::shootout::teach::trust::{Calibration, CertaintyBin, KindTrust, MIN_SURE, TrustState};
use crate::shootout::{at_least, double, whole};

/// `kind(k)`.
#[must_use]
pub fn kind(k: &KindTrust) -> String {
    let what = k.kind.words();
    let Some(share) = k.share() else { return format!("No hands yet {what}.") };
    let (share, lower, upper) = (pct(share), pct(k.range.lower), pct(k.range.upper));
    let hands = n(k.pairs);
    if k.open {
        let (from, to) = (pct(k.sure_range.lower), pct(k.sure_range.upper));
        format!(
            "Agrees with you {share} ({lower}–{upper}) {what}, {hands} hands; when sure {from}–{to}: may judge alone."
        )
    } else {
        let why = k.why.as_deref().unwrap_or("not earned");
        format!("Not yet {what}: {share} of {hands} hands ({lower}–{upper}) — {why}.")
    }
}

/// `share(r)`: for Ai's own reading.
#[must_use]
pub fn share(r: &TrustReport) -> String {
    if r.ai_share == 0.0 {
        return "No answers of Ai's are in the ratings yet.".to_string();
    }
    format!(
        "{} of the answers are Ai's, weighted to {} by its measured accuracy (one of its answers counts {} of one of \
         yours).",
        pct(r.ai_share),
        pct(r.ai_weighted),
        dec(r.ai_weight)
    )
}

/// `ordered(kinds)`: open first, then not yet, then closed by audits.
#[must_use]
pub fn ordered(kinds: &[KindTrust]) -> Vec<&KindTrust> {
    let mut out: Vec<&KindTrust> = kinds.iter().collect();
    out.sort_by_key(|k| (!k.open, k.closed_at.is_some() && !k.open));
    out
}

/// `status(k)`.
#[must_use]
pub fn status(k: &KindTrust) -> &'static str {
    if k.open {
        "Open"
    } else if k.closed_at.is_some() {
        "Closed"
    } else {
        "Not yet"
    }
}

/// `sureNeeded(k)`: hands it was sure of a kind still needs before it can open.
#[must_use]
pub fn sure_needed(k: &KindTrust) -> i32 {
    if k.open { 0 } else { double_to_int(at_least(double(MIN_SURE) - k.sure_pairs, 0.0).ceil()) }
}

/// `reason(k, bar)`: why a kind is not open, short enough for its row.
#[must_use]
pub fn reason(k: &KindTrust, bar: f64) -> Option<String> {
    if k.open {
        return (k.solo > 0).then(|| format!("{} judged alone", k.solo));
    }
    let closed = if k.closed_at.is_some() { "two audits missed; " } else { "" };
    let need = sure_needed(k);
    let why = if need > 0 {
        format!("needs {need} more sure hand{}", if need == 1 { "" } else { "s" })
    } else if k.sure_range.lower < bar {
        format!("its range starts at {}, under your bar", pct(k.sure_range.lower))
    } else {
        k.why.clone().unwrap_or_else(|| "not earned yet".to_string())
    };
    Some(format!("{closed}{why}"))
}

/// `headline(state, name)`.
#[must_use]
pub fn headline(state: &TrustState, name: &str) -> String {
    let total = state.kinds.len();
    let open = state.kinds.iter().filter(|k| k.open).count();
    let rest = total - open;
    let first = if !state.settings.solo {
        let earned = if open == 0 { "none".to_string() } else { open.to_string() };
        format!("{name} has earned {earned} of {total} kinds of hand. Judging alone is off, so you judge every hand.")
    } else if open == 0 {
        format!("{name} judges none of the {total} kinds of hand for you yet.")
    } else {
        format!("{name} judges {open} of {total} kinds of hand for you.")
    };
    if rest == 0 {
        return first;
    }
    let need: i32 = state.kinds.iter().map(sure_needed).sum();
    let other = if open == 0 { "Every kind".to_string() } else { format!("The other {rest}") };
    let verb = if open == 0 || rest > 1 { "need" } else { "needs" };
    let what = if need > 0 {
        format!("at least {need} more hands it is sure of.")
    } else {
        "more agreement before your bar is cleared.".to_string()
    };
    format!("{first} {other} {verb} {what}")
}

/// `ceiling(selfAgree, repeats, bar)`: no judge can agree with the person more often than they do themselves.
#[must_use]
pub fn ceiling(self_agree: f64, repeats: usize, bar: f64) -> String {
    let said = format!(
        "Shown a hand again, you answer within one step of your first answer about {} times ({}).",
        words::in_ten(self_agree),
        words::hands(repeats)
    );
    if self_agree < bar {
        let bar = pct(bar);
        format!("{said} No judge can agree with you more often than that, so a bar of {bar} may never open.")
    } else {
        format!("{said} That is the most any judge can agree with you.")
    }
}

/// `barHelp(name)`.
#[must_use]
pub fn bar_help(name: &str) -> String {
    format!(
        "How often {name} must agree with you, within one step, before it judges a kind of hand alone. Nine times in \
         ten the truth is at least this."
    )
}

/// `sureHelp(name)`.
#[must_use]
pub fn sure_help(name: &str) -> String {
    format!(
        "Only hands {name} says it is at least this sure of count toward opening a kind, and only those it judges \
         alone."
    )
}

/// `kindHelp(name)`.
#[must_use]
pub fn kind_help(name: &str) -> String {
    format!(
        "A kind of hand is who goes first, whether you hold a starter, and whether they hold interaction. Agreement is \
         counted within one step of your blind answer, on hands {name} answered from only what came before."
    )
}

/// `certainty(c)`: Ai's certainty, scored, in words.
#[must_use]
pub fn certainty(c: &Calibration) -> String {
    format!(
        "Scored on {}: what it says about how sure it is sits about {} points from how often it agrees{}",
        words::hands(c.n),
        whole(c.ece * 100.0),
        if c.calibrated() { ", close enough to send you only what it is unsure of." } else { "." }
    )
}

/// `certaintyBin(b)`.
#[must_use]
pub fn certainty_bin(b: &CertaintyBin) -> String {
    format!("Said about {}, agreed {} ({})", words::in_ten(b.said), words::in_ten(b.agreed), words::hands(b.n))
}

/// `shareWords(r, name)`: how much of the data is Ai's, for the person.
#[must_use]
pub fn share_words(r: &TrustReport, name: &str) -> String {
    if r.ai_share == 0.0 {
        return format!("No answers of {name}'s are in the ratings yet.");
    }
    format!(
        "{} of the answers are {name}'s. Weighed by how well it agrees with you, they count as {}: one of its answers \
         is worth {} of one of yours.",
        pct(r.ai_share),
        pct(r.ai_weighted),
        dec(r.ai_weight)
    )
}

/// `lean(points)`: against the person's bands.
#[must_use]
pub fn lean(points: f64) -> String {
    if points.abs() < 1.0 {
        "no measurable lean".to_string()
    } else if points > 0.0 {
        format!("optimistic by {} points at an even hand", dec(points))
    } else {
        format!("pessimistic by {} points at an even hand", dec(-points))
    }
}

/// `describe(deckName, bench, log, rubric, r, name)`: the whole panel as lines, for Ai.
#[must_use]
pub fn describe(
    deck_name: &str,
    bench: &Bench<'_>,
    log: &ShootoutLog,
    rubric: Option<&str>,
    r: &TrustReport,
    name: &dyn Fn(i32) -> String,
) -> String {
    let mine = |seen: bool| log.trials.iter().filter(|t| t.judge == PERSON && t.saw_ai == seen).count();
    let ai = log.trials.iter().filter(|t| t.judge == AI).count();
    let state = &r.state;
    let against = bench.opponent_name.as_ref().map_or_else(|| "on its own".to_string(), |o| format!("against “{o}”"));
    let mut out = vec![
        format!("Shootout: “{deck_name}” {against}."),
        format!(
            "Trials kept: {} by the person blind, {} by the person after seeing Ai's answer, {ai} by Ai ({} of them \
             alone).",
            mine(false),
            mine(true),
            state.solo
        ),
        format!("Notes on trials: {}.", log.notes.len()),
        String::new(),
        "The rubric:".to_string(),
        rubric::for_prompt(rubric),
        String::new(),
        format!(
            "Trust (the person's bar {}, sure from {}; Ai alone {}):",
            pct(state.settings.bar),
            pct(state.settings.sure),
            if state.settings.solo { "allowed" } else { "not allowed" }
        ),
    ];
    out.extend(state.kinds.iter().map(|k| format!("- {}", kind(k))));
    out.extend(state.self_agree.map(|share| {
        format!(
            "The person agrees with themselves {} on {} hands shown again: no judge agrees with them more steadily.",
            pct(share),
            state.repeats
        )
    }));
    let c = &state.calibration;
    if c.n > 0 {
        out.push(format!(
            "Ai's certainty, scored on {} hands: Brier {}, off by {} on average{}.",
            c.n,
            dec2(c.brier),
            pct(c.ece),
            if c.calibrated() { " (calibrated)" } else { "" }
        ));
    }
    let missed = state.audits.iter().filter(|a| !a.agrees).count();
    out.push(format!("Audits: {}, {missed} missed.", state.audits.len()));
    out.push(share(r));
    out.push(format!("Ai leans: {}.", lean(r.ai_lean)));
    out.extend(r.seen_lean.map(|points| {
        format!(
            "The person after seeing Ai's answer: {}; one such answer counts {} of a blind one.",
            lean(points),
            dec(r.seen_weight.unwrap_or(0.0))
        )
    }));
    out.extend(state.seen.drift().map(|points| {
        format!(
            "Seeing Ai's answer first makes the person give that very answer {} points more often than blind.",
            dec(points)
        )
    }));
    let flagged = r.flagged();
    if !flagged.is_empty() {
        out.push("Cards Ai's answers moved most (worth with them, without them, in points):".to_string());
        out.extend(flagged.iter().take(6).map(|m| {
            format!(
                "- {} {}: {} against {}",
                name(m.card),
                words::stratum(m.stratum),
                words::points(m.with.value),
                words::points(m.without.value)
            )
        }));
    }
    kotlin::trim(&out.join("\n")).to_string()
}

fn n(x: f64) -> String {
    if x.to_bits() == x.round_ties_even().to_bits() { double_to_int(x).to_string() } else { dec(x) }
}

fn dec(x: f64) -> String {
    double_to_string((x * 10.0).round_ties_even() / 10.0)
}

fn dec2(x: f64) -> String {
    double_to_string((x * 100.0).round_ties_even() / 100.0)
}
