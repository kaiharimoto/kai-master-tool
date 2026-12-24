# Every store the Kotlin app keeps

Written by `cargo xtask stores` from the Kotlin source and `rust/crates/xtask/src/stores.txt`. Do not edit it by hand.
`cargo xtask stores --check` fails when Kotlin gains or loses a file nobody has placed, and when what a row says of
the Rust side is no longer there. A path is under the app's data folder, `*` is a deck's, a conversation's or
another thing's own id.

**Before the switch, the first two tables are empty, or each row left in them is carried untouched and said so**
([R8](../rust/R8.md), step 2).

| | Stores |
| --- | ---: |
| The Rust app cannot read these yet | 14 |
| The format is ported, and nothing in the app opens the file yet | 37 |
| The Rust app opens these | 31 |
| Made again when missing | 4 |
| This device's own workings, nothing to move | 3 |

## The Rust app cannot read these yet

| Path | What it holds |
| --- | --- |
| `neue.lock` | Held while the app is open |
| `ai/evals/*.json` | Test scores |
| `ai/courses/pace.txt` | How fast the study reads pages |
| `ai/swarm/desk.lock` | Held by the one app that runs campaigns |
| `ai/credentials.*, ai/run/ (before 1.0.99)` | The keys' and the command-line apps' old places |
| `browser/` | The course study's browser, with its logins |
| `duel/lines.txt` | Lines typed lately at the table |
| `guide-art/*.zip` | A guide's own covers |
| `lounge/members.json, decks/` | Who has played at the Lounge, and the decks they left |
| `recovered/*.ydkx` | A deck saved in a hurry when memory ran out |
| `updates/neue-master-tool-*` | The installers kept to go back with, and their scripts |
| `operator/log.jsonl, inbox.jsonl, channel.json, ...` | What Claude did at this desk, and what was said |
| `operator/alive.json, update.log, quit` | What the old app's update script waits for ([R8](../rust/R8.md)) |
| `operator/keep-running.*, the Startup folder's .vbs, LaunchAgents/*.plist` | Keep Neue running, and start it at log-in |

## The format is ported, and nothing in the app opens the file yet

| Path | What it holds | In Rust |
| --- | --- | --- |
| `ai/MEMORY.md, USER.md, SOUL.md` | What Ai remembers, and who it is | `neue-core/src/ai/memory/ai_memory.rs` |
| `ai/decks/*.md, ai/webs/*.md, ai/guides/*.md` | Ai's notes on a deck, on a web, and its guide | `neue-core/src/ai/memory/ai_memory.rs` |
| `ai/guides/*.book.json` | The reader's guide | `neue-core/src/ai/report/book/guide_book.rs` |
| `ai/guides/*.notes.json` | The person's marks on a guide, and private reviews | `neue-core/src/ai/report/book/book_notes.rs` |
| `ai/guides/*.suggestions.json` | The person's suggestions to a guide's writer | `neue-core/src/ai/report/book/book_suggestions.rs` |
| `ai/sessions/*.json` | Conversations with Ai | `neue-core/src/ai/chat.rs` |
| `ai/images/` | Pictures shown to Ai in a conversation | `neue-core/src/ai/deck_learning.rs` |
| `ai/skills/*/SKILL.md` | Skills written for Ai | `neue-core/src/ai/skills/skills.rs` |
| `ai/reports/*.json` | Fine Tuning's reports | `neue-core/src/ai/report/session_report.rs` |
| `ai/evidence/*.json` | The proof behind each number in a guide | `neue-core/src/ai/evidence/ledger.rs` |
| `ai/exams/` | Ai's exams on a course's author | `neue-core/src/ai/exam/author_exam.rs` |
| `ai/proposals/*.json` | Changes to a deck that Ai proposed | `neue-core/src/ai/proposals/proposals.rs` |
| `ai/predictions.json` | Chances Ai gave, and how they came out | `neue-core/src/ai/predict/predictions.rs` |
| `ai/feedback.jsonl` | Good, not good and not now | `neue-core/src/ai/feedback/mod.rs` |
| `ai/traces/*.jsonl` | What each run of Ai did and cost | `neue-core/src/ai/trace/run_trace.rs` |
| `ai/brain/*/` | Sleep's marks, archive and records | `neue-core/src/ai/brain/sleep/sleep.rs` |
| `ai/brain/*.checks.json` | The brain's own checks | `neue-core/src/ai/brain/brain_checks.rs` |
| `ai/brain/*/hypotheses.json` | What the app is testing of a deck's games | `neue-core/src/ai/brain/insight/hypotheses.rs` |
| `ai/brain/*/admitted.json` | Which of Ai's code this device let in | `neue-core/src/ai/code/code_tools.rs` |
| `ai/brain/*/playbook-series.json` | The playbook tried in games | `neue-core/src/duel/matches/series/playbook_series_record.rs` |
| `ai/courses/*/` | A course studied: its plan, pages, notes, replays and pictures | `neue-core/src/ai/course/course.rs` |
| `ai/replays/` | The person's own DuelingBook replays | `neue-core/src/ai/course/replay_library.rs` |
| `ai/seminars/*/*.json` | A deck taught aloud, on one clock | `neue-core/src/ai/seminar/seminar.rs` |
| `ai/crews/*/` | A crew's log, its agents' conversations and what they wrote | `neue-core/src/ai/crew/crew_log.rs` |
| `ai/crewhistory/*.json` | Crews that ended, for the other devices | `neue-core/src/ai/crew/crew_history.rs` |
| `ai/schedules.json` | Work set to start by itself | `neue-core/src/ai/crew/schedules.rs` |
| `ai/swarm/*/` | Heavy Swarm's campaigns: drafts, gates and the journal | `neue-core/src/ai/swarm/swarm_paths.rs` |
| `ai/run/` | This device's own answers: schedules confirmed, routes seen, minutes a phone may use | `neue-core/src/ai/crew/schedules.rs` |
| `ai/remote/devices.json, desk.json, mail-*` | Phones paired with this computer | `neue-core/src/ai/remote/remote_devices.rs` |
| `duel/series/*.json` | Two versions of a deck played against each other | `neue-core/src/duel/matches/series/series_compare.rs` |
| `duel/ladder.json` | The app's own players, rated | `neue-core/src/duel/search/ladder/ladder.rs` |
| `present/*.json, media/` | Presentations and their pictures | `neue-core/src/present/present_codec.rs` |
| `present/*/takes/` | Recordings: the camera, the sound and what happened | `neue-core/src/present/record/take.rs` |
| `world/*/` | Ai's worlds: files, desk, boards, apps and log | `neue-core/src/world/world_codec.rs` |
| `seminar-audio/*/` | The sound of a seminar, and one not finished | `neue-core/src/ai/seminar/seminar.rs` |
| `lab/` | Trials of Ai's own workings | `neue-core/src/ai/lab/lab_trial.rs` |
| `updates/notes.json` | The notes of the releases read | `neue-core/src/crash/crash_status.rs` |

## The Rust app opens these

| Path | What it holds | In Rust |
| --- | --- | --- |
| `kai_master_tool.db` | Decks, the card pool and the settings documents | `neue-store/src/schema.rs` |
| `ai/playbooks/*.json` | What Ai knows of a deck, play by play, with the same in words beside it | `neue-pages/src/playbooks.rs` |
| `ai/code/*/` | Ai's own code, by package, and what it read | `neue-pages/src/pages/prep/plan.rs` |
| `secrets/` | Keys and tokens: Ai's, sync's, the site's, the Lounge's | `neue-store/src/secrets.rs` |
| `duel/current.json` | The duel in play | `neue-pages/src/pages/duel/duels.rs` |
| `duel/rulings.json` | The table's house rulings | `neue-pages/src/pages/duel/duels.rs` |
| `duel/replays/*.json` | Replays | `neue-pages/src/pages/duel/replays.rs` |
| `duel/records/*.json` | Duels finished, and who won | `neue-pages/src/pages/duel/records.rs` |
| `duel/combos/*.json` | Combos recorded for a deck | `neue-pages/src/pages/duel/combos.rs` |
| `duel/coach/*.json` | Replays reviewed | `neue-pages/src/pages/duel/reviews.rs` |
| `duel/search/value-*.json` | Versions of the app's own player | `neue-pages/src/pages/duel/reviews.rs` |
| `duel/puzzles/*.json` | Positions saved as puzzles | `neue-pages/src/mapper/puzzles.rs` |
| `duel/net/seat-*.txt` | The seat held at somebody's table | `neue-pages/src/pages/duel/net.rs` |
| `effects/*.js, asked.json, played.json` | Card effects written, asked for and marked | `neue-pages/src/effects/mod.rs` |
| `effects/goldfish/*.json` | A deck's opening hands tried, and what came of them | `neue-pages/src/effects/goldfish.rs` |
| `effects/mapper/*/presets.json` | The boards a person asked for, and how they weigh them | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/*.json` | Boards the Mapper found, its runs and its stress suites | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/train/` | The Mapper's training on this computer | `neue-pages/src/mapper/training.rs` |
| `shootout/*/` | Hands judged, rubrics, readings and card against card | `neue-pages/src/shootout/mod.rs` |
| `deckversions/*/*.json` | A deck's earlier versions | `neue-pages/src/library.rs` |
| `custom-art/` | The person's own card pictures | `neue-pages/src/own_art.rs` |
| `companion/match.json` | The Duel Companion's match | `neue-host/src/companion.rs` |
| `backups/*.nmtbackup` | Backups, and the version last seen | `neue-pages/src/backups.rs` |
| `backups/unread/` | Stored documents that did not read, kept whole | `neue-pages/src/library.rs` |
| `sync/state.json, seen.json, place.txt` | What this device last sent and took | `neue-pages/src/sync/memory.rs` |
| `site/site.json` | Where the guide is published | `neue-pages/src/site.rs` |
| `banlists/*.json` | Banlists by date, and where cards were printed | `neue-pages/src/banlists.rs` |
| `field/latest.json, archive/` | Tournament lists last read | `neue-pages/src/field.rs` |
| `logs/neue.log` | What the app did, a line at a time | `neue-host/src/log.rs` |
| `crash.txt, last-crash.txt` | The last crash | `neue-host/src/crash.rs` |
| `crashes/` | Every crash kept | `neue-host/src/crash.rs` |

## Made again when missing

| Path | What it holds |
| --- | --- |
| `ai/cache/` | Pages Ai looked up |
| `fxcache/` | Tests of those effects |
| `card-art/, card-art-hd/` | Card pictures |
| `voice/ggml-*.bin` | The speech model |

## This device's own workings, nothing to move

| Path | What it holds |
| --- | --- |
| `cli-run/` | Where the command-line apps run |
| `updates/class-archive.json, class-archive-off` | The JVM's archive of the app: nothing the Rust app has |
| `asked-export.txt in the APK's cache` | An export while Android asks where it goes, for an app closed meanwhile |
