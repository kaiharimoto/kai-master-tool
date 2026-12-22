//! `core/shootout/teach/PriorsBrief.kt`: Ai reads the deck before any hand; what it is handed, and its answer through
//! `shootout_priors` read against the bench.

use super::judge_brief::CARD_TEXT;
use crate::ai::take;
use crate::ai::tool_spec;
use crate::json::Object;
use crate::kotlin;
use crate::shootout::Thrown;
use crate::shootout::bench::deck_bench::{ALL_CARDS, Bench, PAIRS, UNGROUPED};
use crate::shootout::store::shootout_priors::{MOST_STEPS, PairPick, RoleLean, RolePick, ShootoutPriors, step_words};

/// `ROLE_NAME`: a role's name, in characters.
pub const ROLE_NAME: usize = 32;
/// `MAX_ROLES`.
pub const MAX_ROLES: usize = 8;
/// `WHY`: a reason, in characters.
pub const WHY: usize = 200;

/// `ownRoles(bench)`: the deck brings roles of its own, so Ai only leans them.
#[must_use]
pub fn own_roles(bench: &Bench<'_>) -> bool {
    !bench.ai_roles && bench.role_names != [ALL_CARDS]
}

/// The deck's cards as dealt in game one, or on its own.
fn mine(bench: &Bench<'_>) -> Result<Vec<i32>, Thrown> {
    let main = bench.strata[0];
    let mut out = Vec::new();
    for id in &bench.own {
        if bench.copies(*id, main)? > 0 {
            out.push(*id);
        }
    }
    Ok(out)
}

/// `text(bench, deckName, name, cardText)`: the message.
pub fn text(
    bench: &Bench<'_>,
    deck_name: &str,
    name: &dyn Fn(i32) -> String,
    card_text: &dyn Fn(i32) -> Option<String>,
) -> Result<String, Thrown> {
    let main = bench.strata[0];
    let mine = mine(bench)?;
    let own = own_roles(bench);
    let printed = |id: i32, most: usize| {
        let t = card_text(id).map(|t| take(&t.replace('\n', " "), most)).unwrap_or_default();
        if t.is_empty() { t } else { format!(": {t}") }
    };
    let opponent = bench.opponent_name.as_deref().unwrap_or("null");
    let mut out = vec![
        format!("Read “{deck_name}” before any hand is judged, then answer with shootout_priors (once)."),
        String::new(),
        if bench.alone() {
            "The person will judge its opening hands on their own: how often a hand like it does what the deck wants."
                .to_string()
        } else {
            format!(
                "The person will judge its opening hands against “{opponent}”: how a game with a hand like it goes."
            )
        },
        "Your reading only sets where the ratings start; the person's answers move them from there. Say what the \
         cards' text makes likely, and leave a role level (0) when the text does not say."
            .to_string(),
        String::new(),
        "## The deck".to_string(),
    ];
    for id in &mine {
        let role = if own { format!(" · {}", bench.role_of(*id).unwrap_or(UNGROUPED)) } else { String::new() };
        out.push(format!("- {} {}{role}{}", bench.copies(*id, main)?, name(*id), printed(*id, CARD_TEXT)));
    }
    if let Some(theirs) = bench.decks.theirs(main) {
        out.extend([String::new(), format!("## Their deck ({opponent})")]);
        for (i, id) in bench.theirs.iter().enumerate().filter(|(i, _)| theirs.get(*i) > 0) {
            out.push(format!("- {} {}{}", theirs.get(i), name(*id), printed(*id, CARD_TEXT / 2)));
        }
    }
    out.extend([String::new(), "## What to answer".to_string()]);
    out.push(if own {
        let held = |r: &&String| mine.iter().any(|id| bench.role_of(*id) == Some(r.as_str()));
        let roles: Vec<&str> = bench.role_names.iter().filter(held).map(String::as_str).collect();
        format!("The deck's groups are its roles: {}. Give each a lean (leans).", roles.join(", "))
    } else {
        format!(
            "The deck has no groups: give every card above a role (roles) — 2 to {MAX_ROLES} roles, short names a \
             player uses (Starters, Extenders, Hand traps, Bricks) — and a lean for each role (leans)."
        )
    });
    out.push(
        "A lean is how much one card of the role likely helps a hand, against an average card of the deck, in steps: \
         -2 hurts a lot, -1 hurts, 0 neither, 1 helps, 2 helps a lot. One line why each."
            .to_string(),
    );
    out.push(format!(
        "pairs: up to {PAIRS} pairs of the deck's cards that likely work together (a combo) or get in each other's \
         way, one line why each — only where the text says so."
    ));
    let matchup = if bench.alone() { "" } else { " this matchup" };
    out.push(format!("summary: one line on how the deck wins{matchup}."));
    Ok(kotlin::trim(&out.join("\n")).to_string())
}

fn why(o: &Object) -> String {
    tool_spec::string(o, "why").map(|w| take(kotlin::trim(w), WHY)).unwrap_or_default()
}

/// `"${raw}"`, a null written as Kotlin writes it.
fn said(raw: Option<&str>) -> &str {
    raw.unwrap_or("null")
}

/// `read(input, bench, name, model, at)`: the reading, or what was wrong with it in words for Ai.
pub fn read(
    input: &Object,
    bench: &Bench<'_>,
    name: &dyn Fn(i32) -> String,
    model: Option<&str>,
    at: i64,
) -> Result<Result<ShootoutPriors, String>, Thrown> {
    Ok(answered(input, bench, &mine(bench)?, name).map(|p| ShootoutPriors {
        model: model.map(ToString::to_string),
        at,
        deck_print: bench.deck_print.clone(),
        ..p
    }))
}

fn answered(
    input: &Object,
    bench: &Bench<'_>,
    mine: &[i32],
    name: &dyn Fn(i32) -> String,
) -> Result<ShootoutPriors, String> {
    let folded = |s: &str| kotlin::lowercase(kotlin::trim(s));
    let card = |raw: Option<&str>| {
        let s = kotlin::trim(raw?);
        match kotlin::to_int_or_null(s) {
            Some(p) => Some(bench.canonical(p)).filter(|p| mine.contains(p)),
            None => mine.iter().rev().copied().find(|id| folded(&name(*id)) == kotlin::lowercase(s)),
        }
    };
    let own = own_roles(bench);
    let given = tool_spec::objects(input, "roles");
    let mut roles: Vec<RolePick> = Vec::new();
    if !given.is_empty() {
        if own {
            let names = bench.role_names.join(", ");
            return Err(format!("The deck's groups are its roles ({names}): leave roles out and lean those."));
        }
        for o in given {
            let raw = tool_spec::string(o, "card");
            let Some(c) = card(raw) else {
                return Err(format!("roles: “{}” is not a card of the deck. Use the names as listed.", said(raw)));
            };
            let role = tool_spec::string(o, "role").map(|r| take(kotlin::trim(r), ROLE_NAME));
            let Some(role) = role.filter(|r| !r.is_empty()) else {
                return Err(format!("roles: {} has no role.", name(c)));
            };
            if !roles.iter().any(|r| r.card == c) {
                roles.push(RolePick { card: c, role });
            }
        }
        let mut distinct: Vec<String> = roles.iter().map(|r| kotlin::lowercase(&r.role)).collect();
        distinct.sort_unstable();
        distinct.dedup();
        if !(2..=MAX_ROLES).contains(&distinct.len()) {
            return Err(format!("roles: give 2 to {MAX_ROLES} roles; you gave {}.", distinct.len()));
        }
    } else if !own {
        return Err("The deck has no groups: give every card a role (roles), then lean each role.".to_string());
    }
    let mut known: Vec<&str> = Vec::new();
    if own {
        known.extend(bench.role_names.iter().map(String::as_str));
    } else {
        for r in &roles {
            if !known.contains(&r.role.as_str()) {
                known.push(&r.role);
            }
        }
    }
    let leans = leans(input, &known)?;
    let mut pairs: Vec<PairPick> = Vec::new();
    for o in tool_spec::objects(input, "pairs") {
        let of = |key: &str| {
            let raw = tool_spec::string(o, key);
            card(raw).ok_or_else(|| format!("pairs: “{}” is not a card of the deck.", said(raw)))
        };
        let (a, b) = (of("a")?, of("b")?);
        if a == b {
            return Err(format!("pairs: a pair is two different cards ({} twice).", name(a)));
        }
        let (a, b) = (a.min(b), a.max(b));
        if !pairs.iter().any(|p| (p.a, p.b) == (a, b)) {
            pairs.push(PairPick { a, b, why: why(o), on: true });
        }
    }
    if pairs.len() > PAIRS {
        return Err(format!("pairs: at most {PAIRS}; you gave {}.", pairs.len()));
    }
    let summary = tool_spec::string(input, "summary").map(|s| take(kotlin::trim(s), WHY * 2)).unwrap_or_default();
    Ok(ShootoutPriors { roles, leans, pairs, summary, ..ShootoutPriors::default() })
}

fn leans(input: &Object, known: &[&str]) -> Result<Vec<RoleLean>, String> {
    let mut out: Vec<RoleLean> = Vec::new();
    for o in tool_spec::objects(input, "leans") {
        let raw = tool_spec::string(o, "role").map(kotlin::trim).unwrap_or_default();
        let Some(role) = known.iter().find(|r| kotlin::equals_ignore_case(r, raw)) else {
            return Err(format!("leans: “{raw}” is not a role. The roles are: {}.", known.join(", ")));
        };
        let Some(step) = tool_spec::int(o, "step") else {
            return Err(format!("leans: {role} needs a step from -2 to 2."));
        };
        if !(-MOST_STEPS..=MOST_STEPS).contains(&step) {
            return Err(format!("leans: {role}'s step is {step}; steps run from -2 to 2."));
        }
        if !out.iter().any(|l| l.role == *role) {
            out.push(RoleLean { role: (*role).to_string(), step, why: why(o), on: true });
        }
    }
    Ok(out)
}

/// `describe(p, name)`: the reading in words, for `shootout_state`; empty with none.
pub fn describe(p: Option<&ShootoutPriors>, name: &dyn Fn(i32) -> String) -> String {
    let Some(p) = p.filter(|p| !p.is_empty()) else { return String::new() };
    let ends = |on: bool, why: &str| {
        let off = if on { "" } else { " (turned off)" };
        if kotlin::is_blank(why) { off.to_string() } else { format!("{off} — {why}") }
    };
    let mut out: Vec<String> = Vec::new();
    if !kotlin::is_blank(&p.summary) {
        out.push(format!("- {}", p.summary));
    }
    if !p.roles.is_empty() {
        let mut by: Vec<(&str, Vec<String>)> = Vec::new();
        for r in &p.roles {
            match by.iter_mut().find(|(role, _)| *role == r.role) {
                Some((_, cards)) => cards.push(name(r.card)),
                None => by.push((&r.role, vec![name(r.card)])),
            }
        }
        let each: Vec<String> = by.into_iter().map(|(role, cards)| format!("{role}: {}", cards.join(", "))).collect();
        out.push(format!("- Roles (the deck has no groups): {}", each.join("; ")));
    }
    out.extend(p.leans.iter().map(|l| format!("- {}: {}{}", l.role, step_words(l.step), ends(l.on, &l.why))));
    out.extend(p.pairs.iter().map(|q| format!("- {} + {}{}", name(q.a), name(q.b), ends(q.on, &q.why))));
    kotlin::trim(&out.join("\n")).to_string()
}
