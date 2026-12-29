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
