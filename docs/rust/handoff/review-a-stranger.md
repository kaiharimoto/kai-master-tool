# A stranger builds one tool of Ai's by the pages alone

Friday 1 January, on `d4ece7d642` with `the-pages-after-the-switch.patch` on it and `switched.sh` run: the tree as it will be. A reader with a fresh context was given
the repository, no history of ours, and one small wish: Ai ticks a line of the event day's list when the person says it is done. It ended with the tool,
its rule, its tests, the help page's sentence and its kept answers in one commit. The feature is not laid anywhere; only what it met is wanted.

**Its times** (UTC): began 09:57:32; first line of code 10:14:56, after the pages, the code beside it and six answers it had to write first; first green
test of its own 10:17:42, **20 minutes** from nothing; the tool at work in a real run of Ai's over a made-up model 10:30:16, **33 minutes**; clippy clean 10:51:31;
committed 11:15:12; the last check ended 11:31:37, **94 minutes**. Three other builds shared the machine.

**Could it begin by the pages alone?** Yes. Where each part goes, what may not be stored yet, how a kept answer is asked for and written: right at the first go.
What cost it time was the state of the answers (1), and lists no page names (2 to 5).

## What it met

Dearest in time: 1, then 5, then 9, then 2 to 4 together (about 10 minutes). Each with the page it looked on. *Half sure* stands where it was a guess.

1. **Answers that were red before it came** (`CLAUDE.md`, "The kept answers"; about 35 minutes). `ai-catalogue` 6, the tools' own 22, then ten lanes with 217 answers,
   `every_picture` (two of the dice), `prep_asked` (31), `ai_shots`, `played.json` (1). The page knows two reasons for a red lane, both the reader's own doing. That it may be red
   already is said there of pictures only; `docs/rust/start/README.md:41` says to ask the same checks before, and neither `CLAUDE.md` nor `new-feature.md` leads to it. It
   could as well have written all of them with its own, unseen. The second tree's `7a5a5203c5` writes them; not asked of it again by this reader.
2. **A tool that changes something must say what it touches** (`docs/areas/ai.md`, "Add a tool", step 2, has `scope_targets.rs` under "it changes a deck" only).
   `neue-core/tests/crew.rs` asks it of every one. `crews.md` says "without the first a crew is refused it", which reads as a choice. It is none.
3. **Two lists more that no page names as a step**: `crew/review_targets.rs` and `ai/report/night/telling.rs`. (r72a-decks' `959c6e9d08` has a test ask the first.)
4. **May a crew do it with nobody there?** `claim_scope::PERSONS_UNDER_A_CREW`, found only by reading. `crews.md` could ask the question.
5. **`fixtures/crews/played.json`** is a kind of kept answer the list in `CLAUDE.md` leaves out. It has no writer: a new tool is a line in `neue-ai/tests/common/only_here.rs`.
   Met after an eight minutes' run, as the last red: about 20 minutes.
6. **How a tool is tried with a made-up model** is on no page. Found by grep: `neue-ai/tests/scripted/`, `neue-runs/src/tools_tests.rs`, `talk_tests.rs`, and `Room` and `Says` in `neue-runs/src/crews_tests.rs`. `ai.md` step 6 sends to
   `tools_learn.rs`, where no model is.
7. **"Words that teach"** (`ai.md`, step 3): the helper every older tool asks a needed field by, `must()` in `neue-pages/src/tools/mod.rs`, answers `NullPointerException`, as
   Kotlin did. Whoever follows the neighbour follows that. A line: a new tool says its own.
8. **Which lanes move** (`ai.md`, step 5): it says `ai-catalogue`, `ai-tiers`, `crew-claims`. They were `ai-catalogue`, `crew-claims`, `crew-review`; `ai-tiers` only by the case added.
9. **The disk** (`CLAUDE.md:70` and `:73`): `CARGO_PROFILE_DEV_DEBUG=0` is said under memory, and that it is what saves the disk is not. Set in one shell and forgotten in the next,
   23 GB after seven test programs and 0.8 GB free: about 15 minutes. Both settings belong in one line, to be set for the whole session.
10. **`cargo test` stops at the first program that falls.** With an older red in the first, the second is never run. `--no-fail-fast` is on no page.
11. **`parity --words` on a commit nobody touched** says "run this on the commit before the change". That is where it was run. Words of the tool, not of a page.
12. **A skill that should tell of the new tool** (`deck_skills.rs`, the tournament's): nothing says whether one is to. *Half sure*: it left the skill as it was.
13. **"At the end of the list in `ALL`"** (`ai.md`, step 1): the list is a `vec!` and sixteen `extend`s after it. *Half sure*: it took the very end, and that was right.
14. **`docs/areas/nights.md:3`** sends to `IMPROVEMENTS.md` 122 to 133. That page ends at 123, on the second tree too.
15. **Times that are too long**: a first `--words` with its build 3 minutes (the page: ten), the whole parity 3 (the page: twelve). No harm.
16. **One test that fell once** beside other builds and passed four times alone: `a_stop_ends_every_agent_within_a_second`, `neue-ai/tests/crews.rs:1106`. Not looked into.

**Not run by it**: `every-test.py`, the rest of `neue-pages`, the workflows, Android; no picture looked at. It used no page of `docs/rust/start/` but by chance (1).
