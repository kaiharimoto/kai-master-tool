# usability/first-deck

The first hour: first launch, and importing or building a deck. Brief: `docs/harness/briefs/use-first.md`.

**Done.** First use written before reading (`docs/usability/first-impressions.md`). Findings, counts, the redesign and its rounds
(`docs/usability/first-deck.md`). The redesign is built in `neue-pages` and held by `tests/first_deck.rs` and `tests/start.rs`.
Seventeen strangers have finished. **The desktop and the
phone, upright and lying down, have held up**: strangers 5, 8 and 14 got through every job without help. The guide is `docs/help/first-deck.md`, for the
desktop. The ninth tried pair B's `Decks…`: 2 clicks to another deck.

**Next.**
- The phone's guide, once R7.11 has redone the phone's builder: its rows still change.
- The walk on the emulator again: it passed at 8ba130bb without a copy or a paste in it. `walk.sh` step 11b now does both (Copy the
  code, Paste a deck, words by Ctrl V in the search and in the name), and has not run yet. A finger cannot paste words with the app's
  own buttons: touching one takes the keys from the field. The soft keyboard's paste does it, without the app's Java.
- When `Decks…` is merged, the guide's "Find it again" says so.

**Duel in the phone's tabs** (kai, 23 December 2026; `shell/rail.rs`, `TABS`), and Shootout lying down mended (B105; `pages/shootout/trial.rs`,
`beside`). Both are apart from Kotlin on purpose. The practice session changes `trial.rs` and `hands.rs` too: its taller answers are for the
row a phone upright has, and lying down there is no such row.

**Checks.** neue-pages and neue-host were run whole at 126924a5: 43 suites pass and 5 fail.
**These fail on purpose, do not mend them**: `tests/frame.rs`, two tests, shots `phone-menu` (New deck, Import and Export come first, and
what each page is for), `rail` and `rail-dark` (the index says what each page is for) and `phone-lying`; `tests/settings_shots.rs`, shots
`start…` (the setup's words, and where Next stands) and `display-lying`; `tests/decks_shots.rs`, `decks-lying`; `tests/duel_shots.rs`,
`lying`; `tests/webs_shots.rs`, `format-`, `siding-`, `plan-`, `drills-` and `trial-lying`. Every page's shot of a phone lying down differs in the tabs at its side, which now have names, and in no other word.
neue-android: clippy for x86_64 is clean. The lead's run built the APK; none was built here: Gradle could not find `rustls-platform-verifier`'s Java part. The two new Java methods compile against
Android 36 by themselves. Not run: Kotlin, parity.

**How to run it here.** `Xvfb`, `openbox`, `xdotool`, `libxkbcommon-x11-0`; make `~/.local/share` first (bug 4).
The phone: `NEUE_PREVIEW_PHONE=390x780`, the mouse its one finger.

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

6. *On a phone's width the Gestures page is not readable* (B171; Kotlin and Rust): More, Gestures; the table is cut to single letters. Mended
   here in Rust.

**Decided.** The strangers may use the real card pool on this machine; no picture or name from it is pushed.
