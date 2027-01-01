# Handoff: `rust-work/r76b`

Slices R7.6b, the World's scripts, desktop and programs ([the brief](../../harness/briefs/r76b.md)), and R7.6c, the programs
that were left: the apps Ai makes, the Library, Thoughts, Instruments and the Browser
([its brief](../../harness/briefs/r76c.md)). R7.6c has its own part at the end.

**1 January**: my read commits are laid on the joined tree `8a6c809e28` (row 14 of `docs/harness/SECOND-TREE.md`), for reviewer C. On top of it, **what is left of LATER 24**
([the form](painted-in-part.md), its table of windows): a Mac paints in part too, over a frame of its own, and a window nobody could see is handed a whole frame when it is back. There is no window
of Wayland's to do it for. Tried in a real X11 window made to hand out empty buffers as a Mac does. Not tried on Windows or a Mac.

**1 January, on the second tree** (`8f8cc70668`): it beside 1.90.3 ([the table](two-builds.md)). B1699 mended (`c0003f6b8a`, and reviewer C's two points in `b2bc781c54`); B1725 mended (`ed4d3ad585`), and the form for
[a study's groups](groups-in-a-study.md) for kai to see. The night of `7a5a5203c5` is run 53125505525.

**Then**: B1779 (a study's form offers the groups of the deck it names), and on top of it, for kai to see first, [a study's groups as words](groups-in-a-study.md) (LATER 94, steps 1 and 2). Every small mistake in `layout` and `motion`:
1,974 of 2,223 caught, 187 got through and 62 never reached, most of both in `duel_layout.rs`; not gone through yet.

**31 December, evening** (the second tree's row in `docs/harness/NEXT.md`, laid on the joined tree `3903b9609f`):

- **Done**: the week's build and the joined tree beside each other ([the table](two-builds.md), `tools/perf/two_builds.py`). As quick or quicker, but for a millisecond in
  turning to World and to Shootout, and no heavier. Two losses were mine, and are given back: 20 to 29 MB (`6fab101763`), and a tenth of laying a page out (`250d782dc5`).
- **LATER 45, its second half**: Duel opens before the duel left in play is read (`1f6e9e881e`); World's half was hunt/pages'. Both by `first_look.rs`.
- **For 1.90.3, on the line's tip**: B1551 and B1552, the Mac's menu bar and title bar (`79436c1a79`). Not seen on a Mac.
- **Whose yes**: `hunt/pages` to all of these, the last three by reading alone.
- **For r72a-decks' two glides**: no frame costs more than the wheel's by a tenth, and nothing is drawn at rest ([the table](two-glides.md)).
- **In hand**: nothing.
- **Next**: what is left of LATER 24, which is Windows, a Mac and Wayland's own windows, not tried.

**31 December, where it stands** (LATER 24, only what changed is painted; [the form](painted-in-part.md)):

- **Done, pushed**: points 1 to 5, a page that stands as it was laid out, painted only where it changed (the words by the pointer, a card's light, Ai's face,
  a lean); and point 6, a page laid out again, held to the one painted before it, so only what is another is painted (`97e7f45ae0`, `45325fb61b`).
- **Held to a whole picture** by `neue-pages/tests/partly.rs` (random boxes in every state of 21 pages, twins under one random hand) and `neue-kit`'s 27 cases.
  No stale point. The kit's, host's and app's tests and the picture tests are green with it; the whole workspace has not been run.
- **Measured** at 3840 by 2160, the middle move, before and now: siding 17 and 0.9 ms, the reader 15 and 2.6, a card opened large 23 and 0.7. **A hand over the
  builder's deck gains nothing** (46 and 44): its cards lean. The 0.6 ms I gave for it was wrong, its table never let the clock turn ([the table](painted-in-part.md)).
- **Whose yes**: `hunt/pages` to points 1 to 6, `Painter::made` (`0f84dacfb8`) among them. And to the foil (`5d6eb068c7`, `fdf066181e`), with a test more that it asked for.
- **A real window** (X11, under Xvfb, `tools/perf/window_parts.py`) with point 6 in it: 100 turns, none another; only Ai's face is not judged there.
- **The cards that lean**, 2 ms each: a little less foil, and no more to be had without another picture ([what was tried](painted-in-part.md)).
- **The wheel over the deck** (50 to 70 ms): looked at, and nothing in it is done twice. **A card shown full screen** by its art alone: 142 ms and 64, with `hunt/pages`' yes, as all of the branch has but the
  last tests, which are the four it asked for.
- **`partly.rs` took an hour in a debug build**, the lead's word: now ten seconds, the long plays behind `--ignored long`, and all 17 planted mistakes fall in the short part.
- **Next**: what the lead has.
- **Not tried**: a real window on Windows, a Mac or Wayland. A Mac, Android and the Lounge's page are painted whole, as before.
- `81cccee7f2` does not build one test file by itself (`present_looks`); the commit after it does. They join together.

- **Done**: all six pieces. `neue-script` runs JavaScript (QuickJS) and the desk's Python. `neue-pages/src/world` is the holder:
  files, runs, Ai's arrivals and its avatar's loop. `neue-pages/src/pages/world` is what is drawn: the desktop, its windows, the
  launcher, the taskbar, the phone, Files, the Editor, the Terminal and the boards.
- **Not here, and said so in its window**: the Effects app. The boards of cards, a field and a line are the chat's blocks and
  Ai's face is Ai's (R7.8). The place for the face is kept.
- **Python stays off**: its switch is a row of Settings › Agents, which is R7.8's. A World's Python says so.

## Decided

- A script's thread builds its own `WorldApi`, so the app is handed over as an `Arc` of plain values. `self_cell` holds the two
  together without `unsafe` of ours.
- Steps are counted by the engine's own look (every 10,000 turns of a loop or calls). Rhino counted instructions, so a script
  gets further here for the same number.
- Each call of an app has an engine of its own. Kotlin seals one scope. What an app changes is gone either way.
- Python lives in `neue-script` and not in a page: it is a process, and nothing in it draws.
- A window appearing and one fading back are not faded here, as no page of the rewrite fades yet.
- Asking Ai from the desktop says that Ai is not here yet and leaves the words in the box.
- A board that is no JSON says so in words. Kotlin shows its reader's exception.
- Renaming the file in the editor keeps what is typed in it. Kotlin reads it again from the disk and loses that.
- A save that fails stops the run after it and says so. Kotlin runs what was on the disk.
- Closing the app writes the editor's text (`Host::closing`), as leaving the editor does. A setting changed does not.

## What JavaScript reads otherwise

Rhino's own forms that this engine refuses, each said with what to write instead (`old.rs`): `for each (var x in list)`, and
the others listed there. Every answer that differs is in `neue-script/tests/scripts.rs` (`DIFFERENT`), with why. The ones a
person could meet: `sort` keeps equal ones in order, each turn of a loop has its own `let`, a `const` given another value is an
error, and look-behind and named groups are read.

## Held

- `neue-lanes/tests/world_pins.rs` pins the lines of the Kotlin files this follows, which have no lane. CI watches them
  (`rust.yml`, `app/**`).
- `fixtures/ui/world` is the studio's, drawn with `tools/rust/page_shots.py world`. Set aside, with why in
  `tests/common/decks.rs`: the clock, Ai's face, and the inside of Thoughts and the Library.
- The studio draws scenes made for this: `--world-boards=<file>` (22 more boards, odd ones), `--world-desk=apps|large|bare` and
  `--world-over=launcher|tray|new|rename|delete|switcher`. A dialog with a field has no phone picture, because the rewrite puts
  a phone's tabs away with the keys and the studio has no keyboard.
- `fixtures/world/desk.json` holds the desktop's own behaviour: `WorldDeskFixtureTest` answers lists of steps in Kotlin, and
  `tests/world_desk.rs` takes the same steps and says the same lines. It is written with `NEUE_PARITY_WRITE=1`.
- The caret after the last letter of a one-line field was moved a pixel in `neue-kit`, for every page, to where Compose has it.
- `WorldScriptsFixtureTest` writes `fixtures/world/scripts.json` with `NEUE_PARITY_WRITE=1`.

- Small mistakes were planted over every file of the slice (`tools/mistakes`' instrumenter, over `neue-pages/src/world`,
  `neue-pages/src/pages/world` and `neue-script/src`), then counted twice. The second count caught 4,169 of 5,484 in the pages
  and 554 of 762 in the scripts. The tests written after it are not in the pages' number. What is left is mostly a default that is
  written over at once, a pixel of padding, a word of a tip, a frame more or fewer, or a line only Windows runs.

- The scripts were counted a third time after `neue-script/tests/shut_in.rs`: 616 of 762. No mistake left there loosens what
  shuts a script in here, but for the four on `taskkill`, which only Windows runs (`tests/python.rs` holds them there). The
  other 142 are words of a message, a thread's name, a limit one off its edge, a random seed's arithmetic, a value written over
  at once, a line only Windows runs, or a check with a second one behind it (a slug that leads out of its folder is refused by
  the data folder too; the clock ends what a dropped flag would have).

## For the lead

- `LIBCLANG_PATH` is in `rust-android.yml` already. CI needs nothing more: `rust.yml` watches `app/**`.
- `world-layout`, an older lane, differs at "a web 4" under `tools/rewrite/ulp.sh`. It is mended on `review/b`.

## Kotlin's faults found, kept as they are but where it says so

- New file and Rename with a path a world refuses do nothing and say nothing (`desk/Launcher.kt`, `DeskDialogs`).
- The Terminal opened on more lines than fit shows its top, and follows nothing until it is scrolled to its end
  (`system/Opening.kt`, `FollowEnd`).
- An app's state written after the app is deleted makes its folder again, and a new app of that name begins with it
  (`AppStore.writeState`). Here it is refused.
- Rename loses what was typed and not saved (`Worlds.kt`, `rename`). Here it is kept.
- "Needs Python allowed" beside Ai goes as soon as Ai arrives where the refused run was (`AvatarStatus.resolve`).
- The Terminal stops following its end once it holds its most lines, since its size stops changing (`FollowEnd`).
- A heat map with a gap in it says its scale runs from NaN to NaN, and all its squares are one colour (`WorldPaint.kt`).

## R7.6c

**Done**: all four pieces, on the desk, a tablet and a phone.

- The apps Ai makes: `world/apps.rs` is their holder (an engine each, off the frame's thread), `pages/world/app_window.rs` the
  tree as it is drawn, `app_hands.rs` what a hand does to it. A tree is untrusted: a press is looked up again in the tree as it
  stands and checked by its id.
- The Library: `world/known.rs`, `pages/world/library.rs`. `lazy.rs` lays out only the rows near the view, for it, the
  Terminal, Thoughts and a file's page.
- Instruments: `studies.rs`. A study runs off the frame's thread, and Stop gives it up at once.
- Thoughts: `thoughts.rs` draws what `world/talk.rs` holds (`Talk`).
- The Browser: `world/browser.rs`, `pages/world/{browser,pages,tabs}.rs`.

**Where Ai comes in**: `ai/in_world.rs` fills `Worlds::talk` as the panel's run works and answers `WorldAi`. With nobody to answer,
a question says Ai is not here, and its words stay in the line. Words are drawn as an answer's are
(`Sheet::blocks`, through `pages/world/words.rs`), in Thoughts, an app's Markdown, the Library's documents and a board's words.
Of what Ai wrote and what came from outside, a card's name opens the card by a press; links and code are words alone.

**Decided**

- The Browser reaches nothing outside the world, as Kotlin's does not: `world://` is all that opens, and any other address is a
  page that says so. So there is no address for `UrlGuard` to judge. `tests/world_browser.rs` tries nine that lead out.
- A file's page is read again when the file is another. Kotlin's shows the text it opened with.
- Words that are Ai's or a file's are drawn plainly on a page of kind Markdown, not left out.
- A picker's open list is let go when its value is changed from elsewhere, and a line half typed goes with a closed window.
- Edit in the Library, and the way from it to the reader, say what is not here yet.
- The studio draws scenes made for this: `--world-study=<name>`, `--world-app-code=<file>`, and `--world-page=run` or any
  address. `siding`'s form is not photographed, because its hint names a real card.

**Held**

- `neue-lanes/tests/world_program_pins.rs` pins the lines of the Kotlin these windows follow.
- **A field anywhere** (B673): a press in the field that has the keys keeps what Ctrl Z takes back, in the shell (`give_keys`),
  whatever its page does. `tests/editing.rs` works every field a page shows, and those one press away, by
  `Window::works_as_a_field`; `tests/reader.rs` does the guide's. Eleven pages and dialogs had a field and no `edits`, so no
  caret, choosing, Undo or paste in them: the pop-out, the facets, the guide's editors, reader and reviews, a question, a set's
  name, the combos and the World's names. A test reads the sources for the next one.
- A page's prints, screen, state and boards are bounded before they leave the engine (`neue-script/tests/shut_in.rs`).
- A line half typed in an app of Ai's goes with its window. It reached the app when the timing let it.
- Small mistakes were planted over every file of the slice, before the lead's batch was merged: 4,270 tried, 3,026 caught, 1,086
  through and 158 never reached. `world/apps.rs` was read one by one and the last tests of `world_apps.rs` written from it, which
  the numbers do not have. The others were not judged one by one.

**Kotlin's faults found by R7.6c, kept as they are but where it says so**

- `WorldApps.closed(slug)` is never called, so a closed app's engine stays (`apps/WorldApps.kt`).
- A line an app follows as it is typed loses letters typed before the app has answered (`apps/AppWindow.kt`, `AppInput`).
- The Library shows a document's old text after the file is another (`library/WorldLibrary.kt`, its cache is by path alone), and
  so does a file's page in the Browser (`browser/BrowserPages.kt`, `FilePage`). Here both are read again.
- Stop never reaches an instrument (`Worlds.kt:638-669`). Here it is given up at once, and its thread runs out by itself.
- The small page under a tab cannot be clicked with a mouse: it goes as the pointer leaves the tab (`browser/TabStripView.kt`,
  `TabCell`). A finger can tap it.
- A page is never held to the 1,120 dp it is meant to be at the most (`browser/BrowserPages.kt`, `PageColumn` and `HomePage`):
  `fillMaxSize` comes before `widthIn`.
- A thought read as it comes stays open once it is kept, where Thoughts says it folds (`ai/AiChat.kt`, `ReasoningView`).
- The Browser's tips say `Alt ←` and `Ctrl T` on a Mac too, where the keys are others (`browser/`). Here they are read off the
  keyboard's table.

## After the review of R7.6c

- What was pressed in an app of Ai's is answered and kept though its window is closed first, out of sight (`AppHost::leaving`).
- "Working" is drawn by the tick that wakes the window for it (`became_busy`).
- Tests for two of the reviewer's mistakes: a press on a widget that has gone, and a networked table that a script may not fork.
- The base at `bab2efbeb` did not build where Chessy's page met the letters by Android's table (`kit.sp`): mended in the merge.

## B669 to B672, mended in both apps

- **B669**: a name a world refuses is said in its dialog, which stays with what was typed. New file with
  the name of one that is there opens it, and says so (B326).
- **B670**: the Terminal opens at its last line, and goes on with it once it holds its most lines (`printed` counts those it let
  go of). Thoughts still opens at its top, with a `FollowEnd` of its own in Kotlin.
- **B671**: an empty cell is no end of a heat map's scale (`Heatmap.min`, `max`). Rust had it too: `world-boards` held NaN.
- **B672**: nothing hides "Needs Python allowed" for its eight seconds (`AvatarStatus.resolve`).
- Kotlin's tests: `FollowEndTest`, `WorldsTest`, `WorldTest`, `AvatarStatusTest`. Lanes written again: `world-boards`,
  `world-status`.

## R6.7g, the tools of Ai's that run a model

**R7.6c is `a02fbf3f1`**, and not this branch's end.

- **The seam.** `neue_core::ai::helping`: `Models` is whoever can reach a model, `Asker` the conversation as it stood, `Ending`
  the end of a helper's work. The pages reach no network, so `neue_pages::tools::helpers::Helpers` holds an `Arc<dyn Models>`
  and `neue_ai::helping::Reaching` answers it.
- **It is joined** in the desk's window (`neue-app/src/talk.rs`, `helps`), before the crews' tools, which so answer `delegate` and
  `consult` there, and is what Shootout asks (`App::models`). A phone has it when its run does.
- **The box for a video's key** (`ai/video_key.rs`, `Card`) stands under an answer whose video had none, and goes once a key works.
  A key written by a soft keyboard lost its dots' protection in the panel's fields (`hands::said`); it is a key still.
- **How a call goes.** Each helper has a thread; its own tools are asked of the window like a run's, in the name of the agent or
  the study that asked. A call withdrawn ends the helper, its request and the tool it waits for.
- **Done**: `delegate`, `consult`, `watch_video`, as they run where no crew does. `code_propose`, `code_admit`, `code_run`,
  `code_apply` (`tools/code.rs`), and the critic (`Models::critic`), who lets nothing in when there is no connection, on Codex, when
  the package is too long to read whole, when the model or its tool server fails, and when it gives no verdict of its own.
- **A package runs only as this device admitted it**, by its file's hash, and reads cards, decks and lists: no file of a world's.
- **A package taken back or out of use** leaves its numbers stale: after a review's Undo, and as each message begins. The rest of
  Kotlin's `recheckGuide`, which asks a stale number again, is still to come.
- **`code_apply` puts a classifier's reading only.** A target is refused in words until the goldfish and the Mapper are here.
- **Shootout** (`shootout/asks.rs`): the deck read before any hand, and Ai's exam on a calibration set, each a question by
  itself (`Models::question`): one tool, nothing of a conversation, over with the first answer that reads. A page asks through
  `App::models`; while it is none, the page says so as before.
- **On the desk each of Shootout's questions is a task of a crew of Shootout's own** (`neue-ai/src/judged.rs`), as in Kotlin: seen
  among the crews, one at a time, stopped by the crew's Stop.
- **The exam is blind.** With a hand goes only what was known before it was answered: earlier hands, the model as it stood before
  the set, and the rubric only if its file is older. It is refused on Codex. Another deck or target ends it, where Kotlin goes
  on; begun again, it asks what is left. The kept answers name no session, where Kotlin gives them the page's.
- **`world_app`** (`tools/world_app.rs`): every action, and `world_state` tells the live apps and what they threw. Held to 39 new
  calls of Kotlin's in `fixtures/tools/world.json`. The exporter now starts an app whose window is open, as the page does, and
  leaves out `state.json`, whose moment is the clock's.
- **The World's conversation** (`ai/in_world.rs`): what is asked on its page is the panel's run's to answer, in a conversation of
  the World's, and Thoughts and the avatar's plate say what comes. The avatar's face itself is R7.8e's.
- **Judging** (`shootout/judging.rs`): beside the person (apprentice, supervised), Ai is asked as the hand is shown, from what was
  known then; an answer that comes after theirs is still put beside it. Alone, it takes at most twelve hands of the kinds it
  earned between two of theirs, and gives a share back blind. Each answer is a trial of Ai's own kind, never the person's.
  An answer owed to a deck the page has left is let go of, where Kotlin still keeps it.
- **Pictures**: four new ones of the studio's (`ai-supervised`, `-phone`, `ai-judging`, `ai-sitting`), as they are but for Ai's
  mark (R7.8). The apprentice's question has none: Kotlin's demo writes a real card's short name in it. Its words are tested.
- **"Is it better?"** (`shootout/ablation.rs`): begun by the second press alone, refused on Codex; its answers go to a file of their own
  and make no trial. Runs that cannot be read are not written over, where Kotlin does. Another deck ends it.
- **The rubric's interview** (`ai/interview.rs`): a lesson as Learn About You is, reviewed at its end (`ai/review.rs`). It stays
  about its matchup wherever the page turns, and Undo takes back Ai's rules alone. In Kotlin the page then shows the interview's
  rubric as its own, and Undo takes a rule the person wrote meanwhile with Ai's.
- **The memory guard** waits for Ai's exam and for "Is it better?" (`neue-host/src/guard.rs`).
- It stands on the lead's `3a6c30903` with `rust-work/r710a-sync` (`a313fc357`), whose lessons' review it uses.
- **Apart from Kotlin**: a helper runs on the connection its answer began on, and the person's limits are read of that one too.
  Kotlin runs it on the one chosen now, and reads the limits of the first.

## R7.8i

**Done**: a course is studied from its window, from its address to its copy.

- **One study, two halves**: `neue-pages/src/study` does everything, and `ai/course/studies.rs` holds only what is drawn of it,
  taken from there on each tick. A press asks the engine. The panel's own monitor, its repoint and its way of putting a replay on
  the table are gone: the engine's are the only ones.
- **The crews hold it** (`ai/crews/learns.rs`): a study and an exam take the deck's claims first, and wait in Kotlin's words. With
  "Studies as swarms" on, a study is a crew's one task: its calls carry the agent, its rounds the crew's budget, and the crew's
  Stop puts the course on hold where Pause only pauses it.
- **It goes with Ai** (`study::goes_with_ai`): left going as the app closed, it goes on as it opens; Ai off stops it and shuts its
  browser. Forget everything stops every course for good.
- **The review** is Fine Tuning's own dialog, an entry at a time. While one is before the person the next waits.
- **The copy** is asked where to go, and the strip says what became of it. Kotlin says "Saved: Saved name", and "Saved: name could
  not be saved there" when it was not; here it is "Saved name" and the reason alone.
- **A phone** has the engine too, with Kotlin's words for what only the desk does, and sits exams (`neue-runs/src/apart.rs`). Its few
  lines in `neue-android` are not compiled: there is no Android SDK here.
- A list of added replays that does not read is not written over, as an added one is put in it or taken out.
- **The study's test moves its clock through a video**: Kotlin's app waits a real second each turn of one (`VideoPlay.kt`), so a
  picture falls due every fourth turn and `567df4996`'s recording holds two. The port asks the same; only the test's clock stood still.
- **Not here**: a video without captions is not heard (no voice model that listens yet), and a lesson of Fine Tuning is another
  slice's.

## Ai's face on Android

In the walk's pictures (run 51645647711) every one of its faces was blank. **Mended**: in run 51663019638 pictures 39 and 40 show it whole
on the phone and on the tablet (the lead's reading).

- **What it is**: Skia draws a curved path on GL by tessellating it. The emulator's log names the programs the app linked, and those
  of the tessellator are the only ones for a path (`resolveLevel_and_idx`, `p01`, `p23`, `curveType`, then `fillBounds`,
  `affineMatrix`). No page of the walk but Ai's draws a curve, so nothing else was missed. Why its driver draws nothing is not known.
- **It was wrong on any phone**: with one sample a pixel the tessellator does not smooth an edge. Mesa and SwiftShader's own GL ES 3.0
  both draw the face, and both draw it in steps.
- **The mend** (`gl.rs`, `TESSELLATES`): that way is off for the whole app. What Skia does instead uses the programs that cards and
  words already show with there.
- **`neue-android/tests/paths.rs`** draws the twenty faces, and the window with a foiled deck, charts and Chessy, by Mesa's GL in memory
  and without GL, and compares them. It needs `libegl1` and `libegl-mesa0`; `NEUE_GL=must` makes a machine without them fail.

## Pictures made small on the desk

- **What it was**: Kotlin's window is drawn by the graphics card, which sees at each pixel how small Chessy's bent picture is and takes
  the mipmap for it. The Rust desk draws without a card, and there Skia does not look at the triangles: it sampled her pictures whole,
  so her lines broke up and her mouth went. A scale on the shader changes nothing (tried).
- **The mend** (`chessy/pictures.rs`): each picture she wears has a smaller copy for the size she is drawn at, the two mipmaps nearest
  it mixed as a card mixes them, with Skia's own half step sharper. A new copy each eighth of a halving.
- **Held to Kotlin's own sampling drawn by GL** (`neue-android/tests/paths.rs`), eight moods at six sizes from 104 to 330: 4 to 11 pixels
  differ by more than 48. Without the mend, 3,532 at 104.
- **What it costs**: the twenty-eight pictures of one mood take 0.3 MB at 132 pixels, 4.7 MB at 600 and 18.8 MB at 1,000. The first
  frame at a size takes 5, 30 and 160 ms in a debug build, those after it make nothing.
- **How long they are kept** (`chessy/copies.rs`, after reviewer A): never let go of while a painting is under way; after it, down to
  twice the most one painting needed in the last sixty to a hundred and twenty; and all of them five seconds after she was last drawn,
  on one wake that paints nothing. Her pictures themselves stay, as Kotlin's do.
- **The studio's fixtures are rough too**, since Kotlin's studio draws without a card. `Assets::as_kotlin_asks` samples as Kotlin asks,
  for the tests alone, so they hold her shape to those pictures with their bounds as they were.
- **Every other picture was right already**: cards, the back, the viewer, zen, the Lounge and slides are put down flat with the part
  drawn named, and Skia then uses no mipmap, with a card or without. The sampling asked for is Kotlin's in each (`FilterQuality`), and a
  detailed picture at six card widths differs by 25 levels at the most, at no pixel by 48 (`paths.rs`). Read in the code: each place's quality.
- **One of ours mended**: a person's own large picture was cut to 813 pixels wide from a few of its pixels (`faces::held`), since a named
  part leaves its mipmaps out there too. It is made from all of them now.
- **Not done**: during the takeover's and the crew's short changes of size only the takeover's corner asks for copies of that size.

### What is bent or turned besides her

Each drawn by GL as Kotlin's window samples it and without a card, 1920 by 1080, with made-up art full of thin lines; a pixel differs
where a channel is more than 48 off. The comparison was a scratch test and is not kept.

- **One differed: the photograph among her gifts.** She was drawn in it for its own size, then laid about a quarter of it in the drawer and
  a third in the room. It is drawn again for how small it is laid (`prints::Photograph`): the drawer went from 82 pixels to 3, and in the
  room the 82 round it are gone.
- **The rest is the same**: the leaning deck in foil 2 pixels, zen 3, a card shown large and turned 0, dice 12, and her room outside
  the photograph 62, which are the ends of a hairline and edges of shapes. Only Chessy is drawn by triangles; dice, toys and the other
  gifts are shapes; a card is one picture put down whole. Coins are shapes too, read in the code. A gift that is a card was not drawn.
- **In the ordinary suite**: `made_small_she_is_whole` (`tests/chessy.rs`) and `she_is_whole_in_a_photograph_laid_small` (`prints.rs`).

### What a frame costs with no graphics card

**Skia was never told to use the processor's fast instructions** (`SkGraphics::Init`), so every page drew the slow way (SSE2) on a
machine that has AVX2. `Fonts::new` asks for them now. With and without, `foil_speed`, milliseconds a frame on this four-core machine,
optimised without `lto`:

| | 3840 × 2160 | 1920 × 1080 |
| --- | --- | --- |
| Deep zen, in foil | 117, now 69 | 35, now 23 |
| Deep zen, plain | 75, now 43 | 23, now 13 |
| The deck in foil under a moving pointer | 68, now 57 | 22, now 18 |

**What it moves**, each picture the comparisons draw taken with and without it (instrumentation since removed); no bound was
widened, and none was passed:

- `foil/`: chosen, deck, lit, lit-classic, shown, shown-art, shown-ink, shown-tipped and shown-turned by 4 levels of 255 at the most, at 46
  pixels by more than 2; classic, dense, outlined, phone, phone-wide and shown-phone by 1. `printed` does not move.
- `zen/`: deep-foil by the same 4; deep, dense, drags, groups, groups-ink, groups-wide, moved and phone by 1.
- `ai/`, all by 1: takeover-tall-light-34.5 and -43.8, takeover-wide-dark-43.8, takeover-wide-light-6.6, -8.7, -31.9 and -34.5, and her
  room's parts.
- `building/`, all by 1: group-chosen, group-edit, group-new, lean, lean-dark, lean-edge, sets.
- `reader/`, all by 1, thirty-one of seventy-seven: at-cards, -checklist, -choice, -claim, -engine, -formula, -ledger, -lookup, -matrix, -note,
  -table, -term; contents-lying; cover, -dark, -lying, -material, -phone; edit-cover, edit-phone; editor-home, -home-custom, -home-dark,
  -style, -tagline, -text-phone, -title; marked-phone; suggest-cover, -lying, -outline-phone.
- **No other compared picture moves**, but where words tell the time: the clock in the World's bar, seen in `effects/` to change between two
  runs of the same build. `world/` has it and other small words that changed, and `format/` one line of them; those were taken for the
  same and not run twice.
- **Android's** arm64 Skia has one set of instructions, NEON, and nothing to choose among: the call changes nothing there (read from the
  archive's symbols). **The Lounge's page** could not be measured here, neither its pictures nor its size.

How it is on a processor without AVX2 was not tried: there Skia keeps to what it did before.

**Her room** (`tests/chessy_speed.rs`), the middle frame of ninety and the one a tenth from the slowest:

| | 3840 × 2160 | 1920 × 1080 |
| --- | --- | --- |
| As it was | 500 and 641 | 143 and 172 |
| Drawn once for her and her two copies, and again only when she has moved; what is clear of her pictures left out | 130 and 290 | 34 and 105 |
| With Skia's fast instructions | 100 and 225 | 26 and 61 |
| The page under her room not painted | 41 and 106 | 11 and 38 |
| The drawer over it | 460, now 100 | 146, now 36 |
| A gift out | 532, now 113 | 167, now 42 |

- **The same pixels but for one thing**: her two copies slip by whole pixels, where they slipped by parts of one, so their outlines
  differ: under 0.5 % of her box by more than 32 levels (`drawn_once_for_her_and_her_aura…`, `chessy/mod.rs`). Leaving out what is clear
  changes no pixel (`mesh.rs`). Only where pixels are drawn in memory: a phone's GL, and the takeover, draw her three times as before.
- One picture of her is kept while her room is open, at most the window's size and a little more.
- **What is left at 4K** is the glow behind her and, while she moves, her triangles. Skia's objects may not go to another thread as this
  crate has them, so sharing the work among cores was not tried.

## A weak machine

`tests/weak_machine.rs`, two cores of a 2.1 GHz server, 1920 by 1080, Skia's plain code (its fast instructions not asked for, by a line since
taken out). 483 states of all pages from the studio's lists, foil on where they leave it off, and what a hand does most. The machine's own speed
moves a number by a fifth between runs.

| | Before | After |
| --- | --- | --- |
| A page laid out again, the middle one | 2.3 ms | 1.2 ms |
| The World's tabs, laid out again | 11.3 | 4.5 |
| The search pop-out in Material, whole | 20.6 | 7.4 |
| Goldfish hands in Material (`effects/result-line`), whole | 36.7 | 7.1 |
| The pool under a turning wheel | 19.6 | 12.7 |
| A menu in Material under a turning wheel | 51 | 41 |

What was mended, each with the same pixels:

- **Words are set once** (`neue-kit/src/set.rs`): half of every layout was setting the same words again. The last thousand at the most are kept with
  their fonts, by everything they depend on; 14 KB each, so 14 MB at the most. The busiest page has 371, the middle one 112.
- **Material's held ground** (`grounds.rs`) ran two gradients over all of a box whose inside they leave as it is. Past its edges alone now.
- **A foiled card out of sight** in a list had its foil worked out, for Skia to leave out every pixel.
- **Material's pixels** were put in order a byte at a time.

Still over 16 ms, nearly all of it foil shading or a card in perspective: its art full screen under a moving pointer 99 ms (45 with the fast
instructions; at 3840 by 2160, 402 and 175), deep zen in foil 65, a card full screen 44, a page's first frame with foil about 45 (less since, below), the
pointer over a card 20. Beside them Chessy moving in her room, 60, and Material's menu, 41, whose ground is worked out again as what stands on it moves; both a little
less since, below.

**Material's ground**, a step of it at one pixel a pixel, 1920 by 1080: 20 ms to 16.5, and its picture (8 MB) was copied twice over for Skia and
is written once. So the menu under a turning wheel went from 45 to 38 as measured that day. Along a row the pixels nearest a node are one of four
colours, worked out once for all of them. Four rows at a time was tried (15.7) and left out: not worth its code. What is left is each pixel's
place in the far screen, which is worked out from the one before it, in Kotlin's own order.
The picture is written on the window's thread, where it was copied before, so the ladder's cost no longer counts it: look there first if a slow
machine never steps down a rung (critic A).

**A page's first frame in foil**, the builder's: about 55 ms to 33, the duel's 18 to 13, and the pool scrolled at 3840 by 2160 from 31 or more to 26. Every card at
rest with one size and one frame has the same foil, and each was shaded by itself: sixty times for four different ones. Those last used are kept,
6 MB at the most, and only for a card on whole pixels, where the arithmetic is exact wherever it stands, so the bytes are the same.

**A notch over the pool lays the page out once** (`tests/notch.rs`), where it was twice. The card that comes under the still pointer is worked out from
the grid as the wheel turns it, so the page's one layout reads it already; and the caption, which is painted over the page and never laid out,
asks for no layout when it alone changed, on any page. A card raised over its neighbours may still ask for the second.

**Zen in foil is left as it is.** A card at rest keeps its foil already; in deep zen none is at rest: each leans a little more every frame, and its
light with it. Keeping its foil until the pointer or the tilt moves would hold still a light that moves, which is not the same picture.

**Chessy in her room.** Her copies' sheet is laid down three times a frame, and was laid whole, twice as wide as she is: only where she is now. A
frame where her aura alone moves went from 20 ms to 16, one where she moves from 61 to 57 (at 3840 by 2160, 200 to 185). What is left is her 28
pictures, 26 ms, bent and lit by Skia a pixel at a time.

Tried and left out: not drawing the pieces of her that others hide whole. It gives another tenth, and with Skia's fast instructions one byte in 54
pictures of her came out one level off, so the pixels are not the same.

## The slowest thing a hand does on each page

`weak_machine.rs`' `what_is_slowest_on_each_page` (`PHONE=1` for a phone's size, `PLAIN=1` with no pictures of cards), two cores of a 2.1 GHz server, in
milliseconds. 579 states at 3840 by 2160, 161 at 1080 by 2400. Before and now are the middle of a page's states: its first frame, a move of the
pointer that draws something, and a notch of the wheel over the list that takes longest. Kotlin is its studio on the same two cores
(`--perf=hand`, the same places and turns), in the states that were Rust's worst; it has no pictures there, so neither has Rust beside it. Both
draw by the processor; Kotlin's own window on a desk draws by the graphics card. The machine moves a number by a fifth, and now and then by half.

| Page | First frame | A move | A notch | Phone: a list, worst | Kotlin / Rust, a move | Phone, a list: Kotlin / Rust |
| --- | --- | --- | --- | --- | --- | --- |
| ai | 60 → 60 | 10 → 10 | 25 → 17 | 16 | 98 / 8 (boards-dark) | 55 / 8 |
| building | 69 → 66 | 21 → 18 | 46 → 44 | 10 | 159 / 17 (view) | 52 / 9 |
| decks | 59 → 58 | 13 → 9 | 44 → 44 | 0 | 119 / 7 (picture-dark) | - |
| duel | 26 → 24 | 7 → 6 | 6 → 6 | 6 | 30 / 5 (chain) | 37 / 4 |
| effects | 21 → 19 | 10 → 6 | 9 → 9 | 11 | 726 / 21 (result-line) | 28 / 6 |
| foil | 113 → 70 | 29 → 16 | 79 → 46 | 61 | 801 / 143 (shown-art) | 286 / 53 |
| format | 12 → 11 | 5 → 3 | 46 → 42 | 5 | not measured | 9 / 2 |
| frame | 54 → 53 | 10 → 7 | 44 → 46 | 0 | 98 / 7 (pinned) | - |
| mapper | 15 → 13 | 4 → 3 | 4 → 5 | 2 | 30 / 10 (shortest-material) | 10 / 2 |
| prep | 14 → 13 | 3 → 2 | 3 → 3 | 6 | 18 / 3 (ledger) | 14 / 4 |
| present | 27 → 28 | 14 → 14 | 14 → 14 | - | 97 / 13 (camera) | - |
| reader | 70 → 66 | 15 → 12 | 16 → 13 | 8 | 86 / 15 (at-lesson) | 24 / 5 |
| rules | 61 → 56 | 11 → 7 | 58 → 41 | 0 | 210 / 8 (genesys) | - |
| settings | 16 → 13 | 6 → 4 | 4 → 4 | 1 | 172 / 7 (immersive-bar) | 9 / 1 |
| setup | 65 → 55 | 12 → 10 | 37 → 33 | 0 | 124 / 8 (panel-key) | - |
| shootout | 19 → 18 | 6 → 5 | 3 → 4 | 9 | 78 / 0 (hands) | 34 / 6 |
| siding | 24 → 23 | 17 → 12 | 5 → 3 | 5 | not measured | 14 / 5 |
| takes | 35 → 31 | 27 → 20 | - | - | 156 / 14 (takes-dark) | - |
| ways | 84 → 58 | 11 → 6 | 50 → 46 | 8 | 125 / 6 (scaled) | 26 / 8 |
| world | 17 → 14 | 6 → 4 | 6 → 6 | 7 | 69 / 7 (launcher) | 9 / 7 |
| zen | 212 → 164 | 99 → 80 | 112 → 79 | 32 | 281 / 93 (coming) | 50 / 28 |

Seven of Kotlin's states did not finish at this size, the ones looked at for want of memory; their pages have another state here, or none. A 0 is a
place where nothing asked to be drawn. The art of `foil` and all of `zen` were not touched between the two runs: what moved there is the machine.

Mended, the same to the pixel:

- **A move that changes the caption alone** laid the whole page out. It is painted over the page, and asks for that alone now (`tests/notch.rs`, 18
  pages held to being laid out afresh). It is most moves over anything that can be pressed. Another builder's work did the same for the window's own
  chrome meanwhile (`tests/laid_once.rs`); theirs is kept there, and this adds the builder's cards.
- **A notch over the pool** laid it out twice.
- **Material's window** was filled with paper, and then covered whole by its picture; and the app's own window was wiped before every frame that
  paints all of it (33 MB at this size; that one is not in the table, which has no window).

What is left over 16 ms, and why it stays:

- **The wheel over the deck, 40 to 46**: sixty cards at a new size, each picture scaled and foiled once. Nothing is done twice; keeping them for the
  next frame costs nothing that could be measured.
- **Art full screen, a leaning deck, zen in foil**: the foil's shading, left as the lead said.
- **Dialogs and menus in Material**: a layer of the whole box for an edge that fades over 24 dp. A layer for the edge alone was tried: at some
  densities it came out one level off, so it is not in.
- **Painting only what changed.** A move that changes the caption, or the light on one card, paints the whole window: 7 to 20 ms of which one or two
  are needed. It is the next large thing to gain, and it reaches into how a kept face knows which part of it is seen (`faces.rs`, `Key::part`), so
  it is not begun this near the switch. For the lead to decide.

## Memory, an hour of each page

`NEUE_SOAK_WHOLE=1` in `neue-app/src/soak.rs`: every page in turn at the window's own size, a picture for every card and foil on, 20,000 frames at rest
and 20,000 with something done in each, which is what a hand does in an hour at five or six things a second. One program for all of them, so what
a page left would be seen in the next. Frame after frame and not by the clock; on made-up cards, a few score of them; on Linux.

| MB the program holds | Desk, 1600 by 900 | Phone, 1080 by 2400 |
| --- | --- | --- |
| The builder at rest | 82, and 82 at the end | 83, and 83 |
| The builder used | 94, 105 after a tenth, and 105 at the end | 90, and 95 |
| Decks to Present | 96 throughout | 94 to 102 |
| The duel used | 102 to 111, the last four tenths at 111 | 108 to 115 |
| World, Shootout, the Mapper, Settings | 111 throughout | 115 throughout |

**Nothing leaks.** At rest no page holds a megabyte more at the end than at the start. What grows is what is kept, and it stops: the cards' faces as they
came out, their foil (6 MB at the most) and the words set (14), which fill in the builder's first tenth; and a duel, by its log, until the next one
is dealt. On the phone five pages rose by 1 to 3 MB as they were used, and the pages after them by nothing; that was not traced to what holds it.
40,000 frames each without pictures (15,000 on the phone) say the same: 0 to 5 MB a page used, none at rest.

Not measured: the window itself and the system's part of it, the graphics card's memory on Android, a library of 14,000 cards with its originals (the
night of `tools/soak` has the library), Windows and the Mac.

**What Chessy keeps** (r68a's night on a Mac: 130 MB to 316 once she came). Her 78 pictures, whole and with the smaller copies Skia samples, are 60 MB
at any size and any density, and were kept until the app closed; and they were all read into memory a second time on their way, 45 MB more for a
moment. Now one is read at a time, and all of them go a minute after a copy was last made: 65 MB with her here, 0.3 a minute later (Linux). One
wanted again is read there and then: 2 ms for most and 24 for the largest on this server; opening her room more than a minute after she was last
drawn at a new size reads some thirty, 150 ms once, beside the 200 its first frame took already. The copies she is drawn from are kept:

| | Bytes |
| --- | --- |
| Her place in the chat, 132 dp | 0.34 MB at one pixel a dp, 1.7 at two. Up to 4 MB stay for good, so opening the chat reads nothing |
| Her room | what a frame needs twice over: 58 MB at the most, from 800 pixels of her up. Gone 5 s after |
| Her sheet with her aura, her room alone | 4 bytes a pixel of the window at the most: 8 MB at 1920 by 1080, 31 at 3840 by 2160. Gone with the room |
| The takeover | its noise, less than a megabyte; the window is recorded as it is drawn and let go of with each frame |

So a bound told by the window's pixels wants 125 MB and 4 bytes a pixel for her room and the minute after it, and 4 MB for her in the chat after
that. What the Mac's own count does with memory given back was not seen here: r68a's night says.

## Left open by R6.7g's reading (critic A, `059f3ffc2`: yes)

Both were read in the code and not run.

- A deck deleted while a package of its is judged gets its files back: `keep`, then the manifest, do not ask whether it is there
  still, as the reading of a deck does.
- `restale` runs on every device and the ledger syncs, so a device that has not admitted a package marks its numbers stale for the
  one that has, and only a new run checks them again. Kotlin has it in `recheckGuide` alone. It belongs with R7.8j's part of that.

## Rows for BUGS.md

| No. | What happens | Where | Fixed? |
| --- | --- | --- | --- |
| | In a Shootout session, after Ai judged hands alone, the short question about a surprising answer does not show: the page says "Choosing a hand" until Enter or Esc closes the question nobody saw. Read from the code. | `neue/shootout/Shootouts.kt:461`, `:662`; `ShootoutPage.kt:283` | Open in Kotlin. Rust shows the question |
| | While Ai judges Shootout hands alone, the session cannot be stopped: Esc and Stop do nothing for up to twelve of its requests. Read from the code. | `neue/shootout/Shootouts.kt:457-468`, `:924` | Open in Kotlin. Rust stops, and lets go of the request |
| | In a World, renaming the file open in the Editor loses what was typed and not yet saved: the new file is written from the disk and the Editor then reads that. Read from the code. | `neue/world/Worlds.kt:425`, `:433` | Open in Kotlin. Rust keeps what was typed |
| | An app's state written after the app was deleted makes its folder again, with the state alone in it. The next app made under that name begins with the old one's state. It needs a write that is late: one already under way as the app is deleted, or its window closed after a sync took the app away. Read from the code. | `app/core/src/jvmMain/.../core/world/apps/AppStore.kt:99-102`; called at `neue/world/apps/WorldApps.kt:369`, `:377` | Open in Kotlin. Rust refuses the write |
| | Stop does nothing to an instrument that is running in a World: it runs to its end, and nothing else can run until then. Read from the code. | `neue/world/Worlds.kt:638-669` | Open in Kotlin. Rust gives it up at once |
| | A page of a file in the World's Browser, and a document in its Library, go on showing the old text after the file was changed. Leaving the tab and coming back mends the first. Read from the code. | `neue/world/browser/BrowserPages.kt` (`FilePage`), `neue/world/library/WorldLibrary.kt` | Open in Kotlin. Rust reads both again |
| | While Shootout's interview is on and the page turns to another opponent, the page shows and judges by the interview's rubric as if it were that opponent's; and Undo all at its end takes out a rule the person added by hand meanwhile. Read from the code. | `neue/shootout/Shootouts.kt:119-125`, `:738`, `:760`; `neue/ai/AiTuning.kt:75` | Open in Kotlin. Rust does neither |
| | Letters typed quickly into a line an app of Ai's follows are lost, when its answer to an earlier one arrives after them. Read from the code. | `neue/world/apps/AppWindow.kt` (`AppInput`) | Open in both |

## The grey page on Android (B999): read, not mended

Read from the artifact of run 51775152998 (the first whole day, at ac47e118f). **The app's page is not blank and not missing: it is drawn
whole, and something of Android's lies over all of it.**

- In `after-its-end-3.png`, `after-its-end-5.png`, `duel-20.png` and `ends.png` every part of the page is there, darker by one factor
  (white is 236, the darker greys go with it). Android's own clock and icons are darker too, which the app cannot do. The very corner
  pixel is 250.
- The app read its own first frame back in the same process and found white where it wanted white, and went on drawing.
- **When it began is not known, and that it comes of the process being ended is not shown.** The day looks at its paper only after an end.
  The last white picture is `duel-1.png`, 11:37; the next look is round 3's, 11:43, grey. Between them stand Android's own question about a
  permission, twice (11:37:50 and 11:38:16, the second over the scanner), three times put away and opened, and the end itself. The question
  is a see-through activity over the app, and such a one may ask Android to darken what is under it: a guess to look at, no finding.
- The pictures of the last duel (12:25) and of the day's end (12:30) are grey too. Whether it went between is not known either.
- `present_whole` is the desk's alone; Android clears the page before every frame. So neither that nor `Tile::covers` can be its cause.

Which layer it is, is **not known**. In both, Android said a second opening screen could not be put up; r67b-apps saw that in white walks
too, so it proves nothing. `d001c5066` on `rust-work/r67b-apps` keeps Android's layers when the page is grey (walk 20m, and the day): that
run names the layer, and nothing should be changed in the app before it. The day would say when it begins if it read the paper after each
permission question and each return as well, one line each in `day.py`, which is r67b-apps' now. Not known either: whether a real phone or Kotlin's app does it.

What is held now, by Mesa's GL on Linux: `a_surface_made_again_is_drawn_whole_and_unasked` (`neue-android/tests/paths.rs`). The surface is let
go of and made again on the kept contexts, in `gl.rs`'s order, in Light, Dark and Material; the host asks for a frame with nobody touching
anything and with no focus, and that frame covers every pixel with what stood before. It passes on the code as it was, so it guards that
path and is no mend. It draws as `Shell::draw` does but does not run `shell.rs`, which is built for Android alone.

Seen in passing, not changed: where `begin` cannot make a surface (`surface failed`), nothing tries again until Android gives another window.
Neither the day nor its log has it.

## The first start with many files, on a slow disk: measured, nothing changed yet

25 December. A slow disk was made of a loop device on a file whose every request waits (FUSE, ext4 on it, nothing in memory, one core,
2 GB): *80 a second*, one at a time, as `docs/release/SLOW.md` had it; *a laptop's drive*, 8 ms to move and none where a request goes on from the
last, 80 MB/s; *cheap flash*, 1 ms a read and 4 a write, eight at once. Made-up files, 10 KB each in the middle, 14,000 cards. Seconds of
`start::opens` to the library opened, without the app itself:

| | Files | Folders listed | Copied and read back | Waited for | In all |
| --- | --- | --- | --- | --- | --- |
| 80 a second | 1,000 | 5.6 | 14.0 | 19.6 | 40 |
| | 6,000 | 12.7 | 83.1 | 34.3 | 131 |
| | 20,000 | 16.2 | 297.5 | 47.2 | 362 |
| A laptop's drive | 1,000 | 3.5 | 8.4 | 10.2 | 23 |
| | 6,000 | 8.3 | 51.5 | 31.5 | 92 |
| | 20,000 | 10.2 | 182.1 | 37.5 | 231 |
| Cheap flash | 1,000 | 0.6 | 1.5 | 2.5 | 5 |
| | 6,000 | 1.4 | 8.9 | 14.3 | 25 |
| | 20,000 | 1.6 | 28.6 | 36.9 | 68 |
| No delay | 20,000 | 0.2 | 2.0 | 2.6 | 5 |

- **Two things take the time: one read a file, one after another, and the wait for each file by itself** (1,271 writes and 260 flushes for 1,000).
- **What is done twice costs the disk nothing.** Reading back, the sums and `start::unread` read from memory: 0.3 s each at 20,000. The library
  read whole is 0.1 s, its opening nothing. Taking any of it out would weaken a guard for no gain.
- The wait was measured without its limit of 45 s. At 20,000 files on 80 a second it needs 47: the limit cuts it short, and the copy is then
  named whole with files that were not waited for.

Tried at 1,000 files, by a throwaway copy of the loop (seconds, before and after):

| | 80 a second | Laptop's drive | Cheap flash |
| --- | --- | --- | --- |
| Eight files read at once: the copy | 14.0, 13.8 | 8.5, 8.4 | 1.6, 0.2 |
| Read in the order of their inodes: the copy | 14.0, 14.0 | 8.5, 0.9 | 1.6, 1.6 |
| The system told to write everything (`syncfs`), then each file waited for | 19.8, 2.8 | 10.5, 2.1 | 2.5, 0.7 |
| All files in one, waited for once | 19.8, 0.4 | 10.5, 0.4 | 2.5, under 0.1 |
| Waiting begun while the copy goes on: both together | 33.9, 33.8 | 19.0, 19.8 | 4.0, 2.5 |

The 0.9 is the best there can be: the made-up files lay one after another on a new disk, and a folder used for years does not.

**Not measured: Windows and the Mac.** Everything above is ext4. Windows has no `syncfs` for a program without rights, and gives no order on
the disk through Rust's own library; what a flush costs there is not known. Nor was the app's own opening measured.

**What came of it.** The lead's word was to change nothing. It came a minute after the first two were begun and was read after they were pushed
(`a616478af`), so they were taken back whole (`2672f8b8c`). `docs/rust/LATER.md`, row 27, has their gains.

**On Windows and a Mac**: `tools/rewrite/first-start.sh` makes the folders, has the system forget what it read, and times the start in another
process (`neue-store/tests/first_start.rs`, two tests nobody runs unasked). *A night of the Rust app* runs it instead of a night when
started by hand with `first_start` ticked. One file in nine is a picture; 6,000 come to 261 MB. How large a real folder is nobody has said.

- Run on 25 December on GitHub's machines (51802106894, at aadb03d2e), in seconds, the wait being what follows the copy less the sums:

  | | Files | Copied | Waited for | In all |
  | --- | --- | --- | --- | --- |
  | Windows, the system's disk | 1,000 | 4.7 | 2.0 | 7.0 |
  | | 6,000 | 16.2 | 6.9 | 24.6 |
  | | 20,000 | 38.4 | 14.4 | 57.8 |
  | Windows, the other disk | 6,000 | 5.8 | 8.1 | 14.9 |
  | A Mac, Apple silicon | 1,000 | 0.7 | 0.1 | 0.8 |
  | | 6,000 | 2.5 | 0.1 | 3.0 |
  | | 20,000 | 12.5 | 0.3 | 13.9 |

  Neither script failed, and Windows raised no error at being told to forget. Those are fast disks of a data centre, and once each: a PC's own disk was
  not measured. The Mac's waits are short enough to doubt that its disk, a made-up one, waits for anything.
- Where the system does not forget, the script says so and goes on, and the column of a small file read shows it: near 0.1 ms is memory or a
  very fast disk.
- The two columns after the last file copied tell the wait: what is left of the first once the second, the sums, is taken from it.
- A push to a `claude/**` branch that carries the changed workflow also starts its half hour of the soak, as any change to that file does.

**B1062, Rust alone: a kept copy that was called whole before all of its files were waited for.** It took a first start that needed more than 45
seconds for the wait by itself, and the power gone before the system had written the rest. The person's data was whole. The copy was not made
again: `taken-by.txt` said this app had been here, and nothing looked at the copy until somebody asked for the way back, which then refused
all of it for one empty file.

- **Now** such a copy is named in `backups/unsettled.txt` before it has its own name. The next start holds each file to `sums.txt`, which
  is always waited for, copies again what is not right, from the person's own file where that is still what the sum says, and waits for all
  of it. The line goes once every file was waited for. A start that finds no such line reads nothing more than that.
- **What it cannot do**: a file changed since the first start cannot be made again. The way back then refuses, as before. A power cut in the first
  minute leaves little time for that.
- Held by three tests in `neue-store/src/ends.rs`, one of them ended at every moment and started again. Without the mend each fails.
  `power-cut.sh` passes unchanged on a plain home; its homes never need 45 seconds, so it does not reach this by itself.

**After reviewer C's reading** three things were added. The look at such a copy takes 45 seconds at most, 30 of them for reading: `unsettled.txt`
keeps how many files are done with, and the next start goes on there, so an update's 120 seconds are not spent on it. Where a way back is asked
for it goes on to the end, as the way back does. The page says "Checking the copy of your data once more". A line of `sums.txt` that leads out of the
copy is passed by, and a `sums.txt` that does not read keeps its place on the list. One file larger than the time lets through is still read whole.

## A library that cannot be opened (B1087): what each app does

25 December, the real apps on a virtual Linux screen, with no network. Kotlin's ended without a word on all but a held file; it has a window now.

| | Kotlin | Rust, `switched` |
| --- | --- | --- |
| A sound library | The app, 3.5 s | The app, 1.4 s, its copy made first |
| Damaged, not yet opened by this app | A window: the file, the backups, the way on | A dialog. It said that a backup "may hold them" and not where; it names the file and the way on now |
| Damaged, opened by this app before | The same window | Set aside under another name, and an empty app whose note says how to bring a backup back |
| Damaged past its first page | The same window | As not yet opened |
| A folder in its place, or no right to read it | A window that says it is not known to be damaged, with no word of moving it | A dialog with the system's own words |
| Held by another program | A window, and the app once it is let go | A dialog after 5 s, and the app ends: it is opened again by hand |

- The file was byte for byte as it was each time. Moved away, or its right given back, both apps opened.
- **Mended in Rust**: a refused start left no word that the person had been told, so *Keep Neue running* would have started it again and brought
  the same dialog back after every OK. It is a quit now, written once the dialog is closed and never into a folder that is away. Keep Neue
  running itself was not run: it is for Windows and the Mac.
- *Left*: Rust does not wait for a held file as Kotlin does. Windows and the Mac were not run for any of this.

### The first start over a library that was cut off, and on a disk that fills

25 December, the switched app on a virtual Linux screen over made-up homes of the power cut's test.

- **Killed as it wrote**, the library's file an hour older than what lies beside it: with a log whose last deck is nowhere else, and with a
  write cut off in the middle. The app opens at once with all decks, the last one too, the kept copy holds them, and the second start is the
  same. Nothing is said of it, and nothing needs to be.
- **The disk full during the copy** (300 files, 19 MB, on a small disk made for it): a dialog says how much room it needs, nothing of the
  person's is changed and nothing half made is left. With room again the next start makes the copy, every file in it and its sums right.
- **Found there and mended**: with 48 to about 100 KB too little, every file fits and SQLite finds no room to settle the copy. That was taken
  for damage, and since B1087's words the person would have been told to move a whole library out of the way. Only what is wrong with the file
  itself is damage now (`adopt::unread`). The dialog says that nothing was changed, and where to make room.
- With only just enough room the app opens on a full disk, and nothing says that the disk is full until something cannot be saved. What each page
  does then was not looked at here.

## The Kotlin release of 25 December over 1.3.6, with a second device left on 1.3.6

The real 1.3.6 from its `.deb` and the app of `67f6facd0`, on a virtual Linux screen, syncing by one folder; every store, 202 decks, 2,800 files.
Nothing was lost, doubled or deleted that nobody deleted: over the update, a second start, edits and deletions from each side in turn, the same
things changed on both, both open at once, the shared folder away and back, 1.3.6 put back and the new one over it again, the second device
updated and a third joining empty. The first sync after the update was done 5.2 seconds after the start.

- What two devices changed at once came to one deck copy, both lines of a guide, and a conversation and a replay in `sync/kept`.
- *Not tried*: Windows, the Mac, a phone, Google Drive, WebDAV and the installer. The changes were written into the closed app's data and not
  made by hand in its window, and Ai was not at work.
- The scripts were for this once and are not kept. The folder came from `stores.sh --home`, grown by `year.py`'s words.

## 1.3.7 as the version put back over the Rust app

25 December, on the same rig: 1.3.7 built from `ead288a3a`, the switched Rust app as 2.0.0, the other device on 1.3.7 throughout.

- **Five files held on one side** (`chattr +i`), both apps open: the held files stayed as they were, nothing older was sent over anything newer,
  and all was right about two and a half minutes after they were let go. This is Kotlin's side; Rust's is row 35 of `LATER.md`.
- **The Rust app over 1.3.7's folder, a day's changes, 1.3.7 again, then Rust once more**: nothing lost, doubled or deleted. The first sync of the
  Rust app was done after 3.2 seconds, and the second time over it put its kept copy in a folder of its own (`before-1.3.7-2`).
- **Found and mended**: a deck in a web lost its name in the builder's bar. Rust did not take the web's switcher (208 dp) off the room its actions
  are chosen by, so it kept every action and the name got 6 pixels in every window up to 1,480 wide. It folds them into More now, as Kotlin does.
- **The way back from inside the app**, all of it by hand in the window: a day on the Rust app (a deck made, one deleted, one changed, a guide
  gone, notes added, the look changed), Settings › Backups › Before this Neue › Put back, the app closed and opened. Every deck, setting and file
  was as 1.3.7 left it, what was made since stayed, and what was replaced lay in `backups/replaced`, the day's library whole. 1.3.7 opened on it
  with nothing changed, and the Rust app once more too.
- **Asked for, and 1.3.7 opened before the Rust app was**: nothing goes back, as meant, and nobody had said so. The dialog and the row say now that
  this Neue is to be opened once more first. The next kept copy then holds the day on the Rust app, and it is the one Settings offers; the first
  stays in the folder.
- *Not tried*: Windows, the Mac, the installers, Google Drive, WebDAV, and Ai at work.

## The bugs from B500 up, read again

25 December, over the base of `26301adb1`. [`bugs-500-up.tsv`](bugs-500-up.tsv) has the 79 rows whose state was in question: what the code of both
apps does today, how serious, and where it was seen. The rest of the 369 say in so many words that they are mended wherever they were, and were not
opened again. B619 (two of Kotlin's tests with random inputs), B703 and B704 (both open in part, and say so) were not looked at.

- **Said open or half open, and mended**: B503, B515, B522, B538 (Rust), B551 (Kotlin), B603, B604, B607 (Rust), B609 and B611 (Kotlin), B629, B651,
  B706, B826 (Kotlin), B1087.
- **Said mended or only Kotlin's, and open**: B617 in Rust too, as nothing reads the other seat's moves aloud; B873 on Rust's own Lounge page.
- **Said unknown for Kotlin, and open there by reading**: B502 for Prep alone (its webs are safe), B550, B558, B713, B716.

The row of the deck's name, for the table under *Small*:

| B1093 | In the Rust app a deck that belongs to a web lost its name in the builder's bar: it was 6 pixels wide in every window up to 1,480. The bar did not count the room the web's switcher takes, so it folded nothing into *More*. Seen in the window. | `neue-pages/src/pages/builder.rs` (`bar`); Kotlin's `builder/BuilderPage.kt` (`BuilderBar`) is right | Rust only. Mended: the switcher's 208 dp are taken off first, with a test at every width from 1,240 to 1,920 |

## A full disk, met before the first start's copy

Found by r67b-apps, reading: the library is asked after (`start::opens`) before anything of a first start, and on a disk so full that SQLite
cannot make its log's index that answered "disk I/O error" and stopped the app. The copy's own sentence, with the size, was never reached. `opens`
leaves it to that now, and a later start with no copy to make says that there is too little free space. The desk and Android say why a library did
not open in the same words (`start::not_opened`), and a phone is told to make room "on this device", having no disk to name. Not run on Android:
r67b-apps' `switch-android-keeps.sh` fills a phone and looks for the sentence. Where not
even a new file can be made (no inode left; tried on such a file system) the first start says its sentence too. A later start says "unable to open
database file" there: SQLite does not tell that from a folder that may not be written.

## Prep, and what else is read once and written from then on (Kotlin, B502)

For the release after 25 December's. What was changed in Prep before the stored document had been read stood in an empty one and was written over
all of the person's. It is put with what is stored now, thing by thing (`PrepCodec.over`), and a first read that fails is made again until it does not
fail, for the webs too (`KeepTrying.read`). `BeforeTheyAreReadTest`: a first read that fails with a game, an event and a web made meanwhile.
What was changed early is still lost where the app closes before the read is done, as with the webs.

The others, by reading:

- **The settings and the builder's layout**: guarded (B573). A read that fails for another reason than a busy library is not made again: the settings
  are then not written in that run, so nothing is lost, but the failure goes to the window. Open, small.
- **The ladder, the site's state, the schedules, Mapper's presets and suites, the goldfish's files**: guarded; a file that cannot be read is never
  written over. The site's file alone is written in place and not beside itself, so a power cut can leave half of it, which is then said and left.
- **The seminars' list**: read anew from the files, and each seminar is written to its own; nothing is written from the list.
- **The operator's**: its inbox is guarded (B737), and what was read of it falls to unread, the careful side. `operator/settings.json` is not: one
  that is damaged, and not merely held, counts as empty and is written over with the newest change alone. Lost are Claude's own changes of thirty
  days, which the 30-day law looks at; the log has them too. Open, small.
- **`operator/hours.json`** (how long the app ran, for the measures) and **a World's `desk.json`** (where its windows stand): not guarded. Open, trifling.
- **`sync`'s marks of the folders** (B834): marks that could not be read counted as none, and were made anew. Mended in both (B1100), as is
  `operator/settings.json` (B1102). What is left of this list is B1103.

## A store a newer Kotlin wrote: a word nobody knows

What was there already: `tools/rewrite/stores.sh` puts a **field** nobody knows in every document (the table in `docs/release/DATA.md`), and
`cargo xtask stored --against <tag>` compares the settings', the webs' and Prep's shapes with a release's. Neither put in a **word** nobody knows
where a store knows a few. `tools/rewrite/stores.sh --words <folder>` does (`later_words.py`): each place in turn in a folder of its own, the
app opened on it, every page visited and every store changed. 146 places in 17 files, 25 December:

| Store | What the Rust app does | What is written back |
| --- | --- | --- |
| A deck's playbook with a kind nobody knows | Ai's tool says that the file cannot be read | Untouched |
| A conversation (a part, a role, a verdict) | It is not in the list, and one quiet line there says that it is kept | Untouched |
| Sleep's records and archive, a draft of Heavy Swarm, a banlist, a card's effects, a puzzle's goal | It is left out, or the work says it cannot be read | Untouched |
| A playbook's *going* and *confidence*, a proof's status, a course's state, chapters and replays, a window's place in a World | Read as the word that stands where none does: *either*, *stated*, *checked*, … | The rest of it as it was, that word in place of the new one, as Kotlin does |
| The duel, replays, a puzzle's log, a guide's blocks, the goldfish's boards, a World's and the journal's lines | Kept as it lies | The word too |

Nothing was lost but such a word. By reading: a proof's status is the one that matters, and `CLAUDE.md` forbids a new one already. The settings, the webs
and Prep: a row with a word or a field nobody knows is **not saved over**, so what is changed on the Rust app lasts until it closes. It says so as it opens (`backups::began`).
So the two Kotlin releases to come must pass `tools/release/kotlin-stores.sh <tag> <an empty folder>` (1.3.7, `fcaddb26b`, does), or their new fields must be in Rust first.

- **Found by it: B1141**, in both apps. A Sleep that does not read lost its number and its file to the next one.
- **The round itself had fallen behind**: it runs only when asked for, and stopped at three places where the app had moved on and the test had not (the
  studies' engine, the backup that is owed, the duel written down as logged). It passes again.

The bound on what a crew leaves (`ef188f4de`) holds: 1.3 to 1.8 MB with nothing beside it, 0.5 to 3.3 MB under eight programs on four cores, against 6.0.

## Every dialog opened, and whether it has room (26 December)

`DialogsHaveRoomTest` (Kotlin) opens dialogs in the app's own window at 1440 by 900, 412 by 915 and 915 by 412, and asks of every text in them
whether it has a size and a place to be seen in. It finds B1188's two by itself, and found B1214. A window never falls idle there (something on some
page always asks for the next frame), so the test moves the clock by hand. Drawers, menus and anchored boxes are asked the same.

**What it does not open**, each because of what has to be there first. Read in the code instead: none stands in a part that scrolls.

- The mapper's *The board*, *The starter*, *Weights and filters* and *Through …* (boards of a mapped deck). On a phone the last two stand over the page's
  body and not over its head, by reading; they are bounded.
- *Teach Ai …* (a review with lessons), *Choose its substitute*, a hand's *Trust* with hands behind it.
- The reader's *Edit …*, *Recovered copies* (a copy from another device), *Scope and tools*, *Review passage*, an archetype's.
- *Your desk* (a phone paired), a study's monitor, a seminar read, the Lounge's lobby once open, the update's notes.
- Present's *Card choices*, *Frame picture* and a take's *Delete*; the companion's *History*, *Life points* and *Clear match notes*; *Edit opponent*,
  *Remove …* from a web, *Keep unsaved*, a World's *Rename*.

In Rust a dialog is drawn by the shell over the page, by one layout, and `window_ways.rs` and `reshaped.rs` hold it at every window: nothing was added.

The wrong ports of the lanes this branch touched: search-turn 16, match-run 26, ai-compaction 25, all caught. Four are new, for B175 and B62. One of them was
not caught at first (a line kept though the turn ended as it is was worth more), so the lane has a search of six moves for every layout now.

## Which kept copy goes back (B1193), and the reviews of B62 and B617

- *Before this Neue*: one copy, as before, with when it was kept. More: a menu, the newest first. It says "kept on", not "left on": the moment known is that of
  the copy, made as the new Neue first opened, and not the day the old one was last used.
- A guest's app has the log's words alone, so a name of its own hidden card is taken out of them before they are said ("a card"). Where the other player has a card
  of the same name in sight, that is said as "a card" too.

## Day 5 walked: three devices at once (26 December)

`tools/rewrite/day_five.py`, on the fortnight's two device programs: the PC on this branch's Rust app, the tablet and the phone on Kotlin as 1.3.7 is
(`129f1fce3`, built in a checkout of its own), over one synced folder. They are the desktop's Kotlin, told by their names alone: no Android ran, and no Google Drive or WebDAV. To run it:
`WALK=day_five.py KOTLIN=<a checkout of 129f1fce3> tools/rewrite/fortnight.sh <empty folder> --days 1-12 [--cuts] [--carried]`.

- **The page holds, line by line.** After line 2 all three have the same decks, `Week one` too, and nothing is there twice. Line 5's change is on the PC.
- **The made-up day**: a deck changed on two, a guide's note and a mark on the tablet, games on all three, two decks and a "(from …)" copy deleted and a crew's end on the
  PC, the phone off for the afternoon with a game and a deck it had not sent. In the end all three hold the same, nothing is lost, nothing deleted is back, no game or deck stands
  twice. A deck deleted on the PC and changed on the phone stays, as the phone has it.
- **What comes late**: with all three at one moment, each sees what the others had sent before it looked, so a thing is everywhere after the second turn, three at most in the days from a
  seed but for two of four.
- **Days from a seed**: 18 of eight rounds over one folder and 18 with syncs cut off in their middle; 12 with `--carried`, where each has a copy of the folder that its program
  carries late and in no order. No loss. A device's list may then come before what it speaks of: the sync says "A file another device sent is missing from the store. Sync that device again, then this
  one.", and the next one has it (63 times in 12 runs, each over by itself).
- **One small fault, in both apps, not mended (B1236).** Two devices that settle one clash in the same moment each make the same "(from …)" copy. Whoever deletes it, or changes it, before that
  device has synced again finds it back once: as it was, or as "(from Desk) (from Tablet)" beside the changed one. Nothing is lost, and deleted again it stays away. The engine takes the other's
  copy for an edit made without knowing of the deletion, though its content is the one that was deleted. Synced in turn, as the page has it, it does not happen.
- Where all three programs write in one real folder, two that write the same content in the same instant use one temporary name, and one says "A file could not be saved in the
  sync folder." Seen in one of 36 runs, over at the next sync. A folder each device has its own copy of cannot do it; one on a server that all write to can.

## Day 6 walked, as far as this computer goes (26 December)

`tools/rewrite/day_six.py` reads the words on the screen and presses them, in the old app and the new one alike, for the app under its own name says nothing of its layout. On an
emulator it does lines 1, 2 and 4 to 9; `.github/workflows/rust-day-six.yml`, which the lead put there, runs it. **Run on an emulator since 28 December**: the phone has the old app synced and backed up, the new one put over it by the Files app with its data as it was, and the duel after a call. Here it was played from line 5 on, on
the stand-in as a phone and as a tablet, over a folder Kotlin 1.3.7 wrote with something in every place: `day_six.py <out> --here rust/target/debug/examples/stand_in
--home <stores.sh --home's home-plain> [--tablet]`. The stand-in takes such a folder over with `NEUE_TAKES_OVER=<version>`, and has two new words: `words` (what a reader is told) and `lends <folder>`.

- **Held here**: it opens, every deck is there, sync goes on as the same device with "(1.90.0)" after its name and all of its 90 things, a deck changed on the PC comes,
  the duel is as it was after the app was away, and all is there opened again.
- **Found and mended, Rust alone, on phones and tablets: a settings row that is one switch told a screen reader its name and nothing else (B1243).** Neither what the last sync did nor *Sync
  now* was told, nor the help of any such row, nor 34 controls in such rows. The kit's reader (`reader.rs`): the row is called by all its words, as Compose has it, and what is in it is told in it.
  `screen_reader.rs` now asks of every page and every topic whether all there is to press is told.
- **Found, in both apps, not mended: with Android's largest letters the Duel page's right column runs off a phone's screen** ("Stan", "Battl", the life points cut). The column is 52 dp on a phone
  whatever the letters (`DuelLayouter.scoreFor`). Line 8 of the page has kai look at just that page. Widening it takes from the cards, so it is a choice, and moves the layout's fixtures.
- **For the page**: on a phone the topics of Settings stand behind *Topics*, in both apps, and days 5 and 6 leave that word out.
- **No description reaches a reader on Android**: AccessKit's adapter there hands on names and values alone. So why a control cannot be pressed ("Nothing to take back") is not heard. Not looked at in Kotlin.
- Not walked by it: line 3's cable or cloud, a card tilted, line 10's take under a call, TalkBack itself.

## Real cards on the pictures the walks keep (26 December)

Every script that opens either app and has its pictures kept by a workflow, read, and its newest artifact looked at.

| Walk | Real cards on it? | Now |
| --- | --- | --- |
| `rust-switch-trial` (`switch-android-keeps.sh`) | It had a network and fetched them; they were not seen only because the launcher's message and the first start stood over the page | No network |
| `android-key-rehearsal` (`rehearse-update.sh`) | **Yes**, the pool on four pictures | The cards' own places answer nothing there; its made-up GitHub does |
| `android-smoke`, a crash (`crash-keeps.sh`) | It could | No network |
| `rust-android-day` with *versions* (`versions.py`, the Kotlin app beside it) | **Yes**, `kotlin-2` and `kotlin-3` | No network while that app is open (r67b, 38c271e9a) |
| The same with *talks* (`talks.py`) | It could: it stops at the first start's page | The same |
| `android-smoke` (`NeueSmokeTest`, `walk.sh`) | **Yes**, `neue-smoke.png`: its deck is of four real passcodes, and it waits for their art on purpose | Open, for the lead: it is what a Kotlin release waits for, so not changed unwalked |
| `rust-android`, `rust-android-day` (the day, the takes), `rust-phone-duel` | No: the made-up pool is seeded as fresh that day, and none is fetched | |
| `rust-window-walk`, `windows-letters` | No: no network, or a made-up pool | |
| `rust-update-walk`, `rust-week-boxes`, `rust-operator-walk` | No pictures of cards are kept, or the way out is shut | |
| `shots`, `build-app`'s studio | Yes, by intent: they are kai's own pictures for the README and for comparing | |

- `tools/android/no-network.sh` turns it off and ends well only where Android itself says it has none. A ping says nothing: an emulator passes none on. It is r67b's, who wrote one in the same minutes. `walks.rs` holds the three scripts to asking it
  before the app is first opened, r67b's two to opening the Kotlin app inside it, and `rehearse-update.sh` to shutting every host the app has (`neue_net::HOSTS`).
- None of this has run on an emulator yet. No workflow file needs a change for it.
- The artifacts that hold real cards already lie there until they run out. Nothing was deleted.

## Day 6, lines 1, 2 and 4 read against the code

- **How to find a setting, the phone.** The page says *More…*, *Settings*. *More…* has no *Settings* (`phoneMenu`), in either app: it is the last word along the phone's foot, or of the strip at the left when it lies down.
- **1.** "Synced at 10:00, nothing changed. With …" or ": 2 sent, 1 received. With …": as the page has it.
- **2.** *Export* opens Android's own list of apps, called by the file's name ("… .nmtbackup"). There is no window to save in: a cloud folder is there only as that cloud's app in the list. The day 6 walk pressed a *Save* that never comes, and is
  mended.
- **4.** Android's window, seen in the update rehearsal on Android 14: "Neue Master Tool", "Do you want to update this app?", *Cancel* and *Update*. The page's *Update* is right. Its question about *Files* before that is
  Android's, whose words were not seen here; nor was Play Protect, which may look at a file from outside the store first, and which no emulator without a Google account shows.

## The ways back, both apps (26 December, over 0357a9490)

Undo, Redo, History, *Put back*, versions, *Before restoring*, *Don't save*, *Undo restyle* and every note with *Undo*, read with something else done in between.

| Way back | What it does when something came between |
| --- | --- |
| Undo or Redo over a deck left (New deck, an import) | **Brought the older deck back over a newer (B1331), mended** |
| Undo over a deck deleted since | **Brought it back under its old id, here and on every device (B1348), mended**: a deck of its own, never saved |
| Undo of an edit, a sort, a group or set deleted | Its own, or nothing once edited since. The button then does nothing and says nothing: left |
| The note of a cut | **Took back the last edit, whatever it was (B1332), mended** |
| *Hand erased*, *Written into the guide* | **Went to another deck's hands; took the whole guide back (B1316), mended** |
| Removed matchup, a game logged by hand or from a duel, what Ai remembered | By its own id or entry; the rest stays |
| A version put back | The cards alone, one step of Undo; groups and siding stay |
| *Before restoring* | Decks, settings, webs, Prep and files as they were; decks the first restore brought back stay, as the page says |
| *Don't save* | Undo on the next note still has the deck, until another is opened |
| Present: Undo, *Undo restyle* | The look alone; a newer copy from a sync clears the steps |
| A crew's write, Sleep, Heavy Swarm, a trial's chapter | Each refuses where what it wrote has changed since |
| The duel's Undo | Steps over talk; at a table for two it is asked for; a logged end goes with it |

- **Over to the other app and back**: no undo steps are kept on the disk by either, so none goes over. Versions, backups and what sync kept beside do.
- **Not mended**: B1355 in Kotlin, and in both its part about an edit made in the reader while the lesson still runs.
