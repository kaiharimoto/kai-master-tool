//! `core/ai/BrainTools.kt`: a deck's brain read, searched and checked (Phase W): the tools' specs and which only read.
//!
//! The words `${LineReach.HANDS}` and `${LineCheck.MOST}` in `brain_check`'s description and schema are Kotlin's own:
//! `${'$'}{…}` writes a dollar sign, so neither template is filled (`BrainTools.kt:56`, `:62`).
//!
//! Parity lane: `ai-catalogue`.

use super::ai_tools::names_of;
use super::tool_spec::{ToolGroup, ToolSpec, schema};

const DECK: &str = "A deck's id, or 'open' for the builder's deck (the default)";

fn state() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_state",
        &["What you know of a deck, counted: its playbook and guide entries by how each is known — checked (a run of the ", "app proved it on the deck as it is), measured (a run found how often it holds, short of always), stale (proved once, changed since), contradicted (a check says otherwise), ", "shown (a source shows it), said (nothing checked it) and uncheckable (it needs cards whose effects are not ", "written yet, named). Read it before you rely on what you wrote: only checked is proven."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn search() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_search",
        &["The deck's brain searched: playbook and guide entries matching words or a card, each with its id, how it is known ", "and why. Filter by layer ('playbook' or 'guide') and state ('checked', 'stale', 'contradicted', 'shown', 'said', ", "'uncheckable') — 'said' finds what still needs a check, 'uncheckable' what needs cards written first."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.string("query", "Words or a card's name; omit for every entry", false);
            b.enumeration("layer", "Only the playbook or only the guide", &["playbook", "guide"], false);
            b.enumeration("state", "Only entries known so", &["checked", "measured", "stale", "contradicted", "shown", "said", "uncheckable"], false);
            b.string("card", "Only entries naming this card", false);
            b.integer("from", "Start at this match (paged by 30); default 1", false, Some(1), None);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn read() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_read",
        &["Brain entries read whole by id (brain_search's ids: p:… a playbook entry, g:… a guide entry), each with how it is ", "known and why."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.strings("ids", "Up to 20 ids", true, None);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn check() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_check",
        &["Check brain entries by running them (W.2a): a line is followed on the engine on its needs alone, and on ${LineReach.HANDS} real ", "hands holding its needs, dealt from the deck by the app's own seeds (the same entry on the same deck deals the same ", "hands). It reads back checked (every hand), measured (how often), contradicted (under half, naming no condition), ", "or uncheckable (a card whose effect isn't written — never counted against it). Lines only in this version."].concat(),
        schema(|b| {
            b.string("deck_id", DECK, false);
            b.strings("ids", "Up to ${LineCheck.MOST} ids from brain_search (p:…), lines", true, None);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn candidates() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_candidates",
        &["Patterns the app finds by counting the person's own games and the brain (W.5a): cards whose games are lost more often, ", "entries a run contradicts — each with its counts. A pattern is the app's finding, not a check of any entry and never ", "a number for the guide; and with brain_hypothesis, the hypotheses already registered and their verdicts. Off unless ", "the person has turned the brain's insights on."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

fn hypothesis() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_hypothesis",
        &["Registers a candidate as a hypothesis, fixed before it is tested (W.5a): your statement and what would show it. The app ", "tests it on the person's games logged after now — never the ones that suggested it — and says supported, refuted or ", "inconclusive by code, each hypothesis spending its share of the deck's 5 %. A refuted one is never tested again."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
            b.string("candidate", "The candidate's id (brain_candidates)", true);
            b.string("statement", "What you claim, in a sentence", true);
            b.string("shows", "What would show it: the counts that would support it", true);
        }),
        ToolGroup::Meta,
    );
    spec.phase = 3;
    spec
}

fn measure() -> ToolSpec {
    let mut spec = ToolSpec::new(
        "brain_measure",
        &["Whether the deck's brain makes you play better, as far as it is measured (W.6a): the exam against its control (the same ", "positions with nothing learned), your predictions split by how much of the brain stood checked, and your last ", "report's scores beside them as your own estimate. What has too little behind it says \"not measured\"."].concat(),
        schema(|b| {
            b.string("deck_id", "A deck's id, or 'open' for the builder's deck (the default)", false);
        }),
        ToolGroup::Look,
    );
    spec.phase = 3;
    spec
}

/// `BrainTools.all`.
#[must_use]
pub fn all() -> Vec<ToolSpec> {
    vec![state(), search(), read(), check(), candidates(), hypothesis(), measure()]
}

/// `BrainTools.names`.
#[must_use]
pub fn names() -> Vec<String> {
    names_of(&all())
}

/// `BrainTools.reading`: everything but the check, which writes a proof.
#[must_use]
pub fn reading() -> Vec<String> {
    names_of(&[state(), search(), read(), candidates(), measure()])
}
