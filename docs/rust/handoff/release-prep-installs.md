# release-prep/installs

The release's installs, updates, moved data, slower devices and crash reports (`docs/harness/briefs/rel-installs.md`).
Nothing here is released, and no workflow was started.

| Part | Where | State |
| --- | --- | --- |
| The switch (R8) | `docs/rust/R8.md` | Written. Six decisions in it are kai's |
| Moving data | `docs/release/DATA.md`, `STORES.md`, `cargo xtask stores`, `neue-store`'s `adopt` and `files`, `neue-profile`'s `lock` | Done and tested with made-up homes |
| The first start, and the way back | `neue-store`'s `adopt`, `start` and `trial`; `neue-app`'s `main`; Settings › Backups; `neue-preview --move-check <copy>` | Built and tried on made-up folders, at a desk's size and a phone's. The switch's own build is one feature, `switched` (`neue_core::edition`): its name, log, update track and sign-in, Android's first start and its own updates, and, as a commit of its own to be read first, the door to Kotlin's folder (`R8.md`, "The door"). It passed on the emulator in the switch's trial |
| Installers | `docs/release/INSTALLERS.md`, `SIGNING.md`, `rust/packaging/app/`, `.github/workflows/rust-switch-trial.yml` | Run 51663019711 passed on all five systems at `b44d8b3ed`, both ways, FFmpeg in every package, the unattended update kept and put back |
| Updates | `docs/release/UPDATES.md` | Done and tested, once against GitHub itself |
| Slower devices | `docs/release/SLOW.md`, `rust/budgets.json`, `tools/rewrite/{slow.sh, year.py, hands.py}` | The whole app measured beside Kotlin's on one core, 2 and 4 GB, and on a slow disk. The APK packed small (`apk/build.gradle.kts`) waits for CI |
| The release | `docs/release/rust-release.md`, its draft `rust-release.yml`, `tools/release/start.sh` | A plan and a draft. Never run; its first trial (1.90.0, nothing published) is the lead's to start |
| Crash reports | `docs/release/CRASHES.md`, `neue-host`'s `crash_report` | Done. Where a report goes is kai's to choose |

**To run:** `gh workflow run rust-switch-trial.yml --ref <branch> -f version=1.90.0`.

**Found while measuring, 24 December** (rows for `BUGS.md`, which the lead keeps):

- **B830.** Rust's builder opened the deck saved last, where Kotlin's opens the library's default. The same as B349, whose mend (`hunt/pages`, `b6945645e`) stands; this
  branch's own is taken out.
- **B831.** The list of replays, the results and the reviews were read on the window's thread: 0.4 seconds for 300, and seconds from a slow
  disk. More than 24 are read away from it, "Reading the replays kept…" meanwhile.
- **B832.** Decks and the reader of a deck with no guide read every guide's book whole to count its chapters, at each opening. Counted
  once until its file changes, and more than four away from the window.
- **B833.** The APK was 173 MB, its two libraries laid in whole. Packed (`90ff63793`), it is 84 (CI, `bb350779e`). Android unpacks them as it installs, so a start should cost
  the same. That is not measured.
- **B183, both apps.** Kotlin deleted every deck on the other device when its own database was gone (`SyncAfterDamageTest`, four tests that failed
  first, `e5e9b25fd`). It marks the library now as Rust does, by the same row and file. Rust went by an agreement whose library was lost before
  its first start, and by one whose webs Kotlin had set aside: both mended. `stores.sh --sync` holds, Kotlin to Rust to Kotlin.
- **B834, both apps: the same for the files.** With one of 14 kinds of folder gone (Ai's memory, notes of decks, playbooks, evidence, guides,
  conversations, own pictures, presentations, replays, combos, worlds, Shootout, deck versions, effects), or made again empty, the next sync deleted
  its files on the other device; with an older copy put back it undid what was written there since. Each folder has a mark now (`.agreed`, and
  `sync/folders.json`), the same in both apps: `SyncStores.kt` and `sync/stores.rs`, held by `GoneStoresTest` and `tests/gone.rs`. Webs and Prep go
  with the library, whose mark held them already: a test each. What a person deletes is still deleted everywhere, Forget everything too.
  **Not told apart:** one single file gone or older, which reads as deleted or edited. A folder lost before its first marked sync is known only
  if it is wholly missing, and one inside Ai's not then either (Forget everything used to take those away whole); the whole of Ai's is.
  **What it costs:** where an older copy of a folder is put back, a file deleted since comes back everywhere. Rather that than an edit undone.
  Session r713's reading found that a sync ended while it wrote the marks (or one on a full disk) took an untouched folder for lost, and an edit made since
  gave way to the place's older version. Both marks are written down now until the new one is in, for the folders and for B183's library, which had
  the same gap. Four tests in each app failed first, or fail with the mend taken out.
- **On r710a's join** (`9e48e2717` merged in): a web, Prep or a setting that came is on the disk before it counts as taken, and all of them before what
  was agreed is written (`NeueHolders.kept`): refused by the disk they were only in memory, and after a restart the older ones went out over them.
  `SyncMemory.kt` and `memory.rs` are r710a's whole; what a cut-off sync received is written down there for the library's next mark too.
- **B118**: a duel left in play that does not read goes whole to `backups/unread/duel-….txt`. Not `.json`: sync takes each of those for a lost document and
  meets its place afresh. `TriedAgainTest`'s save by hand failed once in a long run ("never said") and passed in every run since; not understood.
- **B643 is closed**: `c94041bb6` and `d99f557dd` are in neue-v1.3.4 and v1.5.11, and Rust has had its own since R7.10b.
- **The first start's window** (the lead's order): `neue_store::watch`, `neue_host::waiting`, `neue-app`'s `waiting.rs`, and `Copying` in
  `neue-android`'s `shell.rs`. winit's loop runs twice, the copy's window first. `ends.rs` closes it at every file of the copy and of a way back
  and finds the folder as it was. A screen reader is told its three lines at a desk; on Android it is not, yet. **Android's page is compiled by CI alone and nobody has seen it.** Decided there: no way to stop it, since a
  phone's activity may go and come by itself while the copy runs.
- Past about 6,000 files on a slow disk the operator's update, which waits 120 seconds, puts the old app back: day 1's is kai's own press.

**CI should also** hold the newest Kotlin release of each track to the port, in `rust.yml`'s Linux job and in `rust-release.yml`'s
`version` job. It passes for `neue-v1.3.3` and `v1.5.9`:

```sh
for track in neue-v v; do
  tag=$(git ls-remote --tags origin "$track[0-9]*" | sed -nE "s#.*refs/tags/($track[0-9]+\.[0-9]+\.[0-9]+)\$#\1#p" | sort -V | tail -1)
  git fetch --depth 1 origin tag "$tag"
  (cd rust && cargo xtask stored --against "$tag")
done
```

It fails on a document, class, key, enum entry or type the port lacks, and on a default that is another: Kotlin leaves a default
out of what it writes, so the port would read its own.

**CI should also** run `cargo xtask stores --check` when `app/**` changes, watch `OldDataTest.kt` and
`MacScriptsExportTest.kt`, and set `NEUE_NEEDS_JAVA=1` for the Rust tests, so a missing Java fails them.

**Decided.** The switch is proposed as 2.0.0 on both tracks. The week's build is 1.90.n and is never published. A crash's words
never go in a report. A copied crash is the report, where Kotlin copies the whole trace.

**Ended at every write** (`neue-store/src/ends.rs`). A child process does the first start or the way back and ends itself at a given moment:
after each folder, copy, date, name and removal, and with half of each file copied. That is 16 moments for the first start and 40 or 50 for
the way back, one start or two ended at each, then one that runs to its end. The data is untouched, one whole copy is kept, and what the
way back takes the place of is set aside. It is an ordinary test, so `rust.yml` runs it on Windows and both Macs. A power cut, which can lose what the
system had not yet put on the disk, is not tried by it.

**The way back and sync.** `sync/state.json`, `place.txt`, `aside.txt` and `library.txt` hold for the one library they were agreed with. The way back
takes them out first and puts the kept ones in after the library, the place last; those that were not kept stay out. Until 24 December an agreement made after
the switch was left beside the older library, and the next sync, Kotlin's too, would have deleted on every device the decks it lacks. No build
had it: the door is shut.

**A data folder that is away** (B550's cousin, at the first start). A folder taken over that is not there stops the start before
the lock: it says which folder and to bring the drive back, and makes nothing (`start::is_there`). Where the data
folder is itself the place a drive is mounted on, and the system leaves that place empty, the app opens as for somebody new.

**Decided: that last case is not told apart.**

- It is rare. On Windows a drive mounted in a folder is a link that stays when the drive goes, so reading it should fail and the start
  stop (not tried on Windows). A Mac and a Linux desktop mount drives in a folder of the system's, and take it away with the drive. What is left is a Linux with a line in
  `/etc/fstab` for the folder itself, made by hand. Neither app has a setting that names its folder.
- Nothing at the first start can tell. Kotlin keeps no record of its folder anywhere outside it, and the preview's settings never knew it.
- A mark beside the folder would tell from the second start on. It would be the one thing the app writes outside its folder, and it would
  also stop somebody who emptied the folder to begin again.
- Nothing is lost. The data is on the drive, untouched, and opens when the drive is back (`move_attacks.rs`). What was made in
  between lies under the mount, where the system hides it. Kotlin does the same today.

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
- Plain `http` to a WebDAV server is refused unless it is on the local network.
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

# The Kotlin mends of sync (B198, B199, B643)

| Commit | For | What |
| --- | --- | --- |
| `db930691` | the second patch | A sync agrees only what this device placed. A web, a Prep, settings or a deck that does not read replaces nothing |
| `dceea999` | the second patch, if it is still open | The same commit's tests, which could fail by chance, and two holes in them closed |
| `c94041bb` | the patch after | A stored document that does not read is kept in `backups/unread`, said in a note, never sent, and taken back from the other devices |
| `d99f557d` | the patch after, on top of it | A deck's groups the same way: read before the sync reads what was agreed, and kept before a save writes over them |
| `5bbd0f53`, `173a977b` | the patch after, the end of its line | B665, and notes where sync stopped or something could not be set aside. Read by reviewer B |

Each old behaviour was put back alone, and each fails a test. All 739 tests of `:neue` pass on `173a977b` with no Android SDK
(`tools/rewrite/neue-tests.sh --all`), and all 5,217 of `:core` on `d99f557d`. The APK's Kotlin on `173a977b` is CI's to compile.
**No device has run any of this.**

**What stays open.** A deck or a web that 1.3.2 agreed without reading, one sync before the update, still goes out as deleted: closing
that costs a download at every deletion (reviewer B agrees). Where a deck's groups can be neither read nor kept (a full disk),
a save writes its cards and leaves them, so groups edited then are not stored. While an item waits, the older device says nothing of it.

**In Rust** what waits is on the shelf. An edit made here meanwhile stays, and Settings says how many wait. Once the app is brought
up to date a deck is kept beside what came, settings and Prep are merged, and of anything else the later edit stands. Settings the app
cannot save stop the sync, and so does a format that does not read here. A deck's groups that do not read are kept in `backups/unread`
as the library is opened, and the deck is saved and synced as any other; where the file cannot be written nothing is saved over them, that is
said, and New deck, an import or another deck leaves the edit on the builder.

**Under way, 24 December.** Reviewer C has this branch to `4877688d` in `review/c`; `b0b8dc42` after it mends clippy. Merge `review/c`
back once the lead has it. The switch trial's third run, 51508194202 on `f1078965`, passed on Windows, Linux,
Android and the Apple silicon Mac, from Kotlin 1.3.2 to the Rust app and back, with made-up files as they were. The Intel Mac passed in the first run
and had not ended in the third when this was written. In those runs the operator's unattended update was put back
after 120 seconds, since the app called itself 0.0.0. It now has the version it is packaged as (`NEUE_VERSION` when `neue-app` is built), and on
Linux here it said `1.90.0` in `operator/alive.json` a second after it opened, its server open. The trial now runs that update twice, the operator
off (put back) and on (kept), and since critic A's reading the second also waits for the server, as an update asked for through the operator does. The quit file that holds Keep Neue running
off is written in `rust-work/r68a` (`7f987c71`, not read yet), where Keep Neue running and the operator's own update and restart come too.
`release-rust-preview.yml` could give `NEUE_VERSION` as well. On a Linux home with no `~/.local/share` the preview refuses its own folder and
keeps nothing (`neue-profile`; the lead knows).
The trial holds a runner's clean machine and not a person's.

This branch has the lead's batch `bab2efbe`, which holds reviewer C's joining of R7.10b. That commit does not compile (Chessy's words met the
large letters' `sp`): `a98a4d67` mends it. The phone remote is joined to sync: a desk takes its phones' letters in after each, a letter or an answer
asks for one where sync goes by itself, and an open desk on the phone looks every ten seconds.

The whole Rust check without Android passes with `b0b8dc42`: format, clippy, dependencies, stores, every lane, 1,489 tests, and 13 of 13 wrong
ports of `store-rows`. What came after is being checked whole.


## Where it stands (1 January)

1. **kai's week can begin**: every run is green on 1.90.3 (`b670a5dabc`, files of run 53069356885, there until 31 January). It begins with kai's two check files, made with 1.90.3.
2. **For the lead and me**: [what each day needs and what we do when a line goes wrong](../../release/week-for-us.md). A mend is back with kai a little over four hours after its reader's yes.
3. **[The plan of the updates](../../release/updates-plan.md)**: 1.90.3 to 2.0.0, on to the joined tree, and back to 1.3.9. Walked on 1 January with a home as full as a year leaves it
   (`tools/release/there-and-back.py`): nothing lost at any turn. To be asked again of the second tree before its release.
4. **2.0.0 is best made from the week's commit and one document more**, not from the lead's line: then the week's runs stand for it. `main` does not move until it is out.
5. **Found, and mended by the lead for 1.90.3**: from 2.0.0 on the switch trial would have taken our own release for the Kotlin app.
6. **Found, and moved in the joined tree** (r62-book): two private files the old Neue would have sent to the person's own cloud. No key.
7. **1.3.9 and the joined tree, there and back**: tried here on made-up data, every store the old app has: written by 1.3.9, changed by the joined tree, read back whole by 1.3.9.
8. **Reviewer C has read all of it: yes.** For the switched joined tree (`7a9864973a`): [one patch of three commits](release-prep-installs/first-copy-on-the-switched-tree.patch), `git am`. The copy's lock, two tests
   more, and **four tests of the copy that `26fc2baa45` dropped as the pieces were joined**. `neue-store` and `neue-profile` are green there. Then `rust-soak.yml` with `first_start`.
   **Measured side by side (run 53099254766, 1 January, one machine of each, 1, 2, 4 and 8 at once in turn and back), all of the first start:**

   | | Files | One at a time, s | Two | Four | Eight |
   | --- | --- | --- | --- | --- | --- |
   | Windows, the system's disk | 6,000 | 23.2, 20.6 | 31.1, 30.4 | 39.4, 38.7 | 36.3, 35.1 |
   | | 20,000 | 60.1, 58.4 | | | 88.7, 88.4 |
   | Windows, another disk | 6,000 | 12.8, 15.5 | 19.7, 19.5 | 25.0, 25.4 | 24.9, 26.4 |
   | The Mac | 6,000 | 3.5, 3.3 | 1.6, 2.0 | 1.7, 1.5 | 1.6, 1.7 |
   | | 20,000 | 11.0, 11.3 | | | 8.7, 6.6 |

   **So Windows copies one at a time again, and the others eight** (`COPIED_AT_ONCE`). No release had eight. 1.90.3 copies one at a time everywhere and needs nothing. For the joined tree it is in the patch of row 9.
9. **Mended on this branch since, for the joined tree; 1.90.3 has all three and none loses data** (rows for `BUGS.md`, the lead's):
   - A virus scanner that holds one fresh file on Windows ended the whole first start, the way back, an update's download or a rendered video. They ask again for ten seconds (`docs/release/INSTALLERS.md`, "On the computers strangers have").
   - **Download pressed while Claude's own update runs took away the installer that update goes back with.** Had the new build then not answered, the script would have taken it out with nothing to put in its place: no app, the data whole. The
     download leaves the installers of the version that runs and of the one it fetches, and the script takes the new build out only while the kept one is there. `WinScripts.java` has a scene for it, and its `update-silent` needs the kept file now: **the
     script and the harness go together.** Neither has run on a real Windows.
   - **The first download of the new app took away the old app's own installer**, which 1.3.9 keeps in `updates/` as it goes over to 2.0.0, for the way back (rule 4 of `docs/rust/R8.md`). It stays now, the newest one, until the person
     takes it away. Who has lost it gets the same file from the last Kotlin release's page. kai's week has its own copy of it in `Neue week`, so nothing there leans on this.
   - **Every small mistake in `updates.rs` and `installers.rs`** (389, `tools/mistakes`): 286 were noticed by the tests, 23 stand in `neue-host`'s own tests. Of the 80 that got through many change nothing. Those that matter have tests now: an
     answer nobody asked for opens no dialog, a version taken back goes from the bar, a half download longer than the installer is begun anew, a folder's name with a stroke after it is taken out of a public report. No fault was under them.
   - **For the second tree, row 18**: [one patch of six](release-prep-installs/scanner-and-kept-installer-on-the-second-tree.patch), `git am` on `8a6c809e28` or later: all three mends, one file at a time on Windows, and
     `tools/release/there-and-back.py`, by which that tree is asked before its release. One clash was settled (`put_over` in `adopt.rs`, where the tree's own test hook stands). This page is not in it.
10. **Not begun, after the week**: a sentence at the start after an update that did not go on; `rust-release.yml`'s Start jobs, which begin though `version` refused.
11. **For kai alone**: where people report a problem with installing Neue. Public issues until there is an address; it holds nothing up.
12. **kai's week on three devices is held thing by thing now** (`day_five.py --weeks`, `week_ledger.py`; `DATA.md`): 140 weeks, nothing lost for good, 27,339 losses made by hand and all found. Reader: r76b.
13. **B1710, found by it and by the play of old crews; 1.90.3 and 1.3.9 have it; mended** in `74a000201f`, `c87f4f4601` and `fcbb42a235`. For a 1.90.4, if one is ever made: [one patch on `b670a5dabc`](release-prep-installs/b1710-on-the-weeks-version.patch),
    tried there (`sync::` 155, `sync_apart` 24, clippy). Beside hunt/platform's merge of sync, `Pass::each` has to call `self.tried(step)`.
    **Every way a sync stops, and what it had taken and not written down on 1.90.3** (by the code; the first line by tests that fail at each request in turn):
    - A cloud that answers 429 or 507, a wrong password, a line that goes, a file that has not come, a file another program holds: each is an error that ends the sync in one place, and there the files and decks that came are written down. A guide was not.
    - The app closed in the middle, by its window or by the phone: the sync ends in that same place, if it gets there before the process is gone.
    - Ended by force, a crash, the power, a phone that ends a sleeping app: the files of the group under way, 32 at the most, and guides.
    All of it is known now from the one line written ahead. What is left is B906: a file that a sync *joined* from two devices' edits before it stopped is not said, and a line taken out elsewhere can come back once.
14. **What goes of old crews** (B814): `tools/rewrite/old_crews.py`, 90 plays (`DATA.md`). Nothing else ever goes and nothing comes back. A wrong clock can clear a crew early. Reader: reviewer A.

15. **Three mends for the joined tree**, none of them in 1.90.3: [a series of four](release-prep-installs/against-the-weeks-version/), `git am` on `7a84e7914a` of `rust-work/r710a-sync` or later. Read: reviewer A says yes to all three, reviewer B to the form of B1827; what both found beside is in them.
    - **B1826**, what an older app empties out of `ai/run/`. The place 1.90.3 and 1.3.9 pass by is `ai/brain/this.device/`: of `ai/brain/` they send and back up two names of a deck's own folder and no more, and clear nothing. No deck's folder can have
      that name, for an id is written without a full stop. Nine files stand there now (`this_device::FILES`), and what stood in `ai/run/` is taken over at the start, before anything reads it. Five stay, which 1.90.3 knows by name.
      The old app's *Forget everything* deletes the folder, as it deletes `ai/run/`; that is what the person asked for.
      A night's report made before the list of this device's own was begun, where the list was lost, is said to be *maybe* this device's: not "cannot be read", and with no Undo.
      The law is `nothing_of_this_trees_own_stands_where_the_weeks_app_deletes` (`backup/paths.rs`), against the names that 1.90.3 deletes, written down there. Reader: reviewer A.
    - **B1827**, an amount a day that an older app spends past. The campaign's log is what an older app reads its state from, so that is where it is said: a line `paused`, with a field `ours` by which this app knows that it is for the older one and reads on.
      The older app shows it paused, with the reason, and only the person's own press takes it up. Where the amount is taken away a line `resumed` follows, marked the same. No step is taken before the line stands, and what sets a campaign going and its pause for the older app are one write (reviewer B).
    - **B1852**, why a download brought nothing. It stays said in the update's window until the next try, in critic A's words; a page in the place of the file is said as that too. With the window closed it is a note for half a minute, with *Try again*. Reader: reviewer A.
    - **The fourth is the lead's to lay or leave**: `rust-update-walk.yml` takes a commit, `from`, and builds the older one of each pair from it, on the desks and for the app itself on Android. So the update from 2.0.0's own code (`b670a5dabc`)
      to the joined tree is walked, and not only from that tree to itself. It builds everything twice: the Intel Mac has five and a half hours for it. Not run.
    - Walked with all three in: the year's folder there and back with 23 kinds of file that only the newer one writes, nothing lost at twelve turns (`docs/release/updates-plan.md`).
16. **B1787's counted thirty days, played** (`improve/a`): 83 plays, 3,665 crews, none gone before the 27th day (`DATA.md`). By the old rule 76 of 1,764 had gone up to 28 days early.
17. **The old apps' *Forget everything* leaves what they do not know**: on a computer put back to 1.3.9 or 1.90.3, `ai/questions`, `rules`, `goals`, `nights`, `better/skills` and `remembered` stay. It is the joined tree's to say, and no fault that loses anything.

## Day 1 on Windows beside what a machine walks (25 December)

- **Walked**: the 1.90 installer over Kotlin's by the Install button's own script, the decks and the copy made first, and the way back.
- **Written, first run with the lead's next push** (`switch-windows.ps1`): the program taken out of the installer with both checks, and the
  installer alone over a Neue closed by its window, opened from its icon with every deck, closed by its window.
- **Done: a stranger's first start, a deck made, saved, and there after closing and opening**, in the window on Windows, debug and release build,
  read by UI Automation and not (run 51785875330 on 3485613b9; the longest silence 0.71 s). The three red runs before it were the walk's own: it
  took winit's unseen window for the app's.
- **Walked by nobody**: "Windows protected your PC" (no runner shows it); `msiexec /a` without an administrator's rights; the row "Before this
  Neue" seen on Windows; a deck *changed* and one *deleted* over the Kotlin app's own data; Windows shut down with Neue open.
- **Day 1's steps walked on Windows**, switch trial 51829048264 (f1cfa0e10), green: both checks from the program taken out of the installer, the
  installer alone, Neue opened from its icon with every deck and closed by its window, by `taskkill`, and by an installer run over it. Nobody waits
  for winit's second window ([the table](../../release/INSTALLERS.md#who-asks-the-app-to-close-on-windows)), so that fear was none, and B996 is another.
- **The switch trial is green on all five** (51838869589 on 16035003d), the arm64 Mac and Android among them. On Android three things were not tried
  there, being the launcher's own: "Always" for a deck's file, the companion's shortcut, and the folder lent to sync.
- **Done: a change nobody saved is kept at a close (B996)**, in both apps: 85d3780da, and Kotlin's 59581905d for the release after 1.3.7, its pin cf02b46e7.
  A copy in `recovered`, named and offered by the next start; none of a deck the library has as it stands. hunt/platform is asked to read it.
- **Done: a signal closes the Kotlin app as its window does (B1127)**, for the release after 1.3.7, with B996. `LastCloseTest` ends a program of its own by
  the signal. Windows' own shutdown is not tried: by reading Java runs the same hooks there, but gives them less time.
- **Done: `docs/help/install.md`**, how a stranger gets Neue, for the app as it is (1.3.6 and 1.5.12). For who changes it:
  - **At the switch, these lines change**: the Linux row (the Rust package goes in on Ubuntu 22.04 and Debian 12 too), the sizes (61 to 82 MB, 84 on Android), Android
    without 32-bit phones, and *New versions* on a computer, by what the Rust app's Update does then ([UPDATES.md](../../release/UPDATES.md)).
  - **Read from the shipped files**: the names and sizes of the releases; the 1.3.6 `.deb` asks for `libasound2t64` and `libpng16-16t64`, so Ubuntu 24.04 or Debian 13.
  - **Seen on GitHub's emulators**: the two pictures, Android 16, cut from run 51443034319's `said-update-36-mended`. The release in them is made up.
  - **Seen by nobody of ours**: "Windows protected your PC"; what a browser says of the download; the Mac's message and Open Anyway; a double click on the `.msi`; Android's
    leave for a browser to install apps, and Play Protect. Those words are the makers' own, or left general where I found none of theirs: [Microsoft on
    SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation) and [its buttons](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/publish-first-app),
    [Microsoft on removing an app](https://support.microsoft.com/en-us/windows/uninstall-or-remove-apps-and-programs-in-windows-4b55f974-2cc6-2d2b-d092-5905080eaf98),
    [Apple](https://support.apple.com/guide/mac-help/mh40616/mac) and [Apple again](https://support.apple.com/en-us/102445), [which Mac](https://support.apple.com/en-us/116943),
    [Google](https://support.google.com/googleplay/answer/2812853), [Ubuntu](https://ubuntu.com/server/docs/tutorial/managing-software/). They were read through a search, not page by page.
    From memory or from usability's, and in no maker's page I found: the place on macOS 12 and older, Windows 10's name for the list of apps, Edge's second question, the Mac's
    **Done** and which of its last two questions comes first, Android's search for "unknown apps", Ubuntu's **Open in Terminal**. The three warnings to stop at are Apple's and Google's own words, and
    Windows' by its users' accounts. The page sends people to the repository's public issues, as the app's *Report an issue* does: **kai's to say whether there is a better place.**
  - **Not said on the page, for it is not known**: whether it runs on Windows on an ARM processor. `windows-arm.yml` asks a machine of GitHub's, for both apps. It
    has not run. It is started by hand alone, once it is on `main`. It says that a window came and stood; what the window shows is a picture somebody has to look at.
- **A crash with an unsaved deck, on an emulator (B996)**: the Kotlin APK by `tools/android/crash-keeps.sh`, the last step of `android-smoke.yml`; the Rust one by step 21 of
  the preview's walk (`neue.crash=unsaved`, a debug build's word). The APK's is green on a tablet and a phone (run 51854079475 on
  13b6acb93, Android 14); the Rust one on both too (rust-android.yml 51853846171, on
  7f52aa051): the copy named at the next start, opened whole, and the word let go of. Again on c08e5255a: Kotlin's (51860480591)
  green on both; Rust's (51860478598) green on the phone, and on the tablet one line red, the walk's own: it asked for the note of the import at
  once after the press, where the picture and the log have it a moment later. It waits for the note now.
- **Left before the Rust release**: a release trial green on all five, the first with B1071's mend (the Macs' camera test) and the first whose
  packages start on a desk; and the switch trial on an arm64 Mac and on Android, on one commit with the rest (that run lost Android to a 503 of
  GitHub's and arm64 to a cancel).
- PowerShell can be had here to read a script before Windows does: `apt-get install dotnet-sdk-8.0`, then `dotnet tool install powershell --version 7.4.6`.

## The words of the releases (25 December)

- **`rust/packaging/notes/0.4.0.md`** gone through at `a39433d82`: its Linux commands run as they stand on a made-up folder, its Windows ones are the
  switch trial's own. Taken out: Android (the preview has no APK) and "right-click" as the only way on a Mac.
- **`docs/release/draft-2.0.0.md`** is the draft of the switch's notes. The comment at its top says what to look at before it goes to `docs/releases/2.0.0.md`;
  `notes.sh` refuses it while that comment is there.
- **What is new first, installing last**: `tools/release/notes.sh` writes both. `rust-release.yml` uses it, and since 1.3.7
  `release-neue.yml` does too. One line a paragraph in every notes file: GitHub breaks a
  release's lines where the file does.

## Settings pressed by hand, and kai's boxes (26 December)

- **What the switch week asks of a person, pressed in a window** (Xvfb, made-up data, no network), in the released 1.3.6 and in 1.3.7's tree
  (fcaddb26b): Back up now, Export, Restore from a file (a deleted deck came back), a synced folder chosen, Sync now, *By itself* off, Updates with no
  network, Diagnostics' file. All drawn, all work. **Two dialogs were empty**, Restore's list and the lab's Compare, the only two of the app that stood in
  what scrolls (B1188). Mended by improve-a in 2797da86d: read, built and pressed here at a desk's size and a phone's.
- **B1190** (with a phone paired two open devices on Drive wake each other without end; r710a-sync has it) and **B1191** (a folder that does not open says
  nothing) are rows in BUGS.md, open in both apps.
- **kai's boxes**: `rust-week-boxes.yml` runs the PowerShell of `docs/release/kais-week.md` as it stands there, by a person with a space and an accent in
  their name and no administrator's rights (`week-boxes.ps1`, `as-somebody.ps1 -Plain`). By hand, and at a change of the page. Two runs
  ended before the first box, by the workflow's own faults. **The third (51875213624, trial 51803459557, Windows 2022 and 2025 alike) ran them all**: every line
  the page says is so, but for box 13. `neue-check.txt` was empty, since that trial's program says anything short of a plain pass where no file catches it.
  8f3f592b41 mended that, by reading, after the trial was built: **the boxes are to be run once more on the next release trial**, its number put in the
  workflow. Seen there for the first time: `msiexec /a` by somebody who is no administrator asks for nothing, and box 16 takes away what it laid. With Neue open
  box 10 ends too, and FAILED is 0: the table does not say that Neue was open.
- **Next**: the update from 1.3.6 by the app's own updater, the moment 1.3.7 is out; r713's three scripts for the switch, when it says they are whole.
- **An update under a person's own letters (B730).** Settled by reading: the mended script (`chcp 65001` before the first path) hands the installer's path to
  `start` as it hands the program's, and the program's was found in `é` and in Japanese on GitHub's Windows (51831600002). **Not seen**: a real `msiexec` with a
  real installer in such a folder, since the harness's stand-in notes a file's name and no path. `letters-walk.ps1` puts both installers in the account's own Temp
  now, by its long name, so the next run shows it. A short name such as "Zoë" is not a case of its own there: no 8.3 name is handed in either way.
- **A shortcut in letters the old code page has not**: `WScript.Shell` read its target as empty for 日本 太郎. `switch-windows.ps1` asks the shell itself then,
  and opens both apps by the icon their installer made. **Not run yet**; the runs come with the base after 1.3.7.

### Read for others (26 December, from 02:00 UTC)

- **hunt/ai's bad days of a provider** (dfb476415, 9f457af40, c6e3e1faf): not yet. An answer that broke off after thinking, and before a word, is asked for again up to twice, and what the lost ones cost is not counted; a
  provider's own number of 500 or more (1113, 1008: no money left) is read as a server's bad moment; an account out of credit at OpenAI (`insufficient_quota`) is asked three times and told as busy. Sent to hunt/ai and the lead.
- B1195: yes. The mend of the phone's remote is rel-security's 5bb47dd4c, so the patch that stood here is gone.
- `docs/help/install.md`: the Linux part has what a newcomer missed (the hidden folder, the long list of packages, how to take Neue off).
- The boxes of the week (`rust-week-boxes.yml`) take a switch trial's files or a release trial's. By default they take run 51838869589, which GitHub keeps until 26 December 20:14 UTC.
- rel-security's 4600495ca and eb9d0a2f7: yes. ba7e00f8a (`tools/release/operator-try.py`): not yet, a copied folder or a copied mark still lets it reach an app in use; nobody runs it on a computer with a Neue in use until that is mended.
- The boxes of the week are green on Windows 2022 and 2025, box 13 too (run 51878677937, by the lead).
- hunt/ai's bad days, second reading (7c8e6259f on dfb476415): yes for Kotlin. The Rust half 24f649eb7 was not read here.
- `tools/release/operator-try.py`, second reading (8f2b31d0f on `release-prep/security`): yes. The ways in are shut, tried against stand-in servers.
- **r713's scripts for the switch** (9478edf6c): not yet. After `switched.sh` Kotlin's `EveryStoreTest` is red, as the script moves the `stores.txt` it reads; and a `switched.sh` that stopped half-way passes for one that
  has run, even after `git reset --hard`, as `fixtures/SWITCHED` stays behind. What the APK's update needs is all there after `after-the-switch.sh` (no APK was built). To read again when r713 has mended both.
- improve-a's B1159 (2ce34bcad, 0f760c55c): yes to both. Beside it, older: in Rust on Windows an open Settings page can stand still while a campaign's Start waits for the system's word to stay awake; improve-a has it.
- r710a's 427eb34aa and a2557e15c (WebDAV and Drive): yes. Kotlin's store tried against wsgidav, rclone, Apache's mod_dav and SabreDAV. Some odd 207 answers are still read as an empty folder; r710a has the list and the mend. The servers are `tools/rewrite/webdav-servers.sh` now, and Rust's store passes on all four (`neue-net --test webdav_servers`, at a2557e15c too).
- r713's scripts for the switch, second reading (f0aa69309, 8a92d57c7): yes. `switched.sh` stopped by Ctrl C at 8 moments and `after-the-switch.sh` at 12: none passes for whole, and the line they give puts the tree back each time.
- improve-a's B1227 and B1228 (7e8c01cba, cd902e181, 656a923ac): yes. Beside them, older and in Kotlin alone: a Stop misses an agent that is just being started or gone on with (`CrewEngine.cancel`); improve-a has it.
- B1229 (e3ccfc8ab): yes. B1230 (4f80a5b2b, 7817f5e8f): yes, both apps tried against the four real servers.
- improve-a's B1232 and B1233 (105ea009e), with 264e0f3ff and 9bfbd05e7: yes. A Stop finds an agent that is just being started.
- improve-a's 1646488fd (a crew's run ends with an agent that never began) and the join 1672dc78c: yes.
- improve-a's LATER 36 (cb2fa39d27, 8fc172ec75, then b4561febec, b783156977): yes at the second reading. A conversation another device wrote last says nothing of a missing answer.
- **android-smoke 51950648090, the phone red on 0357a9490** ("Open did not bring the copy in"): the walk looked, the word under the offer ("Couldn't reach the card database") had its four seconds and went, the offer dropped by that word's
  height, and the tap fell where *Open* had been. A person's finger can miss it the same way, so it is the app's too: a note with an action stands lowest now, in both apps (`NotesStandStillTest`, `cuts`), and the walk presses only what
  stands where it stood a look before. Open for the lead: the offer runs out after a minute and is not made again, and on a phone nobody can reach the folder the copy is in.
- **B1286 and B1287, 26 December.** B1286: b9ef43d304 and 2d10fa927b (Kotlin), 012ff05a94 and 13207c121a (Rust); the second of each is reviewer A's reading: the note with an action
  has its room before the others' (large letters on a phone lying down), and in Rust a note keeps its number for a screen reader. B1287: d92793b62a (Kotlin), 13207c121a (Rust),
  ec2f71a696 (the walk sees an offer made again; not run yet).
  Decided: *Dismiss* stands before *Open*, on Android alone; the offer is left out where a deck of the library has its name, its cards and what lies beside them; it goes for the
  setup and the update's dialog, and comes back after. A copy the later crash's takes the place of stays in the recovered folder. The builder's *Undo* still moves as an offer comes
  or goes over a few seconds: not mended, since either order moves one of the two. A phone put away for longer than the minute sees the offer at the next start, not on its return.

**28 December.**

- **1.3.6 to 1.3.7 by the app's own updater, Linux**: the released programs, GitHub's real release, made-up data. Offered at the start, downloaded, its sum GitHub's; installed over 1.3.6, the two decks,
  the settings' keys and 101 files as before, *Before 1.3.7 from 1.3.6* in the backups.
- **The same on Windows and both Macs** is `.github/workflows/update-by-itself.yml` with `tools/release/update-by-itself.py`: by the window's own buttons and by `desk_update`. **Never run there yet**; the lead starts it,
  and again after every release. Run here on Linux, at 1440 and 1024 wide.
- **1.3.8's page in 1.3.7's update window**: the draft through `notes.sh` (15.7 KB), served to the released 1.3.7 by a stand-in GitHub here. It is offered, all of it scrolls, no comment shows. The marks of
  markdown and a link's address stand there as typed, and a link cannot be pressed. **The update to 1.3.8 is still run by 1.3.7's updater**, which has B730: the page says so near its top.
- **The switch's scripts**: the eleven points to r67b (`switch-android-keeps.sh`, `rehearse-update.sh`) and those to r713 (`switched.sh`, `true-words.sh`, `after-the-switch.sh`) are all in, read against the line.
  `try-the-switch.sh` goes through; `neue-android`'s `walks` and `wiring` were green in the tree it leaves.
- **1.3.6 to 1.3.7 on GitHub's machines** (run 52369716621): green on Windows by both roads and on Apple silicon by the buttons; the other Macs never got a machine. An installer run in silence over the open
  Kotlin app leaves it open and ends with 3010, a restart asked for; no deck lost. So the page says to close Neue first.

**29 December: 1.3.8 and 1.5.14, the published files.** All five have the size and SHA-256 GitHub names, which is what the updater reads; 1.3.8 or 1.5.14 (code 110514) stands inside each; the `.msi` has
the permanent upgrade code, the two `.dmg`s are arm64 and x86_64, the APK has the one certificate. `/releases/latest` is v1.5.14, and neue-v1.3.8 a pre-release. 1.3.7 to 1.3.8 by its own updater: green on Linux.
In 1.3.7's update window the notes begin with what to do before updating and scroll to their last line. On GitHub's machines (run 52616805121) 1.3.7 to
  1.3.8 is green on Windows and the Intel Mac by both roads and on Apple silicon by `desk_update`; Apple silicon by the buttons got no machine (green for 1.3.6 to 1.3.7). On Windows, after an installer
  run over the open app, Neue opens with no restart, and the installer run again with Neue closed ends with 0. Linux was red by the walk's own aim beside a title bar, mended since.

**30 December: the Rust app updating itself on Android** (`tools/release/update-on-android.py`; its two jobs are in `rust-update-walk.yml` since the same day, with reviewer C's four points and a sixth mistake).

- Three things of the road did not hold in the app itself. Mended, each with its test:
  - a02227a5cc: what to do once Android's page for the leave was opened stood in a note for six seconds, under that page. It stands in the update's dialog now, for as long as the dialog does.
  - 9210f0785e: a download that ended while the person was in another app was handed over then, which Android 10 and later drop without a word. It waits until the app is seen again. Java, so only
    CI and the walk have tried it.
  - ab5640700b: a download cut off half way said that api.github.com "closed the connection before it had answered".
- Tried on this computer (the stand-in, as a phone and as a tablet, with a made-up GitHub over TLS): numbers 1 to 4 and 6 hold, and each of the mistakes 1 to 4 is found, and no other number falls. Number 5 is Android's
  to say. **On an emulator it was never run**: what is Android's (its certificates, its page for the leave, its installer) is written after `rehearse-update.sh` and `day_six.py`, which were.
- The key is typed in Ai's setup, as a person does; after the update a made-up model has to be asked with it. So it is read out of the Keystore, and not only there.
- Decided: a download is not taken up again by itself once leave is given; the person presses *Download* once more, and nothing is fetched.
- Left as it is: `files/updates/` and `cache/updates/` each keep the last APK, about 35 MB, until the next update.
- **The first run on emulators** (52721160627) lost the first letter of the second field: the app's fault, B1431, 9df47c0c6c. Three things of the text input beside the page (GameTextInput, android-activity 0.6.1):
  it takes no key until it is shown, and a letter that came before went to the app, which wrote none; the glue tells of a moment's keys before its fingers, so on a slow frame a letter came before the tap
  that chose its field; and what the input method was told comes back late. A keyboard's keys go past it now, are heard in their turn by their time, and are written as the desk writes them; `AltGr` and
  accents too. What the soft keyboard sends as a key is its own as before. The Rust that only Android compiles, and the Java, were not compiled here.
- The walk types the moment it has tapped, reads each field back and stops where a letter is missing. It never types again.
- **B1431 again, 30 December, after run 52732730145** ("P Lamp" and "Pper Lamp" for "Paper Lamp"). 9df47c0c6c told an old state from the person's by half a second, and a slow phone takes longer.
  - What the library does, read in its C++ and in the `.aar`: a state that comes back has no word of which telling it was made from; both ways share one place that keeps the last state alone, so tellings and
    states are run together, and its text is copied out with no lock while the other side may write it; a telling by itself gives no state back; each telling begins the input method anew, which mostly says the
    state again, later. So neither order nor count can be had from it.
  - So `NeueActivity.tells` and `stateChanged` are a road of the app's own (`src/typing.rs`): a number for each telling, everything on the activity's thread, nothing run together, and one word at once after each
    telling of what the input then holds. No time in it. The person's change is what differs from the word before of the same telling, and is put into what stands here now.
  - `typing/tests.rs` plays both sides by seeds: 20,000 evenings with one field and as many with two, letters and Backspace on both keyboards, tellings and words as late as chance has it. The rule by the clock is
    kept there and leaves "P Lamp" and "Pper Lamp"; this one lost none, in 400,000 either.
  - Not held whole, on purpose: letters of the two keyboards in one moment may stand in either order; a word the soft keyboard corrects as the person goes to another field stays as it was. Not in the model: an
    input method that sends an old word after it was begun anew. Newer Androids are said to drop those by
    the number of the session; that was not looked up.
  - The walk on Android 16 was green before the first mend because the letters then went through the library's input alone, where one side holds the text, and the walk waited 1.5 s after each tap. Where that was
    too short the first letter was lost, and none in the middle.

## The first start with many files, faster (31 December; LATER 27 and its gap, B608, LATER 13)

**f9b64c85e2, Rust alone, not for kai's week.** The copy the first start makes, on a disk made slow (every request waits; ext4; seconds from the start to the library opened):

| Disk | Files | Before | Now |
| --- | --- | --- | --- |
| Cheap flash, eight requests at once | 1,000 | 3.9 | 0.9 |
| | 6,000 | 20.0 | 3.1 |
| | 20,000 | 65.6 | 8.5 (before the order of inodes) |
| A drive that turns, one request after another | 1,000 | 20.3 | 10.2 |
| | 6,000 | 87.1 | 44.7 |
| | 20,000 | 254.6 | 163.4 |
| The same, taking the nearest of what waits | 1,000 | 10.9 | 4.2 |
| | 6,000 | 47.4 | 21.2 |
| 80 requests a second, whatever they are | 1,000 | 36.6 | 20.7 (before the order of inodes) |
| | 6,000 | 135.8 | 120.6 |

- Eight short files are copied at once (on Windows one: 1 January, above); one of 1 MB or more is copied alone, so that a drive that turns does not go back and forth between two long ones. Two files are compared 64 KB at a time, where both were read
  whole into the memory: eight at once hold 1 MB, whatever the files are.
- On Linux and the Mac the files are read in the order of their inodes. The made-up files lay so on a new disk, so a folder used for years gains less from this than the table says.
- **A drive that answers one request after another, however near they lie, gains the wait alone** (136 to 121 s): a file is a read, and nothing short of keeping all files in one changes that. 6,000 files there are over an update's
  120 seconds as before, which is that update's own limit; the first start itself goes on to its end.
- On Linux the system is told once to write everything (`syncfs`), for half of the time at most; each file is still waited for by itself after it. Windows, the Mac and Android have no such call for the app.
- **The gap**: a copy that needs more than 45 seconds is on the list the next start looks at, as since B1062. Now the same run also waits for the rest while the app is open already, and takes the copy off the list when all of it
  is on the disk. What is left of the gap: the power cut within those moments, *and* a file of the person's changed in them. The next start then makes again all the others.
- `power-cut.sh` on its three homes (plain, hot, wal): nothing lost, stopped or left half made, the same as before.
- **Not measured: Windows and a Mac.** *The soak* (`rust-soak.yml`) with `first_start` ticked does it on this branch; the figures of before are in `rust-work-r76b.md` (Windows' system disk: 7.0, 24.6 and 57.8 s; the Mac 0.8, 3.0 and 13.9).

**B608 is mended already**, in both apps, as B547 (6d3f5c70ec, d119da34e7): the app is offered for a file by its name's ending or by one of nine kinds a deck's file comes as, never for a picture, a film or a PDF.
`wiring.rs` holds it, and on the emulator `NeueSmokeTest.aDecksFileIsOfferedTheAppAndAPictureIsNot` for Kotlin's. Left on purpose: a file of words (`text/*`) is offered too, since many an app gives a deck so. The row and line 11 of
`docs/release/what-is-left.md` can say so.

**LATER 13 is mended already too**, by another road (B562, `neue-host/src/session_end.rs`): the next start asks Windows' own log whether the session ended then, and counts no crash. A hidden window was not built, and I
advise against it: hearing Windows needs `unsafe`, which no crate here may have, or one more library that has it; what it would add is the last second and a half of typing, which Kotlin loses as well. What was missing is a real Windows saying yes.
90cd2e621c has the test for that; it runs only where asked, by a step of `rust-soak.yml`.

The lines of three workflows are laid on this branch, on the lead's word of 31 December: Windows' log and the first start in `rust-soak.yml` (one start with `first_start` ticked asks both); a later Rust installer over
one nobody opened, and back, in `rust-switch-trial.yml`; and the mouse on a Mac for `rust-update-walk.yml`.

## Two faults on the road from 1.90.n to 2.0.0, and after it (31 December; before the week)

- **Claude's update at the desk never found a version in the app itself** (8e5dbb16dd): it asked for the preview's tags, which that build may not ask for. The walks build the preview, where it is right. From 1.90.n it is refused still,
  since 1.90.n is not published and its installer cannot be fetched as the way back; it says so now and sends Claude to ask the person (421beda5e0). From 2.0.0 on it can.
- **The person's own Update only opened the installer on Windows and a Mac**, and said to close Neue (274b3f0117). It does what the Kotlin app does now, by the same scripts: the app closes by its own close, everything kept, the
  script waits for it, installs and opens the newer one. The window about it says *Install* and "It installs over this one and reopens." Where it cannot (a program that is not installed, a Mac's app run from its image, or a folder
  another user owns) the installer is opened as before; so on Linux. Android is as it was.
- Held: neue-app's `launch` tests (the very script, on each system), neue-host's `system` (it closes for the script, stays for the hand, stays where nothing starts), neue-pages' `keeping`.
- **Driven**: `update-walk.py` presses *Update* and *Install* with the mouse on Windows and the Macs, over the preview's packages (ad2d8d30b5). Here on Linux both presses landed and the download began; the rest is Windows' and the Mac's to say.

**A copy that nobody opened in the week**, read platform by platform. What an app finds at its first start is the folder alone, never which installer ran, so 2.0.0 over a 1.90.n that was never opened does what 2.0.0 does over the Kotlin
app: it copies first, and says that it is the new Neue. Over a 1.90.n that was opened it makes no second copy; where the Kotlin app was used in between, it does.

- *Windows*: one Rust installer over another was never run with the app's own, whose parts keep their ids; `-Next` in the switch trial runs it, there and back.
- *A Mac*: the bundle is put in place whole. *Linux*: the package of one name. Neither asks what was there.
- *Android*: 1.5.n, 1.90.n and 2.0.0 have the codes 1105nn, 1190nn and 120000, one key and one id, so each goes over the last, and none back.
- *Whoever is offered it*: 2.0.0 stands on both of the Kotlin app's tracks, which 1.90.n asks too. 1.90.n itself stands on none, so no app is offered it.

For later, by reviewer C: the person's own download clears every other installer out of `updates/`, the way back that Claude's update keeps among them, also while that is at work. Kotlin downloads the person's to the system's temporary
folder, so the two never meet there. It takes both at once, and then an update that has to go back.

**The download ends when it ends, minutes after the press.** Where something goes on by then that a close would cut short (the memory guard's own list, but for a sync), the update does not close Neue: its window names what goes on and
waits for *Install* again; with the window closed a note says so. Kotlin closes at once.

After the week: a sentence at the start after an update that did not go on ("The update did not go on. This is still 1.90.n.").
