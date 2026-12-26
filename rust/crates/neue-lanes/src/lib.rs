//! The parity lanes' Rust side.
//!
//! `fixtures/parity` holds Kotlin's answers, lane by lane. For each lane this crate has the function that answers a
//! case's input from the ported code, in the shape Kotlin's exporter wrote its own answer ([`LANES`]), and the two
//! runs that hold the port to them:
//!
//! - [`run_all`] answers every case of every lane and compares.
//! - [`controls`] proves the comparison can fail: it changes Kotlin's answers and requires each change to be noticed.
//! - [`mutants`] lists wrong ports, and `cargo xtask mutants` requires each lane to catch its own.
//!
//! `cargo test` runs both on every platform; `cargo xtask parity` runs both and prints the counts, and CI's parity
//! job points it at a fresh export from the Kotlin tree at the same commit.
//!
//! A runner computes. It never returns what it was given as the expectation, because it is never given one: a
//! runner's argument is the case's input alone.

use std::num::NonZero;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;

use neue_parity::{FixtureError, LaneOutcome, Manifest, control, diff, load_lane, read_manifest, run_lane, verify};
use serde_json::Value;

mod ai;
mod ai_outside;
mod ai_reach;
mod ai_servers;
mod ai_tools;
mod anthropic;
mod builder_pieces;
mod card_sets;
mod chessy;
mod coach;
mod course;
mod crash;
mod crew;
mod crew_engine;
mod cursor;
mod deck;
mod dollars;
mod duel;
mod duel_ai;
mod duel_dice;
pub mod duel_evening;
mod duel_match;
mod duel_net;
mod duel_search;
mod duel_series;
mod duel_shortcuts;
mod duel_stores;
mod duel_table;
mod duel_tables;
mod duel_talk;
mod duel_verbs;
mod duel_words;
mod effects;
mod effects_library;
mod eval;
mod exam;
mod face;
mod field;
mod field_words;
mod frame;
mod goldfish;
mod guide;
mod guide_export;
mod guide_flow;
mod guide_ink;
mod guide_names;
mod guide_review;
mod guide_style;
mod guide_suggestions;
mod guide_writer;
mod health;
mod input;
mod key_scrub;
mod lab;
mod lab_book;
mod ladder_book;
mod layout;
mod learn;
mod learn_brain;
mod learn_code;
mod learn_insight;
mod learn_line_check;
mod learn_line_read;
mod learn_merges;
mod learn_playbook;
mod learn_predict;
mod learn_proposals;
mod learn_rules;
mod learn_skills;
mod learn_sleep;
mod library;
mod lounge;
mod mapper;
mod material_time;
pub mod mutants;
mod operator;
mod operator_desk;
mod pdf;
mod petting;
mod phone;
mod pool;
mod prep;
mod prep_kept;
mod present;
mod present_edits;
mod present_made;
mod present_stage;
mod profiles;
mod remote;
mod runners;
mod search;
mod seminar;
mod settings;
mod sheets;
mod shootout;
mod shootout_bench;
mod shootout_teach;
mod siding;
mod site;
mod sounds;
mod store;
mod stored;
mod sums;
mod swarm;
mod swarm_keep;
mod sync;
mod sync_cloud;
mod sync_engine;
mod takes;
mod train;
mod typed;
mod voice;
mod world_avatar;
mod world_desk;
mod world_library;
mod world_pages;
mod world_study;
mod zen;

pub use effects::laid as reference_table;

/// One lane's Rust side.
pub struct LaneRunner {
    /// The lane's name, as the manifest has it.
    pub name: &'static str,
    /// The fewest cases the lane may hold: its count when it last changed, so a case taken out shows here as a
    /// lowered number in the same commit. It holds how many questions there are and not which; a question is held
    /// by the wrong ports in [`mutants`] that fail on it.
    pub at_least: usize,
    /// The port's answer to a case's input.
    pub answer: fn(&Value) -> Value,
}

/// Every lane the port answers. A lane in the fixtures with no runner here fails [`run_all`], and so does a runner
/// with no lane.
pub const LANES: &[LaneRunner] = &[
    LaneRunner { name: "ai-brain", at_least: 105, answer: learn_brain::ai_brain },
    LaneRunner { name: "ai-calc", at_least: 219, answer: ai::ai_calc },
    LaneRunner { name: "ai-catalogue", at_least: 316, answer: ai_tools::ai_catalogue },
    LaneRunner { name: "ai-code", at_least: 95, answer: learn_code::ai_code },
    LaneRunner { name: "ai-compaction", at_least: 129, answer: ai::ai_compaction },
    LaneRunner { name: "ai-evidence", at_least: 591, answer: ai_tools::ai_evidence },
    LaneRunner { name: "ai-insight", at_least: 61, answer: learn_insight::ai_insight },
    LaneRunner { name: "ai-line-check", at_least: 41, answer: learn_line_check::ai_line_check },
    LaneRunner { name: "ai-line-read", at_least: 10, answer: learn_line_read::ai_line_read },
    LaneRunner { name: "ai-loop", at_least: 72, answer: ai::ai_loop },
    LaneRunner { name: "ai-memory", at_least: 166, answer: ai_tools::ai_memory },
    LaneRunner { name: "ai-playbook", at_least: 107, answer: learn_playbook::ai_playbook },
    LaneRunner { name: "ai-predict", at_least: 112, answer: learn_predict::ai_predict },
    LaneRunner { name: "ai-prompt", at_least: 160, answer: ai_tools::ai_prompt },
    LaneRunner { name: "ai-proposals", at_least: 86, answer: learn_proposals::ai_proposals },
    LaneRunner { name: "ai-providers", at_least: 68, answer: ai_tools::ai_providers },
    LaneRunner { name: "ai-rules", at_least: 101, answer: learn_rules::ai_rules },
    LaneRunner { name: "ai-session", at_least: 560, answer: ai::ai_session },
    LaneRunner { name: "ai-settings", at_least: 1218, answer: ai_tools::ai_settings },
    LaneRunner { name: "ai-skills", at_least: 78, answer: learn_skills::ai_skills },
    LaneRunner { name: "ai-sleep", at_least: 203, answer: learn_sleep::ai_sleep },
    LaneRunner { name: "ai-text", at_least: 123, answer: ai_tools::ai_text },
    LaneRunner { name: "ai-tiers", at_least: 442, answer: ai::ai_tiers },
    LaneRunner { name: "ai-trace", at_least: 241, answer: ai::ai_trace },
    LaneRunner { name: "ai-windows", at_least: 47, answer: ai::ai_windows },
    LaneRunner { name: "ai-wire", at_least: 152, answer: ai::ai_wire },
    LaneRunner { name: "ai-words", at_least: 27, answer: ai_tools::ai_words },
    LaneRunner { name: "app-version", at_least: 145, answer: runners::app_version },
    LaneRunner { name: "art-crop", at_least: 60, answer: library::art_crop },
    LaneRunner { name: "art-frame", at_least: 33, answer: phone::art_frame },
    LaneRunner { name: "author-exam", at_least: 444, answer: exam::author_exam },
    LaneRunner { name: "back-chain", at_least: 37, answer: cursor::back_chain },
    LaneRunner { name: "banlist-plan", at_least: 77, answer: runners::banlist_plan },
    LaneRunner { name: "banlists", at_least: 134, answer: runners::banlists },
    LaneRunner { name: "backup-paths", at_least: 127, answer: stored::backup_paths },
    LaneRunner { name: "base45", at_least: 126, answer: runners::base45 },
    LaneRunner { name: "card-lists", at_least: 6, answer: builder_pieces::card_lists },
    LaneRunner { name: "desk-lean", at_least: 16, answer: builder_pieces::desk_lean },
    LaneRunner { name: "group-cards", at_least: 15, answer: builder_pieces::group_cards },
    LaneRunner { name: "group-drafts", at_least: 20, answer: builder_pieces::group_drafts },
    LaneRunner { name: "group-sets", at_least: 47, answer: builder_pieces::group_sets },
    LaneRunner { name: "group-stats", at_least: 24, answer: builder_pieces::group_stats },
    LaneRunner { name: "hand-goals", at_least: 13, answer: builder_pieces::hand_goals },
    LaneRunner { name: "text-first", at_least: 4, answer: builder_pieces::text_first },
    LaneRunner { name: "card-art", at_least: 7, answer: library::card_art },
    LaneRunner { name: "card-filter", at_least: 146, answer: search::card_filter },
    LaneRunner { name: "card-identity", at_least: 14, answer: runners::card_identity },
    LaneRunner { name: "card-index", at_least: 84, answer: search::card_index },
    LaneRunner { name: "card-likeness", at_least: 123, answer: search::card_likeness },
    LaneRunner { name: "card-sets", at_least: 20, answer: card_sets::card_sets },
    LaneRunner { name: "file-names", at_least: 71, answer: card_sets::file_names },
    LaneRunner { name: "cards", at_least: 96, answer: runners::cards },
    LaneRunner { name: "carry-offset", at_least: 37, answer: cursor::carry_offset },
    LaneRunner { name: "clear-of", at_least: 3, answer: |i| effects::packed(duel_dice::clear_of(i)) },
    LaneRunner { name: "command-help", at_least: 98, answer: frame::command_help },
    LaneRunner { name: "course-guard", at_least: 1270, answer: course::course_guard },
    LaneRunner { name: "course-kept", at_least: 322, answer: course::course_kept },
    LaneRunner { name: "course-replays", at_least: 274, answer: course::course_replays },
    LaneRunner { name: "course-study", at_least: 1652, answer: course::course_study },
    LaneRunner { name: "crash-journal", at_least: 241, answer: crash::crash_journal },
    LaneRunner { name: "crash-loop", at_least: 48, answer: settings::crash_loop },
    LaneRunner { name: "crash-status", at_least: 65, answer: crash::crash_status },
    LaneRunner { name: "key-scrub", at_least: 10, answer: key_scrub::key_scrub },
    LaneRunner { name: "typed-dollars", at_least: 10, answer: dollars::typed_dollars },
    LaneRunner { name: "days-typed", at_least: 6, answer: siding::days_typed },
    LaneRunner { name: "deck-editor", at_least: 73, answer: deck::deck_editor },
    LaneRunner { name: "deck-file", at_least: 100, answer: runners::deck_file },
    LaneRunner { name: "deck-fit", at_least: 104, answer: layout::deck_fit },
    LaneRunner { name: "deck-groups", at_least: 35, answer: runners::deck_groups },
    LaneRunner { name: "deck-history", at_least: 48, answer: deck::deck_history },
    LaneRunner { name: "deck-library", at_least: 28, answer: library::deck_library },
    LaneRunner { name: "deck-marks", at_least: 50, answer: deck::deck_marks },
    LaneRunner { name: "deck-qr", at_least: 68, answer: runners::deck_qr },
    LaneRunner { name: "deck-reorder", at_least: 37, answer: layout::deck_reorder },
    LaneRunner { name: "deck-rules", at_least: 56, answer: runners::deck_rules },
    LaneRunner { name: "deck-sort", at_least: 30, answer: deck::deck_sort },
    LaneRunner { name: "deck-text", at_least: 10, answer: runners::deck_text },
    LaneRunner { name: "deck-versions", at_least: 58, answer: library::deck_versions },
    LaneRunner { name: "deck-web", at_least: 16, answer: siding::deck_web },
    LaneRunner { name: "device-tilt", at_least: 45, answer: phone::device_tilt },
    LaneRunner { name: "duel-codec", at_least: 2860, answer: duel::duel_codec },
    LaneRunner { name: "duel-brief", at_least: 94, answer: |i| effects::packed(duel_ai::duel_brief(i)) },
    LaneRunner { name: "duel-combos", at_least: 39, answer: |i| effects::packed(duel_ai::duel_combos(i)) },
    LaneRunner { name: "duel-host", at_least: 53, answer: |i| effects::packed(duel_net::duel_host(i)) },
    LaneRunner { name: "duel-moves", at_least: 40, answer: |i| effects::packed(duel_ai::duel_menu(i)) },
    LaneRunner { name: "web-guard", at_least: 18, answer: |i| effects::packed(ai_outside::web_guard(i)) },
    LaneRunner { name: "ai-spend", at_least: 28, answer: |i| effects::packed(ai_outside::ai_spend(i)) },
    LaneRunner { name: "ai-pictures", at_least: 13, answer: |i| effects::packed(ai_outside::ai_pictures(i)) },
    LaneRunner { name: "ai-video", at_least: 9, answer: |i| effects::packed(ai_outside::ai_video(i)) },
    LaneRunner { name: "ai-advisor", at_least: 69, answer: |i| effects::packed(ai_outside::ai_advisor(i)) },
    LaneRunner { name: "ai-writes", at_least: 24, answer: |i| effects::packed(ai_outside::ai_writes(i)) },
    LaneRunner { name: "field-words", at_least: 94, answer: |i| effects::packed(field_words::field_words(i)) },
    LaneRunner { name: "ai-library", at_least: 102, answer: |i| effects::packed(ai_servers::ai_library(i)) },
    LaneRunner { name: "ai-mcp", at_least: 24, answer: |i| effects::packed(ai_servers::ai_mcp(i)) },
    LaneRunner { name: "ai-cli", at_least: 590, answer: |i| effects::packed(ai_servers::ai_cli(i)) },
    LaneRunner { name: "ai-eval", at_least: 116, answer: |i| effects::packed(eval::ai_eval(i)) },
    LaneRunner { name: "ai-eval-sets", at_least: 12, answer: |i| effects::packed(eval::ai_eval_sets(i)) },
    LaneRunner { name: "ai-trust", at_least: 807, answer: |i| effects::packed(eval::ai_trust(i)) },
    LaneRunner { name: "ai-trials", at_least: 67, answer: |i| effects::packed(eval::ai_trials(i)) },
    LaneRunner { name: "ai-puzzles", at_least: 613, answer: |i| effects::packed(eval::ai_puzzles(i)) },
    LaneRunner { name: "ai-optimize", at_least: 49, answer: |i| effects::packed(eval::ai_optimize(i)) },
    LaneRunner { name: "web-search", at_least: 140, answer: |i| effects::packed(ai_reach::web_search(i)) },
    LaneRunner { name: "web-text", at_least: 33, answer: |i| effects::packed(ai_reach::web_text(i)) },
    LaneRunner { name: "web-hops", at_least: 42, answer: |i| effects::packed(ai_reach::web_hops(i)) },
    LaneRunner { name: "fact-check", at_least: 163, answer: |i| effects::packed(ai_reach::fact_check(i)) },
    LaneRunner { name: "ai-strength", at_least: 5, answer: |i| effects::packed(ai_reach::ai_strength(i)) },
    LaneRunner { name: "anthropic-request", at_least: 473, answer: anthropic::request },
    LaneRunner { name: "anthropic-stream", at_least: 1379, answer: anthropic::stream },
    LaneRunner { name: "world-geometry", at_least: 26, answer: |i| effects::packed(world_desk::world_geometry(i)) },
    LaneRunner { name: "world-desk", at_least: 99, answer: |i| effects::packed(world_desk::world_desk(i)) },
    LaneRunner { name: "world-focus", at_least: 4, answer: |i| effects::packed(world_desk::world_focus(i)) },
    LaneRunner { name: "world-tabs", at_least: 46, answer: |i| effects::packed(world_desk::world_tabs(i)) },
    LaneRunner { name: "world-address", at_least: 4, answer: |i| effects::packed(world_desk::world_address(i)) },
    LaneRunner { name: "world-notices", at_least: 41, answer: |i| effects::packed(world_desk::world_notices(i)) },
    LaneRunner { name: "world-home", at_least: 41, answer: |i| effects::packed(world_desk::world_home(i)) },
    LaneRunner { name: "world-avatar", at_least: 54, answer: |i| effects::packed(world_avatar::world_avatar(i)) },
    LaneRunner { name: "world-path", at_least: 48, answer: |i| effects::packed(world_avatar::world_path(i)) },
    LaneRunner { name: "world-status", at_least: 13, answer: |i| effects::packed(world_avatar::world_status(i)) },
    LaneRunner { name: "world-icons", at_least: 3, answer: |i| effects::packed(world_avatar::world_icons(i)) },
    LaneRunner { name: "traced-art", at_least: 2, answer: face::traced_art },
    LaneRunner { name: "avatar-faces", at_least: 27, answer: face::avatar_faces },
    LaneRunner { name: "avatar-rig", at_least: 33, answer: face::avatar_rig },
    LaneRunner { name: "avatar-mood", at_least: 42, answer: face::avatar_mood },
    LaneRunner { name: "chessy-rig", at_least: 38, answer: chessy::chessy_rig },
    LaneRunner { name: "chessy-speech", at_least: 22, answer: chessy::chessy_speech },
    LaneRunner { name: "chessy-pack", at_least: 23, answer: chessy::chessy_pack },
    LaneRunner { name: "chessy-warp", at_least: 15, answer: chessy::chessy_warp },
    LaneRunner { name: "chessy-moods", at_least: 42, answer: chessy::chessy_moods },
    LaneRunner { name: "chessy-words", at_least: 5, answer: chessy::chessy_words },
    LaneRunner { name: "chessy-crew", at_least: 5, answer: chessy::chessy_crew },
    LaneRunner { name: "chessy-amie", at_least: 54, answer: petting::chessy_amie },
    LaneRunner { name: "chessy-toys", at_least: 21, answer: petting::chessy_toys },
    LaneRunner { name: "chessy-room", at_least: 45, answer: petting::chessy_room },
    LaneRunner { name: "chessy-gifts", at_least: 27, answer: petting::chessy_gifts },
    LaneRunner { name: "chessy-takeover", at_least: 10, answer: sounds::chessy_takeover },
    LaneRunner { name: "sounds", at_least: 71, answer: sounds::sounds },
    LaneRunner { name: "soundtrack", at_least: 4, answer: sounds::soundtrack },
    LaneRunner { name: "world-kept", at_least: 45, answer: |i| effects::packed(world_pages::world_kept(i)) },
    LaneRunner { name: "world-boards", at_least: 107, answer: |i| effects::packed(world_pages::world_boards(i)) },
    LaneRunner { name: "world-layout", at_least: 20, answer: |i| effects::packed(world_pages::world_layout(i)) },
    LaneRunner { name: "world-stats", at_least: 72, answer: |i| effects::packed(world_pages::world_stats(i)) },
    LaneRunner { name: "world-pages", at_least: 20, answer: |i| effects::packed(world_pages::world_pages(i)) },
    LaneRunner { name: "world-apps", at_least: 53, answer: |i| effects::packed(world_pages::world_apps(i)) },
    LaneRunner { name: "world-ui", at_least: 110, answer: |i| effects::packed(world_pages::world_ui(i)) },
    LaneRunner { name: "world-text", at_least: 64, answer: |i| effects::packed(world_pages::world_text_lane(i)) },
    LaneRunner { name: "world-hands", at_least: 127, answer: |i| effects::packed(world_study::world_instrument(i)) },
    LaneRunner { name: "world-decks", at_least: 12, answer: |i| effects::packed(world_study::world_instrument(i)) },
    LaneRunner { name: "world-games", at_least: 10, answer: |i| effects::packed(world_study::world_instrument(i)) },
    LaneRunner { name: "world-goldfish", at_least: 22, answer: |i| effects::packed(world_study::world_instrument(i)) },
    LaneRunner { name: "world-forms", at_least: 73, answer: |i| effects::packed(world_study::world_forms(i)) },
    LaneRunner { name: "world-terminal", at_least: 13, answer: |i| effects::packed(world_study::world_terminal(i)) },
    LaneRunner { name: "world-api", at_least: 116, answer: |i| effects::packed(world_study::world_api(i)) },
    LaneRunner { name: "world-table", at_least: 13, answer: |i| effects::packed(world_study::world_api(i)) },
    LaneRunner { name: "duel-evening", at_least: 2, answer: duel_evening::duel_evening },
    LaneRunner { name: "duel-hands", at_least: 8, answer: duel_evening::duel_hands },
    LaneRunner { name: "duel-records", at_least: 58, answer: |i| effects::packed(duel_match::duel_records(i)) },
    LaneRunner { name: "duel-replays", at_least: 87, answer: |i| effects::packed(duel_net::duel_replays(i)) },
    LaneRunner { name: "duel-secrets", at_least: 14, answer: |i| effects::packed(duel_ai::duel_secrets(i)) },
    LaneRunner { name: "duel-table", at_least: 20, answer: |i| effects::packed(duel_ai::duel_table(i)) },
    LaneRunner { name: "duel-triggers", at_least: 20, answer: |i| effects::packed(duel_ai::duel_triggers(i)) },
    LaneRunner { name: "duel-wire", at_least: 97, answer: |i| effects::packed(duel_net::duel_wire(i)) },
    LaneRunner { name: "lounge-gate", at_least: 16, answer: |i| effects::packed(lounge::lounge_gate(i)) },
    LaneRunner { name: "lounge-rules", at_least: 39, answer: |i| effects::packed(lounge::lounge_rules(i)) },
    LaneRunner { name: "lounge-table", at_least: 105, answer: |i| effects::packed(lounge::lounge_table(i)) },
    LaneRunner { name: "lounge-wire", at_least: 125, answer: |i| effects::packed(lounge::lounge_wire(i)) },
    LaneRunner { name: "duel-command", at_least: 51, answer: |i| effects::packed(duel_words::duel_command(i)) },
    LaneRunner { name: "duel-complete", at_least: 28, answer: |i| effects::packed(duel_talk::duel_complete(i)) },
    LaneRunner { name: "duel-dice", at_least: 5, answer: |i| effects::packed(duel_dice::duel_dice(i)) },
    LaneRunner { name: "duel-dice-stage", at_least: 3, answer: |i| effects::packed(duel_dice::duel_dice_stage(i)) },
    LaneRunner { name: "duel-die-faces", at_least: 4, answer: |i| effects::packed(duel_dice::duel_die_faces(i)) },
    LaneRunner { name: "duel-drop", at_least: 12, answer: |i| effects::packed(duel_table::duel_drop(i)) },
    LaneRunner { name: "duel-past", at_least: 4, answer: |i| effects::packed(duel_table::duel_past(i)) },
    LaneRunner { name: "duel-focus", at_least: 9, answer: |i| effects::packed(duel_table::duel_focus(i)) },
    LaneRunner { name: "duel-frames", at_least: 13, answer: |i| effects::packed(duel_table::duel_frames(i)) },
    LaneRunner { name: "duel-layout", at_least: 7, answer: |i| effects::packed(duel_table::duel_layout(i)) },
    LaneRunner { name: "duel-log", at_least: 144, answer: duel::duel_log },
    LaneRunner { name: "duel-lookup", at_least: 8, answer: |i| effects::packed(duel_words::duel_lookup(i)) },
    LaneRunner { name: "duel-names", at_least: 16, answer: |i| effects::packed(duel_words::duel_names(i)) },
    LaneRunner { name: "duel-notation", at_least: 9, answer: |i| effects::packed(duel_words::duel_notation(i)) },
    LaneRunner { name: "duel-preview", at_least: 50, answer: |i| effects::packed(duel_words::duel_preview(i)) },
    LaneRunner { name: "duel-rules", at_least: 243, answer: duel::duel_rules },
    LaneRunner { name: "duel-selection", at_least: 8, answer: |i| effects::packed(duel_verbs::duel_selection(i)) },
    LaneRunner {
        name: "duel-shortcut-window",
        at_least: 19,
        answer: |i| effects::packed(duel_shortcuts::duel_shortcut_window(i)),
    },
    LaneRunner { name: "duel-shortcuts", at_least: 33, answer: |i| effects::packed(duel_shortcuts::duel_shortcuts(i)) },
    LaneRunner { name: "duel-speech", at_least: 14, answer: |i| effects::packed(duel_talk::duel_speech(i)) },
    LaneRunner { name: "duel-spotlight", at_least: 33, answer: |i| effects::packed(duel_talk::duel_spotlight(i)) },
    LaneRunner { name: "duel-toss", at_least: 4, answer: |i| effects::packed(duel_dice::duel_toss(i)) },
    LaneRunner { name: "duel-typed", at_least: 8, answer: |i| effects::packed(duel_talk::duel_typed(i)) },
    LaneRunner { name: "duel-verbs", at_least: 20, answer: |i| effects::packed(duel_verbs::duel_verbs(i)) },
    LaneRunner { name: "duel-view", at_least: 105, answer: duel::duel_view },
    LaneRunner { name: "duel-vocabulary", at_least: 5, answer: |i| effects::packed(duel_words::duel_vocabulary(i)) },
    LaneRunner { name: "duel-words", at_least: 32, answer: |i| effects::packed(duel_words::duel_log_words(i)) },
    LaneRunner { name: "player-pages", at_least: 2, answer: field::player_pages },
    LaneRunner { name: "field-lists", at_least: 6, answer: field::field_lists },
    LaneRunner { name: "field-store", at_least: 6, answer: field::field_store },
    LaneRunner { name: "strategy-ratios", at_least: 68, answer: field::strategy_ratios },
    LaneRunner { name: "misplay-drills", at_least: 13, answer: prep_kept::misplay_drills },
    LaneRunner { name: "ledger-records", at_least: 3, answer: prep_kept::ledger_records },
    LaneRunner { name: "field-strategies", at_least: 116, answer: field::field_strategies },
    LaneRunner { name: "follow-scroll", at_least: 40, answer: frame::follow_scroll },
    LaneRunner { name: "fx-book", at_least: 130, answer: effects::fx_book },
    LaneRunner { name: "fx-check", at_least: 1855, answer: effects_library::fx_check },
    LaneRunner { name: "fx-library", at_least: 658, answer: effects_library::fx_library },
    LaneRunner { name: "goldfish-board", at_least: 340, answer: goldfish::goldfish_board },
    LaneRunner { name: "goldfish-combos", at_least: 199, answer: goldfish::goldfish_combos },
    LaneRunner { name: "goldfish-run", at_least: 252, answer: goldfish::goldfish_run },
    LaneRunner { name: "goldfish-store", at_least: 128, answer: goldfish::goldfish_store },
    LaneRunner { name: "line-follow", at_least: 489, answer: goldfish::follow },
    LaneRunner { name: "fx-words", at_least: 1016, answer: effects_library::fx_words },
    LaneRunner { name: "fx-codec", at_least: 259, answer: effects::fx_codec },
    LaneRunner { name: "fx-facts", at_least: 150, answer: effects::fx_facts },
    LaneRunner { name: "fx-filters", at_least: 18, answer: effects::fx_filters },
    LaneRunner { name: "fx-moves", at_least: 20, answer: effects::fx_moves },
    LaneRunner { name: "fx-rules", at_least: 21, answer: effects::fx_rules },
    LaneRunner { name: "fx-state", at_least: 12, answer: effects::fx_state },
    LaneRunner { name: "goal-count", at_least: 15, answer: siding::goal_count },
    LaneRunner { name: "mapper-compare", at_least: 69, answer: mapper::mapper_compare },
    LaneRunner { name: "mapper-files", at_least: 22, answer: train::mapper_files },
    LaneRunner { name: "mapper-library", at_least: 42, answer: mapper::mapper_library },
    LaneRunner { name: "mapper-puzzle", at_least: 20, answer: mapper::mapper_puzzle },
    LaneRunner { name: "mapper-replay", at_least: 6, answer: mapper::mapper_replay },
    LaneRunner { name: "mapper-run", at_least: 17, answer: mapper::mapper_run },
    LaneRunner { name: "mapper-stress", at_least: 33, answer: mapper::mapper_stress },
    LaneRunner { name: "mapper-view", at_least: 12, answer: mapper::mapper_view },
    LaneRunner { name: "misplay-review", at_least: 39, answer: |i| effects::packed(coach::misplay_review(i)) },
    LaneRunner { name: "misplay-words", at_least: 43, answer: |i| effects::packed(coach::misplay_words(i)) },
    LaneRunner { name: "match-door", at_least: 82, answer: |i| effects::packed(duel_match::match_door(i)) },
    LaneRunner { name: "match-law", at_least: 10, answer: |i| effects::packed(duel_match::match_law(i)) },
    LaneRunner { name: "match-prompt", at_least: 40, answer: |i| effects::packed(duel_match::match_prompt(i)) },
    LaneRunner { name: "match-referee", at_least: 55, answer: |i| effects::packed(duel_match::match_referee(i)) },
    LaneRunner { name: "match-run", at_least: 33, answer: |i| effects::packed(duel_match::match_run(i)) },
    LaneRunner { name: "match-series", at_least: 67, answer: |i| effects::packed(duel_series::match_series(i)) },
    LaneRunner { name: "match-table", at_least: 46, answer: |i| effects::packed(duel_match::match_table(i)) },
    LaneRunner { name: "opponent-guess", at_least: 6, answer: siding::opponent_guess },
    LaneRunner { name: "operator-channel", at_least: 397, answer: operator::operator_channel },
    LaneRunner { name: "operator-decisions", at_least: 1555, answer: operator::operator_decisions },
    LaneRunner { name: "operator-digest", at_least: 218, answer: operator::operator_digest },
    LaneRunner { name: "operator-door", at_least: 779, answer: operator_desk::operator_door },
    LaneRunner { name: "operator-files", at_least: 686, answer: operator_desk::operator_files },
    LaneRunner { name: "operator-inbox", at_least: 94, answer: operator::operator_inbox },
    LaneRunner { name: "operator-keep", at_least: 401, answer: operator::operator_keep },
    LaneRunner { name: "operator-lock", at_least: 288, answer: operator::operator_lock },
    LaneRunner { name: "operator-log", at_least: 65, answer: operator::operator_log },
    LaneRunner { name: "operator-measures", at_least: 32, answer: operator::operator_measures },
    LaneRunner { name: "operator-reach", at_least: 1127, answer: operator_desk::operator_reach },
    LaneRunner { name: "operator-scripts", at_least: 623, answer: operator_desk::operator_scripts },
    LaneRunner { name: "operator-sight", at_least: 218, answer: operator_desk::operator_sight },
    LaneRunner { name: "operator-tools", at_least: 27, answer: operator_desk::operator_tools },
    LaneRunner { name: "operator-updates", at_least: 578, answer: operator_desk::operator_updates },
    LaneRunner { name: "frame-stats", at_least: 51, answer: health::frame_stats },
    LaneRunner { name: "release-track", at_least: 239, answer: settings::release_track },
    LaneRunner { name: "replay-convert", at_least: 65, answer: exam::replay_convert },
    LaneRunner { name: "pdf", at_least: 42, answer: pdf::pdf },
    LaneRunner { name: "ladder-book", at_least: 101, answer: |i| effects::packed(ladder_book::ladder_book(i)) },
    LaneRunner { name: "search-battle", at_least: 18, answer: duel_search::search_battle },
    LaneRunner { name: "search-ladder", at_least: 7, answer: duel_search::search_ladder },
    LaneRunner { name: "search-lines", at_least: 15, answer: |i| effects::packed(duel_series::search_lines(i)) },
    LaneRunner { name: "search-moves", at_least: 52, answer: duel_search::search_moves },
    LaneRunner { name: "search-ratings", at_least: 38, answer: duel_search::search_ratings },
    LaneRunner { name: "search-turn", at_least: 71, answer: duel_search::search_turn },
    LaneRunner { name: "search-value", at_least: 88, answer: duel_search::search_value },
    LaneRunner { name: "search-versions", at_least: 34, answer: duel_search::search_versions },
    LaneRunner { name: "search-words", at_least: 17, answer: duel_search::search_words },
    LaneRunner { name: "duel-stores", at_least: 60, answer: duel_stores::duel_stores },
    LaneRunner { name: "table-cue", at_least: 163, answer: duel_search::table_cues },
    LaneRunner { name: "search-worlds", at_least: 148, answer: duel_search::search_worlds },
    LaneRunner { name: "decks", at_least: 6, answer: runners::decks },
    LaneRunner { name: "desk-menu-bar", at_least: 52, answer: cursor::desk_menu_bar },
    LaneRunner { name: "desk-mouse", at_least: 71, answer: input::desk_mouse },
    LaneRunner { name: "desk-shortcuts", at_least: 1086, answer: input::desk_shortcuts },
    LaneRunner { name: "desk-touch", at_least: 309, answer: input::desk_touch },
    LaneRunner { name: "desk-words", at_least: 3, answer: cursor::desk_words },
    LaneRunner { name: "effect-kinds", at_least: 145, answer: search::effect_kinds },
    LaneRunner { name: "effect-matching", at_least: 85, answer: search::effect_matching },
    LaneRunner { name: "grid", at_least: 112, answer: layout::grid },
    LaneRunner { name: "group-bands", at_least: 71, answer: layout::group_bands },
    LaneRunner { name: "group-pieces", at_least: 40, answer: layout::group_pieces },
    LaneRunner { name: "guide-book", at_least: 119, answer: guide::guide_book },
    LaneRunner { name: "guide-drawings", at_least: 69, answer: guide_ink::guide_drawings },
    LaneRunner { name: "session-report", at_least: 33, answer: sheets::session_report },
    LaneRunner { name: "sheet-pages", at_least: 6, answer: sheets::sheet_pages },
    LaneRunner { name: "siding-guide", at_least: 10, answer: sheets::siding_guide },
    LaneRunner { name: "guide-export", at_least: 41, answer: guide_export::guide_export },
    LaneRunner { name: "guide-facts", at_least: 243, answer: guide::guide_facts },
    LaneRunner { name: "guide-flow", at_least: 71, answer: guide_flow::guide_flow },
    LaneRunner { name: "guide-home", at_least: 32, answer: guide::guide_home },
    LaneRunner { name: "guide-ink", at_least: 22, answer: guide_ink::guide_ink },
    LaneRunner { name: "guide-names", at_least: 12, answer: guide_names::guide_names },
    LaneRunner { name: "guide-reading", at_least: 18, answer: guide_export::guide_reading },
    LaneRunner { name: "guide-review", at_least: 81, answer: guide_review::guide_review },
    LaneRunner { name: "guide-style", at_least: 60, answer: guide_style::guide_style },
    LaneRunner { name: "guide-suggestions", at_least: 54, answer: guide_suggestions::guide_suggestions },
    LaneRunner { name: "guide-writer", at_least: 104, answer: guide_writer::guide_writer },
    LaneRunner { name: "hand-odds", at_least: 145, answer: runners::hand_odds },
    LaneRunner { name: "html-text", at_least: 75, answer: runners::html_text },
    LaneRunner { name: "keyboard-let-go", at_least: 28, answer: cursor::keyboard_let_go },
    LaneRunner { name: "kotlin-chars", at_least: 10, answer: runners::kotlin_chars },
    LaneRunner { name: "lean-pose", at_least: 11, answer: phone::lean_pose },
    LaneRunner { name: "legality", at_least: 197, answer: runners::legality },
    LaneRunner { name: "kotlin-int-parse", at_least: 56, answer: runners::kotlin_int_parse },
    LaneRunner { name: "kotlin-numbers", at_least: 659, answer: runners::kotlin_numbers },
    LaneRunner { name: "kotlin-strings", at_least: 311, answer: runners::kotlin_strings },
    LaneRunner { name: "kotlinx-json", at_least: 116, answer: runners::kotlinx_json },
    LaneRunner { name: "kotlinx-typed", at_least: 171, answer: typed::kotlinx_typed },
    LaneRunner { name: "material-ground", at_least: 82, answer: frame::material_ground },
    LaneRunner { name: "offline-words", at_least: 467, answer: settings::offline_words },
    LaneRunner { name: "page-gestures", at_least: 360, answer: frame::page_gestures },
    LaneRunner { name: "panes", at_least: 42, answer: layout::panes },
    LaneRunner { name: "phone-deck", at_least: 52, answer: phone::phone_deck },
    LaneRunner { name: "pool-dock", at_least: 51, answer: phone::pool_dock },
    LaneRunner { name: "pool-sync", at_least: 366, answer: pool::pool_sync },
    LaneRunner { name: "prep-day", at_least: 540, answer: prep::prep_day },
    LaneRunner { name: "prep-odds", at_least: 338, answer: prep::prep_odds },
    LaneRunner { name: "present-codec", at_least: 292, answer: present::present_codec },
    LaneRunner { name: "present-edits", at_least: 130, answer: present_edits::present_edits },
    LaneRunner { name: "present-layouts", at_least: 32, answer: present::present_layouts },
    LaneRunner { name: "present-modules", at_least: 98, answer: present_made::present_modules },
    LaneRunner { name: "present-report", at_least: 26, answer: present_made::present_report },
    LaneRunner { name: "present-shapes", at_least: 93, answer: present_edits::present_shapes },
    LaneRunner { name: "present-show", at_least: 104, answer: present_stage::present_show },
    LaneRunner { name: "present-stage", at_least: 237, answer: present_stage::present_stage },
    LaneRunner { name: "present-text", at_least: 44, answer: present_edits::present_text },
    LaneRunner { name: "present-themes", at_least: 36, answer: present::present_themes },
    LaneRunner { name: "present-writer", at_least: 349, answer: present_made::present_writer },
    LaneRunner { name: "profile-guide", at_least: 198, answer: profiles::profile_guide },
    LaneRunner { name: "profile-plan", at_least: 115, answer: profiles::profile_plan },
    LaneRunner { name: "profile-review", at_least: 71, answer: profiles::profile_review },
    LaneRunner { name: "profile-slides", at_least: 208, answer: profiles::profile_slides },
    LaneRunner { name: "search-query", at_least: 63, answer: search::search_query },
    LaneRunner { name: "crew-log", at_least: 213, answer: crew::crew_log },
    LaneRunner { name: "crew-words", at_least: 376, answer: crew::crew_words },
    LaneRunner { name: "crew-claims", at_least: 1410, answer: crew::crew_claims },
    LaneRunner { name: "crew-profile", at_least: 235, answer: crew::crew_profile },
    LaneRunner { name: "crew-routes", at_least: 278, answer: crew::crew_routes },
    LaneRunner { name: "crew-schedules", at_least: 63, answer: crew::crew_schedules },
    LaneRunner { name: "crew-review", at_least: 105, answer: crew::crew_review },
    LaneRunner { name: "lab-book", at_least: 462, answer: lab_book::lab_book },
    LaneRunner { name: "crew-engine", at_least: 178, answer: crew_engine::crew_engine },
    LaneRunner { name: "swarm-campaign", at_least: 533, answer: swarm::swarm_campaign },
    LaneRunner { name: "swarm-rate", at_least: 391, answer: swarm::swarm_rate },
    LaneRunner { name: "swarm-measure", at_least: 199, answer: swarm::swarm_measure },
    LaneRunner { name: "swarm-keep", at_least: 1491, answer: swarm_keep::swarm_keep },
    LaneRunner { name: "swarm-journal", at_least: 188, answer: swarm_keep::swarm_journal },
    LaneRunner { name: "remote-messages", at_least: 209, answer: remote::remote_messages },
    LaneRunner { name: "remote-mail", at_least: 91, answer: remote::remote_mail },
    LaneRunner { name: "remote-feed", at_least: 89, answer: remote::remote_feed },
    LaneRunner { name: "remote-door", at_least: 162, answer: remote::remote_door },
    LaneRunner { name: "lounge-auth", at_least: 178, answer: remote::lounge_auth },
    LaneRunner { name: "harness-lab", at_least: 614, answer: lab::harness_lab },
    LaneRunner { name: "seminars", at_least: 234, answer: seminar::seminars },
    LaneRunner { name: "voice", at_least: 244, answer: voice::voice },
    LaneRunner { name: "settings-catalogue", at_least: 628, answer: settings::catalogue },
    LaneRunner { name: "settings-in-force", at_least: 76, answer: frame::settings_in_force },
    LaneRunner { name: "sha256", at_least: 38, answer: runners::sha256 },
    LaneRunner { name: "shootout-fit", at_least: 263, answer: shootout::shootout_fit },
    LaneRunner { name: "shootout-hands", at_least: 143, answer: shootout::shootout_hands },
    LaneRunner { name: "shootout-math", at_least: 127, answer: shootout::shootout_math },
    LaneRunner { name: "shootout-report", at_least: 81, answer: shootout::shootout_report },
    LaneRunner { name: "shootout-bench", at_least: 136, answer: shootout_bench::shootout_bench },
    LaneRunner { name: "shootout-results", at_least: 10, answer: shootout_bench::shootout_results },
    LaneRunner { name: "shootout-run", at_least: 60, answer: shootout_bench::shootout_run },
    LaneRunner { name: "shootout-sim", at_least: 19, answer: shootout_bench::shootout_sim },
    LaneRunner { name: "shootout-versus", at_least: 8, answer: shootout_bench::shootout_versus },
    LaneRunner { name: "shootout-words", at_least: 288, answer: shootout_bench::shootout_words },
    LaneRunner { name: "shootout-store", at_least: 188, answer: shootout_teach::shootout_store },
    LaneRunner { name: "shootout-teach", at_least: 670, answer: shootout_teach::shootout_teach },
    LaneRunner { name: "shootout-trust", at_least: 73, answer: shootout_teach::shootout_trust },
    LaneRunner { name: "side-chooser", at_least: 60, answer: siding::side_chooser },
    LaneRunner { name: "side-coverage", at_least: 41, answer: siding::side_coverage },
    LaneRunner { name: "short-dates", at_least: 450, answer: settings::short_dates },
    LaneRunner { name: "siding", at_least: 23, answer: runners::siding },
    LaneRunner { name: "siding-board", at_least: 27, answer: siding::siding_board },
    LaneRunner { name: "siding-edits", at_least: 16, answer: siding::siding_edits },
    LaneRunner { name: "site-publish", at_least: 125, answer: site::site_publish },
    LaneRunner { name: "start-steps", at_least: 260, answer: settings::start_steps },
    LaneRunner { name: "store-rows", at_least: 49, answer: store::store_rows },
    LaneRunner { name: "stored-docs", at_least: 1425, answer: stored::stored_docs },
    LaneRunner { name: "stored-schema", at_least: 7, answer: stored::stored_schema },
    LaneRunner { name: "sync-cloud", at_least: 173, answer: sync_cloud::sync_cloud },
    LaneRunner { name: "sync-engine", at_least: 209, answer: sync_engine::sync_engine },
    LaneRunner { name: "sync-files", at_least: 144, answer: sync::sync_files },
    LaneRunner { name: "sync-guide-merge", at_least: 347, answer: sync::sync_guide_merge },
    LaneRunner { name: "sync-items", at_least: 80, answer: sync::sync_items },
    LaneRunner { name: "sync-json-merge", at_least: 36, answer: sync::sync_json_merge },
    LaneRunner { name: "sync-merges", at_least: 133, answer: learn_merges::sync_merges },
    LaneRunner { name: "sync-plan", at_least: 132, answer: sync::sync_plan },
    LaneRunner { name: "take-log", at_least: 168, answer: takes::take_log },
    LaneRunner { name: "take-media", at_least: 57, answer: takes::take_media },
    LaneRunner { name: "tap-burst", at_least: 50, answer: cursor::tap_burst },
    LaneRunner { name: "text-matching", at_least: 194, answer: runners::text_matching },
    LaneRunner { name: "touch-metrics", at_least: 3, answer: cursor::touch_metrics },
    LaneRunner { name: "train-gate", at_least: 46, answer: train::train_gate },
    LaneRunner { name: "train-loop", at_least: 68, answer: train::train_loop },
    LaneRunner { name: "train-prior", at_least: 36, answer: train::train_prior },
    LaneRunner { name: "train-words", at_least: 79, answer: train::train_words },
    LaneRunner { name: "triangle-cursor", at_least: 146, answer: cursor::triangle_cursor },
    LaneRunner { name: "two-finger", at_least: 147, answer: cursor::two_finger },
    LaneRunner { name: "webs", at_least: 53, answer: runners::webs },
    LaneRunner { name: "name-ink", at_least: 44, answer: zen::name_ink },
    LaneRunner { name: "showcase", at_least: 34, answer: zen::showcase },
    LaneRunner { name: "zen", at_least: 42, answer: zen::zen },
    LaneRunner { name: "zen-cards", at_least: 60, answer: zen::zen_cards },
    LaneRunner { name: "zen-labels", at_least: 14, answer: zen::zen_labels },
    LaneRunner { name: "material-time", at_least: 41, answer: material_time::material_time },
    LaneRunner { name: "hsb", at_least: 22, answer: zen::hsb },
    LaneRunner { name: "ydk", at_least: 83, answer: runners::ydk },
    LaneRunner { name: "ydke", at_least: 44, answer: runners::ydke },
];

/// What [`run_all`] found.
#[derive(Debug)]
pub struct Report {
    /// Each lane that ran, in [`LANES`]' order.
    pub outcomes: Vec<LaneOutcome>,
    /// What is wrong with the lanes themselves: one with no runner, a runner with no lane, a lane grown too small.
    pub problems: Vec<String>,
}

impl Report {
    /// The cases compared, over every lane.
    #[must_use]
    pub fn compared(&self) -> usize {
        self.outcomes.iter().map(|o| o.compared).sum()
    }

    /// The cases Rust answered differently.
    #[must_use]
    pub fn differing(&self) -> usize {
        self.outcomes.iter().map(|o| o.mismatches.len()).sum()
    }

    /// Whether the port agrees with Kotlin on everything, and everything was asked.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.problems.is_empty() && self.differing() == 0 && self.compared() > 0
    }

    /// One line: the counts.
    #[must_use]
    pub fn summary(&self) -> String {
        format!("parity: {} lanes, {} cases, {} differing", self.outcomes.len(), self.compared(), self.differing())
    }

    /// Everything that is wrong, a line each. Empty when [`Report::passed`].
    #[must_use]
    pub fn failures(&self) -> String {
        let mut lines = self.problems.clone();
        lines.extend(self.outcomes.iter().filter(|o| !o.agrees()).map(LaneOutcome::report));
        if self.compared() == 0 {
            lines.push("no case was compared".to_string());
        }
        lines.join("\n")
    }
}

/// Answers every case of every lane of the fixture folder `dir` and compares with Kotlin's answers.
///
/// # Errors
///
/// When the folder is not whole: see [`neue_parity::verify`].
pub fn run_all(dir: &Path) -> Result<Report, FixtureError> {
    run_lanes(dir, None)
}

/// Answers every case of the named lanes only, or of every lane with `None`, and compares with Kotlin's answers. A
/// wrong port is judged by its own lane alone (`cargo xtask mutants`); a lane named that has no runner is a problem.
///
/// # Errors
///
/// When the folder is not whole: see [`neue_parity::verify`].
pub fn run_lanes(dir: &Path, only: Option<&[&str]>) -> Result<Report, FixtureError> {
    let manifest = verify(dir)?;
    let mut problems = Vec::new();
    let wanted = |name: &str| only.is_none_or(|names| names.contains(&name));
    for name in manifest.lanes.keys() {
        if wanted(name) && !LANES.iter().any(|lane| lane.name == name) {
            problems.push(format!("lane {name}: Kotlin answers it and no Rust runner does (crates/neue-lanes)"));
        }
    }
    for name in only.unwrap_or_default() {
        if !LANES.iter().any(|lane| lane.name == *name) {
            problems.push(format!("lane {name}: there is no such lane"));
        }
    }
    let mut held = Vec::new();
    for lane in LANES.iter().filter(|lane| wanted(lane.name)) {
        let Some(entry) = manifest.lanes.get(lane.name) else {
            problems.push(format!("lane {}: it has a Rust runner and the fixtures do not hold it", lane.name));
            continue;
        };
        if entry.cases < lane.at_least {
            problems.push(format!(
                "lane {}: {} cases, and it may not hold fewer than {}",
                lane.name, entry.cases, lane.at_least
            ));
        }
        held.push(lane);
    }
    let outcomes = shared(&held, |lane| run_lane(dir, &manifest, lane.name, &lane.answer));
    Ok(Report { outcomes: outcomes.into_iter().collect::<Result<_, _>>()?, problems })
}

/// How many lanes are answered at once: as many as there are cores, and no more than four, for each holds a pool, a kit or a
/// table of its own.
const AT_ONCE: usize = 4;

/// `work` done on each of `items`, several at once, and what came of each in the items' own order, whichever ended first. A panic
/// of `work` itself goes on in the caller, the first item's first.
pub fn shared<I: Sync, T: Send>(items: &[I], work: impl Fn(&I) -> T + Sync) -> Vec<T> {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    let next = AtomicUsize::new(0);
    let mut done: Vec<(usize, thread::Result<T>)> = thread::scope(|scope| {
        let one = || {
            let mut mine = Vec::new();
            loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(item) = items.get(i) else { return mine };
                mine.push((i, panic::catch_unwind(AssertUnwindSafe(|| work(item)))));
            }
        };
        let hands: Vec<_> = (0..cores.min(AT_ONCE).min(items.len())).map(|_| scope.spawn(one)).collect();
        hands.into_iter().flat_map(|hand| hand.join().expect("each panic is caught where it is")).collect()
    });
    done.sort_unstable_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, came)| came.unwrap_or_else(|panicked| panic::resume_unwind(panicked))).collect()
}

/// What [`controls`] found.
#[derive(Debug, Default)]
pub struct ControlReport {
    /// Folders written with one of Kotlin's answers changed and the hashes made right again.
    pub folders: usize,
    /// How many of them a lane's run reported, naming exactly the changed case.
    pub folders_noticed: usize,
    /// Single values changed inside Kotlin's answers, one at a time, over every case.
    pub answers: usize,
    /// How many of them the comparison found.
    pub answers_noticed: usize,
    /// Each change that went unnoticed, in words.
    pub missed: Vec<String>,
}

impl ControlReport {
    /// Whether every change was noticed, and there were changes.
    #[must_use]
    pub fn passed(&self) -> bool {
        self.missed.is_empty()
            && self.folders > 0
            && self.answers > 0
            && self.folders == self.folders_noticed
            && self.answers == self.answers_noticed
    }

    /// One line: the counts.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "negative controls: {} of {} changed folders and {} of {} changed answers noticed",
            self.folders_noticed, self.folders, self.answers_noticed, self.answers
        )
    }
}

/// The negative control: the comparison is shown Kotlin's answers changed, and must say so every time.
///
/// Two kinds of change, over every lane of `dir`:
///
/// - **A changed folder.** For the first, the middle and the last case of each lane, a copy of the folder is
///   written under `scratch` with that case's answer changed and the manifest's hash made right again, and the lane
///   is run on the copy exactly as [`run_all`] runs it. It must report one case, the changed one.
/// - **A changed answer.** For every case, every single value inside Kotlin's answer is changed in turn and
///   compared with the port's answer. Each must differ.
///
/// # Errors
///
/// When a folder cannot be read or written.
pub fn controls(dir: &Path, scratch: &Path) -> Result<ControlReport, FixtureError> {
    let manifest = verify(dir)?;
    let held: Vec<(usize, &LaneRunner)> =
        LANES.iter().filter(|lane| manifest.lanes.contains_key(lane.name)).enumerate().collect();
    let mut report = ControlReport::default();
    for lane in shared(&held, |(i, lane)| lane_controls(dir, scratch, &manifest, lane, *i == 0)) {
        let lane = lane?;
        report.folders += lane.folders;
        report.folders_noticed += lane.folders_noticed;
        report.answers += lane.answers;
        report.answers_noticed += lane.answers_noticed;
        report.missed.extend(lane.missed);
    }
    Ok(report)
}

/// [`controls`] of one lane, the `first` of them or another.
fn lane_controls(
    dir: &Path,
    scratch: &Path,
    manifest: &Manifest,
    lane: &LaneRunner,
    first: bool,
) -> Result<ControlReport, FixtureError> {
    let mut report = ControlReport::default();
    let cases = manifest.lanes[lane.name].cases;
    let mut picks = vec![0, cases / 2, cases.saturating_sub(1)];
    picks.dedup();
    for pick in picks {
        let copy = scratch.join(format!("{}-{pick}", lane.name));
        // The first folder is whole and held to be. The others hold the changed lane alone, which is all its run
        // reads: whole ones cost every lane's file to be read again for each of them.
        let (changed, copied) = if first && report.folders == 0 {
            (control::corrupted_copy(dir, &copy, lane.name, pick)?, verify(&copy)?)
        } else {
            (control::changed_lane(dir, &copy, lane.name, pick)?, read_manifest(&copy)?)
        };
        let outcome = run_lane(&copy, &copied, lane.name, &lane.answer)?;
        report.folders += 1;
        let named: Vec<&str> = outcome.mismatches.iter().map(|m| m.case.as_str()).collect();
        if named == [changed.as_str()] {
            report.folders_noticed += 1;
        } else {
            report
                .missed
                .push(format!("lane {}: case {changed:?} was changed and the run reported {named:?}", lane.name));
        }
    }

    let loaded = load_lane(dir, manifest, lane.name)?;
    for case in &loaded.cases {
        let Ok(answer) = panic::catch_unwind(AssertUnwindSafe(|| (lane.answer)(&case.input))) else {
            report.missed.push(format!("lane {}: case {:?}: the port panicked", lane.name, case.name));
            continue;
        };
        control::each_value_changed(&case.expect, |path, changed| {
            report.answers += 1;
            if diff(changed, &answer).is_empty() {
                report
                    .missed
                    .push(format!("lane {}: case {:?}: a change at {path} was not noticed", lane.name, case.name));
            } else {
                report.answers_noticed += 1;
            }
        });
    }
    Ok(report)
}
