# hunt/ai: bugs in Ai's harness

For a session that knows nothing. The brief is `docs/harness/briefs/hunt-ai.md`; the numbers are B400 to B499.

- **Listed:** B400, B401, B403 to B412, B416 to B418. B402, B413, B414 and B415 were told to the
  lead in messages and are in no file, since someone could use them.
- **Mended in Rust:** B401 (`kotlin/regex.rs`: a pattern is now steps in a list, never a call inside a call) B408
  (`ai/wire/open_ai_chat.rs`: the halves of a character cut between two pieces are joined),
  B411 (`ai/rules/wikitext.rs`: a depth limit) and B412 (`kotlin/regex.rs`: a lazy match no longer counts to the end).
- **How it was looked for.** A test that is not committed calls each of the 855 public functions of `neue-core` that take
  text, with 140 odd texts and long repeats, on a 2 MB stack. The old and the new pattern matcher gave the same answers on
  17 million random pairs of pattern and text.
- **Checks:** see the end of this note.
- **Next:** the pretend server, planted keys, the crew's budget, random inputs 700000 to 700799 against Kotlin.
- **Decided:** Kotlin's own faults are listed and copied, not mended.
