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

**17, corrected.** An earlier note here said that a crew's Undo covers a chapter. It does not: `reader_guide` is claimed as `deck:`,
which `CrewReviews.target` does not keep, and its `guide:` is Ai's notes, not the book. So the entry stands: a chapter rewritten
badly cannot be taken back. Read in Kotlin, not run. I asked for it before 29.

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

**22, on `76647207`**: the count is faster and its limit lower (the builder timed it: 20 ms at most). One new fault, sent: every deal is
listed before the limit is asked, so 24 looks of one card at a group of 30 take 23 s and 3.3 GB in a debug build, then are refused.

**24, on the same commit**: the six mistakes that had got through are caught, planted again.

**Every lane**, by the builder on `0ecc17c`: 319 lanes, 48,640 cases, only the one `world-hands` case differs.

**Pair B's one opponent, round 1, on `a290a492`**, for the lead. `tools/improve/one_opponent_cases.rs` is to be added to the end
of `rust/crates/neue-pages/tests/one_opponent.rs`; it prints and asserts nothing. Nothing stored is erased by the press. Must change:
- Put in the field, where the field's deck of that name has a plan already: both plans stay, and the one earlier in the file is used
  from then on. Which one it is depends on their order, and nothing is said.
- An opponent called as the person's own deck (a mirror) is linked to that deck itself: it is said to be in the field and is not
  on the list. A new opponent by that name does nothing, with no word.
- A field whose event is over still takes every other deck's new opponents.
Taken out of Format again, a joined opponent is back on Siding with its plans and cards.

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

**R6.8a is mine to review** when session_01Sk61mUDvJu6kHiLFcmrAEa reports: beside Kotlin, mistakes planted, its lanes run. Above all the
target lock, the envelope stamped by code, header fields of one line, keys that never leave, and the 30-day law. Faults go to its
builder; the commit that passed goes to reviewer B, who merges, and to the lead. Not begun. For the design of 5, read `hunt/ai`'s newest row on how an estimate in a chapter loses its mark (`059f1e69e`).

**Next**: 22's last mend, the design of 17's undo, the build of 5, and pair B's three mends; until then measure what a crew's `wrote.json` weighs after a guide is written (17), and prepare 13.
