# usability/guide-ai

**Part**: usability, one of three: Ai, and writing a guide ([the brief](../../harness/briefs/use-guide.md)).

**Done**
- [First look](../../usability/first-look-guide-ai.md), [Ai](../../usability/using-ai.md) and [the guide](../../usability/writing-a-guide.md):
  steps, where someone gets stuck, the redesign, the strangers' counts, the faults.
- The designs, for a builder: [Ai](../../usability/design-using-ai.md), [the guide](../../usability/design-writing-a-guide.md),
  [Chessy, for kai to choose](../../usability/meeting-chessy.md).
- [An evening with Ai](../../usability/an-evening-with-ai.md) and [a friend's guide on a phone](../../usability/a-friends-guide.md), walked and mended.
- The redesigns as one clickable try: `python3 -I tools/usability/serve.py 8123 opened.txt`, then
  `http://127.0.0.1:8123/tools/usability/proto.html` (`?ai`: connected, a deck open; `?ai&limit`: the free limit reached). Under
  600 px wide it is the phone.

**Decided**
- No Rust: the pages are not ported (R7.8b, R7.9a, R7.10b). The designs say what each builder needs.
- No help pages yet. The redesigns are not in the app, and a page about them would be wrong for anyone reading it today.
  Write `docs/help/using-ai.md` and `docs/help/writing-a-guide.md` when they are built.
- The welcome's order and its other steps are left to the first-use session.

**How it was tested**: the release's `.deb` under Xvfb with an empty home folder; a pretend Google on this machine, reached with
`-Djdk.net.hosts.file` and a certificate of its own; made-up cards from `fixtures/ui/builder` for every picture here.

**Not tried by a stranger**: a mark in Contents going to its sentence, the second wording of Chessy's invitation, a card's list of mentions.

**Next**: kai's choice about Chessy. Improvement pair B may write about the logic and words. A real key on Google's free plan, tried by someone who has one. Then build, test again with a stranger, write the help.

**Checks**: nothing of the app is changed, so no Kotlin or Rust check was run. `node --check` on the try passes.
