# The pages, tried

Three small things were added on a branch that was thrown away, with only `CLAUDE.md` and `areas/` to go by and Kotlin's exporter taken out, as on
the day after the switch: a setting that syncs (Deck ages), a tool of Ai's that only reads (`deck_ages`), and a key with its palette row
(Ctrl Shift C, the decklist as text). Tried by the one who wrote the pages, so it finds what they leave out better than what they say badly.

**What went right at the first try**: all three were written, built and worked by the steps as they stood. `neue-core`'s `sync` and `ai_tools`,
and `neue-pages`' `tools_law`, `window_ways` and `decks` passed without a second look.

## Where the pages left one guessing

| Where | What was missing | Now |
| --- | --- | --- |
| Kept answers | `--write` did not exist: once Kotlin's exporter goes, no answer could be changed | Built (`neue-parity/src/rewrite.rs`) |
| Kept answers | Hundreds of changed lines, and no way to tell whether they were meant | `--write` says each kind of change once, with its count |
| Which lanes | The pages named some, and missed `crew-claims`, `desk-menu-bar`, `sync-items`, `stored-schema` | Run all, then write the ones named. The areas say what to expect |
| Where in a list | A key in the middle of `ALL` moved 581 answers in place of 93; a tool in the middle 137 in place of 7 | New rows go at the end |
| `stored-docs` | 928 answers moved by one setting, each a sum: nothing to read | `--words`, before the change |
| A case of one's own | How to ask a lane something new | `"expect":null` |
| Setting | Two lists in `--test settings` take the row, not one | Both named |
| Setting, key | A picture moves (`settings_shots`, `frame`) and nothing could draw the new one | Built: `NEUE_ANSWERS_WRITE=1` |
| Tool, setting | Four conversations in `--test tools` move (`agent_roles`, `context_status` twice, `get_settings`) | Said, and written the same way |
| Tests to run | "The tests of the crates you touched" takes tens of minutes in `neue-pages` and `neue-lanes` | The area's page names them |

## A second stranger

Another session stored something new, the history of a guide's review, by the pages alone (`rust-work/r67c`, 25 December 2026). It worked, and every
kept answer agreed at the end with no Kotlin. What it had to guess (which files are read strictly, how an older build joins a new key, how a
lane's new question is written) is in the pages now. Still nowhere: a way to try a new document on an older build, since `cargo xtask kept`
asks the other way round.

## The day of the switch, walked

On 26 December 2026, on a copy, by [the pages](README.md#the-day-step-by-step) alone: Kotlin's last games, both scripts with their checks, and then a first
feature (no. 118 of the improvements: Shootout says which card looks best before anything is called) up to the push. What was missing:

| Where | What | Now |
| --- | --- | --- |
| The day itself | Nothing said who begins it, by which words, or whether 2.0.0 is released before the tree is switched | [Step by step](README.md#the-day-step-by-step) |
| `cargo test --workspace` | Both scripts ask for it. It filled a disk with 46 GB free, and needs some 90 | `tools/release/every-test.py`, a handful of programs at a time |
| **The steps of seven pages and of the builder** (`fixtures/pages/`, `fixtures/builder/`) | Only Kotlin could write them: one new sentence on Shootout moved 36 lines, and the test would have stayed red for good. Not on the list of what had no writer | Built: `NEUE_ANSWERS_WRITE=1` with the page's own test |
| A page's pictures | Which test holds them: Shootout's are in `webs_shots` | Said, with the line that finds it |
| A new public function | "A unit test beside it is as good a reason as any": the test refuses that | What it does take |
| The old `CLAUDE.md` | A page said to keep it, and nothing did | `switched.sh` keeps it as `docs/classic/CLAUDE-kotlin.md` |
| `README.md`, `CONTRIBUTING.md` | They sent whoever comes to the Kotlin app for 30 days more | `switched.sh` says over both where the app is |
| `whole-games.sh` | "A quarter of an hour": it took 23 minutes, and says nothing for the last twenty | Said |

Not walked: whatever needs GitHub or kai. Those steps are marked in the list.

## What needs no Kotlin and holds the most

- **Whole duels**: `cargo run --release -p xtask -- duel-gate` plays 1,000 duels between the app's own players, each again at a Lounge table, and has to
  come to the print Kotlin did (`fixtures/duel-evening/prints.txt`): 19 minutes on four threads, `--to 400` for about 8. Each log is
  held to the game's own rules too, read from the log alone: Normal Summons, Tributes, once a turn, Spell Speeds, attacks, battle, draws and
  phases. What breaks one and is known stands in `known` in `xtask/src/duel.rs`, by its bug's number; anything else is red. With `--hands`, 1,000
  tables of any verb on any card, undone, made again and replayed: half a minute.
- **Sync against real WebDAV servers**: `webdav-servers.sh` begins four on this machine alone (WsgiDAV, rclone, Apache's, and the part Nextcloud answers
  with) and runs a command beside them. It stands in `tools/rewrite/`, and in `tools/walk/` once `app/` is gone. Its head says what it needs: Linux,
  root and some packages. By hand, whenever `neue-core`'s WebDAV store or `neue-net`'s carrier changes: `neue-net --test webdav_servers -- --ignored`.

## What a loaded machine does

- Kotlin's drawing tests, run again and again with six busy loops on four cores: `PageWidthTest`'s
  `everyDeckOfALargeLibraryCanBeBroughtIntoAWeb` failed 23 of 61 and `everyWebOfALongListCanBeOpened` 4 of 61, because the webs were read a second
  time after the test had made its own; 0 of 174 each once they are read once (25 December).
