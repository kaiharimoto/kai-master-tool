# hunt/ai: bugs in Ai's harness

For a session that knows nothing. The brief is `docs/harness/briefs/hunt-ai.md`; the numbers are B400 to B499.

- **Listed:** B400, B401, B403 to B412, B416 to B421. B402, B413, B414 and B415 were told to the
  lead in messages and are in no file, since someone could use them. B402 is mended by another session.
- **Mended in Rust:** B401 (`kotlin/regex.rs`: a pattern is now steps in a list, never a call inside a call), B408
  (`ai/wire/open_ai_chat.rs`: the halves of a character cut between two pieces are joined),
  B411 (`ai/rules/wikitext.rs`: a depth limit) and B412 (`kotlin/regex.rs`: a lazy match no longer counts to the end).
- **How it was looked for.** A test that is not committed calls each of the 855 public functions of `neue-core` that take
  text, with 140 odd texts and long repeats, on a 2 MB stack. The old and the new pattern matcher gave the same answers on
  17 million random pairs of pattern and text.
- **Mended in both, a commit each, for the day's Kotlin patch** (reviewer B has them): `ed6a61a2` the envelope,
  `ef64b4ee` a schedule's card, `792c0564` keys withheld; `86eaa85a` is Kotlin's answers for the three.
- **Checks.** `cargo xtask parity`: 333 lanes, 51,803 cases, none differing. Random inputs 700000 to 700799, made before
  the three mends: 192 lanes, 249,496 cases, none differing. `neue-core`'s tests, clippy on `neue-core`, `neue-lanes` and
  `neue-net`, and `stale` pass. Kotlin's 32 tests of what was touched pass, with `DiagnosticBundleTest`, `AiQueueTest` and
  the Android compile. The wrong ports of the touched lanes: running as this is written.
- **Not run:** the whole of `:core:jvmTest` and `:neue:jvmTest`, and the app itself.
- **The other hunter's batch** (`hunt/duel` to `cb94a2b2`) was read here: one gap and five missing tests, sent to it.
- **Looked at, nothing more found:** 180,000 spoiled provider streams, and a reply's markdown read at 249,491 lengths.
- **Read whole:** `sync`, `remote` and `neue-net`'s one way out: B420 and B421 came of it.
- **Next:** what the duel's hunter finds in this batch.
- **Decided:** Kotlin's own faults are listed and copied, not mended, but for the three the lead asked for.
