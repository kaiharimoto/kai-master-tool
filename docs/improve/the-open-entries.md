# The open entries of IMPROVEMENTS, held against the tree

By improve-a, 1 January 2027, at the joined tree `8a6c809e28` with improve-a's series on it. Every entry under *Open* in
[IMPROVEMENTS](../IMPROVEMENTS.md) is in one of the lists below. **Nothing was run for this**: *built* means that the code or its test is there and
was looked up, by its place. Paths without a folder in front are under `rust/crates/`. The lead lays this; IMPROVEMENTS itself is not touched here.

**In short, of 107 entries:** 17 still ask for something, of which one (39) shows a person nothing and needs nobody's yes. Five more have a rest that I would
strike (11, 24, 27, 37, 48). Three are built and wait in the second tree. The others are built, a habit and no feature, or gone with the Kotlin app.

## Still wanted

| No. | What is left of it | Seen where | Who can say yes | Size |
| --- | --- | --- | --- | --- |
| 104 | **A deck with no guide opens with a line of sync** ("On this device. Connect both devices in …") before it says what a guide is. | `neue-pages/src/reader/chrome.rs`, `empty` calls `sync_status` first | Somebody sees it: kai is shown it | S |
| 103 | On a phone the head of Ai's panel has no *Close*: it is the last row of *More…*. | `neue-pages/src/ai/panel.rs`, `head`; `ai/directory.rs`, the row "Close" | The same | S |
| 106 | Two of its four: the setup on a phone still says "Present (Ctrl 6)" and "every click", and its last step names "the … button in the bar". The dice are done (`hand_words.rs`). Where *Log a game* stands on a phone was not looked at in a picture. | `neue-pages/src/start.rs`; `ai/setup/draw.rs` | The same | S |
| 116 | No installer registers `.ydk` and `.ydkx`. A second start does bring the open window forward (`neue-net/src/second_start.rs`). | `rust/packaging/app`: no file there names them | kai said nothing against it; what is registered has a name for good | M |
| 109 | The picture download waits for its answer (`start.rs`, `art_unanswered`). Left: one word for "not now" (*Later* and *Skip* are both there), voice, Python, camera, Lounge and seminars asked on their own page first. | `neue-pages/src/start.rs` | kai, as a redesign (DECISIONS) | M |
| 110 | After the second tree, which takes a copied code, a file's lines or a list of names (`73ef5ae441`): one *Bring decks in*, the count of new, here already and not read, one Undo, and no deck twice. | Not in the tree by any of its words | kai | L |
| 111 | Over an empty deck *Start from a deck…*; the sentence that cards are moved by hand on the first table. *Test hand* is on the Duel page, not beside the deck's legality. | Not in the tree by its words | kai | M |
| 117 | The number that battles on the narrowest phones. | `pages/duel/marks.rs` has the plate; nothing smaller than it | Whoever holds such a phone | S |
| 56 | **The takeover plays to an empty room**: what is due after the fifth reply does not ask whether anybody is there. | `neue-pages/src/chessy/takeover.rs`, `answered` and `tick` | kai: it changes when she comes | S |
| 57 | A tablet held upright gets the lying one's panes; only a phone has the dock. | `neue-pages/src/builder.rs`, `Form::of` | kai sees it first | M |
| 48 | Publishing is one commit a file. The page goes up alone: the five files of the icon go up the first time and when the icon changes, so the cost is five builds of Pages once. What would change is the code that knows what is up, so that it can come down. **I would strike it.** | `neue-pages/src/site.rs`, `put_mark` | Nobody: strike it | M |
| 39 | **No law refuses an invisible character** written raw in a source. | No test in the workspace names one | Nobody | S |
| 3 | The orchestrator's fallback to another account. An Overnight run does wait out a busy or empty one, for a day at most (`crew_carry_on.rs`, `waits_out`). | As r68a found on 31 December | kai: another account pays | M |
| 15 | The site updated at a time kai chooses. | `SiteLawTest`'s rule, held by `neue-lanes/tests/site_law.rs` | kai | S–M |
| 37 | Claude starting the app's own updater. What it was for is met by kai's own *Update*; I would strike it. | r68a's reading, 31 December | kai | S |
| 24 | Keep Neue running waits no longer where the same crash repeats. Left out on purpose by r68a: a night's work would stand still. The rest is built. | `neue-core`, `crash_again.rs` | Nobody: strike what is left | S |
| 27 | No graphics card is named in `desk_status`: the Rust app draws with the processor. The rest is built. | r68a, 31 December | Nobody: strike what is left | S |
| 11 | A webhook cannot be built: its secret is sealed for another service. `desk_wait` does the work of it. | `operator_tools.rs`, `WAIT` | Nobody: strike what is left | M |
| 35 | Nobody has looked at `desk_tree` on kai's PC. | Held by tests and by a screen reader on Linux | In the week | S |
| 64 | Whether the keyboard can stay up over no field on a phone. Not decided: the Android side was read only for a mend of it, and has none by name. | `neue-android/src/shell.rs` | A device | S |
| 59 | A slow frame as the keyboard goes away. It was Kotlin's, on an emulator; not measured in Rust. | None | A real tablet | M |
| 80 | A passage's review keeps its latest decision alone; no dated history and no public errata. | `neue-core/src/ai/report/book/guide_review.rs`, `revision` | kai, for what would be public | M |

## Built, and waiting in the second tree

| No. | Where |
| --- | --- |
| 2, 7 | r68a's `a89befdf0f` with `d3b4dec9d9`, and `cf61a4e7ec` |
| 112 | usability's `25da657318` with `c18435f61b`, `c5ab6e6757` and `35123d13c1` |

## Built

| No. | Its proof |
| --- | --- |
| 4, 21 | `d59918df9a`: a microphone that hears nothing is said, and what a model writes over quiet is left out |
| 5 | `neue-core/tests/play_numbers.rs`, `neue-pages/tests/tools_learn.rs` |
| 6 | `neue-core/src/remote/real_lists.rs` and its test |
| 8, 14 | `53d97f4655`: read back before the end (`neue-ai/src/crews/carry_on.rs`). A run with work and budget left is cued on |
| 13 | `neue-core/src/ai/check/disputed.rs` and its test; asked in `tools/guide.rs` and `tools/learn.rs` |
| 16 | `neue-pages/tests/siding_second.rs` (B23) |
| 17 | `df56ccc7ea`, `a88f3f4dfa` |
| 19, 22 | `6a0ff42611`, `880a60be8b` |
| 23 | `11d8b1f7b3` |
| 25, 26, 31, 41 | `neue-host/src/health.rs`; `neue-host/tests/rest.rs` and `faces_rest.rs`; `rest_law.rs`. The sweep of a pointer (41) is a test since (`faces_rest.rs`), and it found the deck's lean painting the same picture again |
| 28, 29, 33, 40 | `neue-operator/src/operate/mod.rs`; `neue-lanes/tests/journal_law.rs`; `89989aca51`; the cues' "app:duel" (r68a) |
| 36 | `.github/workflows/rust-update-walk.yml` runs the real update on Windows and on Macs of both kinds |
| 44 | `table_key.rs`: a key is two numbers, no text |
| 50 | `neue-net/src/second_start.rs` |
| 67, 68 | `neue-net/src/remote_server.rs` shuts the socket; `mcp_server_core.rs` (`list_changed`) and `center.rs` (`lock_handing_over`) |
| 66, 70, 71 | 66 shipped. `crew_form.rs` reads Claude's start as a person's; the root's writes are in the review (`neue-ai/src/crews/reviews.rs`) |
| 81, 82, 84, 86 | `app_version.rs`, which says the order of an unknown one; `tools/test_compare.py`; B43 |
| 89 to 94, 96 to 102 | B1, B2, B4 to B10, B12, B14 to B16, B18 to B22, B44, B45, B47, each mended or right in Rust by its row in [BUGS](../rust/BUGS.md). Of 89, B17 is met by nobody |
| 95 | `7361d3b848` is in the tree. **B13's row in BUGS still says "Open in both"** |
| 105, 107, 108 | `pages/duel/own_match.rs`; `neue-lanes/tests/owner_words.rs`; `pages/settings/running.rs` |
| 113, 115 | `6a0a2d940d`, `d9666db884`; `providers.rs`, `families` |
| 118 to 123 | `pages/shootout/results.rs`; `b497dc40d0`; `lounge/host/guests.rs`; `81fb5c4b5e`; `day_stop.rs`; `crew_awake.rs` and `5ebf9a5555` |

## Habits, and nothing to build

30 (a page that asks kai to tune something says what was chosen), 51 (a timed test is held to its own run), 52 (a new job reaches `main` first), 53 and 54 (how sessions
write to each other and push). They belong in `docs/harness/` or the pages for afterwards, and can leave this list.

## Gone with the Kotlin app

| No. | Why |
| --- | --- |
| 32, 47 | The mesh and its leak are Skiko's. The Rust app draws her itself |
| 34, 55 | Gradle and Maven Central |
| 42, 43 | Composables: a page and the inspector are built otherwise. **Not measured here**; r76b's readings hold the pages' times |
| 45, 46, 65, 75 | A class archive, garbage collectors and a Java heap. What 46 was after, that no search holds the window up, holds: searches run off its thread |
| 58, 60, 61, 62, 63, 72 | Tests and soaks of the Kotlin app. What each was for has a Rust test or walk of its own: I did not look for one of each |
| 69, 83, 88 | The studio |
| 85 | Text in Rust cannot hold half a pair, and the Lounge's page is Rust |
