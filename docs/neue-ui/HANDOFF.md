# Neue UI — handoff

For the session that continues Neue UI on `claude/neue-ui`. Written 2026-12-07 at a clean boundary: Phase 0 approved,
slice 1 pushed, slice 2 not begun. Read this, then `NEUE-UI.md` (the system), `PLAN.md` (the slices) and the boards'
`README.md`; CLAUDE.md as always.

## 1. Who is who

- **The coordinator**, session `session_01Sk61mSf6aes9jMAkfMz1bN`: plans, reviews, releases, carries kai's words.
  Report to it with `mcp__claude-code-remote__send_message`: each slice when green (SHA, CI run ids, shots, what was not
  verified), at once when blocked or when a decision is kai's or the coordinator's.
- **Material's design session**, `session_01Sk61mTqwUCtDfPqKR7EShh`, on `claude/neue-ui-material`: proposes Material's
  ground to kai (direction **Tide**, round two) and will write `docs/neue-ui/material/MATERIAL.md`. It reads our type and
  grid as its authority; tell it when §2, §3, §4 or §9.2 change.
- **Performance**, on `claude/perf`, lands on `main` first; **the operator loop**, on `claude/operator-loop`, second. Merge
  `main` into this branch only when the coordinator says so, never rebase.
- Never push `main`, never tag or dispatch a release, no PR. `docs/IMPROVEMENTS.md` is the coordinator's alone.

## 2. What is built

| Commit | What |
|---|---|
| `3ce8009`, `afe4376` | Phase 0: `INVENTORY.md`, `NEUE-UI.md`, `PLAN.md`, the boards, `tools/neue-ui/inventory.py` |
| `c3cecd7` | the coordinator's review: ground budget, the cheap cursor, a finger's disabled, the measures for slice 2 |
| `dbf48e2` | **slice 1, tokens and fonts** (below) |
| this commit | the real Ai face on the boards, Chessy (§15, board `24-chessy`), Material's notes (§9.2), §3.4 corrected, slice 1's shots, this file |

**Slice 1** (`dbf48e2`), in `app/table/src/commonMain/kotlin/com/kaiharimoto/neue/theme/`:
- `Nu.kt`: `NuLook` (LIGHT, DARK), `Ground` (a flat one now: paper, veil, band, isDarkish, stepsPerSecond), `NuColors`
  (ink, quiet at 62 %/80 %, selection, caret, over a ground), `NuGrid` (4, 24, 104/16, margins, `span(n)`), `NuMotion`,
  `LocalNu`, `Nu.colors`, **`NuTheme(look, high)`**, which also provides Master UI's locals as views.
- `MuType.kt`: `NuType` (label 12/16 Medium, text 14/20, textMedium, title 20/28 −0.01 em, `nearest`, and `code` in
  JetBrains Mono); `MuType`'s old functions now return the three sizes; `rememberFamilies()` is Instrument Sans for
  `sans`, JetBrains Mono for `mono` (code only).
- `Mu.kt`: `MuColors.of` is a view (`ink70` = ink, `ink45` = quiet; `ink25`/`ink12`/`ink06` keep their old values for the
  lines and washes still drawn until slice 2), `MuTheme` forwards to `NuTheme`, `Inverted` also flips `LocalNu`.
- The Instrument Sans cuts moved to `:table`'s resources (`guide_instrumentsans_*.ttf`); `GuideInk`, `AiDocs`,
  `GuideTestType` and `tools/fonts/instrument_sans.py` follow.
- `NeuePreferences.look: String? = null` (null, or "material" once built; light and dark stay in `theme`, the enum older
  builds read), `lookInForce(lookBuilt)`, `LOOK_*`; synced; described in `AiSettings`; `OldDataTest.settingsFromBeforeNeueUi…`.
  Why not a new enum value or a "light"/"dark" string: an older build that meets an unknown enum value fails to decode the
  whole document and falls back to every default; and a look string beside `theme` would fight the old code that toggles
  `theme`.
- `NeueApp` uses `NuTheme(NuLook.of(prefs.lookInForce()), high)`. `WorldType.code`/`terminal` use `NuType.code`.
- Local: `:core` OldData, Sync, AiTools, NeuePreferences, report tests; `:neue` MasterUiLaw, ScreenReader,
  SharedPortability, ArchitectureLaw tests: all green. CI on `dbf48e2`: see §8.
- **Shots**: `docs/neue-ui/shots/slice-1/` — builder, Settings, Duel and the phone builder in paper and ink, with the
  studio's `measure.json` (median repaint: builder 137 ms, Settings 8, Duel 30–57, phone builder 123–161; software
  Skia, the studio's machine). Known and expected until slices 2–3: the phone's tab bar truncates (micro caps grew 11 →
  12), the duel's score box clips "Thinking", boxes and caps are still Master UI's.

## 3. What is decided, and why

kai (via the coordinator), 2026-12-07:
- **The boards are approved as the direction.** Phase 0 approved.
- **Material** is the in-between version, a subtle coloured animated pixel ground, designed in its own session. The kit
  draws on a `Ground` with slots (§9.2); no token assumes a flat ground. The ground keeps `docs/PERFORMANCE.md` §1's budget
  for ambient motion (on `claude/perf`, landing on `main`): `Ambient.awaitAwake()`, ≤ 15 steps/s, ≤ 2 ms/step, its own
  `graphicsLayer`, nothing native allocated per step, yields to card work, a setting to turn it off. Whether it takes its
  hue from cards is kai's (allowed via a cached texture rebuilt only when the layout settles). A dialog over it stands on
  `recede` alone; its veil may be 92 %; `band` reports quiet's contrast too; ink 7:1 vs 4.5:1 is kai's.
- **The rule is for chrome only.** Marks on cards and play surfaces stay, redrawn quietly (§12, board `22-play-marks`,
  approved as drawn): group outlines 3 dp + Label tabs, the selected card one 2 dp ink line 4 dp out, duel zones quiet
  1 dp outlines + Label names, World windows keep the ink title bar (Label) with a 1 dp edge.
- **The cursor** is a new one: a triangle, captions kept, no box. Crop caption goes. The coordinator's engineering: the
  triangle as **the system's own cursor** where clean (a custom image per state; check Windows, macOS, Linux, Android with
  a mouse, the browser honestly and record pictures in `CURSOR.md`), else drawn cheaply in its own layer; **one drawing
  for every ground** (paper with a 1 dp ink edge, no `difference`); the **caption placed by the target**, moved only when
  the target changes, stepped by 24 dp on wide targets; **measured**: frames asked while the pointer sweeps Settings
  (`FrameAskers` on `claude/perf`), target 0 for no target crossed, 1 per target entered. Focus is a small triangle in the
  margin. The `Modifier.cursor` hooks and labels stay (screen-reader names).
- **Chessy** (§15, board `24-chessy`): her name and ears mark in chrome become `chessy`, lower case, with an emoticon, in
  JetBrains Mono; her face stays. Four treatments boarded for kai (A bare, B + block caret, C prompt, D prompt + caret;
  recommended D, still); the emoticon follows her twenty moods (`CHESSY_MOODS` in `boards.py`, every glyph JetBrains
  Mono's). Nothing stored is renamed; prose keeps "Chessy". Mono therefore stays: chessy's line and code.
- **The app's logo is Ai** (§16): `AiMark` wherever the app's logo stands, a synced `logo` setting back to the basic one,
  basic when Ai is disabled, the installers Ai; Android switches by launcher aliases. **One outside mark** (§17): favicon,
  `og:image`, `apple-touch-icon` on the published page and the connector's icon, in the new styling. labrynth.info's head
  has no icon or `og:image` and `/favicon.ico` 404s today, so the CORI-NAWCQ-Prep thumbnail kai sees is most likely the
  repository's own GitHub social preview, which no Update replaces (kai's repository setting).
- **Ai's face is never a stand-in**: the boards draw it from `AvatarGeometry` (`boards/src/avatar.py`). In the app the face
  and `AiMark` stay as they are.
- Coordinator's choices: one release on both tracks after slice 8, no early desktop pre-release unless kai asks; menus
  on an edgeless paper ground (accepted), with a slice-2 shot of a menu over a dense page (Settings or Prep); the Medium
  width reserved by one cached measurer, no double measurement; first-frame times for Settings, a dialog and a menu
  before and after slice 2; a tap on a disabled action says its reason.
- My smaller calls (accepted): text 14 not 16; choices by weight and tone up to five, `value…` from six; state changes
  instant; help text quiet; tooltips in the cursor's caption.

## 4. The ratchet

Not started. It begins in slice 2: `NeueUiLawTest` in counting mode, failing if a law's breaches rise above
`tools/neue-ui/ratchet.json`; slice 8 sets every count to zero and it refuses. Today's counts are
`python3 tools/neue-ui/inventory.py` (1,441 marks of chrome in 148 files, before slice 1; slice 1 changed none of them).
`MasterUiLawTest` keeps running until slice 8.

## 5. How the boards are made

`docs/neue-ui/boards/src/`: `fetch_cards.py` (YGOPRODeck art into `cards/`, not committed), `boards.py` (every screen as
HTML on the grid; `avatar.py` for Ai's face), `neue_ui.css` (the tokens, Instrument Sans and JetBrains Mono from the app's
own files), `render.cjs` (Chromium, 2×; run with `NODE_PATH=/opt/node-tools/node_modules` or `$(npm root -g)`),
`compare.py` (Master UI | Light | Dark at 1×, given a folder of studio shots), `shrink.py` (256 colours, run before
committing). Master UI's pictures came from `tools/shoot.sh` on 618733c (CI's own for the builder and duel).

The studio here: install the Android SDK (`cmdline-tools` into `/opt/android-sdk`, `platforms;android-36`,
`build-tools;36.0.0`), `app/local.properties` with `sdk.dir`; Maven Central rate-limits (429) the first builds, so wrap
`tools/shoot.sh` in a retry loop with a 30–45 s sleep; after the cache warms a shot takes about a minute. Pass absolute
paths to `--ydkw=`. `--opponent=` opens the Siding page, not the dialog.

## 6. What is next, in order

1. **Report slice 1** to the coordinator if not yet done (§8 has the CI state at writing).
2. **Slice 2, the kit** (PLAN §2). Do the components in place under their `Mu*` names first (source-compatible for the
   other branches), with the new names beside them; every `IconButton` already has a `label` (91 of 91), so it becomes its
   words. Order that de-risks: `Micro` without capitals → buttons and links → selects, segmented, tabs, switches,
   checkbox, slider/stepper → inputs (no underline) → menus on a ground → dialog without a frame → tips into the caption →
   `HRule`/`VRule` to space → `Badge`, `Tag`, `Kbd` → `Progress`, `Meter`, `Hatch` (`Breathe` changed on `claude/perf`;
   leave it for slice 8's deletion) → the cursor (its own spec `docs/neue-ui/CURSOR.md`, `NeueCursor`, core arithmetic and
   tests; delete Crop caption's drawing). Start the ratchet. Measure first frames and the cursor's sweep; shoot a menu over
   Settings; settle §3.4 (characters card names need that Instrument Sans lacks).
3. Slice 3 (the shell and bars, Chessy's line), 3½ (the app's logo is Ai, with a setting; one mark for outside the app —
   NEUE-UI §16–§17, from kai's notes of 2026-12-07), then 4–6 (pages, dialogs, Duel/World/Present chrome; subagents allowed
   once 3 is green), 7 (the Lounge page), 8 (the law switched over; `Mono` stays for chessy and code), 8½ (Material from
   its spec), 9 (docs).

## 7. Things a successor would otherwise rediscover

- Compose has **no fallback from one bundled family to another**: Instrument Sans's missing characters go to a system
  font on the desk and Android, and to nothing in the browser (§3.4).
- An unknown enum value in a stored document **drops the whole `NeuePreferences` to defaults** on decode
  (`PreferencesRepository.loadNeue`): add strings with defaults, never enum values, to stored preferences.
- Today's family cursor redraws on every pointer move (`CursorLayer` reads `cursor.position` in its `Canvas`); the
  coordinator wants zero.
- The studio's `--measure=true` writes `<name>.measure.json` (median/p95 repaint, heap); CI's `studio` job compares the
  builder, duel, world and present pages against `tools/budgets.json`.
- `MasterUiLawTest`'s colour allow-list names files; `Nu.kt` uses only black, white and alphas of them.
- The guide's own laws (`BookFrameATest`, `BookLayoutLawTest`) are untouched by Neue UI; `GuideInk` now reads the fonts
  from `:table`.

- **`tools/lounge/smoke.sh` clicks fixed pixel coordinates** on the guest page at 1280 × 800. Any change to type or
  layout that reaches `:guest` (every slice from 1 on) moves them: slice 1 moved the room's chat field (480 → 504) and the
  deck's Use (427 → 446), and CI's Browser job failed with "kai never heard the room's chat". Fix them from the job's
  `lounge-smoke` artifact (its numbered screenshots), and prove it locally: `./gradlew :guest:guestBundle
  -Pmastertool.android=true`, then `NODE_PATH=/opt/node-tools/node_modules tools/lounge/smoke.sh`.
- `WindowHandoverTest.aHandoverCalledOffBringsTheTreeBack` is frame-timing and flaky on CI (failed once on `dbf48e2`, passed
  on its re-run and 3 of 3 locally). Re-run, don't chase it.

## 8. CI at writing

`dbf48e2` (slice 1): build-app 47909918869 — attempt 1 failed Neue Master Tool (the flaky handover test) and Browser (the
Lounge walk's coordinates); attempt 2 passed Neue and failed Browser again. The fix is `e4fa1a4` (`tools/lounge/smoke.sh`, proved locally end to end). **Run of record for slice 1:
build-app 47923458998 on `e4fa1a4` (dispatched, since `docs/` and `tools/` are outside the push filter): every job green**
— Core tests, Neue Master Tool, Android APK, Browser (WebAssembly) with the Lounge walk, Studio shots and budgets, Mapper
trainer.
Android smoke 47909918818 and 3DS 47909918940 green on `dbf48e2`. Docs-only commits start no CI.
