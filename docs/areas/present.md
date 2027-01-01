# Present

Paths are under `rust/crates/`. Recording, and why it is made as it is: `docs/present/RECORDING.md`.

**What it does.** A deck profile as slides: made by hand, by modules from the app's data, or by Ai; shown on one screen or two; handed out as a
PDF, pictures or an offline page; recorded with a camera and made into a video.

## The files that matter

| File | What |
| --- | --- |
| `neue-core/src/present/present_model.rs`, `present_codec.rs` | A presentation, its slides, one flat element; the file, read slide by slide so that one bad element loses only itself |
| `neue-core/src/present/edit/` | Every edit, its undo, snapping, text |
| `neue-core/src/present/stage/`, `play/` | The deck told on a stage; a show's steps |
| `neue-core/src/present/modules/mod.rs` | Slides made from the app's data |
| `neue-core/src/present/ai/present_writer.rs` | Ai's hands: the same edits, one undo a batch |
| `neue-pages/src/present/holder.rs` | What is open, over the app's life |
| `neue-pages/src/present/paint/` | **One way of drawing a slide**, for the editor, the show and every export |
| `neue-pages/src/pages/present/` | The page and its editor |
| `neue-pages/src/present/takes.rs`, `neue-core/src/present/record/` | A take under way and those kept; what is written down of it, and what a take in the list says of itself |
| `neue-pages/src/pages/present/recording.rs`, `devices.rs`, `taken.rs` | The bar over a show, for desk and phone and for the presenter's own window; the devices' dialog; the takes' |
| `neue-takes/src/camera.rs`, `microphone.rs`, `video.rs` | The camera and the microphone as they record, and the video. `program.rs` runs FFmpeg for a desk; `phone.rs` with `TakeCamera.java`, `TakeMicrophone.java` and `TakeVideo.java` is Android's |

## Add something to an element

1. A field with a default in `Element`, in `present_model.rs`. An older app skips the field, and the slide must still make sense there.
2. Its drawing in `neue-pages/src/present/paint/`. Colour, shadows and round corners are allowed in those files, since a slide is the
   person's own.
3. How it is changed: an edit in `edit/present_edits.rs`, its control in `pages/present/`.
4. Ai's way to it: an operation in `present_writer.rs`, the words of `present_edit` in `neue-core/src/ai/ai_tools.rs`, and what
   `present_view` says of it in `present/ai/present_report.rs`.

## Add a module

A function in `modules/mod.rs` that makes elements from plain data. Each has an id made of its slide's and a slot, so that a refresh finds
what it made and leaves what a hand changed. What it needs of the app is gathered in `neue-pages/src/present/module_data.rs`.

## Add something to a show or to a take

1. A key while presenting lives in `DeskScope::Presenting` ([add a key](builder.md#add-a-key)); none of a show's has a palette row. What it does: `run` in `pages/present/show.rs`, and for a take in `recording.rs`.
2. A word in the bar: `bar` and `chose` in `recording.rs`. The bar stands on an upright phone too, where one more word
   does not fit in its line: let the words go on below. What a click, a
   right-click and a held finger do on the bar's light is a row of `neue-core/src/input/present_input.rs`.
3. What a take has to remember is an event in `neue-core/src/present/record/take.rs`, written by `take_log.rs`. An older app passes over a
   kind it does not know, so the video must still make sense there.
4. A device is made up in tests: `neue-pages/tests/common/takes.rs`. Try it: `--test present_takes`. The pictures are in `fixtures/ui/takes/`, not in
   `present/`, held by `--test present_takes_shots`; a state is a word of `--present-record=`, read by `take` in `tests/common/present.rs`.

## What breaks when done wrong

- **A size from outside used as it is.** A file or Ai may say a box is a million wide, and drawing it ends the app. Every way in goes through
  `sane` in `present_codec.rs`.
- **Something drawn in the editor and not in an export**, because it was drawn outside `paint/`.
- **A picture of the camera stamped as it arrives.** One has the time it was taken, so that a machine that stood still for a moment loses none; one from
  before the take is none of it.
- **A card shown large from its small picture**, soft in a video for good. A window draws it again once its original is decoded; what is drawn on a thread of its own
  asks `Faces::sharpened` and draws the frame again (`present/render.rs`).
- **Unmute that lets by what was said while muted.** The first piece of sound after it is silent, for it may have begun before.
- **What Check found told in the file's words.** Ai has the element's mark; a person is told what they see on the slide (`pages/present/said.rs`).
- **A deck read live.** The show plays the deck kept inside the presentation, so an edit cannot break a recorded talk.
- **A take in a sync or a backup.** Takes are gigabytes and stay (`take_syncs` in `neue-core/src/backup/paths.rs`).

Its tests: `neue-pages/tests/present_*`, `neue-takes/tests/`, the lanes that start `present-`, `profile-`, `take-`. The one that makes a video
needs FFmpeg: `NEUE_FFMPEG=<its folder> cargo test -p neue-pages --test present_ffmpeg -- --ignored`.
