# R7.3f: Ai at the duel's table, and Ai against Ai

On `rust-work/r78a`, the one branch this session may push to. The brief is `docs/harness/briefs/r73f.md`; the pieces are taken in
the lead's order: first what needs no tool of Ai's, then the seat, its cues, its watches and its moves once R6.7c is in.

- **Ai against Ai is played, watched and kept.** `neue-pages/src/pages/duel/matches.rs` is the match: a thread of its own, the
  clock that ends a cue whatever its model waits for, the record of kind `ai-vs-ai`, the replay. `match_dialog.rs` starts it,
  `match_bar.rs` is what stands where the command line does, `brain_pairs.rs` plays a deal both ways by itself. The app's own
  search plays either seat today, with no key.
- **A model plays a seat over a real connection.** `matches::Connect` is the seam (`neue-pages` may not depend on `neue-ai`), and
  `neue-app/src/seats.rs` fills it: a server that needs no key, its conversation kept and its cues traced. A provider with a
  key is refused in words until there is a store for keys (R7.8d). A seat is told nothing of its deck's guide or playbook yet
  (`Learned` is empty): that comes with R6.7c. Where the panel (`rust-work/r713`, `talk.rs`) is merged, the two may share one
  `Talks`, one `Traces` and one `endpoint`, which are the same there.
- **Proof so far:** `tests/duel_match.rs`: `AiVsAiTest`'s three by what they hold, and Stop, a model that hangs, says nothing or
  plays what is not allowed, another page on show, the pairs, a phone, and every key and press of a player refused.
- **The series between two versions of a deck is R7.5's**: `rust-work/r62-book` has it whole (`mapper/series.rs` and "Compare
  with…"), so the one written here went out again (54993ca6f).
- **Over the wire:** `neue-app/src/seats.rs`, its tests: two made-up servers on 127.0.0.1 play a match to its end through the window's
  own host, neither sent a name of the other's cards; and one that never answers is let go of when its time is up.
- **Pictures:** seven of the studio's (`--duel-match=dialog|live|over`, `StudioMatch.kt` naming no real model over the made-up
  scene), drawn by `tools/rust/page_shots.py duel`, each looked at. The same match is played by both, so the logs, the dice and
  the spending are Kotlin's; `tests/common/matched.rs` is the studio's script. All seven are within the bounds of every shot.
- **Held to the Kotlin source:** 95 lines of `DuelMatches`, `LiveMatch`, `BrainPairsRunner` and `AiVsAi` (`duel_pins.rs`).
- **The lead's 32d569900 is merged** (R7.8e joined there). At 0c99fe215 every test of `neue-kit` and `neue-pages` passed (1,555),
  with `neue-host`'s and `neue-app`'s and Chessy's 12 lanes; on the merge after it, clippy over the workspace, Android's over
  `neue-core`, `xtask deps` and `xtask stores`. The first
  review (improve-a) asked for two things, mended at 784629d20: the wait before a model is asked again, and tests for a match's
  laws; 19 planted mistakes of 19 caught. The dialog's and the pairs' own are being run.
- **Ai's rows of "Ai and combos"** came with R7.3e (`seat_dialog.rs`). Three wait, since nothing answers them yet: "May move your
  cards too", "Responds by itself" and what it watches for.
- **Next:** Ai's seat, its cues, its watches and its moves, once R6.7c (`rust-work/r67c`) is in the lead's branch: its
  `with_ai.rs` and tools are what they stand on. Reading a seat's conversation waits for the panel (R7.8b).
- **Decided:** a match begun in the millisecond of the last takes the next id, so no record is written over (Kotlin's would be).
