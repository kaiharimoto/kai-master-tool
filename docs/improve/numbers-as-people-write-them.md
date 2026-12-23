# A refused number is told what to write (entry 5)

**Built, and waiting** (the lead, 23 December). The hunter of Ai's part is mending B403 and B404 in the same four files, in Kotlin and Rust, and this
goes on top of its commit. Until then the work is kept as a patch beside this page, `numbers-as-people-write-them.patch`, made on `f26e509d`
without its fixture. To go on: apply it, have Kotlin write the fixture again, and run the wrong ports of `ai-evidence`.
- **Ran, on the patch:** its tests in Kotlin and Rust, and the lane: 867 cases, none differing. **Not finished:** its wrong ports, five of them new.
- Whoever takes it up: build this one, a refusal that quotes the nearest computed line. Never take "3 in 4" as proof of 74.2%.

**What is known.** On 4 December Ai wrote an entry "without the number", since the check "won't take my computed odds". Which number it was, and
how it was written, is in a log on kai's PC, so **the cause of that night is not known**. What is known is what the check refuses
after `hand_odds` said 74.2% (the critic's `probe_evidence.rs`): "3 in 4 games", "25.8% of the time you miss it", "75%". Ai was told only that
nothing computed them, and left the number out.

**What was thought of first, and dropped.** Taking "3 in 4" as proof of 74.2%. The critic tried 20,000 invented odds: against the
two numbers of one answer 3.9% would have passed, for 0.2% now, and against the twenty of an evening's conversation 32%, for 2%. The bar set
before measuring was one in fifty.

**What happens now.** The check is as strict as it was. Its refusal says more:
- **A number near a computed one** (within a point, and within a twentieth of itself) is refused with that tool's own line: "“3 in 4” is near this:
  hand_odds answered “going first (5 cards): 74.2%”. If that is the number you mean, write it as it stands there."
- **What a computed number leaves of 100%** is refused the same way: "“25.8%” is what this leaves of 100%: …".
- The line is quoted, never its number alone, so that a number near by chance is seen to be about something else.
- One hint a number, three an entry, the newest source first. None from someone else's words, from Ai's own notes read back or from an
  advisor. A line's percentage is still told to run the goldfish.

**Proof.** `neue-core/tests/evidence_hints.rs`: over 4,000 invented claims, not one passes that the old rule refused, nor the
other way round. Both languages' tests of the refusal, and the lane.

**Touches.** Ported code, so Kotlin and Rust in one commit, with its fixture: `Numbers.kt` and `Evidence.kt`, `numbers.rs` and `evidence.rs`.
**Lane that moves**, in both alike: `ai-evidence`. The refusal of the guide's book has no hint yet, since it is handed what tools said without
their names.

**What it does not do.** Mend B403, a number Ai wrote and read back through a tool that is not on the list, or B404, "74.2 percent" passing
unread. Read odds that end a sentence: "3 in 4."
with its full stop is no number to the check, found while testing this and left as it is.
