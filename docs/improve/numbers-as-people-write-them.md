# A refused number is told what to write (entry 5)

**Built, and waiting** for `hunt/ai` to be merged. Its hunter mended B403 and B404 in the same files, and this goes on top. The work is the patch beside this page,
`numbers-as-people-write-them.patch`, made on `hunt/ai` at `05087b53`, without its fixtures. To take it up: `git apply` it, and have Kotlin write the fixtures again.
- **Ran, on that tree:** Kotlin wrote the fixtures, and the lanes `ai-evidence`, `ai-optimize` and `guide-writer`: 1,309 cases, none differing. All six of its own wrong ports are caught. Of the lane's
  seventy, two that were there before it are not, and the hunter is told: "any space before the percent sign", and "an advisor's or an agent's word taken as a source".
- Never take "3 in 4" as proof of 74.2%.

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
**Lanes that move**, in both alike: `ai-evidence`, and one case of `ai-optimize`, whose refusal is longer. The refusal of the guide's book has no hint yet, since it is handed what tools said without
their names.

**What it does not do.** Say what went wrong on 4 December, since its cause is not known.
