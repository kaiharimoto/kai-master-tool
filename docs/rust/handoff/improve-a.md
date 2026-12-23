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

`coverage.rs` has a list, `OWN`, of files that are Rust's own: their own tests must name all they offer, as lanes do for the rest.

**Checks.** On `4175522e`: every parity lane in release (319 lanes, 48,640 cases, one of `world-hands` differing on purpose) and `goal-count`'s 27 wrong ports. On `f26e509d`:
the workspace tests, 1,399 passed, without the three slow parity tests. Since then only 21's Rust was added: its tests, clippy on `neue-core` and
`neue-lanes`, `coverage`, `stale` and the lane `seminars` pass. Build with `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0`, or the disk fills.

**Waiting:** 5, [a refused number is told what to write](../../improve/numbers-as-people-write-them.md): built, kept as a patch, on top of `hunt/ai`'s B403 and
B404 when they come. Leave `Numbers.kt`, `Evidence.kt` and their ports alone until then. 17 waits for the store of a book's earlier chapters.
13 waits until the fact-check is ported. 8 may follow as a list code makes; 14's [design](../../improve/chapters-read-back.md) is put off.

**In hand:** 21 with 4, [a seminar that heard nothing](../../improve/a-seminar-that-heard-nothing.md), all built, with the critic. The warning while recording is Kotlin's
alone (`01184272`, `4aa3b2b8`), for the second patch: its `:neue` lines have never been compiled, and its Rust port and lane are owed when it goes in. The rest is
Rust's.

**Next:** 8 as a list made by code: repeated passages, and chapters on cards the groups mark as minor. The critic's condition: measure on a real-sized
made-up guide how many of its findings a reader would call right.

**Kotlin builds here** need the lead's `tools/rewrite/maven.sh` first. The parity run took 16 minutes.
