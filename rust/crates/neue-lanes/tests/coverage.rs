//! Every public function and constant of the port is asked by a lane.
//!
//! A ported function no lane asks is held to Kotlin by nothing, and nothing would say so: the lanes run what they
//! have and pass. This test reads `neue-core`'s and `neue-store`'s source for what they offer and the runners
//! (`src/runners.rs`, `src/typed.rs` and `src/store.rs`) for what the lanes call, as text.
//!
//! It finds the function added with no lane. It does not find a runner that names a function and throws its answer
//! away: the wrong ports in `src/mutants.rs` are for that. Types, fields and what a trait gives (the words of an
//! error) are not counted.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

/// How `src/runners.rs` writes the path to what each file of the port offers: the word before `::`.
const NAMED_AS: &[(&str, &str)] = &[
    // R6.6b, what Ai reads and may do at a duel.
    ("duel/matches/match_law.rs", "match_law"),
    ("duel/matches/match_referee.rs", "match_referee"),
    ("duel/matches/match_prompt.rs", "match_prompt"),
    ("duel/matches/match_table.rs", "match_table"),
    ("duel/matches/ai_match.rs", "ai_match"),
    ("duel/matches/match_table.rs", "MatchTable"),
    ("duel/matches/ai_match.rs", "AiMatch"),
    ("duel/matches/ai_match.rs", "AgentPlayer"),
    ("duel/record/duel_scores.rs", "duel_scores"),
    ("duel/matches/series/match_series.rs", "match_series"),
    ("duel/matches/series/series_compare.rs", "series_compare"),
    ("duel/matches/series/series_compare.rs", "SeriesCoverage"),
    ("duel/matches/match_door.rs", "MatchDoor"),
    ("duel/matches/series/player_series.rs", "player_series"),
    ("duel/matches/series/playbook_series_record.rs", "record"),
    ("duel/matches/series/playbook_series_record.rs", "PlaybookSeriesRecord"),
    ("duel/search/playbook_order.rs", "playbook_order"),
    ("duel/coach/decisions.rs", "decisions"),
    ("duel/coach/win_chance.rs", "win_chance"),
    ("duel/coach/judge.rs", "judge"),
    ("duel/coach/misplay_rate.rs", "misplay_rate"),
    ("duel/coach/misplay_rate.rs", "MarkCount"),
    ("duel/coach/prior_print.rs", "prior_print"),
    ("duel/coach/review.rs", "review"),
    ("duel/coach/review_words.rs", "review_words"),
    ("duel/coach/ai_beside_you.rs", "ai_beside_you"),
    ("duel/coach/misplay_lessons.rs", "misplay_lessons"),
    ("duel/ai/brief.rs", "brief"),
    ("duel/ai/cue.rs", "cue"),
    ("duel/ai/ai_table.rs", "ai_table"),
    ("duel/ai/duel_position.rs", "duel_position"),
    ("duel/ai/duel_guide.rs", "duel_guide"),
    ("duel/ai/duel_moves.rs", "duel_moves"),
    ("duel/ai/secrets.rs", "secrets"),
    ("duel/ai/secrets.rs", "Redactor"),
    ("duel/ai/duel_triggers.rs", "triggers"),
    ("duel/ai/duel_triggers.rs", "Trigger"),
    ("duel/ai/combo_recorder.rs", "combo_recorder"),
    ("duel/net/duel_host.rs", "duel_host"),
    ("duel/net/duel_wire.rs", "duel_wire"),
    ("duel/house_rulings.rs", "HouseRulingBook"),
    ("duel/house_rulings.rs", "house_rulings"),
    ("ai/remote/approval_key_plan.rs", "approval_key_plan"),
    ("ai/remote/door_throttle.rs", "door_throttle"),
    ("ai/remote/door_throttle.rs", "DoorThrottle"),
    ("ai/remote/remote_approval.rs", "remote_approval"),
    ("ai/remote/remote_approval.rs", "Nonces"),
    ("ai/remote/remote_devices.rs", "remote_devices"),
    ("ai/remote/remote_feed.rs", "remote_feed"),
    ("ai/remote/remote_mail.rs", "remote_mail"),
    ("ai/remote/remote_messages.rs", "remote_messages"),
    ("ai/remote/remote_notices.rs", "remote_notices"),
    ("ai/remote/remote_pairing.rs", "remote_pairing"),
    ("ai/remote/slots.rs", "slots"),
    ("ai/remote/slots.rs", "Slots"),
    ("ai/swarm/campaign.rs", "campaign"),
    ("ai/swarm/campaign.rs", "Campaign"),
    ("ai/swarm/campaign.rs", "RouteStep"),
    ("ai/swarm/campaign_decisions.rs", "decisions"),
    ("ai/swarm/campaign_log.rs", "campaign_log"),
    ("ai/swarm/campaign_log.rs", "kinds"),
    ("ai/swarm/check_backoff.rs", "check_backoff"),
    ("ai/swarm/effects_plan.rs", "effects_plan"),
    ("ai/swarm/failover.rs", "failover"),
    ("ai/swarm/gap_board.rs", "gap_board"),
    ("ai/swarm/plan_admit.rs", "plan_admit"),
    ("ai/swarm/progress_chapter.rs", "progress_chapter"),
    ("ai/swarm/regional_view.rs", "regional_view"),
    ("ai/swarm/start_orders.rs", "start_orders"),
    ("ai/swarm/steer.rs", "steer"),
    ("ai/swarm/swarm_book.rs", "swarm_book"),
    ("ai/swarm/swarm_feed.rs", "swarm_feed"),
    ("ai/swarm/swarm_paths.rs", "swarm_paths"),
    ("ai/swarm/swarm_recheck.rs", "swarm_recheck"),
    ("ai/swarm/keep/conflicts.rs", "conflicts"),
    ("ai/swarm/keep/draft.rs", "draft"),
    ("ai/swarm/keep/draft.rs", "Draft"),
    ("ai/swarm/keep/draft.rs", "DraftKind"),
    ("ai/swarm/keep/draft.rs", "Who"),
    ("ai/swarm/keep/injection_signs.rs", "injection_signs"),
    ("ai/swarm/keep/keep_apply.rs", "keep_apply"),
    ("ai/swarm/keep/keep_gates.rs", "keep_gates"),
    ("ai/swarm/keep/keep_journal.rs", "keep_journal"),
    ("ai/swarm/keep/keep_journal.rs", "JournalEntry"),
    ("ai/swarm/keep/keep_journal.rs", "DecidedBy"),
    ("ai/swarm/keep/keeper_brief.rs", "keeper_brief"),
    ("ai/swarm/keep/keeper_calibration.rs", "keeper_calibration"),
    ("ai/swarm/keep/keeper_pick.rs", "keeper_pick"),
    ("ai/swarm/keep/keeper_verdict.rs", "keeper_verdict"),
    ("ai/swarm/keep/seminar_cite.rs", "seminar_cite"),
    ("ai/swarm/measure/gate_ledger.rs", "gate_ledger"),
    ("ai/swarm/measure/sealed_exam.rs", "sealed_exam"),
    ("ai/swarm/measure/three_way.rs", "three_way"),
    ("ai/swarm/rate/allocation.rs", "allocation"),
    ("ai/swarm/rate/allocation.rs", "Inputs"),
    ("ai/swarm/rate/competency.rs", "competency"),
    ("ai/swarm/rate/parts.rs", "parts"),
    ("ai/swarm/rate/parts.rs", "Inputs"),
    ("ai/swarm/rate/teach_back.rs", "teach_back"),
    ("duel/lounge/lounge_auth.rs", "lounge_auth"),
    ("duel/lounge/lounge_auth.rs", "Lockouts"),
    // R7.1b, Settings.
    ("settings/settings_catalog.rs", "settings_catalog"),
    ("settings/settings_catalog.rs", "SettingsFamily"),
    ("settings/settings_catalog.rs", "SettingsTopic"),
    ("start/start_steps.rs", "start_steps"),
    ("start/start_steps.rs", "StartStep"),
    ("offline.rs", "offline"),
    ("operator/unattended.rs", "unattended"),
    ("update/release_track.rs", "release_track"),
    ("update/release_track.rs", "DesktopOs"),
    ("update/release_track.rs", "CpuArch"),
    ("update/release_track.rs", "Track"),
    // R7.2b, the Format and Siding pages.
    ("web/deck_web.rs", "deck_web"),
    ("web/deck_web.rs", "WebLibrary"),
    ("web/deck_web.rs", "DeckWeb"),
    ("deck/play_choice.rs", "play_choice"),
    ("deck/play_choice.rs", "PlayChoice"),
    ("siding/deck_siding.rs", "Turn"),
    ("hand/goal_count.rs", "goal_count"),
    ("world/goals.rs", "goals"),
    ("prep/dates.rs", "dates"),
    ("remote/tournament_decks.rs", "tournament_decks"),
    ("ai/meta/field_builder.rs", "field_builder"),
    ("ai/meta/field_legality.rs", "field_legality"),
    ("ai/meta/field_profile.rs", "field_profile"),
    ("ai/meta/field_shares.rs", "field_shares"),
    ("ai/meta/strategy_ratios.rs", "strategy_ratios"),
    ("ai/meta/strategy_ratios.rs", "StrategyRatios"),
    ("duel/coach/misplay_drills.rs", "misplay_drills"),
    ("ai/meta/field_store.rs", "field_store"),
    ("ai/meta/field_store.rs", "FieldSnapshot"),
    ("siding/deck_siding.rs", "SidePlan"),
    ("siding/board_fit.rs", "board_fit"),
    ("siding/opponent_guess.rs", "opponent_guess"),
    ("siding/side_chooser.rs", "side_chooser"),
    ("siding/side_coverage.rs", "side_coverage"),
    // R7.2a, the Decks page.
    ("library/deck_library.rs", "deck_library"),
    ("library/deck_library.rs", "deck_covers"),
    ("library/deck_tags.rs", "deck_tags"),
    ("model/card_art.rs", "card_art"),
    ("deck/deck_versions.rs", "deck_versions"),
    ("layout/art_crop.rs", "art_crop"),
    ("layout/art_crop.rs", "ArtWindow"),
    ("layout/art_crop.rs", "CropBox"),
    ("layout/art_crop.rs", "CropCorner"),
    ("ai/rules/yugipedia.rs", "yugipedia"),
    ("cards/banlist_store.rs", "banlist_store"),
    ("cards/banlist_words.rs", "banlist_words"),
    ("cards/region_check.rs", "region_check"),
    ("cards/banlists.rs", "banlists"),
    ("crash/crash_entry.rs", "crash_entry"),
    ("crash/crash_entry.rs", "crash_fingerprint"),
    ("crash/crash_entry.rs", "crash_journal"),
    ("crash/crash_status.rs", "crash_status"),
    ("crash/crash_status.rs", "release_notes_book"),
    ("data/card_mapper.rs", "card_mapper"),
    ("store/cards.rs", "cards"),
    ("store/decks.rs", "decks"),
    ("store/schema.rs", "schema"),
    ("store/lib.rs", "neue_store"),
    ("store/prefs.rs", "prefs"),
    ("store/backup.rs", "backup"),
    ("store/check.rs", "check"),
    ("store/pool.rs", "pool"),
    ("backup/mod.rs", "backup"),
    ("backup/paths.rs", "paths"),
    ("stored/documents.rs", "documents"),
    ("stored/generated.rs", "generated"),
    ("stored/sanitise.rs", "sanitise"),
    ("deck/deck_groups.rs", "DeckGroups"),
    ("deck/deck_groups_codec.rs", "deck_groups_codec"),
    ("deck/deck_lens.rs", "Lens"),
    ("deck/deck_rules.rs", "deck_rules"),
    ("deck/deck_validator.rs", "deck_validator"),
    ("deck/genesys_rules.rs", "genesys_rules"),
    ("deck/group_sets.rs", "group_sets"),
    ("deck/legality.rs", "legality"),
    ("model/card_identity.rs", "card_identity"),
    ("ai/web/html_text.rs", "html_text"),
    ("hand/hand_goal.rs", "hand_goal"),
    ("hand/mod.rs", "hand"),
    ("json.rs", "json"),
    ("kotlinx.rs", "kotlinx"),
    ("kotlinx.rs", "Config"),
    ("kotlinx.rs", "Failure"),
    ("kotlin.rs", "kotlin"),
    ("sync/sha256.rs", "hashing"),
    ("update/app_version.rs", "AppVersion"),
    ("model/card.rs", "CardId"),
    ("model/deck.rs", "Deck"),
    ("model/deck.rs", "DeckSection"),
    ("remote/card_dto.rs", "card_dto"),
    ("search/text_matching.rs", "text_matching"),
    ("siding/deck_siding.rs", "deck_siding"),
    ("web/web_codec.rs", "web_codec"),
    ("ydk/base45.rs", "b45"),
    ("ydk/deck_exports.rs", "deck_exports"),
    ("ydk/deck_qr.rs", "deck_qr"),
    ("ydk/ydk_codec.rs", "ydk_codec"),
    ("input/mod.rs", "DeskAction"),
    ("input/desk_shortcuts.rs", "desk_shortcuts"),
    ("input/desk_shortcuts.rs", "DeskAction"),
    ("duel/text/command_help.rs", "command_help"),
    ("input/duel_input.rs", "duel_input"),
    ("input/mapper_input.rs", "mapper_input"),
    ("input/present_input.rs", "present_input"),
    ("input/shootout_input.rs", "shootout_input"),
    ("layout/follow_scroll.rs", "FollowScroll"),
    ("look/material/tables.rs", "tables"),
    ("look/material/tile.rs", "tile"),
    ("look/material/tile.rs", "MaterialTile"),
    ("look/material/tile.rs", "Window"),
    ("stored/in_force.rs", "in_force"),
    ("input/desk_mouse.rs", "desk_mouse"),
    ("input/desk_touch.rs", "desk_touch"),
    ("data/pool_sync.rs", "pool_sync"),
    ("search/mod.rs", "SearchScope"),
    ("search/mod.rs", "EffectKind"),
    ("search/mod.rs", "MonsterFrame"),
    ("search/mod.rs", "MonsterAbility"),
    ("search/mod.rs", "CardSort"),
    ("search/search_query.rs", "SearchQuery"),
    ("search/effect_matching.rs", "effect_matching"),
    ("search/effect_kinds.rs", "effect_kinds"),
    ("search/card_filter.rs", "card_filter"),
    ("search/card_filter.rs", "CardFilter"),
    ("search/card_index.rs", "CardIndex"),
    ("search/card_index.rs", "SearchOutcome"),
    ("search/card_likeness.rs", "card_likeness"),
    ("input/cursor_target.rs", "CursorTarget"),
    ("input/triangle_cursor.rs", "triangle_cursor"),
    ("input/tap_burst.rs", "tap_burst"),
    ("input/tap_burst.rs", "TapBurst"),
    ("input/carry_offset.rs", "carry_offset"),
    ("input/back_chain.rs", "back_chain"),
    ("input/two_finger.rs", "two_finger"),
    ("input/touch_metrics.rs", "touch_metrics"),
    ("input/keyboard_let_go.rs", "KeyboardLetGo"),
    ("input/desk_words.rs", "desk_words"),
    ("input/desk_menu_bar.rs", "desk_menu_bar"),
    ("input/desk_menu_bar.rs", "ActionEcho"),
    ("layout/mod.rs", "Thrown"),
    ("layout/art_frame.rs", "art_frame"),
    ("layout/art_frame.rs", "ArtFrame"),
    ("layout/phone_deck.rs", "phone_deck"),
    ("layout/phone_deck.rs", "PhoneCardSize"),
    ("layout/pool_dock.rs", "pool_dock"),
    ("layout/pool_dock.rs", "PoolStop"),
    ("layout/pool_dock.rs", "DockMetrics"),
    ("motion/device_tilt.rs", "device_tilt"),
    ("motion/device_tilt.rs", "Tilt"),
    ("motion/device_tilt.rs", "TiltFilter"),
    ("motion/lean_pose.rs", "lean_pose"),
    ("motion/lean_pose.rs", "LeanPose"),
    ("layout/deck_box.rs", "deck_box"),
    ("layout/deck_fit.rs", "deck_fit"),
    ("layout/deck_fit.rs", "SectionFitRequest"),
    ("layout/deck_labels.rs", "deck_labels"),
    ("layout/deck_list.rs", "deck_list"),
    ("layout/deck_list.rs", "Kind"),
    ("layout/deck_reorder.rs", "deck_reorder"),
    ("layout/deck_reorder.rs", "Session"),
    ("layout/deck_zoom.rs", "deck_zoom"),
    ("layout/edge_reveal.rs", "edge_reveal"),
    ("layout/edge_reveal.rs", "Revealed"),
    ("layout/form_factor.rs", "form_factor"),
    ("layout/form_factor.rs", "FormFactor"),
    ("layout/form_factor.rs", "ScreenOrientation"),
    ("layout/grid_drop_resolver.rs", "grid_drop_resolver"),
    ("layout/grid_fit.rs", "grid_fit"),
    ("layout/grid_region.rs", "grid_region"),
    ("layout/grid_step.rs", "grid_step"),
    ("layout/group_bands.rs", "group_bands"),
    ("layout/group_bands.rs", "GroupArrangement"),
    ("layout/group_bands.rs", "BandInput"),
    ("layout/group_pieces.rs", "group_pieces"),
    ("layout/group_rows.rs", "group_rows"),
    ("layout/group_rows.rs", "RowInput"),
    ("layout/pane_budget.rs", "pane_budget"),
    ("deck/card_marks.rs", "CardFailures"),
    ("deck/card_marks.rs", "CardMarks"),
    ("deck/deck_counts.rs", "deck_counts"),
    ("deck/deck_dependents.rs", "deck_dependents"),
    ("deck/deck_editor.rs", "deck_editor"),
    ("deck/deck_grouping.rs", "deck_grouping"),
    ("deck/deck_history.rs", "deck_history"),
    ("deck/deck_sorter.rs", "deck_sorter"),
    ("deck/deck_sorter.rs", "SortMode"),
    ("deck/deck_statistics.rs", "DeckStatistics"),
    ("deck/group_marks.rs", "group_marks"),
    // R4.1, the duel's model and physics.
    ("board/board_card.rs", "CardPosition"),
    ("duel/action.rs", "Place"),
    ("duel/ai/brief.rs", "brief"),
    ("duel/battle.rs", "DuelBattle"),
    ("duel/card_map.rs", "Cards"),
    ("duel/folds.rs", "DuelFolds"),
    ("duel/fork.rs", "DuelFork"),
    ("duel/fork.rs", "fork"),
    ("duel/ids.rs", "DuelIds"),
    ("duel/log.rs", "DuelCodec"),
    ("duel/log.rs", "DuelSetup"),
    ("duel/log.rs", "DuelGame"),
    ("duel/log.rs", "DuelTimeline"),
    ("duel/log.rs", "DuelRecord"),
    ("duel/mod.rs", "Thrown"),
    ("duel/opening.rs", "Opening"),
    ("duel/provenance.rs", "Provenance"),
    ("duel/reach.rs", "DuelReach"),
    ("duel/rules.rs", "rules"),
    ("duel/rules.rs", "DuelRandom"),
    ("duel/seats.rs", "DuelSeats"),
    ("duel/state.rs", "CardInst"),
    ("duel/state.rs", "DuelState"),
    ("duel/tally.rs", "DuelTally"),
    ("duel/text/words.rs", "words"),
    ("duel/text/words.rs", "log"),
    ("duel/turn_start.rs", "TurnStart"),
    ("duel/verbs.rs", "verbs"),
    ("duel/view.rs", "DuelView"),
    ("duel/view.rs", "DuelSight"),
    ("duel/word.rs", "Word"),
    // R4.2, the duel's effects engine.
    ("duel/effects/card_script.rs", "FxVocab"),
    ("duel/effects/card_script.rs", "Pick"),
    ("duel/effects/card_script.rs", "Opt"),
    ("duel/effects/card_script.rs", "Effect"),
    ("duel/effects/card_script.rs", "FxTag"),
    ("duel/effects/card_script.rs", "Spot"),
    ("duel/effects/fx_chain.rs", "fx_chain"),
    ("duel/effects/fx_codec.rs", "FxCodec"),
    ("duel/effects/fx_engine.rs", "fx_engine"),
    ("duel/effects/fx_engine.rs", "Cards"),
    ("duel/effects/fx_facts.rs", "FxFacts"),
    ("duel/effects/fx_facts.rs", "LinkArrow"),
    ("duel/effects/fx_filters.rs", "fx_filters"),
    ("duel/effects/fx_filters.rs", "FxScope"),
    ("duel/effects/fx_fold.rs", "fx_fold"),
    ("duel/effects/fx_procs.rs", "fx_procs"),
    ("duel/effects/fx_ref.rs", "fx_ref"),
    ("duel/effects/fx_rules.rs", "fx_rules"),
    ("duel/effects/fx_scribe.rs", "fx_scribe"),
    ("duel/effects/fx_state.rs", "FxState"),
    ("duel/effects/fx_state.rs", "FxEvent"),
    ("duel/effects/fx_state.rs", "FxTable"),
    ("duel/effects/fx_steps.rs", "fx_steps"),
    ("duel/effects/fx_steps.rs", "FxAct"),
    ("duel/effects/fx_summons.rs", "fx_summons"),
    ("duel/effects/fx_walk.rs", "fx_walk"),
    ("duel/effects/script_book.rs", "ScriptBook"),
    ("duel/verbs.rs", "DuelCardInfo"),
    // R4.3, the duel's search.
    ("duel/effects/goldfish/end_board.rs", "end_board"),
    ("duel/effects/goldfish/kit.rs", "GoldfishKit"),
    ("duel/effects/goldfish/table_key.rs", "TableKey"),
    ("duel/effects/goldfish/table_key.rs", "Options"),
    ("ai/meta/field_profile.rs", "field_profile"),
    ("duel/effects/goldfish/deck.rs", "GoldfishDeck"),
    ("duel/effects/goldfish/deck.rs", "GoldfishReduce"),
    ("duel/effects/goldfish/goldfish_search.rs", "goldfish_search"),
    ("duel/effects/goldfish/hands.rs", "hands"),
    ("duel/effects/goldfish/words.rs", "words"),
    ("duel/mapper/board_library.rs", "board_library"),
    ("duel/mapper/board_library.rs", "BoardLibrary"),
    ("duel/mapper/board_library.rs", "BoardEntry"),
    ("duel/mapper/board_query.rs", "board_query"),
    ("duel/mapper/board_query.rs", "pareto"),
    ("duel/mapper/board_query.rs", "BoardPreset"),
    ("duel/mapper/compare/ablation.rs", "ablation"),
    ("duel/mapper/compare/deck_coverage.rs", "DeckCoverage"),
    ("duel/mapper/compare/field_hold.rs", "field_hold"),
    ("duel/mapper/compare/field_hold.rs", "FieldHold"),
    ("duel/mapper/compare/paired.rs", "paired"),
    ("duel/mapper/compare/paired.rs", "Paired"),
    ("duel/mapper/compare/ratio_search.rs", "ratio_search"),
    ("duel/mapper/compare/version_compare.rs", "version_compare"),
    ("duel/mapper/compare/version_compare.rs", "CompareAsk"),
    ("duel/mapper/compare/version_compare.rs", "CompareSetup"),
    ("duel/mapper/compare/version_compare.rs", "DeckChange"),
    ("duel/mapper/compare/version_compare.rs", "MapCache"),
    ("duel/mapper/elite_archive.rs", "elite_archive"),
    ("duel/mapper/elite_archive.rs", "EliteArchive"),
    ("duel/mapper/elite_archive.rs", "EliteAxis"),
    ("duel/mapper/map_deal.rs", "map_deal"),
    ("duel/mapper/map_deal.rs", "MapDeal"),
    ("duel/mapper/map_line.rs", "map_line"),
    ("duel/mapper/map_line.rs", "MapLine"),
    ("duel/mapper/map_line.rs", "MapStep"),
    ("duel/mapper/map_work.rs", "map_work"),
    ("duel/mapper/map_work.rs", "MapPlan"),
    ("duel/mapper/mapper.rs", "mapper"),
    ("duel/mapper/mapper.rs", "MapperSetup"),
    ("duel/mapper/mapper.rs", "MapperRun"),
    ("duel/mapper/mapper_lines.rs", "mapper_lines"),
    ("duel/mapper/mapper_report.rs", "mapper_report"),
    ("duel/mapper/mapper_view.rs", "mapper_view"),
    ("duel/mapper/mapper_words.rs", "mapper_words"),
    ("duel/mapper/puzzle/board_goal.rs", "board_goal"),
    ("duel/mapper/puzzle/board_goal.rs", "BoardGoal"),
    ("duel/mapper/puzzle/map_puzzle.rs", "map_puzzle"),
    ("duel/mapper/puzzle/map_puzzle.rs", "MapPuzzle"),
    ("duel/mapper/puzzle/puzzle_solve.rs", "puzzle_solve"),
    ("duel/mapper/starter_odds.rs", "starter_odds"),
    ("duel/mapper/starter_table.rs", "starter_table"),
    ("duel/mapper/stress/stress_deal.rs", "StressDeal"),
    ("duel/mapper/stress/stress_run.rs", "stress_run"),
    ("duel/mapper/stress/stress_search.rs", "stress_search"),
    ("duel/mapper/stress/stress_search.rs", "StressSearch"),
    ("duel/mapper/stress/stress_suite.rs", "stress_suite"),
    ("duel/mapper/stress/stress_suite.rs", "StressSet"),
    ("duel/mapper/stress/stress_suite.rs", "StressSuite"),
    ("duel/mapper/train/train_gate.rs", "train_gate"),
    ("duel/search/turn_solve.rs", "turn_solve"),
    ("kotlin/java_hash_map.rs", "JavaHashMap"),
    ("shootout/bench/shootout_results.rs", "shootout_results"),
    ("world/hand_math.rs", "hand_math"),
    ("world/hand_math.rs", "HandCounter"),
    ("duel/effects/goldfish/kit.rs", "kit"),
    ("duel/mapper/map_search.rs", "MapSearch"),
    ("duel/mapper/stress/stress_deal.rs", "stress_deal"),
    ("duel/mapper/board_read.rs", "board_read"),
    ("duel/mapper/map_moves.rs", "map_moves"),
    ("duel/mapper/map_search.rs", "map_search"),
    ("duel/search/battle_plan.rs", "battle_plan"),
    ("duel/search/carry.rs", "Carry"),
    ("duel/search/deciders.rs", "deciders"),
    ("duel/search/ladder/bench.rs", "bench"),
    ("duel/search/ladder/greedy_player.rs", "greedy_player"),
    ("duel/search/ladder/ladder.rs", "ladder_of"),
    ("duel/search/ladder/ladder.rs", "LadderRoster"),
    ("duel/search/ladder/ladder_ratings.rs", "ratings"),
    ("duel/search/play_around.rs", "play_around"),
    ("duel/search/play_around.rs", "Position"),
    ("duel/search/regret.rs", "regret"),
    ("duel/search/regret.rs", "Ask"),
    ("duel/search/search_player.rs", "search_player"),
    ("duel/search/search_player.rs", "Strength"),
    ("duel/search/search_player.rs", "SearchPlayer"),
    ("duel/search/search_version.rs", "search_version"),
    ("duel/search/search_version.rs", "SearchVersion"),
    ("duel/search/seat_door.rs", "CueKind"),
    ("duel/search/seen.rs", "seen"),
    ("duel/search/seen.rs", "Seen"),
    ("duel/search/turn_line.rs", "turn_line"),
    ("duel/search/turn_search.rs", "TurnSearch"),
    ("duel/search/turn_value.rs", "TurnValue"),
    ("duel/search/worlds.rs", "worlds"),
    ("duel/text/notation.rs", "notation"),
    ("kotlin/random.rs", "Random"),
    // R4, Shootout's fit.
    ("shootout/math/logistic.rs", "Logistic"),
    ("shootout/math/logistic.rs", "Normal"),
    ("shootout/math/matrix.rs", "Matrix"),
    ("shootout/math/matrix.rs", "Cholesky"),
    ("shootout/model/decks.rs", "Decks"),
    ("shootout/model/decks.rs", "Pool"),
    ("shootout/model/fitter.rs", "Fitter"),
    ("shootout/model/hand.rs", "Hand"),
    ("shootout/model/hand.rs", "DeckList"),
    ("shootout/model/hand_rates.rs", "HandRates"),
    ("shootout/model/hand_value.rs", "HandValue"),
    ("shootout/model/likelihood.rs", "Likelihood"),
    ("shootout/model/model_spec.rs", "CardPair"),
    ("shootout/model/model_spec.rs", "SpecParts"),
    ("shootout/model/model_spec.rs", "ModelSpec"),
    ("shootout/model/posterior.rs", "Posterior"),
    ("shootout/model/prior.rs", "Prior"),
    ("shootout/model/ratings.rs", "Estimate"),
    ("shootout/model/reporter.rs", "Reporter"),
    ("shootout/model/trial.rs", "Stratum"),
    ("shootout/model/trial.rs", "Answer"),
    // R6.1a, the core of Ai's harness.
    ("ai/agent_loop.rs", "agent_loop"),
    ("ai/agent_loop.rs", "TurnRequest"),
    ("ai/ai_modes.rs", "ai_modes"),
    ("ai/calc/calc.rs", "calc"),
    ("ai/chat.rs", "chat"),
    ("ai/chat.rs", "ChatTurn"),
    ("ai/chat.rs", "ToolResult"),
    ("ai/chat.rs", "AiSession"),
    ("ai/chat.rs", "Part"),
    ("ai/chat.rs", "Image"),
    ("ai/check/fact_check.rs", "fact_check"),
    ("ai/compaction.rs", "compaction"),
    ("ai/context_windows.rs", "context_windows"),
    ("ai/memory/memory_budget.rs", "memory_budget"),
    ("ai/operator_words.rs", "operator_words"),
    ("ai/providers/prices.rs", "prices"),
    ("ai/queued.rs", "queued"),
    ("ai/tool_spec.rs", "tool_spec"),
    ("ai/tool_spec.rs", "ToolSpec"),
    ("ai/tool_tiers.rs", "tool_tiers"),
    ("ai/tool_tiers.rs", "ToolTier"),
    ("ai/trace/run_trace.rs", "run_trace"),
    ("ai/trace/run_trace.rs", "RunTracer"),
    ("ai/trace/run_trace.rs", "Traced"),
    ("ai/wire/anthropic_models.rs", "anthropic_models"),
    ("ai/wire/open_ai_chat.rs", "open_ai_chat"),
    ("ai/wire/open_ai_chat.rs", "OpenAiEndpoint"),
    ("ai/wire/open_ai_chat.rs", "OpenAiStream"),
    ("ai/wire/unreachable.rs", "unreachable"),
    ("ai/wire/wire_dialect.rs", "wire_dialect"),
    ("ai/ai_tools.rs", "ai_tools"),
    ("ai/ai_settings.rs", "ai_settings"),
    ("ai/blind_work.rs", "blind_work"),
    ("ai/providers/providers.rs", "providers"),
    ("ai/providers/model_names.rs", "model_names"),
    ("ai/providers/saved_connections.rs", "saved_connections"),
    ("ai/providers/setup_guide.rs", "setup_guide"),
    ("ai/providers/setup_steps.rs", "setup_steps"),
    ("ai/providers/providers.rs", "ConnectKind"),
    ("ai/providers/setup_steps.rs", "SetupStep"),
    ("ai/text/chat_chart.rs", "chat_chart"),
    ("ai/text/chat_chart.rs", "Chart"),
    ("ai/text/chat_follow.rs", "ChatFollow"),
    ("ai/text/chat_markdown.rs", "chat_markdown"),
    ("ai/text/markdown_memo.rs", "MarkdownMemo"),
    ("ai/text/micro_caps.rs", "micro_caps"),
    ("ai/text/table_fit.rs", "table_fit"),
    ("ai/prompt/prompt_builder.rs", "prompt_builder"),
    ("ai/prompt/prompt_builder.rs", "Setup"),
    ("ai/card_words.rs", "card_words"),
    ("ai/deck_learning.rs", "deck_learning"),
    ("ai/work_notice.rs", "work_notice"),
    ("ai/evidence/evidence.rs", "Source"),
    ("ai/memory/ai_memory.rs", "MemoryKind"),
    ("ai/memory/ai_memory.rs", "MemoryDoc"),
    ("ai/evidence/evidence.rs", "evidence"),
    ("ai/evidence/ledger.rs", "ledger"),
    ("ai/evidence/numbers.rs", "numbers"),
    ("ai/memory/ai_memory.rs", "ai_memory"),
    ("ai/memory/memory_query.rs", "memory_query"),
    ("ai/memory/memory_review.rs", "memory_review"),
    ("ai/memory/memory_scope.rs", "memory_scope"),
    ("ai/memory/persona.rs", "persona"),
    ("ai/memory/profile_coverage.rs", "profile_coverage"),
    ("ai/memory/guide_work.rs", "guide_work"),
    ("ai/tune_intensity.rs", "TuneIntensity"),
    ("ai/brain_tools.rs", "brain_tools"),
    ("ai/claude_tools.rs", "claude_tools"),
    ("ai/code/code_tools.rs", "code_tools"),
    ("ai/course_tools.rs", "course_tools"),
    ("ai/crew_tools.rs", "crew_tools"),
    ("ai/fx_tools.rs", "fx_tools"),
    ("ai/learn_tools.rs", "learn_tools"),
    ("ai/mapper_tools.rs", "mapper_tools"),
    ("ai/schedule_tools.rs", "schedule_tools"),
    ("ai/seminar_tools.rs", "seminar_tools"),
    ("ai/shootout_tools.rs", "shootout_tools"),
    ("ai/train_tools.rs", "train_tools"),
    ("ai/usage_tools.rs", "usage_tools"),
    ("sync/sync_merges.rs", "sync_merges"),
    ("duel/mapper/compare/compare_words.rs", "compare_words"),
    ("duel/mapper/mapper_files.rs", "mapper_files"),
    ("duel/mapper/train/gate_set.rs", "gate_set"),
    ("duel/mapper/train/gate_set.rs", "GateSet"),
    ("duel/mapper/train/gate_set.rs", "HeldOut"),
    ("duel/mapper/train/hardware_plan.rs", "hardware_plan"),
    ("duel/mapper/train/net_prior.rs", "net_prior"),
    ("duel/mapper/train/net_prior.rs", "NetPrior"),
    ("duel/mapper/train/train_ladder.rs", "train_ladder"),
    ("duel/mapper/train/train_loop.rs", "train_loop"),
    ("duel/mapper/train/train_loop.rs", "TrainLoop"),
    ("duel/mapper/train/train_words.rs", "train_words"),
    ("duel/mapper/train/trainer_link.rs", "trainer_link"),
    ("duel/mapper/train/trainer_link.rs", "TrainEvent"),
    ("duel/mapper/training_export.rs", "training_export"),
    ("duel/mapper/training_export.rs", "MapperVocab"),
    ("site/site_head.rs", "site_head"),
    ("site/site_publish.rs", "site"),
    ("sync/cloud_sign_in.rs", "sign_in"),
    ("sync/cloud_stores.rs", "cloud_stores"),
    ("sync/cloud_stores.rs", "GoogleDriveStore"),
    ("sync/guide_history.rs", "guide_history"),
    ("sync/guide_history.rs", "GuideHistory"),
    ("sync/guide_merge.rs", "guide_merge"),
    ("sync/hash_order.rs", "hash_order"),
    ("sync/hash_order.rs", "HashOrdered"),
    ("sync/http.rs", "http"),
    ("sync/json_merge.rs", "json_merge"),
    ("sync/sync.rs", "sync"),
    ("sync/sync.rs", "Version"),
    ("sync/sync.rs", "SyncState"),
    ("sync/sync_engine.rs", "sync_engine"),
    ("sync/sync_plan.rs", "sync_plan"),
    ("sync/synced_deck.rs", "synced_deck"),
    ("sync/synced_deck.rs", "SyncedDeck"),
    ("sync/synced_prefs.rs", "synced_prefs"),
    ("sync/web_dav_store.rs", "web_dav_store"),
    ("sync/web_dav_store.rs", "WebDavStore"),
    ("pdf/true_type.rs", "TrueType"),
    ("pdf/pdf_document.rs", "pdf_document"),
    ("pdf/pdf_document.rs", "PdfDocument"),
    ("pdf/pdf_document.rs", "PdfImage"),
    ("ai/web/one_line.rs", "one_line"),
    ("ai/report/book/book_suggestions.rs", "writer"),
    ("ai/report/book/book_suggestions.rs", "change"),
    ("ai/report/book/book_suggestions.rs", "editor"),
    ("ai/report/book/guide_card_index.rs", "guide_card_index"),
    ("ai/report/book/suggestions_tool.rs", "suggestions_tool"),
    ("ai/report/book/book_suggestions.rs", "book_suggestions"),
    ("ai/report/book/guide_review.rs", "guide_review"),
    ("ai/report/book/book_notes.rs", "book_notes"),
    ("ai/report/book/reader_guide_tool.rs", "reader_guide_tool"),
    ("ai/report/book/write_brief.rs", "write_brief"),
    ("ai/report/book/book_upgrade.rs", "book_upgrade"),
    ("ai/report/book/book_freshness.rs", "book_freshness"),
    ("ai/report/book/book_review.rs", "book_review"),
    // R6.5a, the crews, and the lab with the guide's book.
    ("ai/crew/assumptions.rs", "assumptions"),
    ("ai/crew/claim_board.rs", "claim_board"),
    ("ai/crew/claim_board.rs", "Claim"),
    ("ai/crew/claim_board.rs", "ClaimBoard"),
    ("ai/crew/claim_scope.rs", "claim_scope"),
    ("ai/crew/claims.rs", "claims"),
    ("ai/crew/claims.rs", "Claims"),
    ("ai/crew/consult_brief.rs", "consult_brief"),
    ("ai/crew/crew_budget.rs", "crew_budget"),
    ("ai/crew/crew_budget.rs", "CrewBudget"),
    ("ai/crew/crew_budget.rs", "Measure"),
    ("ai/crew/crew_carry_on.rs", "crew_carry_on"),
    ("ai/crew/crew_carry_on.rs", "Memo"),
    ("ai/crew/crew_clock.rs", "crew_clock"),
    ("ai/crew/crew_ends.rs", "crew_ends"),
    ("ai/crew/crew_engine.rs", "crew_engine"),
    ("ai/crew/crew_engine.rs", "Spawned"),
    ("ai/crew/crew_engine.rs", "CrewEngine"),
    ("ai/crew/crew_engine.rs", "Made"),
    ("ai/crew/crew_failure.rs", "crew_failure"),
    ("ai/crew/crew_fold.rs", "crew_fold"),
    ("ai/crew/crew_fold.rs", "TaskState"),
    ("ai/crew/crew_fold.rs", "CrewSnapshot"),
    ("ai/crew/crew_form.rs", "crew_form"),
    ("ai/crew/crew_history.rs", "crew_history"),
    ("ai/crew/crew_log.rs", "crew_log"),
    ("ai/crew/crew_log.rs", "CrewEntry"),
    ("ai/crew/crew_review.rs", "crew_review"),
    ("ai/crew/crew_review.rs", "CrewWrite"),
    ("ai/crew/crew_rules.rs", "crew_rules"),
    ("ai/crew/crew_rules.rs", "CrewBounds"),
    ("ai/crew/routes.rs", "routes"),
    ("ai/crew/routes.rs", "To"),
    ("ai/crew/run_profile.rs", "run_profile"),
    ("ai/crew/run_profile.rs", "RunBudget"),
    ("ai/crew/run_profile.rs", "RunProfile"),
    ("ai/crew/schedules.rs", "schedules"),
    ("ai/crew/schedules.rs", "Schedule"),
    ("ai/crew/scope_targets.rs", "scope_targets"),
    ("ai/crew/study_claims.rs", "study_claims"),
    ("ai/crew/taint.rs", "taint"),
    ("ai/crew/unwatched.rs", "unwatched"),
    ("ai/crew/unwatched.rs", "Unwatched"),
    ("ai/lab/lab_book.rs", "lab_book"),
    ("ai/lab/lab_verify.rs", "lab_verify"),
    // R7.3a, the duel's words.
    ("ai/vision/name_match.rs", "name_match"),
    ("ai/voice/hints.rs", "hints"),
    ("duel/selection.rs", "selection"),
    ("duel/shortcut_asking.rs", "ReplayChooser"),
    ("duel/shortcut_asking.rs", "ShortcutAsking"),
    ("duel/shortcuts.rs", "shortcuts"),
    ("duel/shortcuts.rs", "Shortcuts"),
    ("duel/text/answer.rs", "answer"),
    ("duel/text/command.rs", "command"),
    ("duel/text/complete.rs", "complete"),
    ("duel/text/coverage.rs", "coverage"),
    ("duel/text/letters.rs", "letters"),
    ("duel/text/lookup.rs", "lookup"),
    ("duel/text/name_score.rs", "name_score"),
    ("duel/text/phonetic.rs", "phonetic"),
    ("duel/text/pile_words.rs", "pile_words"),
    ("duel/text/position_glyphs.rs", "position_glyphs"),
    ("duel/text/preview.rs", "preview"),
    ("duel/text/shortcut_line.rs", "shortcut_line"),
    ("duel/text/shortcut_line.rs", "AnswerChooser"),
    ("duel/text/shortcut_line.rs", "ShortcutAnswers"),
    ("duel/text/shortcut_window.rs", "window"),
    ("duel/text/spotlight.rs", "spotlight"),
    ("duel/text/spotlight.rs", "State"),
    ("duel/voice/duel_speech.rs", "duel_speech"),
    ("layout/slot.rs", "Slot"),
    ("ai/playbook/playbook.rs", "playbook"),
    ("ai/playbook/playbook.rs", "Kind"),
    ("ai/playbook/playbook.rs", "Going"),
    ("ai/playbook/playbook.rs", "Confidence"),
    ("ai/playbook/playbook_edits.rs", "playbook_edits"),
    ("ai/playbook/playbook_names.rs", "playbook_names"),
    ("ai/playbook/playbook_search.rs", "playbook_search"),
    ("ai/playbook/line_hints.rs", "line_hints"),
    ("ai/proposals/proposals.rs", "proposals"),
    ("ai/proposals/proposal_score.rs", "proposal_score"),
    ("ai/meta/field_shares.rs", "field_shares"),
    ("prep/matchup_ledger.rs", "matchup_ledger"),
    ("ai/brain/brain_checks.rs", "brain_checks"),
    ("ai/brain/brain_items.rs", "brain_items"),
    ("ai/brain/brain_items.rs", "BrainState"),
    ("ai/playbook/line_read.rs", "line_read"),
    ("ai/playbook/line_reach.rs", "line_reach"),
    ("ai/playbook/line_check.rs", "line_check"),
    ("ai/playbook/mapper_corroboration.rs", "mapper_corroboration"),
    // R7.7a, Present without its window.
    ("present/class.rs", "Element"),
    ("present/mod.rs", "Thrown"),
    ("present/chart_inks.rs", "chart_inks"),
    ("present/placeholders.rs", "placeholders"),
    ("present/present_codec.rs", "present_codec"),
    ("present/present_codec.rs", "geometry"),
    ("present/present_model.rs", "present_model"),
    ("present/present_model.rs", "Presentation"),
    ("present/present_model.rs", "DeckSnapshot"),
    ("present/present_model.rs", "DeckFocus"),
    ("present/present_model.rs", "Slide"),
    ("present/present_model.rs", "Element"),
    ("present/present_model.rs", "Para"),
    ("present/present_model.rs", "Fill"),
    ("present/present_model.rs", "Stroke"),
    ("present/present_model.rs", "Chart"),
    ("present/present_model.rs", "Stat"),
    ("present/present_model.rs", "Anim"),
    ("present/present_model.rs", "Transition"),
    ("present/slide_layouts.rs", "slide_layouts"),
    ("present/slide_layouts.rs", "present_ids"),
    ("present/slide_layouts.rs", "ease"),
    ("present/themes.rs", "themes"),
    ("present/themes.rs", "Theme"),
    ("present/themes.rs", "slide_fonts"),
    ("present/themes.rs", "slide_color"),
    ("present/stage/webcam_layout.rs", "webcam_layout"),
    ("present/stage/webcam_layout.rs", "Box"),
    ("present/stage/webcam_layout.rs", "WebcamZone"),
    ("present/stage/slide_camera.rs", "slide_camera"),
    ("present/stage/deck_stage.rs", "deck_stage"),
    ("present/stage/deck_stage.rs", "StageFrame"),
    ("present/play/builds.rs", "builds"),
    ("present/play/builds.rs", "ElementState"),
    ("present/play/morph.rs", "morph"),
    ("present/play/present_show.rs", "present_show"),
    ("present/play/present_show.rs", "Cursor"),
    ("present/play/present_show.rs", "CompiledShow"),
    ("present/edit/snap.rs", "snap"),
    ("present/edit/align.rs", "align"),
    ("present/edit/edit_history.rs", "EditHistory"),
    ("present/edit/transform.rs", "transform"),
    ("present/edit/transform.rs", "Handle"),
    ("present/edit/slide_zoom.rs", "slide_zoom"),
    ("present/edit/slide_zoom.rs", "SlideZoom"),
    ("present/edit/rich_text.rs", "rich_text"),
    ("present/edit/present_edits.rs", "present_edits"),
    ("present/edit/present_edits.rs", "slide_clip"),
    ("present/edit/editor_edits.rs", "editor_edits"),
    ("present/edit/editor_edits.rs", "SlidePicks"),
    ("present/modules/mod.rs", "modules"),
    ("present/ai/present_brief.rs", "present_brief"),
    ("present/ai/present_brief.rs", "PresentBrief"),
    ("present/ai/restyle_brief.rs", "restyle_brief"),
    ("present/ai/restyle_brief.rs", "RestyleBrief"),
    ("present/ai/present_report.rs", "present_report"),
    ("present/ai/present_writer.rs", "present_writer"),
    ("present/record/take.rs", "take"),
    ("present/record/take.rs", "Take"),
    ("present/record/take.rs", "TakeEvent"),
    ("present/record/take.rs", "TakeState"),
    ("present/record/take_log.rs", "take_log"),
    ("present/record/take_log.rs", "TakeLog"),
    ("present/record/render_plan.rs", "render_plan"),
    ("present/record/render_plan.rs", "Frame"),
    ("present/record/chapters.rs", "chapters"),
    ("present/record/take_paths.rs", "take_paths"),
    ("present/record/camera_fit.rs", "camera_fit"),
    ("present/record/camera_names.rs", "camera_names"),
    ("present/record/synthetic_camera.rs", "synthetic_camera"),
    ("present/record/yuv420.rs", "yuv420"),
    ("present/record/wav.rs", "wav"),
    ("present/record/wav.rs", "Info"),
    ("present/record/encoder_pick.rs", "encoder_pick"),
    ("present/record/take_rate.rs", "take_rate"),
    ("ai/course/browse_guard.rs", "browse_guard"),
    ("ai/course/chapters.rs", "chapters"),
    ("ai/course/course.rs", "Chapter"),
    ("ai/course/course.rs", "Course"),
    ("ai/course/course.rs", "ReplayRef"),
    ("ai/course/course.rs", "course"),
    ("ai/course/course_brief.rs", "course_brief"),
    ("ai/course/course_export.rs", "course_export"),
    ("ai/course/course_orphans.rs", "course_orphans"),
    ("ai/course/course_reading.rs", "course_reading"),
    ("ai/brain/card_check.rs", "card_check"),
    ("ai/brain/matchup_check.rs", "matchup_check"),
    ("ai/brain/ruling_check.rs", "ruling_check"),
    ("ai/brain/decision_check.rs", "decision_check"),
    ("ai/brain/starter_role.rs", "starter_role"),
    ("ai/playbook/playbook.rs", "Playbook"),
    ("ai/playbook/playbook.rs", "Play"),
    ("prep/test_stats.rs", "Rate"),
    ("ai/proposals/proposals.rs", "ProposalBook"),
    ("ai/playbook/line_reach.rs", "Ran"),
    ("ai/brain/sleep/sleep.rs", "sleep"),
    ("ai/brain/sleep/sleep_answers.rs", "sleep_answers"),
    ("ai/brain/sleep/sleep_brief.rs", "sleep_brief"),
    ("ai/brain/sleep/sleep_find.rs", "sleep_find"),
    ("ai/brain/sleep/sleep_gate.rs", "sleep_gate"),
    ("ai/brain/sleep/sleep_ops.rs", "sleep_ops"),
    ("ai/brain/sleep/sleep_probes.rs", "sleep_probes"),
    ("ai/brain/sleep/sleep_profile.rs", "sleep_profile"),
    ("ai/brain/sleep/sleep_recheck.rs", "sleep_recheck"),
    ("ai/brain/sleep/sleep_suggest.rs", "sleep_suggest"),
    ("ai/brain/sleep/sleep_words.rs", "sleep_words"),
    ("ai/brain/sleep/sleeper.rs", "sleeper"),
    ("ai/brain/sleep/sleep.rs", "SleepRecord"),
    ("ai/brain/sleep/sleep.rs", "BrainView"),
    ("ai/brain/sleep/sleep.rs", "SleepOp"),
    ("ai/web/untrusted.rs", "untrusted"),
    ("duel/ai/duel_guide.rs", "duel_guide"),
    ("ai/brain/insight/hypotheses.rs", "hypotheses"),
    ("ai/brain/insight/miners.rs", "miners"),
    ("ai/brain/insight/promotion.rs", "promotion"),
    ("ai/brain/brain_measure.rs", "brain_measure"),
    ("ai/brain/brain_pairs.rs", "brain_pairs"),
    ("ai/brain/brain_series.rs", "brain_series"),
    ("ai/code/admission.rs", "admission"),
    ("ai/code/agent_recipe.rs", "agent_recipe"),
    ("ai/code/code_critic.rs", "code_critic"),
    ("ai/code/code_package.rs", "code_package"),
    ("ai/code/code_reading.rs", "code_reading"),
    ("ai/code/mutants.rs", "mutants"),
    ("ai/code/package_harness.rs", "package_harness"),
    ("ai/code/prior_package.rs", "prior_package"),
    ("ai/crew/agent_role.rs", "agent_role"),
    ("ai/feedback/mod.rs", "feedback"),
    ("ai/predict/predictions.rs", "predictions"),
    ("ai/course/db_replay.rs", "Turn"),
    ("ai/course/db_replay.rs", "db_replay"),
    ("ai/course/human_pace.rs", "human_pace"),
    ("ai/course/page_snapshot.rs", "page_snapshot"),
    ("ai/course/replay_library.rs", "Turn"),
    ("ai/course/replay_library.rs", "replay_library"),
    ("ai/course/replay_stats.rs", "replay_stats"),
    ("ai/course/study_chunks.rs", "Part"),
    ("ai/course/study_chunks.rs", "RetryKind"),
    ("ai/course/study_chunks.rs", "study_chunks"),
    ("ai/course/study_queue.rs", "Step"),
    ("ai/course/study_queue.rs", "study_queue"),
    ("ai/course/transcript.rs", "Transcript"),
    ("ai/course/transcript.rs", "transcript"),
    ("ai/exam/author_exam.rs", "author_exam"),
    ("ai/exam/exam_brief.rs", "exam_brief"),
    ("ai/exam/exam_pairs.rs", "ExamPairs"),
    ("ai/exam/exam_pairs.rs", "exam_pairs"),
    ("ai/exam/exam_table.rs", "ExamTable"),
    ("ai/exam/exam_table.rs", "Hand"),
    ("ai/exam/exam_table.rs", "Seen"),
    ("ai/exam/exam_table.rs", "exam_table"),
    ("ai/lab/guide_measures.rs", "Deck"),
    ("ai/lab/guide_measures.rs", "guide_measures"),
    ("ai/lab/harness_variant.rs", "harness_variant"),
    ("ai/lab/lab_briefs.rs", "lab_briefs"),
    ("ai/lab/lab_budget.rs", "lab_budget"),
    ("ai/lab/lab_desk.rs", "Command"),
    ("ai/lab/lab_desk.rs", "lab_desk"),
    ("ai/lab/lab_facts.rs", "lab_facts"),
    ("ai/lab/lab_history.rs", "lab_history"),
    ("ai/lab/lab_judge.rs", "Pick"),
    ("ai/lab/lab_judge.rs", "lab_judge"),
    ("ai/lab/lab_log.rs", "lab_log"),
    ("ai/lab/lab_pick_page.rs", "lab_pick_page"),
    ("ai/lab/lab_prompt.rs", "lab_prompt"),
    ("ai/lab/lab_reading.rs", "Said"),
    ("ai/lab/lab_reading.rs", "lab_reading"),
    ("ai/lab/lab_snapshot.rs", "lab_snapshot"),
    ("ai/lab/lab_start.rs", "lab_start"),
    ("ai/lab/lab_tools.rs", "lab_tools"),
    ("ai/lab/lab_trial.rs", "Call"),
    ("ai/lab/lab_trial.rs", "LabPaths"),
    ("ai/lab/lab_trial.rs", "lab_trial"),
    ("ai/lab/lab_wire.rs", "lab_wire"),
    ("ai/report/book/book_checks.rs", "book_checks"),
    ("ai/report/book/book_glossary.rs", "book_glossary"),
    ("ai/report/book/book_math.rs", "book_math"),
    ("ai/report/book/book_prose.rs", "book_prose"),
    ("ai/report/book/book_charts.rs", "book_charts"),
    ("ai/report/book/book_flow/blocks_of_play.rs", "blocks_of_play"),
    ("ai/report/book/book_flow/blocks_of_play.rs", "BookFlow"),
    ("ai/report/book/book_flow/deck.rs", "BookFlow"),
    ("ai/report/book/book_flow/mod.rs", "book_flow"),
    ("ai/report/book/book_flow/mod.rs", "BookFlow"),
    ("ai/report/book/book_flow/mod.rs", "Known"),
    ("ai/report/book/book_flow/mod.rs", "Scroll"),
    ("ai/report/book/book_flow/mod.rs", "Item"),
    ("ai/report/book/book_flow/textbook.rs", "BookFlow"),
    ("ai/report/book/book_flow/words.rs", "book_flow"),
    ("ai/report/book/book_grid.rs", "book_grid"),
    ("ai/report/book/book_html.rs", "book_html"),
    ("ai/report/book/book_html.rs", "Page"),
    ("ai/report/book/book_kinds.rs", "book_kinds"),
    ("ai/report/book/book_marks.rs", "book_marks"),
    ("ai/report/book/book_marks.rs", "BookMarks"),
    ("ai/report/book/book_pdf.rs", "book_pdf"),
    ("ai/report/book/book_pdf.rs", "Print"),
    ("ai/report/book/book_slides.rs", "book_slides"),
    ("ai/report/book/book_visuals.rs", "book_visuals"),
    ("ai/report/book/book_visuals.rs", "CannonsVisual"),
    ("ai/report/book/engine_layout.rs", "EngineLayout"),
    ("ai/report/book/glossary_symbols.rs", "glossary_symbols"),
    ("ai/report/book/guide_card_art.rs", "GuideCardArt"),
    ("ai/report/book/guide_card_links.rs", "GuideCardLinks"),
    ("ai/report/book/guide_methodology_html.rs", "guide_methodology_html"),
    ("ai/report/book/guide_reading_html.rs", "guide_reading_html"),
    ("ai/report/book/guide_reading_html.rs", "Reading"),
    ("ai/report/book/ink.rs", "Ink"),
    ("ai/report/book/ink.rs", "Shape"),
    ("ai/report/book/ink.rs", "Area"),
    ("ai/report/book/ink.rs", "Drawing"),
    ("ai/report/book/pdf_ink.rs", "pdf_ink"),
    ("ai/report/book/pen.rs", "pen"),
    ("ai/report/book/pen.rs", "Pen"),
    ("ai/report/book/pen.rs", "Faces"),
    ("ai/report/book/pen.rs", "Setting"),
    ("ai/report/book/svg_ink.rs", "svg_ink"),
    ("ai/report/session_report.rs", "session_report"),
    ("ai/report/session_report.rs", "SessionReport"),
    ("ai/report/report_measures.rs", "report_measures"),
    ("ai/report/report_pdf.rs", "report_pdf"),
    ("pdf/decklist_page.rs", "decklist_page"),
    ("ai/report/book/book_refs.rs", "BookRefs"),
    ("ai/report/book/book_refs.rs", "book_refs"),
    ("ai/report/book/book_style.rs", "book_style"),
    ("ai/rules/game_rules_skill.rs", "game_rules_skill"),
    ("ai/rules/rules_primer.rs", "rules_primer"),
    ("ai/rules/wikitext.rs", "wikitext"),
    ("ai/rules/ygo_org.rs", "ygo_org"),
    ("ai/skills/built_in_skills.rs", "built_in_skills"),
    ("ai/skills/course_skills.rs", "course_skills"),
    ("ai/skills/deck_skills.rs", "deck_skills"),
    ("ai/skills/effects_skills.rs", "effects_skills"),
    ("ai/skills/mapper_skills.rs", "mapper_skills"),
    ("ai/skills/shootout_skills.rs", "shootout_skills"),
    ("ai/skills/skills.rs", "skills"),
    ("duel/effects/goldfish/goldfish_result.rs", "goldfish_result"),
    ("duel/record/duel_results.rs", "duel_results"),
    ("prep/backtest.rs", "backtest"),
    ("prep/prep_plan.rs", "prep_plan"),
    ("ai/report/book/guide_book.rs", "Chapter"),
    ("ai/report/book/guide_book.rs", "GuideBook"),
    ("ai/report/book/guide_book.rs", "guide_book"),
    ("ai/report/book/guide_facts.rs", "Fill"),
    ("ai/report/book/guide_facts.rs", "guide_facts"),
    ("ai/report/book/guide_home.rs", "guide_home"),
    ("ai/report/book/guide_pages.rs", "guide_pages"),
    ("ai/report/book/key_tagline.rs", "key_tagline"),
    ("ai/report/book/lookups.rs", "Cannons"),
    ("ai/report/book/lookups.rs", "lookups"),
    ("ai/report/reader_guide.rs", "reader_guide"),
    // R6.6a: the goldfish and what follows a line.
    ("duel/ai/combos.rs", "combos"),
    ("duel/ai/combos.rs", "ComboBook"),
    ("duel/effects/goldfish/goldfish.rs", "run"),
    ("duel/effects/goldfish/goldfish.rs", "GoldfishSetup"),
    ("duel/effects/goldfish/goldfish.rs", "Progress"),
    ("duel/effects/goldfish/goldfish_browse.rs", "browse"),
    ("duel/effects/goldfish/goldfish_plan.rs", "goldfish_plan"),
    ("duel/effects/goldfish/goldfish_replay.rs", "replay"),
    ("duel/effects/goldfish/goldfish_result.rs", "store"),
    ("duel/effects/goldfish/goldfish_result.rs", "GoldfishDoc"),
    ("duel/effects/goldfish/goldfish_result.rs", "GoldfishResult"),
    ("duel/effects/goldfish/target_draft.rs", "target_draft"),
    ("duel/effects/goldfish/target_draft.rs", "TargetDraft"),
    ("duel/effects/goldfish/target_draft.rs", "NeedKind"),
    ("duel/effects/goldfish/target_draft.rs", "BoardPlace"),
    ("duel/mapper/line_follow.rs", "line_follow"),
    ("duel/effects/fx_asks.rs", "fx_asks"),
    ("duel/effects/fx_asks.rs", "FxAsked"),
    ("duel/effects/fx_asks.rs", "FxOffer"),
    ("duel/effects/fx_check.rs", "fx_check"),
    ("duel/effects/fx_library.rs", "fx_library"),
    ("duel/effects/fx_library.rs", "FxReview"),
    ("duel/effects/fx_library.rs", "FxStatus"),
    ("duel/effects/fx_lints.rs", "fx_lints"),
    ("duel/effects/fx_suggest.rs", "fx_suggest"),
    ("duel/effects/fx_trust.rs", "fx_trust"),
    ("duel/effects/fx_words.rs", "fx_words"),
    ("duel/effects/fx_samples.rs", "fx_samples"),
    ("duel/effects/fx_samples.rs", "uid"),
    ("duel/effects/fx_trust.rs", "FxPlayed"),
    ("duel/effects/fx_trust.rs", "FxTrust"),
    ("prep/mod.rs", "prep"),
    ("prep/backtest.rs", "backtest"),
    ("prep/decklist_sheet.rs", "decklist_sheet"),
    ("prep/drill.rs", "drill"),
    ("prep/event_odds.rs", "event_odds"),
    ("prep/ledger_record.rs", "ledger_record"),
    ("prep/matchup_ledger.rs", "matchup_ledger"),
    ("prep/opponent_match.rs", "opponent_match"),
    ("prep/policy.rs", "policy"),
    ("prep/practice_plan.rs", "practice_plan"),
    ("prep/prep_model.rs", "prep_model"),
    ("prep/prep_plan.rs", "prep_plan"),
    ("prep/test_stats.rs", "test_stats"),
    ("prep/prep_model.rs", "PrepDoc"),
    ("prep/test_stats.rs", "Rate"),
    ("siding/side_coverage.rs", "SideCoverage"),
    ("world/match_math.rs", "match_math"),
    ("world/world_stats.rs", "world_stats"),
    ("shootout/bench/deck_bench.rs", "deck_bench"),
    ("shootout/bench/shootout_patterns.rs", "shootout_patterns"),
    ("shootout/bench/shootout_pin.rs", "shootout_pin"),
    ("shootout/bench/shootout_reasons.rs", "shootout_reasons"),
    ("shootout/bench/shootout_results_words.rs", "shootout_results_words"),
    ("shootout/bench/shootout_run.rs", "shootout_run"),
    ("shootout/bench/shootout_trust.rs", "shootout_trust"),
    ("shootout/bench/shootout_trust_words.rs", "shootout_trust_words"),
    ("shootout/bench/shootout_words.rs", "shootout_words"),
    ("shootout/bench/shootout_write_up.rs", "shootout_write_up"),
    ("shootout/bench/trial_draws.rs", "trial_draws"),
    ("shootout/select/picker.rs", "picker"),
    ("shootout/select/picker.rs", "Picker"),
    ("shootout/select/proposal.rs", "proposal"),
    ("shootout/select/real_world.rs", "real_world"),
    ("shootout/select/stop_rule.rs", "stop_rule"),
    ("shootout/store/plan_print.rs", "plan_print"),
    ("shootout/store/shootout_log.rs", "shootout_log"),
    ("shootout/store/shootout_paths.rs", "shootout_paths"),
    ("shootout/store/shootout_priors.rs", "shootout_priors"),
    ("shootout/teach/agreement.rs", "agreement"),
    ("shootout/teach/apprentice.rs", "apprentice"),
    ("shootout/teach/calibration_set.rs", "calibration_set"),
    ("shootout/teach/example_bank.rs", "example_bank"),
    ("shootout/teach/hand_kinds.rs", "hand_kinds"),
    ("shootout/teach/judge_ablation.rs", "judge_ablation"),
    ("shootout/teach/judge_brief.rs", "judge_brief"),
    ("shootout/teach/priors_brief.rs", "priors_brief"),
    ("shootout/teach/rubric.rs", "rubric"),
    ("shootout/teach/teach_steps.rs", "teach_steps"),
    ("shootout/teach/trust.rs", "trust"),
    ("shootout/versus/versus_results.rs", "versus_results"),
    ("shootout/versus/versus_run.rs", "versus_run"),
    ("shootout/versus/versus_words.rs", "versus_words"),
    ("shootout/sim/sim_judge.rs", "sim_judge"),
    ("shootout/sim/study.rs", "study"),
    ("shootout/sim/synthetic_deck.rs", "synthetic_deck"),
    ("shootout/sim/trust_study.rs", "trust_study"),
    ("shootout/bench/deck_bench.rs", "Bench"),
    ("shootout/bench/shootout_patterns.rs", "PatternSorter"),
    ("shootout/bench/shootout_reasons.rs", "ReasonCounts"),
    ("shootout/bench/shootout_results.rs", "ShootoutResults"),
    ("shootout/bench/shootout_run.rs", "ShootoutRun"),
    ("shootout/teach/hand_kinds.rs", "HandKind"),
    ("shootout/teach/hand_kinds.rs", "HandKinds"),
    ("shootout/teach/agreement.rs", "JudgedPair"),
    ("shootout/teach/example_bank.rs", "Situation"),
    ("shootout/teach/judge_ablation.rs", "Variant"),
    ("shootout/versus/versus_run.rs", "VersusRun"),
    ("shootout/sim/sim_judge.rs", "SimJudge"),
    ("shootout/sim/synthetic_deck.rs", "SyntheticDeck"),
    ("shootout/sim/trust_study.rs", "TrustStudy"),
    ("shootout/store/shootout_log.rs", "StoredTrial"),
    ("shootout/store/shootout_priors.rs", "ShootoutPriors"),
    ("ai/seminar/resample_16k.rs", "Resample16k"),
    ("ai/seminar/resample_16k.rs", "resample_16k"),
    ("ai/seminar/seminar.rs", "SeminarEvent"),
    ("ai/seminar/seminar.rs", "seminar"),
    ("ai/seminar/seminar_codec.rs", "seminar_codec"),
    ("ai/seminar/seminar_duel_watch.rs", "Said"),
    ("ai/seminar/seminar_duel_watch.rs", "SeminarDuelWatch"),
    ("ai/seminar/seminar_duel_watch.rs", "seminar_duel_watch"),
    ("ai/seminar/seminar_listening.rs", "seminar_listening"),
    ("ai/seminar/seminar_log.rs", "SeminarLog"),
    ("ai/seminar/seminar_log.rs", "seminar_log"),
    ("ai/seminar/seminar_recorder.rs", "SeminarRecorder"),
    ("ai/seminar/seminar_recorder.rs", "seminar_recorder"),
    ("ai/seminar/seminar_recovery.rs", "seminar_recovery"),
    ("ai/seminar/seminar_search.rs", "seminar_search"),
    ("ai/seminar/seminar_timeline.rs", "seminar_timeline"),
    ("ai/style/writing_style.rs", "writing_style"),
    ("duel/replay/db_convert.rs", "db_convert"),
    ("present/record/take_clock.rs", "TakeClock"),
    ("ai/code/admission.rs", "Admission"),
    ("ai/rules/ygo_org.rs", "Status"),
    // R6.4b: courses, exams, seminars and the lab.
];

/// What no runner names, each with the asked function that reaches it: `(file, name, how)`.
///
/// An entry is a claim, and the test holds the part of it that text can hold: the port's own code uses the name
/// somewhere besides where it is declared, and no runner names it (an entry a runner has made needless fails).
const THROUGH: &[(&str, &str, &str)] = &[
    (
        "world/world_stats.rs",
        "wilson_of",
        "teach_back::reading, keeper_calibration::read and the exam's report take their ranges through it",
    ),
    ("world/world_stats.rs", "wilson", "misplay_rate's ranges and wilson_of take it"),
    ("ai/remote/remote_approval.rs", "plain", "signed refuses each field through it"),
    ("ai/remote/remote_approval.rs", "refusal", "remote_messages::refusal checks every signed message through it"),
    ("ai/swarm/keep/draft.rs", "of_play", "keep_gates::judge asks a run of a line, a decision and a ruling through it"),
    ("ai/swarm/keep/draft.rs", "play", "after, passing and every gate read an entry through it"),
    ("ai/swarm/keep/draft.rs", "encode", "add, edit and keep_apply::apply write an entry through it"),
    ("ai/swarm/keep/keep_apply.rs", "same", "undo, landed and left_in compare entries through it"),
    ("ai/swarm/keep/keep_gates.rs", "person_ref", "judge refuses a draft that names the person through it"),
    ("ai/swarm/keep/keep_journal.rs", "person", "reversal and agreement name the person's device through it"),
    ("ai/swarm/keep/seminar_cite.rs", "said_in", "refusal finds a quote in what was said through it"),
    ("ai/swarm/keep/seminar_cite.rs", "judge", "keep_gates::judge asks G11 through it"),
    ("ai/swarm/rate/allocation.rs", "gain", "choose weighs every unit through it"),
    ("ai/swarm/keep/keep_journal.rs", "outside_sourced", "keeper_calibration::of and swarm_feed::row read it"),
    // R7.1b, Settings.
    ("start/start_steps.rs", "pending_in", "pending is it with Kotlin's own arrivals, which start-steps asks"),
    (
        "store/backup.rs",
        "manifest_in",
        "the manifest read finds, by itself; the file's own tests hold the two together",
    ),
    ("store/backup.rs", "restore_work", "restore's own first half, which the window has done on a thread of its own"),
    ("store/backup.rs", "restore_settings", "restore's own second half, which the window does through what it holds"),
    ("data/pool_sync.rs", "checked_at", "pool_line says it, which offline-words asks"),
    ("operator/unattended.rs", "AT_START_MS", "crash_loop measures by it, which crash-loop asks"),
    ("settings/settings_catalog.rs", "rows", "the table search reads, which settings-catalogue asks row by row"),
    ("stored/in_force.rs", "TEXT_SCALES", "sanitised reads it, which the stored settings' lanes ask"),
    ("update/release_track.rs", "extension", "installer_name says it, which release-track asks"),
    ("update/release_track.rs", "suffix", "installer_name says it, which release-track asks"),
    ("update/release_track.rs", "PREVIEW", "the same track as NEUE's by another word, held by the file's own tests"),
    // R6.5a, the crews.
    ("ai/brain/brain_measure.rs", "exam", "read says it, which lab-book asks"),
    ("ai/crew/agent_role.rs", "SCOUT", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "CHECKER", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "ADVISOR", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "WORKER", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "SLEEPER", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "STUDENT", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "JUDGE", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "SEAT", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "CRITIC", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "KEEPER", "a role crew-claims asks whole, by its name"),
    ("ai/crew/agent_role.rs", "PLANNER", "a role crew-claims asks whole, by its name"),
    ("ai/crew/assumptions.rs", "PREFIX", "assumed_no writes it and of reads by it"),
    ("ai/crew/consult_brief.rs", "REF_CHARS", "build cuts each ref by it"),
    ("ai/crew/crew_budget.rs", "measure", "the engine reads its budget through it, which crew-engine plays"),
    ("ai/crew/crew_carry_on.rs", "LEAD", "next answers with it, which crew-words asks"),
    ("ai/crew/crew_carry_on.rs", "DONE", "next answers with it, which crew-words asks"),
    ("ai/crew/crew_carry_on.rs", "STOPPED", "next answers with it, which crew-words asks"),
    ("ai/crew/crew_carry_on.rs", "FAILED", "next answers with it, which crew-words asks"),
    ("ai/crew/crew_carry_on.rs", "SPENT", "next answers with it, which crew-words asks"),
    ("ai/crew/crew_failure.rs", "KEY", "word, key_refused and busy read it"),
    ("ai/crew/crew_failure.rs", "BUSY", "word, key_refused and busy read it"),
    ("ai/crew/crew_fold.rs", "task", "depth and the engine find a task through it"),
    ("ai/crew/crew_form.rs", "MAX_DOLLARS", "read refuses past it"),
    ("ai/crew/crew_history.rs", "MATCH", "of leaves such a crew out"),
    ("ai/crew/crew_log.rs", "ROOT", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "PERSON", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "SUPERVISOR", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "STARTED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "PROGRESS", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "NOTE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "SPENT", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "CLAIMED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "CONFLICT", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "RELEASED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "PROFILE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "BUDGET", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "ASKED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "GOING_ON", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "STOPPED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "CLOSED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "OVER", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "RESUMED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "PART", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "ALIVE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    (
        "ai/crew/crew_log.rs",
        "TRANSCRIPT_FULL",
        "an entry's word, which the logs crew-engine leaves and crew-log folds hold",
    ),
    ("ai/crew/crew_log.rs", "ROOT_BUSY", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "ROOT_IDLE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    (
        "ai/crew/crew_log.rs",
        "ROOT_WAITING",
        "an entry's word, which the logs crew-engine leaves and crew-log folds hold",
    ),
    ("ai/crew/crew_log.rs", "ROOT_WOKE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "WAITING", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "ANSWERED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "DONE", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_log.rs", "CANCELLED", "an entry's word, which the logs crew-engine leaves and crew-log folds hold"),
    ("ai/crew/crew_review.rs", "MEMORY", "a write's word, which crew-review's documents hold"),
    ("ai/crew/crew_review.rs", "PLAYBOOK", "a write's word, which crew-review's documents hold"),
    ("ai/crew/crew_review.rs", "FILE", "a write's word, which crew-review's documents hold"),
    ("ai/crew/crew_review.rs", "PENDING", "a write's word, which crew-review's documents hold"),
    ("ai/crew/crew_review.rs", "KEPT", "a write's word, which crew-review's documents hold"),
    ("ai/crew/crew_rules.rs", "refusal", "spawn refuses by it, which crew-engine plays"),
    ("ai/crew/routes.rs", "SAME", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "BALANCED", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "BEST", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "CHEAPEST", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "CUSTOM", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "PRESETS", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "ROLES", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "FAMILIES", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "EFFORTS", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "FAMILY_PROVIDERS", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "NOT_HERE", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "panels", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "no_family", "resolve, route_for, budgetable and the routes kept read it"),
    ("ai/crew/routes.rs", "is_plan", "resolve, route_for, budgetable and the routes kept read it"),
    (
        "ai/crew/run_profile.rs",
        "NONE",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "CLOCK",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "PLAN",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "DOLLARS",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "of_minutes",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "of_dollars",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "of_plan",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "VERSION",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "LOOK_ONLY",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "STUDY",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "FREE_HAND",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "OVERNIGHT",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "WAIT",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "ASSUME",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    (
        "ai/crew/run_profile.rs",
        "PARENT",
        "a profile's word or its budget's kind, which crew-profile's presets, forms and measures hold",
    ),
    ("ai/crew/schedules.rs", "HOUR", "rhythm, rhythm_words, print and card read it"),
    ("ai/crew/schedules.rs", "DAY", "rhythm, rhythm_words, print and card read it"),
    ("ai/crew/schedules.rs", "WEEK", "rhythm, rhythm_words, print and card read it"),
    ("ai/crew/schedules.rs", "MOST", "rhythm, rhythm_words, print and card read it"),
    ("ai/crew/schedules.rs", "fields", "rhythm, rhythm_words, print and card read it"),
    ("ai/crew/scope_targets.rs", "USER", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "AGENT", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "SKILLS", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "SETTINGS", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "DECKS_NEW", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "WEBS_NEW", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "PREP", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "PRESENT", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "DUEL", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "WORLD", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "EFFECTS", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "ENGINE", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "SHOOTOUT", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "COURSE", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "FILES", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/scope_targets.rs", "SCHEDULES", "the target of an area's tools, which crew-claims asks of each"),
    ("ai/crew/taint.rs", "OURS", "provider_reads and bars_outside read it"),
    ("ai/crew/taint.rs", "PROVIDER_LOCAL", "provider_reads and bars_outside read it"),
    ("ai/lab/lab_book.rs", "NUMBERS", "run judges and words a refusal by it"),
    ("ai/lab/lab_book.rs", "CHECK", "run judges and words a refusal by it"),
    ("ai/lab/lab_book.rs", "proofs", "run judges and words a refusal by it"),
    ("ai/lab/lab_book.rs", "unsourced", "run judges and words a refusal by it"),
    ("duel/coach/ai_beside_you.rs", "ais_own", "whose decisions `read` and the lessons count"),
    ("duel/coach/misplay_rate.rs", "judged", "which decisions every rate counts"),
    ("duel/coach/prior_print.rs", "BLANK", "a word of `kind` and `words`"),
    ("duel/coach/prior_print.rs", "INTERACTION", "a word of `kind` and `words`"),
    ("duel/coach/prior_print.rs", "FIELD", "a word of `kind` and `words`"),
    ("duel/coach/prior_print.rs", "DECKLIST", "a word of `kind` and `words`"),
    ("duel/coach/win_chance.rs", "A", "the fit `of` reads"),
    ("duel/coach/win_chance.rs", "B", "the fit `of` reads"),
    ("duel/coach/win_chance.rs", "is_misplay", "what every rate and lesson counts"),
    ("duel/matches/ai_match.rs", "PAGE_TOKENS", "when `AgentPlayer` turns a page, which match-run plays"),
    ("duel/matches/ai_match.rs", "PAGE_SHARE", "when `AgentPlayer` turns a page, which match-run plays"),
    ("duel/matches/ai_match.rs", "TOKENS_PER_CUE", "a line of `cost_words`"),
    ("duel/matches/ai_match.rs", "CUES_PER_TURN", "a line of `cost_words`"),
    ("duel/matches/ai_match.rs", "BUDGETS", "the smallest that holds an estimate"),
    ("duel/matches/match_prompt.rs", "SINCE", "the words of `cue`"),
    ("duel/matches/match_prompt.rs", "SINCE_HEAD", "the words of `cue`"),
    ("duel/matches/match_prompt.rs", "SINCE_TAIL", "the words of `cue`"),
    ("duel/matches/match_referee.rs", "RESOLVE_FOR", "what `after` says of a link settled for its player"),
    ("duel/matches/match_table.rs", "WAIT", "the words a wait is answered with"),
    ("duel/matches/match_table.rs", "by", "who made a move, stamped by `tool` and `engine`"),
    ("duel/matches/match_table.rs", "for_position", "the guide's part a brief carries"),
    ("duel/matches/match_table.rs", "brief", "what every cue of a match run is told"),
    ("duel/matches/series/series_compare.rs", "versus", "the version each match of a comparison is played with"),
    ("duel/matches/series/series_compare.rs", "owed", "what a comparison stopped part way still plays"),
    ("duel/matches/series/series_compare.rs", "with", "every match a comparison keeps"),
    ("duel/matches/series/series_compare.rs", "pct", "the numbers of `words`"),
    ("duel/matches/series/series_compare.rs", "points", "the numbers of `headline` and `words`"),
    ("duel/opening.rs", "waits_on", "whom the referee cues at the roll"),
    ("duel/record/duel_results.rs", "ROLL", "how first was chosen, which duel-records asks"),
    ("duel/record/duel_results.rs", "CONCEDE", "how a duel ended, which duel-records asks"),
    ("duel/record/duel_results.rs", "DRAW", "how a duel ended, which duel-records asks"),
    ("duel/record/duel_results.rs", "LIMIT", "how a match ended, which match-run asks"),
    ("duel/record/duel_results.rs", "LOUNGE", "the kind `duel_scores::lounge` counts"),
    ("duel/record/duel_results.rs", "clean", "whether Ai's play counts as its own, which duel-records asks"),
    ("duel/record/duel_results.rs", "ai_vs_ai", "which duels are two sessions', in every count of duel-records"),
    ("duel/record/duel_scores.rs", "player", "each seat of `ai_vs_ai`"),
    ("duel/record/duel_scores.rs", "match_words", "a line of `summary`"),
    ("duel/seats.rs", "KNOW_SEAT", "what a match's seat knows, stamped by `by`"),
    ("world/world_stats.rs", "Z95", "the ranges of `duel_scores::words`"),
    ("duel/ai/brief.rs", "priority", "a line of `describe`, at every table"),
    ("duel/ai/brief.rs", "facts", "a card's in `describe`, at its first mention"),
    ("duel/ai/duel_triggers.rs", "fires", "`hits` asks it of every watch and happening"),
    ("duel/ai/duel_triggers.rs", "ENTRIES", "`known` says every key, in order"),
    ("ai/report/session_report.rs", "TAUGHT", "every mode has its words, which session-report asks"),
    ("ai/report/session_report.rs", "STUDIED", "every mode has its words, which session-report asks"),
    ("ai/report/session_report.rs", "PRINCIPLES", "every mode has its words, which session-report asks"),
    ("ai/report/book/book_flow/blocks_of_play.rs", "block", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/blocks_of_play.rs", "step_words", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/blocks_of_play.rs", "new_after", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "CHUNK", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "GLOSSARY", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "MAX_COPIES", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "SMALL_WORLD_ROUTES", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "LOOKUP_ROWS", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "KEY_SPAN", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "ORDER", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "beside", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "pen", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "matchup_art", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/mod.rs", "opener_abstract", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/textbook.rs", "lookup_table", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/textbook.rs", "frame", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_flow/textbook.rs", "frame_id", "a guide laid out, which guide-flow asks"),
    ("ai/report/book/book_grid.rs", "LINE", "every grid laid on, which guide-flow asks"),
    ("ai/report/book/book_grid.rs", "MARGIN_FROM", "every grid laid on, which guide-flow asks"),
    ("ai/report/book/book_grid.rs", "BIG_TRACKING", "every grid laid on, which guide-flow asks"),
    ("ai/report/book/book_html.rs", "DESK_FROM", "the page written, which guide-export asks"),
    ("ai/report/book/book_html.rs", "RAIL_FROM", "the page written, which guide-export asks"),
    ("ai/report/book/book_html.rs", "WIDE_FROM", "the page written, which guide-export asks"),
    ("ai/report/book/book_html.rs", "CONTENTS", "the page written, which guide-export asks"),
    ("ai/report/book/book_html.rs", "DESK_ID", "the page written, which guide-export asks"),
    ("ai/report/book/book_html.rs", "WIDE_ID", "the page written, which guide-export asks"),
    ("ai/report/book/book_marks.rs", "THUMB_W", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "THUMB_H", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "STACK_W", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "STACK_H", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "SYMBOL", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "GAP", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "BAND_TOP", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "BAND_BOTTOM", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "width", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "tall", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "top", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "draw", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "thumb", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "deeper", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_marks.rs", "lines", "words set with their marks, which guide-ink asks"),
    ("ai/report/book/book_math.rs", "draw", "a formula set, which guide-drawings asks"),
    ("ai/report/book/book_pdf.rs", "GRID", "the PDF written, which guide-export asks"),
    ("ai/report/book/book_slides.rs", "GRID", "the slides written, which guide-export asks"),
    ("ai/report/book/book_slides.rs", "WORDS", "the slides written, which guide-export asks"),
    ("ai/report/book/book_slides.rs", "STRIP", "the slides written, which guide-export asks"),
    ("ai/report/book/book_visuals.rs", "CANNONS", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/book_visuals.rs", "XYZ", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/book_visuals.rs", "FUSION", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/book_visuals.rs", "THEIRS", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/book_visuals.rs", "targets", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/book_visuals.rs", "paid", "the visual drawn, which guide-drawings asks"),
    ("ai/report/book/guide_card_art.rs", "new", "the guide to read, which guide-reading asks"),
    ("ai/report/book/guide_card_art.rs", "mention", "the guide to read, which guide-reading asks"),
    ("ai/report/book/guide_card_art.rs", "tile", "the guide to read, which guide-reading asks"),
    ("ai/report/book/guide_card_art.rs", "set_mark", "the guide to read, which guide-reading asks"),
    ("ai/report/book/guide_card_art.rs", "strip", "the guide to read, which guide-reading asks"),
    ("ai/report/book/guide_card_links.rs", "catalog", "the page written, which guide-export asks"),
    ("ai/report/book/guide_methodology_html.rs", "link", "the page written, which guide-export asks"),
    ("ai/report/book/ink.rs", "normal", "every picture recorded, which guide-ink asks"),
    ("ai/report/book/ink.rs", "open", "every picture recorded, which guide-ink asks"),
    ("ai/report/book/pdf_ink.rs", "NO_PICTURES", "the PDF written, which guide-export asks"),
    ("ai/report/book/pdf_ink.rs", "new", "the PDF written, which guide-export asks"),
    ("ai/report/book/pen.rs", "CARD", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "INK", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "PAPER", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "face", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "baseline", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "tracking", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "lead_of", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "height_of", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/pen.rs", "wrap_with", "words set by a pen, which guide-ink asks"),
    ("ai/report/book/svg_ink.rs", "FAMILY", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "FALLBACK", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "weight", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "esc", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "attr", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "html", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "new", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "fell_back", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "indexed", "the page written, which guide-export asks"),
    ("ai/report/book/svg_ink.rs", "svg", "the page written, which guide-export asks"),
    (
        "kotlin.rs",
        "trim_indent",
        "prompt_builder::system writes the app's pages through it, a name of several lines included",
    ),
    (
        "layout/art_crop.rs",
        "to_view",
        "art_crop::corner_at puts every corner in the view through it, and the runner asks that of points beside each",
    ),
    (
        "ai/providers/providers.rs",
        "CLAUDE_CODE",
        "ALL holds it, and the runner reads every provider through providers::ALL",
    ),
    ("ai/providers/providers.rs", "CODEX", "ALL holds it, and the runner reads every provider through providers::ALL"),
    (
        "ai/providers/providers.rs",
        "ANTHROPIC",
        "ALL holds it, and the runner reads every provider through providers::ALL",
    ),
    ("ai/providers/providers.rs", "OPENAI", "ALL holds it, and the runner reads every provider through providers::ALL"),
    ("ai/providers/providers.rs", "GEMINI", "ALL holds it, and the runner reads every provider through providers::ALL"),
    (
        "ai/providers/providers.rs",
        "OPENROUTER",
        "ALL holds it, and the runner reads every provider through providers::ALL",
    ),
    (
        "ai/providers/providers.rs",
        "COMPATIBLE",
        "ALL holds it, and the runner reads every provider through providers::ALL",
    ),
    ("ai/providers/providers.rs", "OLLAMA", "ALL holds it, and the runner reads every provider through providers::ALL"),
    (
        "ai/providers/providers.rs",
        "LMSTUDIO",
        "ALL holds it, and the runner reads every provider through providers::ALL",
    ),
    ("ai/providers/providers.rs", "CUSTOM", "ALL holds it, and the runner reads every provider through providers::ALL"),
    (
        "ai/text/chat_chart.rs",
        "MAX_LABELS",
        "chat_chart::parse refuses past it, and the runner asks a chart one label over",
    ),
    (
        "ai/text/chat_chart.rs",
        "MAX_SERIES",
        "chat_chart::parse refuses past it, and the runner asks a chart one series over",
    ),
    (
        "ai/text/chat_markdown.rs",
        "blocks",
        "chat_markdown::parse is blocks with no marks, and MarkdownMemo::read asks it with marks",
    ),
    (
        "cards/banlists.rs",
        "new",
        "read makes every list it reads with LimitationList::new, and BanlistHistory::new makes each history the runner asks",
    ),
    ("cards/region_check.rs", "new", "RegionDoc::names makes its names through RegionNames::new"),
    ("kotlinx.rs", "object", "kotlinx_class! reads every class's object through it"),
    ("kotlinx.rs", "unknown", "kotlinx_class! answers every key a class does not have through it"),
    ("kotlinx.rs", "enum_index", "kotlinx_enum! reads every enum through it"),
    ("kotlinx.rs", "enum_coercible", "kotlinx_enum! says which names coerceInputValues coerces through it"),
    ("kotlinx.rs", "ENTRIES", "kotlinx_enum! declares it on each enum and reads every value through it"),
    ("kotlinx.rs", "NAMES", "kotlinx_enum! declares it on each enum and matches every name against it"),
    ("kotlinx.rs", "from_tree", "guide_book, present_codec and present_writer read what is already a tree through it"),
    ("json.rs", "parse_stream_quoted", "kotlinx::decode reads every document that is not lenient through it"),
    ("json.rs", "write_pretty", "kotlinx::encode writes every pretty document through it"),
    ("model/card.rs", "value_of", "card_mapper::to_domain reads a row's attribute and both statuses through it"),
    ("data/card_mapper.rs", "to_row", "cards::replace_all writes every card's row of the pool through it"),
    ("store/cards.rs", "replace_all_reporting", "cards::replace_all writes every pool the lanes keep through it"),
    (
        "store/pool.rs",
        "sync",
        "CardRepository.sync asks the network, so no lane can call Kotlin's: neue-store's tests run its steps against a made-up source, and what it decides by is PoolFreshness and PoolProgress, which pool-sync holds",
    ),
    (
        "store/pool.rs",
        "check",
        "CardRepository.check asks the network, so no lane can call Kotlin's: neue-store's tests run every answer against a made-up source, and it decides by PoolFreshness.isCurrent, which pool-sync holds",
    ),
    ("stored/documents.rs", "default_preferences", "neue_ui answers settings that do not read with it"),
    (
        "store/prefs.rs",
        "get",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "upsert",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "keys",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "neue_ui",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "save_neue_ui",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "webs",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "save_webs",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "prep",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "save_prep",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "pool_record",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "save_pool_record",
        "cargo xtask exchange writes or reads every settings row through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "classic_ui",
        "cargo xtask exchange reads Neue's two classic choices through it, held to Kotlin's reading",
    ),
    (
        "store/prefs.rs",
        "save_classic_choices",
        "cargo xtask exchange writes Neue's two classic choices through it, read back by Kotlin",
    ),
    ("backup/mod.rs", "EXTENSION", "file_name ends every backup's name with it"),
    ("backup/mod.rs", "MANIFEST", "neue-store's backup reads a backup by it and writes it last"),
    ("backup/mod.rs", "NEUE_UI", "neue-store's backup restores and writes Neue's settings by it"),
    ("backup/mod.rs", "CLASSIC_UI", "neue-store's backup restores and writes the classic settings by it"),
    ("backup/mod.rs", "WEBS", "neue-store's backup restores and writes the webs by it"),
    ("backup/mod.rs", "PREP", "neue-store's backup restores and writes Prep by it"),
    ("backup/mod.rs", "CONFIG", "manifest, deck and their texts read and write through it"),
    ("backup/mod.rs", "WEEK", "due waits a week by it"),
    ("backup/paths.rs", "DEVICE_FOLDERS", "safe refuses every one of them"),
    ("backup/paths.rs", "ai_private", "safe refuses Ai's private files through it"),
    ("backup/paths.rs", "brain_synced", "ai_private lets a brain's items and archive through it"),
    ("backup/paths.rs", "swarm_backed_up", "restorable takes a campaign's record through it"),
    ("backup/paths.rs", "take_syncs", "route leaves a take through it"),
    (
        "backup/paths.rs",
        "world_syncs",
        "neue-store's backup writes a world's files through it (BackupCenter.write, pinned)",
    ),
    ("backup/paths.rs", "mapper_syncs", "fx_syncs takes a deck's mapper files through it"),
    (
        "store/backup.rs",
        "read",
        "neue-store's tests restore every backup the Kotlin app made through it, and the copy check reads a copy's",
    ),
    (
        "store/backup.rs",
        "restore",
        "neue-store's tests restore every backup the Kotlin app made through it, held to fixtures/backups",
    ),
    ("store/backup.rs", "write", "neue-store's tests write a backup and restore it into another store through it"),
    (
        "store/backup.rs",
        "kept_on_this_device",
        "restore keeps this device's settings through it (BackupCenter's copy, pinned)",
    ),
    ("store/prefs.rs", "replace_classic_ui", "neue-store's backup restores the classic settings through it"),
    ("store/check.rs", "DATABASE", "check_copy reads the copy's database by it"),
    (
        "store/check.rs",
        "verdict",
        "cargo xtask copy-check prints it on a copy made of Kotlin's exchange database and backups, and the installers' \
         workflow has each built preview print it with --copy-check",
    ),
    ("store/check.rs", "of", "check_copy reads the copy and the store it wrote through it"),
    (
        "store/check.rs",
        "compare",
        "check_copy finds what was lost through it, and its own tests drop a row to see it said",
    ),
    (
        "store/check.rs",
        "check_copy",
        "cargo xtask copy-check runs it on a copy made of Kotlin's exchange database and backups",
    ),
    ("store/decks.rs", "put", "check_copy writes every deck's row as it stands through it"),
    ("store/prefs.rs", "kept_as_it_is", "check_copy keeps what the preview never writes over through it"),
    ("store/schema.rs", "VERSION", "bring_up stamps a database with it, and the opened-new case reads the stamp"),
    ("store/schema.rs", "CREATE", "create makes the schema through it"),
    ("store/schema.rs", "MIGRATIONS", "migrate runs each step through it"),
    ("store/lib.rs", "FILE", "open names the preview's own file by it"),
    (
        "store/lib.rs",
        "open",
        "the preview's door to its own file: file_path behind the wall, then bring_up; held by the store's own tests until the app opens it (R3)",
    ),
    (
        "store/lib.rs",
        "read_copy",
        "cargo xtask exchange reads every database Kotlin wrote through it, held to the fixture",
    ),
    ("model/card.rs", "parse_or_null", "ydk_codec::parse reads every line that is no marker through it"),
    ("ydk/deck_exports.rs", "YDKE_PREFIX", "ydke_encode writes it and ydke_decode reads it"),
    ("kotlin.rs", "contains_ignore_case", "Card's category, Extra Deck and playability are read through it"),
    ("json.rs", "parse_stream", "card_dto::decode reads a card through it"),
    ("json.rs", "decode_long", "decode_int reads through it"),
    ("json.rs", "decode_int", "card_dto::decode reads every whole number through it"),
    ("model/card.rs", "from_api", "card_dto::decode reads the attribute and both bans through it"),
    ("deck/group_sets.rs", "FIRST_ID", "GroupSets' default, which read answers for a deck with no sets, is made of it"),
    ("deck/group_sets.rs", "FIRST_NAME", "is_plain decides by it"),
    ("hand/hand_goal.rs", "DEFAULT_HAND", "deck_groups_codec::read gives it to a goal with no hand"),
    ("json.rs", "string", "deck_groups_codec::write writes every string through it"),
    ("json.rs", "literal", "deck_groups_codec::write writes every number through it"),
    ("json.rs", "content", "deck_groups_codec::read reads every id, name and group through it"),
    ("json.rs", "int_or_null", "deck_groups_codec::read reads every colour, order and hand through it"),
    ("model/card_identity.rs", "copies_of_card", "copies_of counts a card the pool knows through it"),
    ("deck/legality.rs", "word", "release and problem name the region through it"),
    ("web/web_codec.rs", "MAGIC", "is_web reads it and write writes it"),
    ("duel/coach/misplay_drills.rs", "pts", "misplay_drills::verdict says every number through it"),
    ("ai/meta/field_store.rs", "FOLDER", "the folder a day's field is kept in under the name archived_as gives it"),
    ("prep/dates.rs", "iso", "FieldSnapshot::archived_as names the day a field was read by it"),
    ("remote/tournament_decks.rs", "ENTRIES", "field_store reads a list's game by its name among them"),
    ("remote/tournament_decks.rs", "DAY_MS", "FieldSnapshot::archived_as tells the day a field was read by it"),
    ("siding/board_fit.rs", "MAIN_COLUMNS", "board_fit::plain and main lay ten across by it"),
    ("siding/board_fit.rs", "rows_of", "board_fit::fit counts the Extra Deck's rows and the Side Deck's columns by it"),
    ("siding/board_fit.rs", "plain", "board_fit::main lays a deck with its groups off by it"),
    ("siding/side_chooser.rs", "pts", "side_chooser::words says every number through it"),
    ("siding/side_chooser.rs", "readings", "side_chooser::words says each card's numbers through it"),
    ("siding/deck_siding.rs", "node", "deck_siding::write writes the siding through it"),
    ("siding/deck_siding.rs", "out_of", "can_out and stale count through it"),
    ("siding/deck_siding.rs", "in_of", "can_in and stale count through it"),
    ("siding/deck_siding.rs", "remapped", "remap rewrites every link through it"),
    ("siding/deck_siding.rs", "ordinals", "marks places each copy through it"),
    ("ydk/deck_qr.rs", "PREFIX", "write and read put and find a code's start by it"),
    ("ydk/deck_qr.rs", "PART_PREFIX", "write and offer write and read a part's header by it"),
    ("deck/deck_validator.rs", "validate", "DeckRules::validate checks every deck through it"),
    ("deck/genesys_rules.rs", "check", "DeckRules::points and validate count Genesys points through it"),
    ("deck/genesys_rules.rs", "barred_kind", "check and DeckRules::standing find a barred monster through it"),
    ("deck/genesys_rules.rs", "barred_words", "check and DeckRules::validate word a barred monster through it"),
    ("deck/deck_rules.rs", "ban_source", "DeckRules::copy_limit and status_of read the list in force through it"),
    ("deck/deck_rules.rs", "status_word", "DeckRules::standing words a status through it"),
    ("model/deck.rs", "min_size", "deck_validator::validate checks a section's size through it"),
    ("model/deck.rs", "max_size", "deck_validator::validate checks a section's size through it"),
    ("model/card.rs", "ban_status", "deck_validator::copy_limit reads the pool's status through it"),
    ("model/card.rs", "max_copies", "deck_validator::copy_limit turns a status into copies through it"),
    ("kotlin.rs", "is_whitespace_char", "trim, trim_start, trim_end and is_blank decide by it"),
    ("update/app_version.rs", "unknown", "parse answers it for a blank tag, and the lane asks blank tags"),
    ("ydk/base45.rs", "ALPHABET", "encode and decode read it as SYMBOLS, and a wrong port of it is listed"),
    ("input/cursor_target.rs", "of", "triangle_cursor::caption makes every caption of words alone through it"),
    ("layout/grid_drop_resolver.rs", "center_x", "insertion_index finds the gap in a row by it"),
    ("layout/grid_drop_resolver.rs", "center_y", "insertion_index and anchor find every row by it"),
    ("layout/group_bands.rs", "shape", "layout weighs every block against the memory's shape for its group through it"),
    ("layout/group_pieces.rs", "new", "of and empty make their layouts through it"),
    // R4.1, the duel's model and physics: each reached by the duel's lanes through what they ask.
    ("board/board_card.rs", "face_up", "position_for, the sight and the battle read every card's face through it"),
    ("duel/action.rs", "PING_LOOK", "a Ping's default is it, which duel-codec writes and reads"),
    ("duel/action.rs", "social", "rules::apply and DuelBattle::pending decide through it"),
    ("duel/ai/brief.rs", "FULL", "viewer answers it as everything, which Provenance::seal and DuelFork::source read"),
    ("duel/ai/brief.rs", "OPPONENT", "viewer answers it as the other seat, which DuelFork::source reads"),
    ("duel/ai/brief.rs", "viewer", "Provenance::seal and DuelFork::source read a knowledge's seat through it"),
    ("duel/battle.rs", "HOW", "DuelBattle::actions writes each destroyed monster's move with it"),
    ("duel/battle.rs", "atk", "outcome reads an attacker's and a target's ATK through it"),
    ("duel/battle.rs", "def", "outcome reads a target's DEF through it"),
    ("duel/battle.rs", "outcome", "DuelBattle::pending and owed weigh the standing attack through it"),
    ("duel/folds.rs", "EVERY", "sync and state_at keep a table every EVERY entries"),
    ("duel/fork.rs", "UNKNOWN", "DuelFork::table writes every card the seat could not see as it"),
    ("duel/log.rs", "VERSION", "DuelGame::record and the record's default write it"),
    ("duel/log.rs", "fold", "DuelSetup::fold_dealt and DuelGame::redo fold through it"),
    ("duel/log.rs", "is_talk", "can_undo_move, undo_move and TurnStart::after_opening read it"),
    ("duel/mod.rs", "INDEX", "DuelState::seat and at answer a seat the table has not with it"),
    ("duel/mod.rs", "NO_SUCH_ELEMENT", "the rules answer a card the table does not hold with it"),
    ("duel/mod.rs", "STACK", "DuelView::of answers a card that is its own material with it"),
    ("duel/opening.rs", "decided", "before_turn_one and the opening roll read it"),
    ("duel/provenance.rs", "by_ai", "seal decides through it whether a move carries a fingerprint"),
    ("duel/provenance.rs", "seal", "DuelGame::act seals every entry it writes through it"),
    ("duel/reach.rs", "TAKE", "refusal answers a hidden card taken with it"),
    ("duel/reach.rs", "FLIP", "refusal answers a hidden card turned up with it"),
    ("duel/reach.rs", "TARGET", "refusal answers a hand or Deck targeted with it"),
    ("duel/reach.rs", "REVEAL", "refusal answers another seat's card revealed with it"),
    ("duel/reach.rs", "ACTIVATE", "refusal answers a hidden card chained with it"),
    ("duel/rules.rs", "MAIN_TO_EXTRA", "rules::apply refuses a Main Deck card face-down to the Extra Deck with it"),
    ("duel/seats.rs", "KNOW_ALL", "DuelSeats::plays_both reads both hands face-up as it"),
    ("duel/state.rs", "ZONES", "a seat's zones are made of it"),
    ("duel/state.rs", "START_LP", "a seat's and a header's life points begin at it"),
    ("duel/state.rs", "SEAT_UIDS", "DuelSetup::initial and DuelFork::table number each seat's cards from it"),
    ("duel/state.rs", "TOKEN_UIDS", "a table's first token uid is it"),
    ("duel/state.rs", "UNTIL_TURN", "a lock lasts it unless it says otherwise"),
    ("duel/state.rs", "UNTIL_CHAIN", "a chain's end lifts the locks that last it"),
    ("duel/state.rs", "UNTIL_DUEL", "End Turn keeps the locks that last it"),
    ("duel/state.rs", "face_up", "an attack, the sight and the battle read a card's face through it"),
    ("duel/state.rs", "defense", "an attack and the battle read a monster's position through it"),
    ("duel/tally.rs", "summons", "Tally::words counts each seat's Summons through it"),
    ("duel/action.rs", "TOP", "the steps put a card on top of a Deck with it, which fx-moves plays"),
    ("duel/action.rs", "BOTTOM", "the steps put a card at the bottom of a Deck with it, which fx-moves plays"),
    (
        "duel/effects/card_script.rs",
        "TARGETS",
        "the fold and the steps bind a link's targets under it, which fx-state and fx-moves hold",
    ),
    ("ai/playbook/line_check.rs", "of", "a line read against a deck, which both runs begin with"),
    ("ai/playbook/line_check.rs", "outside", "both runs say by it what the deck does not hold"),
    ("ai/playbook/line_check.rs", "inert", "both runs say by it whose effect nobody wrote"),
    ("duel/effects/goldfish/deck.rs", "toward", "a run reduces its hands toward its target"),
    ("duel/effects/goldfish/goldfish.rs", "hands_per_second", "browse::progress_words says it"),
    ("duel/effects/goldfish/goldfish.rs", "hand", "a replay searches its hand by it"),
    ("duel/effects/goldfish/goldfish_plan.rs", "needs_inert", "a run with a combo asks it what the combo needs"),
    ("duel/effects/goldfish/goldfish_search.rs", "new", "a run searches every hand by it"),
    ("duel/effects/goldfish/target_draft.rs", "EXTRA_FRAMES", "NeedKind::filter reads it"),
    ("duel/effects/goldfish/target_draft.rs", "need", "TargetDraft::of reads a condition by it"),
    ("duel/effects/goldfish/target_draft.rs", "need_words", "TargetDraft::suggested_name says a need by it"),
    ("duel/effects/goldfish/words.rs", "headline", "words::all says it"),
    ("duel/effects/goldfish/words.rs", "lines", "words::all says it"),
    ("duel/effects/goldfish/words.rs", "trust", "words::all says it"),
    ("duel/effects/goldfish/words.rs", "not_computable", "words::all says it"),
    ("duel/effects/goldfish/words.rs", "skeleton", "a replay names its line by it"),
    ("duel/effects/goldfish/goldfish_browse.rs", "count", "browse::title counts by it"),
    ("duel/effects/goldfish/goldfish_browse.rs", "end_words", "browse::title says an end by it"),
    ("duel/effects/fx_samples.rs", "VELL", "fx_samples::cards makes the card by it"),
    ("duel/effects/fx_samples.rs", "ORU", "fx_samples::cards makes the card by it"),
    ("duel/effects/fx_samples.rs", "ECHO", "fx_samples::cards makes the card by it"),
    ("duel/effects/fx_samples.rs", "COLOSSUS", "fx_samples::cards makes the card by it"),
    ("duel/effects/fx_samples.rs", "facts", "fx_samples::written reads the cards by it"),
    ("duel/effects/card_script.rs", "MOST", "the steps clamp a pick's count to it"),
    (
        "duel/effects/card_script.rs",
        "of_ref",
        "fx_ref's scripts pick a bound card through it, which fx-book's reference case holds",
    ),
    ("duel/effects/card_script.rs", "least", "the procedures read a material count's least through it"),
    ("duel/effects/card_script.rs", "most", "the procedures read a material count's most through it"),
    ("duel/effects/card_script.rs", "refunds", "fx_rules::use_ notes whether a use is given back through it"),
    (
        "duel/effects/card_script.rs",
        "hand_and_monsters",
        "a fusion's and a ritual's default places, which fx-codec reads and writes",
    ),
    ("duel/effects/card_script.rs", "DECLARED", "a declaration's default name, which fx-codec reads and writes"),
    (
        "duel/effects/card_script.rs",
        "batch",
        "the chain tags each batch of its entries through it, which fx-state folds",
    ),
    ("duel/effects/fx_chain.rs", "MOST_LINKS", "fx_chain::refusal refuses a link past it"),
    ("duel/effects/fx_chain.rs", "MOST_TRIGGERS", "the gathering stops at it"),
    ("duel/effects/fx_chain.rs", "NEGATED", "fx_chain::refusal answers a negated card's effect with it"),
    ("duel/effects/fx_chain.rs", "moves", "fx_engine::moves lists the chain's moves through it"),
    ("duel/effects/fx_chain.rs", "activations", "fx_chain::moves lists each effect that may be activated through it"),
    ("duel/effects/fx_chain.rs", "refusal", "fx_engine::refusal answers an effect through it"),
    ("duel/effects/fx_chain.rs", "play", "fx_engine::play plays an activation, a pass and a resolution through it"),
    ("duel/effects/fx_chain.rs", "gather", "fx_fold::read gathers the triggers each batch raises through it"),
    (
        "duel/effects/fx_codec.rs",
        "RAW",
        "a lenient family keeps a step that is no object under it, which fx-codec reads",
    ),
    ("duel/effects/fx_codec.rs", "MAX_BYTES", "FxCodec::read refuses a text past it, which fx-codec's long names ask"),
    (
        "duel/effects/fx_facts.rs",
        "new",
        "FxCard::new makes every card's facts and FxFacts::new every lookup: none, of_cards and catalog",
    ),
    ("duel/effects/fx_fold.rs", "HOW_RESOLVE", "the fold reads a card leaving the chain by it"),
    ("duel/effects/fx_fold.rs", "HOW_DESTROY", "the fold reads a card destroyed by it"),
    ("duel/effects/fx_fold.rs", "HOW_DISCARD", "the steps discard with it and the fold reads a discard by it"),
    ("duel/effects/fx_fold.rs", "HOW_DETACH", "the steps detach with it and the fold reads a detached material by it"),
    ("duel/effects/fx_fold.rs", "step", "fx_fold::fold folds entry by entry through it"),
    ("duel/effects/fx_procs.rs", "MOST", "fx_procs::options keeps at most it of a procedure's sets"),
    ("duel/effects/fx_procs.rs", "MOST_TRIED", "each search for sets of materials gives up after it"),
    ("duel/effects/fx_procs.rs", "HOW_SUMMON", "a procedure's Summon is written with it, which fx-moves plays"),
    ("duel/effects/fx_procs.rs", "HOW_MATERIAL", "a procedure's materials move with it, which fx-moves plays"),
    ("duel/effects/fx_ref.rs", "scripts", "fx_ref::book and script_of hold the reference scripts through it"),
    (
        "duel/effects/fx_ref.rs",
        "all_scripts",
        "fx_ref::book, book_with and script_of read every reference script through it",
    ),
    (
        "duel/effects/fx_rules.rs",
        "NOT_TURN",
        "the rules refuse a seat out of turn with it, which fx-rules and fx-moves compare",
    ),
    (
        "duel/effects/fx_rules.rs",
        "NOT_MAIN",
        "the rules refuse a move outside a Main Phase with it, which fx-rules compares",
    ),
    (
        "duel/effects/fx_rules.rs",
        "NOT_OPEN",
        "the rules refuse a move while a chain is open with it, which fx-rules compares",
    ),
    ("duel/effects/fx_rules.rs", "USED", "the rules refuse a second Normal Summon with it, which fx-rules compares"),
    (
        "duel/effects/fx_rules.rs",
        "NOT_MAIN_DECK_MONSTER",
        "the rules refuse a Normal Summon of no Main Deck monster with it",
    ),
    ("duel/effects/fx_rules.rs", "CANNOT_NORMAL", "the rules refuse a monster that cannot be Normal Summoned with it"),
    ("duel/effects/fx_rules.rs", "RITUAL_NORMAL", "the rules refuse a Ritual Monster Normal Summoned with it"),
    ("duel/effects/fx_rules.rs", "SET_TURN", "the rules refuse a Trap activated the turn it was Set with it"),
    (
        "duel/effects/fx_rules.rs",
        "QUICK_PLAY_HAND",
        "the rules refuse a Quick-Play Spell from the hand on the other turn with it",
    ),
    ("duel/effects/fx_rules.rs", "NO_SPELL_ZONE", "the rules refuse a Spell with no zone to go to with it"),
    ("duel/effects/fx_rules.rs", "NO_BATTLE_FIRST", "the rules refuse the first turn's Battle Phase with it"),
    ("duel/effects/fx_rules.rs", "OPT_USED", "the rules refuse a once-a-turn effect used with it"),
    ("duel/effects/fx_rules.rs", "OPD_USED", "the rules refuse a once-a-duel effect used with it"),
    ("duel/effects/fx_rules.rs", "OPT_UNREAD", "the rules refuse a limit written in a newer build's words with it"),
    (
        "duel/effects/fx_rules.rs",
        "ONCE_SPECIAL",
        "the rules refuse a second Special Summon of a once-a-turn card with it",
    ),
    ("duel/effects/fx_rules.rs", "OWN", "normal_summon_refusal's owner check, which fx-rules compares"),
    ("duel/effects/fx_rules.rs", "use_", "the fold and the Summons note a use through it, which fx-state holds"),
    ("duel/effects/fx_scribe.rs", "MOST_ACTIONS", "the scribe stops a move past it"),
    ("duel/effects/fx_state.rs", "move_card", "the fold moves a card's life through it, which fx-state holds"),
    ("duel/effects/fx_state.rs", "MOST_LEVEL", "FxTable::level and the steps clamp a Level to it"),
    ("duel/effects/fx_state.rs", "with_fx", "the fold and the Summons judge a use on the state so far through it"),
    ("duel/effects/fx_steps.rs", "MOST_DEPTH", "the steps refuse an effect nested past it, and fx_walk reads it"),
    (
        "duel/effects/fx_steps.rs",
        "NOT_OFFERED",
        "a card a choice holds but may not take is said with it, which fx-moves notes",
    ),
    ("duel/effects/fx_steps.rs", "THIS_CARD", "the card a choice is made for is said with it, which fx-moves notes"),
    ("duel/effects/fx_steps.rs", "TYPES", "a Type is declared from it, which fx-moves notes"),
    ("duel/effects/fx_steps.rs", "scope", "the steps and the chain judge an act's filters through it"),
    ("duel/effects/fx_steps.rs", "run", "fx_summons::play pays a procedure's cost through it"),
    (
        "duel/effects/fx_summons.rs",
        "HOW_NORMAL",
        "a Normal Summon is written with it, which fx-moves plays and fx-state folds",
    ),
    (
        "duel/effects/fx_summons.rs",
        "HOW_SET",
        "a monster Set is written with it, which fx-moves plays and fx-state folds",
    ),
    (
        "duel/effects/fx_summons.rs",
        "HOW_TRIBUTE",
        "a Tribute is written with it, which fx-moves plays and fx-state folds",
    ),
    ("duel/effects/fx_summons.rs", "known", "fx_summons::moves and play offer only a card the engine knows through it"),
    ("duel/effects/fx_summons.rs", "moves", "fx_engine::moves lists the Summons through it"),
    ("duel/effects/fx_summons.rs", "play", "fx_engine::play plays a Summon, a Set and a procedure through it"),
    ("duel/effects/fx_walk.rs", "unread_filter", "fx_walk::unread_effect walks every filter through it"),
    ("duel/effects/fx_walk.rs", "unread_num", "fx_walk::unread_effect walks every number through it"),
    ("duel/effects/fx_walk.rs", "unread_cond", "fx_walk::unread_effect walks every condition through it"),
    ("duel/effects/fx_walk.rs", "unread_pick", "fx_walk::unread_effect walks every pick through it"),
    ("duel/effects/fx_walk.rs", "unread_op", "fx_walk::unread_effect walks every step through it"),
    ("duel/turn_start.rs", "next_for", "TurnStart::next answers through it"),
    ("duel/verbs.rs", "NEVER_SHOWN", "name_of names a card a converted replay never showed with it"),
    ("duel/verbs.rs", "name_of", "DuelTally::of and DuelBattle::words name cards through it"),
    // R4.3, the duel's search: each reached through what its lanes ask.
    (
        "duel/effects/goldfish/end_board.rs",
        "answers",
        "end_board::groups and board_read::of's hand traps judge an effect through it",
    ),
    ("duel/effects/goldfish/kit.rs", "inert", "inert_uid asks every card through it"),
    ("duel/effects/goldfish/table_key.rs", "filter_text", "build and key write a grant's filter through it"),
    ("duel/effects/goldfish/table_key.rs", "restriction_text", "build and key write a restriction through it"),
    ("duel/effects/goldfish/table_key.rs", "MOST", "Options::of cuts every decision's answers at it"),
    ("duel/mapper/map_search.rs", "SET_CHOICES", "map_moves::set_choices cuts its ways at it"),
    ("ai/meta/field_profile.rs", "at_least", "field_hold::opens reads the chance of opening a set's copies through it"),
    (
        "duel/effects/goldfish/deck.rs",
        "reduce",
        "version_compare::run keys every hand it maps and stresses by the reduced hand, and mapper::run an unordered deck's",
    ),
    (
        "duel/effects/goldfish/goldfish_search.rs",
        "used_by",
        "MapSearch::map names the effects each step of a kept line used through it",
    ),
    (
        "duel/effects/goldfish/hands.rs",
        "hand_seed",
        "hands::order riffles deal 1's deck by it, and mapper::run seeds an ordered deck's hands with it",
    ),
    ("duel/effects/goldfish/hands.rs", "order", "hands::hand deals from it"),
    ("duel/effects/goldfish/hands.rs", "keyed", "hands::order orders deal 2's deck by it"),
    ("duel/effects/goldfish/hands.rs", "size", "hands::hand takes the opening hand's size from it"),
    (
        "duel/mapper/board_query.rs",
        "dominates",
        "pareto::front, the library's fold and EliteArchive::offer compare boards through it",
    ),
    (
        "duel/mapper/board_read.rs",
        "key",
        "BoardLibrary::rekeyed keys every board again through it, which mapper-library's merges ask",
    ),
    (
        "duel/mapper/board_read.rs",
        "untested",
        "BoardLibrary::rebased, mapper::run and version_compare::run read a board without its stress results through it",
    ),
    ("duel/mapper/compare/paired.rs", "newcombe", "Paired::interval is it"),
    ("duel/mapper/compare/paired.rs", "mcnemar", "Paired::p_value is it"),
    ("duel/mapper/compare/ratio_search.rs", "change", "ratio_search::run makes every swap's variant through it"),
    (
        "duel/mapper/compare/ratio_search.rs",
        "swap_words",
        "ratio_search::refused_words and words name a swap through it",
    ),
    ("duel/mapper/compare/ratio_search.rs", "call_words", "ratio_search::words says each call through it"),
    (
        "duel/mapper/compare/version_compare.rs",
        "diff",
        "version_compare::check reads the cards two versions differ by through it",
    ),
    (
        "duel/mapper/compare/version_compare.rs",
        "stressed",
        "version_compare::run finds a stress test it has run through it",
    ),
    (
        "duel/mapper/compare/version_compare.rs",
        "put_stressed",
        "version_compare::run keeps every stress test it runs through it",
    ),
    ("duel/mapper/compare/version_compare.rs", "deck_key", "version_compare::run keys a version's maps by it"),
    (
        "duel/mapper/compare/version_compare.rs",
        "hand_key",
        "version_compare::run keys each hand's map and stress test by it",
    ),
    ("duel/mapper/elite_archive.rs", "bin", "EliteArchive::of and offer place every board in its cell through it"),
    ("duel/mapper/elite_archive.rs", "new", "EliteArchive::of starts every archive through it"),
    (
        "duel/mapper/map_deal.rs",
        "dealt",
        "MapDeal::order and table and version_compare::run read the cards dealt through it",
    ),
    ("duel/mapper/map_deal.rs", "table_of", "MapDeal::table and StressDeal::table make their engine tables through it"),
    ("duel/mapper/map_line.rs", "mv", "StressSearch::through replays every step of a line through it"),
    (
        "duel/mapper/map_line.rs",
        "starter",
        "mapper_words::line and mapper_lines::draft read a line's starting cards through it",
    ),
    ("duel/mapper/map_line.rs", "list_text", "MapLine::text writes its lists through it, as Kotlin's List does"),
    ("duel/mapper/map_work.rs", "order_free", "MapPlan::new decides by it whether the deck's order matters"),
    ("duel/mapper/map_work.rs", "zones_matter", "MapPlan::new decides by it whether the zones matter"),
    (
        "duel/mapper/map_work.rs",
        "here",
        "mapper::run, starter_table::run and version_compare::run map their deals through it",
    ),
    ("duel/mapper/map_work.rs", "each", "version_compare::run runs its stress tests through it"),
    ("duel/mapper/mapper_words.rs", "head", "mapper_report and stress_run::report name a head through it"),
    (
        "duel/mapper/mapper_words.rs",
        "through",
        "mapper_words::head and traits, and mapper_view::label, name a stress set through it",
    ),
    (
        "duel/mapper/mapper_words.rs",
        "traits",
        "mapper_report::library, board and starters and mapper_lines::draft say a board's measures through it",
    ),
    (
        "duel/mapper/mapper_words.rs",
        "cards",
        "mapper_report::library and board and mapper_lines::draft say a board's cards through it",
    ),
    ("duel/mapper/mapper_words.rs", "share", "mapper_report::library and board say a share through it"),
    (
        "duel/mapper/mapper_words.rs",
        "step",
        "turn_line::words, mapper_lines::draft and stress_run's words say each move through it",
    ),
    ("duel/mapper/mapper_words.rs", "line", "mapper_report::library and board say a line through it"),
    ("duel/mapper/starter_table.rs", "odds", "starter_table::run weighs every row by it"),
    ("duel/mapper/stress/stress_run.rs", "missing", "stress_run::run refuses a set with an unwritten card through it"),
    (
        "duel/mapper/train/train_gate.rs",
        "wilson",
        "Paired's intervals and words::interval read a share's range through it",
    ),
    ("duel/search/turn_line.rs", "words", "puzzle_solve::answer writes a solved line through it"),
    ("duel/search/turn_solve.rs", "refusal", "map_puzzle::refusal and puzzle_solve::solve ask it"),
    ("duel/search/turn_solve.rs", "fork", "puzzle_solve::position and solve make the solver's table through it"),
    ("duel/search/turn_solve.rs", "solve", "puzzle_solve::solve searches the turn through it"),
    (
        "kotlin/java_hash_map.rs",
        "with_capacity",
        "HandCounter::probability keeps each card's states in it, sized as Kotlin's",
    ),
    ("kotlin.rs", "round_to_long", "words::pct and mapper_report's tenths round through it"),
    ("world/hand_math.rs", "of", "starter_odds::probability counts a deck's cards through it"),
    ("world/hand_math.rs", "probability", "starter_odds::probability is it"),
    ("world/hand_math.rs", "meets", "HandCounter::probability asks every hand's counts through it"),
    ("duel/search/battle_plan.rs", "MOST_POSITIONS", "TurnSearch plans every Battle Phase within it"),
    ("duel/search/battle_plan.rs", "best_on", "battle_plan::best and TurnSearch plan through it"),
    ("duel/search/battle_plan.rs", "attacks", "attacks_now and every plan list attacks through it"),
    ("duel/search/carry.rs", "of", "the search player carries a world's choices through it, which search-ladder holds"),
    ("duel/search/carry.rs", "none", "the search player makes a move with no world's choices through it"),
    ("duel/search/carry.rs", "rewind", "the search player's choices rewind through it"),
    (
        "duel/search/ladder/greedy_player.rs",
        "VERSION",
        "ladder::GREEDY is it, which search-ratings and search-ladder name",
    ),
    ("duel/search/ladder/ladder.rs", "COUNT", "ladder::seeds and every pair read it"),
    ("duel/search/ladder/ladder.rs", "fast", "LadderRoster names each version's player through it"),
    ("duel/search/ladder/ladder.rs", "in_use_version", "LadderRoster::in_use reads it"),
    ("duel/search/ladder/ladder.rs", "candidates", "LadderRoster::questions and pairs read it"),
    ("duel/search/ladder/ladder.rs", "PAIRING", "LadderBook::on keeps the games named by place by it"),
    ("duel/search/ladder/ladder.rs", "on", "ratings::reading and ladder::owed read a book's games through it"),
    ("duel/search/ladder/ladder.rs", "owed", "ratings::reading counts the games owed through it"),
    ("duel/search/ladder/ladder_ratings.rs", "BASE", "ratings::fit anchors every rating at it"),
    ("duel/search/ladder/ladder_ratings.rs", "ALPHA", "ratings::judge's bar is it shared"),
    ("duel/search/ladder/ladder_ratings.rs", "MIN_SEEDS", "ratings::judge and a verdict's words read it"),
    ("duel/search/ladder/ladder_ratings.rs", "judge", "ratings::reading answers each question through it"),
    ("duel/search/play_around.rs", "bait", "play_around::all holds it"),
    ("duel/search/search_player.rs", "MOVES_A_CUE", "the search player's turn stops at it, which search-ladder holds"),
    ("duel/search/search_version.rs", "BUILT_IN", "a version's default source is it, which search-versions writes"),
    ("duel/search/search_version.rs", "TUNED", "search_version::apply writes a tuned version's source as it"),
    ("duel/search/search_version.rs", "COORDINATES", "search_version::steps reads them"),
    ("duel/search/search_version.rs", "UP", "search_version::apply moves a weight up by it"),
    ("duel/search/search_version.rs", "DOWN", "search_version::apply moves a weight down by it"),
    ("duel/search/search_version.rs", "HOLD_STEP", "search_version::apply moves the hold by it"),
    ("duel/search/seen.rs", "fingerprint", "Seen::of seeds the worlds through it"),
    ("duel/search/turn_search.rs", "DEFAULT_BUDGET", "a search's default budget is it"),
    ("duel/search/turn_search.rs", "DEFAULT_DEPTH", "a search's default depth is it, which search-turn asks"),
    ("duel/search/turn_value.rs", "WIN", "TurnValue::of answers a won game with it"),
    ("duel/search/turn_value.rs", "LOSS", "TurnValue::of answers a lost game with it"),
    // R4, Shootout's fit: each reached by its lanes through what they ask.
    ("shootout/model/decks.rs", "new", "Decks::alone and Decks::matchup make every pool's decks through it"),
    (
        "shootout/model/hand.rs",
        "draw",
        "Pool::deal deals every hand through DeckList::draw, and draw_int answers Hand::draw as Kotlin's Int",
    ),
    ("shootout/model/reporter.rs", "contrasts_in", "contrasts reads each stratum's numbers through it"),
    // R6.1a, the core of Ai's harness: each reached by its lanes through what they ask.
    ("ai/calc/calc.rs", "MAX_LENGTH", "eval refuses an expression past it, which ai-calc's 501 units ask"),
    ("ai/calc/calc.rs", "MAX_DEPTH", "every level of nesting is held to it, which ai-calc's 32 parentheses ask"),
    ("ai/calc/calc.rs", "LARGEST", "choose, at_least and at_most refuse a count past it"),
    ("ai/chat.rs", "of_context", "ChatTurn::user puts the page and AiSession::sent the summary through it"),
    ("ai/tool_tiers.rs", "lang", "runs_python reads a path's language through it, which ai-tiers' calls ask"),
    ("ai/trace/run_trace.rs", "feed", "Traced::event feeds every event of a traced run through it"),
    ("ai/trace/run_trace.rs", "served", "feed and Traced::turn_event keep the model said to answer through it"),
    ("ai/trace/run_trace.rs", "retry", "feed counts every retry through it"),
    ("ai/trace/run_trace.rs", "tool_started", "feed opens every call through it"),
    ("ai/trace/run_trace.rs", "done", "feed takes the loop's own total through it"),
    ("ai/wire/open_ai_chat.rs", "messages", "body writes the conversation through it, which ai-wire's bodies ask"),
    (
        "ai/evidence/evidence.rs",
        "by_code",
        "code_off makes an entry Ai's code vouched for stale through it, which ai-evidence asks",
    ),
    ("ai/evidence/evidence.rs", "values_of", "judge reads each source's numbers through it, which ai-evidence asks"),
    (
        "ai/memory/ai_memory.rs",
        "UNBOUNDED",
        "MemoryKind::limit, add and replace read a file with no cap by it, which ai-memory asks",
    ),
    (
        "ai/memory/ai_memory.rs",
        "ENTRY_CEILING",
        "MemoryKind::entry_limit gives it for every file with no cap, which ai-memory asks",
    ),
    ("ai/memory/guide_work.rs", "summary", "rewrite says what it did through it, which ai-memory asks"),
    (
        "ai/memory/memory_query.rs",
        "word_at",
        "matches, search and memory_budget::scores find a word through it, which ai-memory asks",
    ),
    ("ai/brain_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/claude_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/course_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/crew_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/learn_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/schedule_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/seminar_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("ai/usage_tools.rs", "all", "ai_tools::all joins it in Kotlin's order, which ai-catalogue asks tool by tool"),
    ("duel/effects/fx_asks.rs", "VERSION", "go writes no document below it, and FxAsked's default holds it"),
    ("duel/effects/fx_asks.rs", "actual", "spent adds what it says"),
    ("duel/effects/fx_asks.rs", "new", "the meter case makes one"),
    ("duel/effects/fx_asks.rs", "profile_asker", "spent_by counts a crew's asks by it"),
    ("duel/effects/fx_asks.rs", "to_write", "request asks for these"),
    ("duel/effects/fx_check.rs", "filters", "the lints read a script's filters through it"),
    ("duel/effects/fx_check.rs", "pick_of", "picks and the references read each step through it"),
    ("duel/effects/fx_check.rs", "picks", "the shape and the filters read an effect's picks through it"),
    ("duel/effects/fx_check.rs", "summon_filters", "the lints read a procedure's filters through it"),
    ("duel/effects/fx_library.rs", "VERSION", "a review with no version reads as it"),
    ("duel/effects/fx_trust.rs", "VERSION", "marks with no version read as it"),
    ("prep/backtest.rs", "rounds", "score_games calls every round through it"),
    ("prep/decklist_sheet.rs", "pages_for", "Content::pages counts each column through it"),
    ("prep/mod.rs", "pct", "the event's, the rounds' and Shootout's words write their percentages through it"),
    ("prep/opponent_match.rs", "match_game", "fold finds each game's opponent through it"),
    ("prep/practice_plan.rs", "ENTRIES", "steps weighs every kind of game in it"),
    ("prep/practice_plan.rs", "next", "event_odds::read asks what to practise next through it"),
    ("prep/prep_plan.rs", "lines", "content writes the three sections through it"),
    ("prep/test_stats.rs", "NONE", "smooth and the rows of a matrix start from it"),
    ("prep/test_stats.rs", "alike", "expected reads a field with no shares through it"),
    ("prep/test_stats.rs", "from_array", "match_math::field makes each draw's rates through it"),
    ("shootout/bench/deck_bench.rs", "hand", "trial reads every kept hand through it"),
    ("shootout/bench/deck_bench.rs", "judge_of", "trial and observations name each answer's judge through it"),
    ("shootout/bench/deck_bench.rs", "opponent_hand", "trial reads their kept hand through it"),
    ("shootout/bench/shootout_patterns.rs", "cell", "headline and the write-up read a pattern's cell through it"),
    ("shootout/bench/shootout_patterns.rs", "hand_key", "hands_to_classify names each hand through it"),
    ("shootout/bench/shootout_patterns.rs", "keys_with", "keys and keys_of sort every hand through it"),
    ("shootout/bench/shootout_patterns.rs", "pattern", "the results name every row through it"),
    ("shootout/bench/shootout_patterns.rs", "plan_shows", "trials_behind finds a plan's hands through it"),
    ("shootout/bench/shootout_patterns.rs", "read", "ShootoutResults::read takes its patterns and plans from it"),
    ("shootout/bench/shootout_results.rs", "draws", "trials_behind finds the hands that drew a card through it"),
    ("shootout/bench/shootout_results.rs", "holds_both", "trials_behind finds the hands behind a pair through it"),
    ("shootout/bench/shootout_results.rs", "opens", "trials_behind finds the hands that opened a card through it"),
    ("shootout/bench/shootout_results.rs", "read", "ShootoutRun::results is it"),
    ("shootout/bench/shootout_trust.rs", "change", "flagged and the order of what Ai moved read it"),
    ("shootout/select/picker.rs", "chosen", "next asks for the most telling hand through it"),
    ("shootout/select/picker.rs", "plain", "next deals a plain hand through it"),
    ("shootout/select/real_world.rs", "check", "ShootoutResults::read checks the plain hands through it"),
    ("shootout/teach/agreement.rs", "held_out", "JudgedPair::all holds every pair out through it"),
    ("shootout/teach/rubric.rs", "title", "read titles a blank rubric with it"),
    ("shootout/teach/teach_steps.rs", "taught", "tally asks it"),
    ("shootout/teach/trust.rs", "calibration", "trust::read scores Ai's certainty through it"),
    ("shootout/teach/trust.rs", "route", "TrustStudy::solo sends every hand its way through it"),
    ("shootout/teach/trust.rs", "self_agreement", "trust::read reads the repeats through it"),
    ("shootout/versus/versus_results.rs", "read", "VersusRun::results is it"),
    ("world/world_stats.rs", "normal_cdf", "shootout_results::p_value and shootout_trust read it"),
    // R7.3a, the duel's words: each reached through what its lanes ask.
    ("duel/action.rs", "PING_OK", "words::say reads a ping's kind by it"),
    ("duel/action.rs", "PING_NO", "words::say reads a ping's kind by it"),
    ("duel/action.rs", "PING_WAIT", "words::say reads a ping's kind by it"),
    ("duel/mod.rs", "NEGATIVE", "words::say throws it for a draw of fewer than no cards"),
    ("duel/mod.rs", "NUMBER", "lookup::lookup throws it for a card's number past an Int"),
    ("duel/shortcuts.rs", "no", "Shortcuts::used and resolve refuse with it"),
    ("duel/shortcuts.rs", "with_fx", "Shortcuts::at and after hand on the engine's state through it"),
    ("duel/shortcuts.rs", "is_verified", "Shortcuts::options marks each effect through it"),
    ("duel/text/command.rs", "new", "command::parse makes each word of the window's own through it"),
    ("duel/text/command.rs", "problem", "command::parse refuses a line with it"),
    ("duel/text/lookup.rs", "new", "lookup::lookup says why it finds no card through it"),
    ("duel/text/notation.rs", "at", "at_word finds a coordinate's card through it"),
    ("duel/text/shortcut_line.rs", "answers", "ShortcutAsking::run reads what its line answered through it"),
    ("duel/text/shortcut_line.rs", "run", "ShortcutAsking::run plays the Shortcut through it"),
    ("duel/text/spotlight.rs", "seen", "spotlight::sentence names a card through it"),
    ("duel/verbs.rs", "no", "verbs::actions refuses with it"),
    ("duel/verbs.rs", "plain", "selection::actions makes each card's verb through it"),
    ("layout/slot.rs", "center_x", "shortcut_window::beside stands over a hand's card by it"),
    ("ai/playbook/line_check.rs", "note", "check keeps it as the check's note and words says it, both asked"),
    ("ai/proposals/proposals.rs", "SERIES", "KINDS holds it, and the runner writes KINDS"),
    ("ai/proposals/proposals.rs", "GOLDFISH", "KINDS holds it, and the runner writes KINDS"),
    ("ai/proposals/proposals.rs", "SHOOTOUT", "KINDS holds it, and the runner writes KINDS"),
    ("ai/proposals/proposals.rs", "GAMES", "KINDS holds it, and the runner writes KINDS"),
    ("ai/proposals/proposals.rs", "EXACT", "KINDS holds it, and the runner writes KINDS"),
    ("ai/brain/sleep/sleep_ops.rs", "raw", "apply, undo and the words of an op read every id through it"),
    ("ai/feedback/mod.rs", "line", "write writes every tap through it"),
    ("present/edit/editor_edits.rs", "one", "SlidePicks::click picks one slide with neither key held"),
    ("present/edit/present_edits.rs", "fresh", "present_edits::duplicate_slides gives each copy its ids through it"),
    (
        "present/edit/present_edits.rs",
        "fresh_element",
        "present_edits::duplicate_elements gives each copy its ids through it",
    ),
    ("present/placeholders.rs", "table", "placeholders::untouched compares an element's table with it"),
    ("present/placeholders.rs", "chart", "placeholders::untouched compares an element's chart with it"),
    ("present/play/builds.rs", "SHOWN", "builds::state answers it for an element with no builds"),
    ("present/play/builds.rs", "HIDDEN", "builds::state answers it for an entrance that waits"),
    (
        "present/present_codec.rs",
        "element_of",
        "present_codec::decode reads each element of a broken slide by it, and Ai's writer every one",
    ),
    ("present/record/take.rs", "at_start", "take::state_at replays from it"),
    ("present/stage/slide_camera.rs", "fold_slide", "slide_camera::fold folds each slide by it"),
    ("present/stage/webcam_layout.rs", "canvas", "webcam_layout::safe is it inside its margin"),
    ("present/themes.rs", "hex", "slide_color::argb reads a colour that is no token by it"),
    // R6.4b: courses, exams, seminars and the lab.
    ("ai/course/course.rs", "new", "chapters::from_links makes each chapter through it, and Course::found each replay"),
    ("ai/course/course.rs", "with_chapter", "study_queue puts a chapter or a replay back through it as a study goes"),
    ("ai/course/course.rs", "with_replay", "study_queue puts a chapter or a replay back through it as a study goes"),
    ("ai/course/course_export.rs", "body", "course_export::html writes every page through it"),
    ("ai/course/course_export.rs", "esc", "course_export::html writes every page through it"),
    (
        "ai/lab/harness_variant.rs",
        "BASELINE",
        "HarnessVariant's id is it when a file gives none, and problems reads it",
    ),
    ("ai/lab/harness_variant.rs", "REPLACE_SECTION", "OPS holds it, and lab_prompt::apply makes the edit it names"),
    ("ai/lab/harness_variant.rs", "REMOVE_SECTION", "OPS holds it, and lab_prompt::apply makes the edit it names"),
    ("ai/lab/harness_variant.rs", "ADD_SECTION", "OPS holds it, and lab_prompt::apply makes the edit it names"),
    ("ai/lab/harness_variant.rs", "REPLACE_TEXT", "OPS holds it, and lab_prompt::apply makes the edit it names"),
    ("ai/lab/harness_variant.rs", "APPEND", "OPS holds it, and lab_prompt::apply makes the edit it names"),
    ("ai/lab/lab_briefs.rs", "BASELINE", "ALL holds it"),
    ("ai/lab/lab_briefs.rs", "textbook", "lab_briefs::of writes the textbook brief through it"),
    ("ai/lab/lab_desk.rs", "STATUS", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "VARIANTS", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "WRITE_VARIANT", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "TRIALS", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "MAKE", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "START", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "STOP", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "RESULTS", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "JUDGE_NEXT", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "JUDGE", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_desk.rs", "DECIDE", "OPS holds it, and lab_desk::read reads the op it names"),
    ("ai/lab/lab_history.rs", "left_line", "lab_history::steps_left ends a result with it"),
    ("ai/lab/lab_start.rs", "BOOK", "ALL holds it"),
    ("ai/lab/lab_start.rs", "EMPTY", "ALL holds it"),
    ("ai/lab/lab_trial.rs", "is_id", "TrialPlan::problems and lab_desk::read hold an id to it"),
    ("ai/seminar/seminar.rs", "PAGE", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "DECK_OPENED", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "DECK_EDIT", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "CARD_OPENED", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "CARD_SELECTED", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "GROUPS", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "DUEL_NEW", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "OPENING_HAND", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "DUEL_MOVE", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "DUEL_NOTE", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "REPLAY", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "MARK", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "PAUSE", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "RESUME", "KINDS holds it"),
    ("ai/seminar/seminar.rs", "SECTION", "SeminarLog keeps a deck edit's reference under it"),
    ("ai/seminar/seminar.rs", "BEFORE", "SeminarLog keeps a deck edit's reference under it"),
    ("ai/seminar/seminar.rs", "AFTER", "SeminarLog keeps a deck edit's reference under it"),
    ("ai/seminar/seminar.rs", "REPLAY_ID", "SeminarDuelWatch keeps an opened replay's id under it"),
    // R7.10a, sync, Your site and the training: each reached by its lanes through what they ask.
    ("duel/mapper/compare/compare_words.rs", "headline", "all says it first"),
    ("duel/mapper/compare/compare_words.rs", "verdict", "all says it after the headline"),
    ("duel/mapper/compare/compare_words.rs", "changed", "all says it after the verdict"),
    ("duel/mapper/compare/compare_words.rs", "refused", "all answers with it alone where a card is not written"),
    ("duel/mapper/map_search.rs", "MOST_RECORDS", "gate_set maps a held-out hand with it where no record is asked for"),
    (
        "duel/mapper/train/gate_set.rs",
        "held_out",
        "TrainLoop::round leaves the set's hands out through it, which train-loop asks",
    ),
    (
        "duel/mapper/train/gate_set.rs",
        "build",
        "TrainLoop::gate_set finds the held-out hands through it, which train-loop's gate.json holds",
    ),
    ("duel/mapper/train/gate_set.rs", "recall", "GateRun::measure maps every held-out hand through it"),
    ("duel/mapper/train/gate_set.rs", "value_error", "GateRun::measure reads a network's values through it"),
    ("duel/mapper/train/gate_set.rs", "mean_error", "TrainLoop::gate judges the first network against it"),
    ("duel/mapper/train/gate_set.rs", "measure", "TrainLoop::gate measures a network through it"),
    ("duel/mapper/train/gate_set.rs", "regressions", "TrainLoop::gate looks for the boards the person kept through it"),
    ("duel/mapper/train/train_ladder.rs", "new", "TrainLoop::ladder begins an empty one with it"),
    ("duel/mapper/train/train_loop.rs", "parse", "train-loop's exports are read with it, as Exported's"),
    (
        "duel/mapper/train/train_loop.rs",
        "IDLE",
        "the phase a round begins and ends at, which every state train-loop writes holds",
    ),
    (
        "duel/mapper/train/train_loop.rs",
        "MAPPING",
        "the phase of a round being mapped, which every state train-loop writes holds",
    ),
    (
        "duel/mapper/train/train_loop.rs",
        "TRAINING",
        "the phase of a round being trained, which every state train-loop writes holds",
    ),
    (
        "duel/mapper/train/train_loop.rs",
        "EXPORTING",
        "the phase of a network being exported, which every state train-loop writes holds",
    ),
    (
        "duel/mapper/train/train_loop.rs",
        "GATING",
        "the phase of a network at the gate, which every state train-loop writes holds",
    ),
    ("duel/mapper/train/train_loop.rs", "new", "TrainLoop::state begins an empty one with it"),
    ("duel/mapper/train/train_loop.rs", "noted", "TrainLoop::note, tune and round keep their log through it"),
    ("duel/mapper/train/train_loop.rs", "TRAIN_SEED", "round_seed counts on from it, which train-loop's names ask"),
    ("duel/mapper/train/train_loop.rs", "gate_set", "TrainLoop::round and gate take the held-out hands through it"),
    (
        "kotlin.rs",
        "decode_to_string",
        "every merge reads its files through it, which sync-engine asks of bytes that are no text",
    ),
    ("sync/cloud_sign_in.rs", "DRIVE", "sync-cloud asks of it by its bare name"),
    ("sync/guide_history.rs", "includes", "diverge, resume and peers decide by it"),
    ("sync/http.rs", "new", "each store makes every request with it, which sync-cloud holds whole"),
    ("sync/http.rs", "url_parameter", "every query's value is written with it, which sync-cloud's addresses hold"),
    ("sync/http.rs", "path_part", "a server's address is written with it, which sync-cloud's addresses hold"),
    ("sync/http.rs", "form", "a sign-in's body is written with it, which sync-cloud's requests hold"),
    ("sync/http.rs", "url_decode", "code_from and a server's listing are read with it"),
    ("sync/json_merge.rs", "DEPTH", "the engine's settings are merged to it, which sync-engine asks"),
    ("sync/sha256.rs", "digest", "challenge is written from it, which sync-cloud holds to RFC 7636"),
    ("sync/sync.rs", "DEVICES", "every request of sync-engine names a folder by it"),
    ("sync/sync.rs", "BLOBS", "every request of sync-engine names a folder by it"),
    ("sync/sync.rs", "GUIDE_RECOVERY", "the originals sync-engine keeps are named by it"),
    ("sync/sync.rs", "FORMAT", "every manifest sync-engine writes holds it"),
    ("sync/sync.rs", "said", "every refusal's words are made with it"),
    (
        "sync/sync.rs",
        "of",
        "LocalItem.of, a file whose bytes are in hand: neue-core's tests/sync.rs asks it, as the lane's device reads its files late",
    ),
    ("sync/synced_deck.rs", "FOLDER", "path and id_of name a deck by it"),
];

/// A source text's code as tokens: words and single marks. Comments and what is inside a string or a character
/// literal are left out, so a name in a comment or in a JSON key is not a use of it.
fn tokens(source: &str) -> Vec<String> {
    let chars: Vec<char> = source.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let word = |c: char| c.is_ascii_alphanumeric() || c == '_';
    let mut out: Vec<String> = Vec::new();
    let mut i = 0;
    while let Some(c) = at(i) {
        if c == '/' && at(i + 1) == Some('/') {
            while at(i).is_some_and(|c| c != '\n') {
                i += 1;
            }
        } else if c == '/' && at(i + 1) == Some('*') {
            // Block comments nest.
            let mut depth = 0;
            while at(i).is_some() {
                if at(i) == Some('/') && at(i + 1) == Some('*') {
                    depth += 1;
                    i += 2;
                } else if at(i) == Some('*') && at(i + 1) == Some('/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c == 'r' && !i.checked_sub(1).and_then(at).is_some_and(word) && raw_string(&chars, i).is_some() {
            i = raw_string(&chars, i).expect("just found");
            out.push("\"\"".to_string());
        } else if c == '"' {
            i += 1;
            while at(i).is_some_and(|c| c != '"') {
                i += if at(i) == Some('\\') { 2 } else { 1 };
            }
            i += 1;
            out.push("\"\"".to_string());
        } else if c == '\'' {
            // A character literal, or the tick of a lifetime, which is dropped.
            if at(i + 1) == Some('\\') {
                i += 2;
                while at(i).is_some_and(|c| c != '\'') {
                    i += 1;
                }
                i += 1;
            } else if at(i + 2) == Some('\'') {
                i += 3;
            } else {
                i += 1;
            }
        } else if word(c) {
            let start = i;
            while at(i).is_some_and(word) {
                i += 1;
            }
            out.push(chars[start..i].iter().collect());
        } else {
            if !c.is_ascii_whitespace() {
                out.push(c.to_string());
            }
            i += 1;
        }
    }
    out
}

/// Where the raw string that starts at `start` (an `r`) ends, or `None` when no raw string starts there.
fn raw_string(chars: &[char], start: usize) -> Option<usize> {
    let mut i = start + 1;
    let mut hashes = 0;
    while chars.get(i) == Some(&'#') {
        hashes += 1;
        i += 1;
    }
    if chars.get(i) != Some(&'"') {
        return None;
    }
    i += 1;
    loop {
        match chars.get(i) {
            None => return Some(i),
            Some('"') if (1..=hashes).all(|n| chars.get(i + n) == Some(&'#')) => return Some(i + 1 + hashes),
            Some(_) => i += 1,
        }
    }
}

fn is(tokens: &[String], at: usize, words: &[&str]) -> bool {
    words.iter().enumerate().all(|(n, word)| tokens.get(at + n).is_some_and(|t| t == word))
}

/// The tokens without what only a test build holds: each item under `#[cfg(test)]`, wherever it stands.
fn shipped(tokens: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < tokens.len() {
        if is(tokens, i, &["#", "[", "cfg", "(", "test", ")", "]"]) {
            // The item it stands on: up to its `;`, or to the end of its braces.
            i += 7;
            while i < tokens.len() && tokens[i] != ";" && tokens[i] != "{" {
                i += 1;
            }
            let mut depth = 0;
            while i < tokens.len() {
                match tokens[i].as_str() {
                    "{" => depth += 1,
                    "}" => depth -= 1,
                    _ => {}
                }
                i += 1;
                if depth == 0 {
                    break;
                }
            }
        } else {
            out.push(tokens[i].clone());
            i += 1;
        }
    }
    out
}

/// The port's files whose Kotlin is not in `:core`, where the parity exporter cannot call it (R5.3): each with the words
/// its tests name it by. They are asked by the Rust tests that transcribe Kotlin's own ([`OUTSIDE_TESTS`]), under the same
/// law, and the Kotlin lines they were read from are pinned ([`OUTSIDE_PINS`]).
const OUTSIDE: &[(&str, &str)] = &[
    ("companion/cards.rs", "cards"),
    ("companion/session.rs", "session"),
    ("companion/session.rs", "CompanionSession"),
    ("companion/session.rs", "LifeChange"),
    ("companion/session.rs", "Player"),
    ("companion/session.rs", "RoundTimer"),
    ("companion/tilt.rs", "tilt"),
    ("companion/tilt.rs", "CompanionTilt"),
];

/// Where [`OUTSIDE`]'s Kotlin tests are transcribed, from this crate.
const OUTSIDE_TESTS: &str = "../neue-core/tests/companion.rs";

/// Where the Kotlin lines [`OUTSIDE`] was read from are pinned, and that they are pinned by name.
const OUTSIDE_PINS: &str = "tests/companion_pins.rs";

/// A public function or constant, and whether it is called on a value (`.name(`) and not by a path.
#[derive(Debug, PartialEq, Eq)]
struct Offered {
    name: String,
    method: bool,
}

/// What shipped tokens offer the rest of the program: `pub fn`, `pub const fn`, `pub const` and `pub static`.
/// `pub(crate)` and narrower are not offered.
fn offered(tokens: &[String]) -> Vec<Offered> {
    let mut out = Vec::new();
    for i in 0..tokens.len() {
        if tokens[i] != "pub" || is(tokens, i + 1, &["("]) {
            continue;
        }
        let mut next = i + 1;
        let mut function = false;
        let mut value = false;
        while let Some(token) = tokens.get(next) {
            match token.as_str() {
                "fn" => function = true,
                "const" | "static" => value = true,
                "async" | "unsafe" | "mut" => {}
                _ => break,
            }
            next += 1;
        }
        let Some(name) = tokens.get(next) else { continue };
        if function {
            // A method's first parameter is `self`, however it is borrowed.
            let open = (next..tokens.len()).find(|&j| tokens[j] == "(").unwrap_or(tokens.len());
            let first: Vec<&str> = tokens[(open + 1).min(tokens.len())..]
                .iter()
                .map(String::as_str)
                .take_while(|t| ![",", ")", ":"].contains(t))
                .collect();
            out.push(Offered { name: name.clone(), method: first.contains(&"self") });
        } else if value {
            out.push(Offered { name: name.clone(), method: false });
        }
    }
    out
}

/// What is wrong, a sentence each: what the port offers that no lane asks, and each entry of the two tables that
/// is no longer true. Empty when every public function and constant is asked.
///
/// `port` is each file's path under the port's `src` and its text.
fn unasked(
    port: &[(String, String)],
    users: &[(String, String)],
    runners: &str,
    named_as: &[(&str, &str)],
    through: &[(&str, &str, &str)],
) -> Vec<String> {
    let runners = shipped(&tokens(runners));
    let files: Vec<(&str, Vec<String>)> =
        port.iter().map(|(file, text)| (file.as_str(), shipped(&tokens(text)))).collect();
    // The port's own code, and the crates built on it (the store), use a name; only the port offers one.
    let others: Vec<Vec<String>> = users.iter().map(|(_, text)| shipped(&tokens(text))).collect();
    // Each word of the port and its users once with how often it stands, and where each word of the runners stands.
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for word in files.iter().map(|(_, code)| code).chain(others.iter()).flatten() {
        *counts.entry(word).or_default() += 1;
    }
    let count_of = |name: &str| counts.get(name).copied().unwrap_or(0);
    let mut stands: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, word) in runners.iter().enumerate() {
        stands.entry(word).or_default().push(i);
    }
    let places_of = |word: &str| stands.get(word).map_or(&[][..], Vec::as_slice);
    let mut out = Vec::new();
    for (file, code) in &files {
        let offers = offered(code);
        // A file may be named by more than one word: each type it holds by its own.
        let paths: Vec<&str> = named_as.iter().filter(|(named, _)| named == file).map(|(_, path)| *path).collect();
        if paths.is_empty() && !offers.is_empty() {
            out.push(format!("{file} offers functions, and NAMED_AS does not say how the runners name them"));
        }
        for item in &offers {
            let name = item.name.as_str();
            let by_path =
                paths.iter().any(|path| places_of(path).iter().any(|i| is(&runners, *i, &[path, ":", ":", name])));
            let as_method =
                item.method && places_of(name).iter().any(|i| *i > 0 && is(&runners, *i - 1, &[".", name, "("]));
            let reached = through.iter().any(|(f, n, _)| f == file && *n == name);
            match (by_path || as_method, reached) {
                // Asked by a runner, or reached through one that is and used by the port.
                (true, false) | (false, true) if !reached || count_of(name) >= 2 => {}
                (true, true) => out.push(format!("{file}: a runner names {name}, so its entry in THROUGH is needless")),
                (false, false) => out.push(format!(
                    "{file}: no lane asks {name}. It gets a lane with its runner, or an entry in THROUGH that says \
                     which asked function reaches it"
                )),
                (true, false) | (false, true) => {
                    out.push(format!("{file}: THROUGH says a lane reaches {name}, and the port uses it nowhere"));
                }
            }
        }
    }
    for (file, name, _) in through {
        let there = files.iter().any(|(f, code)| f == file && offered(code).iter().any(|item| item.name == *name));
        if !there {
            out.push(format!("THROUGH names {name} in {file}, which the port does not offer"));
        }
    }
    for (file, _) in named_as {
        if !files.iter().any(|(f, code)| f == file && !offered(code).is_empty()) {
            out.push(format!("NAMED_AS names {file}, which offers nothing"));
        }
    }
    out
}

/// Every `.rs` file under `dir`, as its path below `root` with forward slashes, and its text.
fn sources(root: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
    let mut entries: Vec<_> =
        fs::read_dir(dir).expect("the port's source").map(|entry| entry.expect("an entry").path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            sources(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            let below = path.strip_prefix(root).expect("below the root");
            let name: Vec<String> =
                below.components().map(|part| part.as_os_str().to_string_lossy().into_owned()).collect();
            out.push((name.join("/"), fs::read_to_string(&path).expect("a source file is text")));
        }
    }
}

#[test]
fn every_public_function_and_constant_of_the_port_is_asked_by_a_lane() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = here.join("../neue-core/src");
    let mut port = Vec::new();
    sources(&root, &root, &mut port);
    assert!(port.iter().any(|(file, _)| file == "kotlin.rs"), "the port's source was read: {}", root.display());
    // The store is held to the same law: what it offers is asked by a lane, its files named below `store/`.
    let store_root = here.join("../neue-store/src");
    let mut store = Vec::new();
    sources(&store_root, &store_root, &mut store);
    port.extend(store.into_iter().map(|(file, text)| (format!("store/{file}"), text)));
    // Every file of runners: each `.rs` in `src/` but the crate's root and the wrong ports, so a lane in a file of its
    // own is read without this list changing. `typed.rs` holds the made-up types the port's macros declare.
    let mut runner_files: Vec<_> = fs::read_dir(here.join("src"))
        .expect("the runners' folder")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| {
            path.extension().is_some_and(|e| e == "rs")
                && !path.file_name().is_some_and(|n| n == "lib.rs" || n == "mutants.rs")
        })
        .collect();
    runner_files.sort();
    assert!(runner_files.len() >= 4, "the runners were not found: {runner_files:?}");
    let runners =
        runner_files.iter().map(|file| fs::read_to_string(file).expect("the runners")).collect::<Vec<_>>().join("\n");
    // What is built on the port and held to Kotlin outside a lane: the database files the two hand each other, the
    // releases the preview asks after, and the backups its window makes and restores.
    let users: Vec<(String, String)> = [
        ("xtask/src", "exchange.rs"),
        ("xtask/src", "copy_check.rs"),
        ("neue-net/src", "releases.rs"),
        ("neue-pages/src", "backups.rs"),
    ]
    .iter()
    .map(|(folder, file)| {
        let text = fs::read_to_string(here.join("..").join(folder).join(file)).expect("a crate built on the port");
        (format!("{folder}/{file}"), text)
    })
    .collect();
    // What the exporter cannot reach is asked by its own tests, as a lane's runner asks, and its Kotlin pinned.
    let (outside, port): (Vec<_>, Vec<_>) =
        port.into_iter().partition(|(file, _)| OUTSIDE.iter().any(|(named, _)| named == file));
    let transcribed = fs::read_to_string(here.join(OUTSIDE_TESTS)).expect("the transcribed tests");
    let wrong = unasked(&outside, &[], &transcribed, OUTSIDE, &[]);
    assert!(wrong.is_empty(), "\nof {OUTSIDE_TESTS}:\n{}\n", wrong.join("\n"));
    let pins = fs::read_to_string(here.join(OUTSIDE_PINS)).expect("the pins of what no lane can reach");
    for (file, _) in OUTSIDE {
        let kotlin = file.trim_end_matches(".rs");
        assert!(pins.contains(kotlin), "{OUTSIDE_PINS} pins no Kotlin for {kotlin}");
    }
    let wrong = unasked(&port, &users, &runners, NAMED_AS, THROUGH);
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));

    // And the scan saw the port: a scan that read nothing would agree with everything.
    let seen: usize = port.iter().map(|(_, text)| offered(&shipped(&tokens(text))).len()).sum();
    assert!(seen >= 26, "the scan found {seen} public functions and constants, and the port offers 26 or more");
}

const PORT: &str = r#"
//! pub fn in_a_comment() {}
pub mod inner;
pub struct Thing { pub field: i32 }
pub const LIMIT: usize = 3;
pub static NAME: &str = "pub fn in_a_string() {}";
pub const fn table(unit: u16) -> bool { unit == b'{' as u16 }
pub fn free<'a>(text: &'a str) -> &'a str { text }
pub(crate) fn inside() {}
fn private() {}
impl Thing {
    pub fn made() -> Self { Self { field: 0 } }
    pub fn held(&self) -> i32 { self.field }
    pub fn taken(mut self) -> i32 { self.field += 1; self.field }
}
#[cfg(test)]
mod tests {
    pub fn only_in_tests() { let braces = "}"; }
}
/* pub fn in_a_block() {} /* nested */ */
pub fn after_the_tests() {}
"#;

/// Runners that ask everything [`PORT`] offers, a use to a line.
const RUNNERS: &str = r#"
fn run() {
    thing::LIMIT;
    thing::NAME;
    thing::table(1);
    thing::free("");
    thing::made().held();
    x.taken();
    thing::after_the_tests();
}
"#;

fn names(source: &str) -> Vec<(String, bool)> {
    offered(&shipped(&tokens(source))).into_iter().map(|item| (item.name, item.method)).collect()
}

#[test]
fn the_scan_reads_what_a_file_offers_and_nothing_else() {
    let expected: Vec<(String, bool)> = [
        ("LIMIT", false),
        ("NAME", false),
        ("table", false),
        ("free", false),
        ("made", false),
        ("held", true),
        ("taken", true),
        ("after_the_tests", false),
    ]
    .into_iter()
    .map(|(name, method)| (name.to_string(), method))
    .collect();
    assert_eq!(names(PORT), expected);
}

#[test]
fn a_function_is_asked_by_its_path_or_as_a_method_and_not_by_a_word_that_looks_like_it() {
    let port = [("thing.rs".to_string(), PORT.to_string())];
    let named = [("thing.rs", "thing")];
    let all = RUNNERS;
    assert_eq!(unasked(&port, &[], all, &named, &[]), Vec::<String>::new());

    // Each of these reads like a use of `free` and is not one.
    for not_a_use in [
        "thing::free_text(\"\")",
        "other::free(\"\")",
        "// thing::free(\"\")",
        "json!({ \"thing::free\": 1 })",
        "#[cfg(test)] mod tests { fn t() { thing::free(\"\"); } }",
    ] {
        let runners = all.replace("thing::free(\"\")", not_a_use);
        let wrong = unasked(&port, &[], &runners, &named, &[]);
        assert_eq!(wrong.len(), 1, "{not_a_use}: {wrong:?}");
        assert!(wrong[0].starts_with("thing.rs: no lane asks free."), "{not_a_use}: {wrong:?}");
    }
    // A method is asked on a value, and a path's function is not.
    let wrong = unasked(&port, &[], &all.replace("thing::made().held()", "thing::made(); x.made()"), &named, &[]);
    assert_eq!(wrong.len(), 1, "{wrong:?}");
    assert!(wrong[0].starts_with("thing.rs: no lane asks held."), "{wrong:?}");
}

#[test]
fn the_two_tables_are_held_to_the_port() {
    let port = [("thing.rs".to_string(), PORT.to_string())];
    let named = [("thing.rs", "thing")];
    let all = RUNNERS;
    let said = |runners: &str, named: &[(&str, &str)], through: &[(&str, &str, &str)]| {
        unasked(&port, &[], runners, named, through)
    };

    // A file no table places.
    let wrong = said(all, &[], &[]);
    assert!(wrong.iter().any(|w| w.starts_with("thing.rs offers functions, and NAMED_AS does not say")), "{wrong:?}");

    // Reached through another function: `held` reads `field`, and nothing else in the port uses `after_the_tests`.
    let without = all.replace("thing::made().held()", "thing::made()").replace("thing::after_the_tests()", "0");
    let wrong = said(&without, &named, &[("thing.rs", "after_the_tests", "nothing does")]);
    assert_eq!(wrong.len(), 2, "{wrong:?}");
    assert!(
        wrong.iter().any(|w| w.contains("THROUGH says a lane reaches after_the_tests, and the port uses it nowhere"))
    );
    assert!(wrong.iter().any(|w| w.starts_with("thing.rs: no lane asks held.")));

    // An allowance a runner has made needless, one for a name the port does not offer, and a file that offers nothing.
    let wrong = said(all, &named, &[("thing.rs", "free", "nothing needs to")]);
    assert_eq!(wrong, ["thing.rs: a runner names free, so its entry in THROUGH is needless"]);
    let wrong = said(all, &named, &[("thing.rs", "gone", "it was removed")]);
    assert_eq!(wrong, ["THROUGH names gone in thing.rs, which the port does not offer"]);
    let wrong = said(all, &[("thing.rs", "thing"), ("empty.rs", "empty")], &[]);
    assert_eq!(wrong, ["NAMED_AS names empty.rs, which offers nothing"]);
}
