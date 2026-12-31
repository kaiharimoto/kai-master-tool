# Every store the Kotlin app keeps

Written by `cargo xtask stores` from the Kotlin source and `rust/crates/xtask/src/stores.txt`. Do not edit it by hand.
`cargo xtask stores --check` fails when Kotlin gains or loses a file nobody has placed, and when what a row says of
the Rust side is no longer there. A path is under the app's data folder, `*` is a deck's, a conversation's or
another thing's own id.

**Before the switch, the first two tables are empty, or each row left in them is carried untouched and said so**
([R8](../rust/R8.md), step 2).

| | Stores |
| --- | ---: |
| The Rust app cannot read these yet | 6 |
| The format is ported, and nothing in the app opens the file yet | 2 |
| The Rust app opens these | 85 |
| Made again when missing | 4 |
| This device's own workings, nothing to move | 4 |

## The Rust app cannot read these yet

| Path | What it holds |
| --- | --- |
| `neue.lock` | Held while the app is open |
| `ai/credentials.*, ai/run/ (before 1.0.99)` | The keys' and the command-line apps' old places |
| `browser/` | The course study's browser, with its logins |
| `updates/neue-master-tool-*` | The installers kept to go back with, and their scripts |
| `operator/alive.json, update.log, quit` | What the old app's update script waits for ([R8](../rust/R8.md)) |
| `operator/keep-running.*, the Startup folder's .vbs, LaunchAgents/*.plist` | Keep Neue running, and start it at log-in |

## The format is ported, and nothing in the app opens the file yet

| Path | What it holds | In Rust |
| --- | --- | --- |
| `ai/remote/devices.json, desk.json, mail-*` | Phones paired with this computer | `neue-core/src/ai/remote/remote_devices.rs` |
| `updates/notes.json` | The notes of the releases read | `neue-core/src/crash/crash_status.rs` |

## The Rust app opens these

| Path | What it holds | In Rust |
| --- | --- | --- |
| `kai_master_tool.db` | Decks, the card pool and the settings documents | `neue-store/src/schema.rs` |
| `ai/MEMORY.md, USER.md, SOUL.md` | What Ai remembers, and who it is | `neue-pages/src/tools/memory.rs` |
| `ai/decks/*.md, ai/webs/*.md, ai/guides/*.md` | Ai's notes on a deck, on a web, and its guide | `neue-pages/src/tools/memory.rs` |
| `ai/guides/*.book.json` | The reader's guide | `neue-pages/src/reader/page.rs` |
| `ai/guides/*.notes.json` | The person's marks on a guide, and private reviews | `neue-pages/src/reader/shelf.rs` |
| `ai/guides/*.suggestions.json` | The person's suggestions to a guide's writer | `neue-pages/src/reader/suggestions.rs` |
| `ai/sessions/*.json` | Conversations with Ai | `neue-ai/src/talks.rs` |
| `ai/images/` | Pictures shown to Ai in a conversation | `neue-ai/src/talks.rs` |
| `ai/skills/*/SKILL.md` | Skills written for Ai | `neue-pages/src/tools/memory.rs` |
| `ai/better/skills/*/*.json` | Every text a skill of Ai's has had | `neue-pages/src/ai/skill_files.rs` |
| `ai/brain/*/chapters.json` | A guide's chapters as they were before Ai wrote over them | `neue-pages/src/tools/guide.rs` |
| `ai/reports/*.json` | Fine Tuning's reports | `neue-pages/src/tools/memory.rs` |
| `ai/evidence/*.json` | The proof behind each number in a guide | `neue-pages/src/tools/memory.rs` |
| `ai/evals/*.json` | Test scores | `neue-pages/src/ai/exams.rs` |
| `ai/playbooks/*.json` | What Ai knows of a deck, play by play, with the same in words beside it | `neue-pages/src/playbooks.rs` |
| `ai/exams/` | Ai's exams on a course's author | `neue-pages/src/ai/course/studies.rs` |
| `ai/goals/*.json` | What is being worked towards for a deck: each goal, what proves it, what was tried and why it was dropped | `neue-pages/src/goals.rs` |
| `ai/proposals/*.json` | Changes to a deck that Ai proposed | `neue-pages/src/tools/edits.rs` |
| `ai/rules/*.json` | What Ai is not to write again, made of its mistakes | `neue-pages/src/lint.rs` |
| `ai/predictions.json` | Chances Ai gave, and how they came out | `neue-pages/src/tools/predict.rs` |
| `ai/feedback.jsonl` | Good, not good and not now | `neue-pages/src/ai/feedback.rs` |
| `ai/questions/*.json` | What Ai asked and waits for the person's yes or no on, and their answers | `neue-pages/src/tray/mod.rs` |
| `ai/nights/*/*.json` | What a night of Ai's work came to for a deck | `neue-ai/src/nights.rs` |
| `ai/traces/*.jsonl` | What each run of Ai did and cost | `neue-ai/src/traces.rs` |
| `ai/brain/*/` | Sleep's marks, archive and records | `neue-ai/src/sleep/mod.rs` |
| `ai/brain/*.checks.json` | The brain's own checks | `neue-pages/src/tools/brain.rs` |
| `ai/brain/*/hypotheses.json` | What the app is testing of a deck's games | `neue-pages/src/tools/brains.rs` |
| `ai/brain/*/admitted.json` | Which of Ai's code this device let in | `neue-pages/src/tools/code/library.rs` |
| `ai/brain/*/playbook-series.json` | The playbook tried in games | `neue-pages/src/ai/playbook_series.rs` |
| `ai/code/*/` | Ai's own code, by package, and what it read | `neue-pages/src/tools/code/library.rs` |
| `ai/courses/*/` | A course studied: its plan, pages, notes, replays and pictures | `neue-pages/src/ai/course/studies.rs` |
| `ai/courses/pace.txt` | How fast the study reads pages | `neue-pages/src/study/engine.rs` |
| `ai/replays/` | The person's own DuelingBook replays | `neue-pages/src/ai/course/replays.rs` |
| `ai/seminars/*/*.json` | A deck taught aloud, on one clock | `neue-pages/src/seminars/files.rs` |
| `ai/crews/*/` | A crew's log, its agents' conversations and what they wrote, (Rust alone) the goal it works on, and (Rust alone) when old ones were last looked for | `neue-ai/src/crews/reviews.rs` |
| `ai/crewhistory/*/*.json` | Crews that ended, for the other devices, and (Rust alone) `ended-*.jsonl`: a line of each that was cleared | `neue-ai/src/crews/running.rs` |
| `ai/schedules.json` | Work set to start by itself | `neue-pages/src/ai/memory.rs` |
| `ai/swarm/*/` | Heavy Swarm's campaigns: drafts, gates and the journal, and (Rust alone) `day-stop.json`: the amount a day at which one stops | `neue-ai/src/swarm/mod.rs` |
| `ai/swarm/desk.lock` | Held by the one app that runs campaigns | `neue-ai/src/swarm/files.rs` |
| `ai/run/` | This device's own: schedules confirmed, routes seen, minutes a phone may use, what is half written to Ai (`unsent.json`, the same in both apps), and (Rust alone) whether it is kept awake while a swarm works, which goals were set here, what the answers to its questions did, how far its nights were told, which versions of the skills it wrote, and whether what is weak is shown | `neue-ai/src/crews/start.rs` |
| `secrets/` | Keys and tokens: Ai's, sync's, the site's, the Lounge's | `neue-store/src/secrets.rs` |
| `duel/current.json` | The duel in play | `neue-pages/src/pages/duel/duels.rs` |
| `duel/logged.txt` | The practice game last logged from the duel in play | `neue-pages/src/pages/duel/records.rs` |
| `duel/lines.txt` | Lines typed lately at the table | `neue-pages/src/pages/duel/spotlight.rs` |
| `duel/rulings.json` | The table's house rulings | `neue-pages/src/pages/duel/duels.rs` |
| `duel/replays/*.json` | Replays | `neue-pages/src/pages/duel/replays.rs` |
| `duel/records/*.json` | Duels finished, and who won | `neue-pages/src/pages/duel/records.rs` |
| `duel/combos/*.json` | Combos recorded for a deck | `neue-pages/src/pages/duel/combos.rs` |
| `duel/coach/*.json` | Replays reviewed | `neue-pages/src/pages/duel/reviews.rs` |
| `duel/series/*.json` | Two versions of a deck played against each other | `neue-pages/src/mapper/series.rs` |
| `duel/search/value-*.json` | Versions of the app's own player | `neue-pages/src/ai/ladder.rs` |
| `duel/ladder.json` | The app's own players, rated | `neue-pages/src/ai/ladder.rs` |
| `duel/puzzles/*.json` | Positions saved as puzzles | `neue-pages/src/mapper/puzzles.rs` |
| `duel/net/current.json` | A table open to another device, for an app that ends in the middle of its duel; this device's own, and Rust alone | `neue-pages/src/pages/duel/net_again.rs` |
| `duel/net/seat-*.txt` | The seat held at somebody's table | `neue-pages/src/pages/duel/net.rs` |
| `effects/*.js, asked.json, played.json` | Card effects written, asked for and marked | `neue-pages/src/effects/mod.rs` |
| `effects/goldfish/*.json` | A deck's opening hands tried, and what came of them | `neue-pages/src/effects/goldfish.rs` |
| `effects/mapper/*/presets.json` | The boards a person asked for, and how they weigh them | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/*.json` | Boards the Mapper found, its runs and its stress suites | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/train/` | The Mapper's training on this computer | `neue-pages/src/mapper/training.rs` |
| `shootout/*/` | Hands judged, rubrics, readings and card against card | `neue-pages/src/shootout/mod.rs` |
| `deckversions/*/*.json` | A deck's earlier versions | `neue-pages/src/library.rs` |
| `custom-art/` | The person's own card pictures | `neue-pages/src/own_art.rs` |
| `guide-art/*.zip` | A guide's own covers | `neue-store/src/guide_art.rs` |
| `present/*.json, media/` | Presentations and their pictures | `neue-pages/src/present/files.rs` |
| `present/*/takes/` | Recordings: the camera, the sound and what happened | `neue-pages/src/present/takes.rs` |
| `world/*/` | Ai's worlds: files, desk, boards, apps and log | `neue-pages/src/world/files.rs` |
| `companion/match.json` | The Duel Companion's match | `neue-host/src/companion.rs` |
| `seminar-audio/*/` | The sound of a seminar, and one not finished | `neue-pages/src/seminars/files.rs` |
| `lab/` | Trials of Ai's own workings | `neue-pages/src/lab/files.rs` |
| `backups/*.nmtbackup` | Backups, the version last seen, and the one a backup is owed from | `neue-pages/src/backups.rs` |
| `backups/unread/` | Stored documents that did not read, kept whole | `neue-pages/src/library.rs` |
| `sync/state.json, seen.json, place.txt, copies.txt, folders.json` | What this device last sent and took | `neue-pages/src/sync/memory.rs` |
| `sync/kept/` | The older of two versions of a file that two devices changed | `neue-pages/src/sync/items.rs` |
| `site/site.json` | Where the guide is published | `neue-pages/src/site.rs` |
| `lounge/rooms/*.room` | The duels on in the Lounge's rooms, sealed, for the next opening after a crash; gone with the duel | `neue-pages/src/lounge/host/kept.rs` |
| `lounge/members.json, decks/` | Who has played at the Lounge, and the decks they left | `neue-pages/src/lounge/host.rs` |
| `recovered/*.ydkx` | A deck nobody had saved, as the app closed or started again | `neue-host/src/guard.rs` |
| `banlists/*.json` | Banlists by date, and where cards were printed | `neue-pages/src/banlists.rs` |
| `field/latest.json, archive/` | Tournament lists last read | `neue-pages/src/field.rs` |
| `logs/neue.log` | What the app did, a line at a time | `neue-host/src/log.rs` |
| `crash.txt, last-crash.txt` | The last crash | `neue-host/src/crash.rs` |
| `crashes/` | Every crash kept | `neue-host/src/crash.rs` |
| `operator/log.jsonl, inbox.jsonl, channel.json, ...` | What Claude did at this desk, and what was said | `neue-operator/src/inbox.rs` |
| `operator/tunnel.txt` | Which tunnel program the app began, so that the next start can end one left running | `neue-app/src/left_tunnel.rs` |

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
| `neue.open` | Where a second start asks the open app for its window |
| `cli-run/` | Where the command-line apps run |
| `updates/class-archive.json, class-archive-off` | The JVM's archive of the app: nothing the Rust app has |
| `asked-export.txt in the APK's cache` | An export while Android asks where it goes, for an app closed meanwhile |
