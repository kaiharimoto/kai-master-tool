# usability/first-deck

The first hour: first launch, and importing or building a deck. Brief: `docs/harness/briefs/use-first.md`.

**Done.** First use written before reading (`docs/usability/first-impressions.md`). Findings, counts, the redesign and its rounds
(`docs/usability/first-deck.md`). The redesign is built in `neue-pages` and held by `tests/first_deck.rs` and `tests/start.rs`.
Six strangers have finished. **The desktop's redesign has held up**: the fifth got
through all seven jobs without help. Its guide is `docs/help/first-deck.md`. The sixth walked the phone's layout as it is in Kotlin.

**Next.**
- A stranger with "open your other deck", when improvement pair B says `improve/your-decks` is built. Then the guide's "Find it
  again" changes.
- Pasting a deck on Android, for a machine with the SDK (`docs/usability/first-deck.md`, "Left for later"). Then a phone stranger
  on the redesign, and the phone's setup, which nobody has walked.

**Checks.** neue-pages and neue-host were run whole. **These fail on purpose, do not mend them**: `tests/frame.rs`, two tests, shot
`phone-menu` (New deck, Import and Export come first), and `tests/settings_shots.rs`, one test, shots `start…` (the setup's words and
Next's place). Not run: Kotlin, parity, a build of `neue-android` (match arms were added in `asks.rs`).

**How to run it here.** `Xvfb`, `openbox`, `xdotool`, `libxkbcommon-x11-0`; make `~/.local/share` first (bug 4).

**Bugs, with steps** (Kotlin 1.3.0):

1. *A rename is not saved.* Save a deck with Auto save on. Change its name, press Enter, change no card. Decks still shows
   the old name; press New deck, or close, and the new one is lost. `DeckBuilderState.rename` never sets `dirty`.
   In Rust the builder had no rename; this branch adds one that marks the deck changed.
2. *Closed during first setup.* `SQLITE_BUSY` from `PreferencesRepository.saveNeue`, 7 s after the first frame, on an empty
   profile, as Later was pressed. Once in five launches on a busy machine; two tries to repeat it failed. Likely, not
   proved: the pool's first write held the database too long.

3. *A deck edited just before New deck was lost* (Rust). Add a card, press New deck within 1.5 s: Decks lists none. Mended here
   (`library::keep_before_another`). Kotlin reads the same way; one try there did not show it.
4. *A new Linux account keeps nothing* (Rust). With no `~/.local`, the first launch refuses its own folder (`neue-profile`). Not mended.
5. *At 1500 px Import and Export go into More, at 1440 they do not* (Kotlin), while "Card art 2%" is shown in words.

6. *On a phone's width the Gestures page is not readable* (Kotlin, Phone preview): More, Gestures; the table is cut to single letters.

**Decided.** The strangers may use the real card pool on this machine; no picture or name from it is pushed.
