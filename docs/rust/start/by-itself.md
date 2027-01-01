# What the app does without being asked

Everything the Kotlin app starts by itself, read on 25 December 2026 at `3140c84c7`: what starts it, how often, what it does, where Rust
does the same, and the test that holds it. **Read** in the last column means that no test was found: the two were compared by reading.

Read whole: `Main.kt`, `NeueEffects.kt`, `NeueHolders.kt`, `ZenClockwork.kt`, `SyncCenter.kt`, what `NeueApp.kt` starts,
`MainActivity.kt`, `MasterToolApplication.kt`. Read where something starts: the operator, the Lounge, backups, updates, seminars, the
schedules, the study, the memory guard. `NeueKeys.kt` starts nothing: it only answers keys. What a page reads as it is opened (its
decks, its replays, its field) is not here; that belongs to the page.

Tests are named by their file. `host` is `neue-host/tests`, `pages` is `neue-pages/tests`, `operator` is `neue-operator/tests`, `ai` is
`neue-ai/tests`.

## As it opens, on a desk

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `main`, `InstanceLock` | Once, first | Leaves if another app has the folder | `neue-app/src/main.rs` (`hold`) | Read |
| `DiagnosticLog.started`, the crash journal's thread | Once | Begins the log; writes down an end that nobody saw; takes in the system's own reports | `crashes::begun`, `neue-host/src/crash.rs` | `crash.rs`: `an_unclean_end_is_written_once_at_launch` |
| `OperatorUnattended.atLaunch` | Once | Says that an update began; puts the old version back after three crashes in an hour | `neue-app/src/versions.rs` (`puts_back`) | Read |
| `crashLoopTrace` | Once | Shows the plain report when two runs each ended as they began | `neue-host/src/crash.rs` | `crash.rs`: `two_runs_that_each_crashed_as_they_started_bring_the_report_and_nothing_less_does` |
| `previousCrash` | Once | Says the last crash in a note | `crash::note` | `host/settings.rs`: `a_crash_last_time_is_said_in_a_note_with_a_report_to_copy` |
| `Opening` | Until it lets go | Waits for a library another program holds, and says so | The app itself ends with the reason in a window (`refused`) | Another way on purpose. Read |
| `Renderer.properties`, `ClassArchiveCare`, `RestGiveBack` | Once | The Java runtime's own | None: there is no such runtime | Not needed |
| `SessionRest.listen` | On the event | A Mac locked or asleep: what moves by itself stops | `Occluded`, `Host::set_hidden` | `host/rest.rs`: `a_window_nobody_can_see_draws_nothing_and_the_first_frame_back_holds_all_that_changed` |
| `LaunchedEffect(saved)`, `snapshotFlow` of the window | Once; 600 ms after it moves | Opens where it stood; keeps where it stands | `neue-app/src/place.rs`, `Host::stands` | `host/settings.rs`: `where_the_window_stood_is_kept_and_nothing_is_drawn_for_it` |
| `state.start` | Once | Reads the pool; fetches it when there is none, or a newer one | `start_pool(Work::Launch)` | Read |
| The opening deck | Once | The default, else the last saved, never over what is there | `builder::from_root` | `host/settings.rs`: `the_default_deck_is_the_one_it_opens_with` |
| `sweepVersions` | Once, when there are cards | A version of each deck as it stands | `library::sweep_versions`, as the library is read and after the pool came | Read |
| `banlists.regions` | Once; asked for when a week old | Where cards were printed, laid over the pool | `banlists::with_regions` | `banlists.rs`: `where_cards_were_printed_is_read_page_by_page_and_kept_for_a_week` |
| `UnreadDocuments.untold` | Once | Says which of the person's documents did not read | `library::set_aside` | Read |
| `Seminars.init` | Once | Keeps a seminar the app closed on; takes away sound whose text is gone | `Files::recover`, `sweep` | `pages/seminars.rs`: `what_an_app_left_behind_is_kept_and_what_is_nobodys_is_swept` |
| `updates.check` | Once | Asks for a newer version; keeps what the releases said | `updates::check` | `pages/keeping.rs`: `github_is_asked_once_at_a_time_and_its_answer_said_only_to_who_asked`. The notes were not kept: **B359** |
| `backups.onOpen` | Once | A backup before a new version, or after a week | `backups::opened` | `pages/keeping.rs`: `one_is_made_by_itself_before_a_new_version_and_once_a_week` |
| `offerStart` | Once | The setup, for what is new since the last version | `start::offer` | `pages/start.rs`: `someone_updating_hears_only_of_what_came_since` |
| `touchIntroSeen` | Once ever, by touch | The three things a finger does | `App::introduce` | `host/window.rs`: `a_fingers_screen_is_told_its_gestures_once` |
| `EngineWarmup` | Once, as Duel or the Mapper opens | Plays for five seconds, for Java's compiler | None: Rust is compiled | Not needed |

## While Ai is on

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `courses.reopen` | As the app opens, and as Ai is turned on | Goes on with a study; offers a finished one's review | `study::goes_with_ai` | `pages/study.rs`: `a_study_goes_off_and_on_with_ai`, `a_finished_course_is_offered_only_for_its_review` |
| `crews.reopen` | The same | Takes up crews the app closed under | `crews::goes_with_ai`, `Runs::launch` | `ai/crews.rs`: `a_crew_cut_off_in_the_night_is_taken_up_at_launch`; `pages/ai_crews.rs`: `what_runs_goes_on_as_ai_is_turned_on_and_not_only_at_launch` (B355) |
| `schedules.start` | Each minute | Runs what is due, on the desk that said yes | `start_schedules`; it sleeps while this desk has none | `ai/crew_schedules.rs`: `the_clock_runs_only_this_desks_schedules_each_a_new_conversation` |
| `campaigns.restore` | As it opens; then each 30 s | Heavy Swarm goes on, by one app alone | `Campaigns::restore` | `ai/swarm.rs`: `a_campaign_cut_off_at_any_line_is_taken_up_once` |
| Ai turned off | On the change | Stops the run, the study and the campaigns; closes the remote's door; takes away the start at login | `with_ai(false)`, `Campaigns::switched`, `remote::follow` | `pages/settings_remote.rs`: `ai_turned_off_shuts_the_door`; `pages/study.rs`: `a_study_goes_off_and_on_with_ai`. The start at login: read |
| `AiState.init` | While Ai works, on a phone | Keeps the app alive out of sight, with a notification | `neue-android/src/work.rs` | The walks. Read |

## While it is open

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `AutoSave` | 1.5 s after the last change, or after Auto save is turned on | Saves the deck | `Host::edited`, `Host::follow` | `host/window.rs`: `a_new_name_alone_is_saved_a_moment_later_and_there_next_time`, `auto_save_turned_on_saves_what_was_not_saved`. The second was missing: **B358** |
| `neue.update`, `prep`, `webs` | A moment after the last key | Keeps the settings, Prep and the webs | `Host::follow`, `keep_owed` | `host/window.rs`: `a_setting_changed_is_drawn_at_once_kept_a_moment_later_and_there_next_time`, `what_is_typed_on_prep_is_written_a_moment_after_the_last_key` |
| `databaseWaits`, `UnreadDocuments.losing` | On the event | Says that what is changed is not written yet, or will not be | `write_deck`, `keep_owed`: said, and tried again | `host/faults.rs`: `a_deck_that_could_not_be_saved_is_said_and_saved_later` |
| `cutBreaks` | On an edit | Says what used a card whose last copy went | `cuts::follow` | `pages/cuts.rs`: `the_last_copy_gone_says_what_used_it_and_undo_puts_it_back`, `another_deck_opened_is_no_cut` |
| `legalityRules` | When the day, Genesys, the format or the pool changes | What the deck is checked against; the lists read when a week old | `rules::follow` | `pages/rules.rs`: `the_lists_a_window_fetches_wake_it_and_are_checked_as_they_come` |
| `PlayChoice.settledFormat` | The same | Genesys is the TCG's cards | `rules::follow` | `pages/rules.rs`: `genesys_set_elsewhere_settles_the_region_to_the_tcg` |
| `h.art` | While originals are wanted | Fetches every card's picture; what is on screen first | `art_library.rs` | `pages/art_library.rs`: `the_card_read_the_deck_and_the_search_are_first`, `the_setting_starts_and_stops_it_and_its_row_says_how_far_it_is` |
| `Platform.onUnmeteredNetwork` | Each half minute, on a phone | Holds the pictures back until the network costs nothing | `App::on_free_network` | `pages/art_library.rs`: `a_phone_waits_for_a_network_that_costs_nothing_and_looks_again` |
| `Ambient.watch` | After a minute with no input | What moves by itself rests | `shell/ambient.rs` | `host/rest.rs`: `every_page_draws_nothing_with_nobody_there` |
| `guardMemory` | Each minute, on a desk | Warns, asks, or starts the app again | `neue-host/src/guard.rs` | `host/guard.rs`: `left_alone_it_starts_again_unless_something_runs_and_never_in_a_loop` |
| `DiagnosticLog.watchBackground` | On the event | Work that failed is written down and said | Each page says how its own thread ended | Another way on purpose. Read |
| The screens | Each 5 s, on Present or while slides are up | How many screens there are | `follow_slides` (`SCREENS`): on Present | Read |
| `ZenClockwork` | After 3 s and 10 s with no input | Zen comes by itself; it floats only while looked at | `zen.rs` | `pages/zen.rs`: `it_comes_by_itself_after_three_seconds_and_ten_and_asks_for_nothing_until_then`, `it_stops_for_a_window_nobody_looks_at_and_goes_on_from_there` |

## Sync

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `followDevices` | As it opens, and when sync's settings change | A sync at once | `sync::reached_by`; a place chosen; `follow` when it is turned on | `pages/sync.rs`: `it_goes_when_a_place_is_chosen_a_little_after_a_save_and_every_few_minutes`, `by_itself_turned_off_it_goes_only_when_asked`. Turned on, it waited: **B360** |
| The same | Each 10 s with a guide or the remote open, 20 s on Google Drive, else 3 min | Looks whether another device wrote | `looks_every` | `pages/sync.rs`: `google_drive_is_signed_in_to_in_the_browser_and_looked_at_cheaply` |
| `followChanges` | 1.5 s after something that travels changes | A sync | `watch`, `sync::changed` | `pages/sync.rs`: `a_setting_that_does_not_travel_sends_nothing`, `what_is_saved_as_the_app_opens_goes_too` |
| The window left or come back to, on a phone | On the event | Stops looking; syncs at once on coming back | `sync::looked_at` | `pages/sync.rs`: `a_phone_nobody_looks_at_asks_nothing_and_a_desk_goes_on` |
| `reload` | After a sync that brought something | Pages read again; the open deck's matchups measured again | `sync/centre.rs` (`reload`) | `pages/sync.rs`: `a_page_that_is_open_goes_on_from_what_came`, `a_matchup_is_measured_again_once_games_come_from_another_device` (B351) |
| `remoteMailDesk` | After each sync, on a desk | Takes in the phone's letters | `remote::synced` | `pages/settings_remote.rs`: `a_desk_takes_in_its_phones_letters_after_a_sync` |

## Claude at your desk, and the Lounge

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `operator.apply` | As it opens, and when its switches change | Opens its server, and the tunnel if its door is on | `neue-operator/src/life.rs` | `operator/life.rs`: `the_server_starts_at_launch_with_the_switch_on_and_not_with_it_off`, `the_door_starts_the_tunnel_at_launch_only_with_a_token` |
| A port in use, or a tunnel that ended | 5 s, 30 s, 2 min, 5 min | Tries again | `life.rs` | `operator/life.rs`: `a_port_in_use_is_tried_again_with_backoff_until_it_opens`, `an_ended_tunnel_is_started_again_with_backoff` |
| `watchTunnel` | After half an hour with no knock | Tests the tunnel from outside | `center.rs` (`QUIET_MS`) | `operator/center.rs`: `settings_test_knocks_from_outside_and_a_quiet_tunnel_is_tested_by_itself` |
| `watchCheckIns` | As it opens, then hourly | Says a check-in that was missed, until it is put away | `watch_check_ins` | `operator/center.rs`: `a_missed_check_in_is_said_once_and_stays_until_it_is_dismissed` |
| `tellLaunch` | Once | Puts the week's crashes in Claude's inbox | `center.rs` | `operator/center.rs`: `a_crash_of_the_last_week_is_told_once` |
| `applyKeepRunning` | As it opens, and when the switch changes | Makes the system's own start match the switch | `center.rs` | `operator/settings.rs`: `keep_neue_running_is_made_to_match_its_switch_and_what_was_left_is_taken_away` |
| The Lounge | Never | It opens by a person's press alone; once open it ticks each quarter minute | The same, but each five seconds | Read |

## A phone or a tablet

| What starts it | How often | What it does | In Rust | Held by |
| --- | --- | --- | --- | --- |
| `onCreate`: a crash, or a damaged library | Once | Says it before the app is drawn | `neue-android/src/crashes.rs`, `builder::own` | `host/faults.rs`: `a_damaged_library_is_set_aside_and_a_backup_is_put_back_into_a_new_one` |
| `onCreate`, `onNewIntent`: a file from another app | On the event | Opens the deck | `neue-android/src/handed.rs` | The walks |
| `onStart` | On the event | Takes the notice of an answer away; the screen stays on where it did | `Work::sight(true)`, `NeueActivity` | Read |
| `onStop` | On the event | Saves the deck, whether Auto save is on or not, and all that waits | `Shell::save`, `Host::out_of_sight` | `host/window.rs`: `a_duels_last_move_is_kept_as_the_app_closes`; the walks |
| `applyOrientation` | When the setting or the page changes | Which way the screen may turn; Present lies down | `Host::orientation` | Read |
| `showImmersive`, `keepsScreenOn`, the bars' colours | On the change | Bars away; the screen on in deep zen and while presenting | `NeueActivity` | `host/zen.rs`: `deep_zen_keeps_the_screen_on_and_floats_only_while_it_is_looked_at` |
| `calm` | In deep zen | Asks a fast screen for 60 frames a second | `Screen::calm` in `neue-android/src/handed.rs`, `NeueActivity` | `neue-android/tests/wiring.rs`: `the_screens_words_are_read_in_the_order_they_are_said`; what Java does with it, by nothing (B1490) |
| `onConfigurationChanged` | When a keyboard comes or goes | Keys are named, and the arrows' place seen, only while there is one | `Shell::measure`, `Kit::has_keys` | `pages/keyboard.rs`: `a_tablet_names_keys_only_while_it_has_a_keyboard`. It was missing: **B361** |
| `askNotificationsOnce` | Once ever, as Ai first works | Asks whether it may notify | `PhoneKeys.java` | Read |
| The system short of memory | On the event | Kotlin does nothing of its own | `Host::short_of_memory` lets go of pictures | `short.rs`: `android_s_levels_of_memory_are_read_as_coil_reads_them` |

## As it closes

| What starts it | What it does | In Rust | Held by |
| --- | --- | --- | --- |
| `NeueHolders.closing` | Writes the deck Auto save owes, the duel, the World, Present, a seminar and the settings, and waits for them | `App::closing`, `Host::closing` | `host/window.rs`: `a_deck_changed_as_the_app_closes_is_kept_where_auto_save_owes_it`, `a_duels_last_move_is_kept_as_the_app_closes` |

## What only this app does

Added after the comparison above was read, so there is no Kotlin beside it. **None asks a model but the last three**, which go on with what the person began.

| What starts it | How often | What it does | Where | Held by |
| --- | --- | --- | --- | --- |
| `Nights::start` | Looked for each 15 s while Ai is on; made as a run ends, and once a morning | Writes the morning report of each deck that is due one | `neue-ai/src/nights.rs` | `ai/nights.rs`: `the_reports_are_made_as_the_app_opens_and_as_a_run_ends` |
| `Host::quiet` | After ten minutes with nobody there, no oftener than an hour, never beside something heavy. A hand on the app lets the game in play end, and ten such minutes have to pass again; Ai turned off ends it (B1548) | Plays a deck with the lines it had before a night against those it has now | `neue-pages/src/ai/nights.rs` | `pages/ai_nights.rs`: `a_night_goes_on_where_it_was_cut_and_is_said_in_the_morning` |
| `writes::settle` | As the window looks at what stands | Keeps what of an agent's outside writes the app would have written itself; asks about the rest | `neue-pages/src/tray/writes.rs` | `neue-runs`: `what_is_proven_whole_goes_in_and_the_rest_is_asked_once` |
| `drafted::answer_checked`, `run_disproved` | As a check finds an answer or an entry wrong | Drafts a rule that only watches until the person's yes | `neue-pages/src/lint/drafted.rs` | `pages/lint.rs`: `a_rule_ai_drafted_asks_for_its_yes` |
| `under_way` | As the app opens | Puts a write the app was ended in into its review, with its Undo | `neue-ai/src/crews/reviews/` | `neue-runs`: `a_write_the_app_is_ended_in_can_be_undone_when_it_opens_again` |
| `awake` | While a swarm works, where the person chose so | Keeps the computer from sleeping | `neue-runs/src/awake.rs` | `neue-runs`: `it_is_held_while_a_swarm_works_and_let_go_of_after` |
| `crash_again` | As it opens | Says once that a crash keeps coming back | `neue-host/src/crash.rs` | `neue-core/tests/crash_again.rs` |
| A table of two devices | On each move while a guest sits at it | Keeps the table, so that the person can open it again after a crash. It opens nothing by itself | `pages/duel/net_again.rs` | `pages/duel_net.rs`: `a_host_whose_app_ended_opens_the_table_again` |
| A room of the Lounge | On each move | Keeps the duel, sealed; the rooms stand again as the Lounge is next opened | `lounge/host/kept.rs` | `neue-core/tests/room_kept.rs` |
| A swarm's orchestrator after a restart | As it opens | Goes on, whichever conversation is on the panel | `neue-pages/src/ai/apart.rs` | `neue-runs`: `after_a_restart_the_night_goes_on_whichever_conversation_is_open` |
| `GoalRun` | After each answer of a run on goals | Judges what is proven, and gives it its next goal | `neue-core/src/ai/goal/manager.rs` | `neue-runs`: `a_night_is_judged_by_what_is_proven_and_not_by_what_it_says` |
| `day` | At a campaign's amount a day, and the next morning | Stops it, and goes on with it | `neue-ai/src/swarm/day.rs` | `ai/swarm.rs`: `a_campaign_stops_at_its_amount_and_goes_on_the_next_day` |

## What it found

Four faults in Rust alone, mended with a test each: B358, B359, B360 and B361. None that is new in both.
