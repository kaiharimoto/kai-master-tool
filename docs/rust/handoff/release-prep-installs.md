# release-prep/installs

The release's installs, updates, moved data, slower devices and crash reports (`docs/harness/briefs/rel-installs.md`).
Nothing here is released, and no workflow was started.

| Part | Where | State |
| --- | --- | --- |
| The switch (R8) | `docs/rust/R8.md` | Written. Six decisions in it are kai's |
| Moving data | `docs/release/DATA.md`, `STORES.md`, `cargo xtask stores`, `neue-store`'s `adopt` and `files`, `neue-profile`'s `lock` | Done and tested with made-up homes |
| Installers | `docs/release/INSTALLERS.md`, `SIGNING.md`, `rust/packaging/app/`, `.github/workflows/rust-switch-trial.yml` | The Linux trial passed here with the real 1.3.0. Windows, Mac and Android wait for CI |
| Updates | `docs/release/UPDATES.md` | Done and tested, once against GitHub itself |
| Slower devices | `docs/release/SLOW.md`, `rust/budgets.json`, `tools/rewrite/slow.sh` | See the page |
| Crash reports | `docs/release/CRASHES.md`, `neue-host`'s `crash_report` | Done. Where a report goes is kai's to choose |

**To run:** `gh workflow run rust-switch-trial.yml --ref <branch> -f version=1.90.0`.

**CI should also** run `cargo xtask stores --check` when `app/**` changes, watch `OldDataTest.kt` and
`MacScriptsExportTest.kt`, and set `NEUE_NEEDS_JAVA=1` for the Rust tests, so a missing Java fails them.

**Decided.** The switch is proposed as 2.0.0 on both tracks. The week's build is 1.90.n and is never published. A crash's words
never go in a report. A copied crash is the report, where Kotlin copies the whole trace.

**Missing before the switch.** Rust has no reader for the ladder, the puzzles, and the Mapper's boards and suites, so `adopt`
moves them unread (`STORES.md`, "none"). The diagnostics file has no Rust twin.

# R7.10b: sync and Your site, running

The slice of `docs/harness/briefs/r710b.md`, built on this branch as the lead asked. `docs/SYNC.md` is still the authority.

| Part | Where | Held by |
| --- | --- | --- |
| The wall | `neue_core::sync::own_place` | `neue-core/tests/own_place.rs` |
| A folder; Android's granted one | `neue_store::{folder_place, tree_place}`, `neue-android`'s `Places.java`, `ways.rs` | Their tests. The Java half was compiled and its signatures compared; **no device has run it** |
| WebDAV, Drive and GitHub | `neue_net::places` | `neue-net/tests/places.rs`, a made-up server on a real socket |
| The browser coming back | `neue_net::sign_in` | `tests/sign_in.rs` |
| Passwords and tokens | `neue_store::secrets`; Android's Keystore through `Places.java` | `neue-store/tests/secrets.rs`; the Keystore as above |
| The app's state as items | `neue_pages::sync::{items, seen, memory, shelf, window}` | `sync/tests.rs`: two devices, 196 pairs of edits, a cut at every step |
| The centre | `neue_pages::sync::{centre, queue}` | `neue-pages/tests/sync.rs` |
| Settings and the setup's step | `pages/settings/{forms, sync, site}.rs`, `start.rs` | The same, `tests/{site, start}.rs`, eight studio shots |
| Your site | `neue_pages::{site, guide_page}` | `neue-pages/tests/site.rs`, `site_law.rs` |
| The Kotlin lines read | | `neue-lanes/tests/sync_pins.rs`, 493 of them |

**Decided**

- The preview marks its places with `neue-rust-preview.txt`, and its devices' ids begin `rs-` (Kotlin's begin `d`). A place with any
  other device's list, or with `blobs/` and no mark, is refused before a byte is written. R8 takes the wall away, after every
  device has a Kotlin release with B198's mend (`R8.md`, "The last Kotlin release").
- Plain `http` to a WebDAV server is refused unless it is on the local network. Kotlin sends the password.
- B143 keeps Kotlin's answer. B144, B147, B183, B198 and B199 are mended here: what moved while a sync ran stops it, what cannot be
  read or is not known is set aside in `sync/shelf` and never deleted, and a mark in the database and beside it says when the
  two are not one.
- On Android a file is written beside itself and renamed. Kotlin writes straight into it, so an app closed in the middle leaves half
  a blob under its name, which no device writes again.
- Google Drive stands among the choices and cannot be chosen; it comes with the switch.
- Ctrl V now pastes words into every field. Before this it took only pictures.

**Left out, and for whom**

- **The reader** (R7.9a) is not here, so nothing opens Publish yet. It calls `site::ask(app, deck)` and joins `site_law.rs` by its
  file; it calls `sync::{open_guide, close_guide, book_changed}` and shows `sync::{guide_status, guide_recoveries}` with its Review
  copies. `sync::changed` is for anything written outside the database.
- A guide with a home page of its own is refused in words: `GuideHomePage` has no Rust twin.
- A guide's art packs (`guide-art/`) and Present's part of the status wait for those slices.
