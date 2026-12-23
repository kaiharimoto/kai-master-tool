# usability/first-deck

The first hour: first launch, and importing or building a deck. Brief: `docs/harness/briefs/use-first.md`.

**Done.** First use written before reading (`docs/usability/first-impressions.md`). Findings with counts
(`docs/usability/first-deck.md`). Stranger 1 (a deck from nothing) finished.

**In hand.** Stranger 2 (a friend's `ydke://` code, on Kotlin 1.3.0). The redesign in Rust: a setup of three steps, pasting a
deck, the empty decks named, "Needs 40 cards".

**Next.** Phone with a stranger; test the redesign with fresh strangers; the user guide only after one gets through.

**Bugs, with steps** (Kotlin 1.3.0):

1. *A rename is not saved.* Save a deck with Auto save on. Change its name, press Enter, change no card. Decks still shows
   the old name; press New deck, or close, and the new one is lost. `DeckBuilderState.rename` never sets `dirty`.
   In Rust the builder has no rename yet (R7.11): it should mark the deck changed when it comes.
2. *Closed during first setup.* `SQLITE_BUSY` from `PreferencesRepository.saveNeue`, 7 s after the first frame, on an empty
   profile, as Later was pressed. Once in five launches on a busy machine; two tries to repeat it failed. Likely, not
   proved: the pool's first write held the database too long.

**Decided.** The strangers may use the real card pool on this machine; no picture or name from it is pushed.
