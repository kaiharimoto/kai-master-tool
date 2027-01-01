# R7.8a (what moves and sounds) and R7.8e (what is drawn): Ai's face and Chessy

Branch `rust-work/r78a` for both, by the lead's word. The briefs are `docs/harness/briefs/r78a.md` and `r78e.md`.

- **R7.8a is with reviewer B**, from 77d8b8fd. Mended after it: `chessy-rig` is 0.45 MB and `chessy-room` 1.1 MB (a script of
  steps, a digest for ten of them), and three small gaps have a case and a wrong port each.
- **R7.8e, in hand:** Ai's face and its mark (`neue-pages/src/ai_face.rs`); Chessy as bent meshes, her lids, moods and marks in
  foil (`neue-pages/src/chessy/`). Kotlin's pictures of both come from the studio's two new modes, `--chessy=marks` and
  `--chessy=stills`, which are the same every time; they go to `fixtures/ui/ai/`.
- **Both are held to those pictures** (`neue-pages/tests/{ai_face,chessy}.rs`), at the first comparison. `assistant.rs` is the one
  type a page holds for whichever is the assistant, with the bar's badge and her line for places with no room for her.
- **Her copies** are `chessy/crew.rs`, over the window through `chessy/stage.rs`, the one place the shell asks. A place is a box
  named `spot:<its word>`, or what the window already calls it. The panel's host calls `Crew::act` and `Crew::done`.
- **Her room, her toys and her gifts** are `chessy/petting.rs` (what happens, one arbiter for every press, and every clock) and
  `room.rs`, `toys.rs`, `gifts.rs`, `prints.rs`, `drawer.rs`, `say.rs` (what is drawn). Opened by `stage::open_petting`, which is
  the panel's to call; `stage::Waves` has what she says as she goes back. Kotlin's sheets are drawn by `ChessySheetsTest` with
  `NEUE_CHESSY_SHEETS=<folder>`. Her sound is behind `chessy/sounds.rs`, silent until the app hands `Speakers` one.
- **The takeover** is `chessy/takeover.rs` (its clock, its layers, the question) and `takeover_ink.rs` (its colour). The window is
  recorded and glitched through `Modifier::Through`, new in the kit. Held to `TakeoverSheetsTest`'s moments over a made-up app.
  For the panel to call: `stage::{take_over, answered, asked}`. Its own words and Esc are all that is heard.
- **B164 is mended here:** a desk's field keeps its words, its caret and the keys; a finger's keeps its words, and the keyboard
  goes down and stays down. A phone's chat makes way in the settings (`panel_open`), as Kotlin has it, by the lead's word.
- **Memory** is measured in `tests/chessy_held.rs`, alone in its file: tests of one file share a process.
- **The Android SDK** was fetched here on 23 December by `studio-setup.sh`, licence and all, and used for the studio's pictures
  and the `:neue` sheets until the lead's word of 24 December. Not since; nothing more needs it.
- **Next:** the review.
- **Decided:** a picture may differ by 1 level on average and by more than 32 in half a per cent of its points, stated before the
  first comparison. A live face starts from a seed of the moment, so what is compared is still.
- **Decided:** her pictures are WebP, which the Skia built here does not read; `image-webp` (Rust alone, MIT or Apache) does.
- **For `BUGS.md`, both Kotlin's and both ported:**
  - `ChessyRig.kt:371`, `blinkSoon`: in a mood whose eyes do not blink (asleep, laughing, winking, shy, crying) the next blink
    stays in the past, so she is lively for good and steps about 59 times a second where her calm step is 8 to 15.
  - `GiftPlay.open` and `takeOut`: with three gifts held, the one returned can have gone back into the chest already.


## The notes of 2.0.0 (28 December)

`docs/releases/drafts/2.0.0.md` is the one page now, made of the two drafts, for somebody who has 1.3.8 or 1.5.14. `docs/release/draft-2.0.0.md` is
gone; what was in it and is no news after 1.3.8 (the copy of an unsaved deck, files that do not read) was left out. `notes.sh` takes the page
as it stands. **Before it goes out**:

- `1.3.LAST` becomes the last old release's number.
- "Less than half", "more than twice", "well under a second" are of [SLOW](../../release/SLOW.md) (24 December, against 1.3.5). They hold with room
  to spare, but whoever wants figures measures again first.
- "By itself" and its order go if no device below 1.3.7 can be left.
- Take out what [LATER](../LATER.md) has closed by then: 15 (a picture from a browser), and zen on a 4K screen.

## The phone (31 December)

On the lead's line of e79cc72105. The code is 8ab33809b9, 7a1d035e1a, 487675fbff and 2f7335e744; the kept answers are 426cd5600e and 3f967520ef.

1. **Large letters (LATER 30, 31, 32):** *Update* and *More…* give way before the deck's name, and the deck's row shrinks as one, never under its own size. An empty Side Deck's long hint is still cut in its second line at 320 and 360 dp, as it is at ordinary letters.
2. **LATER 33 is not worth it:** the counts would need letters at 1.13 times. A screen reader says them.
3. **LATER 48:** Settings is named once lying down. Decks is r72a-decks'. The replays and the stress results are reached by drawing the page up.
4. **LATER 52:** the pool's tabs, the search over the keyboard, the cards over the pool's lines and the siding's hint. The duel's part is on `usability/practice`.
5. **Not done of 52:** the setup's *Next* stands under what each step says, so at another height each time. It is nobody's trap, and fixing it moves every picture of the setup.
6. **B182:** the top of an event's plan has a line to its odds, on any phone. Duel in the tabs is on `usability/practice`.
7. **B1371 is mended already** (28 December, `keeping.rs`); its open row in BUGS.md is stale. At the largest letters with no installer the whole dialog scrolls.
8. **B1437 is left, by my judgement:** it wants an Android 16 device with a real keyboard to show no letter is lost. The way would be to tell the input method where the caret stands, not to start it again (`NeueActivity.java`, `typing.rs`).
9. **Held by** `neue-pages/tests/phone_room.rs`, eleven tests, at 320, 360 and 412 dp. `prep_asked` leaves the new line out of its scripts' count.
10. **hunt/pages says yes** to the four (31 December, 04:15 UTC); 56266c0c46 answers what it asked, and has its yes too. "Odds 54% and rounds" is kai's to see.

## An event's day on a phone (31 December)

Read, and driven in the drawn app at 360 × 740 and 740 × 360; no real phone. The findings went to the lead at 05:00 UTC.

1. **Done, for The day (B1486, B1487, part of LATER 76):** a round or a game taken out has an Undo, and so has a result; a round taken out of the middle is written
   again in its place; who the round is against stays while a plan is looked up. On a phone the rounds stand first once the day has come or one is written, with
   the next one above those written, and *Siding plan* and *Round clock…* under it. On the event's day Prep opens on The day.
2. **The round's time** stands beside the round ("Round 4 · 32:10") by the Duel Companion's own clock, a frame a second only while it is on show. Its end is said
   once by a note, and as the phone is looked at again where it came meanwhile. No sound: the Companion has none. No notification of Android's, by the lead's word.
3. **The list alone:** on a phone *Show the list alone…* is the first thing on Decklist, over the whole window with the name and the ID, and the screen stays on.
4. **Taps, for a round:** two, with no scrolling upright at 360 × 740 (it was two, and two screens of scrolling). The siding plan: one more. The clock begun: two.
5. **Left:** the opponent chosen is lost where the system ends the app, and there is no bye. Both want something new stored in Prep: for the day the way back is
   closed, by the lead's word.
6. **Held by** `prep.rs`, `phone_room.rs`, `neue-host/tests/{killed,companion}.rs`. Whose yes: hunt/pages, for 38db567d80 and
   4c76970d8e (31 December, 06:44 UTC). The tests it asked for, and a desk that says the end once it is looked at, are the commit after. No real phone was tried.

## Every page on every Android, and what it cut (31 December, the evening)

1. **The walk:** `versions.py` looks at all eleven pages, upright and lying, at 100 and 200 %. Run 53005370780 (6def8816b2): six of eight green, Android 8 but for
   the Kotlin app's network, and Android 16's tablet at a fault of the app, B1581. Both mended at df28ea43d8, not walked yet. 10, 12 and 14 would show nothing new.
2. **B1581, for kai's week:** with the caret in a field and no soft keyboard, a page sprang back to it as it was read on. `r78a/B1581.patch`, for the line's
   a44bde71bb; in the joined tree 53477ad18d. hunt/pages has it to read; the lead lands it.
3. **Built, a commit a thing:** B1539 and B1542 (a replay and a watched match beside their table), B1540 (Ai's conversation lying down), B1541 (*Only* and *Up*),
   B1543 (figures and presses side by side), B1544 (Prep's lines), B1545 (the World's tables), B1567 (a tablet at 200 %). Rows in `BUGS.md`.
4. **None of the eight in kai's week**, by the lead's word. What kai would see anew: `r78a/lying-down.png` and `upright.png`. The kept pictures: d5421f02e2, alone.
5. **Held by** `neue-pages/tests/phone_words.rs`, `lying_room.rs` and `follows.rs`; `Placed::cut_words` of the kit says which words end before they are said.
6. **Checked:** clippy, neue-kit, neue-host and neue-pages whole, stale and rest_law. **Whose yes:** hunt/pages, for B1581 (31 December, 18:57 UTC); and for the rest by reading (19:25 UTC); its two small notes are answered by 66297acb25, which it has not read. The pictures are kai's.
7. **The walk on the line** (run 53053445703, 37cb325914): both tablets green; the six phones fell in the walk alone, at Settings in the index lying down, which scrolls there. Mended at 13a4517ff2. B1581, GIF, HEIC and AVIF went through on all it asks them of.
8. **B1589, for kai's week** (`r78a/B1589.patch`, on c0780e5e75): what a phone saves and Skia does not read is made a PNG or a JPEG by Android's own decoder where
   a picture is pasted, dropped or chosen. r67b-apps says yes and compiled it against SDK 36 (19:49 UTC); no emulator yet. Its walk step is 08453dd558, which goes
   on after 4be3440ee8, 6def8816b2 and df28ea43d8 and wants B1589 in the APK.
9. **Left of it, for after the week:** try an upright HEIC on an emulator, for BitmapFactory may leave it on its side, as in today's app, and the JPEG made of it says
   no more how it was held (`ExifInterface` from Android 9 on; the turning is in `MainActivity.kt`, `upright`). `PictureRead.of` lets a RuntimeException of the decoder's
   through, which would close the app: it may answer the picture as it came. And B1592.

## On the joined tree (1 January 2027)

1. **Laid:** 5452d1e134 stands on 8a6c809e28; the series is `8a6c809e28..e4093c7b52`, without a clash. B1581 was in already. The seven kept pictures (d5421f02e2)
   are r710a-sync's to make: `ai_shots`, `duel_shots` and `world_shots` wait for them. Reviewer A has the laying to read.
2. **An upright photograph and B1592** (d102713ab7): on Android 9 and later `PictureRead` reads by `ImageDecoder`, which turns a picture as its file says. The one door
   for pictures, `faces::pixels`, asks the system for a HEIC or an AVIF (`read_by_the_system`, `platform::picture`, `PictureRead.kept`), so a talk's old `.heic` is
   drawn; its file stays as it is. A decoder that fails inside no longer closes the app. Seen on Android 16, a phone and a tablet (run
   53109877627): upright, and the talk's picture read. Android 9 reads both, its turning not shown yet: see 3. A desk reads neither kind, as in Kotlin's app.
3. **The walk** (c987eedd1d): run 53099309268 (Android 9 and 16, a phone) fell once on each at twice the letters lying down: the builder's name had scrolled out of the
   index above and the walk looked below alone. Mended, and tried on the stand-in at two heights where the index scrolls. Everything after that step went through, so
   every page lying down at 200 % is the one thing not seen. Two new things are asked: the size a picture was read at, one of them upright, and a talk's kept HEIC.
4. **What is left of LATER 76**, for kai: [three questions with pictures](r78a/EVENT-DAY.md): where a phone opens on the event's day, the opponent kept, a bye. Not built.
5. **Run 53109877627:** every page lying down at 200 % on all three. Android 9 alone had two falls, the walk's: its decoder gives a HEIC with its padding (64 by 64 for 64 by 48), so the two
   are of whole tiles now. Not run since.
6. **B1665** (d847bde970): who the round is against is in `prep/next-round.json`. Its event counts as over from the second day after its date, for events of two days.
7. `crash_again`'s test that fell now and then (6666ad1a64): two entries of one millisecond; seen by printing them.
8. **B1674:** what a phone loses when it ends the app, and what became of it: [the table](r78a/KILLED.md).

## One whole event day, on a phone (1 January 2027)

`neue-host/tests/event_day.rs` is a day at an event through the real host: rounds and a cut, by a finger on what is named, the app ended between any two
taps, put away, turned, its zone changed, midnight passed, rounds mended, taken out and put back. After each step the kept rounds, who is next, the
day's record and rows, the ledger and what `prep_state` tells Ai are asked and have to agree. `NEUE_DAYS` and `NEUE_DAYS_FROM` ask for more days; one
that fails is made as short as it still fails. 300 agree. `sync/tests/evening.rs` is that evening's sync with the desk, 60 days.

- **B1734** (1.90.3 and 1.3.9 too, by reading): a deck of the field typed with a keyboard's space after it, or without its capitals, was kept as a name.
- **B1735** (the second tree alone): the app ended while a round was being mended came back with that round's opponent as the next one's.
- Three planted faults fall: an exact name, the mended round kept as the next, Prep's document the newer's whole.
- **Not asked here:** no network and the battery saver (this page reaches no network), a real call over the app, one round chosen on two devices.
- **The walks:** a word is pressed where it stands on the screen, and a process begun anew is waited for until Android gives its window presses.

### A deck of one web at an event on another field (B1772, B1774, B1775)

- **Whoever comes from Prep brings the event's field along** (`Webs::side_at_event`, `Asked::web`, `sided_in`): the Siding page, its coverage, *Choose
  for the field* and its guide go by it, and Prep's own list of what is not planned (`event_coverage`, `in_use_at_event`).
- **A plan is never opened against another than was asked for** (`Webs::meets`). A saved deck the field does not hold is sided against and that is said; a
  name that is no deck here, or a deck that is gone, stands on the coverage and is said. It was the first matchup of the page, whoever that was.
  Three new lines a person reads: "… is not in …. It is sided here on its own.", "No deck here is called …. Add it as a new opponent, or choose who it
  is." and "That deck is not in the library any more."
- **B1774:** with no game logged `expected_winrate` says the page's own line, too early to say.
- **Kept answers to write:** `siding_asked`, eight scripts: each asked for a deck outside the web and was given the first one. Everything else agrees.
- Every third event day is of this kind, and a round's *Siding plan* is a step of them.
- **B1806, B1807:** a typed name that is a deck of the library is that deck, the person's own is said to be theirs, and Siding goes by the field the event
  has now (`Asked::at_event` in place of the web's id).
- **The next round's deck** is asked of the library where the page has not read it yet (`killed.rs`; Windows in run 53125478574).

## What our own checks wait for (1 January 2027)

By the log of run 53087367023. Windows spends 93 minutes in the tests, and 27 of them in `neue-pages`' own, nearly all of it waiting for the disk.

- **The sync's tests wait for no disk but on Linux** (`neue_profile::not_waiting`, asked by name in `sync/tests.rs` and held to that by
  `neue-profile/tests/settled.rs`). It is there only with the `testing` feature, which no build for anybody has. The move to this app and the way back wait
  everywhere. `marks_that_do_not_read…` writes the same 4,317 names and takes away the same 720 files with 300 waits in place of 11,412. Whether Windows
  gains what it should is for its next run to say; here the 160 tests took 57 s with the waits and 32 s without.
- **`a_number_a_model_tells_is_not_believed`** took 49 s here and 241 on Windows, making texts and lists of a hundred thousand that it never asked. It asked
  each number once, often of a call that was refused for something else, and a cap taken off `edit_deck` went by. It asks on until a call is accepted, twelve
  times at most: 831 questions in place of 147, 113 of its 147 kinds accepted, 19 s. The same cap taken off holds the window 22 s and takes 3 GB, and falls.
- **A phone's deck that the library refuses** is copied beside it as the app goes out of sight (B1815).
- **B1759:** a hand that the person and Ai both judged is one hand in Shootout's results, in every count of them (`ShootoutLog::hands`), and "N answers, Ai's
  among them" stands beside. What the ratings are worked out from is as it was: every answer.

## An update on a phone in the middle of things (1 January 2027)

`neue-host/tests/update_in_the_middle.rs` does a moment's work in a process of its own, hands over to Android's installer as the phone does, and ends it
with `abort` from 0 to 2,000 ms after. Ten times over, opened again: a deck nobody saved, a duel half played, the event and who is next, and half a
question to Ai all stand. A backup was cut short in eight of the ten: no half of one stands under a backup's name or beside them, and the next is made.

- **Told first, as on a desk:** what the installer would cut short (Ai's answer, a swarm, a course's study, a backup, a take and the rest of `guard::WORK`) is
  said in the update's window or a note, and the installer waits for a second press (`Host::installer_waits`). It went over the app at once before.
- **Held elsewhere, not asked again here:** a conversation and a swarm ended by force (`neue-runs`, `evening_tests`), a sync cut off anywhere
  (`sync/tests`), the copy a new version makes of the library first (`neue-store`, `homes`).
- **Not asked:** the newer version itself over the older on a device; a take being recorded; a lesson open in Ai's panel.

## A phone whose disk is really full (1 January, evening)

`rust/crates/neue-android/full.py` fills the disk to its last byte with a file of its own, takes a card out of the deck, says something at
the table, puts the app down, ends it, and asks what stands when it opens again; in two of four rounds another duel is dealt over the one that
was played, and in one 150 KB are left. Its job is in `rust-android-day.yml` (input `full`, off). It is tried
here on a small disk that fills: `mount -t tmpfs -o size=80m tmpfs <folder>`, then `full.py --here <folder> <out>`, some eight minutes.

- This branch alone: with no byte free the deck's change and the duel are gone. B1815's copy needs room too.
- `hunt/pages` at `07dfae86b7`: the deck's copy is offered and opened, and the duel in play stands, also where the app opens on the full disk.
- There still red: a duel dealt over (B1810, which is on `hunt/duel`), and a disk that fills a second time in one run of the app. The room kept
  aside is made anew at a start alone, so where the app opened on a full disk there is none later either.

A lesson of Ai's that an update ends comes to no review: that is B1663, as with any other end. A take being recorded stands, or is offered as
cut off with at most its last five seconds of slides gone (`present_takes`, `a_take_is_there_when_the_app_was_ended_over_it`).

## The next match in the Duel Companion (1 January, evening)

Where a match may be over (its time is up, a player is at nothing, or its round was logged) *Next match* stands at the foot of the board: one press, with no
question. Undo brings the last match back, clock and totals, until something is done in the new one; it is kept in memory alone, as `match.json` takes no
field more. A round logged on Prep puts a match whose time is up away by itself, and no other: a round is written
down late as well, and a match in play, with its clock running, stopped or never begun, was put away by it (reviewer C). It stays, with *Next match* on it. Held by three tests in `neue-host/tests/companion.rs`; no kept picture moves. The board before and after the press:
`r78a/next-match.png`.

## A desk whose disk is really full (1 January, evening)

`neue-host/tests/full_disk.rs`, by hand, on a small disk of its own (`NEUE_SMALL_DISK`, 512 MB at the most, or it gives up and takes its file away). A process
of its own has the whole app but its window: with room it saves a deck and a duel, then the disk is filled to its last byte, both are changed, and it closes as its
X does or is ended by force; then it is opened again, with room and still full. The system's temporary files of those processes are on that disk as well.
Its job for `rust-power-cut.yml` (input `full`, off: Linux, Windows, a Mac) is `r78a/full-disk-desk-workflow.patch`. Run here, on a tmpfs and on ext4 in a file:

- **Closed by its X:** the last change of the deck is in the library and the duel is whole, by the 256 KB kept aside, and nobody is asked.
- **The same with nothing kept aside** (the app opened on a full disk, B1902): *Close without saving?* is asked. Closed all the same, the next start says what is gone.
- **Ended by force:** what was changed on the full disk is gone, as with any end by force. That the deck was not saved was said while it ran.
