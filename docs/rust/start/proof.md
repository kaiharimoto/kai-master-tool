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

## A third stranger

On 31 December 2026, in a copy `switched.sh` had made: *Mute* while a take records (no. 119 of the improvements), by the pages alone. **They were enough**: a
word, a key, its tests, four states drawn and the kept answers, with nobody asked. Read, written and checked in an hour, most of it the checks. The
kit's page warned of the one fault (a row that fits a desk is cut on a phone: the bar was), and the whole of `parity` named the two lanes. What was missing:

| Where | What | Now |
| --- | --- | --- |
| Present | Nothing of the recording bar, the devices, the camera and the microphone but "FFmpeg run beside the app" | The files, and *Add something to a show or to a take* |
| Present | A take's pictures are in `fixtures/ui/takes/`, which the line that finds a page's pictures does not | Said in both places |
| `docs/present/RECORDING.md` | Present's page sends there, and every path in it was the Kotlin app's | A table of the Rust app's |
| A key | The person's alone: Ai was told to move "with `duel_act`" when it asked for *Mute*, and `tools_law` was red | Said where the words are |
| A key | The palette's rows of a page are in the page, not in `commands.rs`; `desk-menu-bar` moves with every key; `ai-catalogue` only with one that Ai may run | Said |
| The first page | Nothing said that a key is in the builder's page, whatever page it is for | Said |
| Kept answers | A state added to a `shots.json` that nobody drew passes without a word where the folder has no test for it (`takes`) | `neue-pages --test every_picture` asks it of every folder |
| `switched.sh` | Its head did not say that `fixtures/whole/` comes first, or how to try it without | Said |

## A fourth, on the joined tree

On 31 December 2026: a stranger had met other people's dice that waited for Tab, with nothing saying so (LATER 66). Built by the pages alone in an hour, half of
it builds: the words and the way there, a test on three forms, two states drawn. Done by the one who had written the pages that afternoon, so it says less
than a real stranger would. **The way through held**: the duel's page named the file, `every_press`, `screen_reader` and `every_picture` passed at the first try,
and a picture showed what no test did, an action standing further in than the words over it. What was missing:

| Where | What | Now |
| --- | --- | --- |
| The kit | That an action in a column has to be put flush by hand | Said |
| Duel | What to do where one seat's eyes leave something waiting for the other | Said |
| The first page | `w.has` finds what can be pressed, and not every name. And that `target` had filled the disk: 21 GB of it was of no use to anybody | Said |
| Before the switch alone | `NEUE_ANSWERS_WRITE=1` refuses a picture while Kotlin still writes them. An empty `fixtures/SWITCHED`, taken away again after, is what the switch leaves there | Here, since the day after has it |
| `docs/rust/LATER.md` | Four rows it calls open (30 to 33) were built already: whoever takes one from there looks first with `git log --grep` and at the page itself | Here |

## The day's scripts, from the first to the last

On 31 December 2026 the lead ran them on the line's own tree of that afternoon (`3a02eff797`), one after the other, on Linux with four cores: Kotlin's last whole games kept, `switched.sh`, format, clippy, every test (80 programs' groups, 6,851 tests), every lane, the
notices, the packages' rules and `true-words.sh --do-it`. **Each ended well at the first time of asking.** Two and a half hours, two of them the tests. `true-words.sh` drew 63 pictures again, and what moved in those that were looked at is what should: the places in Settings are called by their own names ("Settings ›
Data & offline › Device sync" for "Settings › Sync"), and no grey box stands over a face any more. The commits were thrown away. What the day still has that this had not: GitHub's own runs on the switched tree (they go on the joined tree since 31 December), and kai.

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
