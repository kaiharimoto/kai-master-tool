//! `core/ai/crew/ReviewTargets.kt`: which writes of a crew the person reviews, tool by tool: a [`REVIEWED`] tool's file and
//! how its change is kept ([`target`]), and for every other changing tool why it is not ([`UNREVIEWED`]).
//!
//! Parity lane: `crew-review`.

use super::crew_review::{BOOK, FILE, MEMORY, PLAYBOOK};
use super::scope_targets::{AGENT, USER};
use super::taint;
use crate::ai::code::code_package;
use crate::ai::memory::ai_memory::{self, MemoryKind};
use crate::ai::playbook::playbook;
use crate::ai::report::book::guide_book;
use crate::ai::report::session_report;
use crate::ai::skills::skills;
use crate::ai::tool_spec;
use crate::json::Object;
use crate::kotlin;

/// `ReviewTargets.REVIEWED`.
pub const REVIEWED: &[&str] =
    &["memory", "playbook_write", "playbook_check", "code_propose", "reader_guide", "session_report", "skill_manage"];

/// `ReviewTargets.NONE_YET`: kept in one of the app's own stores and not in a file of Ai's.
pub const NONE_YET: &str = "no review yet: kept in one of the app's own stores";

/// `ReviewTargets.UNREVIEWED`: every other changing tool, with why its writes make no row.
pub const UNREVIEWED: &[(&str, &[&str])] = &[
    ("refused under a swarm: it is the person's", &["edit_deck", "undo", "run_action"]),
    (
        "an ask or a proposal: nothing changes until the person acts on it",
        &["deck_propose", "value_propose", "fx_request", "match_request", "schedule_run", "rule_draft"],
    ),
    (
        "what it keeps is worked out by the app's own code",
        &[
            "mapper_starters",
            "mapper_map",
            "mapper_stress",
            "mapper_ablate",
            "mapper_solve",
            "deck_compare",
            "deck_ratios",
            "train_start",
            "train_gate",
            "train_pause",
            "train_tune",
            "brain_check",
            "fx_check",
            "course_replays",
        ],
    ),
    (
        "it opens or reads: nothing of the person's changes",
        &[
            "open_deck",
            "export_deck",
            "course_state",
            "course_chapters",
            "course_read",
            "course_frames",
            "course_pictures",
            "course_cards",
            "notes_coverage",
            "browser_open",
            "browser_read",
            "browser_elements",
            "browser_click",
            "browser_scroll",
            "browser_screenshot",
            "replay_read",
            "replay_library",
        ],
    ),
    ("a course study's own notes, kept with the course", &["course_notes", "course_page_save", "replay_notes"]),
    (
        "the duel table's own log keeps it and takes it back",
        &["duel_act", "duel_peek", "duel_setup", "duel_watch", "duel_opponent"],
    ),
    ("what a run says of its own goal: it changes nothing of the deck, and the app alone judges the goal", &["goal"]),
    ("judged by the package's own gates on this device", &["code_admit", "code_apply"]),
    (
        "Ai's own computer: files the person sees there",
        &["world_new", "world_write", "world_run", "world_tool", "world_show", "world_app", "world_open"],
    ),
    (
        NONE_YET,
        &[
            "set_groups",
            "rename_deck",
            "save_deck",
            "delete_deck",
            "set_siding_plan",
            "new_deck",
            "import_deck",
            "import_ygopro_deck",
            "create_web",
            "add_deck_to_web",
            "set_web_entry",
            "set_web_notes",
            "remove_from_web",
            "delete_web",
            "set_setting",
            "set_event",
            "log_game",
            "drill",
            "present_edit",
            "duel_combo",
            "duel_ruling",
            "mapper_preset",
            "fx_target",
            "brain_hypothesis",
            "shootout_judge",
            "shootout_rubric",
            "shootout_priors",
        ],
    ),
];

/// `ReviewTargets.NOT_AFTER_OUTSIDE`: of those with no review yet, the ones that delete or change how the app behaves.
pub const NOT_AFTER_OUTSIDE: &[&str] = &["delete_deck", "delete_web", "remove_from_web", "set_setting"];

/// `ReviewTargets.outsideRefusal(tool, outside)`: why `tool` is refused to a task that read outside the app: it can
/// neither wait for a Keep nor be taken back. Judged as the tool is about to run.
#[must_use]
pub fn outside_refusal(tool: &str, outside: &[String]) -> Option<String> {
    let refused = !outside.is_empty() && NOT_AFTER_OUTSIDE.contains(&tool);
    refused.then(|| {
        format!(
            "Not done: this task {}, and what {tool} does can neither wait for the person's Keep nor be taken back. Write in your report what should change and why, for the person to do.",
            taint::words(outside)
        )
    })
}

/// `ReviewTargets.target(tool, resource)`: the file a write changes and its kind; none for one not reviewed.
#[must_use]
pub fn target(tool: &str, resource: &str) -> Option<(String, &'static str)> {
    let (kind, id) = resource.split_once(':').unwrap_or((resource, ""));
    let named = !kotlin::is_blank(id);
    match (tool, kind) {
        ("memory", "guide") => Some((ai_memory::path(MemoryKind::Guide, Some(id)), MEMORY)),
        ("memory", "notes") => Some((ai_memory::path(MemoryKind::Deck, Some(id)), MEMORY)),
        ("memory", "web") => Some((ai_memory::path(MemoryKind::Web, Some(id)), MEMORY)),
        ("memory", USER) => Some((ai_memory::path(MemoryKind::User, None), MEMORY)),
        ("memory", AGENT) => Some((ai_memory::path(MemoryKind::Agent, None), MEMORY)),
        ("playbook_write" | "playbook_check", "playbook") => Some((playbook::path(id), PLAYBOOK)),
        ("code_propose", "brain") => Some((code_package::manifest(id), FILE)),
        ("reader_guide", "deck") if named => Some((guide_book::path(id), BOOK)),
        ("session_report", "deck") if named => Some((session_report::path(id), FILE)),
        ("skill_manage", "skill") if named => Some((skills::path(id), FILE)),
        _ => None,
    }
}

/// `ReviewTargets.resources(tool, input, claimed)`: what the root's write is reviewed on: what an agent would claim for it,
/// and the two writes no agent may make, Ai's notes on the person and on itself and its skills.
#[must_use]
pub fn resources(tool: &str, input: &Object, claimed: Option<Vec<String>>) -> Vec<String> {
    match tool {
        "memory" => match tool_spec::string(input, "scope").map(kotlin::trim) {
            Some("deck" | "guide" | "web") => claimed.unwrap_or_default(),
            Some("agent") => vec![AGENT.to_string()],
            _ => vec![USER.to_string()],
        },
        "skill_manage" => vec![format!("skill:{}", skills::slug(tool_spec::string(input, "name").unwrap_or_default()))],
        _ => claimed.unwrap_or_default(),
    }
}
