# R7.3f: Ai at the duel's table, and Ai against Ai

On `rust-work/r78a`, the one branch this session may push to. The brief is `docs/harness/briefs/r73f.md`; the pieces are taken in
the lead's order: first what needs no tool of Ai's, then the seat, its cues, its watches and its moves once R6.7c is in.

- **Ai against Ai is played, watched and kept.** `neue-pages/src/pages/duel/matches.rs` is the match: a thread of its own, the
  clock that ends a cue whatever its model waits for, the record of kind `ai-vs-ai`, the replay. `match_dialog.rs` starts it,
  `match_bar.rs` is what stands where the command line does, `brain_pairs.rs` plays a deal both ways by itself. The app's own
  search plays either seat today, with no key.
- **A model's seat waits for somebody to reach it.** `matches::Connect`, held by `Connections`, is the seam: a model of a seat's
  own, where its conversation is kept and its runs traced, and what Ai has learned of its deck. The panel's slice fills it over
  `neue-ai`, which `neue-pages` may not depend on (`xtask deps`). Until then the dialog says so.
- **Proof so far:** `tests/duel_match.rs`: `AiVsAiTest`'s three by what they hold, and Stop, a model that hangs, says nothing or
  plays what is not allowed, another page on show, the pairs, a phone, and every key and press of a player refused.
- **The series between two versions of a deck** is `neue-pages/src/series.rs` (its threads, its files) and `compare.rs` ("Compare
  with…" measured by simulated matches). The Mapper's page (R7.5) is not here yet, so its palette row opens the dialog; that
  page's builder adds "Same hands" to it. `tests/series.rs` holds it.
- **Pictures:** seven of the studio's (`--duel-match=dialog|live|over`, `StudioMatch.kt` naming no real model over the made-up
  scene), drawn by `tools/rust/page_shots.py duel`, each looked at. The same match is played by both, so the logs, the dice and
  the spending are Kotlin's; `tests/common/matched.rs` is the studio's script. All seven are within the bounds of every shot.
- **Next:** reading a seat's conversation (the panel's), planted mistakes. Then Ai's seat.
- **Decided:** a match begun in the millisecond of the last takes the next id, so no record is written over (Kotlin's would be).
