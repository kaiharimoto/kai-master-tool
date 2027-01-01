# The first hour of a new feature

For whoever begins one on this tree. The rules are in [CLAUDE.md](../../CLAUDE.md); this page says in which order, and how long each thing takes.
The times are of 1 January 2027, on four cores and 16 GB with everything built once before. The first build of a day adds some ten minutes.

## Before the first line

**First of all, ask the kept answers, before you change anything**: `cargo xtask parity`, and the picture, tool and `_asked` tests of your area. Say so if one is red
already, and write none of it with your own. The first stranger to build here did not ask, and took 35 minutes to find that some 300 answers were red before it came.

1. **Is it wanted?** kai picks what is built, from [the improvements](../IMPROVEMENTS.md). What a person would see anew is shown to kai before it ships.
2. **May it be stored?** While the way back is open, settings, webs, Prep and decks get no new field. A file of its own beside them is the way
   ([storage](storage.md#while-the-way-back-is-open)).
3. **Read the area's page** in this folder. It names the files, the tests and how the usual thing is added.
4. **Set the two settings that keep the disk**, for the whole session and in every shell: `export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`.

## Where each part goes

Write them in this order. Each can be tested before the next is begun.

| Part | Folder under `rust/crates/` | Its test |
| --- | --- | --- |
| The rule: what is worked out, refused, or said | `neue-core/src/<area>/` | `neue-core/tests/<name>.rs`, and a line in a lane |
| A key, a gesture, its words in the help | `neue-core/src/input/` | the same |
| A file it keeps | its path in `neue-core`, read and written through `neue-profile`; a row in `neue-store/tests/stores.txt` | `neue-store --test homes` |
| The page, the dialog, what Ai's tool does | `neue-pages/src/pages/<page>/`, `src/ai/`, `src/tools/` | `neue-pages/tests/<name>.rs`, by names pressed and words read |
| A control no page has yet | `neue-kit/src/` | `neue-kit --test law` |
| Something fetched or listened to | `neue-net/src/` alone | `neue-net --test law` |
| What only a window or a phone can do | `neue-host`, then `neue-app` and `neue-android` | `neue-host/tests/`; a walk |

If a rule cannot be tested without a window, it stands too high.

## While you work

| Ask | Takes |
| --- | --- |
| `cargo test -p neue-core --test <yours>` | under a minute |
| `cargo test -p neue-pages --test <yours>` | 1 to 2 minutes, most of it linking |
| `cargo xtask parity --lane <yours>` | 1 to 2 minutes |

## Before a push

| Ask, from `rust/` | Takes | What it finds that nothing above does |
| --- | --- | --- |
| `cargo fmt --all --check` | a second | |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 3 minutes | a call in a crate you did not open |
| `cargo xtask parity` | 3 to 12 minutes | an answer you did not know you moved |
| `cargo test -p neue-lanes --test coverage --test stale --test rest_law --test guest_law --test settings_places --test log_law` | 3 minutes | a public function no lane asks, a wait nobody named, a door a friend may come to |
| `cargo test -p neue-pages --test every_picture --test screen_reader --test every_press --test large_letters` | 5 minutes | a state with no picture, a press with no name, a word cut off |
| For the builder's page: `cargo run -p neue-pages --example builder_page -- <folder>`, then `cargo xtask builder-page --candidate <folder>` | 2 minutes | its six first pictures, which no test holds |
| The other tests of your page, and of whoever calls what you changed: `grep -rl "<its name>" crates/*/tests` | as many as they are | a button another crate's test presses too |

**The last row is the one that is forgotten.** When seventeen series were laid together on this day, every fall but one was a test in another crate
than the change: a word on a page that `neue-operator` reads, a press in front of one that `neue-runs` makes.

Several test programs in one `cargo test` stop at the first that fails: add `--no-fail-fast`.

All of it at once is `tools/release/every-test.py`: two hours, and 15 GB of disk. An ordinary change does not need it here.

## What GitHub asks besides

A push to a `claude/**` branch starts both workflows. Look at the jobs, not at the mail: one that is red says at the end of its log which test it was.

| Job | Took | What you cannot ask here |
| --- | --- | --- |
| *Lint (windows)* | 8 minutes | code that is Windows' alone |
| *Rust*, four times | Linux and a new Mac 1¾ hours, Windows 2½, an old Mac 3 | every test on each; the lanes optimised too; random inputs; whole games; a slow computer |
| *The Lounge's page* | 33 minutes | the page in three browsers, on two phones and over a bad line |
| *Whole duels*, *The Mapper*, *Wrong ports* | 20 minutes, 12, up to 90 | the engine after a change of the duel; that the lanes still notice a mistake |
| *Windows scripts*, *Mapper trainer* | 7 and 14 minutes | an update on a real Windows |
| `rust-android.yml` | 1 hour | the APK on a tablet and a phone |

What falls there and not here is most often one of these: a path written with `/`; a key called `Ctrl` that is `⌘`; a clock that is coarse on Windows, where two
files made at once have one time; a test that waits for a moment in place of an event; and a file another program holds for a blink on Windows.

## When it is done

A release: [CLAUDE.md, *Ship every change*](../../CLAUDE.md#how-a-change-is-made). The page of the area gets its new lines in the same commit as the code, and what
you met on the way and left goes to the improvements or to [the faults](../rust/BUGS.md).
