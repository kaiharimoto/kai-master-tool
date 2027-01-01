# Every store the app keeps

Written by a test from `rust/crates/neue-store/tests/stores.txt`, and held to it: **do not edit it by hand**. After a change to the list:
`NEUE_ANSWERS_WRITE=1 cargo test -p neue-pages --lib stores_page`.

A path is under the app's data folder, and `*` is a deck's, a conversation's or another thing's own id. *Synced* is whether the person's other
devices have it, *Backup* whether a `.nmtbackup` holds it: a backup was made and the sync's own rule asked. *In part* is that it goes by the file:
what is a device's own stays there. A key or a token is in neither.

## What the app keeps

| Path | What it holds | Synced | Backup | Opened in |
| --- | --- | --- | --- | --- |
| `kai_master_tool.db` | Decks, the card pool and the settings documents | decks, webs, Prep and settings | decks, webs, Prep and settings | `neue-store/src/schema.rs` |
| `ai/MEMORY.md, USER.md, SOUL.md` | What Ai remembers, and who it is | yes | yes | `neue-pages/src/tools/memory.rs` |
| `ai/decks/*.md, ai/webs/*.md, ai/guides/*.md` | Ai's notes on a deck, on a web, and its guide | yes | yes | `neue-pages/src/tools/memory.rs` |
| `ai/guides/*.book.json` | The reader's guide | yes | yes | `neue-pages/src/reader/page.rs` |
| `ai/guides/*.notes.json` | The person's marks on a guide, and private reviews | yes | yes | `neue-pages/src/reader/shelf.rs` |
| `ai/guides/*.suggestions.json` | The person's suggestions to a guide's writer | yes | yes | `neue-pages/src/reader/suggestions.rs` |
| `ai/remembered/*/*.json` | Which entries of its memory Ai wrote by itself, of which chat and when | yes | yes | `neue-pages/src/ai/marks.rs` |
| `ai/guide-recovery/*/*.json` | A guide as it stood before two devices' edits were joined | yes | yes | `neue-core/src/sync/sync.rs` |
| `ai/sessions/*.json` | Conversations with Ai | yes | yes | `neue-ai/src/talks.rs` |
| `ai/images/` | Pictures shown to Ai in a conversation | yes | yes | `neue-ai/src/talks.rs` |
| `ai/skills/*/SKILL.md` | Skills written for Ai | yes | yes | `neue-pages/src/tools/memory.rs` |
| `ai/better/skills/*/*.json` | Every text a skill of Ai's has had | yes | yes | `neue-pages/src/ai/skill_files.rs` |
| `ai/brain/*/chapters.json` | A guide's chapters as they were before Ai wrote over them | no | no | `neue-pages/src/tools/guide.rs` |
| `ai/reports/*.json` | Fine Tuning's reports | yes | yes | `neue-pages/src/tools/memory.rs` |
| `ai/evidence/*.json` | The proof behind each number in a guide | yes | yes | `neue-pages/src/tools/memory.rs` |
| `ai/evals/*.json` | Test scores | yes | yes | `neue-pages/src/ai/exams.rs` |
| `ai/playbooks/*.json, *.md` | What Ai knows of a deck, play by play, with the same in words beside it | yes | yes | `neue-pages/src/playbooks.rs` |
| `ai/exams/` | Ai's exams on a course's author | yes | yes | `neue-pages/src/ai/course/studies.rs` |
| `ai/goals/*.json` | What is being worked towards for a deck: each goal, what proves it, what was tried and why it was dropped | yes | yes | `neue-pages/src/goals.rs` |
| `ai/proposals/*.json` | Changes to a deck that Ai proposed | yes | yes | `neue-pages/src/tools/edits.rs` |
| `ai/rules/*.json` | What Ai is not to write again, made of its mistakes | yes | yes | `neue-pages/src/lint.rs` |
| `ai/predictions.json` | Chances Ai gave, and how they came out | yes | yes | `neue-pages/src/tools/predict.rs` |
| `ai/feedback.jsonl` | Good, not good and not now | yes | yes | `neue-pages/src/ai/feedback.rs` |
| `ai/questions/*.json` | What Ai asked and waits for the person's yes or no on, and their answers | yes | yes | `neue-pages/src/tray/mod.rs` |
| `ai/nights/*/*.json` | What a night of Ai's work came to for a deck | yes | yes | `neue-ai/src/nights.rs` |
| `ai/traces/*.jsonl` | What each run of Ai did and cost | no | no | `neue-ai/src/traces.rs` |
| `ai/brain/*/` | Sleep's marks, archive and records | in part | in part | `neue-ai/src/sleep/mod.rs` |
| `ai/brain/*.checks.json` | The brain's own checks | no | no | `neue-pages/src/tools/brain.rs` |
| `ai/brain/*/hypotheses.json` | What the app is testing of a deck's games | no | no | `neue-pages/src/tools/brains.rs` |
| `ai/brain/nights.json` | Whether a deck's nights are on, on this device | no | no | `neue-pages/src/ai/nights.rs` |
| `ai/brain/*/admitted.json` | Which of Ai's code this device let in | no | no | `neue-pages/src/tools/code/library.rs` |
| `ai/brain/*/playbook-series.json` | The playbook tried in games | no | no | `neue-pages/src/ai/playbook_series.rs` |
| `ai/code/*/` | Ai's own code, by package, and what it read | yes | yes | `neue-pages/src/tools/code/library.rs` |
| `ai/courses/*/` | A course studied: its plan, pages, notes, replays and pictures | no | yes | `neue-pages/src/ai/course/studies.rs` |
| `ai/courses/pace.txt` | How fast the study reads pages | no | yes | `neue-pages/src/study/engine.rs` |
| `ai/replays/` | The person's own DuelingBook replays | yes | yes | `neue-pages/src/ai/course/replays.rs` |
| `ai/seminars/*/*.json` | A deck taught aloud, on one clock | yes | yes | `neue-pages/src/seminars/files.rs` |
| `ai/crews/*/` | A crew's log, its agents' conversations and what they wrote, the goal it works on, and when old ones were last looked for | no | no | `neue-ai/src/crews/reviews.rs` |
| `ai/crewhistory/*/*.json, ai/crewhistory/ended-*.jsonl` | Crews that ended, for the other devices, and a line of each that was cleared | yes | yes | `neue-ai/src/crews/running.rs` |
| `ai/crews/clearing.json` | When this device last looked for crews long over | no | no | `neue-operator/src/tools/runs.rs` |
| `ai/schedules.json` | Work set to start by itself | yes | yes | `neue-pages/src/ai/memory.rs` |
| `ai/swarm/*/` | Heavy Swarm's campaigns: drafts, gates and the journal, and `day-stop.json`: the amount a day at which one stops | no | in part | `neue-ai/src/swarm/mod.rs` |
| `ai/swarm/desk.lock` | Held by the one app that runs campaigns | no | no | `neue-ai/src/swarm/files.rs` |
| `ai/run/` | This device's own: schedules confirmed, routes seen, minutes a phone may use, what is half written to Ai (`unsent.json`, the same in both apps), and what is half written in a dialog, whether it is kept awake while a swarm works, which goals were set here, what the answers to its questions did, how far its nights were told, which versions of the skills it wrote, and whether what is weak is shown | no | no | `neue-ai/src/crews/start.rs` |
| `ai/remote/started.json` | What paired phones started here of late, so that a second press begins nothing twice | no | no | `neue-ai/src/remote/desk.rs` |
| `secrets/` | Keys and tokens: Ai's, sync's, the site's, the Lounge's | no | no | `neue-store/src/secrets.rs` |
| `duel/current.json` | The duel in play | no | yes | `neue-pages/src/pages/duel/duels.rs` |
| `duel/logged.txt` | The practice game last logged from the duel in play | no | yes | `neue-pages/src/pages/duel/records.rs` |
| `duel/lines.txt` | Lines typed lately at the table | yes | yes | `neue-pages/src/pages/duel/spotlight.rs` |
| `duel/rulings.json` | The table's house rulings | yes | yes | `neue-pages/src/pages/duel/duels.rs` |
| `duel/replays/*.json` | Replays | yes | yes | `neue-pages/src/pages/duel/replays.rs` |
| `duel/records/*.json` | Duels finished, and who won | yes | yes | `neue-pages/src/pages/duel/records.rs` |
| `duel/combos/*.json` | Combos recorded for a deck | yes | yes | `neue-pages/src/pages/duel/combos.rs` |
| `duel/coach/*.json` | Replays reviewed | yes | yes | `neue-pages/src/pages/duel/reviews.rs` |
| `duel/series/*.json` | Two versions of a deck played against each other | yes | yes | `neue-pages/src/mapper/series.rs` |
| `duel/search/value-*.json` | Versions of the app's own player | yes | yes | `neue-pages/src/ai/ladder.rs` |
| `duel/ladder.json` | The app's own players, rated | yes | yes | `neue-pages/src/ai/ladder.rs` |
| `duel/puzzles/*.json` | Positions saved as puzzles | yes | yes | `neue-pages/src/mapper/puzzles.rs` |
| `duel/net/current.json` | A table open to another device, for an app that ends in the middle of its duel; this device's own, and Rust alone | no | no | `neue-pages/src/pages/duel/net_again.rs` |
| `duel/net/seat-*.txt` | The seat held at somebody's table | no | no | `neue-pages/src/pages/duel/net.rs` |
| `duel-here/cover.json` | Whether the table is covered as it turns between two people at one screen; this device's own, and Rust alone | no | no | `neue-pages/src/pages/duel/cover.rs` |
| `effects/*.js, *.json, asked.json, played.json` | Card effects written, asked for and marked | yes | yes | `neue-pages/src/effects/mod.rs` |
| `effects/goldfish/*.json` | A deck's opening hands tried, and what came of them | yes | yes | `neue-pages/src/effects/goldfish.rs` |
| `effects/mapper/*/presets.json` | The boards a person asked for, and how they weigh them | yes | yes | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/*.json` | Boards the Mapper found, its runs and its stress suites | yes | yes | `neue-pages/src/mapper/mod.rs` |
| `effects/mapper/*/train/` | The Mapper's training on this computer | no | no | `neue-pages/src/mapper/training.rs` |
| `shootout/*/` | Hands judged, rubrics, readings and card against card | yes | yes | `neue-pages/src/shootout/mod.rs` |
| `deckversions/*/*.json` | A deck's earlier versions | yes | yes | `neue-pages/src/library.rs` |
| `custom-art/` | The person's own card pictures | yes | yes | `neue-pages/src/own_art.rs` |
| `guide-art/*.zip` | A guide's own covers | with its guide | no | `neue-store/src/guide_art.rs` |
| `present/*.json, media/` | Presentations and their pictures | yes | yes | `neue-pages/src/present/files.rs` |
| `present/*/takes/` | Recordings: the camera, the sound and what happened | no | no | `neue-pages/src/present/takes.rs` |
| `world/*/` | Ai's worlds: files, desk, boards, apps and log | yes | yes | `neue-pages/src/world/files.rs` |
| `prep/next-round.json` | Who the next round of an event is against, on this device alone; gone once it is written down | no | no | `neue-core/src/prep/next_round.rs` |
| `companion/match.json` | The Duel Companion's match | no | no | `neue-host/src/companion.rs` |
| `seminar-audio/*/` | The sound of a seminar, and one not finished | no | no | `neue-pages/src/seminars/files.rs` |
| `lab/` | Trials of Ai's own workings | no | no | `neue-pages/src/lab/files.rs` |
| `backups/*.nmtbackup` | Backups, the version last seen, and the one a backup is owed from | no | no | `neue-pages/src/backups.rs` |
| `backups/unread/` | Stored documents that did not read, kept whole | no | no | `neue-pages/src/library.rs` |
| `sync/state.json, seen.json, place.txt, copies.txt, folders.json` | What this device last sent and took | no | no | `neue-pages/src/sync/memory.rs` |
| `sync/kept/` | The older of two versions of a file that two devices changed | no | no | `neue-pages/src/sync/items.rs` |
| `site/site.json` | Where the guide is published | no | no | `neue-pages/src/site.rs` |
| `lounge/rooms/*.room` | The duels on in the Lounge's rooms, sealed, for the next opening after a crash; gone with the duel | no | no | `neue-pages/src/lounge/host/kept.rs` |
| `lounge/members.json, decks/` | Who has played at the Lounge, and the decks they left | no | no | `neue-pages/src/lounge/host.rs` |
| `lounge/brought/*.json` | What each of those decks was as it was brought, and when | no | no | `neue-pages/src/lounge/host/brought.rs` |
| `recovered/*.ydkx` | A deck nobody had saved, as the app closed or started again | no | no | `neue-host/src/guard.rs` |
| `banlists/*.json` | Banlists by date, and where cards were printed | no | no | `neue-pages/src/banlists.rs` |
| `field/latest.json, archive/` | Tournament lists last read | no | no | `neue-pages/src/field.rs` |
| `logs/neue.log` | What the app did, a line at a time | no | no | `neue-host/src/log.rs` |
| `crash.txt, last-crash.txt` | The last crash | no | no | `neue-host/src/crash.rs` |
| `crashes/` | Every crash kept | no | no | `neue-host/src/crash.rs` |
| `operator/log.jsonl, inbox.jsonl, channel.json, ...` | What Claude did at this desk, and what was said | no | no | `neue-operator/src/inbox.rs` |
| `operator/tunnel.txt` | Which tunnel program the app began, so that the next start can end one left running | no | no | `neue-app/src/left_tunnel.rs` |

## Read where it is met, and written by nothing here yet

| Path | What it holds | Synced | Backup | Opened in |
| --- | --- | --- | --- | --- |
| `ai/remote/devices.json, desk.json, mail-*` | Phones paired with this computer | no | no | `neue-core/src/ai/remote/remote_devices.rs` |
| `updates/notes.json` | The notes of the releases read | no | no | `neue-core/src/crash/crash_status.rs` |

## Made again when it is missing

| Path | What it holds | Synced | Backup | Opened in |
| --- | --- | --- | --- | --- |
| `ai/cache/` | Pages Ai looked up | no | no |  |
| `fxcache/` | Tests of those effects | no | no |  |
| `card-art/, card-art-hd/` | Card pictures | no | no |  |
| `voice/ggml-*.bin` | The speech model | no | no |  |

## A device's own workings

| Path | What it holds | Synced | Backup | Opened in |
| --- | --- | --- | --- | --- |
| `neue.open` | Where a second start asks the open app for its window | no | no |  |
| `cli-run/` | Where the command-line apps run | no | no |  |
| `updates/class-archive.json, class-archive-off` | The JVM's archive of the app: nothing the Rust app has | no | no |  |
| `operator/spare` | Room kept aside, for what has to be written when the disk is full | no | no |  |
| `operator/unkept` | What could not be kept as the app went, said by how long the file is | no | no |  |
| `asked-export.txt in the APK's cache` | An export while Android asks where it goes, for an app closed meanwhile | no | no |  |

## The Kotlin app's, which this one leaves as it is and does not read

| Path | What it holds | Synced | Backup | Opened in |
| --- | --- | --- | --- | --- |
| `neue.lock` | Held while the app is open | no | no |  |
| `ai/credentials.*, ai/run/ (before 1.0.99)` | The keys' and the command-line apps' old places | no | no |  |
| `browser/` | The course study's browser, with its logins | no | no |  |
| `updates/neue-master-tool-*` | The installers kept to go back with, and their scripts | no | no |  |
| `operator/alive.json, update.log, quit` | What the old app's update script waits for ([R8](../rust/R8.md)) | no | no |  |
| `operator/keep-running.*, the Startup folder's .vbs, LaunchAgents/*.plist` | Keep Neue running, and start it at log-in | no | no |  |
