# R7.8h: Ai on a phone and a tablet, on `rust-work/r67b-apps`

The brief is `docs/harness/briefs/r78h.md`. What ran Ai behind the desk's window alone runs behind both windows now.

| Piece | Where | Held by |
| --- | --- | --- |
| 1. One place for both | `neue-runs`: `talk`, `crews`, `crew_tools`, `brains`, `scores`, `seats`, `model`, `machine`, moved by themselves in one commit | Their own tests, moved with them; the laws name the new places |
| 2. The run on Android | `neue_runs::Place` says what the device is; `neue-android/src/shell.rs`, `given` | `neue-runs/src/crews_tests.rs`: a phone answers with a helper and no agents; a plan's app says where it runs |
| 3. What else asks a model | Shootout, Test scores, the lessons, Sleep and two seats of Ai's go through the same place. Sleep holds the phone awake as Kotlin's does | The desk's tests of each |
| 4. Out of sight | `neue-android/src/work.rs`, `neue_pages::ai::notice`, `DeskFollow.java` | `neue-android/tests/work.rs`; the walk's step 20c |

**Decided**

- Agents run where a plan's command-line app does (`AiDesk.canRunCli`), so `Place::runs_agents` asks that and nothing of the
  screen. The tools offered went by the screen's form before, which took them from a computer with a touch screen.
- A phone has no crews, schedules or Heavy Swarm. `delegate`, `consult` and Shootout's questions are asked by themselves there.
- The service is `DeskFollow`, which followed a paired desk already and has B537's mend: Ai's work is one more name in
  `ways::AWAKE`. That Ai answered is told on a channel of its own, before the hold is let go of.
- Ai's instructions say the device it is on (`phone`, `tablet`, `desktop`), as Kotlin's do. The Rust desk always said `desktop`.
- The walk's model is `neue-android/walk-model.py`, on the runner, reached at 10.0.2.2. `neue.ai` names its address, read in a
  debug build alone, as `neue.seed` is. No line of the workflow changes.
- The activity destroyed ends the run, and the hold with it. What was said so far is kept, and is waited for (B1300); an exam stops where it is. In Kotlin the run outlives the activity, since its state is the
  process's; here the window's state goes with `android_main`.

**Not here**: the fact-check after an answer (`rust-work/r78a`) and Ai's own seat at the table (the same). Neither is on the desk.

**Not run**: the walk, for want of an emulator, and the APK was not built. The Java compiles (below).

**The base 2f3e2c70f is merged**, with `learning.rs` moved beside the rest in `neue-runs`. Three laws of the base were mended in the
merge: the order of two reasons in `neue-host/src/guard.rs`, now Kotlin's, and two allowances nothing needs any more.

**What Kotlin's APK had and this did not** (given to this branch after R7.8h)

| What | Where | Held by |
| --- | --- | --- |
| A presentation, artwork and findings chosen | `Ask::ChooseTalk`, `ChooseArt`, `ChooseFindings`; `limits.rs` has the most each may hold | `neue-host/tests/system.rs` |
| The guide's page opened | `GuideActivity.java`, over the two files `Host::keep_guide` writes | `neue-host/tests/system.rs` |
| Android's calendar | `Ask::PickDay`, `legality::day_picked` | `neue-pages/tests/rules.rs` |
| Artwork on a network that costs | `App::unmetered`, asked by the card shown alone and by the library of originals (R7.2c), which had a question of its own | `neue-host/tests/companion.rs`, `neue-pages/tests/art_library.rs` |
| A damaged library (B519) | nothing to build: `neue-host/src/builder.rs` sets it aside and says so on both, and the first list was wrong | its own tests |

- An update of its own is `release-prep/installs`' (2dd0a7ba5), which only the switch's build does. One written here was taken out again.
  `NeueActivity.ask`'s number 27 is left for it.
- **B519's screen**: in the switch's build, an app whose folder or library cannot be opened does not open on Android: Android's own window
  says why, and closing it closes the app (`shell.rs`, `stopped`; `Loaded::unkept`). The preview opens still, and says it keeps nothing.
  On a desk the same (`main.rs`, `refused`): the library is asked with `neue_store::start::opens`, which only reads, before the folder is
  held or anything written; `unkept` is the net for what comes after. A damaged library is set aside on both, as before, and a way back
  that was asked for is let try. No built app has been seen to stop so.
- A file this device has no memory for closed the app where it was a backup; it is now said, for every file chosen.

The data folder lent to the Files app is `rust-work/r712`'s. The study's browser, the lab, the Lounge's door, the operator and the
crews are the desk's alone in Kotlin too.

**Not run**: any of it on a device or an emulator. All the Java compiles with its libraries, in a copy without the certificate
verifier's, which this machine may not fetch; the manifest and the resources pack.

**The base 7e5f5dc36 is merged, with two mends from R7.8h's reader**

- A thread that waits for the window (`Wishes::does`, a Sleep's) waited for ever once the window had closed, and a phone's hold with it.
  The queue is as much the thread's as the window's; now it closes with the window's `Crews`, and refuses what comes after. As a net,
  `Work::ends` lets go of a Sleep's hold. Held by `nobody_waits_for_a_window_that_has_closed` and `tests/work.rs`.
- The app's tools stood open on 127.0.0.1 after a plan's app was refused on a phone. They are kept only once the run has begun. Held by
  `the_tools_door_closes_with_a_run_that_is_refused`.

**The small taps under a finger** (`DeskFeel`): `neue_pages::feel` has Kotlin's table, called by the finger's own hands and by zen's,
and `NeueActivity.feel` its words for Android's. Nothing on a desk. Held by `tests/fingers.rs`, `tests/zen.rs` and two pins.

- An artwork stepped to is felt in Kotlin on the card's own chip alone (`2/9`), and Kotlin shows that chip on no card: the deck's and the
  pool's both say `artChip = false`, since kai's word in 1.0.89 ("distracting and not necessary", `DeckColumn.kt`). `CLAUDE.md` and
  `NEUE.md` still describe it. The event stays in the table with no caller, as there.
- In zen, cards let go on the open table are felt too, where Kotlin's words say only that joining a block is: they are of their own
  block still, and its size is what is asked (`CardPointer.kt`, `zen.blockOf(zenKey).size > group.size`). Ported as it is.
- How it feels is not known: no device has run it.

**What the emulators' walk on 5c349adf5 found**

- **A tablet held upright lost its take as it was begun.** The app's, not the walk's: Android stops the app and starts it again, 4 ms
  apart, as a camera opens on a screen that stands the other way, and that was taken for leaving. A take now waits half a second for
  the app to be back (`LEAVES_MS`, `present/takes.rs`), what it has written down first, and ends if it is not. So do a camera
  and a microphone open for something else. Kotlin's does not end a take there at all. The manifest now asks Android not to do it
  (`PROPERTY_CAMERA_COMPAT_ALLOW_REFRESH`, df686e3e8), which this stands behind. Whether the camera itself goes on through it is the next
  walk's to say. Held by `a_take_goes_on_through_a_stop_the_system_makes_and_takes_back`.
- **The soft keyboard stood over Ai's message box** on a phone and a tablet, and over the first setup: Kotlin's `imePadding` was not
  ported. The walk's tap on the box fell on the keyboard's V. Held by `what_is_written_to_ai_stands_over_a_soft_keyboard`.
- Step 20c reads the answer from the app's own layout lines, as `ai:answer:28`: where it stands and how many letters its first line
  has, and none of its words. Those lines are a watched debug build's alone.
- The bare figure beside Chat is Kotlin's (`ContextPanel.kt`): the tokens read, of which the made-up model says 9.
- **Open: Ai's face is not drawn** in any of the pictures of the panel, where its room stands empty (`40-ai-answered.png`). It is drawn by
  plain filled paths, and is right in the desk's pictures, so what differs is Android's GL. Not known: whether a device does the same.

**What else a stop and a start 4 ms apart meets**, read beside Kotlin's `MainActivity`:

| What | What happens |
| --- | --- |
| Speaking to Ai, and a talk's listening | ended at once; now after half a second (`Hearing.sight`), and a stop taken back ends nothing. Kotlin has no such end |
| The devices being chosen, a camera beside a show | closed and opened anew; now kept |
| Ai's answer, and its notification | goes on; the hold is the run's, not the window's |
| Ai reading aloud | goes on, as Kotlin's |
| The Companion's match | goes on by the clock on the wall; a field being typed in lets go of its keys and keeps its words |
| A guide going up, sync, a duel over the network | threads of their own; nothing of theirs hears a stop |
| The scanner | an activity of its own: its picture pauses and goes on, and the codes already read are kept |
| A video being made | goes on; only its room on the page is drawn anew |
| A drag, zen's cards in the hand | let go of, as the window loses its focus |

**Not run**: the walk since these mends.

**Android's own life** (the lead's six numbers; the walk's steps are in `neue-android/walk-life.sh`, read by `walk.sh`; none is run yet)

1. *Killed out of sight.* What was done a moment before is there again: the deck, the settings, a web's and Prep's words, the World's
   editor, the duel (`neue-host/tests/killed.rs`). Mended: a setting changed since the last input was not kept by a stop; "Ai answered"
   stayed over an app opened anew in its process's place; a backup, a picture or a talk chosen while Android made the app again came
   back as a deck. As in Kotlin the app opens on the builder and not on the page it was on, and a message half written to Ai is gone
   ([B790](../bugs/B790.md)).
2. *Memory taken back.* Nothing was let go of: the line "memory is low" was all. Now, by Coil's levels, half or all of the pictures not
   drawn go, and Skia's caches (`Faces::let_go`); and what the GPU holds goes whenever the app leaves the screen, which costs the first
   frame back their loading. The boxes cards are drawn in were a list looked through from its beginning for each card, and grew with
   every card ever scrolled past: a map now. A phone of 2 GB is the workflow's to choose, and the walk's pool has 60 cards.
3. *The window changed under it.* Every page is laid out in thirteen windows one after another, a dialog open and not, down to 220 dp each
   way, and a card in the hand as the window changes is never lost (`neue-host/tests/reshaped.rs`). The activity is made again for
   nothing Kotlin's is not (`tests/wiring.rs`). The system's dark look changes nothing in either app: the look is the person's. A keyboard or
   a mouse put in and out, and Android's own split screen, the walk cannot do; it changes the screen's size instead.
4. *Permissions and networks.* The scanner, a take and speaking each say where to allow what was refused for good; Android ends the process
   when one is taken away, so that is number 1 again. Open in both apps: Photo says nothing ([B791](../bugs/B791.md)), and pictures that
   failed with no network wait to be scrolled to ([B792](../bugs/B792.md)). A network that costs holds back the full-size pictures alone, as in
   Kotlin; one that is there and answers nothing is given up after 30 seconds a connection.
5. *No room left.* Read by hand on a disk of 6 MB filled to the last byte, everything written at once: the deck, the settings, Prep, a web,
   the World's file, a duel, a backup and a pool of 3,000 cards. Each says so (the pool leaves the old one whole, and no half-written file
   stays), nothing closes the app, and it opens on a full disk. The deck and the settings are tried again every ten seconds and were kept
   once there was room. Mended: a duel's last move that was refused was never tried again; it is as the app leaves (`Duels::keep_owed`),
   where Kotlin's writes the duel again each time.
6. *The battery.* The loop woke every second for as long as the app lived, in sight or not: once a minute now, since all that Java and the
   threads say wakes it. Mended as well: **a phone out of sight went on asking the sync's place every 10 to 180 seconds**, where Kotlin's
   stops as the window loses the keys and syncs at once as it has them again (`sync::looked_at`). The full-size pictures' download goes
   on out of sight in both. The walk's limits (one frame, 0.6 s of the processor a minute at rest, 0.2 s out of sight) are guesses until it
   has run once.

**From the walk on b44d8b3ed.** The tablet passed whole. The phone's one red was the emulator's: 418 ms between two taps where a double-tap
allows 300. `double_tap` in `walk.sh` reads the gap off the app's own log and tries again, three times at most. Ai's greeting over a
soft keyboard was squeezed as Kotlin's is, and scrolls now ([B793](../bugs/B793.md)); the studio's `course-phone` has Kotlin's cut line, so
that one paragraph of it is set aside.

**The first run of `walk-life.sh`** (51671513976, on f2d8caadc). At rest both devices drew nothing for a minute, and out of sight took no
time of the processor; the tablet kept the card added with no room left. What was red:

- *The app's.* Two taps 231 ms apart that waited behind a slow frame opened the card for the first alone: the loop looked at the clock
  before it heard what waited. It hears first now (`shell.rs`, held by `tests/wiring.rs`).
- *The walk's.* An activity made again seeded the scene once more over the deck it had saved, as the launch's order is handed on with it:
  only the first obeys. Ai's panel on a phone is put away by Back, as in Kotlin, and all that followed was done under it.
- Found on the way, by reviewer C's question of a soft keyboard: **a dialog was made as tall as the keyboard leaves and put in the middle
  of the whole window**, its actions under the keys. It stands in the middle of what is left, as `NuDialog`'s (`tests/reshaped.rs`).
- *The app's, in the pictures alone.* A tablet's window made narrow for a moment asked the screen to stand upright, was boxed in for it, and
  stayed so. The screen is asked to turn as the choice or the page changes, as in Kotlin (`turns.rs`); what is left is [B794](../bugs/B794.md).

**B790 to B794, asked for after the join of 7160e66a5.** Each page says what is mended where; the rows are in [BUGS.md](../BUGS.md).

- *Kotlin*, two commits, for critic A: B791 and B793. The studio's `fixtures/ui/ai/course-phone.png` was drawn before the second; drawn
  again, `course-phone`'s aside in `neue-pages/tests/common/decks.rs` can go.
- *B790.* `ai/run/unsent.json`, beside what else is this device's alone (`KEPT_IN_RUN`). A Kotlin app before this mend
  deletes it with the rest of `ai/run` as a plan's command-line app first starts; since 7c50eb522 Kotlin's own list names it too. "Forget
  everything" leaves what stands in the box, which is in sight and which its dialog does not name (decided here, both apps). Written as the app is left, and as words are sent or a conversation is deleted, so sent words never come back.
- *B792.* No timer of its own: `Host::asks_again` is one more time in the wake chain, there only while a card on the screen misses its
  picture and somebody will still be there. A network that returns wakes the thread only then (`handed::MISSES`).
- *B794.* Java hands on the display's size, never the window's; what it makes of the device is `turns::Size::form`. `walk-life.sh` sets
  another size with `wm size`, which is not of the panel's shape, so the walk's devices stay what they are.

**A long day on a phone** (asked for on 25 December). `neue-android/day.py`, run by `.github/workflows/rust-android-day.yml` on a push
under `claude/**` that changes either of the two, or by hand. Twenty rounds of about three and a half minutes, by a finger: the pool, the
library, the guide, a duel, Ai on `walk-model.py`, an event's name; every fourth round the scanner with the camera refused, and a turn. Each
round ends with half a message to Ai and the app put away; the system ends it there in rounds 3 and 5.

- *What it holds to.* Every card, every line said at the table, every question, every word of the event and each half-written message, read
  from the app's own files while it is out of sight. No frame in a minute at rest. The processor's time, each thread's wakes, locks,
  alarms, jobs and services over a minute out of sight, every fifth round. The memory at rest at the end against that of round 7, both of
  one process. What could not be read is a failure, never nought.
- *Guesses until it has run once*, at the top of the script: 120 MB more at the end, 120 wakes and 0.2 s of the processor in a minute away.
- *Tried here first.* `day.py --here <folder> --rounds 3` runs the same steps on `examples/stand_in.rs`: the same app over a folder of
  its own, drawn on the processor, and killed as Android kills it. It measures nothing, and has no keyboard, camera or service.
- *In the app for it.* `named.rs` is what `shell.rs` said of the page, and names the library, the guide, the duel and the lists too. The
  dice to be thrown have a name. Nobody sees either.

**Not run**: the day on an emulator, nor the workflow. The script read the last walk's own log lines right.

**The walk on bb350779e** (51705716527). The tablet passed whole. The phone's three reds:

- *The app's, twice.* A double-tap opened the card and added none: the taps came 92 ms apart, the frame between them took 440 ms, and
  the loop looked at the clock before it heard the second. What was mended for f2d8caadc heard the fingers before the frame, not after
  it. Nothing is drawn now between hearing them and the clock (`shell.rs`, held by `tests/wiring.rs`).
- *The walk's.* On a square screen Android boxes an upright phone's app in, 527 pixels by 840, where the walk wanted 840 across.

**The day's first run** (51705716633) says little: More's Rotate laid the phone down, the script then drew its finger beside the menu,
and the phone lay on its side for the hour, where most of what it presses stands elsewhere. It draws on the menu now, ends at once where
the phone does not turn, and after twelve steps that could not be done. The stand-in turns as Rotate says, so the rehearsal has this too.
Read from it all the same: at rest 0 frames in a minute, and 148 MB from round 5 to round 20. So 30 MB more is the limit, not 120.

**B5, B10, B11, B135, B136 and Android 8 to 11's Keystore**, each in Kotlin and in Rust, Kotlin's commits apart.

- *B10*: the study's browser presses less. One rule judges an address, a press's or the study's own, and prefers to refuse. A link is
  opened by its address. A chapter the contents name whose address is refused is said, to Ai and to the person. Held by
  `course-guard`, `neue-net/tests/browser.rs` and `neue-pages/tests/study.rs`.
- *B135, B136*: `world-hands` and `world_studies`. Reviewer A's yes, as for B10.
- The day's limits out of sight, `WAKES` and `TICKS` in `day.py`, are guesses still: they wait for the first whole day.

**B178, B194, B196 and B197**, in both. The base 56fc9b34a is merged.

- *B194*: a line longer than a window was searched in pieces. It is held whole now, so its words may stand anywhere on it, and its hit
  names the line's start. A word's end is no word. The piece's overlap, and `LibraryQuery.longest` with it, are gone.
- *B182 is left*: the phone's tabs, the duel's menu and Prep's Plan are not Ai's, and the tabs are kai's to choose.

**The runs on 56fc9b34a.** The preview's walk and the trial's passed whole on the tablet and the phone. The long day (51736625833) failed 148
times, by one fault of the script's: without 4d411330b it missed Rotate, and the phone lay down for the hour. With a keyboard up, Send
stands under it there, so nothing was asked of Ai; Ai's panel stayed open, and the script's way home did not see it, as the page's own
names stay listed under a panel. Presses were heard to the end (07:05:09), and then the script itself put the app away with a finger drawn
from the screen's foot. Mended in `day.py`: the way home knows Ai's panel and another app in front, and a tie of the dice is thrown again.
It says of the app only that it drew nothing in a minute at rest, and held 164 MB once warm. `WAKES` and `TICKS` wait for a day that was used.

- *Open: a grey page.* From the moment the app was opened again after Android ended it, with Landscape chosen, Android showed the whole
  screen 7 % darker, its corners round, for 26 minutes, while the app's own look at its page said white. It reads as a turn of the screen
  that Android never finished. No walk's picture has it. `walk-life.sh`, 20l, does the same and asks the screen for its paper, and keeps
  what Android's layers were if it is not as before; the day asks it after each end too. Not known: whether a real phone does it.
- *Send, lying down*: a phone's keyboard leaves no room for it, in Kotlin as here. The keyboard's own key sends here; Back shows Send.

**The long day on 64793eba6** (51769543948) ended at its second step, by the script again: More's list was still gliding after the finger
that drew it, and the press meant for Rotate met Full screen, the row below. The script waits until a row stays where it is now, asks the
app which row it pressed and says so where it is another, and keeps the app's log of a day that ends early, which that one lost.

**The preview's walk on 64793eba6** (51769543967). Neither device showed the grey page (20l): it is not seen again, and its cause is not known.
Two reds, neither the app's fault to a person:

- *The deck exported to a document*, on both: the export was written, and the app had its answer 16 ms after and told the page. B513's mend had
  changed the log's own line, which the walk waits for. The line is as it was, and `tests/wiring.rs` holds the two together.
  The walk now exports as a press does (`Ask::Keep`), and holds the page to its own words too: `note:exported:<letters>` stands in the
  layout's lines while the page says it, with none of the name.
- *More's Rotate asks for portrait*, on the phone: the walk read where More stood while the phone still lay down, and drew its finger there once
  it stood up, off the screen. It waits for the turn, reads the place as it draws, waits for the row to rest and asks which row it met.

**What only a phone does, asked for the first time**: a call, *Don't keep activities*, and the largest letters.

- *Letters.* Android's font at 2.0, its display at its largest (a phone 320 dp wide, and lying 308 high; a tablet too) and the app's own Text
  size at 1.3 over both, 2.6 in all. Every page opens. Two faults, in Kotlin as here, mended in both: a passing note's words were cut beside
  its action, on a small phone at ordinary letters too; and two of the help's headings were cut. The help's own test had been blind above
  ordinary size: it measured with the window's kit, whose letters stay ordinary. It measures at the drawn size now and fails on the old heading.
- *Left, at the very largest alone*: a page's title is cut or gone beside More (its number and the tabs still say it), the deck's name and
  whether it is legal leave an upright phone's bar, "Fitted" is cut on its button, and the Mapper's bar on a tablet pushes off Ai's badge.
  Android 14 makes large letters grow less than small ones, which both follow there; the looks above were without it, so with larger titles.
- *A call*, read and not tried: neither app knows of calls. One that covers the app is going out of sight: a take ends and is kept here, and
  Kotlin's goes on. One answered with the app still in front: Android silences the app's microphone, and a take goes on without sound, with
  nobody told, in both apps. Android says when it does so (`AudioRecordingConfiguration.isClientSilenced`, Android 10 on). Mended: B993, below.
- *Don't keep activities*, read and not tried: what a process keeps holds no activity, and what waits for a picker is saved as for an app
  Android ended, which the walks do. Ai's answer ends with the activity here; Kotlin's outlives it. The setting is read by Android as it
  starts, so a walk cannot turn it on by itself.

**The first whole day** (51775152998, at ac47e118f): 20 rounds in 55 minutes, put away 26 times, ended by Android twice. Nothing crashed and
nothing was lost: every card, line of the duel, question and word of the event was in its file each time. Seven reds, of two kinds:

- *The grey page is back*, after both ends (rounds 3 and 5), and stayed to the end of the day (`ends.png`). What the three have in common, and
  no white walk has, is a message half written: the keyboard was up as the app was put away. Android's warning that a second opening screen could not be
  put up is no sign of it: white walks have it too. Walk 20m and the day keep Android's layers now where it is grey. Not known: whether Kotlin's app
  does the same, or a real phone.
- *The phone was not turned* (rounds 2, 6, 10, 14, 18): the setting was written, and Android began no turn; the app had asked to follow it. The
  same passes in the walk, which says "do not turn by yourself" just before. The day does so now, and writes down Android's own words where it fails.
- *Its limits are measured now*: 2 threads woken in a minute out of sight and no processor time, so 12 and 5 hundredths are the most, for 120 and 20; 165 MB
  warm and 169 at the end, so 15 MB more, for 30.

**B993, a take whose microphone another app has**, in both. Android's word comes through the recorder's own callback; the take writes `MIC_OFF`
and `MIC_ON` among its events, which an older build passes over and keeps, so its file has no new field. `TakeNames.told` says it in the list, and a
note stands while it lasts. A take ended by going out of sight has `LEFT`. Held by the lane `take-log` and `present_takes.rs`. Kotlin's own
recording has no test of the note, and no real call has been tried: it is on R8's day 5.

**Ai's answer through Home**, the setting off: a foreground service with a wake lock carries it, in Rust as in Kotlin, and both the walk and the day
have an answer end out of sight. That was for seconds. Nothing has yet answered for five minutes there.

**The grey page is found (B999)**, by walk 51793971679, where 20m met it on the phone and on the tablet. No layer lay over the app: Android's list has only
the page's surface and the activity's own window over it, and `mInTouchMode=false`. Home, pressed as a key, takes Android out of touch mode; the view that had the
keyboard is given the keys again as the app is made anew; and Android marks it with its default focus highlight, `#1F000000` at 0.6, which makes 236 of 255. A finger
does not take it away, since the view keeps the keys. `setDefaultFocusHighlightEnabled(false)`. Seen white, #ffffff, on the phone and the tablet by walk 51802043270 on 580e8a95d, which held on both from end to end.

**Ten rounds of the day** (51793233106, at fa1befa09) ended early by two faults of the script's. Its finger on the lying phone began in the strip at the
foot of the screen that is Android's own, which put the app away in the middle of a turn, and the phone stayed on its side with a keyboard over most of the page; it begins
in the middle of a card now. And Chessy's takeover, which comes once after Ai's fifth answer, stood over what was to be pressed; it is skipped now. Saying "do not turn by
yourself" just before the turn did help: the phone was laid down both times. `am kill` right after Home may find the app not yet out of sight, so it is asked three times.

**Where it stands, 25 December.** The lead was told that the long day (ten rounds) may start on 580e8a95d; read its answer step of five minutes, its
turns, and the paper after each step. r712 has B1060, B1061 and B1067; its Rust has one line to mend, in the shell's `follow_field`.

**Walk 20n: a card's name asked for over the keyboard (B1060).** On a phone, with Android's letters at 2.0, lying down, typed in, and then upright: the
field and the way back are whole over the keyboard. The duel and the effect that asks are made up and put in the app's folder (`walk-question`, held by
`tests/question.rs`; `NEUE_WALK_WRITE=1` writes them again). *It goes with r712's 6837e6b3b and 5037ec58d and is red without them*, and until the Rust app no longer asks for the keyboard as such a question opens (r712 has it). Tried on the stand-in only, whose
`letters` and `keyboard` are new: with r712's the field ends at 372 and Back at 509 under a keyboard from 520; without, the field ends at 778.
No emulator has run it yet.

**The long day held whole.** Run 51814223203, ten rounds in 36 minutes on the lead's 330065ae5: nothing red. Put away and brought back 14 times, ended by
Android twice, every turn made, Android's picture never seen to turn from white (the day says so only where it does; its pictures are white), 169 MB at rest once warm and 170 MB after, no frame drawn at rest, 5 wakes in a minute
out of sight and nothing holding the phone awake. The three things that were red in 51793233106 were the script's, and are gone.

**What Android keeps of the Kotlin app when the Rust one goes over it** (the lead's five questions, 25 December; B1089 the shortcut, B1090 "Always", B1091 the channel; the lines are in [R8.md](../R8.md)'s day 5).

| | Read in the code | On the emulator |
| --- | --- | --- |
| The icon | The door `com.kaiharimoto.mastertool.MainActivity` was there already | `switch-android.sh`, passed |
| The companion's shortcut | *Mended.* It asked by Kotlin's own word, which the app did not know, and the builder opened. New ones name the launcher's door, so a Kotlin app put back over this one opens them too | `switch-android-keeps.sh`, not run |
| "Always" for a `.ydk` | *Mended.* The old door opened no file, so the choice had nothing to stand on. It opens now all that Kotlin's does, and there is one door | the same |
| Camera, microphone, notifications, the folder lent to sync | Nothing to mend: the same id and rights. "Asked once" for notifications is in Kotlin's own file. *Mended:* Ai's work had a channel of another name, so one turned off came back on | the same, the channel by a test alone |
| The recent apps, and an update under the open app | Nothing read that needs mending | the same |
| Kotlin's 1.5.13 put back | Android refuses it | the same, with the words a person reads |

**An update while a duel stands on the screen, or Ai answers** (read, not tried on an emulator). Android ends the process with no word. From the app's own Download the
installer's prompt stands over the app, which is paused and never stopped, so nothing that is written on leaving was written.

- *A duel:* each move is in `duel/current.json` 0.3 seconds after it (Kotlin), put there whole. The new app opens it. A Shortcut's question that stood open is gone, as after
  any restart; the duel is as before the card was used.
- *Ai:* what the person said is kept as it is sent, and each round as it ends. The answer that was coming is lost, in both apps. A call with no result is given one, "interrupted",
  as the conversation is next sent. Nothing says that no answer will come: the question stands alone, and is sent again by the person.
- *The library:* a journal SQLite left is taken over with it (`adopt.rs`).
- *The deck:* **a fault, mended in both.** Auto save writes 1.5 seconds after an edit. With Auto save off nothing was written, and the last edits were gone, where Home would
  have saved them. Everything is kept now before the installer is asked (`Host::before_the_installer`, `NeueUpdates.beforeInstaller`). The releases up to and with 1.5.13 have the fault: the mend is not in that tag, as was written here at first.

Red on the lead's own 67f6facd0 and mended here: `how_an_export_ended_is_the_hosts_to_say`, two
lines of which held words `asks.rs` no longer has.

**The switch on the emulator, first time** (run 51838869589, Android 14, Kotlin 1.5.12 to the Rust app 1.90.0). *Held:* the icon; the camera, the microphone and
notifications allowed still; one door for a deck's file; the old shortcut's word opens the companion; on a full phone the window says how much room it needs, the library is as it was, and with room again it opens. *Not tried*, since Android's own
"Pixel Launcher isn't responding" lay over the old app while it was set up: "Always", the shortcut put on the home screen, the folder lent to sync. *Not proved*: that the recent apps open the new
one, since nothing looked whether the home screen had come before. Nor did the old
APK's installer open. The script waits that box out now, and opens the old APK from the Files app.

**An update pressed with work half done** (reviewer A's hand test): `tools/android/rehearse-update.sh`, from `today-unsaved` and `mended-unsaved`. Auto save off, a deck
renamed, a web's note and a message to Ai written on, then the app's own Update, Download and Android's own button. From 1.5.12 it says what is gone; from this
branch's build nothing may be. Its first run is told of at the end of this note.

**The rehearsal with work unsaved, first run (51842856616).** Both jobs stopped in the script, before the update was pressed, so it says nothing
of either app yet: Ai's box was looked for by the words an empty field shows, and an empty field gives the tree no words. It is known now by being
an empty field, and every line written is looked for on the screen before the next step. What to expect of it: from 1.5.12 the deck and the message are
gone, as up to 1.5.13; from this branch's build all three are there.

**The two emulator scripts read for a "kept" that nothing looked at** (eleven points, all taken). In `switch-android-keeps.sh`: the old APK counts as
refused only when Android says so; a screen that could not be read is never the last one read again; a folder is lent when Android has the grant
of this app's *persisted*; "Always" counts only where Android asked before; the recent apps count only from the home screen, and "ended" only by
another process; on a full phone every file of the old app's is compared, its log and SQLite's scratch aside; and the report ends with how many
were not tried. In `rehearse-update.sh`: the deck is compared with its cards; the version it begins with is 1.5.12 by its tag, which must lose the
deck's new name or the walk fails; the note and the message are read before the press too; and the message is looked for in Ai's box. The readers
were tried on made-up answers; neither script has run on an emulator since.

**The rehearsal with work unsaved, read** (run 51847462019 on 510aed848, Android 14, both jobs green; Auto save off, the app's own Update, Download, and
Android's own button):

| Half done as the update was pressed | From 1.5.12, as up to 1.5.13 | From this branch's Kotlin |
| --- | --- | --- |
| The deck, renamed and not saved | The new name is gone; the cards are as they were | There, with its cards |
| A message half written to Ai | Gone | There, on the disk and in Ai's box |
| A web's note | There | There |

The deck and the message were not on the disk before the press, so what kept them is what is done before the installer is asked (B1092, B790). The note
was written by itself before it, in both, and says nothing of the update. *Not shown by this:* the Rust app's own update with work half done
(`Host::before_the_installer`), which is held by its tests alone.

**A crash with a deck unsaved, in the Kotlin app** (B996) is rel-installs' `tools/android/crash-keeps.sh`, last in `android-smoke.yml`. One of mine in
`rehearse-update.sh` (e5aef82c3) was written in the same minutes and is taken out again; what it asked beyond theirs is in theirs. This branch has
release-prep/installs joined at 7f52aa051. Git joins the two without a conflict and leaves `keepAll()` twice in `NeueHolders.kt`: one goes.

**The app on Android 8 to 16** (the lead, 25 December; every walk before it was on Android 14). `versions.py`, on day.py's own phone, eight jobs of
`rust-android-day.yml` where `versions` is ticked, never on a push: API 26, 28, 30, 33, 35 and 36, and a tablet on 28 and 36. It looks at the
surface, the page between the bars, Back by its key and by a swipe, a field over the keyboard, Settings, the duel and its dialog, lying down, the
picker, Ai out of sight with its notification, the app ended and opened, the scanner, a file handed over and a crash told; and it puts the Kotlin
app's pictures beside. Not looked at: a take's recording, sync's folder, the update through Android's installer. Tried on the stand-in, as far as that
goes, before it ran.

*Found by reading, before it ran, and mended: Back on Android 16 (B1158).* The app is built for API 36, where Android sends an app no key for Back and calls no
`onBackPressed`: it asks beforehand who takes it. Nobody had asked, so Back would have left the app with a card, a dialog or a panel open. The activity
asks now while there is something to close (`takesBack`), as Kotlin's always did. The scanner's Back closed it, and only did not say so. Android's
own lint finds this and what a call needs of a version: `gradle -p apk lintDebug` has no error left but twelve in `PhoneKeys.java`, which stand
behind a look at the version two methods up.
The key and that asking have one road since (`backPressed`), so that no press closes two things, and the walk counts what the app heard of each.

**The first run, read** (51858506650 on aa38aa20f, every picture looked at). The phones on Android 13 and 15 passed whole. Where the others got to, these
held: the surface and its GL, the page between the bars, Back by key and by swipe (Android 16 too), a field over the keyboard, the picker, the
notifications, a file handed over, a crash told, and the system's own letters. What it showed, mended since and **not seen on an emulator yet**:

| Fault | Where | Kotlin's app |
| --- | --- | --- |
| Back with the keyboard up put away the keyboard and closed the page under it: Android 16 still sends the end of that press as a key | Phone and tablet, 16 | The same by reading `MainActivity`; mended in a commit of its own, compiled, not run |
| The words of a crash stood against the edge of the screen, and the guide's page would lie under the clock | 15 and 16 (the guide by reading) | Not its fault: its own page |
| Black for up to half a second at each return to the app: the window was shown before a frame was drawn on it | Tablet on 9; phones on 11, 15 and 16; tablet on 16 | Not looked at |

The rest that failed was the walk's own: a tablet has no ⋯ for the duel, its Ai panel is not Back's to close, `am start -W` does not end on Android 8,
ten seconds were too few on 11, and 8 writes its bars another way and ends an app with `am kill` only when told whose. *The start on Android 8 does not
hang:* each time the command waited its two minutes, the app was resumed within a tenth of a second and drew on; the first start of all took 0.7 seconds.
What waits is the command, for `StartActivity` to be shown, which hands over and closes without being shown. On 9 the emulator itself died as the camera opened, so the scanner comes last now.
*Left as it is:* on 16 the three navigation buttons were white on white after the walk changed the way of navigating under the open app, and dark again once it
was started anew. *Not tried by any of it:* a take, sync's folder, the update through Android's installer.

*What the walk could call right having seen nothing* (r68a read it; eleven points, all taken): a card's colours are looked for on the screen where the
app says it stands; nothing counts as crashed, hung or left only of a phone that answers; the page has to fill what both bars leave free, and an Android
that does not say of both is "not tried"; the keyboard is held to where Android has it; a new process is a new number; and the last line names the steps that
ended before their last check. The first run was read with the looser checks, its pictures looked at by eye. *Not tried still:* a file lent by
another app (the walk's is lent by the app itself).

*After that* (B1182, B1183 and B1184 are their numbers): the spent key asks of the app's own target too, in both apps; Kotlin's three presses are
`BackWalkTest`, in every smoke run and alone on Android 16 with `android-smoke.yml`'s `android16` ticked, never run yet; and the versions walk keeps the
phone's whole log as it is said (`logcat-live.txt`). Run 51864016711 is on ed7a39665, before the closer checks.

*Back, read by reviewer A, and mended* (not seen on an emulator yet). The spent key no longer asks for a version: an end of a press whose beginning did not come here
is none of the app's, in both apps. And in the Rust app Back with nothing to close ended the activity, on every version that was walked, and with it Undo, the
place and an answer of Ai's under way; in Kotlin those live in the process. The activity goes behind now (`moveTaskToBack`; on 16 Android's own
`moveTaskToBackCallback`, which keeps the preview of home). `walk.sh` and `versions.py` fail where it is destroyed. *By critic A:* only a frame that was
put on the screen is told to Android, and the page over the first start's copy tells of its own.
The versions walk takes a card out before the last Back, and asks Undo for it after the return: only the app that went on running can give it.

**The second run, read** (51865970254 on 1166ea7fd). Whole on Android 11, 13, 15 and 16's phones. B1182, B1183, B1184 and B1186 seen mended (Android 8 is
black for a moment still, and cannot be made to wait). And three things more:
- *The app ended on Android 8 and 9 as soon as anything read the screen*, TalkBack among them. AccessKit's crate carries its Java class inside itself, and
  those versions do not load it so. The class is in the APK now, and is found from inside a call of Java's (`Rust.reads`). **Not seen since.** The walk turns a reader on, asks what it is told,
  and looks for a panic once more at its end: this one came after it had looked.
- *Kotlin's app does not have B1182*: 1.5.12 was asked, on Android 16's phone and tablet. What was changed in `MainActivity.kt` for it is taken back;
  `BackWalkTest` stays, and passed on 16 with that change in.
- The walk's own: a tablet's table has every phase to press, and no "next".

**The walks run on an emulator alone** (reviewer C). `tools/android/emulator-only.sh` is asked before anything else by `day.py`, `versions.py`, this
crate's `walk.sh`, `tools/android/walk.sh` and the two rehearsals: adb's name for the device and the device's own word, both, or nothing is done. No flag takes it
off; `tests/walks.rs` plays each against a made-up phone. And: "not tried" ends the versions walk red; whatever ends a walk, its last line is said, its
log kept and the system's settings put back; crashes are looked for in the whole log; the made-up model must be this walk's own; and a test class walked by name has to have run.
The reader of the screen is B1196. That Kotlin does not have B1182 was found by the versions walk, which asks the released app the same question: nobody
mends Kotlin for it by reading its code again.

**The app's own walk, read** (51865973904 on 1166ea7fd, Android 14, both red). The last Back kept the activity on both. What failed: a native end asked after too late,
a note not waited for, and the soft keyboard that did not come back to a card's name once it was put away (a fault of the app's): all three mended by rel-installs already
(b60bdf059, a08d0da35, be8dee19a), whose branch is joined here at bb14ccb90. On the phone the walk pressed Speak as the keyboard came up under the finger, met its emoji, and stayed
under Ai's panel for eleven more failures; and it read a layout half said. Both mended in the walk.

**The third versions run, read** (51870876053 on de4042734): the app goes on as something reads the screen, on 8 to 16 (B1196's end is mended), and **a reader that looks once
was told an empty page**, on every version. The adapter was there and was asked: on 13 and 16 the app's own log says so within the moment of the look. What it answered was
"not yet": the page was made only after it was asked for, on another thread, and a look taken once was over by then. TalkBack looks again; whether it hears nothing for a moment is not known. The page
stands ready now from when anything begins to read the screen (`reader.rs`, `STANDS`), and is the first answer. **Not seen since**: the walk's one look is what shows it.
- The walk's own: a double-tap on Android 8 to 11 was two taps too far apart (each `input` takes a third of a second to begin); and on Android 15 adb lost the phone for a moment and the
  walk went on deaf, sixteen failures of one. The log is taken up again now, and what never reached the phone is asked again.
- On Android 9 the emulator ends as its camera is opened, phone and tablet, each time. Not tried there, and red with it.

**Held to the one emulator** (reviewer C): the guard says the name it let through, and every script holds adb to it (`ANDROID_SERIAL`), so that a walk whose emulator ends goes on with
nothing else that is there; `tests/walks.rs` plays that for all fourteen. **Who listens**: the page is told to whatever reads the screen, a keeper of passwords too, but a person
listens only where a service speaks, shows braille or has the finger explore (`Rust.reading(on, speaks)`), and only that keeps zen from coming by itself. The base bc39cd54b is joined.

What telling the page costs, measured in a release build on a cloud machine, milliseconds in the middle of 120 frames, each with a change (the 95th in a hundred is within 0.05 of it):

| | Laid out and painted | Told and kept, once anything reads the screen | And taken in, where the page was asked for |
| --- | --- | --- | --- |
| A tablet, the pool scrolled | 8.1 | 0.24 | 0.07 |
| A tablet, a duel of 100, 1,000 and 4,000 entries | 3.9, 4.3 and 6.5 | 0.13, 0.13 and 0.15 | 0.04, 0.04 and 0.06 |
| A phone, the pool scrolled | 5.8 | 0.16 | 0.05 |
| A phone, a duel of 100, 1,000 and 4,000 entries | 2.6, 2.7 and 3.8 | 0.07, 0.07 and 0.09 | 0.02, 0.02 and 0.03 |

Four parts in a hundred of a frame, since only what stands on the page is told: a long log costs no more to tell. A page at rest is told nothing. *Not in it:* a real device, which
is some times slower at all of it, and the notices Android's own thread sends to the service.

**For the next switch trial**, `switch-android-keeps.sh` on the base bc39cd54b, read against the pictures of the last one (51838869589). *The recent apps*: the picture shows the old app's card and
the new app opened by it, but the check of that day would have said so without; now home has to stand first, and Android's word that the launcher does not answer is waited out before the press. *The
Files app's refusal*: the Files app never came up in that trial, and the companion was still on the screen; four ways to it are tried now, the refusal is waited for a minute, and each way it can fail is "not
tried" by its own words. Both played on a made-up phone, neither run since. *A logout* is the Mac's (B1115): `switch-mac.sh` asks it, by r68a. Android has none of its own.

**Takes on Android** (the lead, 26 December). `takes.py`, a script of its own, begun by hand with rust-android-day.yml's `takes`: Android 13 and 16 as a phone, 14 as a tablet. A presentation of
three plain colours, and three takes of about 20 seconds with the emulator's camera and microphone: one whole, one with the app put away for ten seconds in the middle, one on a phone with hardly any
room. Each video is read frame by frame against what the take wrote down: its size, length and frames, the colour of the slide at each change (a quarter of a second either way), something that is not the
slide where the camera stands, sound, and no sound where the microphone was off. Neither app has a switch for the microphone while a take runs, so the phone's own (its quick settings) is what is turned.
The app says its passing notes in a debug build's log, where a walk has to know which one stood. Read against made-up videos, right and wrong ones; **not run on an emulator yet**. `walk.sh` had
recorded and rendered a take on Android 14 before, of one blank slide: 380 frames, 12.67 seconds for a take of 12.65, its camera in its corner.

**Whether TalkBack speaks** (the lead, 26 December). `talks.py`, by hand with `talks`: Android 14 and 16 on Google's image with its own apps, which is under the licence that was accepted (`android-sdk-license`;
no other is asked). Nobody hears it there, so Android is asked which sounds began and whose they were: at Android's own settings first, which says whether the emulator has a voice at all, then at the
app's first page and the next three things. **Not run yet**, and that the image has TalkBack with a voice is not known either: without one it says so, ends red, and B1196's row then says "never heard".

**The versions run 51882550203** (`5536587ad`): six of eight green, Android 8, 9 (phone and tablet), 11, 13 and 16 (tablet), each reader handed 49 to 87 things at its first look. Two red, one line each:
- Android 15, a phone: the reader was handed nothing at its first look, and the whole page after. The road to the page was put on the view as soon as something read the screen, and the page was told after a frame,
  which that emulator drew for a second. A look in between got a page with nothing in it; the library tells such a reader that something changed, once there is a page. But one that looked *before* the road was there
  would have been told nothing at all until the page next changed. So: the page is told first, with no frame waited for, the road is put on with it, and Android is then told that what stands in the view changed.
- Android 16, a phone: the walk's. The card opened 2.6 seconds after the tap, for the frame after it took a second and a half, and the walk looked after two. It waits twelve now.

`only` with `versions` runs some of them: `26 35 36-pixel_7`.

**The talks, run 51886476354** (`23805c5d0`, before the page was made ready first): Android 14's image has no TalkBack; Android 16's has it, with a voice. At the app's first page the voice began nine times over twenty
seconds, so it is not silent; the reader had been handed nothing at its first look there too. But TalkBack's green frame, which stands on the first thing of Android's own Settings, stood on nothing of the app's. Whether
that is the same fault, mended since, is what the next run says. The three swipes after it say nothing: `input`'s go past TalkBack, straight to the app, and one opened a card. The finger is the emulator's own now, the
frame is looked for in each picture, the words are asked of TalkBack's own log, and the Kotlin app is asked the same beside it. Android 15 and 16.

**The versions again, run 51887731651** (`033b69c92`; Android 8, 15 and 16 as phones): the reader is handed 49 to 50 things at its first look on all three. 15 and 16 green whole. 8 has one red of the walk's: the Kotlin app was
ended with its keyboard up, a finger met that keyboard, and Android 8's own keyboard crashed; it is left first now. **The takes, run 51886438484**: on the two phones none was begun, for Present lies down there and the
list's Show is below the edge: it is scrolled to now.

**The talks again, run 51890127471** (`928585f76`, with a finger that reaches TalkBack). On Android 15 TalkBack does at the first page what it does at the Kotlin app's: it stands on the page, speaks, and goes on a thing at a time, to
the deck's name, "Legal in TCG" and Guide. On 16 it speaks and goes on alike, but stood on nothing until the first swipe, where it stands on the Kotlin app's page: it had taken its place on the empty view at 22.1 seconds, and the page
came 0.4 seconds later, after the first frame. The first page is told before that frame now, a second and more sooner on that emulator. *Not seen since.* What TalkBack says is not in any log and stays unheard.

**The takes on the tablet** (the same run): all three were kept and made into a video by the phone, 797, 360 and 303 pictures for 26.6, 12.0 and 10.1 seconds, which is thirty a second. Put away, the take ends as the app is left; with 419 MB
free none begins, and as the room goes one is stopped and kept, each said to the person. The walk did not listen to the takes' own lines, so it waited a quarter of an hour for each video and **looked at none of them**: it listens now.
One thing for both apps: with the phone's own switch for the microphone off, the show says "another app has the microphone", which is not so (`TakePaths.TAKEN`).

**The takes looked at** (run 51895186610, `f989989a6`). On the tablet (Android 14) all three videos are right by every frame: 24.30, 11.70 and 10.13 seconds for takes of 24.30, 11.69 and 10.12; each slide within 0.03 seconds of its moment;
the camera in its zone from the first second on; no sound at all where the microphone was off. On the phones (13 and 16) a take was recorded and kept, and none looked at: the walk took Render's place by its words, which a phone lying down has
from the page under the dialog. By its place in the dialog now. **Lips and voice** (reviewer A's seventh): a fourth take of 66 seconds, with the camera's picture and the microphone's sound made up in the app (`neue.beats`, a debug build
alone): a flash and a click at one moment every two seconds, and how far apart they are in the video in the first ten and the last ten. What the camera and microphone themselves are late by is not in it. *Not run yet.*

**The talks** (run 51895188475, `f98a81a64`'s app): the page is handed over whole at TalkBack's first look on 15 and 16 (113 things), it speaks, and each swipe goes on. Its green frame before the first swipe is there at one start and not
at the next, on the Kotlin app's page too (missing on 15 this time, there the time before): it is said now and not held.

**The first copy said aloud** (reviewer C, by the lead). The page over a first copy that takes long is painted and told to no reader. Where something reads the screen, Android says its heading and its promise once as the page is shown, and what
the start did once it is over (never what the page set out to do), if that was five seconds later or more (`waiting::aloud`, `waiting::over`; `ANNOUNCE`, `announceForAccessibility`). The count is not said. *Heard by nobody:* no walk has a copy that long.

**What stands still over 100 ms** (the lead, 26 December), read from the last long day that held (51814223203; 194 frames of 16,000). Frames in general are 71 ms apart there, and 110 for the slowest in twenty: that emulator draws on the
processor. What stands out is the *first* of its kind: the app's first frame (890 to 1,230 ms after its page was laid out), the first duel dealt (727), Ai's panel opened first (687, and 92 the second time), the first turn of the phone (659). The
app's own part is small: in a release build on a cloud machine a phone's first page is laid out in 7 to 8 ms and painted in 7 to 9, the second in 1 and 4 to 6, and Ai's in 0 and 6. So it is the graphics' part: programs made for what is
drawn for the first time, or pictures handed over; the log of that day cannot say which. A debug build now says, of each frame over 100 ms, what its time went on (`Spent`: laid out, painted, handed over, shown). Skia's store for made programs
is not reachable by `skia-safe` 0.93; whether a real phone keeps them by itself is not known here. **No mend before that is read.**

**Kotlin's packages from the mirror.** Maven Central refused the APK's build three times in nine minutes (429, run 51900558186), so the Android walks run `maven.sh` first. The first try of it failed the long day (51903581014, and the takes
beside it): the list had coroutines-android 1.8.1's description and not its jar, and a package that Gradle finds in the folder it asks for nowhere else. Six files are listed more, each held to Maven Central's own copy, and the debug APK and the one in
the old app's place are built from an empty Gradle home by them. Where the list lacks a file again, `gradle-again.sh` says which, takes the folder away and asks Maven Central.

**The takes on phones, and what a first frame costs** (run 51906512339, `eed4f02ce4`; Android 13 and 16 as phones, 14 as a tablet). Eight of nine takes were made into videos, and all eight are right by every frame: lengths within 0.03 seconds,
slides within 0.03, the camera in its zone. The ninth: Android's own encoder on 13 ended after 104 pictures ("previous call to queue exceeded timeout") while the emulator, just begun, was busy; the take was kept, and the two after it were rendered. The person is told
"could not be rendered: IllegalStateException". On 16 the emulator's microphone gives nothing but stillness. Lips and voice were not reached (the walk left the app as it looked for Present). The walk asks once more for a video, and finds its way, now.

A first frame, in milliseconds, at the first start after installing, and at the second:

| | laid out | painted | handed over | read back | shown |
| --- | --- | --- | --- | --- | --- |
| A phone, 13 | 704, 79 | 11, 10 | 527, 182 | 73, 39 | 85, 60 |
| A phone, 16 | 793, 152 | 67, 26 | 652, 421 | 45, 73 | 76, 97 |
| A tablet, 14 | 277, 55 | 7, 26 | 547, 287 | 82, 79 | 133, 63 |

The second frame has the cards' pictures: 113 to 797 handed over. In a process that has drawn before, a first frame on a new window takes 119 or less. The reading back was the walk's own, up to 861 in the second frame, and it was done where nobody
watches too: it is not any more.

**The first of each kind, from a short long day** (run 51906514330, `eed4f02ce4`, Android 14, a phone; all of it held). Of what takes over 100 ms the most is handed over, which is Skia making its programs, and nearly none the app's own: the first duel
dealt 718 ms, 637 of it handed over and 2 painted, and the next 146 with 1 handed over; Ai's panel 593 the first time (333 handed over), 311 and less after; the first turn 1,051 (384 handed over, 573 shown), 409 after. It is once in the life of a process.
Drawing each kind once out of sight at the start would move that, not save it, and make the first frame longer: not done before the switch.

**The takes, all green** (run 51910702858, `7c750445de`; Android 13 and 16 as phones, 14 as a tablet): twelve takes, twelve videos. **Lips and voice** over 66 seconds: a flash stands 22 and 30 milliseconds after its click in the first ten beats and
the last ten (13), 33 and 0 (14), 6 and 24 (16), the furthest single one 86: they do not drift. How late a real phone's own camera and microphone are is not in it. **B1245**: no error's name reaches a person in Present's takes any more, in either app. Every such error is in the log, those told in other words, an encoder passed over for the next and a video that could not be put in its place among them. **Later**: a NullPointerException, ClassCastException or IndexOutOfBoundsException has words of Java's own, and could count as having none (critic A).

**The difference since the release read as one** (129f1fce3 to 0357a9490; the Android crate, takes, sound, and the pages where they are a phone's). Found: B1300, B1287 (another's), and two test mends of the release's line that a tree laid and taken back had left
out. Read and found right: Back on 16 and before it, the keyboard under a card opened large, the page raised over the keyboard, the window waited for until it is drawn, a screen reader come and gone, a restore under way as the app is left, the library's thread as it
is left and as it closes, and a copy at a crash with a second activity.

**What is handed to the app from outside while it is at something else** (both apps, over 0357a9490). Mended: B1317 (Rust), B1318 and B1319 (both). No device has run them. Smaller, and not mended: Kotlin reads a file opened from another app on
the thread that draws, so a cloud's slow file holds the window; and Kotlin loses a photo or a chosen file without a word where Android remakes the activity under the camera or the picker. Read and found right: several files dropped together, a
second file before the first is answered, an export under a remade activity, a web's file and who asked for it, the first start, the crash screen and the recent apps with a file, a second start on the desk with one, a starting deck and an import, a
restore settling, Drive's return, and a permission granted late.

**The keyboard over the builder in the walk** (B1298). `versions.py` types a number into the filters, a group's name and a life total at the table, held upright and lying down, and holds that each is seen above the keyboard and that no card of the deck moves. Tried on the
stand-in, which has no keyboard. It needs B1298 in the base: without it those lines are red.

**The walks of 28 December** (the line at 3b874838f). *Versions* (52365141491, Android 13 and 16, a phone): the keyboard's three fields, a filter's number, a group's name and a life total, are seen above the real keyboard upright and lying down, and no
card of the deck moves. Swiped out of the recent apps as Ai answered: gone from there, its words are in the conversation and the deck is whole; on 13 the process went on without a window, on 16 it ended. That the words are on the page again was not reached:
the walk pressed before Android gave the new window its touches. It waits for them now. *The switch* (52365137947, Android 14, Kotlin 1.5.13 to 1.90.0): "Always", the shortcut on the home screen, the recent apps, the three permissions and the full phone
hold. Not tried: sync's folder, since a phone's settings stand by topics now, and the old APK from the Files app, since Android asked whether the media's keeper may install. One red that was the script's: two notes of an Android library's about compiled
code, which it counted as the old app's data. The script knows all three now, and no emulator has run it since.

**The key rehearsal of 28 December** (52367008552). Red twice, by the walk both times. *released-unsaved* expected 1.5.13 to have B1092's mend; it has not, and lost the deck's new name and the message, as 1.5.12 does. This code's own build kept all three
in the same run. The walk goes by the version it begins with now. *always* on Android 13: Android's own question of an update stood over the app as it opened, and its Update was pressed for the app's. It is taken for one left by 1.5.7, which is not proved; it is
put away first now. No emulator has run either since.

**The same walks again** (10d17e882). *The switch*, 52373142169, its Android half: green, with nothing left untried; R8's table says what of it is seen. That the new app syncs with the folder is not in it. *Android 13*, 52373148117: all of it held, Ai's words on
the page after the swipe too. *Android 16*: the launcher came to rest beside "Clear all", with the app's card half out, and the finger did not take it; the two reds after that one are its followers, since Ai went on answering and held the process. The finger goes
to the card's right half now, and a swipe that takes nothing ends the app. *Back on Android 16* (Kotlin), 52373164945: green.

**The folder lent to sync, in use after the switch** (`tools/rewrite/switch-folder.py`, called by `switch-android-keeps.sh`). A made-up PC's deck is laid in the folder before the old app is given it, and another once the new app is there. *Sync now* has to say
"Synced at", both decks have to be in the library, and a deck made on the phone, by *Duplicate*, has to be in the folder by its name and with its cards. It presses and reads by `day_six.py`. Tried on the stand-in, on no emulator yet. Day 6's own walk on a phone
(52373754405) had the old app sync with such a folder and all four decks in the new one, and stopped before the new one's *Sync now*.

**Android 16's walk once more** (52379543805, at 68e999c23). One red, at the same step: the app's card stood in the middle, the launcher took the finger three times, and the card stayed. Nothing of the app's was wrong. That a quick flick is too little on a slow
emulator is a guess. The finger is longer and slower now, the third try carries the card up in steps, and each try that takes nothing leaves a picture (`12c-after-finger-*.png`). No emulator has run it. On 16 the words were seen kept in the conversation once
(52365141491); that they are on the page again was seen on 13 alone.

**Day 6, the third run** (52380589654). *Phone*: green, nothing left untried; the new app's *Sync now* brought the deck a made-up PC laid in the folder. *Tablet*: one red, the walk's: at line 6 it pressed the last "More" on the screen, which is Ai's panel's there, and
found no Import. The topmost "More" is the builder's; `day_six.py` is r76b's. "One file could not be read … in ai", on both, is the made-up folder's `ai/feedback.jsonl`, whose one line is of a made-up kind: Kotlin passes it by too. *The switch* with the folder check
in it is 52382855461; its arm Mac got no machine from GitHub.

**The switch with the folder in use** (52382855461, Android 14): the folder syncs both ways, by the pictures and the folder itself, and R8's table says so. Its one red was the check's: the deck on the builder has "On the builder" between its name and its counts, and
the check knew no such row. It does now; no emulator has run it since. Everything else of the Android half held, nothing left untried.
