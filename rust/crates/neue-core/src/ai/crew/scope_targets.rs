//! `core/ai/crew/ScopeTargets.kt`: what a change touches, declared tool by tool: the targets a crew's scope is held to,
//! never guessed from an input's keys. A tool with no declaration touches what no scope but "*" names.
//!
//! Parity lane: `crew-claims`.

use crate::ai::tool_spec;
use crate::json::Object;
use crate::kotlin;

/// `ScopeTargets.USER`.
pub const USER: &str = "user";
/// `ScopeTargets.AGENT`.
pub const AGENT: &str = "agent";
/// `ScopeTargets.SKILLS`.
pub const SKILLS: &str = "skills";
/// `ScopeTargets.SETTINGS`.
pub const SETTINGS: &str = "settings";
/// `ScopeTargets.DECKS_NEW`.
pub const DECKS_NEW: &str = "decks:new";
/// `ScopeTargets.WEBS_NEW`.
pub const WEBS_NEW: &str = "webs:new";
/// `ScopeTargets.PREP`.
pub const PREP: &str = "prep";
/// `ScopeTargets.PRESENT`.
pub const PRESENT: &str = "present";
/// `ScopeTargets.DUEL`.
pub const DUEL: &str = "duel";
/// `ScopeTargets.WORLD`.
pub const WORLD: &str = "world";
/// `ScopeTargets.EFFECTS`.
pub const EFFECTS: &str = "effects";
/// `ScopeTargets.ENGINE`.
pub const ENGINE: &str = "engine";
/// `ScopeTargets.SHOOTOUT`.
pub const SHOOTOUT: &str = "shootout";
/// `ScopeTargets.COURSE`.
pub const COURSE: &str = "course";
/// `ScopeTargets.FILES`.
pub const FILES: &str = "files";
/// `ScopeTargets.SCHEDULES`.
pub const SCHEDULES: &str = "schedules";

/// `ScopeTargets.course(id)`: one course's study, never every course.
#[must_use]
pub fn course(id: &str) -> String {
    format!("{COURSE}:{id}")
}

/// `ScopeTargets.notes(webId)`: the notes kept in a web's file, apart from the web itself.
#[must_use]
pub fn notes(web_id: &str) -> String {
    format!("notes:web:{web_id}")
}

/// About one deck: the one its `deck_id` names, else the deck open in the builder.
const DECK: &[&str] = &[
    "open_deck",
    "edit_deck",
    "set_groups",
    "rename_deck",
    "save_deck",
    "undo",
    "delete_deck",
    "deck_propose",
    "set_siding_plan",
    "playbook_write",
    "playbook_check",
    "session_report",
    "reader_guide",
    "mapper_starters",
    "mapper_map",
    "mapper_stress",
    "mapper_ablate",
    "deck_compare",
    "deck_ratios",
    "match_request",
    "train_start",
    "train_gate",
    "fx_target",
    "brain_check",
    "code_propose",
    "code_admit",
    "code_apply",
    "brain_hypothesis",
    "rule_draft",
    "goal",
];

/// About one web: the one its `web_id` names, else the web in view.
const WEB: &[&str] =
    &["add_deck_to_web", "set_web_entry", "set_web_notes", "remove_from_web", "delete_web", "import_ygopro_deck"];

/// About an area of the app, whatever their input says.
const AREA: &[(&str, &str)] = &[
    ("export_deck", FILES),
    ("schedule_run", SCHEDULES),
    ("new_deck", DECKS_NEW),
    ("import_deck", DECKS_NEW),
    ("create_web", WEBS_NEW),
    ("run_action", SETTINGS),
    ("set_setting", SETTINGS),
    ("skill_manage", SKILLS),
    ("set_event", PREP),
    ("log_game", PREP),
    ("drill", PREP),
    ("present_edit", PRESENT),
    ("duel_opponent", DUEL),
    ("duel_act", DUEL),
    ("duel_peek", DUEL),
    ("duel_setup", DUEL),
    ("duel_combo", DUEL),
    ("duel_ruling", DUEL),
    ("duel_watch", DUEL),
    ("value_propose", ENGINE),
    ("mapper_preset", ENGINE),
    ("mapper_solve", ENGINE),
    ("train_pause", ENGINE),
    ("train_tune", ENGINE),
    ("world_new", WORLD),
    ("world_write", WORLD),
    ("world_run", WORLD),
    ("world_tool", WORLD),
    ("world_show", WORLD),
    ("world_app", WORLD),
    ("world_open", WORLD),
    ("shootout_judge", SHOOTOUT),
    ("shootout_rubric", SHOOTOUT),
    ("shootout_priors", SHOOTOUT),
    ("fx_check", EFFECTS),
    ("fx_request", EFFECTS),
    ("course_state", COURSE),
    ("course_chapters", COURSE),
    ("course_read", COURSE),
    ("course_frames", COURSE),
    ("course_pictures", COURSE),
    ("course_notes", COURSE),
    ("course_page_save", COURSE),
    ("browser_open", COURSE),
    ("browser_read", COURSE),
    ("browser_elements", COURSE),
    ("browser_click", COURSE),
    ("browser_scroll", COURSE),
    ("browser_screenshot", COURSE),
    ("replay_read", COURSE),
    ("replay_notes", COURSE),
    ("course_replays", COURSE),
    ("course_cards", COURSE),
    ("notes_coverage", COURSE),
    ("replay_library", COURSE),
];

/// `ScopeTargets.DECLARED`: every tool with a declaration.
#[must_use]
pub fn declared() -> Vec<&'static str> {
    DECK.iter().chain(WEB).copied().chain(AREA.iter().map(|(name, _)| *name)).chain(["memory"]).collect()
}

/// `ScopeTargets.of(name, input, openDeck, webInView)`: what a call touches; a deck or web it cannot name is an empty
/// target, refused by any scope.
#[must_use]
pub fn of(name: &str, input: &Object, open_deck: Option<&str>, web_in_view: Option<&str>) -> Option<Vec<String>> {
    let given = |key: &str| tool_spec::string(input, key).map(kotlin::trim);
    let deck = open_deck.unwrap_or_default();
    let web = web_in_view.unwrap_or_default();
    let target = if DECK.contains(&name) {
        format!("deck:{}", given("deck_id").filter(|d| *d != "open").unwrap_or(deck))
    } else if WEB.contains(&name) {
        format!("web:{}", given("web_id").unwrap_or(web))
    } else if name == "memory" {
        // It writes "the one in scope": the deck's notes and guide are the open deck's, a web's the web's.
        match given("scope") {
            Some("deck" | "guide") => format!("deck:{deck}"),
            Some("web") => format!("web:{web}"),
            Some("agent") => AGENT.to_string(),
            _ => USER.to_string(),
        }
    } else {
        AREA.iter().find(|(tool, _)| *tool == name)?.1.to_string()
    };
    Some(vec![target])
}
