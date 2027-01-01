# improve/a-critic: the critic of improvement pair A

Brief: `docs/harness/briefs/critic-a.md`. The builder is the session on `improve/a` (session_01Sk61mU96LpUd3SBkd3R9Ck).

**State, 2026-12-23.** The order agrees for the first three: 19, 22, 24. Round 1 on the design of 19 (`472d34f`) is sent:
never cut a quoted text; refuse two full readings that count different cards; the refusal says to use quotes; bound the
reading and test 200 pieces; the instruments follow in the same improvement. No second design round: the build is next.

**Ranking.** 19 (names with commas), 22 (draws and looks), 24 with 27's table (a crash that repeats), what is left of 17
(undo for a chapter), 13 made smaller. Not now: 3 needs a real capture of a plan limit; 2 is kai's; 28, 37 and 48 wait for
code that is not in Rust; 8 risks a model grading a model (AUTONOMY A1).

**Read in the Kotlin code as shipped, though still under Open** (read, not run): 1, 9, 10, 12, 18, 20, 23's unchanged
numbers, 49, 68, 73. 17 is half done.

**19, measured on the Rust port** (`rust/crates/neue-core/tests/probe_hand_odds.rs`, made-up cards; prints, asserts nothing):
- A comma name alone is read. Inside `any(…)` it is refused, quoted or not (`hand/goal_count.rs`, `named`).
- A card whose name is two other names joined by a comma gives a wrong number and no word: 57.7% for 33.8%.
- `any(…)` inside `any(…)`, curly quotes and passcodes are refused too.

**22, answers to hold a build to**: `tools/improve/look_oracle.py`, exact fractions, each checked by 200,000 deals. A hand
multiplication of the fourth case gives 78.9% where the exact answer is 80.7%.

**24, prepared by reading; not run.** What a design must meet:
- Kotlin already shows a note after a crash, for 20 seconds (`Main.kt`, `crashNote`), but only when `crash.txt` was written:
  a crash the app caught. An end it could not catch leaves no such file, so 17 of them would say nothing. That is the hole.
- One run can leave two entries, "unclean" at the next launch and "native" from the runtime's report. Count runs by
  `session`, and name the native one.
- Every unclean end has one fingerprint. Windows restarting the PC with the app open counts there too, so three in a day may
  be no fault: the words say "ended without closing", never "crashed".
- An unclean entry's time is the next launch's, not the end's. "About every 2 h 30 m" has to come from the runs' starts.
- The journal is written on a thread at launch (`neue-app/src/crashes.rs`), so the note waits for it.
- Memory-guard entries never count (entry 29). One pattern function, read by the note, the digest and `desk_crashes`.
- The keeper's back-off (a change to an unattended script) is a separate piece, after the note.

**17, corrected.** An earlier note here said that a crew's Undo covers a chapter. It does not, so the entry stands. By the lead's
word it waits for the store of earlier chapters that the second patch brings, and stands on that: one store, not two.

**19, round 2, on `fa1092a`** (2026-12-23). Two faults that must change, both sent to the builder:
- A group or card named like a list, `any(x), (y)`, makes `long_names` call itself for ever: the process aborts on a stack
  overflow. The base answers. A deck file brings the name in. `tools/improve/names_break.rs`.
- A list that reads two ways is sometimes given a number: only the cards at a fork are asked about, not those further along
  a branch. `tools/improve/names_oracle.rs` tries every reading; it fails on list 33 of its first run. Asking about every
  card a reading holds makes all 60,000 agree, and then half of `differs` is not needed.
- Checks: `neue-core`'s tests, clippy on `neue-core` and `neue-lanes`, `fmt`, and `goal-count`'s 27 wrong ports, all clean.
  Not run by me: the whole parity set, `stale`, the workspace's tests, Kotlin. Of 20 planted mistakes, those that the
  tests let through and that matter are in the message to the builder.
- Both files go in `rust/crates/neue-core/tests/` to run; they need the builder's code.

**19 has held up, round 3, on `207b437`.** Both faults are mended: my break tests answer, and the brute-force reader agrees on
10,000 lists. Two of my three planted mistakes are caught now. The third (brackets paired outermost first) needs another case,
since mine could not show it: `any(any(Bell (Old, Worn), N2), N3)>=1`. The new `OWN` list in `coverage.rs` bites: a public
function added to `hand/look.rs` with no test fails it. Lanes run by me: `goal-count` agrees; `world-hands` differs in the one
case the page names. The builder still owes every lane, the workspace's tests, and `goal-count`'s wrong ports since the mend.

**22, round 1, on `81b40e0`**: right. `tools/improve/look_oracle.py`'s eight answers were matched by the builder, and my own
`looks_oracle.rs` (random questions over every order of an 8-card deck) agrees. Slowest question allowed: 2.6 s for a card's
three numbers in a debug build. Release was not timed.

**24 has held up, round 2, on `eac58bc`.** The note stands until "Got it" is pressed, and only then counts as told; a crash of an
older version is not told. Tests of `crash_pattern`, `neue-host` and `window_ways` pass here. Of 17 planted mistakes six got
through, sent with the cases that catch them. Nobody has seen the note in a real window.

**22 is finished, on `707c323a6`.** A question of very many looks is refused in about 11 ms (debug build), where 24 looks took 23 s
and 3.3 GB on the commit before. The oracle and the builder's tests pass here.

**24, on the same commit**: the six mistakes that had got through are caught, planted again.

**Every lane**, by the builder on `0ecc17c`: 319 lanes, 48,640 cases, only the one `world-hands` case differs.

**Pair B's one opponent has held up, round 3, on `27d982fc`.** Five faults found over the rounds, all mended with a test each. Run here:
the tests of one opponent, Siding, the event and Prep, with my cases. Not tried by anyone: the Kotlin app on such a library, and
two devices syncing one.

**14 and 8** (`chapters-read-back.md`): not now. A reading that code only sees happen costs tokens, is easily met without a gain
(AUTONOMY A2), and nothing measures whether it helps. It also waits for R6.7d.

**5, design, round 1** (`7f171bee5`): mend the refusal, not the check. The builder's rule for "3 in 4" lets 3.9% of random claims
through against one `hand_odds` answer and 32% against twenty numbers, over its own bar of 2%. The refusal should quote the nearest
computed line and ask for that number. It is ported code, so Kotlin and Rust move in one commit (the lead).

**5, measured** (`rust/crates/neue-core/tests/probe_evidence.rs`): a number is refused when it is written as "3 in 4" or
"1 in 13", as the rest to 100%, as a difference, when it came from an agent's report, or when hand_odds or calculate gave it and
the words say a line "goes off" or "reaches the board" (on purpose). "74.2 percent" is not read as a number at all, so it passes
unchecked. Which of these met the run of 4 December is not known: its log is on kai's PC.

**Checks run on my own branch**: the probe and the oracle only.

**R6.8a, the operator's logic, read on `115e434e5`** (`rust-work/r68a`, no further). Every file read beside Kotlin but the text of the
tools' specs. No difference that matters. Here: its 15 lanes, 7,064 cases, none differing; Kotlin wrote the 15 files again, byte for
byte the same; `coverage`, `stale`, `deps` and `fmt` pass. Of 24 mistakes planted by hand 22 are caught. The two that pass every
lane are asked of its builder (session_01Sk61mUDvJu6kHiLFcmrAEa) as cases: a stored message whose taint or model holds a line break,
read by `operator_inbox::words`. 250 random inputs of each kind (70000 to 70249) over 220 lanes, 126,968 cases: none differing.
Clippy is clean on neue-core, neue-lanes and neue-net. **It holds**: the hash went to reviewer B and the lead without waiting for
the two cases, which follow on the builder's branch; then run those two mistakes on them.
For the bug list, Kotlin's: `SightTree.line` replaces only `\n` in a control's name, so `\r` or U+2028 breaks a line of `desk_tree`.
Not run: its 239 wrong ports, the whole gate, Android.

**21, round 1, on `01184272`** (Kotlin, the warning while recording): right in design. `tools/improve/seminar_voice.py` is the detector
written again with sounds of my own: no voice was ever called silent. Hiss that swells slowly, and a microphone that raises its own
gain over hiss, pass for a voice. Counting a run only once it has ended, and at most 3 s long, mends both: all 13 kinds that have a
right answer come out right. The clock has to start when the microphone opens. Nobody has compiled the two files of `:neue`.

**Waiting, by the lead's word**: 5, until B403 and B404 are mended in both languages, and then as the refusal that quotes the nearest
computed line; 17, as above. The builder has 5 built so already, in both languages, not pushed: "percent" comes out into its own
commit, since B404 is the Ai hunter's, who is asked to say whether it wants it.

**29 has held up, one round, on `f26e509d`**: its four tests pass here, in four time zones.

**21 with 4 is next**, before 8: it lost what kai said twice. Measured on `ai/seminar/seminar_listening.rs`: 28 s of hiss at 0.003 is
skipped, but one knock of a tenth of a second sends the whole window to Whisper; hiss at 0.005 is read as sound; and `place`
keeps "Thanks for watching!" and "a a a a a a" as words. I look first at quiet speech: a real word dropped is the worse fault. The lead's word:
the warning while recording is also a small commit of Kotlin alone on `improve/a`, read by me and then given to reviewer B for the
second patch, with a line on how to see it; the design is measured on made sounds; and no stretch is dropped without saying so
and keeping its sound.

**Pair B, `improve/round-mended`, has held up on `0608e01b6`**, its words mended. On `84f3109a`: the mending is right, and its rounds and prep tests pass here. The words of what
a record asks must say it is an estimate: `tools/improve/cut_oracle.py` plays whole events, and "makes Top N already" is wrong up to
11% of the time, "is short of" up to 7%. No second round once the words change.

**21, the warning, has held up on `15d5b5b5b`**: given to reviewer B (`01184272`, `4aa3b2b88`) for the second patch. `:neue` is not
compiled by anyone. Parts 2 and 3, in Rust, are the builder's now.

**Pair B, `improve/one-opponent` on `6d637c5d`**: one thing to mend: a deck marked Mine with no cards yet is taken for an opponent, by its
tile and by Siding. With that and its test it has held up.

**Pair B, `improve/filters`, round 1 on `01a58224`**: right in design, its tests pass here. Two faults asked to be mended: a facet in
use that cannot apply loses its line (Level 4 then Spell: no cards, and nothing says why); on an upright phone the line pressed can
leave the box as the one open above it folds. Then: those two again, and mistakes of my own.

**Pair B, `improve/phone-split`, round 1 on `6adf32c5`**: right in design. One fault asked to be mended: the pool drops by a row each time the
deck starts one, so on the tall phone two double-taps in one place, 0.7 s apart, add nothing the second time at 10, 20 and 30 cards,
and another card at 40. Then: the same tries again.

**21, parts 2 and 3, have held up on `54b48447`** (nine tests pass here). Owed when the file is next touched: a case for the hum taken at a third of
the levels, which passes every test.

**8, the design, round 1** (`docs/improve/what-a-guide-says-again.md` on `improve/a`): to be built, without its third finding. Two sentences that differ in a number, a
card, first or second, or a "not" are no repeat, and half its look-alikes must be such pairs. When built: chapters of my own, written without looking at the builder's,
and the findings counted.

**R6.7b, first part, on `8a6e94ae9`** (`rust-work/r64b-studying`, session_01Sk61mPrgGJ64LtPkd3Pfbu), asked by the lead: not yet. The list is in messages to its session and
the lead, not here. When its commit comes: the same tries and the 33 mistakes again (`plant_live.py`, `live_probe.rs` and `ai_probe.rs` in this session's scratchpad), then the
hash to the lead. **Review for the lead comes before the improvements.**

**Next**: R6.7b when mended; then whichever comes first of `filters`, `phone-split` and `one-opponent` mended, 8 when built, and the two cases of R6.8a. Stop Gradle's daemon (8 GB)
before a cargo build here: the two together run out of memory.

**21's warning waits**: the lead wants `:neue` compiled and `:neue:jvmTest` run by its builder before reviewer B reads it; by 21:30 UTC on the 23rd, or the patch
after. For R6.7b the lead's condition for the next part is a resolver the tests can hand answers to.

**R6.7b's mend holds on `f9cb7ca13`** (`d2404db57` is not it): all five faults gone, 39 mistakes planted, 29 caught. Owed: its web reading (`web.rs`), a page over 8 MB and one
not in UTF-8. The lead and its session know. **97d00a98 on `improve/a` holds** (19, 22 and 24 after a stranger's reading).

**`improve/filters`, round 2 on `04e162ec4`**: very good on a desk. On a phone 360 by 640 dp the list is not seen at Split or lying down, what a line opens at Pool
falls under the box's edge, and its lines are 24 dp tall.

**Held up**: `improve/phone-split` on `0ed58b28e` and `improve/one-opponent` on `898b77b2a` (141 and 187 tests here).

**8 has held up on `841f0834`**: on pairs of my own that its builder had not seen (`tools/improve/said_again_pairs.tsv`) it names none of 28 look-alikes, 9 of 16 repeats with a
few words changed, and none of 4 said wholly anew. Nothing shows it to a person yet (R6.7c and the reader's page).

**`improve/filters` has held up on `6815884d`**, its third round: on a phone the filters have the pool, 48 dp a line. A wish: a way back to the cards that says so.

**`improve/your-decks`**: mended on `82301133`, by its builder's word and tests; not run here.

**`hunt/platform` `e660a8ef4` (B525 to B527), for the lead**: right, but the board's limit of 600 dp leaves *Extra Deck* lying on the cards on tablets 940 to 1,040 dp wide; 720 clears
it. Asked of its session (session_01Sk61mS49shPiyP6E96VUZB) in both apps, with a test over the widths. Then the lead has my yes.

**R6.8a**: the two cases are in, `f48436b1b`; the lane agrees here and the port is unchanged. Done.

**B624** (a changed deck lost by way of *New deck*): Kotlin `089f7a8c9` holds but for two things, with the hunter of the pages (session_01Sk61mTJvfjmtyi29o9mqSF): an edit
made while the other deck is being read, and an old question that throws away a newer deck. The tests are `tools/improve/AttackB624Test.kt`; `TestHolders.make` takes a `library`
dispatcher since `5d9e491d1` (`io` in the test is that). Rust `1e1f2ab92` has neither; owed there, a test for *Save it* when the save fails and one for a step through a web when it fails.

**hunt/platform** (session_01Sk61mS49shPiyP6E96VUZB): B525 at 720 dp passes at every width here in Rust; B621 read, nothing to change. My yes to the lead waits for its whole `:neue` run.
The log's mend is still in hand there; what I found is in a message to it and not here.

**R6.7b, the command-line apps** `688571725`: no fault; 37 mistakes planted, 7 got through; two tests asked for (the server on loopback alone, the work folder its owner's alone).
**R6.7b, the conversation** `1b75e54d8`: two faults shown (a tool call given an older call's answer after a stop when a provider uses an id twice; a title of the same length not read
again), 31 planted, 17 got through, five of them asked for as tests. **Anthropic's wire** on the same commit: its lanes agree (1,049 cases); mistakes in `neue-ai/src/anthropic.rs` next.

**48** on `8e496fb2d`: round one sent. A lost last answer followed by a newer page is taken for a stranger's; a yes is held by name and not by hash.

**Since then, held up**: R6.7b's first session at `eb24e17c1` (the conversation, Anthropic's wire, the web reading it owed); B81 and B531 on hunt/platform; the 720 dp of B525 and B621
after its whole `:neue` run; 48 on `4f94dce32`. The lead knows. B624 holds on `5d9e491d1` and `0728155c0`. **Open**: the log's mend, two tests of the command-line apps.

**The command-line apps hold at `d673ca6cb`**; the mend for a silent caller on Windows has to pass there in CI.

**R6.7c, the first two groups** `305ceee1b` (session_01Sk61mSkDAW6ngFBF3uWCeZ; policy.rs is the security session's): a tool that panics ends the app on a desk, since the hook of
`neue-app/src/crashes.rs` exits before `guarded` catches; and a blank required field makes a web or a matchup with no name. Both sent. 220 odd calls are in `tools/improve/AttackScenes.kt`,
played beside `DeckToolScenes` in `ToolsFixtureTest`: give the scenes that ask for a banlist one of their own first, or Kotlin asks the real Yugipedia.

**Next, in the lead's order**: what comes back on the above, then R6.7c on `rust-work/r67c` when it reports; 5 of pair A when it is merged with `hunt/ai`; R6.7b's owed web items.
The disk here fills: delete `rust/target/debug/incremental` of the worktrees, and build with `CARGO_INCREMENTAL=0`.

**State, 02:30 UTC 24 December.** The lead's order: hunt/platform, R6.7c, r64b-studying, hunt/ai's Rust halves, R6.8b. R6.7f is the
security session's.
- **Yes, told to the lead**: hunt/platform's B528 to B536 at `fdb79c284` (B621 only with B536); hunt/ai's seven Kotlin halves to
  `c66d1c01`; r64b-studying to `9da225331`. The log's Rust half after `114c9a20b` is still to come.
- **R6.7c**, `rust-work/r67c` read to `617cb280b` (not `policy.rs`). Open with its session: the panic in `edits.rs` for a move of a
  card that is not there; `hand_odds`' `deck_size` with no top (Kotlin too); a line of Ai's that is let go of stays "playing", so
  Esc does nothing on Duel; "Sept"; a stratum's name in a pattern's id; a replay another deck's course holds out for its exam.
- **Written twice**: r67c and r72a-decks both answered the playbook, courses, replays, brain, seminars, usage and a study's tools.
  r67c's answers all 189 of r72a's calls and 19 of its 20 tests. The lead was told and has yet to say which stands.
- **`tools/rewrite/neue-tests.sh`**: `:neue`'s desktop tests with no Android SDK. `tools/rust/page_shots.py` draws without one too.
- **For whoever takes them**: `fixtures/tools/` has Kotlin's answers to r72a's four scenes, `tools/improve/r72a-hold.patch` the
  tests that hold them, and `tools/improve/Attack*Scenes.kt` the odd calls asked of both apps.
- **Next**: the mends above, hunt/ai's Rust halves when they are built, then R6.8b's first four pieces.
- **02:25 UTC.** The lead decided: r67c's tools stand, r72a-decks drops its doubles. The log's Rust half (`af85ed9d0`) is a yes:
  150,000 random texts scrubbed the same as Kotlin (`tools/improve/ScrubFuzzTest.kt` writes them, `scrub_fuzz.rs` compares). Its
  one line behind Kotlin is `255b103b1` (a reader's value whose closing quote a cut took). hunt/ai's Rust halves are read, no fault;
  the yes waits for reviewer B's run of the lanes and wrong ports.
- **02:55 UTC. R6.8b's first four pieces** (`rust-work/r68a`, `5357868ad`): read whole, its 85 tests pass, 17 of 18 planted mistakes
  caught, no odd path or number got through. Two things to mend before the yes; they are in a message to its session and to the lead,
  and not here until they ship. Read only the mend when it comes. Not run by me: its lanes, clippy, the whole gate.
- **Waiting on others**: r67c's six mends (still `911f334d8`), reviewer B's run for hunt/ai's Rust halves, R6.8b's mend.
- **03:25 UTC. R6.8b's first four pieces hold** at `6342a1450`, and Kotlin's half of the same mends at `4fb99b8fb`
  (`release-prep/security`). Told to the lead, both sessions too.
- **03:50 UTC. R7.8c, a first reading** (`rust-work/r713`, `19b2518d3`; session_01Sk61mSooCzY55RBquYXHqC). Only the two launchers
  are pushed. Every word of Kotlin's is there but for the courses of a deleted deck, which its note names; its 6 tests and the
  panel's 38 pass here. `docs/rust/handoff/r78c-wiring.md` is the list of what the other screens need from R6.7d and R6.7e.
- **Next**: r67c's five mends when pushed, then each screen of R7.8c as it is finished, beside that list.
- **04:00 UTC. hunt/ai's Kotlin mends of B426 to B429 and the envelope hold** at `7b70e66c8`, alone and joined to
  `release-prep/security` (`b555d87a5`): 33 tests. In the join `DeckGone.kt` has to say `KeepFirst.NEVER` for `load` and `newDeck`.
  `009bd0b58` (the operator's window tree) read, a yes. Left open, older than the mends: `tools/improve/AttackGoneTest.kt` shows a
  guide that is up and forgotten when its icons or GitHub's answer fail, and the person's own line lost while a note is judged.
- **03:55 UTC (the hours above from 02:55 on were guessed and are up to half an hour late).** `3125c0dcc` on `rust-work/r68a` may go in,
  with one should. R7.8c read to `1a3e33223`: one must (Remove in the replays' library over an index that does not read), then a
  yes for joining; the buttons named by place have to change before R6.7d is wired. r67c read to `1b7ec9073`: five of the six open.
- **Next**: r67c's musts, then R7.8c's mends and its remaining screens (seminars, the lab, your desk on the phone).
- **03:55 UTC.** R6.8b's first four pieces: a yes at `704bef4bf`, nothing open.
- **04:23 UTC.** B324 (`cb12d7ae9`, `52bd44a1f`): not yet. A file that cannot be saved traps the person in the World's Editor; `tools/improve/AttackEditorKeptTest.kt`
  (its two `zzAttack` tests) shows it. Next: `fcf0a7c87` on `rust-work/r68a`, then `07c30ead2` on `rust-work/r713` (the mends, and the lab, seminars and phone).
- **04:35 UTC. Two yeses, sent.** `07c30ead2` on `rust-work/r713`: `ai/stored.rs` keeps a list that does not read (taken out, two
  tests fail), six suites pass. Before the phone's line is wired its controls must be named by id and not by place:
  `tools/improve/attack_remote_moves.rs` (goes at the end of `ai_remote.rs`) sends No to another question than the one shown.
  `fcf0a7c87` on `rust-work/r68a`: preview, duel_page and neue-app pass. Waiting: B324's next hash on `hunt/pages`, and r67c's five.
- **04:38 UTC.** `ef46cdcd0` on `hunt/platform` (B541 to B543): yes, that commit alone. Its guard and app tests pass; the Windows line
  was type-checked by itself for a Windows target.
- **04:41 UTC.** The yes on `rust-work/r68a` moves to `97f3d189f`.
- **B324 has held up, round 2** (`3e469b071` Kotlin, `69f455e0c` Rust), and **B326** (`5bd106e17`, `2532fc9dd`), on `hunt/pages`. The World's
  tests pass in both; Ai left out of `since` again fails the new test. Open now: r67c's five, and r713's controls named by place.
- **05:58 UTC. Told to the lead and the builders.** Yes: `7f987c712` on `rust-work/r68a` (the quit file); `7b794fca9` on `hunt/pages` (B327);
  `b39719418` on `hunt/ai`, to join. Its must before Kotlin ships it: an offline Publish names the new guide as up
  (`tools/improve/AttackSiteOffline.kt.txt`, for `DeckGoneTest`).
- **06:15 UTC.** Yes: `fd57756c7` on `rust-work/r713`. **Not yet:**
  - **R6.7d**, `rust-work/r64b-studying` at `5c6765315`: read whole. Five musts, one root: a write that failed, or a file that does not
    read, is noted or taken for none, and the work goes on. `tools/improve/attack_crews.rs` (a file of its own in `neue-ai/tests`) and
    `attack_swarm.rs` (the end of `swarm.rs`) fail there. Of 24 mistakes planted over `crews/`, about ten got through; the list is with its
    builder (session_01Sk61mPrgGJ64LtPkd3Pfbu). Round 2 reads the mends alone.
  - `rust-work/r67c` at `69bacb48d`: six points, sent again; the app's panic hook ends the process before `guarded` can catch a tool.
  - `release-prep/installs` at `4b37a07bf`: read, a yes once run 51520575117 is green on Windows and both Macs.
- **`570314bee` on `hunt/ai`**: yes, the offline Publish is mended. Its nine commits before that (B430's stores, B678) are not read.
- **The disk**: all of neue-pages' tests fit only with `CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0`; they take about 20 minutes.
- **06:24 UTC.** `hunt/ai`'s nine commits (B430's stores, B678) are read at `570314bee`. Three faults shown by failing tests, none
  worse than before them (`tools/improve/AttackHeldMarks.patch.txt`, for `EffectsTest` and `MappersTest`): marks counted twice after a reload
  that could not read them; marks this version cannot read written over; of two presets refused together, the first still shown as kept.
  All 843 of Neue's tests pass there. **Yes, sent**; the three are a follow-up with its builder.
- **Installs**, run 51520575117: Windows green; macos-arm64 cancelled, GitHub gave it no runner, so it needs a re-run; macos-x64 building.
- **06:32 UTC.** `rust-work/r67c` at `2b416fb1e`: not yet. Its `tools/` is as at `69bacb48d`; its builder had not read the messages,
  has told the lead so and is mending. With the next hash: the six points, and `tests/common/hands.rs`, where it loosened a check on scroll positions.
- **06:36 UTC.** `4b52b582e` on `hunt/ai` (the site in Rust, B426 and B678): yes, sent to its builder. The site's 12 tests and the law's 4 pass at `9f22116aa`.
- **06:37 UTC. Installs: no, and the fault is the app's.** Run 51520575117: Windows green, macos-x64 failed, macos-arm64 got no runner. On a Mac
  or Linux computer whose Kotlin data folder is there and whose preview folder is not yet, the Rust app refuses its own folder and keeps
  nothing: `identified_or_above` (`neue-profile/src/lib.rs`) asks the folder above, which holds Kotlin's. On the lead's branch since `e54149a8f`.
  `tools/improve/attack-first-start.patch` has the failing test and a mend tried here (49 of 49 pass).
- **06:42 UTC.** The first start is mended on the lead's branch, `f5e0a25cf`, better than the patch here: yes, sent. Waiting for: installs' new run on both
  Macs, `hunt/ai`'s next hash (six pins, Rust's combos and rulings), R6.7d's mends, r67c's six.
- **06:49 UTC.** `rust-work/r67c` at `44c45c796`: **yes**, sent. The six are mended; tools 17, tools_crews 25, tools_learn 20 and the hook's own test pass.
  One small fault its mend brought: an answer after a stop leaves the panel saying a tool is at work (`tools/improve/attack-late-answer.patch`).
- **06:54 UTC.** R6.7c's record is `docs/improve/record-r67c.md`. Writing it showed that the yes of 06:49 went out with the World's tools
  (`world.rs`) not read. They are now, and asked about 40 odd calls (`tools/improve/attack-world.patch`): no fault, the yes stands.
- **07:25 UTC. R6.7d, round 2** (`rust-work/r64b-studying`, `2f27f5653`): **yes, to join.** The mends are read whole, neue-ai's tests pass, and the
  eleven mistakes that got through in round 1 are each caught. One must before the crews are wired to the window: sent to its builder and
  the lead by message, and not written here until it is mended.
- **07:28 UTC.** `0945c2b10` on `hunt/pages` (B329): yes, sent. Waiting: the Intel Mac of run 51529833857 (the rest is green), and `hunt/ai`'s next hash.
- **07:45 UTC. Installs: yes** at `64c7eeb46` (run 51529833857, its logs read) and `8e220a7c1` over it. The records of R6.7c and R6.7d are in
  `docs/improve/`. Waiting for `hunt/ai`'s next hash alone: the site's file, the pins, Rust's half of B430, and a mend the lead asked me to check.
- **07:52 UTC.** `hunt/pages` at `dfe032a49`: yes to B330's Rust half and B331, sent. Its Kotlin half (`c48d536a7`) is not reviewed here.
  Next: `hunt/ai`'s hash, then R7.10d (`rust-work/r67b-apps`), at the hashes their builders send.
- **08:03 UTC.** R6.7d's last must: mended at `3e1c76c67`, yes, sent; its record says so.
- **08:16 UTC.** `hunt/ai` at `3f1326071`: **yes**, sent; all 869 of Neue's tests pass, and in Rust the site's 14 and the duel page's 32. One should: a Mapper
  preset that cannot be written is still shown as kept (`tools/improve/AttackFullDisk.patch.txt`, for `MappersTest`). Next: R7.10d.
- **08:27 UTC.** `hunt/ai` at `301157f80`: yes, sent, for the next Kotlin release too. R6.8b's operating half is reviewer B's. Next: R7.10d.
- **08:56 UTC.** Yes, sent: `hunt/ai` at `d08afd330` (B438), `hunt/pages` at `bc6fe67cf` (B699, B332; its Kotlin B333 not read). Next: R7.10d.
- **08:59 UTC.** `hunt/ai` at `3ca924b82` (B432, B434): yes, sent. Next: R7.10d.
- **09:20 UTC.** `hunt/pages` `ed755e743` (B333, Kotlin): yes, sent. The lead's list now: `hunt/ai`'s B439 when named; R7.10d (`rust-work/r67b-apps`); then
  `rust-work/r64b-studying` at `4c8efdc90` (the panel's run with the tools and crews): what a crew's profile lets its root reach, the mark on a root whose
  provider read the web itself, and whether anything can press Start or Keep but the person.
- **09:26 UTC.** Yes, sent: `hunt/ai` at `8ba59af47` (B439). The data's move, `release-prep/installs` `e38a9b5f2..2bdf8b146`: **not yet**, no door is open to it, so nothing
  is at risk. `tools/improve/attack_move.rs` (goes in `neue-store/tests`; two of its tests need a user who is not root) shows five faults; its two killing tests pass.

## 09:34 UTC, 24 Dec: the data's move sent, R7.10d read

- The data's move (`release-prep/installs` `2bdf8b146`): not yet, sent to its builder: three musts, three shoulds, two coulds.
- R7.10d (`rust-work/r67b-apps` `ee34efb95`): one must, a yes with it. A sign-in puts back the settings of sync as they were when the
  browser went out (`tools/improve/attack_sync.rs`, the first test fails). Its own 24 sync tests, site, naming, grouping, zen and
  the hands' tests pass. Five mistakes planted: the token's and Ai's box's are caught; zen's button, the pack's hash and the
  preview's link are not.
- Next, by the lead's order: hunt/ai's next hash (B442, B443, two mends told by message), the security session's, the mends of the
  data's move, then `4c8efdc90`.

## 10:22 UTC, 24 Dec: hunt/ai, hunt/pages, the security session, and the crews behind the panel

- hunt/ai `8444a7ac1`, `1f8e1598a` (B444) and `ef47faf84` (B445): yes. hunt/pages `718dd8d9c` (B702), `be4b70aad` (B334), `68b2eeae3` (B339): yes, Kotlin alone. The security session's `85bcf8188`: one must sent; I read its mend.
- The crews behind the panel (`rust-work/r64b-studying` `464129888`): two small musts, then yes. `crew_history_law` is red, and
  neither law on who may press Start and Keep reads what a tool of the app's own does. `tools/improve/attack_crews_join.rs` has
  two tests to join. Ran: neue-app's crews, nine page suites (161 tests), neue-ai's whole suite.

## 10:53 UTC, 24 Dec: the crews, yes; the data's move, second reading

- The crews behind the panel, `1e7fee239`: yes, with one line of a test to put right (its builder has it).
- hunt/ai `ef47faf84` (B445), hunt/pages B334 and B339: yes.
- The data's move, `8d3979cc0`: all eight mended and tried again; one small must is new (`tools/improve/attack_move.rs`, the last
  test), then yes. Stuck in the middle was tried by breaking the undo: two starts say so, the third opens and says where both lie.
- Waited for: the security session's mend, R7.10d's.

## 11:02 UTC, 24 Dec: the release waits on nothing of mine

- The security session's `78501eae6`: yes, both commits. Two shoulds are with it for later, told by message.
- Waited for: R7.10d's one must.

## The lead's four of 11:14 (read by 11:55 UTC)

- **hunt/platform B550**: no at `4c1c92ede` (a library changed on another computer while its drive was away was written over);
  **yes at `fe81f2030`**. `tools/improve/attack_drive.rs` passes there, and so do the drive away twice and a deck deleted elsewhere.
  Should: a duel in play is still written over the other computer's. **B551**: yes.
- **rust-work/r710a-sync `5fbc1bf25`** (R7.10a): yes. `editing`'s `ctrl_z…` test is red on its base `fe9810249` too, and green on
  improve/a. Shoulds, Kotlin's as well: Undo all on a playbook's words leaves its entries; `Review::undo` writes a book without
  its lock.
- **R7.10d `a44cd4230`**: yes once the sign-in's state is decoded before it is compared; need not return.
- **improve/a `ea9d563d9`** (R7.8g): yes, and yes to its mend `7a69883b2`: a proposal applied whose book cannot be written no longer
  offers Apply again. Kotlin still does.
- hunt/ai B446 `467c98270`: yes.

## After 12:10 UTC

- **hunt/pages B712 `0cb1deed9`, B714 `2d9b2ba8c`**: yes to both (network table, Policy, EventOdds and parity tests run here).
  Rust's half of B712, `6f47bd336`, read and not run.
- **hunt/ai B447 to B449 `862cc5d0e`**: yes. Should: `Duels.reload` wants the same as a new duel does.
- **release-prep/security `6b56b31ab`**: yes, once `0069fe83e` asks for no `Page.bringToFront` (it takes the window's focus every
  four seconds of a video; seen under openbox). Need not return.
- **rust-work/r64b-studying `7ed3abe31`**: yes.
- **rust-work/r62-book `5b811c114`**: yes. Next for its builder: a number only other arguments than the example bring is still let in
  (`tools/improve/attack_code.rs`).
- **rust-work/r67c `f69e89f6c`**: not yet, three musts (`tools/improve/attack_present.rs` holds two).
- **release-prep/installs `b1b7f7551`**: not yet: the running version's installer is looked for in one page of thirty releases, not by
  its tag. **`85d5f5579` with `bf554e2ba`**: not yet: `sync/taken.jsonl` outlives its library (`tools/improve/attack_put_back.rs`).
- **hunt/platform `edc6720fa`** (B550 in a taken-over folder): yes, once a way back asked for the next start is not done in the
  middle of a run. Need not return.
- **release-prep/installs**: yes at `400d5cde9` (the installer asked for by its tag), at `d4ff5c480` with `38da51939` (the way back) and
  at `a1b48c55a` (B725).

- **rust-work/r67c `a304d2edd`** with `156aa4ee1`: yes. Should: "deck profile" in the reader closes without a word when the open
  talk cannot be written.
- **hunt/ai `cb88eb380`, `94d401b27`** (B452, B453): yes.
- **improve/a `4a54d21da`** (B715), **`23206fefd`**: yes.
- **rust-work/r76b `059f3ffc2`**: yes. Shoulds: a deck deleted while a package is judged; `restale` across devices.
- **improve/a `547f1a818`** (Fine Tuning's lessons): yes. Should: a test for the reader closed under the teaching notes
  (`tools/improve/attack_lessons.rs`, which passes).
- **improve/a `a17621d04`** (a writing pass over one chapter): yes. Could, Kotlin's as well: two numbers that change places in a
  passage are offered. Not run: the pass on a command-line connection.
- **rust-work/r62-book `33ae51aa9`** (a number of Ai's code proves something only where it was checked): yes. Rust's tools `the_duel`
  is red on its base: B450 is in Kotlin and not yet in Rust.
- **release-prep/security `277a5cdfd`, `00be10f30`**: yes. A should is with its builder.
- **hunt/ai `70287c2bb`, `20925f66a`** (B454, B728): yes. **`abc817460`** (B729): yes with two one-line changes its builder has: the
  notice let go of before `stop`, and in `completeTuning` too. Need not return.
- **release-prep/installs `9da6d8b8f`, `a8c3ff3d1` with `aff7dac2e`, `1f7d4702c`** (the door to Kotlin's folder): yes. A must before the
  switch ships: a link inside the folder is refused without a word, where Kotlin follows it.
- **release-prep/security `2962de133`**: yes.
- **release-prep/installs `2dd9e93f8`** (a link inside the folder is named, and stops the start): yes once `seminar-audio` is in its
  list. Need not return. A Windows junction is still to be tried.
- **improve/a `b5c793ebf` with `5d5183f89`** (B731): yes. Rust needs the same order and the same Undo.
- **release-prep/security `e5908bf4b`, `df8f4fc29`**: yes; the should on `00be10f30` is done.
- **usability/practice `201b35bde`** (R7.8f, Ai's face): read whole by reviewer B. From here: the takeover's rules and Ai turned off are
  Kotlin's, seven suites pass; **one must**: with the panel open its faces ask for frames each at its own moment, 80 a second, where one
  beat gives 54. `tools/improve/attack_face_cost.rs` measures it. **Yes at `b1d17dacf`**, where it is mended and tested.
- **hunt/duel `7b5558b52`, `7456b9e6d`** (the Kotlin half): yes, once compiled. A must that is older than them is with their author and the
  lead, by message.
- **hunt/ai `1d5af7648`** (B733, Kotlin): yes.
- **rust-work/r68a `e762b7be2`** (the channel between Claude and Ai) and `7e7a69075` (its settings, R6.8b's record): yes. Should: a test that what Ai says is kept with no key in it.
- **hunt/duel `4e7ba9642`**: not yet, one must: a player's own shut Deck is taken for a hidden card, so its top card can no longer be
  revealed, attached or summoned by key.
- The lead's **`75bebc53c`** (B750): yes.
- **rust-work/r62-book `90088080b..091b690fa`** (four for the Lounge, Kotlin): yes.

Expected: hunt/duel's next hash.

**r68a `f174181d4`, then `f01753990`** (the operator's walk): yes. Walked here, 44 answers and then 67 in each app, all alike; it needs `libxkbcommon-x11-0` beside Xvfb.
Should: name "Refused: " in `KNOWN` instead of stripping it everywhere, blank numbers with a unit only where they vary, forbid `hands::`
whole in the law test but for `setting_up`.

**release-prep/security `72b1e98d6` and `c58cfef92`** (Android's keys file): yes, once CI compiles the Android half. The second was read, not run.

**hunt/duel `4fd81f53a`** (a player's own Deck, the Lounge's seat after three minutes) and `66e2c9842` (the duel's save on a thread): yes,
once Reveal and Attach are refused again on the other player's Deck, one line in each app and a test. No other round is asked. Run here:
28 Kotlin tests, `duel_net`, `duel_saves`, `lounge_host`, two lanes, one test of the window. Of two planted mistakes the save's was caught;
that a refusal says nothing of what the card is has no test.

**r62-book `fe6d68298`** (the data's move in a power cut): not yet, one must in the harness. `power-cut.sh` ends with 0 though many disks are
lost: under `pipefail`, `cut | grep -q` is false once `cut` dies of SIGPIPE. Shown by a planted mistake with 1,364 lost disks. The mends
themselves: right, nothing lost in the plain, hot and wal homes here, and three other plants were caught. Should: a slow disk against the
update's 120 seconds, the Mac's flushes on the window's thread, and a real error before the library is put back.

**r62-book `8460350d0` and `fdf5b642e`**: yes, once `undo` in `adopt.rs` waits for what it copies before it names it, one line. No other round.
The script fails now when disks are lost (planted: 644). `rust-power-cut.yml` has not run; its Mac job says what a save costs there.

**hunt/duel `45f672551`** (the Field Zone and a card the library does not know): yes, by reading.
**hunt/ai `25e96e2be`** (B461, Rust): yes. Should: a test that a unit gets nothing with the switch off.
**hunt/pages `38eccd29d` and `0aafe6e81`** (B347): not yet. A short word heard is looked for with `lastIndexOf` and found inside what was typed
since, which is overwritten: "I play I, In short" with "I draw" heard becomes "I play I, I drawn short".

**r62-book `7d250c103`**, **B756** (`8f91fb24d` Kotlin, `ca8221a8e` Rust) and **B348** (`be427d431` Kotlin, `9f8f46058` Rust): yes. Should for
B348: Talk pressed while the model is fetched for the duel leaves talk mode on with nobody listening.

**hunt/duel `807e1ebc0`** (the other player's Deck shut again), **B347** (`f37348f58` Kotlin, `74ebc225e` Rust) and **B348's last corner**
(`62a0bdf3a` Kotlin, `1f8b1d860` Rust): yes. `b19c5e274` (B346), under them, was not asked of me.

**r68a `2d959d514`** (B810 to B813, the walk on other systems, the operator's night): yes. **hunt/ai `25e96e2be`** (B461): the yes above is taken
back. It is B810 mended a second time, without B811: a unit that names no deck is given the one open in the builder, and refused. Keep r68a's
code and hunt/ai's test. Should: a test with another deck open.

**r72a-decks `9942ddac0`** (the builder's logic asked step by step): yes. Each mend is what Kotlin's classes do. Twelve pieces taken out one at
a time: the committed scripts catch six, 600 fresh ones four more, and two nothing catches. **`5aee6f239` with `dd4351b34`** (B760 to B762):
yes, together, for the fixtures.
**hunt/duel `1c4a151e5`** (a duel over a slow line): not yet. A move refused while Ai moves in the Lounge can never be asked again, because the
next update brings back the older number heard.
**usability `aad5a262b`** (B870, B873), **r76b `da2b260ee`** (B880), **r67b-apps `e82c3654f`** (B791) and **`a01da7655`** (B793): yes.

**hunt/duel `65b0aa3cf`** (the slow line's cure): yes. **r68a `b7fa7fc4f`** (Kotlin's four, B813, B815, B816, and two advisors for what was read
outside): yes. **r76b `79179df5c`** (a card's art alone fills the window): yes.
**hunt/ai `d07e2210b`** (B456 to B460, B462, B811, B812): yes, but for one must in `55ef23651`. After the app closes under a swarm that does not
go on by itself, the person's *Go on* is refused: the run is ended as it is opened.

**r72a-decks `f0dbb8874`** (B770): yes. `PageFixtureTest` (`c7227a3e2`) stands on a machine three times too busy.

**hunt/pages `319e2e4e9`** (B349 to B356, Rust): yes to B349, B350, B351, B353, B354, B355 and the tools' fixture. B356 waits for one
must: a lesson begun from a long chat reads that chat back too, and its review shows what the chat taught as the lesson's. Kotlin
reads a chat back only when a new one is begun or another is opened. Should: tests for the two guards on the connection, and for
another deck opened being no cut.

**Later the same night.** Yes to hunt/ai `53083027a` (B459) and `8730af7f7` (B465), both apps; r68a `bd7d3acc1` with `e98b49a71` (Kotlin)
and `6bf0b406d` with `1f863e1e9` (Rust); hunt/pages `97c6c45c4` (B356), `761c53724` (B357), `4439a0ded` (B352) and `e30198dcf`.

**r62-book's B808** (`86145a4cd`, `42a38f801`): the rule is right, and two musts are open in the playbook. An older app that writes the
playbook drops the fields it does not know with no time moved, and that is now taken for an edit: no time moved should be no edit. And a
check let go by a clock behind leaves the time as it was, so the proof comes back: the stamp must always move.

**The fortnight** (`c9db3165f`): with syncs cut off midway, or one in between, its judge does not see a whole file lost (two files taken
away after every cut, 0 wrong in 38 rounds). A check that every path ever held and never deleted is still there finds them; with it, seeds 1
to 4 with cuts lost nothing in kk, rk and mid.

**After that.** Yes to r68a `e3d823d4a` (B815, Rust) and `df5bd0a34` (B817, Kotlin), and to r67c `1ddd82be8` (B890 and B891, both apps; B892 is a
question of design): both apps' pages are the same byte for byte (10 of 10), and the walk in Chromium asks 7,000 things with no fault
and notices all 18 it is spoilt with.

**r62-book's mends.** Yes to B808, both apps (`86145a4cd` with `10412c2a9`, `42a38f801` with `354642215`), and to the fortnight's judge
(`c9db3165f` with `23bf5211f`): it now finds the two files taken away after a cut in every seed, and seeds 40 to 43 with cuts lose nothing.
Should: Sleep's own stamps (`SleepOps`) can still leave an entry's time where it was under a clock behind; and R8.md's row for the
302 syncs cut off was counted by the judge before this one.

Yes to r62-book's B809 (`8b0c7f3c5`, Rust) and to hunt/ai's `d00987fb4` (both apps, for after the release).

**B900 and B143 in Rust** (r710a, `3d9aa7c55`, `0a2199826`): the design is right. 24,000 tangles of three devices, with games, a file that is
one thing, wrong clocks and syncs cut off midway, lose nothing (`docs/improve/critic-sync-tangle.rs`; it runs as
`neue-core/tests/critic_apart.rs`, `COUNT=`, `CUTS=1`, `SKEW=1`, `NOTOOK=1`). One must: *Forget everything* leaves the copies in `sync/kept`.
Kotlin's half needs what a cut sync took to be remembered (`took`, B551): without it 3 plays of 12,000 lost a line.

Yes to r67c's B6, B7, B8 and B660 (`c9833dfe7`, `ccd84f89d`), to its B892 (`d16961cfa`), and to hunt/ai's B466 (`5f5b731bb`), both apps.

**The sync release.** Yes, both apps, to r710a's B900, B143, B145, B146 and B551 at `4594a38e3` (24,000 plays of the tangle lose nothing), to
r62-book's B809 (`f2fce84db`, `75450c56e`), to r64b's B142, B140, B127, B128 and B681 at `08482fccf`, and to r67c's B841 (`137d4b9f8`,
`9388e62f9`, `0e5f13f57`) and B184 (`c66df53d2`, `2e3814a9f`).
Where r64b joins r710a, `ConflictRule.SHOOTOUT` needs its line in the engine's list, in `joined` and in `reads`, in both apps: without the
last two it compiles and hands are merged key by key, or a torn file stands for a whole one.
Should: a file of hands that does not read is still taken for none by Shootout itself, and written over.

**r64b's seven, at `3e8dc2781`.** Yes to B634 `e338d0dd1`, B647 `706d212ac`, B630 with B633 `a5e348565`/`fdae2d024`, the
file of judged hands `d2aec5560`/`3e8dc2781`, and B646 with B625 in `ae4c8fb4d`. Not yet to B626 in the same commit: one must
is with r64b. 29 Kotlin tests pass and eight planted mistakes were each caught; Rust's tests of what it touches pass.

**r62-book's.** Yes to B850 `9893021f2`. Not yet to B814 (`ea5dec37e`, `bd8ff51ce`, `33bd5c7f6`): nothing is deleted that should
stay, but no crew of a Heavy Swarm campaign is ever cleared. "Stopped" is looked for in `campaign.json`, where neither app writes
it, and a unit's crew never logs that its run is over. Once mended, a unit's draft that waits for a Keep must hold its crew too, and
a test must use a campaign the app itself made. Tests pass, and three planted mistakes were caught.

**Reviewer C's.** Yes to B16, B18 and B19 in both apps (`ef7611472`, `f4deb76f2`). Kotlin's search tests and fixtures pass, and the
three lanes and the viewer's tests in Rust.

**B814 again.** Yes to all of it, with `b579a34bd` and `e54aeda7c`: a campaign's crews are cleared unit by unit, and one stays while a
draft of its unit waits. Its tests pass and four planted mistakes were each caught.

**r67c's.** Yes to B12, B22, B158, B159 (`2f1425adb`, `cabcaedd3`) and B894 (`6d3ea3e2e`, `94903431f`). One should: the prose pass
refuses a title that another chapter has even where the pass left it alone. Kotlin's tests and five lanes pass; the walk not run.

**hunt/ai's seven, at `ba2b4fda8`.** Yes to B467, B468, B469, B471, B472 and B473 in both apps. Not yet to B470: reviewer B found that
a message whose first step was a tool is sent again after a Stop, so an order can be carried out twice. I had missed it.

**Reviewer C's B986** (`422f71b33`): yes. **r76b's** `15ffbaabf` and `352fa325c`: yes.

**Two tests that fail now and then**, both in the lead's base: `a_swarm_the_app_was_ended_under_is_carried_on` (`neue-runs`), 2 whole runs
of 14, which may be a real fault (hunt/ai has it); and `what_is_clear_is_left_out_and_not_a_pixel_is_changed` (`neue-pages`), 1 of 7,
since another test switches Skia to its fast drawing between its two pictures (r76b has it).

**Sync's join** (`a972fd842`, r710a with r64b): yes, both apps. `SHOOTOUT` is in all three places; 12,000 tangled plays lose nothing.
One should: a Rust test that a line kept under another library's mark is passed over, as Kotlin's `SyncTakenTest` has it.

**Also yes**: r64b's B626 (`9ddbedf2d`), so all seven of theirs; r67c's B893 (`02ec0fe7d` with `4c46f999e`, `82ffef9b7` with
`e12393719`); r76b's `2d7721bf4`, `8c08e373d`, `b4f967806` and `98d88675f`, which mends the test of Chessy's pictures that failed by chance.

**Later on 25 December.** Yes to hunt/ai's B467 to B474 whole at `c6ac2d0bf`; to r67c's B895 to B898 at `ac2bf43c5`; to sync's join at
`9e48e2717`, in place of `dc1559641`. Of r68a's seven (`a8ad8f520`, `d1d53ccb6`): yes to B93, B663, B666, B819 and B828; not yet to B418
(a clock that stands far behind for a moment starts each schedule once more) and B405 (one file spelt two ways has two writers).
Reviewer C said yes to `4cc8ee17f` and `1906802ee`.

Of r67c's `4501284a6` and `e8cbc5571`: yes to B842; not yet to B844 (*Keep* lets the words go when the file could not take them).

Then yes to B844 at `d70019f1e` and `bab805bb2`, and to B418 and B405 at `9cd72018d`, `47c2ba06c` and `ae0dbc3ce`. Of hunt/ai's fifteen
(`4269913f4`, `1b2d3006b`): yes to twelve; not yet to B435, B436 and B697, with `tools_pins` to be pinned again. B901 went to r62-book.

Then yes to B843's other dialogs (`db5a091d0`, `1ccdd83b1`) and to B435, B436 and B697 (`29e462a2d`, `c7cd51fce`, `2b0b316da`), so all
fifteen of hunt/ai's are yes. A test that draws a scene thousands of times must close each picture, or it takes all the memory.

Then yes to hunt/ai's addition to B437 (`d5445c041`, `826e3834e`) and r67c's tip `0c1c1d8d1`. Of B958: Kotlin `f9a983fc0` yes; Rust
`36642abc7` not yet, since the Decks list measures a row at 400 dp and not at its own width, so rows jump as it scrolls
(`tools/improve/attack_decks_rows.rs`).

Of r64b's `9ed634933`, `8f09125c1` and `129ee3226`: yes to B1011 and B1013, and to B1012 in Rust; in Kotlin one must is left, that the
desk's keys file says when it could not be written. DeckGoneTest failed once by chance at line 113.

Then yes to the keys file's write (`a2c8c0155`, and the merge `c4488f684`) and to B958 in Rust (`36642abc7` with `ad6b56725`).

r72a's `d16b813c5`: yes, with a should for a test of the pick let go and the Terminal's prompt.

release-prep/security over `233f49192`, but for the slow listing: yes to `0561f6638`, `2358b0122`, `b7b7642ea` and `c0f91497c`; not yet to `d1e1ff362`. 30,637 files of proposals, reports, checks, hypotheses and schedules were put to both apps, and no sound one that Kotlin reads is refused by Rust. Two other writers of the brain's checks in Rust still take a damaged file for an empty one (`ai/memory/supported.rs`, and a sleep's Keep through `tools/brain.rs`), and no test holds the strict reading in `brains.rs`.

Yes to `1d53fd971` (B1009's row, its numbers replayed in Rust with and without its one line) and to r64b's `f6717dadc`, `6f10904df` and `09128079e`. The Windows-only tests were not run here.

Round two: yes to `d1e1ff362` with `e59e26f3c`, which mends both writers and a crew's list of writes, and to `410176071`.

B1066, r68a's `0f7879487` and `af6cdea04`: yes. A should: Kotlin's bound on what was written meanwhile (`it.first >= number`) is held by no test, and the row still reads open.

B1086, usability's `cfa224f02` and `a01e1efb1`: yes. The notes of 500 real releases read the same in both apps with no word lost. A should: no Rust test holds the headings' weight.

B34 and the rest of B401 in Kotlin, r68a's `0aec623bf` and `c0c18aaf5`, and `b076dbe36` for B1066: yes. `*+` finds the same matches as `*` in every string of up to eight made of digits, points, commas, `%` and spaces. A should: the percentages of `ChapterPass` take seconds where thousands of numbers are joined and no `%` follows.

B888 and B1014, improve-a's `c2c5e10f2` and `4ee7d3525`: yes. Shoulds: Prep's "is it ready" still calls a deck not legal while there is no card pool, in both apps (by reading), and no test holds the menu's words or the tip on Rust's bar.

Improve-a's `861d00707` and `c48718fe3` (what Ai is told with no card pool) and `goal_count.rs` as `ca53f62f5` joined it: yes. Ai's `prep_state` shares the should on Prep.

Yes to B1071 (rel-installs' `175da73d5`, `91314214f`, `370d26222`), to r68a's `7f0c26465` and `795f8b185` (B1101), to usability's `e431a0721` and `92f604e8a` (B1033, B1034, tried alone over `330065ae5`), and to improve-a's `2f8179e9c` and `451ae30d7`, which end B1014. A should with B1033: in Rust, Table, The card opens the drawer where the last card was left.

r64b's one way for a file to take another's place: yes to Rust's `e31486860` and `7ea34e5c9`; not yet to Kotlin's `c93016c7f`. The way itself is right. With one file refused, three of its callers fail where they went on before: the reading of cards' effects, a restore, and a duel's review.

r68a's B730 (`e2e581e80` with `5443d59fa`): yes, as a second reader; its Windows scripts job is still to be seen green. hunt/ai's B475, B476, B478 and B479 (`783cfec4f`, `1767563e8`, `62135393b`, `94a4a0f42`, `c01e8520c`, `f2cdf8392`): yes. Shoulds: Kotlin's `ClosingTest` passes without the line it is for, and two of Rust's lines are asked by no test.

Round two of r64b's writing of files: yes to Kotlin's `c93016c7f` with `d6844ff99`, to Rust's `8193e3e81`, and to `cc11f98b1` (B79, B693). A should: a render whose place is held is deleted, though that is just when the person has the earlier video open.

B1080, reviewer B's `8432f05d4` and `761286b3d`: yes to both, and the row stays open. Coming back to Shootout with another deck open while Ai sits its exam still reads that deck under it, in both apps (`follow`, `look`).

25 December, evening. Yes: improve/a's B1014 (`e3213db25`, `5913b5e6e`); r64b's `2dbc2387b`, `e2820211c`, `4e72ac436`, `b97eafb5a`. Not yet: r712's Lounge
(`120b19c32`, `5fa95bfa1`), right in what it does, but `neue-lanes --test coverage` is red with it. r64b's `79b14bed7` turns the same test red.

25 December, night. Yes: reviewer B's `0953ad15c`, `a4ce05b65`, `f8bce6c3d` (B1080 may be closed); usability's `0ff8961f6`, `8b8ba365a`, `0785d5f5b` (B1036 to B1039);
improve/a's `e53a5d50a` only with `2001c520f` and `ed73c50bc` (B1099, B1143), and `9e3e65c41`, `516a9655f` (B1142). r712's mend went to reviewer B.

B1150: yes to Kotlin's `ec6fce269`; Rust's `7863a47b0` not yet. Another deck chosen during the exam and the first come back to: the exam's result is not shown, and a hand
erased meanwhile is in the file again. In Kotlin a hand erased during an exam comes back at Ai's next answer, and did before.

26 December, after midnight. Yes: r712's `c4eb43cbf`, `f6cf361de`, `6944550e9`, `a0609c2c6` (B1144 to B1149); r64b's `219cac4c4`, `cdf682e97`, `a3d9b39ec`, `d962289ea`,
`93edd7611`; improve/a's `9ada0a3d9`, `dcdf59d49` (B189); reviewer B's Kotlin `4aa64b59c` (B1180); r67b's `433087ab7` (B1183, B1184) by reading, once an emulator has shown it.
Not yet: reviewer B's Rust `7863a47b0` with `54578b5b3`. Ai sits its exam on the builder's deck, another is opened there and deleted, and the exam never ends.

26 December, later. Yes: reviewer B's `7863a47b0`, `54578b5b3`, `1c99e85ff` (B1150, B1180); usability's `88fa2aa40`, `b64307759`, `9592ebb2e`, `53b123eeb` (B1160), and
`29e9f5957`, `0c9becebc`, `5c676875f` (B1036, B1038); improve/a's `docs/release/kais-week.md` at `63e69ac87`, once its PowerShell has run on Windows, and the draft of 2.0.0's notes.
Then yes to `428db3b63` and `68eaa8bd2`: a question typed to Ai is answered through Undo, and no turn is asked for twice.
Left as a should: a budget typed "1,50" is read as 150.

**B577** (hunt/platform `1562a5546`, `cc2310e4d`) and **B1195** (review/c `92ced51cb`, `d30c9f4c4`): yes, run in both apps.
**B1190** (r710a-sync `ad9c059e1`, `1f4d76bdf`): not yet. Sync rests, but a change in what an open phone is shown now takes 185 to 355 s to
reach it, against 25 to 35 s before: the old unrest was also what carried it. Timed by a change put into the feed at ten quiet moments, in the
harness of `an_hour_with_a_phone_paired_and_nothing_changed_is_quiet` (`neue-ai/tests/remote.rs`).

**B1190, second round** (with `92d8d5cc2`, `a5048cb1c`): yes. A crew's end, a question and a Keep each reach an open phone in 20 to 30 s, with 22
or 23 whole syncs an hour. Left as a should: a crew at work with the phone shut makes 180 an hour. For a row: two desks on one place, each with a
phone paired, write over each other's feed without end.

**B1200** (review/c `5dee484b8`, Rust alone): yes. Every field for a whole number was matched against Kotlin's, and every character tried.

**B578, B579** (hunt/platform): Kotlin (`2561dc386`, `87774ba92`, `4f66c62d6`) yes. Rust `a3d1d31e9` not yet: in a line read from the right the
caret jumps to the right edge behind a Latin letter or a figure (`text::caret`), stands a letter off on a slide (`Laid::caret`), and the arrow
keys run against the arrow (`Field::goes`; Compose goes by the line's side). Pictures of an English person's app are still to compare.

**B1193 and B1214** (rust-work/r76b `bd68a1bb1`, `d75c0eec7`): the pages of B1214 yes. Not yet: two kept copies of one minute read alike in the menu of
*Put back*; `DialogsHaveRoomTest` lets a button through that its own box squeezes to 10 dp, and its *New match* finds the button, not the dialog.

**B1193 and B1214, second round** (`38715e074`): yes to both.

**B1151, B923, LATER 35** (improve/a): yes to each, `1f84bce880` with a should: where its window cannot be made, the wait for the library is unseen.
**B580** (hunt/platform `010f6f0f0`, `181e34398`): yes.
**B578, second round in Rust** (`5d850b78f`): the three are mended; not yet, since the caret goes to the line's start behind an emoji of several signs
or an accent typed apart, where Skia has no box for the last sign alone. On a slide that is older.

**B1058** (r72a `32c6ab4df`): yes, watched frame by frame at four phone sizes. **improve/a's `92c28d676`, `6e8891e50`, `a6303a735`**: yes.
**kai's week and what is left** (improve/a `09800afad`): two sentences to mend, the swarm's minutes on day 4 and what *Put back* is said to hold.

**B578, third round in Rust** (`a952a59a8`), and **B581** (`51ad5326e`, `99685ff51`): yes to both.

**kai's week** (improve/a `0e5f599c4`): yes.

**B1059** (r72a `86ea1fab5`): not yet. A row of the pool's cards stays on a phone lying down, at every size and letter asked for; but the search can be
scrolled out of sight while it is typed in, and typing does not bring it back, in both apps.
**Half an hour on a phone, from nothing**: `docs/improve/half-hour-on-a-phone.md`, nine wrong turns, four of them new. To walk a phone's window, `4967c571d`'s
change to `neue-app/src/main.rs` and `NEUE_PREVIEW_PHONE=360x800`; the window needs `xdotool windowfocus` before it hears a key.

**B1059, second round** (`54e206894`): yes.

B1241 (`1b4e113da8`), round 1, not yet: phones upright are whole at 200 %. Still cut are "Thinking" on an upright tablet at 130 %
and up, and on a phone lying down "End turn" and the phase now. Its test takes a word cut in height for a small one.

B1245 (`85adb5b85f`, `b4d0585b44`), round 1, not yet: the new sentence is right; an error without words is still told by its bare
name from the other branch, on the phone and on Kotlin's desk.

B1241, round 2: yes at `c890ac82a`. Lying down at larger letters the phase next is left out, and the phase now and "End turn" are
whole; ordinary letters wait for B1257.

Lists on a phone lying down (`c348f68ac`), round 1, not yet: the same to the pixel on tablets, the desk and ordinary tall phones, but a
tall phone 540 dp wide gets Ai's two dialogs side by side, since the mend asks for a width and not for a phone lying down.

B1245: yes, at `0d1e5b1cbb` (Kotlin) and `ba203a7a9d` (Rust). B1246 to B1250: yes, at `33347141e` and `7fa0cd4d7`; the words of
B1248's note could say what was left and the way back.

Lists on a phone lying down (B1261 to B1263): yes, at `8b2ca52c1` (Kotlin) and `41a3c2281` (Rust) over `c348f68ac`.

The eleven redesigns of `usability/practice` (`5b883885f`), tried together: `docs/improve/eleven-redesigns.md`. 10 and 11 are not
ready; 1, 4, 8 and 9 have a change each.

B1274 to B1277: yes, at `83f4c78aa` (Kotlin) and `5089d5c8c` (Rust). The keyboard's part has been on no device.

Entry 113, a damaged backup (`7564523ffa`), round 1, not yet: a file cut between a campaign and its log puts the campaign back over one at
work; a course without its notes; and the words do not say that what comes back replaces what is here.

Entry 113: yes, at `58f3019e64`. Entry 118 (`30911ac4ef`), round 1, not yet: after ten hands the sentence names a card that three others
beat on the same page.

Entry 118: yes, at `6d8dc0a0ee`.

The last Kotlin release's pages, read at `0357a9490`: no, for one red test (`BuilderBarTest`, against B1276); 48 dp in place of 64 mends
it, in Kotlin and in Rust. Nothing found that loses work.

Usability's mends of the redesigns at `77aab46bc`: yes to 1, 4, 8, 9, 10 and 11, tried by hand (`docs/improve/eleven-redesigns.md`). A duel
for two on a phone lying down is not yet to be played. Three mistakes planted: two were caught. No test falls when a siding plan of six cards
and more runs out of its half.

B1280: yes, Kotlin `1093cd388` and Rust `0dc9a4853`.

r72a's four pairs: yes to B1276's bar (`090ec5b73`, `1b305dd9b`), B1282 (`fcd172442`, `10316dee3`), B1293 (`495bb0ff4`, `c48ed4e87`) and
B1288 (`fb7fa9212`, `db2a0505f`); the row of B1288 is theirs. With the bar in, the no on the release's pages falls.

Paused on 26 December, unfinished. Tests that lean on one another, both to be taken by their hash (this branch's tree does not hold them):
`524572de4` over `0357a9490` (LabTrial, PhoneDialogs, DialogsHaveRoom, UnsentKept) stands in the opposite order; `1be53e3e25` over hunt/duel's
`e7cf2e71b` (DuelNetTable, TableOfOthers, a test's duel ends with it): its two classes pass, its whole run in a shuffled order was stopped.
Open: `LoungeMatchFlowTest.howMuchWaitsIsWhoeversWhoSitsThere` falls four times in five (hunt/duel's, told);
`ClosingTest.aDuelThatWasNotKeptBeforeTheCloseIsNamed` fell once in five runs, not understood; the lead's message of 17:55 and B1361 are
not read or begun. Usability's `30ff1a315`, `561a19b90`, `0fb395c3e` and `0fd9dba8c` (joined at `a252f1027`) are read and nothing was found;
they were not run or tried by hand, so there is no yes.

28 December. Taken by their hash: `19179010d` (BeforeTheyAreRead, BackupRoundTrip, AsItStands); `560de35da` was left out for B1372. All of
`:neue` in a shuffled order: seed 303 on `19179010d`, 1,792 tests, and seed 404 on `f38d72d258`, 1,802: none fell. Yes to a night's run going on
by itself (`94062982e8`, `b2f51e491a`) and to a run's end answering its own cards alone. Not explained: `AsItStandsTest`'s backup without its
duel, once; `ClosingTest`'s duel, once.

29 December. Usability's `561a19b90`, `d127afc10` and `46a151f1a`: yes, tried by hand; `30ff1a315` (B1292) by its test on the line
(`docs/improve/eleven-redesigns.md`). Their branch as a whole is not to be merged: its tree lacks mends that the line has, B1292's own too.

**29 December.** The red team's list, both halves, read in both apps.
- `hunt/ai` at 70e669126b: yes to B1381, B1395 to B1400 and B1404. Two noes on the way, both mended: Rust's `hurt` was red (an entry that cannot be written was taken for an empty one, 03c9096921), and *Forget everything* kept the lesson under way in Kotlin (49fa9673fe). The commits cadf947cb1 to cfa93e992e go together, and so do 49fa9673fe and 4aeb72089f. Could: in Rust no test goes red when the reviews that wait under another are left by *Forget everything*.
- `improve/a`, `b1391.patch` over 40212855b: yes to B1392 and B1394, and to B1391's judge itself. Two musts are open: a source with a date in it ("general knowledge, 2026-12-28") passes as something read (B1393), and Rust's `ai_shots` is red because the longer tool words lift the panel's count to "≈42k": its pictures are to be taken again. Should: plans near the form ("1. Going first, out:", "Going 1st, out:") are neither read nor refused; true words such as "Watch for X from the side" are refused; Kotlin has no test that the desk hands G12 and G13 to the gates.
- `b1391-tests.patch` (2c2d97b61a): yes.
- Not run: Android, the whole of `:neue`, the rest of `neue-pages`.

`3449d6be17` (Jackson 2.21.7 under Anthropic's library): yes, once `AnthropicOnADeviceTest` is green on the emulator. 2.19.4, 2.21.7 and
2.21.10 write the same bytes for the same strings, half an emoji too; 50 tests of the wire are green. 2.21.10 mends five more, and is as
good for us. Not tried: Android 8 to 13.

B1407 (`1336492503`, `324b4df195`): yes, with one line to move in both: the count of stops is to be read before the look at whether Ai is on.
`dc2935652b` over `d642789330`, a test's own mend to take: `a_campaign_stopped_leaves_the_others_at_their_work` fell in two runs of sixteen on
the line itself.

B1391 to B1394, the new `b1391.patch` (`47e42e2d90`, six commits on `630ba7eda7`): yes to all. 122 cases of my own answer alike in Kotlin and
Rust. Should, small: "Side out 3 …" of a card in neither deck passes in a playbook's words, for `tellsToSide` knows only the two decks'
names; "side out" or "side in" with a number after it is enough to ask for the form. No stored plan is reached by it.

The two commits after it (`614a051ec2`, on `4552dfffd7`): yes; the should above is closed. 159 cases answer alike in both apps. For LATER: "side out
x3", "all 3", "up to 3" and "three" of a card in neither deck pass; "Most lists side out 3 ..." is sent back for the form though true.

B1404's lanes (`fde16441ce`, `66ee5717ae`): not yet. `swarm-waits-tests.patch` beside this note, one commit over `66ee5717ae`, fails on two
faults in both apps: one unit that waits bars its whole part, so a deck with no field stands still though a connection works; and a
seminar's part given up three times for want of a connection is never read. All its other cases pass.

improve-a's `cards-unread.patch` (`7a5a6f0f6f`, three commits over `8d02b6a912`): yes to all three. Should: `playbook_check` before the cards are
read still takes a line's proof away, in both apps; `checks-before-cards-tests.patch` beside this note, over the three, fails on it.

B1404's lanes, second round (`f30dd63cc3`, `3fb4a4598e`): both musts are mended (their tests are on `hunt/ai`, `aa4d3d0b61`). Not yet for one
line it added: a unit given up counts for nothing in its part's rest, though it may have worked and been paid for. `swarm-waits-tests-2.patch`
beside this note, two commits over `1c8f785eda`, has the test, and steadies `one_that_waits_does_not_stand_the_night_still`.

B1404's lanes, third round: **yes** for the whole chain `fde16441ce..309cbe1504`. The part rests again. Run at `309cbe1504`: Rust `--test swarm`
83, all 407 parity lanes, and the lane red with the old fault put back; Kotlin's three swarm suites 21, and `ParityFixturesTest`.

improve-a's `cards-unread.patch` at `5a4e40c15b` (nothing proven is let go before the cards are read): what it names is right in both apps. Not
yet for what a Heavy Swarm campaign does in that time: a part rated then stays low once the cards are there (it was so before), and a check unit
that cannot run is begun at every step (new with it). `campaign-before-cards.patch` beside this note goes on top of it: the tests, then the one
line in each app they pass with. The lead takes both commits as B1414. `neue-runs`
(183) and six of `neue-pages`' test files (131) pass with them; the lanes, the full suites and Android were not run by me.

B1417 (`dbbd2d5724`, a sync that cannot read what it last agreed ends there): **yes**. `sync-held-at-its-end.patch` beside this note, one commit over
it, holds each of its files as the sync ends, at two moments: five of the 40 lose an edit or a deletion before the mend, none after it.

**30 December, the builds for after the switch.** Yes: the release that refuses itself, `62ba091bb1` on `release-prep/security` (95 cases, 71 planted
mistakes, and probes of my own); Claude's seat whole, up to `e954705d52`, which mends all of the first reading. Not yet:
the lint rules' form, `a7abd6f761`, with three: what a run proves is not an entry's words, a card's name inside a longer one, and a stop by a proof that
is gone. A sync by an app that only carries the rules' file loses none: 1,499 plays in chance order, 18,083 rules made. An older backup put back there does.

The two forms of 133 on `rust-work/r710a-sync`: **yes** at `689daf0d33` and `55b57cd34c`, which mend the three musts of the first reading. Ai cannot quiet the notice
that the app's own skill changed, games Ai logged do not count, and what a proven thing cost is shown and not ranked.

Held questions for Claude (`089e8d7948` and `874f889278`, `rust-work/r68a`): **yes**. The tray itself, which it stands on, was read by Reviewer B and not by me.

The build of a skill's versions (`a7fe1402a1`, `edb124e0d8`, `9d6a44ae36`, `11a85a7f6b`): **yes**, once its kept answers are written and the whole parity has run.
Each sync read every kept text again, 0.97 s for 2,000 of them in a debug build; `5065bc16c2` reads them only where something changed, and has my yes too.

The build of what is weak (`6b8aa33da5`, `8f3750b488`): **yes**, once its kept answers are written and all of `neue-pages`' tests have run. With the builder: the
person's own lost games stand under "How Ai's work fell short", and losses of next to nothing crowd the list.

The morning report's form on `rust-work/r64b-studying`: **yes** at `86dfe2fd13`. It says "not known" for every deck a record that did not read may be of, shows what was
taken back since, keeps the first of two changes to one line when the second is undone, and counts all that waits for the person.

Claude's seat at a deck's goals (`rust-work/r68a`): **yes** at `7b95584c73`, with `7d089d63fb`, `98000eb0c9`, `e1d6051bfd` and `2d4f2bd316`. A goal that brings nothing is
not kept alive by putting it aside, and only what is found after Claude's measure was said counts. What the scripted night is to try is in `the-scripted-night.md`.

133's last mends (`48d7380df2`, `a8fea9e0f6`): **yes**. Its kept answers (`d182d4e739`): not yet. `memory_and_the_guide` fails at every run, since a version's file is
named by a hash of its moment.

**132, round 2 (30 Dec, `38eacf1c09`): not yet.** The longest card name and the stored proof are mended. Open, and with the builder:
a run is still said to prove the free words of an action and an end board; `playbook_write` writes what is left of a call without
checking it again; `set_front` and `set_outline` ask no rule; a person's complaint that repeats the mistake stops their rule. One round is left.

**132, drafting and noticing (`62e425db86`): yes**, on top of commits that wait for round 3. **Asking before a siding plan is changed**
(`cbf214bf09`, a form, not built): yes, once it says that a yes is spent when it is done.

**132, round 3 (`b932a3c1b6`): yes**, with two mends to be in before it joins: `needs_proof` excuses only the move a run read, and a
seminar's speech stops a rule only by a plain instruction. That commit is read alone.

**132, whole as built (`3ff86bde70`): yes**, all its commits together, on the builder's full check ending green. The form of asking first
(`d8dd59e1c7`): yes. Known: a rule that wants a run refuses a new line too; to be closed by running it before it is written, never by letting it in unchecked.

**129, the build (`3ad439e763`): one must, then yes.** *Read it* pressed before the new report is laid out opens the night before. All else read and right.

**133, the kept answers: yes** (`d182d4e739` with `6f7eb412c0`, `d9c5cf2fe5`, `f9385fa107`). All of 133 that was sent is read.

**129, whole as built (`dd96c63a96`): yes.** Its kept answers come in one last commit.

**129's kept answers (`e975888919`): yes**, with `d9c5cf2fe5`'s two lines in `tests/answers.rs`, without which its words' test panics.

**132: yes, with `9165c135a7`;** the builder's full check ended. **Asking first, the build (`a568edade2`): not yet.** A change to the deck
leaves the question dead for good, and a reason of Ai's is shown bare among the app's own words. Both are with the builder.

**Asking first, whole as built (`a568edade2`, `8c811fad15`, `46cf0cb98c`): yes**, on the builder's full check ending green.

**132, a line run before it is written (`99f6706057`): one must.** What the person writes during the run lands in the agent's write in the
crew's review, whose Undo would take it out. The rest is right.

**132, whole: yes**, `99f6706057` with `78fa2bdd9a` as well, on the builder's full check ending green. `playbook_check` had the same fault
before any of this, on the lead's line too: the lead has it, for a number.

**Asking first, fitted to the tray reviewer B passed (`a09a8a6610`, siding's part): yes.**

**B1446 for the lead's line (`2b895dc55d`, a patch on `1883c26c35`): yes**, tried with the mend and without it.

**The scripted night (`011565c62d` on `hunt/ai`): not yet.** Green in two orders here and made as asked, but five cases pass without looking.
The musts are with its builder, what it shows of the app is with the lead.

**129, what the scripted night showed of it (`5379a944e3`): yes.**

**What the scripted night showed of 132 (`272c61b8d3`) and B1449's first part (`40bd5f49ee`): yes**, with one old test in `mapper_runs` to be mended.

**B1448 (`d1f0ca6dd7`): yes**, with `bb952116be` of the night.

**r68a's IMPROVEMENTS 108 (`0ba24b1118`) and B477 (`7b42804d28`, `f02eaf5d8b`): one small must each, then yes.**
**kai has not said yes to B477**: whether the person goes on in a scheduled run's conversation is still kai's to answer. It is built and read to be
shown, and joins on kai's word alone.

**31 December, 02:40 UTC, where each piece stands with me** (the ten lines asked for by 2 January)

- improve/a, 132 and B1446: yes. B1449: yes, but for names told as they are stored outside the tools' folders (`1c6f764b01`); one mend.
- improve/a next: the kept answers, LATER 40 and 56, IMPROVEMENTS 115.
- r64b, 129: yes, whole. r710a-sync, 133: yes, with its kept answers.
- r68a, 130: yes. IMPROVEMENTS 108 `0ba24b1118`: one must. B477 `7b42804d28`: one must, and it joins on kai's own yes alone.
- hunt/ai, B1448: yes. The scripted night `011565c62d`: not yet, five musts; 127's repeated chapter is with it.
- release-prep/security, IMPROVEMENTS 122 up to `54b4d0abd6`: not yet, one must: a paused campaign's units go past the amount (run: $32 past $5).
- Nothing of these is on the lead's line, `main` or in a release.
- To go on: read each mend alone, by its hash, with the test that shows it.

**r68a, three more, read at 08948bc362.** LATER 36 `ca7a951866` (`5022beb1a8`), LATER 67 `79f8315978`, IMPROVEMENTS 4 and 21 `63b55900f9`
(`5ac4717c04`, `08948bc362`): yes to all three. Run: ai_talk, ai_crews, seminars and ai_seminar_record of neue-pages, neue-runs' crews and whole.
LATER 55 is left for after 123, rightly.

**hunt/ai, read again at 67fdaf27c6.** The five musts of the scripted night hold. Not yet, two new: 127's `aff51d213e` counts a copy as a new
chapter once seven scattered words of 142 are changed (a changed word breaks three runs), and the first night of `b4e6511710` is not whole
in order 11 (`NEUE_NIGHT_ORDER=11`). Orders 0 to 3 pass at the builder's, 5 here. B1448 `d1f0ca6dd7`: yes.

**r68a's mends, `bb91e984c5`:** yes. IMPROVEMENTS 108 is whole. B477 is right as built and waits for kai's own yes alone. `5ecd12d4a3`: yes.

**improve/a, read at 674ef3df77.** LATER 40: yes to `415d0f50d3`, `dd82013695` and `cd2fc747ad`; not yet `9748402719`: a mark that was put back
stays, and says of what the person deletes later that Ai took it out. LATER 56 `674ef3df77` and `d393f2c850`: yes. Still open: `1c6f764b01`.

**r710a-sync, 133 on the joined tree, read at f25aa1637c:** yes to `67a5fc8c32`, `f25aa1637c` and `f0055e5a1d`; the law of what lanes ask wants a
row for `LONGEST` and `MOST` before it joins. r68a's `05225b46dd`: yes.

**31 December, 04:15 UTC: read, yes, waiting** (this takes the place of the list of 02:40)

- **Yes, whole:** 129 (r64b), 130 (r68a), 132 but for the line below (improve/a), 133 (r710a-sync; `coverage.rs` wants two rows), B1446, B1448,
  LATER 36, 56 and 67, IMPROVEMENTS 4, 21 and 108 (`0ba24b1118` with `bb91e984c5`), IMPROVEMENTS 122 (up to `dbf2cb7c6d`).
- **Yes as built, and joins on kai's own yes alone:** B477 (`7b42804d28`, `f02eaf5d8b`, `bb91e984c5`). The one question for kai from me.
- **One must each, at their builders:** improve/a `1c6f764b01` (names told as stored in five more places) and `9748402719` (a mark put back is
  not over); hunt/ai `aff51d213e` (a copy with seven words changed counts) and `b4e6511710` (the first night is not whole in order 11).
- **To come:** r68a's mends of IMPROVEMENTS 89 to 92 and 94; improve/a's kept answers.
- **For whoever goes on after me:** read each mend alone, by its hash, and run the case in the message that asked for it; nothing here is on the
  lead's line, `main` or in a release.

**kai's week, read at 94c84acba4** (the lead asked; findings are with the lead). No fault of the app. One promise of `docs/release/kais-week.md`
is not true: *Restore* puts every deck, note and setting of its day back, over what was changed since, and brings back what was deleted since;
only what is new since stays. Run on made-up decks. For one wrong deck, *Versions...* in *Decks* leaves the others alone. Run besides, green:
`stores.sh` whole and `backup.sh`. Not run: anything of Windows, and the page's day 2 as a second round.

**improve/a, read at 92c4a24f57:** yes to `2b907656f3` (B1449 is whole), `6b11b17040` (LATER 40 is whole), `7ac7d98beb` and `20a682891c` (132).
So of the "one must each" above only hunt/ai's two are open.

**improve/a's `205bfbabc0`** (usability's points on 132): yes. Only 132's kept answers are to come.

**r68a, read at 04d84391fb.** IMPROVEMENTS 89 to 92 and 94: yes (`3175e1ae7f`, `680b782747`, `206a9a8b37`, `d63f1d828a`). IMPROVEMENTS 28
`04d84391fb`: not yet: a command of the palette that changes a setting is not asked of the 30-day law, nor kept as Claude's.

**Read by 06:10 UTC on 31 December.** r68a: IMPROVEMENTS 28 (`04d84391fb` with `9fe9dbae21`), 24 (`4764adf0db`) and 27 (`17b05e7a85`): yes.
r710a-sync: `c162385cbb`: yes; the law of what lanes ask is green at its tip `f6ab07d837`. improve/a's kept answers `ba94a8894c`: every moved case
compared and rightly moved; one must of words in `brain_items.rs` ("its steps and end board engine, checked"), and with it 132 is whole. Later:
22 clean drafts of `swarm-keep` are refused by G7 since; its mutants are caught all the same (102 of 103 seen).

**Read by 06:30 UTC on 31 December.** r710a-sync's `236941d48b`, with `0982f4239d` without which it does not build: yes. improve/a's `4537e40857`
and `9829d3ae60`: yes, so 132 is whole; IMPROVEMENTS 29 `75259d35d5`: yes. r68a's `9685c49fe9` and `b87afafbc3`: yes. Joined with r68a's 24 and 27,
the law of 29 wants four lines (`again` twice, `of` and `crashes` of the digest). LATER 77 (r67b-apps): its form answered, two musts; to be read
when built. Of 127, `ee0f45a0d4` on r710a-sync still wants hunt/ai's mend.

**Read by 06:45 UTC on 31 December.** Yes: hunt/ai's `ab0955eff9` (127's chapters are whole) and `2ce3438fe1` (the scripted night; orders 8, 11, 17 and
21 run here); r67b-apps' LATER 77 `e4822a9849`; improve/a's `5f9d463f11`. To come: hunt/ai's mend of an entry that stands with no Keep and no Undo
where the app is ended by force as it is written. No real night is trusted before that one.

**r68a's three have a yes**: LATER 55 `b646293dfb`, LATER 70 `31907f4d39`, LATER 71 `5122ea2884`, laid on `30ddab1497`. Read whole;
run at the last: neue-ai `crews` 37, `swarm` 86, the lib's crew test, neue-runs' crews and restarts 44, all green.
`whole_crews_run_as_kotlin_ran_them` was not run: r68a says it is red on `30ddab1497` too. *Should*, later: a run that waits for the
person after a restart is said to be "taken up again"; it is to say that it waits, in a note of its own.

That *should* is done and has a yes: `060bc0a1fe` (neue-ai `crews` 38, green).

**LATER 80 has a yes** (`rust-work/r67b-apps`, `e54e0b0ed2`): neue-pages `tools_crews` 56, neue-operator `operate` 58, green. In
`tools`, four tests differ from Kotlin's answers in 3, 1, 24 and 21 calls, the same counts on `a614570f25`. *Should*, before it joins: a refusal
that falls while a call still waits (`polled`) is dropped, so the setting goes back and the answer says it was done (tried with a planted
tool; no real one found that does it). `c3c0b0996f` on that branch was not judged here.

That *should* is done and has a yes: `db8fc3738e` (`tools_crews` 56, `tools_law` 12, green). LATER 80 is whole.

**hunt/ai's three have a yes** (read at `883ef4491b`): B1494 `913b8d42cf`, 127 `bbe8940959`, B1463 `1cc1b482fa` with `3165b9e48a`. neue-ai
`crews` 38 and `crew_disk` 12, neue-pages `tools_crews` 56 and `ai_crews` 14, neue-runs' goals, crews and restarts 44, green; the
operator's tests were not run. Two *shoulds* on B1494, before a real night: a note of a write that is still there is written over by the
same task's next (tried, with a full disk), and a tool that fails after it wrote drops its note (read, not tried). Joining: `restore` in
`crews/asked.rs` is changed here and by LATER 55; run neue-ai's `crews` with both in.

**`32ff77abdb` (`improve/a`) has a yes** and joins with `7ac7d98beb`, which alone turns neue-operator's `law` red over a pattern that only
reads (missed here when that one was read). `law` 19 and neue-pages `lint` 33, green.

By improve-a's word the joined tree has the same mend already (`025397982d`), so `32ff77abdb` falls away at the join.

**r68a's evening** (read at `79f0a7d087`, on `b3ccb0b601`): the tests `5e3d25e4eb` have a yes. `6fe52b097d` with `79f0a7d087` not yet: B1498,
B1499 and 126 are right; B1497 has a *must*: each `App::note` is added to a note that is to stay for good and starts its time anew (twelve
notes after a crash's: one note of thirteen sentences). neue-runs' `proving_tests` 28, neue-pages' `tray` 15, `nights`, `names_told`,
`ai_crews`, `every_press`, green.

Round two: **a yes** to `fb4f0b1b60`, and with it to `6fe52b097d` and `79f0a7d087`, which join only together. The note that stays keeps its
words, press and time, and the newest passing one stands by it for its own. The notes' own tests 6, `one_evening` 7, `operate` 63, green.

**B1494 is whole**: `561cb6c484` (`hunt/ai`) has a yes. A write its review does not have is put there before its task writes again, and a call that
failed is compared like one cut off. neue-ai `crews` 38, `crew_disk` 13, `tools_crews` 56, `operate` 53, green. Before a real night on the joined
tree, by hunt/ai's word: its scripted night has to be compiled there and played in every order, and after a page read outside the app's own
questions fill the thirty places, so Ai's are refused (with r67c).

**The scripted night on the joined tree has a yes**: `the-night-on-the-joined-tree.patch` of `hunt/ai` (`476bf3e70b`), laid on `6de65a0dca`.
Played here: orders 0 and 4, green. With r67c's `0bc77630ed` in as well, orders 4 and 7 are green with the exception for thirty waiting
questions forbidden, so *should*: where both join, take `full` out of `morning.rs` and ask that no question is refused. `KIND` in
`tray/writes.rs` meets there: `proven_alone::KIND` and `tray::WROTE` are the same word, and one of the two is enough.

**The newer night has a yes** (`hunt/ai` `b46cc7f579`, in place of `476bf3e70b`): laid on `1ab7236e2a` with r67c's `0bc77630ed` and
`21fad9e7e2`; orders 3 and 9 played here, both nights green. The exception for thirty questions is gone. *Should*, one line: the engine's runs
are counted by a thread's name, "lines judged", so a new name would count none and pass; ask for at least one where a line was to be asked about.

Asked by the lead, tried: without `21fad9e7e2` (reviewer B's fault) the short night of order 0 falls on both checks: 907 runs of the engine for
3 lines where 18 are allowed, and 369 begun in one hour where 300 are. The second depends on how fast the computer is; the first does not.

That line is in, and what is left for the join has a yes: `the-night-with-a-full-tray.patch` (`hunt/ai` `76cc685396`) on `dac002a1e4`. The
night's files are then `b46cc7f579`'s and that one check, compared file by file; order 5, both nights green.

**The joined tree's pictures** (`3903b9609f`), asked by the lead: read, 14 kinds, each from a joined piece. What is wrong, with its file, is in
[critic-a-pictures](critic-a-pictures/README.md), with the scripts.

**The words a person reads**, asked by the lead (`docs/harness/NEXT.md`): [critic-a-words.md](critic-a-words.md), all the pages but the few
it names as left.

31 December, the names: lines 1421 to 1899 of `unnamed.txt` are read whole. Five things Rust does not do, none of them a loss of anything
stored, and four reasons mended: `critic-a-names/`.

31 December, the day's end:
- Yes: r68a's `0dea1523b1` (a crew Claude starts leaves what was being written). Played, and red with the box emptied.
- Yes earlier today: LATER 55, 70, 71, 80; B1494, B1463, B1497, B1498, B1499; 126, 127; the scripted night on the joined tree.
- The names are read (`critic-a-names/`); what came of them is B1525, B1526 and LATER 82.
- The words are read on every page (`critic-a-words.md`, three parts). Nothing of them is in the app yet: they join after the switch.
- Waits: B1525 and B1526 from r67b-apps, to be read first; then `unnamed.py`'s six lines, once the other readers are through.

31 December, release-prep/security: yes to `12cfcb8a5a` (zbus raised) and to `tools/release/known-faults.py` of `87ff436ed6`. The two pages,
`known-faults.md` and `launch.md`, went back once with five points; round 1 of 3.

31 December, r68a's `f252ed4727` (B1236): its first half is right (the copy is sent in the sync that makes it). Its second goes back: with a third
device the devices can end holding different decks. The probes are in `critic-a-b1236/`. Round 1 of 3.

31 December, the evening, by 17:15 UTC:
- Yes, and on the line: B1525, B1526, B1538 (`098d84e7ac`). Yes: release-prep/security's `222e5e08cb` and `b37206bafe`; r68a's `b74a14954f`.
- No: r68a's `f252ed4727` as a whole; its first half alone comes after the week.
- Back once: `43cb9dda28`, for Emscripten's own copyright line.

- Yes, 17:35 UTC: B1550 (`69afad00cb`) and the notices as laid on the line (`b639b832e1`). Everything asked for 1.90.3 is read.

- Yes, 18:20 UTC: r67b-apps' `6606b8693b`, for the week. usability's `dbcd380df2`, `e45c59a03d`, `67af8f3c45`, `5debfb3323`, `a65727376e`.
  hunt/ai's `ddce01383c`, `a7ef43dfff`, `d07c21df4c`, `17eefe7aaf`.
- Back once: usability's `0c8b85eeb4` (three small mends of words); hunt/ai's `e1b0a10f97` (it can end a swarm that is just being started).

- Yes, 18:55 UTC: reviewer C's `4426cd8d29` (B1554), for the week. hunt/ai's `e1b0a10f97` with `f312e157f4`. r68a's `459e529fa9`, `a09b33f4ea`,
  `2a5262fc91`, `84cf62241e`; what B1469 does not know yet ("When you Special Summon", "a Special Summoned monster") is told to r68a.

- Yes, 19:30 UTC: the lead's `01e3ec9af3`. Found beside it: rest_law and settings_places cut a file at its first `#[cfg(test)] mod tests;`, and so never
  read what ships below it (some 2,200 lines in three files). Nothing wrong lies there now. Told to the lead; the mend waits for a number.

- B1584, mine, by 20:20 UTC: done as a patch, `critic-a-b1584/laws.patch`, and waits for a reader.
- Yes: r68a's `a89befdf0f`, `cf61a4e7ec`, `03a254ab9f`. Back once: `df1f0a32ac`.

- Yes: r68a's `df1f0a32ac` with `4560e231d9`.

**After 21:10 UTC.** YES: `459273b715` (where a deck came from is kept in a web), `fcb8bf608a` (the words for a network drive).
NO yet: `5fa3be33c2`, the trial of a data folder on a share (B1601). It can take down a drive it did not make and leave its own share
standing; a rename in two steps and a folder held twice by two ways both pass. Six musts, with r68a. "Only with the lock held" is not
enough for two computers: it holds at opening only, and Offline Files gives each a lock of its own.

**21:55 UTC.** YES: release-prep/security `99fd244554` with `a6cd01a364`, `45bf6ab0a0`; r68a's trial on a share as `e03e49a520` (two readings,
every point met; its Windows lines have never run, and it says nothing of two computers); usability `02ed336058`, `753208ebcf`, `73520bc281`
(read, not run), `027c8590b5`, `2c3d0bc9fa`. NOT YET: usability `7f5b406c8d`, by one sentence on the part of the room nobody has said.

**22:25 UTC.** YES: usability `7f5b406c8d` with `98cb1b4486`, `12549395c0`; r62-book `ba06b58abb`, `26e18531ee`, `fc7f08736f`, `45d544d279`,
`4910d91226`, `0ab84eaba5`. With B1620's line of style taken out, 6 of 71,714 kept cases differ, all of guides with a link or a heading over
chapters.

**22:50 UTC.** YES: hunt/platform `2e9265f66c` (B1637) and `125d7079eb` (B1638), read, their Java run nowhere. One should: a photo that
cannot be read stays in the app's folder until the next.

**23:00 UTC.** YES: hunt/platform `d2051f2c52`. `507b817d86`: its door and its made-up desk yes, the walk not yet: it can end green with no
finger let in, and with five wrong fingers that nobody felt.

**23:05 UTC.** YES: hunt/platform `4310d0c524`, `b67470a96e` (no finger let in ends red now). The five wrong fingers stand open.

**23:10 UTC.** YES: hunt/platform `fc6b40626b`; `cd204999d2`, and with it the walk of `507b817d86`.

**23:47 UTC.** YES: r64b `f9dce22bed` and `12ffebf6a4`; nothing under `src/` changes what a study does (one test beside the code).
Eight mistakes of my own: three noticed, five not. `critic-a-study/two-tests.patch`, over `5e9eb573e7`, holds three of the five: a part of a
chapter or of a replay that does not say it adds would take the earlier parts' notes away, and a review that finds another waiting would be
lost. Two are left with r64b: the guide, or the notes, that cannot be read just then.

**1 January, 00:15 UTC.** YES: r64b `e3f96a3f09`, which has the patch and two tests more. One of my five was no mistake: `write` refuses
what cannot be read by itself.

**1 January, 00:50 UTC.** YES: hunt/platform `8998ac2775`, `6d2b6ae13c`. NOT YET: `1aa7c99a1a` (B1645): with sync off the page still says
that what is sent goes through sync.

**1 January, 00:57 UTC.** YES: hunt/platform `a5656a4141`, and with it `1aa7c99a1a` (B1645).

**1 January, 01:10 UTC.** YES: hunt/platform `a6fb90862b` (B1647), read, on no device. Its ordinary recogniser may send speech to its maker, as
the privacy page says already.

**1 January, 01:20 UTC.** YES: r68a `8bdb631059`, the share's second trial, for a runner alone: it stops the machine's file server and starts
it again. Three shoulds with r68a.

**1 January, 02:15 UTC.** YES: r68a `327421d9cc`, `f8577f1867`, `da9616e9d1`, for the share's third run. And `4d3ad99388`, which asks whether
the folder can be held anew after a cut and the server knows; `library_again` asks it with no wait, the trial with 20 s.

**1 January, 02:40 UTC.** YES: usability `f720b7d73f`.

**1 January, 04:10 UTC.** NOT YET: hunt/platform `dd98ea6bd6`, and `a6fb90862b` with it (B1647): a dialog over Ai's box hides the line on the
phone's speech service while it listens.

**1 January, 04:50 UTC.** YES: hunt/platform `c6558d64e3`, and with it `dd98ea6bd6` and `a6fb90862b` (B1647); the three join together.

**1 January, 07:40 UTC.** usability's laying `8a6c809e28..ae75ebd2ee`: right as laid, two musts (a test of `study.rs` that asks Kotlin for a word it does not have; a day in Prep's `NO_DATE` that the kept answers read as relative, so that they are red a
day after each writing). release-prep/security `fdb4275fa2` (B1651, B1658): one must (a slip that was put right is taken later all the same). B1601's form: [read](critic-a-share.md). The hour with the guide: [written](critic-a-guide-hour.md).

**1 January, 08:40 UTC.** release-prep/security: yes to `fdb4275fa2` with `4df808282a` (B1651, B1658) and to `no-keys.py` (`5eaff43b46` with `cb3db2dcec`). r68a: yes to the form `dc5c3631af`; B1601's steps 1 and 2 (`e478f28b67`, `7bf9b63112`,
`804ea19719`): one must (the line stands in the way back before it is known whether another app was here; old work went through in 25 of 25).

**1 January, 09:10 UTC.** r68a, B1601: yes to steps 1 and 2 (`e478f28b67`, `7bf9b63112`, `804ea19719` with `db2ef21a7b`, `d8a41f774b`, `6804054ea2`); step 3 so far (`48fa9d5b0c`, `91cb71e121`): two musts. hunt/ai `1a5c0aad49..915928237b`: yes, but for one line in
`2890dccbcc`. usability to `d720f5901d`: yes, but for `f2ddd9f226`, whose test of neue-app falls.

**1 January, 10:10 UTC.** usability whole to `9567c03d93`: yes. improve/a to `5c209e9705`: yes (41, 103, 106, the tools, the open entries; of 56 I would wait one minute and not ten). hunt/ai: yes to B1686, B1687, B1688 and B1689; B1649 (`9f26fe8332`) one must: of
two calls in one answer the second still goes into the deck that was opened meanwhile. r68a, B1601 steps 3 to 5 at `8610c3af1e`: two musts (the copy just made may be let go of; the update's script is not told).

**1 January, 11:00 UTC.** hunt/ai: yes to B1649 (`9f26fe8332` with `e8e949efc7`). improve/a to `214860eca8`: yes to 56, 106 and the sentence at the table; not yet `4d47ce9245` (Test hand ends one's own best of three). The second tree used for an hour:
[written](critic-a-second-tree-hour.md).

The other hour on the second tree (`7a5a5203c5`) is `critic-a-second-tree-other-hour.md`: Present to a video, the Lounge with a
friend in a browser, a sync of two folders, the World, the Mapper to a taught line, Shootout. Nothing lost; seven things I would
have asked somebody, three of them faults.

B1707's form is read in `critic-a-own-words.md` (`0c4365d2c1`, not yet: four musts). The words of the page for kai are in
`critic-a-page-for-kai.md`, with what the rows lack under them.

B1708, `4f7b541333` with `4d47ce9245`, only together: **yes**. Every road to another duel asks while a best of three stands, Cancel leaves it, Undo brings it
back, its game is counted once. Tried beside its tests: in the second game, under a table opened for another device and under a match of Ai's; the match
waits. *Undo*'s bound planted wrong is caught. `follow_the_match`'s new first lines are not: taken out, all 81 pass, since the two tests stop after the first
game, where the match makes itself again. One press on *Next game* in each closes that. Shoulds: after *Deal*, *New hand* loses the way back that the note
promises "until a move is made"; and after a first game alone nothing is asked, only noted, since the page itself says "New duel starts another" there.

B1724 on rust-work/r67b-apps, `1ccb63e1cb`: **not yet**, for one thing. Its 46 cases pass and the words are right. But the two versions are matched by the
deck's name, so where one device also renamed it, the device whose version stands says nothing and finds a second deck unexplained (tried in all four orders; the
other device does say it). Match them by the deck's id. Words: what Undo does to the other version should be said, or the sentence left out; the two
pictures show Undo grey under a note that offers it.

r72a-decks' three mends of the other hour: `95e52bc0ea` (B1720), `5e70db292e`, and `47b39d7480` with `fa18dfbd25`, read and their two suites run. Their two
questions for kai are 10 and 11 on the page.

The draft of 2.1.0's page is `docs/releases/drafts/2.1.0.md`, with what could not be said plainly at its end. The twenty sentences when something fails are in
`critic-a-when-something-fails.md`: three need a mend (the first start without a network, a list pasted then, closing with a deck that could not be saved).

**B1724 with `a969426bec`: yes** (48 sync cases, 162 inside; with the finding by cards taken out its new test falls).
**B1708 at `a16bc54837`: yes**, the whole of it (`4f7b541333`, `439baff6d7`, `3e7b58cb8d`, `a16bc54837`, with `4d47ce9245`): 108 cases in five files green. Tried beyond its
tests: a new duel whose first turn is rolled for, against a person and against the app. Undo takes back the throw and then brings the match. Could: settings changed in between are written over as the match comes back.
The form *Bring decks in*: yes, with one must before it is built: a file of the same cards that has groups, siding plans or notes the deck here has not is not "here already" in silence.

**B1601 at `39d6b2cb42` with `b33f61c7ec`: yes**, and yes to starting the two-computer trial (`d752b7cddf`; `--pretend` run here: both faults found, all six hold; nothing of it has run on Windows). **B1647's dialog `48d0dec4af`: yes** (32 cases). **B1683's picture: not yet**: the two presses
go straight under the question, and three sentences are shorter. The page for kai has 27 numbers now, thirteen of them to decide. The names for Ai's work alone: `critic-a-names-for-ai-alone.md`.

**B1747 at `fb1ebe9028`: yes** (41 cases). **The Android sentences at `9f7d4d1b9c`: yes**, four still say "The recogniser". **usability/practice at `8a867aac2d`: yes but for one sentence** (a Mac forgets `launchctl setenv` at a restart; 133 cases, `effects` and `lounge_desk` not run here).
**B1748/B1749's patch: not yet** (this device's own fault is told as the download's; 55 cases green). The morning is in `critic-a-breakfast.md` (B1778, LATER 93); the page for kai has 29 numbers, 15 to decide.

**B1748/B1749 at `3195665c59`: yes** (53 cases). **B1738 `5f1612a874`, `433009a72c`, `4ec7c5211f`: yes** (27 cases); *Test hand* is to go to the row over the main deck. **Number 24's line `006a4d250d`: not yet**, a press to the model's window is missing.

**B1707 at `e7d14245d3`: not yet.** The form and its words are right; where two texts of one place are the person's, Ai may write over one of them and nothing is held or said (`OwnWords::replaced`, tried for a block, a chapter's head and the cover).

**B1766 to B1771 (`59858d03aa`, `fed5cd36d6`), the words: yes** (208 cases of `neue-operator`). **Form 4 of `r67b-two-devices.md`: yes.** The page for kai as it goes out is `critic-a-page-for-kai-out.md`.

**1 January, 14:10 UTC.** The seven ways of a stranger on `7d3ab1a037`: `critic-a-seven-ways.md`. **Yes** to improve-a's `0f600f600b` with the pictures of `25c07527f1` (8, 12 and 18),
to r62-book's `9b0985ccba` (B1707: 28 tests, and with the old rule planted back both new ones fail; two lines of words asked before the next hash), and to the words of B1791 and B1792 (r712), with what a
seat is told when its deck is brought again. Asked of the lead: a number for the next game that is not offered after *Concede the duel*, for the Lounge's sentence on who can come in, and for a list of cards as text there.

**1 January, 14:30 UTC.** Ai on another computer from a phone, on `7f820cd7dd`: `critic-a-ai-from-a-phone.md`. Nine presses to a first answer where December had 19; what is not good yet is every way it fails. Three musts, to the lead for numbers.

**1 January, 14:50 UTC.** How a key, a plan's program and Device sync's first evening fail: `critic-a-when-setup-fails.md`, six musts to the lead for numbers. **Yes** to r62-book's `f4a980dd53` (28 tests) and to usability's `5d3a69b1b6`,
`87c404f74d` and the form `a-friend-comes-in.md` (39 tests on `56f07e31b4`); r713's form of B1816 yes, with three tests asked.

**1 January, 15:05 UTC.** The bad days, on `b43ccb12ce`: `critic-a-bad-days.md`. One loses something, a full disk at the close, and hunt/pages' `40c3a09342` keeps it in the same steps.

**1 January, 15:25 UTC.** The ten things at the desk, played: `critic-a-at-the-desk.md`, two musts to r68a. **Yes** to r67b-apps' words and pictures of B1751 and B1752 (163 of the library's sync tests) and to hunt/duel's form `asked.md`, which is kai's fourth question now: the page has thirty rows.

**1 January, 15:50 UTC.** The bad days on a phone's form, at the end of `critic-a-bad-days.md`: one must, that B1747's copy is never made on a phone (probe at `hunt/pages` `2db2c481aa`). **Yes** to r67c's `2f2b674d7b` and `ab1badbc24` (B1683, B1778), to r62-book's `234882c1c3` (*Earlier versions*: 10 and 11 tests, a planted mistake caught),
to hunt/platform's `9718b73834` (B1760) and to r67b-apps' `550af2fd4f` in words and pictures (B1751, B1856; its tests not run by me).

**1 January, 16:10 UTC.** One evening after three months: `critic-a-three-months.md`, four musts. The first: the day of an event that is over goes on deciding what is legal, without a cross or a word. Next: the words of B1851, B1852, B1853, B1834, and usability's pictures of the phone's first page at 360 and 411.

**1 January, 16:45 UTC.** At an event with one thumb and no network: `critic-a-one-thumb.md`, one must (the siding plan without pictures has no names). **Yes** to r713's `1ac252199e` and `80edaacaea` (B1816: 6 tests, a planted mistake caught; B1750) and to r712's `ac51eda4a5` (the closing question, words and pictures). Kai's page has a sixteenth question.

**1 January, 17:05 UTC.** By words and pictures, their tests not run by me: **yes** to hunt/pages' B1851 and B1853, to improve-a's `adc955f040` (B1874 to B1876), to hunt/duel's four pictures (`0b611c7301`). Kai's page has 36 rows, sixteen of them questions.

**1 January, 17:20 UTC.** usability/practice at `1eb59c01d2`: **yes** to `330d32210b` (B1822, B1823) but for one sentence in the chat, to `b0f5712b34` (LATER 96) with a title of its own, to `25387cb448` by its message, and to the form `a-word-at-end-turn.md` (B1817). own_server 3, ai_setup 40.

**1 January, 17:50 UTC.** Somebody was sent a guide's link: `critic-a-sent-a-guide.md`, two musts (a footnote brings 1.1 MB of spare fonts before the first word; printed, a guide with a home lays cards over the Side Deck and prints no answers). And `docs/releases/drafts/2.1.0.md` is held against the page for kai, row by row, with its numbers.

**1 January, 18:15 UTC.** Somebody changes their phone: `critic-a-a-new-phone.md`, four musts. Export and Restore work and bring nearly everything; nobody is led to them on either phone, and that recordings stay behind is said nowhere.

**1 January, 18:40 UTC.** A friend for an evening on one's own computer: `critic-a-a-friend-at-my-desk.md`. No must: the owner's deck is changed in three clicks and had back in four presses. One wish with a form's outline ("Somebody else is playing"), four small shoulds.

**1 January, 18:55 UTC.** **Yes** to hunt/pages' `f0eed20de4` (B1869, the phone put down with a full disk: my probe is a test of theirs; faults 29, guard 21, and with the copy at Stop taken out again the tests fail) and to the sentences of `03deca9eca`.

**1 January, 19:20 UTC.** An evening on a tablet that lies on the table: `critic-a-a-tablet-on-the-table.md`. The keyboard never comes unasked but in *Advanced…*; one must, that two people at one screen see each other's hands unless they find a switch. **Yes** to r64b's `6473a66c16` by its words and to the drill by name (`r64b-hall/drill-by-name.png`).

**1 January, 19:50 UTC.** A tablet held upright: `critic-a-a-tablet-on-the-sofa.md`, two musts (*Highlight* and *Note* under every paragraph of a guide on a touch screen; a course's notes that only Ai can read). The words of review/c's `two-at-one-screen.md` have my yes; it is row 39 of the page.

**1 January, 20:10 UTC.** The eleven sentences of `privacy-next.md` are one question of the page, number 10, each beside today's words and some of them shorter.

**r713 `348a7a0ae3`** (B1870, B1873): yes; as_of 5, past_day 3, two plants caught. **improve-a `1dbd0d61c7`** (B1887, the picture): yes. **r67c `d713716d5b`** (the next question by itself): yes, by reading and the picture; a second click of two answers nothing for 0.7 s. **A day on a train's line**: [critic-a-on-a-train.md](critic-a-on-a-train.md), two musts.

**r67b-apps `9679b13f5a`, `79034ba024`** (B1872, B1893): yes; sync, start and keeping 137 green. A plant got through (what was dismissed is said again after a restart): a test is asked for. Two shoulds: *Sign in* alone should not silence the word for good, and "everything is as it was" is more than a backup holds. **r64b `030192f69a`** (B1900) and **r72a-decks `30e5f013b9`** (B1850, B1854, B1871): yes to words and pictures.

Expected: what comes back on B1584's patch.
B477 is right as built and waits for kai's own yes.
