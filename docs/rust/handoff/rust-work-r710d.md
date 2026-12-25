# R7.10d: what sync left out, on `rust-work/r67b-apps`

From the lead's `bab2efbeb`. The Kotlin it was read from is in `:neue`, so it is held by pins (`sync_pins.rs`, `reader_pins.rs`) and
page tests; the rules under it had their lanes already (`sync-cloud`, `sync-engine`, `guide-reading-html`).

| Piece | Where | Held by |
| --- | --- | --- |
| 1. Google Drive | The centre had its sign-in, folder, stamps and pace from R7.10b. New: `neue_net::sign_in::registration`, both apps' `drive()`, a phone's way back and its staying awake (`neue-android`'s `awake.rs`, `ways.rs`, the front door) | `neue-pages/tests/sync.rs`, a made-up Google; `places.rs`, that only Google's two hosts are asked |
| 2. Review copies | `reader/recovered.rs`, opened from the reader's sync line and Guide tools | `tests/sync.rs`, two devices; `reader_pins.rs`; four of Kotlin's pictures (`copies*`, `tools-copies*` in `fixtures/ui/reader/`) |
| 3. Art packs in sync | `sync/art.rs`, `guide_art::{export_synced, install_synced}` | `tests/sync.rs`: sent, fetched, a wrong file refused, a name that is a path never taken |
| 3. A home page of its own, published | `guide_page.rs`, by the reader's own `home_page.rs` and `deck_fit` | `tests/site.rs` |
| 4. Present's status | `sync::{presentation_status, present_changed}`, `present/holder.rs`, `pages/present/review.rs` | `tests/sync.rs` |
| R7.10b's three calls to the remote | `sync/centre.rs`: `synced`, `owes_a_sync`, `is_open` | `tests/sync.rs`, `settings_remote.rs` |

**Decided**

- The registration comes from the build's environment by the names Kotlin's build has, `GOOGLE_OAUTH_CLIENT_ID` and
  `GOOGLE_OAUTH_CLIENT_SECRET`, and from nowhere else. No workflow of Rust's hands them in yet: **the release's must**, on the desk
  and on Android. Without them Drive stands among the choices, cannot be chosen, and says so (Kotlin leaves it out).
- The preview's wall holds on Drive as elsewhere: a place a Kotlin app syncs in is refused before anything is written.
- The way back from the browser is `neue-rust-preview://signed-in`, since the Kotlin app may stand beside the preview. R8 gives it
  Kotlin's `neuemastertool`.
- A token asked for again during a sync is let go of where the person signed out or in to another account while it was asked
  for. Kotlin put it back over theirs; mended there too (B701), with "at at" in `presentationStatus` (B700).
- The pack a guide names is read from the very bytes that were agreed. A guide written again during the sync waits for the next one.
- A guide whose artwork is not on this device is not published, and it is said why. Kotlin says the same after "The site could not
  be reached".
- After the reviews: the way back answers only the sign-in that asked (any other `state` is a 404 and it waits on); a key is
  looked at and written in one turn (`Secrets::put_if`); a sign-in sets only what it found, on the settings as they are when it
  ends; and one whose account has no name is refused, since an account with no name could not be told from another.
- The remote's page open makes the pace ten seconds at once, not from the next look on.

**Present, joined with R7.7b**

- The check says `sync::presentation_status(app, p)`, with *Sync now* beside *Export travel copy* while this device syncs. It is
  made again after each sync, since a picture may have come with it.
- The holder tells sync of each one written or taken away (`told_sync`). A sync begins by writing the last edits
  (`holder::settled`), and one that could not be written stops it with its words, as Kotlin's `SyncCenter.run`.
- What a sync or a restore puts in `present/` is read again by the page (`kept_pages.rs`), and an edit not yet written stands over it.

**Elsewhere**

- The three shots of the reader that stood undrawn (`at-lookup`, `at-term`, `at-checklist`) are drawn: the made-up guide's lookup is
  of routes between its own cards now, which name no printed card, where the other kind's refusal does.
- The studio takes `--recovered=<folder>`, which makes one real sync with an empty place. Its `--ai` modes stand in a method of their
  own now: the shot's was past the JVM's 64 KB with one line more.
- Kotlin lets the words of a copy be selected; no text in the Rust kit can be yet, so they are taken by Copy page and Copy source.

**Not checked here**: a real Google account, a browser, a device. The Java was compiled against Android 36 as far as it goes without
the libraries; the APK is CI's to build.
