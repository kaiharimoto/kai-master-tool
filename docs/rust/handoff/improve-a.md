# improve/a: the builder of improvement pair A

**Branch.** This session may push to `improve/a` alone, so each improvement is its own run of commits here, named by its
page in `docs/improve/`, and not a branch of its own. The lead can cut a branch from any of them.

**What the entries stand at**, read off the code on `6df27d6`:
- Built already: 1, 9 (`RunsBrief`), 10 (`desk_guide`), 11 (`tell_claude`), 12, 17, 18, 20 (`OperatorEvidence`), 23, 49, 73.
- Kai's to decide, or for kai's own click: 2, 7.

**Ranking of what is open**, by what it saves against its size:
1. **19** Names with commas in a hand's condition. S. Every deck with such a card, every question. A refusal becomes an answer.
2. **22** A draw and a look at the top cards in a condition. M. Replaces products made by hand, which go wrong unseen.
3. **24 and 27** A crash that keeps coming back says its pattern. S. Seventeen crashes in three days told nobody.
4. **14 and 8** A writing crew owes a review and one revision before it may end. M. `CrewCarryOn` is there to build on.
5. **13** A claim the advisor disputes is settled by a tool. M.
6. **29** Every reader of the crash journal says how it treats each kind. S. A test alone.
7. **5** Odds a tool computed pass the playbook's check. S. Cause not found yet; needs a case first.
8. **28** One list of commands for the palette and Claude. S, but the operator's server is not in Rust yet.
9. **3** An orchestrator that survives a plan's limit. M. Needs a real capture of the refusal, which only kai's desk has.
10. **48** The site published as one commit. M. Saves little beside the rest.

**Built, and held up by the critic:**
- 19, [names with commas](../../improve/names-with-commas.md). One case of `world-hands` moves; its page has both answers.
- 22, [draws and looks](../../improve/draws-and-looks.md). No lane moves. Its limit was wrong and is now measured.
- 24, [a crash that repeats](../../improve/a-crash-that-repeats.md), with 27's table. No lane moves. Its table and its line for Claude wait
  for R6.8.

- 29, [readers of the crash journal](../../improve/readers-of-the-crash-journal.md): a test alone.
- 8, [what a guide says again](../../improve/what-a-guide-says-again.md): a list code makes. Nothing shows it to a person yet; its page says what the one who does owes.

`coverage.rs` has a list, `OWN`, of files that are Rust's own: their own tests must name all they offer, as lanes do for the rest.

**Checks.** On `4175522e`: every parity lane in release (319 lanes, 48,640 cases, one of `world-hands` differing on purpose) and `goal-count`'s 27 wrong ports. On `f26e509d`:
the workspace tests, 1,399 passed, without the three slow parity tests. On `54b48447`: `:core`'s 5,147 tests and `:neue`'s 675 on the desktop, none failing. Android was not built.
On `8e018588`: clippy on the whole workspace, and its tests, 1,416 passed, again without the three slow parity tests.
Build with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, or the disk fills.

**Waiting:** 5, [a refused number is told what to write](../../improve/numbers-as-people-write-them.md): built, kept as a patch, on top of `hunt/ai`'s B403 and
B404 when they come. Leave `Numbers.kt`, `Evidence.kt` and their ports alone until then. 17 waits for the store of a book's earlier chapters.
13 waits until the fact-check is ported. 14's [design](../../improve/chapters-read-back.md) is put off.

**With the reviewer:** 21 with 4, [a seminar that heard nothing](../../improve/a-seminar-that-heard-nothing.md). The warning while recording is Kotlin's alone (`01184272`, `4aa3b2b8`), for
the second patch. Nobody has seen it on a screen or tried it with a real microphone.

**Mended after the critic's first round:** 48, [the site in one commit](../../improve/the-site-in-one-commit.md): the logic, tested against a made-up GitHub. R7.10b makes the calls; its page says what that owes. Its SHA-1
is written out by hand, held to git's own, since the workspace has no crate for it.

**In hand, by the lead's word:** reviews. No more designs until they have caught up.
- R7.14, the app's own health: **yes**, at `0b936bc1e` on `rust-work/r68a`, for its own files. The branch holds other slices too, and `coverage` failed there on the operator's.
- R7.7b, Present's page (`rust-work/r712`): **yes**, at `e7d7cd706`. Clippy passes and so do the workspace's tests, 1,705 of them, without the three slow parity tests. Not read: `paint/`,
  the small dialogs (cards, colour, picture, reasons) and the rest of the props panel. `e55e68c4d` after it fails `coverage`; `738893d85` mends that, and its Undo in the words is read and right.
  The rest of that commit is R7.7d's recording, not read here. Of 29 planted mistakes 26 were caught. Three got through, none a fault by itself: a finished job's change over a newer talk (`mod.rs`), going back builds again (`show.rs`), the picked range past the words' end.
- R7.12, R7.7b and R7.7d: **yes**, at `72f6ce462`, in the lead's base `39a44602d`; the record is in `R7.md`.
- R7.3f, Ai against Ai (`rust-work/r78a`): **yes**, at `365228975`. The whole workspace's tests last ran at `784629d20`; after it, the tests of what changed, and clippy.
- `hunt/ai`'s site mends: **yes**, at `99949e40a`. `hunt/platform`'s list of what the memory guard waits for: **yes**, at `e94f53243`.
- The panel's run with its tools (`rust-work/r78a`, `e1e57594d`): **not yet**, for tests alone. It reads right; 6 of 22 planted mistakes were caught, and `told.rs` is held by almost nothing. Read only what changes after it. Then `rust-work/r710a-sync`'s mend of B703, drawing slow since the foil.
- This session's own after those: the time `key_scrub` takes on a line of dashes and on one of backslashes (`flag` tries five names at up to 41 places).
- No Android SDK is on this machine, and none is to be fetched. `:neue`'s desktop tests need none, and the lead says they may go on.

**Owed:**
- When R7.13 (`GoalDialog`, `neue-pages/src/questions.rs`) is on the lead's branch: join it, put `look::HOW` and `look::LOOKS_AT` under the dialog's condition, and test
  the dialog drawn at 360 dp.
- When 21's Kotlin goes into the patch: the Rust port of `SeminarVoice` and its lane, and a case of a drawn-out voice that holds `STRETCH`.
- 5's patch goes in after `hunt/ai` is merged.

**Kotlin builds here** need the lead's `tools/rewrite/maven.sh` first. The parity run took 16 minutes. `:neue`'s desktop build needs no Android SDK: `./gradlew -Pmastertool.android=true -Pmastertool.web=false :neue:jvmTest`.

**The crews’ learning** (`rust-work/r64b-studying`, `7ea6e0ae8`): read beside Kotlin, no musts, three points mended; its tests and 22 planted mistakes run now. Its record goes in `R6.md`.

**R7.8g, in hand** (every button that begins a conversation of its own kind; the list is its row in `REMAINING.md`). Done, needing no run: a proposal's Apply (`ai/proposed.rs`), a
drill's position on the Duel page (`pages/prep/drills.rs`), "What can you do?" in the palette. Critic A passed these at `ea9d563d9`. The rest waits for r78a's run. Two differences: a proposal decided elsewhere
since its card was drawn is not applied again, one made whose book could not be written is not offered again while the app is open, and what the games since say of it is read as its conversation comes on screen, not at each game.
