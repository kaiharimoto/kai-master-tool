//! `core/ai/ToolTiers.kt`: what a tool does, by tier. The person chooses what Ai may do by tier, never tool by tool,
//! and every tool is in exactly one; a call may be judged by more ([`tiers_of`]), the strictest winning.
//!
//! The catalogue is R6.1b's. What [`of`] reads from it is held here as data, in Kotlin's order: `AiTools.readOnly`
//! ([`READ_ONLY`]), `CrewTools.names` ([`CREW`]) and `ClaudeTools.names` ([`CLAUDE`]). The `ai-tiers` lane asks
//! every tool the catalogue offers and the lists themselves, so a catalogue change moves its fixture.
//!
//! Borrowed from `core/prefs/NeuePreferences.kt`, which the tiers read: a policy's strictness and the stricter of two
//! (`TierCeiling.strict`, `stricter`), whether a ceiling gives nothing ([`TierCeiling::within`]), and the connection a
//! setting names ([`AiPrefs::connection`]). From `core/world/WorldCodec.kt`: a script's language by its name
//! ([`lang`]).
//!
//! Parity lane: `ai-tiers`.

use crate::json::Object;
use crate::kotlin;
use crate::stored::generated::{AiConnection, AiPrefs, TierCeiling};

use super::tool_spec::{self, ToolSpec};

/// `ToolTier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolTier {
    /// `READ`: it reads the app, or talks with the person, always allowed.
    Read,
    /// `WRITE`: it changes something of the person's.
    Write,
    /// `DESTRUCTIVE`: it deletes something that cannot be undone.
    Destructive,
    /// `OUTWARD`: it reaches outside the app.
    Outward,
}

impl ToolTier {
    /// Every tier, in Kotlin's order.
    pub const ENTRIES: [Self; 4] = [Self::Read, Self::Write, Self::Destructive, Self::Outward];

    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Read => "READ",
            Self::Write => "WRITE",
            Self::Destructive => "DESTRUCTIVE",
            Self::Outward => "OUTWARD",
        }
    }

    /// `words`: the tier in Settings' words.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Read => "Reading the app",
            Self::Write => "Changing your decks, notes, settings and the table",
            Self::Destructive => "Deleting",
            Self::Outward => "Reaching outside the app: the web, YGOPRODeck, Yugipedia, Gemini",
        }
    }
}

/// `TierPrefs.ALLOW`.
pub const ALLOW: &str = "allow";
/// `TierPrefs.ASK`.
pub const ASK: &str = "ask";
/// `TierPrefs.OFF`.
pub const OFF: &str = "off";

/// `ToolTiers.OUTWARD`: tools that reach outside the app.
pub const OUTWARD: &[&str] = &[
    "web_search",
    "web_fetch",
    "rulings",
    "archetype_guide",
    "banlist",
    "past_format",
    "ygopro_tournament_decks",
    "ygopro_deck",
    "ygopro_field_snapshot",
    "ygopro_player",
    "import_ygopro_deck",
    "field_profile",
    "field_compare",
    "watch_video",
];

/// `CrewTools.names`: a crew's tools, which only talk.
pub const CREW: &[&str] = &[
    "agent_roles",
    "agent_spawn",
    "agent_wait",
    "agent_send",
    "agent_inbox",
    "agent_status",
    "agent_cancel",
    "profile_propose",
];

/// `ClaudeTools.names`: a word to Claude at the desk.
pub const CLAUDE: &[&str] = &["tell_claude"];

/// The tools that only talk with the person or think aloud, before the crew's and Claude's.
const TALKING: &[&str] =
    &["ask_user", "express", "todo_write", "compact", "delegate", "consult", "navigate", "show_in_pool", "predict"];

/// `ToolTiers.CONVERSATION`: tools that only talk with the person or think aloud, the crew's and Claude's included.
#[must_use]
pub fn conversation() -> Vec<&'static str> {
    TALKING.iter().chain(CREW).chain(CLAUDE).copied().collect()
}

/// `AiTools.readOnly`, every list it joins included.
pub const READ_ONLY: &[&str] = &[
    "app_state",
    "list_decks",
    "get_deck",
    "validate_deck",
    "analyze_deck",
    "get_settings",
    "list_webs",
    "get_web",
    "get_siding",
    "side_coverage",
    "side_choose",
    "proposals_scored",
    "past_format",
    "similar_cards",
    "compare_versions",
    "run_instrument",
    "search_cards",
    "card_info",
    "memory_read",
    "skill_view",
    "session_search",
    "ygopro_tournament_decks",
    "ygopro_deck",
    "ygopro_field_snapshot",
    "ygopro_player",
    "field_profile",
    "field_compare",
    "calculate",
    "hand_odds",
    "web_search",
    "web_fetch",
    "rulings",
    "archetype_guide",
    "banlist",
    "prep_state",
    "matchup_matrix",
    "expected_winrate",
    "resolve_cards",
    "context_status",
    "recall",
    "watch_video",
    "present_state",
    "present_view",
    "duel_state",
    "duel_moves",
    "duel_solve",
    "duel_search",
    "duel_log",
    "duel_records",
    "duel_ladder",
    "duel_review",
    "match_results",
    "world_state",
    "world_read",
    "shootout_state",
    "shootout_results",
    "shootout_whatif",
    "fx_state",
    "mapper_library",
    "train_status",
    "eval_heldout",
    "playbook_search",
    "playbook_read",
    "playbook_gaps",
    "course_search",
    "course_open",
    "brain_state",
    "brain_search",
    "brain_read",
    "brain_candidates",
    "brain_measure",
    "usage_status",
    "code_run",
    "code_list",
    "seminar_search",
    "seminar_read",
];

/// `ToolTiers.OUTWARD_CHANGES`: outward tools that keep what they bring in.
pub const OUTWARD_CHANGES: &[&str] = &["import_ygopro_deck"];

/// `ToolTiers.RUNS_PYTHON`: tools that always run the person's own Python.
pub const RUNS_PYTHON: &[&str] = &["train_start"];

/// `ToolTiers.READING_ACTIONS`: the actions of a changing tool that only read.
pub const READING_ACTIONS: &[(&str, &[&str])] =
    &[("reader_guide", &["outline", "read_home", "read_chapter", "facts", "suggestions", "review_queue"])];

/// `ToolTiers.DENIED`: what Ai is told when the person answered No.
pub const DENIED: &str = "The person said no. Don't do it unless they ask again.";

const OFF_TAIL: &str = "Only the person turns it back on: don't try again unless they do.";

/// `WorldPaths.LANG_PY`.
const LANG_PY: &str = "py";

/// `WorldPaths.lang(path)`: a script's language by its name's last extension, none for any other.
#[must_use]
pub fn lang(path: &str) -> Option<&'static str> {
    let extension = path.rfind('.').map_or("", |at| &path[at + 1..]);
    match kotlin::lowercase(extension).as_str() {
        "js" | "mjs" => Some("js"),
        "py" => Some(LANG_PY),
        _ => None,
    }
}

/// `TierCeiling.strict(policy)`: allow 0, ask 1, off 2, and an unknown word the strictest.
#[must_use]
pub fn strict(policy: &str) -> i32 {
    match policy {
        ALLOW => 0,
        ASK => 1,
        _ => 2,
    }
}

fn fit(p: &str) -> &str {
    if [ALLOW, ASK, OFF].contains(&p) { p } else { OFF }
}

/// `TierCeiling.stricter(a, b)`: the stricter of two policies, an unknown word read as off.
#[must_use]
pub fn stricter(a: &str, b: &str) -> String {
    if strict(a) >= strict(b) { fit(a) } else { fit(b) }.to_string()
}

impl TierCeiling {
    /// `TierCeiling.sanitised()`: each tier a policy, an unknown word off.
    #[must_use]
    pub fn fitted(&self) -> Self {
        Self {
            write: fit(&self.write).to_string(),
            outward: fit(&self.outward).to_string(),
            destructive: fit(&self.destructive).to_string(),
        }
    }

    /// `TierCeiling.within(other)`: every tier of this ceiling at least as strict as `other`'s, so moving from `other`
    /// to this one gives nothing.
    #[must_use]
    pub fn within(&self, other: &Self) -> bool {
        let (a, b) = (self.fitted(), other.fitted());
        strict(&a.write) >= strict(&b.write)
            && strict(&a.outward) >= strict(&b.outward)
            && strict(&a.destructive) >= strict(&b.destructive)
    }
}

impl AiPrefs {
    /// `AiPrefs.connection`: the active connection, else the first, else none.
    #[must_use]
    pub fn connection(&self) -> Option<&AiConnection> {
        self.connections
            .iter()
            .find(|c| self.active.as_deref() == Some(c.id.as_str()))
            .or_else(|| self.connections.first())
    }
}

/// `ToolTiers.readsOnly(spec, input)`: this call's action is one of the tool's reading ones.
#[must_use]
pub fn reads_only(spec: &ToolSpec, input: Option<&Object>) -> bool {
    let Some((_, reading)) = READING_ACTIONS.iter().find(|(name, _)| *name == spec.name) else { return false };
    let Some(input) = input else { return false };
    if spec.destructive {
        return false;
    }
    tool_spec::string(input, "action").is_some_and(|a| reading.contains(&kotlin::trim(a)))
}

/// `ToolTiers.of(spec)`: the tier of a tool, exactly one, whatever a call asks.
#[must_use]
pub fn of(spec: &ToolSpec) -> ToolTier {
    let name = spec.name.as_str();
    if spec.destructive {
        ToolTier::Destructive
    } else if OUTWARD.contains(&name) {
        ToolTier::Outward
    } else if READ_ONLY.contains(&name) || conversation().contains(&name) {
        ToolTier::Read
    } else {
        ToolTier::Write
    }
}

/// `ToolTiers.tiersOf(spec, input)`: every tier a call is judged by, its own first, each once.
#[must_use]
pub fn tiers_of(spec: &ToolSpec, input: Option<&Object>) -> Vec<ToolTier> {
    let mut out = vec![if reads_only(spec, input) { ToolTier::Read } else { of(spec) }];
    let mut add = |t: ToolTier| {
        if !out.contains(&t) {
            out.push(t);
        }
    };
    if OUTWARD_CHANGES.contains(&spec.name.as_str()) {
        add(ToolTier::Write);
    }
    if runs_python(spec, input) {
        add(ToolTier::Outward);
    }
    if deletes(spec, input) {
        add(ToolTier::Destructive);
    }
    out
}

/// `ToolTiers.runsPython(spec, input)`: a tool that always does, or a `world_run` of a `.py` path or in `py`.
#[must_use]
pub fn runs_python(spec: &ToolSpec, input: Option<&Object>) -> bool {
    if RUNS_PYTHON.contains(&spec.name.as_str()) {
        return true;
    }
    let Some(input) = input.filter(|_| spec.name == "world_run") else { return false };
    let path = tool_spec::string(input, "path").map(kotlin::trim).filter(|p| !p.is_empty());
    tool_spec::string(input, "lang").is_some_and(|l| kotlin::lowercase(kotlin::trim(l)) == LANG_PY)
        || path.is_some_and(|p| lang(p) == Some(LANG_PY))
}

/// `ToolTiers.deletes(spec, input)`: a destructive tool, or an app of Ai World deleted.
#[must_use]
pub fn deletes(spec: &ToolSpec, input: Option<&Object>) -> bool {
    spec.destructive
        || (spec.name == "world_app"
            && input.is_some_and(|i| {
                tool_spec::string(i, "action").is_some_and(|a| kotlin::lowercase(kotlin::trim(a)) == "delete")
            }))
}

/// `ToolTiers.policy(tier, prefs, connection)`: what the settings allow for a tier on the connection the run began on,
/// the connection's ceiling only ever stricter.
#[must_use]
pub fn policy(tier: ToolTier, prefs: &AiPrefs, connection: Option<&AiConnection>) -> String {
    let chosen = chosen(tier, prefs);
    let Some(ceiling) = connection.map(|c| &c.ceiling) else { return chosen };
    match tier {
        ToolTier::Read => chosen,
        ToolTier::Write => stricter(&chosen, &ceiling.write),
        ToolTier::Outward => stricter(&chosen, &ceiling.outward),
        ToolTier::Destructive => stricter(&chosen, &ceiling.destructive),
    }
}

/// `ToolTiers.chosen(tier, prefs)`: what the person chose, before any ceiling; Deleting asked unless never asked, or
/// off.
#[must_use]
pub fn chosen(tier: ToolTier, prefs: &AiPrefs) -> String {
    match tier {
        ToolTier::Read => ALLOW.to_string(),
        ToolTier::Write => prefs.tiers.write.clone(),
        ToolTier::Outward => prefs.tiers.outward.clone(),
        ToolTier::Destructive => {
            if prefs.tiers.destructive == OFF {
                OFF.to_string()
            } else if prefs.always_allow {
                ALLOW.to_string()
            } else {
                ASK.to_string()
            }
        }
    }
}

/// `ToolTiers.capped(tier, prefs, connection)`: whether the connection's ceiling makes the tier stricter.
#[must_use]
pub fn capped(tier: ToolTier, prefs: &AiPrefs, connection: Option<&AiConnection>) -> bool {
    policy(tier, prefs, connection) != chosen(tier, prefs)
}

/// `ToolTiers.policy(spec, prefs, connection)`: a tool as offered, before any call.
#[must_use]
pub fn spec_policy(spec: &ToolSpec, prefs: &AiPrefs, connection: Option<&AiConnection>) -> String {
    policy_for(spec, None, prefs, connection)
}

/// `ToolTiers.policyFor(spec, input, prefs, connection)`: the strictest of every tier the call is judged by. A call
/// judged by one tier answers that tier's policy as the settings word it.
#[must_use]
pub fn policy_for(
    spec: &ToolSpec,
    input: Option<&Object>,
    prefs: &AiPrefs,
    connection: Option<&AiConnection>,
) -> String {
    let mut policies = tiers_of(spec, input).into_iter().map(|t| policy(t, prefs, connection));
    let first = policies.next().unwrap_or_default();
    policies.fold(first, |a, b| stricter(&a, &b))
}

/// `ToolTiers.asking(spec, input, prefs, connection)`: the tiers of this call that ask the person first.
#[must_use]
pub fn asking(
    spec: &ToolSpec,
    input: Option<&Object>,
    prefs: &AiPrefs,
    connection: Option<&AiConnection>,
) -> Vec<ToolTier> {
    tiers_of(spec, input).into_iter().filter(|t| policy(*t, prefs, connection) == ASK).collect()
}

/// `ToolTiers.offered(specs, prefs, connection)`: the tools the person has not turned off.
#[must_use]
pub fn offered<'a>(specs: &'a [ToolSpec], prefs: &AiPrefs, connection: Option<&AiConnection>) -> Vec<&'a ToolSpec> {
    specs.iter().filter(|s| spec_policy(s, prefs, connection) != OFF).collect()
}

/// `ToolTiers.serverWeb(prefs, connection)`: whether the provider may reach the web on its own side.
#[must_use]
pub fn server_web(prefs: &AiPrefs, connection: Option<&AiConnection>) -> bool {
    policy(ToolTier::Outward, prefs, connection) == ALLOW
}

/// `ToolTiers.switchRefusal(from, to)`: why a run on `from` may not switch to `to`, never to one that may do more.
#[must_use]
pub fn switch_refusal(from: Option<&AiConnection>, to: &AiConnection) -> Option<String> {
    let now = &from?.ceiling;
    if to.ceiling.within(now) {
        None
    } else {
        let name = if kotlin::is_blank(&to.label) { &to.provider } else { &to.label };
        Some(format!(
            "{name} may do more than this connection in Settings \u{203a} Ai, so only the person switches to it."
        ))
    }
}

/// `ToolTiers.offWords(spec, prefs, connection, input)`: what Ai is told when a tool's tier is off, by the person or by
/// the connection's ceiling, and why the call needs that tier when its tool alone would not.
#[must_use]
pub fn off_words(
    spec: &ToolSpec,
    prefs: Option<&AiPrefs>,
    connection: Option<&AiConnection>,
    input: Option<&Object>,
) -> String {
    let own = of(spec);
    let tier =
        prefs.and_then(|p| tiers_of(spec, input).into_iter().find(|t| policy(*t, p, connection) == OFF)).unwrap_or(own);
    let ceiling = prefs.is_some_and(|p| chosen(tier, p) != OFF && policy(tier, p, connection) == OFF);
    let why = if tier == own {
        ""
    } else if tier == ToolTier::Outward && RUNS_PYTHON.contains(&spec.name.as_str()) {
        ": the trainer runs as a program on this computer, with the person's own Python, which can reach the network"
    } else if tier == ToolTier::Outward && runs_python(spec, input) {
        ": Python runs as a program on this computer and can reach the network (JavaScript runs inside the app)"
    } else if tier == ToolTier::Write {
        ": it keeps what it brings in, which is a change"
    } else if tier == ToolTier::Destructive {
        ": deleting cannot be undone"
    } else {
        ""
    };
    format!(
        "{} is turned off {} in Settings \u{203a} Ai, so {} does not run{why}. {OFF_TAIL}",
        tier.words(),
        if ceiling { "for this connection" } else { "for Ai" },
        spec.name
    )
}

/// `ToolTiers.refused(content)`: whether a tool's answer is the person's refusal.
#[must_use]
pub fn refused(content: &str) -> bool {
    content == DENIED || content.ends_with(OFF_TAIL)
}
