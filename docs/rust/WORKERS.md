# Working on a slice of the Rust rewrite

For a worker who ports one slice of [what is left](REMAINING.md). The brief names the slice, the branch and the commit to
start from; this page is the rest. The lead is another session, reviews the work, runs every check again, Kotlin's parity
included, and is the only one who merges.

Several kinds of session work at once until 28 December 2026: [the fleet](../harness/FLEET.md) says who does what. This page's
rules on code, tests and commits are for all of them.

## Where you work

- Work on the branch the brief names, `rust-work/<slice>`, and push to that branch only. Never push to `main`, to the
  lead's branch or to any other, and never open a pull request.
- That name starts no CI, on purpose. Push whenever a lane is whole, and work in hand every half hour, with your handoff
  note: a session may stop at any moment ([the fleet](../harness/FLEET.md)).
- Make the machine ready first: JDK 21, `rustup` (the toolchain comes from `rust/rust-toolchain.toml`), and on Debian or
  Ubuntu `libfontconfig-dev`, `libfreetype-dev` and `clang`. Kotlin's `:core` needs no Android SDK:
  `cd app && ./gradlew -Pmastertool.android=false :core:jvmTest`.
  Before the first Gradle run, `tools/rewrite/maven.sh`: Maven Central refuses a machine that asks for much (429).
  `:neue`'s tests and a page's reference pictures need none either: `tools/rewrite/neue-tests.sh '*SomeTest'` and
  `tools/rust/page_shots.py <page> --out <folder>`. kai accepted Google's Android SDK licence for these sessions
  (`docs/harness/DECISIONS.md`, 24 December), so a slice with code for Android may fetch the SDK and the NDK from Google
  (platform 36, build tools 35.0.0 and 36.0.0, NDK 27.3.13750724) and build and lint for it. Accept no other licence: that is
  kai's. A slice with none needs neither.

## Read first, in this order

1. [The plan](../perf/RUST-PLAN.md) and [what is left](REMAINING.md): where your slice stands.
2. [R0](R0.md), "How a piece of Kotlin is ported", then [R6](R6.md) for the latest conventions.
3. The last entries of `docs/harness/DECISIONS.md`, and the paragraphs of `CLAUDE.md` on your subject.

## Rules

- **Kotlin wins.** Port what Kotlin does, its odd edges included. Report surprises with file and line; do not fix them.
- **Every lane** has:
  - its Kotlin exporter, joined on its own line in `ParityLanes.all()`;
  - its fixture, written by Kotlin: `NEUE_PARITY_WRITE=1 ./gradlew -Pmastertool.android=false :core:jvmTest --tests
    '*ParityFixturesTest' --rerun`;
  - its runner in a new file of `rust/crates/neue-lanes/src/`;
  - its wrong ports in a new file of `rust/crates/neue-lanes/src/mutants/`, added to `SETS`;
  - its coverage entries.

  Commit a lane with its cases and its wrong ports. Others add lanes at the same time, so put yours in new files and touch
  shared lists by one line each.
- **Wrong ports.**
  - Never delete one to make a lane pass: add the case that catches it. If one is equivalent, change it into a mistake that
    matters and say why.
  - A wrong port is wrong on every machine. One that differs only by how a platform's maths library rounds proves nothing
    on the others.
  - `neue-lanes/tests/stale.rs` fails when code you add makes any lane's wrong port name no one place. Move that wrong port
    to the line as it now reads.
  - Try mistakes of your own too, beyond the listed ones. Where the tests let one through, add the case.
- **Random inputs.** A lane that reads text or JSON from outside also takes `ParityStir.texts` or `ParityStir.documents`
  in its exporter, and is named in `ParityStir.lanes()`. Hold your port to a few thousand of them before you hand over
  ([how](../../tools/mistakes/README.md#random-inputs)). A difference is a fault of the port, or a fault of Kotlin's to
  report. Add a written case for each one you find. `ParityStir.loosened` makes the same document carelessly written:
  fields blank, padded or empty, items twice.
  Past about 300 of each kind the test needs a larger heap: put `_JAVA_OPTIONS="$_JAVA_OPTIONS -Xmx3g"` before `./gradlew`.
- **Numbers from a file go round.** Kotlin's sums of whole numbers wrap, and a debug build here stops instead. Use
  `wrapping_add` and its kind wherever a stored number is counted with.
- **A list whose items Kotlin reads one at a time** (`decodeFromJsonElement` in a loop, or a serializer of its own) is
  read from a tree: use `kotlinx::from_tree` for each. Read as text, a number in quotes with a space beside it is refused.
- **The mistakes your lines could hold** are tried all at once by [`tools/mistakes`](../../tools/mistakes/README.md). Try it
  on your slice before the review does.
- **The repository is public. Fixtures are synthetic only.** Card ids from 900000001 on, and made-up names.
  - No real card's name, passcode or art, no person's words or name, no key, address or token.
  - A real model's name only from Kotlin's own fixed tables, and then say which.
  - Where Kotlin's own text names a real card, hold it by SHA-256 and length, as `ai-catalogue` does.
- **Stored documents are kai's data.** Hold them both ways, unknown keys and every older shape (`OldDataTest`) included.
- **Parity sources** (`app/core/src/jvmTest/.../parity/`) are printable ASCII and may not contain `java.io`, `java.nio`,
  `java.net`, `kotlin.io`, `okio`, `File(`, `readText`, `readBytes`, `readLines`, `useLines`, `getenv`, `getProperty`,
  `Platform`, `dataDir`, `ProcessBuilder`, `Runtime`, `HttpClient`, `URL(`, `URI(`, `Socket`, `Clock`,
  `currentTimeMillis`, `nanoTime`, `Random(`, or the whole words `Path` and `Paths`.
- **Values through `exp`, `ln`, `pow`, `sin` and the like** are held to a tolerance set before the lane is first run, never
  widened after ([R4](R4.md)). What is decided from one is still exact. The last digit is each system's own: a logarithm
  held as text passed here and failed on CI's newer Linux. `tools/rewrite/ulp.sh <lane>` finds such a lane in seconds.
- **Rust code.** clippy all and pedantic with `-D warnings`; no `as` in neue-core; no `unsafe`.
- **CI runs your tests on Windows and on two Macs too.** A key's words differ on a Mac (`⇧N`, `⌘Z`, `↩`), and a path's
  separator on Windows: a test that names either says both.
- **A number cut to its decimals.** Kotlin's `"%.1f".format(x)` takes a half up on the number as it is written; Rust's
  `{x:.1}` does not (6.25 is `6.3` there and `6.2` here). Pages say `library::fixed(x, 1)`.
- **Files read by a test** may end their lines Windows' way there: only `rust/` and `fixtures/` keep their bytes.
- **Do not edit** `docs/`, `CLAUDE.md` or `.github/`, but for your own [handoff note](handoff/README.md). If a Kotlin file outside `:core` must be pinned, add a pin as
  `rust/crates/neue-lanes/tests/ai_pins.rs` does, and tell the lead which paths CI must watch.
- **Changed a line of Kotlin's?** `python3 -I tools/rewrite/pins.py` lists every pinned line that Kotlin no longer holds; the pin
  tests stop at their first. For each, look whether Rust does what the new line does before the new line is pinned.
- **Commits.** British spelling; the subject is one plain sentence. Name no model anywhere you push. End each message with
  the two attribution lines your session gives you.
- **Checking results.** Never trust a piped exit code: look for `BUILD SUCCESSFUL`, and for `<failure` in the result files.
  Never widen a test's bounds. Use absolute paths and stage files by explicit path.
- **Work economically.** Read what you need, not whole packages. Start no agents of your own. One heavy check at a time.
  Delete `target/mutants` and `target/*/incremental` after runs.
- **One build folder a worktree.** Two worktrees given one `CARGO_TARGET_DIR` can each be handed the other's crates,
  since cargo names them alike and goes by the files' times. What a check then says is about the wrong code.
- Nobody answers questions while you work. Where the Kotlin and the brief leave a choice, take the smaller one and report it.

## Before you hand over, on your final tree

- Kotlin `:core:jvmTest` in full: `BUILD SUCCESSFUL` and no `<failure`. The parity write with `--rerun` leaves `git status`
  clean.
- In `rust/`: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D warnings`;
  `cargo test --workspace --locked`; `cargo xtask parity`; `cargo xtask deps`; and `cargo xtask stored` if a stored
  settings shape moved.
- `cargo xtask mutants --lane <lane>` catches every wrong port, for each lane of yours.
- `cargo xtask parity --stirred <folder>` has no difference on random inputs of your lanes that read text or JSON.
- Everything is pushed to your branch.

## Report, as your last message

- your commits, and each lane with its cases and its wrong ports caught out of the total;
- the stored shapes held;
- what you borrowed and why, and what you left out;
- pins, and the paths CI must watch;
- surprising Kotlin, with file and line;
- what the next slice will need;
- any check you did not run.

Send the same report to the lead with `send_message`, to the session the brief names, if you have that tool.

The stage's page is written from this, so keep it to about fifteen lines.

For each fault you found, say what happens, where it is, how serious it is and whether it is fixed. The lead puts it in
[the bug list](BUGS.md). You do not edit that file.

## How it is reviewed

The lead reads the port beside Kotlin, runs every check again, and then plants small random mistakes in your files and
reads the ones your lanes and tests did not notice. Try it yourself first: turn a comparison round, drop a line that adds
to a list, take the last for the first. On the guide's book the lanes noticed 71 of 88. On the window's frame the tests
noticed 26 of 57, so what is pressed needs more tests than what is worked out.
