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
- **For the patch after, on reviewer B's line at `8071b537c`**, a commit each, in the lead's numbers B635 to B640:
  `176213211`, `0a235341d`, `5c1a06c03`, `40dfcd129`, `0444da60f` and `98abd71dc`, then `f6a59a5ec`, `ac4b35798` and `a6bb89e9a` and two commits of tests to `8d4cd6a14`. Each has a test that fails without it.
  The first and the fourth carry their Rust half; the other four's is with R6.7c's builder, whose branch has those tools.
- **For that patch, waiting for a reviewer**: `68a4d43ee` and `3499b5ded`. Their messages say "not compiled yet"; both were built
  and tested on 24 December with `tools/rewrite/neue-tests.sh`, which needs no Android SDK, and each one's test fails without
  it. `255b103b1` and `e858d328a` too, to the log's.
- **For that patch too**: `9ffc7484a`, one commit on reviewer B's line at `7432a75f7`: which addresses Ai may read, judged as
  each is opened, and where a redirect leads. It is the last of `4b7de4a8d`, `b6a686fc1`, `0591b1623` and `7ad66f31c`, which are
  not to be taken by themselves. Pair B's builder tried `56e527f29`, the same code but for a comment and a test.
- **Next.** Planted keys on Windows, a Mac and Android, once Rust keeps keys. The Kotlin libraries against their advisories.
  The app's manifest claims every file another app opens, not decks alone: try which filters still open a `.ydk` from the usual
  places on the nine Androids; the Rust preview's manifest has the same lines.
- **Checks.** On the merged branch: the guard's Kotlin tests, `web-guard` 22 cases with 0 differing and 55 of 55 wrong ports
  caught, `ai-providers` 90 cases, clippy over the workspace. The whole workspace's
  tests pass, and 333 lanes with 52,132 cases differ nowhere (23 December, `c89c78d5a`).
- **Not run.** The full Kotlin suites on the merged branch, the emulator walk of `android-smoke.yml`, Android 8.1, a real device,
  and `release.yml`'s own environment, Approve and publishing.
