# Every small mistake, in one build

`cargo xtask mutants` tries the wrong ports written by hand, a build each. This tries every small mistake a slice's lines
could hold: `<` for `<=`, `&&` for `||`, a number one off, a condition always true, a statement left out, one arm's answer
for another's. All of them are in one build, each behind a switch, so a slice's twenty thousand take minutes to try.

It is a tool for whoever writes or reviews a slice. No gate runs it. A mistake that gets through is a question: is a case
missing, or does the mistake change nothing? Many change nothing.

```bash
python3 tools/mistakes/run.py build --base origin/claude/lucid-franklin-yc4auk ai/course ai/exam
```

```bash
python3 tools/mistakes/run.py try
```

```bash
python3 tools/mistakes/run.py show ai/course
```

- **`build`** takes the lines of `neue-core` that changed since the commit, or only those under the paths named. It copies
  the workspace, writes the mistakes into the copy and builds it, leaving out the ones that do not compile. The first build
  takes ten to twenty minutes and about 3 GB under `rust/target/mistakes` (`MISTAKES_DIR` puts it elsewhere).
- **`try`** asks the lanes that the files' own heads name ("Parity lane: `course-study`") and says which, and which files name
  none; `--lanes a,b` asks others. It answers the lanes' committed cases with each mistake switched on, in a process of its own. The first case that
  comes out otherwise ends that mistake. A mistake no case reaches is said to be *never reached*.
- **`more`** tries those that got through on random inputs, up to 2,000 cases each:
  `run.py more --lanes … --fixtures <folder>`, the folder written as [below](#random-inputs).
- **`show`** counts what got through, a file at a time; with a path it lists them, each with its line and what was changed.

Delete `rust/target/mistakes` when you are done.

## The pages

`pages.py` does the same to `neue-pages`, against the pages' own tests instead of the lanes. It finds which tests come by each
mistake and asks only those, leaving out the slow ones that compare pictures. Its folder is `rust/target/mistakes-pages`.

```bash
python3 tools/mistakes/pages.py build pages/duel shell --from origin/claude/lucid-franklin-yc4auk
```

```bash
python3 tools/mistakes/pages.py try --of 150 --seed 3
```

The build takes about eight minutes, and 150 mistakes about thirteen on four cores. With all of `neue-pages`' tests it needs more than 15 GB of disk; `--tests decks,deck_ways` builds
only those and the unit tests, in 4 GB, and what gets through may then be noticed by one that was left out. `MISTAKES_CRATE=neue-ai` before either
does it to another crate, against that crate's own tests, in `rust/target/mistakes-ai`.

**What neither the lanes nor neue-core's own tests notice**, where a file has both: build it for each, and ask the tests only for
what the lanes let through.

```bash
python3 tools/mistakes/run.py build --base 4b825dc642cb6eb9a060e54bf8d69288fbee4904 ai/evidence && python3 tools/mistakes/run.py try
```

```bash
export MISTAKES_CRATE=neue-core; python3 tools/mistakes/pages.py build ai/evidence && python3 tools/mistakes/pages.py try --left
```

The base there is git's empty tree, so every line counts and not only the changed ones.

## Random inputs

`ParityStir` (`app/core/src/jvmTest/.../parity/`) shakes a lane's own texts and documents with a seeded source. Kotlin
answers them, and Rust is held to the answers. None is committed. CI does the first 200 of each kind at every push.

```bash
cd app && NEUE_PARITY_STIR=200-999 NEUE_PARITY_OUT=/tmp/stirred ./gradlew -Pmastertool.android=false :core:jvmTest --tests '*ParityFixturesTest.theFixturesAreWhatKotlinAnswers' --rerun
```

```bash
cd rust && cargo xtask parity --stirred /tmp/stirred
```

About 1,000 of each kind at a time fit the test's memory. Take a range nobody has tried: the same numbers give the same
inputs.
