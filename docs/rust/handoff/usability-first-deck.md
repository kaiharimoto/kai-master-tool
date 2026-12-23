# usability/first-deck

The first hour: first launch, and importing or building a deck. Brief: `docs/harness/briefs/use-first.md`.

**Done.** First use written before reading (`docs/usability/first-impressions.md`). Findings, counts, the redesign and its rounds
(`docs/usability/first-deck.md`). The redesign is built in `neue-pages` and held by `tests/first_deck.rs` and `tests/start.rs`.
Seventeen strangers have finished. **The desktop and the
phone, upright and lying down, have held up**: strangers 5, 8 and 14 got through every job without help. The guide is `docs/help/first-deck.md`, for the
desktop. The ninth tried pair B's `Decks…`: 2 clicks to another deck.

**The phone's guide** is `docs/help/first-deck-phone.md`, its pictures from the emulator's walk at 14b7a931, which passed on the phone and
the tablet with Duel in the tabs. I followed its steps on the Rust app at a phone's size, but for scanning, sharing and turning, which need a phone.

**Next.**
- **A phone cannot read a card yet** on this branch: the card opened large is not drawn (R3.md says so), and the Details tab does nothing.
  `rust-work/r710a-sync` has Details; I found no branch that draws the large card. The guide's "To read a card, press and hold it" is true
  only once that is drawn.
- Test hand's mend held up upright with a stranger (`usability/practice` at abb18c67: five jobs, 12 actions). Lying down it is the practice
  session's, which has it in hand: leave the duel's files to it.
- Tips and notes that lie over the pool: weighed for the lead and left. No stranger was stopped by one there. One tip still covers the last
  reason on Legality.
- Reviewer A has the branch, and reviewer B the three commits of B105.
- The guide again when the phone's builder rows change (R7.11, pair B's split view). In the next merge take the lead's "held still" step
  in `walk.sh`.
- A finger's paste into the search is the soft keyboard's own and has not been tried: a phone's owner must.
- When `Decks…` is merged, the guide's "Find it again" says so.

**Duel in the phone's tabs** (kai, 23 December 2026; `shell/rail.rs`, `TABS`), and Shootout lying down mended (B105; `pages/shootout/trial.rs`,
`beside`). The tabs are apart from Kotlin on purpose. The mend is in Kotlin too (14b7a931, with 9f70dee6 and 9d949a52 the same change in
Rust) and is with reviewer B for a patch; teaching Ai and card against card lying down were compiled there and never drawn. The practice session changes `trial.rs` and `hands.rs` too: its taller answers are for the
row a phone upright has, and lying down there is no such row.

**Checks.** neue-pages and neue-host were run whole at 126924a5. Since then `first_deck` (14) at 9f70dee6, `shootout` (75) and clippy at
9d949a52, and Kotlin's `:neue:jvmTest` (689) at 14b7a931. At
3c8ceee2: `prep`, `siding`, `webs`, `duel_page`, `window_ways`, `decks`, `forms`, `fingers`, `keeping`, `two_at_once`, `frame_pins`.
**These pictures fail on purpose, do not mend them.** Every phone picture that shows the tabs: Duel is there in Shootout's place, and lying
down the tabs have names.
- `frame.rs`, two tests: `phone`, `phone-360`, `phone-lying`; `phone-menu` (New deck, Import and Export come first, and what each page is
  for); `rail`, `rail-dark` (what each page is for).
- `settings_shots.rs`: `display-phone`, `display-lying`; every `start…` (the setup's words, and where Next stands).
- `decks_shots.rs`: `decks-phone`, `decks-phone-360`, `decks-lying`, `versions-phone`.
- `duel_shots.rs`: `lying`, `phone`, `phone-360`, `phone-card`, `phone-log`, `phone-opening`, `phone-pile`, `guest-phone`, `replay-phone`,
  `replay-review-phone`, `search-phone`.
- `webs_shots.rs`: every `…-phone` and `…-lying`, and `results-phone-below`; `setup-lying` and the four `trial-lying…`
  differ in the tabs alone.

neue-android: clippy for x86_64 is clean. The lead's run built the APK; none was built here: Gradle could not find `rustls-platform-verifier`'s Java part. The two new Java methods compile against
Android 36 by themselves. Not run: `:core`'s tests, parity.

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
