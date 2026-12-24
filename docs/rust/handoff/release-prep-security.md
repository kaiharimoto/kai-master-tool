# release-prep/security

The release's security and privacy (`docs/harness/briefs/rel-security.md`).

- **Done.** [The checklist](../../release/checklist-security.md) and [what the app does with data](../../release/privacy.md).
  In Rust, one a commit: the data folder closed to other users, and a new Linux home accepted (`neue-profile`); the
  person's folders out of the issue a crash begins; a backup far larger inside than its file refused; SQLite and `zip`
  raised past their advisories; `cargo xtask notices` and `packaging/THIRD-PARTY.txt`.
- **With the lead**, not written here: an old browser key in history, and other work this branch carries.
- **For the bug list.** Kotlin on Android: a keys file that cannot be read is taken as empty, so the next key saved writes
  over the others (`AiPlatform.android.kt`, `all()` and `write()`; the desktop was mended). Kotlin: a new person's 2 GB of
  pictures begin before the setup asks. Kotlin: a crash's issue names the person's folders. Kotlin: Android's own backup
  is on (`allowBackup`).
- **For other slices.** R6.7b: the address `web_fetch` connects to must be checked, not only its name; keys in the
  system's keychain. rel-installs: put `THIRD-PARTY.txt` in every installer. CI: `cargo xtask notices --check` and `cargo audit`.
- **Decided.** The Rust app differs from Kotlin on purpose in the first four of these mends. No lane moves.
- **Android's new key.** [The page for kai](../../release/android-key.md), whose steps 1 to 4 kai may begin on the lead's word.
  `tools/android/sign-rotated.sh` signs; [`release-yml.patch`](../../release/release-yml.patch) is the change to `release.yml`,
  to go in only on reviewer C's word on `07a8340e7` and with kai's print filled in, twice. `android-key-check.yml` has to be on
  `main` before kai's step 7. No session makes, sees or asks for the real key.
- **Rehearsals**, by a throwaway key, nothing published: `android-release-rehearsal.yml` (51437020441) and
  `android-key-rehearsal.yml` (all nine Androids by hand, 51426376825; by the app's own Update button, 51443034319). The walks
  by hand run only when dispatched. An emulator now and then allows an app 16 MB, and it dies: the walk sets the limit itself.
- **With reviewer B, for the second patch**: `bb00d0bef` (an update goes to Android's installer) and the log's three,
  `c128d6912`, `7a283b76f` and `686e7075c`, which go together, and `836f583c3`, `f5b5e01bc` and `114c9a20b` after them.
  The log's Rust half is with the Android, storage and performance hunter; until it is ported, `crash_pins.rs` says less than it
  seems to.
- **The patch after 1.3.2 is this branch**, on the lead's `82a30f51f`. The lead asked for a branch of its own; this session may
  push to this one alone. Only what a reviewer passed was taken, in this order, each picked, so its hash here is another:

  | What | Commits | Who passed it |
  |---|---|---|
  | The address guard | `9ffc7484a` | Pair B's builder, trying the same code at `56e527f29` |
  | B635 to B640 | `176213211` to `8d4cd6a14` | Reviewer C |
  | B664, the remote's log | `3499b5ded` | Reviewer C |
  | The World's mark | `68a4d43ee`, `3282cbdd4` | Reviewer C, by reading |
  | The log's scrubbing | `255b103b1`, `e858d328a` | Reviewer B |
  | B624 | `9548383fc`, `089f7a8c9`, `5d9e491d1` | Critic A |
  | B209, B210 | `61015de00` | The lead, by reading |
  | B643 | `c94041bb6`, `d99f557dd` | Reviewer B |
  | B525 to B527 | `e660a8ef4`, `48777d7d2`, `5c5cb2e5d` | Critic A |
  | B621, B536 | `4a916a78d`, `4a1f42808`, `1e659fce2` | Critic A |
  | B81, B528 to B533, B535 | `76ae3da59`, `cffa1a1c7`, `4b03458a0`, `4767850be`, `22237b55c`, `cca6c4c32`, `3d7115195`, `f605df4e4` | Critic A |
  | B521, B318 | `52f57b6f7`, `c4a161be5` | Reviewer B |
  | hunt/platform's follow-up to B536; hunt/ai's B428, B429 and one more | `61e9a2288`; `cf1ee2fce`, `d471655c7`, `d45d13aae` | Reviewer B, by reading |
  | B665 | `5bbd0f53e`, `173a977bd` | Reviewer B, by reading |
  | hunt/ai's seven, with B422 to B425, B631, B632 and B645 | `c39844013`, `8743abd9f`, `bce1470d0`, `881d5130a`, `bc23615be`, `116cec60b`, `f3bcb937c`, `894218336`, `9f4ff9ec5`, `5790bf521`, `4003b803a`, `c66d1c014` | Critic A; the Rust halves reviewer B |

- **A choice in the World's mark**: what the person's own conversation writes under `lib/effects/` is not marked. They asked for
  those cards, and writing effects has to read rulings. Python in a World can write wherever the person's account can; it is off
  until they allow it.
- **For whoever merges `3282cbdd4`**: add `outside` to `xtask/src/stores.txt`, under `world/*/`, on the line of
  `neue/world/Worlds.kt`, in the same merge; that file is on `review/c`, and its check refuses the name before then.
- **The operator**: `4fb99b8fb`, and `009bd0b58`, both passed by critic A. For a later patch: `OperatorDigest`
  and `DecisionLog` go by the same rule before they cut; `desk_runs` reads the crews' logs once.
- **Frozen at `b555d87a5`**, which the lead releases as neue-v1.3.3 and v1.5.9. On its code, with no Android SDK: `:core` 5,236 tests
  and `:neue` 811, none failed or skipped; all 334 lanes agree; clippy and fmt are clean. CI has the rest: build-app 51500947783,
  android-smoke 51500951335, rust 51500954387 (the gate's own self-checks and the wrong ports). No real phone has been tried.
- **Release notes**: `docs/releases/neue-1.3.3.md` and `docs/releases/v1.5.9.md`, read by the lead.
- **The Rust run** stopped at seven tests of `neue-lanes`: `ee28050cb` puts the pinned lines right and touches nothing but tests.
- **Read for others, 24 December**: R6.7f's background following, yes at `fd8c26095`. The study's browser, `438644e35` on
  `rust-work/r72a-decks`, not yet: its builder and the lead have the list by message. Read again when a new commit comes.
- **For the patch after, passed**: `2d07371ee`, `cf845b748` and `e2b844df7` (hunt/platform; read here); `05087b535` with its fixtures (B403, B404; reviewer B, by reading), and `4e7e9679d` and `6aa731a4c`
  (B537, B538; read here).
- **Not on it**: hunt/ai's `8ddda37c3` and `c92200706` (B426, B427), mended since and passed by critic A at
  `7b70e66c8`, for the patch after: hunt/ai joins them, and `DeckGone.kt` must pass `KeepFirst.NEVER` twice. hunt/duel's `6c5a608c9`, `8a0b68e2a`, `c52eb87e5`, `ace3660ca` and `3536b82b` (B205,
  B207, B200, B208), in that order, which reviewer A is asked to read. B523 (`2b7d128fd`), which nobody has passed for this patch.
- B636, B637, B639 and B640 have their Rust half with R6.7c's builder; B635 and B638 carry theirs.
- **After 1.3.3, on this branch.** In 1.3.4 and 1.5.10: `94b5a7834`, `add1fc986` and `7d8c6b51d`, passed by critic A and, the study's,
  by `rust-work/r72a-decks`. For the release after, with critic A: `e80747115`, `927c0034a`, `0069fe83e`, `03633361b` and
  `3d79b0a71`; each says what it does. The tests of the study's browser need `NEUE_TEST_CHROME`, or they skip themselves.
  Read here: hunt/duel's join of the study to Rust's browser, yes at `aa55a9f65`; Google Drive in Rust, yes at `55113653a`.
- **Next.** Planted keys on Windows, a Mac and Android, once Rust keeps keys. The Kotlin libraries against their advisories.
  The app's manifest claims every file another app opens, not decks alone: try which filters still open a `.ydk` from the usual
  places on the nine Androids; the Rust preview's manifest has the same lines.
- **Checks.** On the merged branch: the guard's Kotlin tests, `web-guard` 22 cases with 0 differing and 55 of 55 wrong ports
  caught, `ai-providers` 90 cases, clippy over the workspace. The whole workspace's
  tests pass, and 333 lanes with 52,132 cases differ nowhere (23 December, `c89c78d5a`).
- **Not run.** The full Kotlin suites on the merged branch, the emulator walk of `android-smoke.yml`, Android 8.1, a real device,
  and `release.yml`'s own environment, Approve and publishing.
