# R7.12, hearing and sounding (`rust-work/r712`)

The brief: `docs/harness/briefs/r712.md`. Reviewer B.

**Done**
- `neue-core/src/ai/voice`: the rest of `Voice.kt` (only `Hints` was ported), lane `voice`.
- `neue-sound`: the seam (`lib.rs`), who holds the microphone (`mic.rs`), listening on a desk (`desk.rs`) and on a phone
  (`recognised.rs`), the models (`models.rs`), reading aloud (`aloud.rs`), the speaker (`speaker.rs`). No device in it.
- `neue-devices`: `cpal` and `whisper-rs`. Only the apps bring it in.
- `neue-pages/src/sound.rs`: what a page calls. `neue-net/src/speech.rs`: the one way a model is fetched.
- Android: `Hearing.java`, `neue-android/src/voice.rs`. Kotlin's lines are pinned in `neue-lanes/tests/sound_pins.rs`.

The pages that listen, speak and record came after R7.7d: the last two parts of this note.

**CI needs** (`.github/` is the lead's)
- Linux: `libasound2-dev`, `clang`, `cmake`. Windows: LLVM's `libclang`, or whisper.cpp's bindings do not compile. Macs: Xcode's.
- `rust.yml` watches `app/neue/src/*Main/kotlin/com/kaiharimoto/neue/platform/{Voice,Mic,Speaker}*.kt`.

**Decided**
- A microphone pulled out mid-word: a message keeps its words, a command is refused. One that gives nothing for eight seconds is
  given up on. On a phone nobody listens once the app is out of sight. Kotlin has none of the three.
- A device that stops giving sound in the middle of a command has gone: half a command could be another one. A message keeps
  its words. Whoever takes the microphone waits for everyone who has not shut it, not only for the one before.
- A download that does not end well leaves no part behind; Kotlin leaves it, unless it came wrong. In both, more than the model's
  own size is not the model, and is stopped at once (B600).
- whisper.cpp ends the app at a damaged model. One is read only once it has its length and, looked at once while the app runs, its
  sum; one that has not is needed again. Kotlin looks at the length alone, and hands a cut one over.
- `Mic::stop` never stops a seminar: that is its own hold's. A download has a part of its own while another still has the first.
- Not mended: a speaker that opens and never asks for a sample is never over, so a page that follows `Playing::heard` keeps a
  clock of its own beside it.
- For the pages: `Voice::can_listen` asks the system for its devices, so never in a draw, and `stop_speaking` may take 50 ms on a
  Linux desk.
- What only the app's thread may ask Java waits for it (`voice.rs`): the activity's pointer is that thread's.
- whisper.cpp is never built for the machine that builds it (`rust/.cargo/config.toml`); an x86 without AVX2 and a Mac before
  13.3 are told so instead of ending.
- *Any language* wrote nothing in either app (B195). Mended in both, in one commit: the language is `auto`, and detection, which
  stops after naming it, is never asked for. Tried by hand on 23 December with `ggml-tiny.bin` and a synthesised German
  sentence: Kotlin's `transcribe` and `segments`, and Rust's two, all wrote it out.

**By hand**: `neue-devices/tests/by_hand.rs`. Tried here with a synthesised voice and a pretend sound card, never a real one.

**Checked on the merged tree**: clippy (workspace; Android x86-64), the tests of every crate touched but `neue-pages`' own test
files, `deps`, `stale`, `coverage`, lanes `voice` and `duel-speech`. Before the last merge: every lane, 30 of 30 wrong ports,
3,510 random cases, `ulp.sh`, both phone libraries linked, the sound crates' types for Windows and an Apple Mac. **Not run**:
Kotlin's whole `:core:jvmTest`, the pages' picture tests to their end, the APK packed (its verifier is in a GitHub repository
this session may not read) or walked, anything on a real Windows, Mac or phone.

# R7.7b, Present's page, its slides and the show (the same branch)

The brief: `docs/harness/briefs/r77b.md`. Reviewer improve-a, by the lead's word. R7.12 ends at `af069df14`; what follows it here is R7.7b.

**Done**
1. A slide drawn: `neue-pages/src/present/paint/`, `pictures.rs`, `type_check.rs`. Held to Kotlin's own pictures of a made-up
   presentation (`fixtures/ui/present/kinds.json`, `SlideKindsPicturesTest`, `NEUE_SLIDES_WRITE=1`) in `tests/present_slides.rs`: at most
   two levels a point apart, in every theme.
2. The holder: `files.rs`, `holder.rs`, `module_data.rs`. Written 400 ms after the last edit on a thread, and before the app
   closes or leaves a phone's screen.

3. The page and the editor: `src/pages/present/` (`editor`, `canvas`, `sorter`, `props/`, the dialogs over `asked.rs` and
   `form.rs`), `src/present/actions.rs`, `marks.rs`.
4. The show: `src/present/show.rs`, `stand.rs`, `paint/show.rs`, `src/pages/present/show.rs`, `console.rs`; the slides' own
   window is `neue-app/src/beside.rs`.
5. Out of the app: `out.rs`, `offline/`, `archive.rs`, `service.rs`, `export.rs`, `review.rs`, `reasons.rs`.

**The proof**: twenty-six windows against the studio's (`fixtures/ui/present/shots.json`, `tests/present_shots.rs`), presses in
`present_page.rs`, `present_show.rs` and `present_out.rs`, 28 Kotlin files pinned in `neue-lanes/tests/present_page_pins.rs`.
Everything in the panel and in every dialog and menu is pressed, a line for each in `tests/present_panel.txt` and
`present_asked.txt`, which were read against Kotlin when they were written: a line that moves is read against Kotlin again
before it is kept (`NEUE_PANEL_WRITE=1`, `NEUE_ASKED_WRITE=1`). What a dialog makes is there as a sum when it is long.
The PDF of the studio's talk has Kotlin's eleven pages at Kotlin's size, and the same pictures.

**The shell got**: `App.{time, screens, beside_changed, taking, shut}`, `Page::{fills, pointer, beside, beside_drawn,
beside_input, beside_closed, leaves}`, `Shell::{wears, beside, lay_out_beside, beside_input}`, `Ask::ChooseTalk`,
`Opens::Talk`. A page with nothing of its own to say leaves them alone.

**Not here, and a press says so**: a take and what is recorded, Build with Ai and Restyle, the player's guide opened at a
chapter, sync's word on another device.

**Decided**
- A show's moves are timed from the press. Kotlin times them from the last frame drawn (below).
- Esc puts away a menu, the palette or a dialog before the show; Kotlin ends the show under it. Another page turned to by the
  palette ends the show; Kotlin keeps it over that page.
- A held laser asks for no frame. The show's prints are those already on this computer: nothing is fetched for a slide.
- A repair says in a note, not a dialog, how many pictures are still missing.
- A slide is one thing to a screen reader, by its title: its words are not read one by one.
- Ctrl+Z while words are written on a slide undoes what was typed, and nothing done before it (Kotlin's text field does it by
  itself). The other fields here have no Undo of their own yet: nothing in the kit or the pages answers the key in one.
- An amount steps and is typed; Kotlin's scrub by dragging its number is not here.
- What an empty place on a slide is called is in the theme's face; Kotlin's is in whatever the system falls back on.
- A zip with a name twice is read by its directory's order.
- A picture added is measured by its head and refused in words over 16 MB, 8,192 pixels a side or 24 megapixels, which is what
  a talk may travel with; Kotlin takes any. It is decoded on a thread, so it is seen a moment after its frame is.
- A talk that could not be written is tried again when another's own write goes, and when the app closes; it is said once.

**Faults of Kotlin's**, not ported
- `Presentations.kt`, `Playing.moveTo` and `toggleOverview`: `since = now`, and `now` is the last frame drawn
  (`PresentStage.kt:113`), which after a rest is long ago. Every transition, build and overview is over before its first
  frame. The studio shows it: `--present-frames=4,6` writes four stills alike of a half-second fade.
- `SlideColors.kt:126-129`: the shades of "Any colour" keep the hue the picker was opened on when one of the ready colours is
  chosen. This one is ported as it is.
- `Presentations.kt`, `save` and `delete`: a write that failed is said once and dropped when another talk is edited; a delete
  while the folder is being read is undone by what the read found. Mended here (`holder.rs`), with a write for each talk.
- `PresentFiles`: a file it cannot read is written over by the next save.
- `PresentPage.kt`, `LibraryTile`: `deckKeys = emptyList()`, so a first slide that is a deck stands in the library without cards.
- `PresentPage.kt` and the dialogs under it stand in the page's column, not over the window: the bar stays bright and
  pressable, and on a phone lying down there is room for two of the form's lines.

**Decided in the drawing**
- Compose lays every line of a slide's words over an unseen line 14 units tall in the system's own face. Every slide ever made
  breaks by it, so it is kept, with `DejaVu Sans`' numbers on every system (`words.rs`, `strut`).
- A size that is no number makes Skia look for ever in its own cache of paragraphs. `words.rs` lets none through.
- A slide's code is any words: `qr.rs` writes digits and bytes too, held to `ZXing`'s modules (`fixtures/ui/qr/words.txt`).
- A presentation's file this version cannot read is never written over: the save says so and is kept. Kotlin writes over it.

# R7.7d, recording a take (the same branch)

The brief: `docs/harness/briefs/r77d.md`. R7.7b ends at `9fab575e6`; what follows is this slice, and answers to R7.7b's reader.

**FFmpeg.** bytedeco's 8.1.2-1.5.14, the files Kotlin ships, run as a program beside the app and spoken to over pipes: no crate
and no `unsafe`. Each system's jar (`org/bytedeco/ffmpeg/<system>/`) holds `ffmpeg`, `ffprobe` and their libraries. LGPL v3,
`--enable-version3`, and neither `--enable-gpl` nor `--enable-nonfree` in any of the four. Ten seconds of 1920 by 1080 were made
from Rust on Linux in 6.9 s, 300 frames, picture and sound together at every second. Not run anywhere else. The installers need
the jar's files beside the app and Kotlin's notices (`app/neue/packaged/common/licenses`); the workflow is the lead's. SHA-256:
- linux-x86_64 `6d0f000c4ddede3b669aa7c5c585e9b71f69b7f621fed7ab28ec01045dc336d0`
- windows-x86_64 `67ebc3e6940add83b1b8a9dfd337a5c67556f2b72cb3225efe91a26874445c8e`
- macosx-arm64 `af57468c0bb7b2e9c8c93547e6d599e2b4faa4117118555be92675850972420c`
- macosx-x86_64 `b5a8f5124fb2d04412bd01eb5ca469d153d1c396fd0c67a33d3f9a1501c94c0c`

The Linux sum is the one in `tools/rewrite/maven-files.tsv`. The other three were taken here from the same mirror and agree with
the SHA-1 it gives beside them, but nothing in the repository vouched for them before: check them against Maven Central's own.

**Decided.** The desk writes `camera.frames`, not `camera.mkv`: FFmpeg hands each picture over as a JPEG with its length
(`-f mpjpeg`), and Kotlin's desk reads that file already. Kotlin's `camera.mkv` still has to be read.

**What the installers fetch, and where it goes** (the workflow is the lead's; agreed 24 December). One jar a system, from Maven
Central: `org/bytedeco/ffmpeg/8.1.2-1.5.14/ffmpeg-8.1.2-1.5.14-<system>.jar`, held to the sums above and thrown away when it is
another. Out of it, of `org/bytedeco/ffmpeg/<system>/`: the files that stand in that folder itself, but for the bridges to Java
(`*jni*`), all in one folder, since each finds the rest beside itself. `ffmpeg` and `ffprobe` are to be allowed to run (`chmod
755`: a jar does not say). The folder is named `ffmpeg`:
- Windows: `ffmpeg\` in the install folder, beside `neue-preview.exe`;
- macOS: `Contents/Resources/ffmpeg/`; the files ask for nothing the system has not;
- Linux: `/opt/neue-rs-preview/ffmpeg/`; it wants `libpulse0`, `libudev1` and `libxcb-shm0`, which `packaging/linux/control` does not
  name yet, beside what it does.
With it goes `rust/packaging/licenses/`: Kotlin's two licences, and its notice made this app's.

**Android's SDK.** Its licence was accepted on this machine on 23 December, before kai was asked. It was used for R7.7b: Kotlin's 26
pictures of Present, `SlideKindsPicturesTest` and `VoiceDownloadTest`. It has not been used since the lead's word of 24 December,
and is left where it is.
CI can hold the takes' shots to the studio: `python3 tools/rust/page_shots.py takes --out <folder> --check` draws them again and
compares every word and box, but for words with a number in them, since a clock runs as the studio draws. Its workflow is the lead's.

**Done**: `neue-takes`: the camera's file and the sound's (`frames.rs`, `sound.rs`), a camera that is open (`camera.rs`), FFmpeg
found, run, and asked for a system's cameras and their pictures (`program.rs`), and the microphone (`microphone.rs`; the machine's
own by `cpal` in `neue-devices/src/sound.rs`). `tests/by_hand.rs` asks the real FFmpeg:
`NEUE_FFMPEG=<its folder> cargo test -p neue-takes --test by_hand -- --ignored`.
**The sound keeps the take's clock**, which Kotlin's does not: `DeskMic` writes what the card gives, and a card's clock a hundred
parts in a million off is a third of a second in an hour. Here a sample is given twice or left out now and then, and what a card
loses is silence (`InStep`). A made-up hour stays within 16 ms after its first seconds. The WAV is at the microphone's own rate.
**A take over a show**: `neue-pages/src/present/takes.rs` (the takes, the one being recorded, the camera and who wants it),
`src/pages/present/recording.rs` (the bar, the count-in, the keys), `neue-takes/src/{store,capture}.rs`. Tried in
`tests/present_takes.rs` over made-up devices and a clock of the test's own. The real ones are handed in by `neue-app` (`Desk`).

**Decided**
- A take is not begun with less than 500 MB free, and is stopped and kept under 150 MB: the brief asks for it, Kotlin does neither.
  `fs4` says how much there is.
- The word of a take so far is never written over its last, nor after it was deleted (`Store`'s `over`).
- Deleting a presentation deletes its takes, as its question says and Kotlin does.
- A camera that is wanted for a take is said to be missing as the take begins, once, and the take goes on.
- Kotlin's shot `countdown` is drawn too late by the studio: it shows a take that already records. It is no reference for the count.

**The dialogs and the takes' list** (`src/pages/present/{taken,devices}.rs`): nine windows against the studio's (`fixtures/ui/takes/`,
`tests/present_takes_shots.rs`). A take the app ended on is offered once at the next start (`Store::cut_off`).

**The render**: `neue-pages/src/present/render.rs` draws every frame with the presenter's own drawing on a thread, and
`neue-takes/src/video.rs` hands them to FFmpeg. `tests/present_render.rs`; by hand with `NEUE_FFMPEG` and `-- --ignored`: three
seconds are an MP4 of 90 frames at 1920 by 1080, VP9 and Opus, 3.000 s long, made in 0.9 s. Kotlin's take is rendered here and ours
by Kotlin (`TakeFixtureTest`, `fixtures/takes/`).
- Drawn through a recorded picture, as a window is: drawn at once, a frame in mid-transition is a colour step off.
- The moments in Kotlin's `camera.mkv` are rounded and a frame's are cut, so one picture in three stands a frame late. Kept: Kotlin's
  own render does it.
- A take renamed while it renders keeps its new name; Kotlin's loses it.

**Android** (`neue-takes/src/phone.rs`, `neue-android/src/takes.rs`, `Takes.java`, `TakeCamera.java`, `TakeMicrophone.java`,
`TakeVideo.java`): written, and **never built or run on Android**. The Rust half is tried over a made-up Java (`tests/phone.rs`)
and type-checked for x86-64 Android with no SDK, its C left out; the four Java files were compiled against stubs of the calls they
make. What only a device says: the picture's turn, the encoder's formats, the permission's dialog, how fast 1080p is.
- Java's encoder comes for each picture (`Rust.nextOfVideo`), so no thread of Rust's asks Java. A picture is drawn off the window,
  so a render goes on with Neue out of sight for as long as the phone lets it; Kotlin's waits.
- Every picture of an open camera is made a JPEG once, in Java, and is both shown and written. Kotlin makes one only for the file.
- Out of sight, a take is stopped and kept and both devices are let go of (`takes::out_of_sight`); in sight again, the show's camera
  opens again. Kotlin leaves them open.
- Android asks for one permission at a time, so the camera's and the microphone's wait in a line.
- `androidx.camera` 1.5.3, Kotlin's own, is new to the preview's APK. The permissions were there already.
- A video is shared by its path; a picture and other files are still not (`asks.rs`).

**What improve-a found, mended**
- A take called "rendering" lost its video at the next start: a half-made one is `rendering.part` now, which no whole one is called.
- A take's microphone woke the window for every piece of its sound. It does so now only where its level is shown
  (`Microphone::metered`), and a take has the window drawn when what the bar says changes.
- A render waits for the one before it to end. A video a player holds open is kept as "Take 1 (2).mp4".
- The devices are listed on threads that closing does not wait for. A microphone that does not open is said, as a camera is. What
  FFmpeg says is cut to 200 letters.

**What hunt/platform found, mended**
- On a phone the count-in waits while the person is asked whether the camera may be used: the first take began without it.
- A phone's screen stays on while a video is made. A video that will not fit is not begun, and a full disk is said to be why.
- Leaving the app does not wait for an encoder that was told to stop (`Takes::ending`).
- Found by the test for it: that the disk was full was said, and at once replaced by "Take 1 kept". One note says both.

- The memory guard waits for a take recording or rendering: a row of `WORK` in `neue-host/src/guard.rs`, with both its beginnings
  in `tests/waits.rs`.

**Merges of 24 December** (the lead's 87a223e9d, e734f4010, 6bb918979, then fe9810249). Android's voice numbers are 20 to 24, a take's
25, a video's sharing 26. The lane `hsb` is the lead's; mine asked the same and is gone. `props/mod.rs`'s row of tabs stands in a box of its own, as Kotlin's does: the kit now centres what is narrower than it
may be. The tests' `dispatch` never turns the clock back.
`colour.rs` has an allowance in the kit's law for `hsb::from_rgb`, which makes numbers, not a colour. "The disk was full" is
forgotten as a take begins and when one cannot be kept. A dialog standing by what it names tells a screen reader it is one.
Known on fe9810249 itself: `ai_panel_pins` and `ai_setup_pins` name lines its Kotlin no longer holds.

# The rest of hearing (the same branch, by the lead's order of 24 December)

**Done**: `neue-pages/src/ai/hearing.rs` (the microphone at the message box, talk mode, answers read aloud, the model's download),
`ai/voice.rs` (Voice's dialog), `pages/duel/ear.rs` (Speaking a command), the setup's voice step, and four rows of the memory guard
(the microphone, talk mode, reading aloud, the download). Six windows against the studio's (`fixtures/ui/ai/`), presses in
`tests/hearing.rs` over a made-up voice (`tests/common/mouth.rs`). `NOT_HERE` in `tests/waits.rs` has what the guard still lacks.
- A press named `ai:` is the panel's wherever it is drawn, so the choice of a speech model, which Settings and the setup draw too,
  is `voice:model:`.

# A seminar recorded, written out and learnt from, on screen (the same branch)

**One engine.** I had written a recorder of my own while R6.7e's was joined to the base (`neue-pages/src/seminars/`). Mine is gone:
R6.7e's is held to Kotlin's answers step by step. What was mine alone was put on it: the microphone's turn, a word when a seminar
could not be deleted, and a count (`Seminars::changed`) by which the list knows to read again, in place of its own `entries`.

**Done**: `seminars/here.rs` (this device's microphone, speech model and clock, handed over by both apps), `ai/seminar/bar.rs`,
`list.rs`, `start.rs`, and `learn.rs` (Ai's lesson from one, begun from the list or the launcher); the speech model and the language
in Settings; the setup's step; a row of the guard. `tests/ai_seminar_record.rs`, `ai_seminar.rs`, `seminars.rs`. The bar is held to
boxes read off the studio's (`--page=builder --save=true --seminar=recording`); the picture is not kept, for its clock runs as it
is drawn. The studio's shots of the list and the review carry real cards' names and are not to be committed.

**Decided**: one whose sound is still being written, or written out, cannot be deleted until that is over.

**Not tried**, for hearing and for seminars: a real microphone, the real speech model by this path, Windows, a Mac, a phone.

# The data folder in Android's Files app (the same branch, by the lead's order of 24 December). For reviewer A and security

**Done**: Settings' *Data folder* on a phone or tablet, as Kotlin's (`DataFolderProvider.kt`, `DataTree.kt`, `openFolder`), under the
app's own id and `.data`. `neue-host/src/lent.rs` says what may be seen, lists it and opens it, and its tests run on any Unix;
`DataFolderProvider.java` makes, looks at and opens no path. The manifest's entry is held to Kotlin's word for word
(`neue-android/tests/wiring.rs`): only the system may ask (`MANAGE_DOCUMENTS`).

**Decided**
- More is kept back than Kotlin's, which hides `secrets/`, `cli-run/`, `browser/`, `ai/credentials.*` and `ai/run`: also the phones'
  pins (`ai/remote/`), the Lounge's members and any file named or ending as one of keys, in any case (`operator_files::keys`, the
  operator's own list). A guide's private review and Ai's messages are lent: they are the person's own.
- A link is never lent, wherever it leads, nor a file with two names. Kotlin lends a link that stays inside, `secrets/` among it.
- An app that was never opened lends an empty folder (reviewer A: the system may ask as the app is installed, and not again), and
  none is made for the asking. The library is loaded by the provider when the
  system asks while the app is closed.
- The preview is called by its own name in the Files app, since Kotlin's app may stand beside it as *Neue Master Tool*; the
  settings' sentence has Kotlin's words, which are right once it takes that app's place.
- In the Kotlin APK's place it lends an empty folder until the data wall opens that folder: `neue-android/src/lent.rs` opens what the app opens.

**Not tried**: anything on Android. The Rust is type-checked for x86-64 Android with no SDK; the Java was compiled against stubs of
the calls it makes. What only a device says: that the Files app shows it, opens at it, and that a closed app answers.

# A take lost on a tablet (the same branch, by the lead's order of 24 December)

**The app's fault, and the walk's.** The walk has recorded a take since `669519e5b`, so its green run at `39a44602d` recorded none.
- **On a tablet the take was lost.** On a large screen Android 14 may turn an app that keeps to one way round (Present lies down) as
  it opens the camera, and stops and starts it to go with that (*camera compatibility*). The logs of both runs show it: the display
  turned to 270 degrees, the window 1600 by 1200, *stopped* and *started* within ten milliseconds, a second or two after *camera is
  open*. A stop ends a take, which is kept as it stands. The manifest now says no to both (`PROPERTY_CAMERA_COMPAT_ALLOW_FORCE_ROTATION`
  and `..._ALLOW_REFRESH`, Android's own way out, read by Android 14 and later). Kotlin's manifest does not say so; its take goes on
  with the app out of sight, but its window would be turned as well: found by reading, not tried.
- **On the phone the take was whole**: the walk read *finished* where the file leaves out what is as usual, and a video's name with a
  space in it. Both were put right in `fae51c124`, and the run at `2f3e2c70f` passed there.
- Not tried on Android: the next walk on the tablet says whether it holds.

# The Lounge's page over its limit (the same branch, by the lead's order of 24 December)

`a7d8cf092` stood on `5c349adf5` and is joined; `fd630d6eb` stands on `b44d8b3ed`, where the page was over again. Sent, in bytes:
8,636,275 on the first and 4,256,516 mended; 8,518,629 on the second and 4,332,135 mended. The limit is as it was.
- **What let it in, each alone enough**: Ai at the table minded at every input (`at_table::mind`); a right-click on Ai's face
  (`hands::menu` to `open_brain`, whose dialogs open all the others); *Write its effect* on a card at the table
  (`effects::asks::chose`). Each leads to `tools::Host`, and that to the World, the Mapper, Shootout and Present.
- **The test**: `neue-lanes/tests/guest_law.rs` reads the source. What the window calls at every input, its own methods gone through
  too, and every call that `shell/` and `pages/duel/` make by a path of Ai's or a workshop's, begins with the guard or is named there
  with what shuts it. It does not see a method of another's, nor a type made by its name: the size in CI still says that.
- **What no way of writing hides**: `cargo xtask guest` builds the page for a Linux desk with the constant true (`--cfg guests_alone`,
  in `target/guest`, 2.5 GB), counts what the linker kept by part of the app, and on a fault has the linker name the road
  (`--why-live`). Eight minutes the first time, two and a half after a change; `tools/rewrite/gate.sh` runs it. CI does not yet.
  A part may leave 40,000 bytes behind; a new part a friend does come to is added to `FRIENDS` there.
- **Not done: the modules left out whole by a feature.** The shell, the table and the holders name their types, so each such place
  would need a `cfg` or an empty stand-in, and both builds would have to be kept compiling. It would say no more than the linker does.
- A friend is not shown *Write its effect*: what draws it is read in `App::follow_rules`, which is shut to them.
- `tools/lounge/walk-rust.sh` passed here on the smaller page. `LOUNGE-PAGE.md` is the lead's, and does not name these parts yet.

# The Lounge's page on a friend's phone (the same branch, by the lead's order of 24 December)

B860 to B866 in `BUGS.md`. The worst was ours alone: on a phone the passcode could not be typed. A phone opens its keyboard only as a
field takes the keys in a tap, and ours had them since the page opened. A tap on a field now asks again (`View::told`), at the end
of the touch, which is what Safari takes for a tap.
- **The walk**: `tools/lounge/walk-phones.sh`, an iPhone 15 in WebKit and a Pixel 7 in Chromium against the host's own seat, by touch
  alone. `walk-rust.sh` and `walk.js` (Kotlin's) take `ENGINE=firefox` or `webkit`. **Here all of it ran in Chromium alone**: the
  other two are not on this machine, and Playwright's Firefox plays no phone.
- **What the page runs in**: Chrome and Edge 95, Firefox 100, Safari 15.2, by the WebAssembly it uses (exceptions of the older kind).
  Kotlin's asks for 119, 120 and 18.2. It uses no WebGL. What cannot run it is told so by a script in words the oldest reads.
- **Measured**: 22.5 s from nothing at 1.6 Mbit/s, with how much has come said meanwhile; the table drawn anew in 40 to 90 ms on a
  phone's screen with the processor held to a quarter. A page put away 60 s came back to its seat, one put away 200 s was told that
  the seat is free, both on the host's own clock (its timers stopped by hand, as headless Chromium freezes no page that is seen).
- **Not known until a real phone is held**: that the keyboard does open, the notch and the bar at the bottom, a chat app's own
  browser, and what a system does to a socket while the page is away.
- **The second round** (B881 to B885). At 1.5 Mbit/s and 300 ms the first visit takes 27.5 s, with its share said from the first second;
  the second 1.3 s and 1.2 KB, the cards now among what is not sent again. 28 MB of memory at the passcode, 72 with 14,000 made-up
  cards. Too little of it is said at the start; later the page says that it stopped and that the seat is kept.
- **A page and a door of two versions**: both apps speak protocol 2, so a page left open over the switch goes on. Another number is
  refused in words, and *Join again* then reloads. A page is always asked for anew, so its files are never two versions' but in the
  moment of an update, which ends in "could not start" and a reload. Kotlin's page at Rust's door was not tried.
- **A phone that slept** may not know its connection is gone: a page whose clock leapt more than 90 seconds joins again by itself.
- **What reviewer C found in it**: a friend whose line went for two seconds was told of three minutes. It is said now by the wall's
  clock alone, of a duel's seat, in a room that is still there. The tries are counted by that clock too, not by their pauses.

# A long evening at the Lounge (the same branch, by the lead's order of 25 December)

`tools/lounge/evening.py` runs the real program with its clocks hurried (`tools/rewrite/walk_clock.c`), and `friends.js` eight pages in
real browsers. It needs xvfb, openbox, xdotool, imagemagick, a C compiler and Playwright; `rust-lounge-evening.yml` runs it by hand.

    evening.py --rust rust/target/release/neue-preview --hours 3 --faster 20 [--engines chromium] [--show] [--keep <folder>]

- **The program must hold the page**: `tools/lounge/page.sh`, then `NEUE_LOUNGE_PAGE=… cargo build --release -p neue-app`.
- **The host's half is clicked**, where `desk_tree` says a button stands. It runs on Kotlin's app too, at its own pace alone (`--faster 1
  --kotlin <a file with its class path>`, made as `operator-walk.sh` makes it, with a folder in front that holds `lounge/`, the page).
  Its duels are played with either page.
- **The two hosts differ** in one thing seen: closed kindly, Rust tells every friend that kai closed the Lounge, and Kotlin says nothing.
- **What it found**: B910, B911 and B913, mended; B912, mended in both apps; and B914, mended in Kotlin.
- **Secrecy, three ways.** Every message a page is sent and every picture it asks for is checked card by card: each card has one owner, who
  says when it lay face-up. The third is the page's memory. Every page has the whole card list, so a number of it is left wherever that
  memory is used again, and one means nothing. Three unseen cards of the deck now played are a fault. The two watchers who may see
  both hands show that a hand is found when it is there: about 28 cards each time.
- **Seen, and left**: a duel that was on as the app was closed or ended is gone, with no record. A move typed while the line is down is lost,
  not made later. Near the end of Ai's day the lobby says that the day is spent while Ai is still being asked, and then that it is
  not, since a question counts by its size until it is answered; both apps do.
- **Not known**: Firefox and WebKit (this machine has Chromium alone), and a phone's own way of sleeping: here its timers are held and its
  connection cut by hand.
- **Kotlin's app for an hour at real speed**, with Rust's page: 25 duels ended, 25 written down, and one unseen card's number left in a page's memory (three is a fault). Two pages
  held 48 MB at its middle, where they hold 33 with Rust's app. The same page given 6,000 made-up updates stayed at 22 MB, so
  messages alone do not fill it; why the two hosts differ is not known.

# A duel on a phone lying down, and small faults (B338, B616, B618, B704, B863, B864, B883)

- **Where the log is** is one question of the layout, `logPlace`: beside the table, a tab, or a drawer. The bar's Log and the Table menu ask
  it, so a new way to the log asks it too. Where both stand beside the table neither is offered: they did nothing there.
- **What stands over the table** takes its edges from `overTable`. The opening roll does.
- **Words for a hand** are `HandWords`: no key is named without a keyboard. The Lounge's page counts a coarse pointer as none.
- **A part no version knows** is passed over by `json::parse_skipping`, which marks it. A reader of JSON's own tree, and any class that
  knows the key, refuses it. Kotlin's answers are in `kotlinx-typed`.
- **Left**: larger cards on a phone lying down (B704) need another table, not a mend.

# The app opened twice, in Kotlin (B24)

- **A second start** finds the running app by `<data>/neue.open` (a port of this computer, a word and the version), written after the lock is
  held and gone as the closing begins. A new way of closing the app calls `SecondStart.stop()` first, or an update's new build may leave.
  Windows may show the window without giving it the keys: not tried there, nor on a Mac.
- B407, B410 and B419 were mended on `rust-work/r78a` already (8326122e6, 789d03a7f), and nothing was done to them here. B9 is mended here, and not as in 81abaa9b7: what another app hands over is taken once (`HandedOver`), and the newer of two intents is
  the one read again. `MainActivity` was not compiled here.
- **The studio's pictures of the duel** were drawn again where the mends changed them (twelve, with the phone's opening beside them). A
  change to what the duel's page shows wants `duel_shots` run, and `tools/rust/page_shots.py duel --only …` where it differs. The `menu`
  shot's picture is the file it names `menu-mouse0.png`.
- **Before a word that a batch is ready**: clippy of the whole workspace, `coverage`, the pins, and the picture tests of the pages touched. This
  one was called ready without the last two, and a function taken out of the core had a reader in `neue-ai`.

# A question on a phone lying down (B998)

- **It stands in the card's column**, not on an edge: a sheet as wide as the window left no table to tap. The cards are as large with that
  column as without it, so where it is put away the table moves aside for as long as something is asked. Upright nothing changed.
- The pictures are `shortcut-lying-place`, `-pick2` and `-target`, at 740 by 360 dp.

# Drafts asked about, and two faults of the Lounge (B328, B213, B214)

- **A dialog that is written in** asks before it lets a draft go, and shows nothing but the question while it does: a field left standing would
  be written in unseen. In Rust the two ways on are `letting_go`.
- **Left as they are**: B26, B27 and B28 need an Android device or its emulator's log, and this machine has neither. B173 and B187 are r713's,
  mended there (0ce5f407c).

# A question at any size of letters, and over the keyboard (B1060, B1061, B1067)

- **On a phone only the buttons stand still**: the question and what it asks scroll as one. Held at 640 and 740 by 360 dp, letters 1 to 2.6.
- **A column is made** where the cards leave none (`column` of the layout), lying down alone. It is asked in `duel-layout`.
- **The keyboard**: `Page::typing` makes a page shorter, and the table would be laid out again. A part that makes room by itself says so in
  `typing_over`: its field is brought into sight and the page keeps its size. The shell follows the field again when its box changes size.
- **Kotlin's half on the emulator** is `QuestionWalkTest` beside `NeueSmokeTest`: Declare with Android's letters at 2.0 and the keyboard up, lying
  down, typed in, then upright, photographed as `question-*.png`. Its first run (c32ef5a17) found
  the field with no room: Android's keyboard takes 686 of 1080 pixels lying down, and the Rust test had taken half. A test of a keyboard on
  a phone lying down takes that much.

# A friend's first evening in the Lounge, and searching one's own Deck (B1095)

- **Walked** in Chromium with two friends, a phone of 360 by 640 and a desk of 1366 by 768. From the first press to the table: 8 presses on
  the phone and 7 at the desk; 30 and 16 for the evening. Where they stopped is mended, each with its row in BUGS.
- **`Wire.Look` and `Update.deck`** (`OpenDeck`): a guest's Deck is told while it lies open on their screen, or while a line that names a
  card in it stands. On the guest's table those cards are `DuelMirror.nameRef`s in the order of their names, so nothing may read the top of
  that Deck off it (`OPEN`). `Intent.deck` goes with a move, since a name is read by the list its player saw. A card named is moved
  before anything else is done with it: a reveal where it lies would send its place.
- **A message that names a card does nothing else inside that Deck** (`ONE_AT_A_TIME`), but for its top and its bottom: a card put at a place, or
  another moved or shown by its place, would tell where the named one lay. A new way of naming a card in a Deck keeps to that.
- **Another build**: a message it does not know is passed by. A host says `looks` in its Welcome; a guest of one that does not say it asks
  nothing, and tells its player why the cards are backs.
- **The log says nothing** of a guest who opens their Deck, as at one computer: they are shown no order. The host's own look is still said,
  and the Deck shuffled after it.
- **Kotlin's browser page was not compiled here** (one of its libraries cannot be fetched): `GuestApp.kt` and `DecksPage.kt` want CI's `web` job.
- **Not mended**: a guest never has the chip that applies a battle's damage, in either app. Their table has no log to read the attack from,
  so the host would have to send it: a new part of the table, for after the switch.
- **Taste, for after the switch**: ready alone, nothing says that the duel starts once both are. A deck brought while seated takes two presses to
  use. On a phone no Undo is drawn, whose turn it is is only a name in Medium, and a monster shows no ATK or DEF. Delete wraps to a line of
  its own under a deck. The row that says a player is away has "Online" beside it. A line of one letter in the log (`/e`) is read as a card's name, and with
  the Deck searched it takes the first card that begins so out of it; Ctrl Z takes it back. A match's last game says "wins the duel", and
  the match's score only in the log.
- **Walked on 25 December** in Chromium, the Rust page, three friends (a phone, a desk, and a phone that only watches): two decks built by
  hand on the page and played, a best of three with siding on both, the loser's choice, and a watcher from the door to the match's end.
  Its faults are B1144 to B1149, mended. A watcher's page that was reloaded comes back to the table.
- **Not walked**: WebKit and Firefox; Kotlin's page, which cannot be built here.

## The week of the switch, as a friend in the Lounge sees it (26 December)

Walked in Chromium at one address and one data folder: Kotlin's host with the page out of neue-v1.3.6's own installer, then the Rust host, then
Kotlin's again. The Kotlin host was this branch's, not 1.3.6's own.

| | Kotlin's page, the Rust app opens | The Rust page, Kotlin's app opens |
|---|---|---|
| kai's app closes | "kai closed the Lounge" and *Join again*, nothing of a hand left on the screen; ended by force, "Reconnecting…" | The same words; not ended by force there |
| It opens again | *Join again* now says to reload and type the passcode | *Join again* asks for the passcode in the page |
| Name and decks kept | There, under the token the browser kept | There |
| A duel under way | Over for its players; the host keeps it, as at any closing | The same |
| A deck half built | Lost as the Lounge closes: 1.3.6's page lets go of it. Kotlin's page since then holds it | Still open, as it was left |
| A reload | Always brings the page of the app that is there, and cures all of it | The same |

- **For kai to know before the switch**: a friend building a deck saves it first; everybody types the passcode once more.
- Nothing hidden was shown and nobody came in without the passcode. An old page that is let in, by the passcode typed in another tab, plays.
- `LOUNGE_DIR` and `LOUNGE_STOP` (`neue-app/src/lounge/browser.rs`) let another walk go on from a folder. Kotlin's side was a throwaway copy of
  `LoungeBrowserHarness` with the same two, not kept.
- **Not walked**: through Cloudflare's tunnel; a page asleep over the switch itself; WebKit and Firefox.
- `Web.kt` can be compiled here after all, alone, with `kotlin-compiler-embeddable`'s `K2JSCompiler -Xwasm` against the browser library in
  Gradle's cache: its file chooser was run so in Chromium. `DecksPage.kt` and `GuestApp.kt` need Compose's and wait for CI.

## A phone that sleeps in a Lounge duel (26 December)

Walked in Chromium at both hosts, with the Rust page and the page of neue-v1.3.6: the page's script stopped (the debugger's pause) and its line
carrying nothing, for 20 seconds, 2 minutes and 4; then awake, *D* pressed at once, and the line back a second and a half later.
`Page.setWebLifecycleState` does not stop a page's timers in this Chromium, so it is no sleep. Both hosts gave the same in every case.

| Asleep | The other player reads | The sleeper, on the Rust page | On 1.3.6's page | The draw |
|---|---|---|---|---|
| 20 s | Nothing: the line is not known to be down | The table goes on | The same | Made once |
| 2 min | "Ben is away: the seat waits for them" | "Reconnecting…", the seat, "What you did last did not reach kai's computer" | The seat, and nothing said | Never made; can be made again (on 1.3.6's page only after another move, or a reload) |
| 4 min | "The other player has left: the seat is free" | The Lobby: "You were away longer than a seat is kept…" | The Lobby, and "That is on its way" | Never made |

- A host lets go of a dead line after 40 seconds and keeps the seat three minutes from then, so a phone has between three and four.
- A lost move is told and never sent again by itself: after minutes the table may be another.
- 1.3.6's page showed most of a hand's pictures blank here, at both hosts and before any sleep; the Rust page did not. Not looked into: made-up
  pictures of 700 bytes, in a browser with no graphics card.
- **Not walked**: a real phone, whose system may end the page altogether; that is a reload, which comes back to the seat.

**A move that arrived, whose answer alone was lost** (the lead's question): told apart by the number the host keeps of each member, never
by the table, so an undo or an ended turn since changes nothing. One that was *refused* was silent till now: the table carries why
(`Wire.Update.unmade`, which 1.3.6 passes over), and the page says it once.

## kai's lid shut with friends at the table (26 December)

Walked in Chromium at both hosts with four friends at two tables, three on the Rust page and one on 1.3.6's: the host's process stopped
(`SIGSTOP`), every line cut at the page and answered 530 as an edge does, the host's own ends of them closed as it goes on.

| The lid shut | Before (Rust's host alone) | Now (both hosts) |
|---|---|---|
| 20 s | Everyone back in their seat by themselves | The same |
| 3 min, a friend away a minute before | That friend's seat was free as the lid opened | It is held three minutes from then, and they are in it again |
| 10 min | Every page stood at "Join again"; unpressed for three minutes, the seat was lost | The Rust page says that it keeps trying and is back within 15 seconds; 1.3.6's must be pressed |

- The host reads its own clock: 30 seconds without a tick (Rust ticks every 5, Kotlin every 15) and it slept. Whoever was away is away from
  now on, and a game's end that stands to be taken back stands anew. A window that hangs for as long is taken for a sleep too, which only
  holds a seat longer.
- Less than those 30 seconds is counted as ever: at most half a minute of three.
- The page knocks every 15 seconds for an hour after it gave up. *Join again* stays beside it.
- **Not walked**: a real lid, Windows' own sleep, and cloudflared laying its line again, which adds to the time it takes to be back.
  `GuestApp.kt` is not compiled here: the web job has to run on it.

## The Lounge on a phone's line (26 December)

Two whole games at once, four friends on the Rust page, at both hosts, through a proxy of mine: 400 ms each way, and one packet in ten
comes only after TCP's own wait of a second, doubled for each further loss, with what follows held up behind it (no `tc` here). Every
key and button was pressed again a quarter of a second later. 82 moves were answered: half within 0.8 seconds, nine in ten within 1.8, the
longest after 4.6.

- **While nothing comes** a friend sees nothing at all: the table stands as it was, and *Online* beside it. Pressing again says "That is on
  its way: the table has not answered yet". Left as it is: a sign of its own is a page drawn anew, and the lead's to decide. My pick would be
  those same words by themselves once something has waited for two seconds.
- **Pressed twice, made once**, now after anything pressed between too. *Respond* and *Pass* are one answer: the first.
- **The time to respond** is counted on the page of whoever responds, from the moment they are told, so a slow line takes none of it, and
  no friend in a browser has any (*Pass by myself after* is set in the app alone). What did run out is mended.
- **An undo** asked over it comes back; with it the other player's *Respond* or *Pass*, which stood in the way of every one.
- An app or a page of before still sends both answers; a host of now refuses the second ("The table moved on while that was on its way").

## One house, and an address that changes (26 December)

Walked at both hosts through a proxy that names each visitor's address as the tunnel does.

- **Two friends behind one address** play as any two do. The seat goes by the token in each browser and the door by its cookie, never by
  the address, and a line that is open is throttled by nobody else's.
- What they do share is the passcode's wait: five wrong tries are free, the sixth makes everyone at that address who is not yet in wait
  half a minute, with the right passcode too ("Too many wrong passcodes: wait a little and try again"). Another address comes in
  meanwhile, and whoever is in already notices nothing. Meant so, and left. One IPv6 house is one address (its /64).
- Rust's door holds 64 lines of one address that are let in, and 64 that are not; a browser needs one, and a few more as pictures come.
- **An address that changes** asks for no passcode and no name: the same cookie, the same token, the same seat. Most browsers end the line
  as the network changes. One that does not left the page at a dead table: mended, see BUGS.md. The page finds out within 35 seconds, and
  the host lets go of the old line after 40, so the other player may read nothing of it at all.
- **Not walked**: a real phone leaving a real Wi-Fi, and Safari, which is said to keep such a line open the longest.

## A friend's move while kai's window works (26 December)

How long the host takes to answer one message, on four cores, the network left out. A test of mine that is not kept; the debug build.

| At Rust's host | Half within | Nine in ten | The longest |
|---|---|---|---|
| Nothing else | 4 ms | 5 ms | 8 ms |
| A Mapper run of hands (every written card) | 7 ms | 10 ms | 13 ms |
| The same, and eight threads more that never rest | 7 ms | 13 ms | 27 ms |
| A run of five hands to its end, its library written | 8 ms | 10 ms | 18 ms |

| At Kotlin's host, over its real door | Half within | The longest |
|---|---|---|
| Nothing else | 7 ms | 12 ms |
| Three of the pool's four threads busy, as a Mapper run keeps them | 9 ms | 17 ms |
| All four, or more | Before: no answer at all. Now 7 ms | Now 18 ms |

- A Mapper run takes every core but one, and so does a goldfish: the two together fill the pool that all of Kotlin's `Dispatchers.Default`
  shares. Whatever else of the Kotlin app stands on it waits then too; only the Lounge's door was taken out.
- A swarm is the network's and not the cores': its agents wait for their providers. Read, not run.
- **Not measured**: the window's own painting beside it, and a computer short of memory.

## The evenings again, on the lead's base c93e80b3c (26 December)

- `evening.py` and the three walks did not catch the page's line any more since the page asks at `/ws?asks`: no line would have dropped
  there, and no phone slept. Mended; its two phones now have a phone's line as well (400 ms each way, one message in ten late by a
  second or more), hurried with the hours.
- Run here with Chromium alone: one hour ten times as fast with five duels at the one table, and three hours twenty times as fast with
  twenty. Both went well: the tunnel ended twice, the app was closed and was killed in the middle of duels, phones slept for 4 and 10
  minutes. 9 and 26 duels ended and as many were written down; the app held at most 33 MB in the first; nobody was sent a card that
  was not theirs to see, nor asked for its picture.
- Firefox and WebKit are the workflow's to run.

## An evening with the bounds in it, at both hosts (26 December, on the lead's base 6121d3437)

- `evening.py` watches for every bound now: whatever a friend is told of one, or refused with 413, 429 or 503, is a fault, and at the end
  it says how near the evening came to each. Whoever loses says something after each duel (a joined face, a toned hand, Hebrew,
  accents), and it has to arrive whole. After the evening the app is closed and opened again, twenty hours later by the Rust app's
  clock: Rin and Ash come back to the same names and the same Decks, and play with them.
- **Nobody met a bound**, at either host: 10 new guests in the busiest hour of the 20 let in, 13 duels of the 60 kept, 103 moves of the
  10,000 taken.
- Rust's host, an hour and a half ten times as fast, on the base before (c5d547556): 16 duels ended and 16 written down. An hour of
  it on 6121d3437: 13 and 13, and it went well. Kotlin's host, one real hour on 6121d3437 with the page of the last release: 10 ended and 10 written down,
  everybody in again after it was closed and after it was ended by force. That run ended with one fault, the script's own: it asked for a
  table that was still on its way to a slow phone, and the table's later duels were not played. It waits now; Kotlin's hour was not
  played again after that.
- The bounds and the sleeping host beside one another: read through in `host.rs` and `LoungeHost.kt`, and one more test in each. A
  Lounge that is full lets nobody go for the hours the computer slept: who was away is away from now on, and has their minute again.
- A page of before, as Kotlin's last release has it, is told to be loaded anew once the app was opened again, and asks for the passcode and
  the name then. The script does as it is told now.
- **Not seen**: Kotlin's new page (the `web` job's to build), Firefox and WebKit (the workflow's), a real tunnel. A hundred people at the
  door is not an evening and was not tried; the bounds themselves are held by their own tests.

# A table with other people, and what else its host does (26 December, on the lead's base 0357a9490)

Read through both apps: `Duels.kt` and its parts, `DuelNetTable.kt`, `LoungeClient.kt`, `LoungeCenter.kt`, `SearchSeat.kt`, `DuelMatches.kt`, the
page's effects, and in Rust `duels.rs`, `net.rs`, `room.rs`, `combos.rs`, `with_ai.rs`, `search_seat.rs`, `matches.rs`, `replays.rs`, `center.rs`.

- Mended: B1308, B1309, B1310, B1321, B1322.
- **Holds, by reading**: another page and back (the network is heard whatever page is on show); a puzzle and *Solve this turn* are refused
  at a table of two; Ai vs Ai does not begin there; a Deck sided or saved is not the one at the table, which was copied as they sat
  down; a sync never brings a duel in play; a backup is not put back while a table is open; a duel over the local network is in its file
  after a crash, and stands at the host's seat when it is read back.
- **Left**: the duels in the Lounge's rooms are only in memory, so an app that crashes or is ended by force loses them, in both apps. They
  would need a file each as they are played.
- **Not seen**: a phone that is locked while it hosts for another device, and two real devices.

# A phone that hosts a table and is locked, and the app closed with duels on (26 December)

By reading, and in a test as far as a test goes. No phone was used: what Android does here is from its documentation.

- **The screen went out by itself** while the other player was thinking (B1340). Mended in both apps: it stays on at an open table, for the
  host and for the guest, until the game is over or the table is left.
- **Locked by hand, or another app opened**: nothing holds the app awake for a table, as Ai's work does. For the first minutes the app
  hears and answers as before. Later Android may stop its network, or stop it altogether.
  - *What the other player is told*: Rust's guest is told after 25 seconds without an answer that the table closed, to join again with the
    same code, and that the last move may not have arrived. If the phone's system still answers for an app that stands still, the guest
    reads *Online*, and a second move is answered with "That is on its way". Kotlin's guest is told only once something is sent.
  - *Unlocked*: the seat, the code and the duel stand. The host reads that the other player left and can join again with the same code. On
    another Wi-Fi address that code leads nowhere.
  - *A move made in between*: if the line held it is made once, on waking. If not, it was never made: the guest makes it again. Tests:
    `aHostThatSlept`, `a_host_that_slept`.
  - *The app ended by Android meanwhile*: the duel is kept, and nobody can go on with it (B1341).
- **Left**: holding the app awake while a table is open, as for Ai's work, with its notice. That is a page's worth and not a mend.
- `tools/lounge/evening.py` closes the app, and ends it by force, with duels under way at two tables, held there until it has gone.
  Closed: both are among the replays, and every friend is told, at Rust's host. Ended by force: both are lost (LATER, 60).

# Paused here (26 December, 17:55 UTC)

- Everything is pushed; nothing is half done in the code.
- **Kotlin's evening** was stopped after half an hour of its hour. By then the app had been closed with duels under way at two tables:
  both were among the replays, and every friend was told. Not reached: ended by force, the evening's end and the next day.
- **To look at**: one fault in it, at 0:17 as the tunnel ended: "never saw Mira's `e h1 s4` done". Likely the script's, since the line
  went as it was typed; not looked into.
- **Next**: that evening to its end. Rust's was played through; the last mend of the script (a word said again where the line went) was
  not played after.
- **Then**: read hunt/duel's B1338 and B1339, its `saveSending` and `flushNow`, and the seat of a new duel, when they come. What is left of
  the seam goes over its join.
- B1340 in `MainActivity.kt` was not compiled here: the job that builds the APK has to.

# On the line of 5dc23857d (28 December)

- **Rust's evening** with the mended script, an hour and twelve minutes ten times as fast: it went well. Closed with duels under way at two
  tables: both among the replays. Ended by force: both lost (LATER, 60). The next day: everybody's names and decks. 13 ended, 13 written down.
- **The fault at 0:17** was the script's. It typed before Kotlin's box stood, and the letters were the table's own keys: *end* went to the
  next phase and drew a card, as the replay kept of it shows. It waits for the box now, and after a tunnel for everybody's page.
- **Read**: the seat come back to after a room (B1338), sitting across from Ai (B1339), `saveSending`, `flushNow`, how much waits for each
  player, a Deck laid open before a duel. Nothing found. One more test: Ai given the seat while its player was in a room.
- **Kotlin's evening** at its own pace, an hour and a half to its end, with the page of neue-v1.3.7. Closed with duels under way at two
  tables: both among the replays, and everybody told. Ended by force: both lost (LATER, 60). 12 ended, 12 written down, and the next day
  names and decks were there. It wrote down two faults:
  - *Lee was never told that the Lounge closed* was the script's: a phone's line brings it some seconds late. It waits for that now.
  - A move said as the tunnel fell was "on its way" ever after: B1199, which the published page still has and this line mended.
- **A fault of Kotlin's Lounge page, in 1.3.7 and on the line**: every second press of `/` did nothing, and what was typed after it was the
  table's own keys: *draw* drew a card, *end* went to the next phase and drew one. This is also what the fault at 0:17 was, not a slow page.
  The key opens the box and comes up in the box's own field; the table, which was not told, took it for held. Seen in Chromium with the key
  held for 90 ms: every second time at one player's page, never at the other's, whose key was handed on to the table. Mended: the browser
  says itself whether a key repeats, as the Rust page has always asked it. The page cannot be compiled here (two libraries of its web build
  are not in this machine's store), so `GuestApp.kt` and `Web.kt` wait for CI's `web` job. It has no number yet.

# The phones' walk taps by a table (29 December)

- `tools/lounge/walk-phone.js` has one table of places, `PLACES`: the page's own name for what is tapped, the page's width, x and y. It taps
  by name alone. `the_phones_walk_taps_what_it_means` (`neue-pages/tests/lounge_guest.rs`) reads the table and goes the same way on a page of
  393 by 659 and of 412 by 839, then lying down: what stands at each place, and 6 dp to each side of it, must be what is meant.
- Seen failing with *Log* 44 lower upright, and with the log's tab 44 lower lying down. It takes half a second.
- It found one place about to go: *Paste* and *Add* on the wider phone were tapped 4 dp inside their upper edge. The words over them take three
  lines there too. Both are tapped in the middle now.
- Walked in Chromium as both phones, with the page built from this tree: all of it held. Not walked in WebKit, which is not on this machine.

# LATER 60: the Lounge's rooms through a crash (31 December). The form

- **What is kept**: each room with a duel on, or between the games of a match, in a file of its own, `lounge/rooms/<room>.room`: the room (its
  name, seats, score, who has watched), the names of who sits there, the match's decks, the duel's record as a replay has it, and whether its
  result is written down. No token, no chat, nothing of Ai's talk. Sealed, with its key among the app's keys. A room without a duel is not kept.
- **When**: after every change, by the writer that keeps the duel in play (`Saves`), away from the window: one at a time, the newest last. So a crash
  loses the moves of the moment. A replay is kept before the room it came from is taken away.
- **The key** is of one opening of the Lounge. Those of before stay beside it until every room found is written anew; closed, none is left.
- **Whose**: this device's alone. `lounge/` is in no sync and no backup already. The copy made before the switch leaves the rooms out, the operator
  opens none, and none is lent.
- **Gone** with the duel: ended, put away, the room closed, the Lounge closed as a person closes it.
- **At the next opening** of the Lounge, before anybody is let in: each room stands again, its players away and their seats held for fifteen
  minutes. A friend's page knocks by itself; they type the passcode and come back to their seat by their token, which `members.json` knows by
  its hash. A computer that sleeps meanwhile begins the fifteen anew for whoever is not back yet. The room's log says that the app was opened again and
  when the duel was last kept, by the host's clock. A seat whose guest is known no more is empty.
- **Ai at a seat** moves again only once somebody of the room is back: nothing is spent on an empty room.
- **Not taken up**: a room last written over twelve hours ago, or whose duel does not fold. Its duel goes among the replays, its result, if it had
  ended, among the records, and the person is told. A file that does not read is left as it is, and that is said.
- **The rules** are `neue-core`'s (`duel/lounge/room_kept.rs`), tested without a file; the files are `neue-pages/src/lounge/host/kept.rs`.

# The Lounge, in Rust alone (31 December). For reviewer C

- **Nobody is kai who did not say so** (LATER 65): a new home has no name for its host, and the setup's Lounge step asks for one; whoever gave none is
  "Host" in a list and "the host" in a sentence. A stored document without a name goes on as "kai". Everything a friend reads names the host.
- `lounge_pins`' `a_page_that_is_not_let_in_asks_for_the_passcode_again` compares with Kotlin's own source: it reads our words with "kai" for "the host".
- **An attack at a room's table** (LATER 38) offers what it comes to, as at one's own. Each side's box does its own life points and monsters, so nothing
  is done twice; a face-down target gives none. Between two devices without the Lounge there is still none.
- **A move without its answer for two seconds** (LATER 44) is said to be on its way, until it is answered or the line goes.
- **How much of the other player's moves waits** (IMPROVEMENTS 121) is chosen in the room by whoever sits there, and told to the host alone. On a phone
  the fourth choice would have no width, so they wrap there, and since B1470 in New duel too.
- **Who has been at the Lounge** (IMPROVEMENTS 120): Settings, *Lounge hosting*, Guests. Let go of by two presses, decks and all, open or closed.
  `members.json` has `at` beside each, which older versions pass over and write back without.
- **Found on the way**: a step of the setup was met as far down as the one before it was scrolled.
- **The evening** (`tools/lounge/evening.py`) asks for both tables back after a forced end, with the same players, to the last move.

# Where this stands (31 December, 11:45 UTC)

- **Done**: LATER 60, 65, 38 and 44, IMPROVEMENTS 121 and 120, and a step of the setup met from its top. Rust alone; nothing in `app/`.
- **Whose yes**: reviewer C's to everything from f2649309d2 up to and with a62c6c771a. And to the choices wrapping in the room alone, and to
  the kept answers, 200d9f2b3f, which go with the switch and not before: the lanes `duel-host`, `lounge-rules`, `match-prompt`, and three pictures of the setup's step.
- **Run**: the pages' lounge, duel, settings, setup and picture tests; the lanes' coverage, pins, stale and hidden tests; whole parity green.
  Seventeen planted mistakes, each caught by the test meant for it. The page is 4,496,616 bytes as sent, of 5,000,000.
- **Not run**: Windows, Mac, Android.
- **The evening** with a forced end once more, on 200d9f2b3f, in Chromium: it went well, with both tables gone on with. In all three browsers it runs
  on GitHub's machine: 52899833090 was red with four faults of one cause, the script's. It asked a phone that slept past its seat's time for its table, so
  the app was never closed at 1:35, no page was loaded anew, and three lived through twenty duels instead of eleven: from 28 MB to 58, over the
  script's bound. Mended. The two tables were gone on with after the forced end there too, with friends in all three browsers.
- **How a page grows**: it keeps the words it set lately, some 20 KB a line and a thousand or two of them (`neue-kit`'s `set.rs` and Skia's own), so
  about 20 MB more over an evening of new decks, and then no more (6,000 lines set: all of it by the first 2,000). No leak found. `--stays` leaves the
  app open to the end and says how each page grew; its bound is not asked there.
- **What the evening's friends meet now**: both tables after a forced end, a battle settled by each side for itself (at the desk by the box's first line,
  which offers it at a room's table since 6b0aa4dd14; on a phone typed). The phones' walk chooses that every move waits. Not met there: the guests' list,
  which `a_guest_is_let_go_of_from_the_settings` has with ten friends at a real door.
- **The evening's own checks** (reviewer C's mends): each look into a page's memory lays five numbers there first and has to find them, and every hand the
  page may see; a hand is looked for at the first turn too, and all of its unseen cards are a hand, however few. A page is known by where a number stood
  at rest, not by how often. A table that breaks off for any reason, a duel not played and a part never seen are faults. Planted: a leaked hand, a memory
  that cannot be read, a broken table, battles left out: each falls by its own check. Not seen by any look: a card told in another way than its nine digits.
- **The walk** asks the host's answer, not the page's: the hand's count, the field and the turn.
- **At the join**: hunt/duel moves the siding strip out of `lounge/lobby.rs` to `lounge/sides.rs`; both touch `net.rs` and `duels.rs`.
- **B1470**: every choice of what waits has its place in New duel now, wrapped where the width ends. Its four pictures are 96d4f7c155, alone.
  *The Lounge* is not in *Where* on them, only because the test's app has no Lounge to open; kai's shows it, as the old pictures did.
- **Two commits of kept answers**, for the switch and not before: 200d9f2b3f and 96d4f7c155. What lies between moves none.
- **Whose yes, to the end**: reviewer C's, to everything up to and with 3abbe87730.
- **GitHub's evening** at 3abbe87730, in Chromium, Firefox and WebKit, three hours: green (52953605337). 25 duels, 25 written down, both tables gone on
  with after the forced end, the next day whole; hidden cards' numbers 2.5 in a thousand looks, those of cards dealt to nobody 3.0.
- **Next**: `rust.yml`'s Lounge job on this branch, which the lead starts: the phones' walk has parts that WebKit and Firefox have not run. Nothing is half done.

# The page on a phone with Safari 15 (B1473, 31 December)

- **The fault**: `page.js` called `AbortSignal.timeout`, of Safari 16 and Chrome 103, as the passcode was sent, and the page stopped. No iPhone 6s, 7 or
  first SE can have a newer Safari than 15. Seen in Chromium with what came after 15.2 taken away; not on such a phone. The compiled part uses nothing
  newer than 15.2 (its instructions counted), nor does its script.
- **By reading, the rest of it**: the module is asked for once more and read whole where it cannot be read as it comes; the chooser and a saved file
  wait for the end of the touch, which is what Safari takes for a tap, as the keyboard did already; a saved deck is there for ten minutes, for an iPhone
  asks first; a phone's chooser offers every file, since it would show a `.ydk` in grey; the key that ends a word written by its sound is not ours.
- **Nothing to mend found in**: the canvas (no OffscreenCanvas or WebGL; an iPad's is 5.6 million pixels of the 16.7 Safari allows), sound (the page has
  none), the soft keyboard and `visualViewport`, sockets closed in sleep (`slept`, `pageshow`).
- **The walk** (`tools/lounge/walk-phones.sh`) has four phones: an iPhone 15 and an iPhone 7 in WebKit, the second without what is newer than 15.2, and
  a Pixel 7 in Chromium and in Firefox. New in it: the chooser, a saved deck, a card carried by a finger, a draw, the turn's end, and half a minute
  without a network. All of it passed here in Chromium. `rust.yml` needs no new line. In Firefox and WebKit the new parts are not run yet.
- **One thing to know**: after half a minute without a network the page tries every fifteen seconds, or at once when it is looked at.

# B1474: a friend whom Safari forgot (31 December). Built, with reviewer C's four changes to the form

- **What happens**: Safari, on iPhone, iPad and Mac, deletes everything a site's script kept once seven days of using it pass without a visit
  (webkit.org/tracking-prevention). The page keeps the friend's token so. They come back as somebody new, and their decks at the host are out of reach.
- **The way out**: the door itself sets the same token as a cookie, which that rule leaves alone. The page's own copy stays, and goes first.
- **Set**: once somebody is in, the page sends its token to `POST /api/keep`; the door answers with the cookie and keeps nothing. Only from a browser that
  has shown the passcode, only as JSON of 128 bytes at the most, only with this door's own `Origin`, and only what is written as our tokens are, since
  it goes into a line of the answer's head.
- **What it is**: `lounge_me`, and through the tunnel `__Host-lounge_me`, which no other site of the domain can set; `HttpOnly`; `SameSite=Strict`; this host alone, with no `Domain`; `Secure` through
  the tunnel, as the passcode's is; ninety days from the last visit.
- **Read** in one place: as a socket is opened, the door hands it to the Lounge beside the connection. It counts only where the page's own hello has no
  token. `/api/me` says whether the host knows whoever it names (`X-Lounge-Known`), never who: known, no name is asked, and theirs comes from the host;
  unknown, it is, and the next `/api/keep` writes the new token over the old. A hello with neither a known token nor a name is refused.
- **A stolen one** gives what the token gives now: that friend's seat, name and decks, and only behind the passcode. It is no harder to steal than today's,
  since the welcome hands the token to the page as before, only longer lived. The host's list keeps its hash alone, as now. It is in no log.
- **At a changed passcode** nothing of it changes: everybody types the new one, and is who they were. That is so today.
- **Gone**: let go of from the host's list, its hash is gone and it names nobody. A Lounge closed for good cannot tell
  a browser anything: the cookie means nothing by then, and goes after its ninety days, or with the site's data.
- **A page of before** never sends its token, and an app of before has no `/api/keep`: both go on as they are. Kotlin's app is not changed.
- **Tests**: the door's (who may ask, the cookie's words, plain on the local network); the Lounge's (a hello without a token but with a cookie, one with
  both, one nobody knows, one let go of); the page's (no name asked, at a changed passcode too); and the phones' walk, with the page's storage emptied
  between two visits. Eight planted mistakes, each caught. The page is 4,496,079 bytes as sent. In Safari itself it is not tried: nothing here can wait
  its seven days.
- **For `docs/release/privacy.md`** (the lead's): "A friend's browser keeps a cookie that says the passcode was given, for thirty days; a number the
  host's computer knows them by, in the page's storage and in a cookie, for ninety days after their last visit; their nickname; and how they like the
  table. Only the host's computer is sent them. Clearing the site's data takes them away, and the host can let a guest go."

# The Lounge under what the internet does (31 December, on the joined tree at 3903b9609f). For reviewer C

- **LATER 47 is done already** in the joined tree (1041e36f83 and four after it): nothing made here.
- **How it was looked for**: `tools/lounge/bad-line.sh`, a line of its own between the browser and the door, which is slow, or dies without a word to
  either end and comes back as another one. Playwright's own ways cut a socket and say so, which hid what follows. Kotlin's page has not been looked at for it.
- **Found and mended**: (1) a socket that never opens was waited for as long as the browser does: a line that was back had not been found after three
  minutes, with the seat gone; now in 5 s. (2) The silence of the dead line was counted as the new one's own, so on a slow line it was shut as it opened. (3) The
  cards, the pictures, who one is and the page's own bytes were asked for with no end; six pictures that hang hold up everything else. Now 20 or 30 s
  without anything, and the page's bytes are asked for five times. (4) A page never told who is there went on with a button alone; now it asks again by itself.
  (5) An older tab that still tried took the Lounge from the newer one; tabs of one browser tell each other now.
- **Fine as it is**: a line of 100 KB a second, a second late each way (in after 75 s; the page is 4.6 MB); 3 KB a move; the page of neue-v1.3.9 at this door:
  in, a deck, a seat, the dice, and back by itself after a cut (`OLDER=<its folder>`).
- **Not walked**: Firefox and WebKit, which this machine has not: `ENGINE=webkit tools/lounge/bad-line.sh` in `rust.yml`'s Lounge job is the lead's to add; the
  page of the week's own commit; Cloudflare's tunnel. The page is 4,557,679 bytes as sent. No kept answer moves.

# The Lounge's page by ear, and a line that is gone (31 December)

- **The browser's half is r713's** (B1562: heard.rs, heard.js), by the lead's word: Orca was heard on it. Mine, 9a83dcb139 and its walk 5e31bfacec, is taken out
  again by c82e6aec65; r713 lays its "Further up" and "Further down" onto theirs. **Nothing else of mine needs it.**
- **What stands by itself, for the join**: 78fff00ec4 to c44e7796b6 (the bad line), fff305f4b8 (what is pressed says what it is of: "Go in, Locals"; headings), f30f565fe6,
  c229bd971a, ed4ed474a7 (B1578) and 4503225bdb. Three are of `lounge/guest.rs`, which r713 has touched too, in other places: `input`, `edits`, `field`, and the
  three passings-on. In 4503225bdb whoever hears the page is told who sits down, who is ready, what is said, a deck kept or gone, and what was refused (`lounge/aloud.rs`).
- **B1578**: what is pressed in the lobby or a room while the page says "Reconnecting" is not sent and says so at the page's top; what is written stays in its box
  and goes at the next press. A watcher's words at the table are told as not said. The smaller choice: nothing is sent by itself once the line is back, for by then
  the seat or the room may be another's. **Kotlin's does the same as ours did**: `Web.kt`'s `send` drops it while the socket is not open, and the box is emptied. One line more
  is seen, in the place where a refusal stands; the lead may want kai to see it.
- **IMPROVEMENTS 120 and 121** (kai's yes to 15) are both in the joined tree: Settings, *Lounge hosting*, Guests, with *Let go*; and in the room, *When the other player
  moves*, for whoever has a seat, also while a duel is on. The page has no Table menu to put it in, which is where 121 wanted it.
- **Reviewer C's yes**: to the bad line's six; to fff305f4b8 by reading. The four since wait. Planted: every mistake in them is caught but one that changed nothing, whose line is gone.

# Every small mistake in `duel/lounge` and `duel/net` (31 December, the third job)

- **2,698 mistakes** in one build of `tools/mistakes`, 28 of which do not compile. The seven lanes caught 2,146. The 524 left were tried again under the app's own tests, each by a
  switch in the environment (the core's, `hidden_net`, `lounge_pins`, `lounge_door`, and the pages' Lounge and duel tests): 392 more. **36 were seen by nothing**
  until the cases made here (c97878c21a and the two after it, in `duel_net_edges.rs`, `room_kept.rs`, `hosts_name.rs`, `net_match.rs`).
- **What nothing held**: a room kept through a crash could have lost its Side Decks; a move with the engine's tags from the network; who is asked on which
  setting; what a window says it is for; a table larger than a duel; a passcode's hash of no rounds; a name given to two; what was said to have gone with the line.
  **No fault was found in the code itself**: each passed as it is.
- **96 are left.** By reading they change nothing: a default written out, a search from the other end among what is there once, the words of an `expect`, room for one
  more in a guard far from its end. Four do something and are left: a move into the *other* player's Deck in one message with a card named out of one's own is not
  refused (`duel_host.rs` 408), a Set of a card one sees in one's own Deck (148), a line that takes a card to the other's hand (`duel_mirror.rs` 62), and a
  few cards more or less in what a table may hold (87 to 96). Each only refuses more, or less near a limit; none shows a card.
- The switch by the environment is five lines in the copy's `mutate::on`, not kept. It would be a good addition to `run.py`: `--tests`.

## The 96, by their lines at c44e7796b6 (what stands there, and what was put in its place)

Reviewer C read them all: six, in four places, do change something, and have cases since (`room_kept.rs` 127 and 137, a file of before; `duel_mirror.rs` 150, whose
Deck lies open; `lounge_words.rs` 42, a name nobody can see; `duel_host.rs` 282, a Deck shuffled for nothing). Each was planted again and falls. 90 are left.

```text
duel/lounge/lounge_auth.rs:90  16 as 17
duel/lounge/lounge_auth.rs:90  char '0'
duel/lounge/lounge_auth.rs:133  0 as 1
duel/lounge/lounge_auth.rs:166  field left out: by:Vec:: new()
duel/lounge/lounge_auth.rs:183  .position as.rposition: self.by.iter().position(|(a,_) | a == address)
duel/lounge/lounge_auth.rs:190  > as >=: self.by.len() > self.buckets / 4 * 3
duel/lounge/lounge_auth.rs:190  4 as 5
duel/lounge/lounge_decks.rs:40  only right of: t.is_empty() || kotlin:: length(t) > MAX_TEXT
duel/lounge/lounge_gate.rs:78  if FALSE: t.is_empty() || kotlin:: length(t) > MAX_LITERAL
duel/lounge/lounge_gate.rs:78  only right of: t.is_empty() || kotlin:: length(t) > MAX_LITERAL
duel/lounge/lounge_gate.rs:89  1 as 0
duel/lounge/lounge_gate.rs:109  0 as 1
duel/lounge/lounge_gate.rs:128  1 as 0
duel/lounge/lounge_gate.rs:160  field left out: recent:VecDeque:: new()
duel/lounge/lounge_gate.rs:182  dropped: self.forget(now)
duel/lounge/lounge_match.rs:62  0 as 1
duel/lounge/lounge_match.rs:134  0 as 1
duel/lounge/lounge_match.rs:145  0 as 1
duel/lounge/lounge_match.rs:145  1 as 2
duel/lounge/lounge_probe.rs:57  0 as 1
duel/lounge/lounge_rules.rs:174  1 as 2
duel/lounge/lounge_rules.rs:186  .filter letting all through: r.score.is_some()
duel/lounge/lounge_rules.rs:210  .find as.rfind: next.rooms.iter_mut().find(| r | r.id == id)
duel/lounge/lounge_rules.rs:245  only left of: room.is_none() || there
duel/lounge/lounge_rules.rs:457  1 as 2
duel/lounge/lounge_rules.rs:457  0 as 1
duel/lounge/lounge_words.rs:42  only right of: c == ' ' || joins(c)
duel/lounge/room_ai.rs:145  only left of: s.phase == DuelPhase:: Draw && s.turn > 1 && ! TurnStart:: drew_this_turn(g) && s.
duel/lounge/room_ai.rs:183  0 as 1
duel/lounge/room_ai.rs:184  .filter letting all through: * i < 2
duel/lounge/room_ai.rs:184  < as <=: * i < 2
duel/lounge/room_kept.rs:127  text "cover" as "cove"
duel/lounge/room_kept.rs:137  text "mark" as "mar"
duel/lounge/room_kept.rs:137  format "{SEAL}.{nonce}.{body}" as "~{SEAL}.{nonce}.{body}"
duel/lounge/room_kept.rs:171  only left of: l.rooms.len() >= MAX_ROOMS || l.room(Some(& room.id)).is_some() || room.se
duel/lounge/room_kept.rs:181  .find as.rfind: kept.players.iter().find(| p | p.id == id)
duel/lounge/rooms.rs:37  is_blank as is_empty: crate:: kotlin:: is_blank(nick)
duel/lounge/rooms.rs:50  .find as.rfind: self.members.iter().find(| m | m.host)
duel/lounge/rooms.rs:56  .find as.rfind: self.members.iter().find(| m | m.id == id)
duel/lounge/rooms.rs:62  .find as.rfind: self.rooms.iter().find(| r | Some(r.id.as_str()) == id)
duel/lounge/rooms.rs:178  field left out: watched:Vec:: new()
duel/lounge/tunnel_token.rs:16  regex "\\s+" as "\\s"
duel/lounge/tunnel_token.rs:16  false as true
duel/net/asked.rs:44  only right of: ! actions.is_empty() && actions.iter().all(| a | matches !(a,DuelAction:: Ans
duel/net/asked.rs:58  dropped: self.waits = on
duel/net/duel_host.rs:69  if TRUE: how.engine
duel/net/duel_host.rs:83  text "a log" as "a lo"
duel/net/duel_host.rs:88  dropped: state.made_from(& r.game.state)
duel/net/duel_host.rs:109  text "a log" as "a lo"
duel/net/duel_host.rs:148  only left of: own && ! DuelSight:: sees(s,uid,Some(seat))
duel/net/duel_host.rs:170  >= as >: from >= game.cursor
duel/net/duel_host.rs:175  - as +: game.cursor - from
duel/net/duel_host.rs:227  0 as 1
duel/net/duel_host.rs:238  <= as <: kotlin:: length(word) <= MAX_TEXT
duel/net/duel_host.rs:277  false as true
duel/net/duel_host.rs:282  false as true
duel/net/duel_host.rs:322  only right of: self.problem.is_some() || self.named.iter().any(|(r,_) | * r == reference)
duel/net/duel_host.rs:343  dropped: if self.problem.is_some() { return reference;}
duel/net/duel_host.rs:347  .find as.rfind: self.named.iter().find(|(r,_) | * r == reference)
duel/net/duel_host.rs:408  only left of: self.names && at.seat == self.seat
duel/net/duel_host.rs:516  field left out: values:Vec:: new()
duel/net/duel_host.rs:553  field left out: named:Vec:: new()
duel/net/duel_host.rs:597  is_blank as is_empty: kotlin:: is_blank(n)
duel/net/duel_host.rs:618  0 as 1
duel/net/duel_mirror.rs:36  only right of: reference < 0 &&(0.. DECK_SPAN * 2).contains(& n)
duel/net/duel_mirror.rs:36  < as <=: reference < 0
duel/net/duel_mirror.rs:62  only right of: at.seat == seat && at.kind == PileKind:: Hand
duel/net/duel_mirror.rs:80  1 as 2
duel/net/duel_mirror.rs:87  + as -: MOST + 1
duel/net/duel_mirror.rs:87  1 as 2
duel/net/duel_mirror.rs:88  - as +: places(s.deck_known.0.iter().map(|(_,c) | Some(c))) - s.deck_known.0.
duel/net/duel_mirror.rs:93  1 as 2
duel/net/duel_mirror.rs:93  1 as 0
duel/net/duel_mirror.rs:94  1 as 0
duel/net/duel_mirror.rs:96  + as -: places(v.emz.iter().map(Option:: as_ref)) + v.seats.iter().map(seat).s
duel/net/duel_mirror.rs:148  .min as.max: size.min(1_000)
duel/net/duel_mirror.rs:148  1000 as 1001
duel/net/duel_mirror.rs:148  1000 as 999
duel/net/duel_mirror.rs:150  only right of: self.viewer == Some(i) && told.len() == size
duel/net/duel_mirror.rs:211  text "a table is of two seats" as "a table is of two seat"
duel/net/duel_mirror.rs:217  > as >=: things(v) > MOST
duel/net/duel_mirror.rs:220  field left out: cards:Vec:: new()
duel/net/duel_mirror.rs:220  field left out: seen:Vec:: new()
duel/net/duel_mirror.rs:267  field left out: entries:Vec:: new()
duel/net/net_match.rs:135  false as true
duel/net/net_match.rs:155  field left out: said:Default:: default()
duel/net/net_match.rs:164  field left out: said:Default:: default()
duel/net/net_match.rs:245  text "You have changed your mind often enough: you are ready with the deck as you said it last" as "You have changed your m
duel/net/net_match.rs:250  format "{why}. You are ready as before, with the deck as it was then" as "~{why}. You are ready as before, with the deck as
duel/net/net_match.rs:285  1 as 2
duel/net/net_match.rs:287  0 as 1
duel/net/net_match.rs:287  2 as 3
duel/net/net_match.rs:287  2 as 1
duel/net/pair_code.rs:32  0 as 1
duel/net/pair_code.rs:51  0 as 1
duel/net/pair_code.rs:61  only right of: digits == DIGITS ||(digits == 0 && value > 15)
```

# What the lead asked for on the evening of 31 December

- **The sentence of B1578** on a phone's width: [r712-unsent.png](r712-unsent.png), made-up but for the host's name as the harness has it.
- **Found by looking at it**: "Reconnecting to the host's computer…" cut the top off the row under it on a phone; it stands higher and closer now.
- **Found on the way to old browsers** (B1635, after the switch; mended in 1b31d32d61): a black box of 300 by 150 stood in the corner for as long as the page was on its way, for everybody, since the first page of 23 December. **It
  is in the week's build too** (b44bbefac7). The mend is two attributes of `web/index.html`; the lead has decided that the week does without it.
- **The oldest browsers**, by what the wasm asks for (`wasm-opt` with one feature after another left out): exceptions of the older kind, numbers cut without a trap, signs carried over,
  and memory copied in bulk; nothing newer, and no reference types. The first of them decides: **Chrome and Edge 95** (October 2021), **Firefox 100** (May 2022), **Safari 15.2** (December
  2021, so an iPhone on iOS 15.2). The scripts ask for less than that. The versions are from the browsers' own release notes, as I know them; **no old browser was run**:
  fetching one was not allowed here.
- **What somebody sees on one that is too old**: a sentence, never a white page: "This browser cannot run the Lounge: it is too old, or has WebAssembly turned off. Open the address in a
  current Chrome, Edge, Firefox or Safari." Tried in today's Chromium made to answer as an old one does: without the exceptions, without WebAssembly at all, and unable to read the page's
  script. Nothing of the 4.6 MB is asked for. Without JavaScript there is a sentence of its own.
- **A friend with the page of the week's own commit** (b44bbefac7, built here) at this door: in, a deck, a seat, the dice, and back by themselves after a cut.

The step for `rust.yml`, in the Lounge's job after *The Lounge on two phones*. The three stand at doors of their own, at once, for most of it is waiting. In Chromium the whole of it took 433 s
here and the shorter one, at another door meanwhile, 289 s: so under ten minutes for all three at once, and some twenty one after another.
Each prints a line for what it saw, "ok: lost: a line that is back is found after 4844 ms", or "FAILED: …", and at its end "The Lounge works over a bad line".
Firefox and WebKit have never walked it: their first run may find a fault of the walk's own.

```yaml
      # A line that is slow, or dies without a word to either end and comes back as another one, as a phone's does.
      - name: The Lounge over a bad line
        if: ${{ !cancelled() }}
        run: |
          failed=0
          tools/lounge/bad-line.sh > bad-line-chromium.log 2>&1 & chromium=$!
          LOUNGE_PORT=47392 ENGINE=firefox tools/lounge/bad-line.sh faults lost dies tabs > bad-line-firefox.log 2>&1 & firefox=$!
          LOUNGE_PORT=47393 ENGINE=webkit tools/lounge/bad-line.sh faults lost dies tabs > bad-line-webkit.log 2>&1 & webkit=$!
          for engine in chromium firefox webkit; do
            wait "${!engine}" || { echo "::error::The Lounge over a bad line failed in $engine"; failed=1; }
            grep -E "^(ok|FAILED|The Lounge|page|Error)" "bad-line-$engine.log" || tail -20 "bad-line-$engine.log"
          done
          exit $failed
```

# Where this stands (1 January, 08:15 UTC)

1. **Laid on the joined tree** (8a6c809e28): the twenty-five commits 78fff00ec4..c44e7796b6 and after them to c1c43742dd that have reviewer C's yes, in their order, and not one clash. Left out: 9a83dcb139 and
   5e31bfacec, which c82e6aec65 had undone, and that one. One commit more takes away `client::at_table`, which r713's `shows` has made idle.
2. **Asked of it**: format, clippy over the workspace (without `neue-android`: no file of it moved), every test of `neue-core`, `neue-guest` and `neue-pages` (5,539, none falls), and the laws of
   `neue-kit` and `neue-lanes` (law, rest, settings' places, coverage, log, stale, hidden, hidden over the network, journals). No test of before is gone, 23 are new. **No test waits for a kept answer or picture.**
   Not asked: parity, Windows, the Macs, Android.
3. **`lounge_guest`'s attack on Windows** (run 53087367023) is mended by aab61a785f, which was not in that tree: the friend attacked with Made-up Lantern, whose ATK is 0, as the shuffle had it, and an attack
   that comes to nothing has nothing to apply. The log on the page says that the attack had come; the page misses nothing.
4. **Done before**: the bad line (a line that is back is found in 5 s, not in more than three minutes), B1578, by ear what is said and how things are called, every small mistake in `duel/lounge` and `duel/net`.
5. **The bad line in three browsers** (run 53121970491 at 33a25d8f2d): green in Chromium, Firefox and WebKit. On the way came B1669 (4260da3605): a page whose line died as it asked who its friend is asks again beside
   itself. Kotlin's page asks once with no end of its own (read in `GuestApp.kt`, not tried).
6. **For the lead**: kai sees the sentence of B1578 first (the picture is above); and the black box while the page loads is in the week's build too.
7. **The eight rooms** (6c2f4b6f5c, `tools/lounge/rooms.py`), for `docs/release/SLOW.md`:

   ## The Lounge, full, for an evening

   1 January 2027, Rust at 8a6c809e28 with this branch's commits on it, built for release, on four cores of a cloud server. Eight rooms and fifteen friends, as many as it takes, speaking the page's own wire, for four hours hurried into twelve
   minutes, twice. Six duels at a time, whoever does not play goes from room to room and watches. Each friend's line is good for some minutes, then slow, dead without a word, cut, held by a phone that sleeps, or
   gone for a quarter of an hour.

   | | The first evening | The second |
   | --- | --- | --- |
   | Duels ended, and written down | 151, 151 | 156, 156 |
   | Lines opened | 748 | 641 |
   | Memory before anybody came | 21.2 MB | 21.2 MB |
   | After one, two, three and four hours | 27.0, 32.0, 32.1, 32.1 MB | 27.4, 32.6, 32.6, 32.6 MB |
   | Once everybody had gone: memory, threads, files | 31.8 MB, 24, 17 | 32.3 MB, 24, 17 |
   | Threads and files before anybody came | 24, 17 | 24, 17 |

   Nobody was sent a card, a hand or a word that is not theirs, and after each duel everybody in the room had the same table. Ten mistakes planted in the host are each noticed. The friends are no browsers; those
   play the evening of `tools/lounge/evening.py`, an hour of which went well again at the same time. Pages of 1.3.9 and of the week's own commit play at the new door, lose the line and come back.
8. **The passcode over a line that died** (the rest of B1669, dcca0a64d8 and 3ec690c83b): found by the second tree's Checks 53125478574. Walked on the second tree at 781d720f37 with the first of them on it, in
   Chromium: whole.
9. **B1722** (05ee011b96): what leads to Settings leads to the place itself. Five did not: the Lounge's window, the World's two, what Claude did, and what the bar says is at work (which stands under *Offline*).
   `settings_places` holds that only the rail's own row opens Settings as such. 1.3.9 and 1.90.3 do as it was.
10. **B1721** (68916d63ab and the one after it): no `localhost` is given for an address. *Turn on Local network* is beside what is so, and the door that is open answers on the network from then on, with whoever is in it
    undisturbed (`Holds::answers_at`: this computer's own address, beside the one it had). Turned on in Settings while the Lounge is open it is still so from the next opening, as Settings says. 1.3.9 and 1.90.3 say
    what was said here.
11. **The one question of closing** (B1723 with hunt/pages' B1747, ac51eda4a5): *Close Neue?*, what could be kept nowhere, and under it who is in the Lounge or at the table; *Close Neue*, *Stay*, and *Copy the deck* where
    a deck is in it. `neue-host/src/unkept.rs` asks it, `neue-pages/src/leaving.rs` has the sentence of who is there. The system's end, an update and a restart are held up by nobody at the table. The Mac's part is hunt/pages',
    **not tried on a Mac by me**. 1.3.9 and 1.90.3 close at once.

    ![The question](r712-closing.png)
12. **The critic's smaller ones, of the Lounge** (24ab388932): the host with no deck is told of *Bring a deck*; a duel that is over has *The lobby* to press; "The game is over. If that was a slip…" is gone once the game
    is taken back or another dealt. In a low window the chain's "Q resolves" stands over the table with *Resolve*. Left: the card's menu has no Resolve.
13. **A friend's deck** (B1791, B1792, B1814): every artwork is a copy of its card; the cards wear the marks of the host's own list, sent with the list of decks (`DeckList.marked`, once for each list). A file or a library deck
    brought again takes its own place where nobody changed it at the Lounge and half of its Main Deck is the same; else both stay, and the rows say which is which. The rule is `neue-core/src/duel/lounge/lounge_brought.rs`; what a
    deck was as it was brought is `lounge/brought/<member>.json`, which an older version neither reads nor needs. A list of cards pasted is read on the friend's own page, and the host is sent the deck alone.
14. **The match at the desk** (B1829): the lobby scrolls. `tests/lounge_match.rs` plays a match from the window by wheel, by finger and by keys, and comes to everything that can be pressed; `neue-lanes/tests/dialog_lists.rs`
    holds that no dialog has a list of another name (B1857 was the one more). In 1.90.3 the keys reach all of it, the wheel and a finger do not.
15. **After a drawn game** (B1820) nobody chooses: the next is thrown for, at the Lounge, between two devices and at one table, whatever the setting for new duels says. An app of before that hosts two devices still gives the choice
    to whoever went second. The simulated series is hunt/duel's.
16. **Left**: every small mistake in `neue-pages/src/lounge`. Of 5,034 some 3,500 were tried, each against ten tests; what got past those is asked of all the tests next. Two holes are filled so far: what a card is called
    on its way to a friend's page, and what a friend hears as somebody sits down. What is said in a room is not seen at a phone's table but in its log (reviewer C; kai sees it first).
