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
| `57bccfa` … `2ee03ec` | the real Ai face on the boards, Chessy (§15, board `24-chessy`), Material's notes (§9.2), §3.4 corrected, slice 1's shots, this file, the Lounge walk's coordinates |
| `235ab3d` … `d2c0d9b` | **slice 2, the kit and the triangle cursor** (below); `6e4772c` merges `main` at acd499a (the leak fix, `Ambient`); `d269d8f`, `bae9a22`, `888a3d0`, `d2c0d9b` the fixes CI asked for |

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

**Slice 2** (`235ab3d` … `4314d99`, the code; shots after it):
- **The kit** (`app/table/.../neue/kit/`): `NuKit.kt` — `Words`, `Label`, `Title`, `Figure`, `Keys`, `Working`, `Action`
  (`primary`, `toggled: Boolean?`, `opens` → `…`, `goes` → `→`), `Glyph`, `Choice.row`/`Choice.menu`, `Toggle` (`On  Off`
  in forms, the word in bars), `Amount` (`−  value  +`, a drag scrubs, keys step), `Notice` (the spec's `Note`, renamed:
  `com.kaiharimoto.neue.Note` is the window's state), `Space`. `Grounds.kt` — `hold()`, `recede()`, the only fills.
  `NuWidths` (theme) — one cached measurer for the Medium width a choosable word keeps (`NuType.widthOf`).
- **Every `Mu*` control forwards** onto it with its old signature: `MuButton`, `IconButton` (its label's words, or `Icons.glyphOf`:
  `× + − ↑ ↓ ‹ ›`), `MicroLink`, `MuInput` → `Field` (no underline), `MuSelect`, `Segmented`, `WordToggle`, `MuSwitch`,
  `MuCheckbox` (one word, `On`/`Off`), `MuSlider`, `Stepper`, `MuTabs`, `MenuRow`, `MenuColumn` → `Menu`, `MuDialog`
  (`NuDialog`, on the veil, no frame or close button, 584 wide), `MuDrawer` (`NuDrawer`), `ToastBox`, `Badge`, `Tag`, `Kbd`,
  `HRule`/`VRule` (space), `Progress`/`Meter` (figures), `Hatch` (nothing). `Micro` keeps its case. `animatedColor` returns
  its target (state changes are instant). Not `@Deprecated` yet: two thousand warnings would bury the real ones; slice 8
  deletes them. Scrollbars are undrawn: a drag in an 8 dp right gutter on the desk, nothing on Android (§6.16).
- **The cursor** (`docs/neue-ui/CURSOR.md`): core `TriangleCursor` (+ `TriangleCursorTest`), `CursorTarget.kt`;
  `NeueCursor` (`FamilyCursor` an alias), the triangle as the platform's pointer (`CursorImages`: AWT, Android's
  `PointerIcon`, none in the browser), `CursorIconBox` at the shell's root, `CursorLayer` drawing the caption (and the
  pointer only where the platform cannot), `cursorTip` (what `Tip` is on the desk), the focus mark after a key
  (`NeueKeys` calls `cursor.keyed()`). Crop caption is deleted; its easing lives on as `core/motion/FamilyEase`.
  X11 was checked under Xvfb (`docs/neue-ui/cursor/`): two colours and a one-bit mask, so half strength is a dither.
- **The law**: `NeueUiLawTest` counts ten laws by file against `tools/neue-ui/ratchet.json` (seeded by a Python port of its
  counts; `-Dneue.ratchet.write=true` writes it from the test) and holds ink and quiet's contrast over every look.
  `:neue`'s tests now log failures in full (`testLogging`), so CI says why.
- **§3.4**: of 14,711 card names, four characters were missing from Instrument Sans (★ ☆ Ω α); the cuts now carry them and
  ≈ ± ≥ ≤, borrowed from the app's Inter by `tools/fonts/instrument_sans.py` (`--check` passes). `FontCoverageTest` holds
  them to `tools/fonts/card_name_chars.txt` (`card_name_chars.py` refreshes it). The guide's two fallback tests take ● now.
  Chrome's own strings still use 111 characters the family lacks (`✕ ✓ ▾ ⏎`…), counted by the ratchet's last law.
- **The studio**: `--kit=specimen` (`KitStudio.kt`; `--kit-point`, `--kit-press`, `--kit-dialog`), `--measure-open=`,
  `--sweep` (`--cursor=system|drawn`; the cursor's own frames from `NeueCursor.framesAsked`, the rest named by
  `FrameAskers`), `--open=menu|dialog`, `--open-at=`, `--point=`.
- **Shots**: `docs/neue-ui/shots/slice-2/`. **Numbers**: §8.

**Slice 3** (the shell and bars, chessy's line; its run of record in §8):
- **The bar** (`shell/Shell.kt` `TitleBar`, board `01-builder`): two lines on paper, no rule. From the margin, where you are
  (`Place`: the numeral in Label, the name in Text; a press opens the index, as the logo did); the page's subject in Title
  on the deck's edge (`toEdge`: the deck column's `barEdge()`, else margin + three modules + a pane's gap, never more than
  a third of the bar); actions in groups two gutters apart (`BarGap`, nothing between two gutters); work as `Working`, the
  update as `Update 1.x…` in Medium, Ai's face, `Full screen`. The Mark box and the wordmark are gone from the bar (§16
  puts Ai's mark there in 3½).
- **A page's head is the bar's** (`shell/BarSlot.kt`): `PageHeader` on the desk puts its subtitle (the subject) and its
  actions in the bar through `barClaim`, newest claim alive wins (two pages are composed while one fades into the next);
  it draws nothing in the page. On a phone it stays the page's first lines.
- **The builder's part**: the deck's name in Title with no underline; its standing in words in Label (`Legal in TCG`,
  `2 issues · …`; no ✓ ✕); `Undo Redo History`, `TCG OCG Genesys`, `Import… Export… Picture…`, `Auto save` (a bar
  `Toggle`) and `Save`/`Saved`; the web switch's menu marks the open deck chosen and yours `· yours` (no ★ ✓).
- **The rail** in words (numeral Label, name Text, the page in Medium; no rules, no inverted row, no sliding arrow; Search,
  Settings, `Dark`/`Light`, Keys, Pin, the version quiet); **the tablet's strip** in Label (`?`, Search, Settings, the look).
- **The phone** (board `09`): the bar's name in Title over its standing, `Undo Redo`, Ai's face, `More`; the tab bar on
  paper, numeral over name in Label, the page in ink and the rest quiet, each tab as wide as its name plus an equal share.
- **The palette** (board `11`): on the veil, no box; the field and `Esc`; groups named once in Label; the keys' row marked
  by `FocusMark` (`table/…/cursor/FocusMark.kt`, the cursor's small triangle); no blinking arrow (ambient motion gone).
- **Drawers**: an issue is `Failed` in ink or `Note` quiet, `Show →`; no inverted row. **Zen's corner**: `Action`s and bar
  `Toggle`s.
- **chessy's line** (NEUE-UI §15, treatment D, still): core `ai/chessy/ChessyLine` (the spec's `ChessyFaces` name is her
  sheet faces' already) — the twenty moods' emoticons, `line(mood, short)`; `ChessyLineTest` holds every glyph to both
  JetBrains Mono cuts. `neue/ai/chessy/ChessyLineText.kt` draws it (14, or 12 Medium in a byline; the phone's short form);
  `ChessyLook.mood` feeds it `AiState.face`. It replaces her ears and name in `AiBadge`, `ChessyTag`, `AiName`, and `AiMark`
  (her emoticon alone there); the chat's greeting writes `chessy` lower case in JetBrains Mono, still glitching, no ears.
- **The ratchet** fell by 40 entries (`tools/neue-ui/ratchet.json`).
- **Shots**: `docs/neue-ui/shots/slice-3/` — the builder in paper and ink, with chessy, with the rail pinned; the palette
  in both; Decks and Settings with their heads in the bar; the phone's builder in both, with chessy, and its Decks.
  **Numbers** against slice 2 (the studio, software Skia, `*.measure.json`): Settings' repaint 6.2 → 5.4 ms; its first
  frames: opening it, median 219.5 → 193.5 (cold 244 → 289, which ranged 276–306 before slice 2), a dialog 20.7 → 20.1, a
  menu 12.1 → 8.7; the builder 103.1 → 105.9 (paper) and 106.7 → 109.2 (ink) median, p95 138 → 111 and 146 → 117; the
  phone's builder 90.8 → 96.7 (slice 1 read it anywhere from 123 to 161); nothing asks for frames at rest on any page.
- `ChessyMeshLeakTest.drawingTheMeshLeaksNothing` is intermittent in this container when it runs inside the whole suite:
  on slice 3's tree it failed two full runs of three (drawMesh "grew" 8,888 and 8,768 KB against a limit of ~8,400) and
  passed the third (−5,152 KB) and alone (−6,332 KB); with only the UI tests beside it, the indexed call it uses as its
  control grew 96 KB of an expected 84,375. It reads the whole process's resident memory, and no code of this slice runs
  in it. CI is the arbiter; re-run before chasing it.

**Slice 3½** (the app's logo is Ai; one mark for outside the app; NEUE-UI §16–§17):
- **The outside mark** (`6592235`): `docs/neue-ui/mark/` — the SVG master that reads at 16 px, light and dark tiles,
  transparent PNGs 48–512, `favicon.ico` (16, 32, 48), the opaque 180 touch icon — drawn from `AvatarGeometry` by
  `make_mark.py`, which checks them. `--app` also writes the app's icons (below) and the site's files.
- **The setting**: `NeuePreferences.logo` (`"ai"`, `"basic"`; a string, never an enum), `logoInForce()` (basic whenever Ai
  is disabled), synced, described in `AiSettings`, its old shape in `OldDataTest.settingsFromBeforeTheLogoReadAsAis…`.
  Settings › Appearance: `Logo  Ai  Basic`, its help saying where the system lets the icon change, the reason when Ai is off.
- **In the app**: `shell/AppLogo.kt` before where-you-are in the bar (Ai's still mark — Ai's even while Chessy is the
  assistant — or the basic `Mark`). **The desk**: the window's icon follows it live (`icons/neue-ai.png` or `neue.png`), and
  the Dock's through `Taskbar` on macOS; the installers' icons are Ai's (`icons/neue-ai.ico/.icns/.png`; the basic
  `neue.*` stay, drawn by `tools/neue/mark.py`).
- **The site** (`core/site/SiteHead`, `SiteHeadTest`): the page's head gains the icon links, `og:*` and `twitter:card`
  (an absolute picture only when the address is known; the publisher reads the `CNAME` first now), once; the mark's files
  (`SiteHead.ASSETS`, carried in `neue/…/composeResources/files/site/`, read by `siteFile`) go up beside `index.html` by
  the same click, only when they change (`SiteState.assetsHash`); the placeholder wears the mark too. Publishing stays the
  person's click (`SiteLawTest`). `tools/shoot.sh --site=<dir>` writes the sample guide as the publish would.
- **Not built: Android's two launcher aliases**, waiting on a decision — moving the launcher entry from `MainActivity` to
  aliases changes the launcher component on the update itself, and some launchers drop a pinned home-screen icon when
  that happens, on kai's tablet and phone, unasked.
- Shots: `docs/neue-ui/shots/slice-3h/` (the bar with Ai's logo, the basic one, Ai off, ink; Settings' row, and Ai off).

**Slice 4a, the builder** (board `01-builder`; slice 4's first part):
- **The pool's head** in three lines: the search with `/`, `Filters…` (Medium while out or in use), `Advanced…`, `Hide`;
  the lists (`All cards`, each list, `New list`) with `Text` and `Side` as words that stay on; the count in Label (with
  `Let go to remove` while a deck card is carried over it, the frame round the pool gone).
- **The lens row**: `Groups`, the set (`Set 1…`), `Foil`, `Extra`, `Side` as words that stay on (the boxed buttons and the
  foil glyph gone), the count and the first question in Label, `As is  Fitted  Separate`. The deck's name in the bar stands
  on this row's first word (`barEdge()` moved here from the deck column).
- **The Groups panel**: no rule beside it, no box round a group; `Questions`/`Groups` heads with `1st  2nd`, figures in their
  columns, each group's `Edit cards  ↑ ↓  Delete` under it (kept on every group, so nothing shifts under the pointer —
  the board shows them under the chosen one only), `New group…`; the draft's `Cancel  Save group` on one line; `Share of
  the deck` as words and figures (no bars, no fade between slides); `Palette  Prism…` and its colours, open as lines.
- **The inspector**: `Hide`, `Nothing here.` in Title, `Artwork 1 / 2  ‹ ›`, folds with a Label and `−`/`+`, the type and
  the standing in Label (no ✕), `Copies in the deck`.
- **The deck's marks** (board `22`): a group's name on its tab as written, in Label (no capitals); the selected card's mark
  one 2 dp ink line 4 dp out (`NeueCard`).
- Not yet: `CardViewer`, `SearchStudio`, the legality drawer's rules picker, `TallBuilder`'s dock, `Showcase` — slice 4b.
- **Numbers**: this container restarted on another host mid-slice and draws slower, so the builder's repaint is compared on
  the new host: slice 3½'s code 155.6 ms median, slice 4a's 150.3 (`docs/neue-ui/shots/slice-4/builder-plain-paper`).
- The ratchet falls by 39 more entries.
- **Its fix** (`581b355`): on the tablet's narrow pool, Hide, Filters and Advanced took the whole search row and left the
  field no width, so the emulator walk's tap on the field opened the filters (android-smoke 47962131207, pixel_tablet).
  `SearchLine` (in `PoolPane.kt`) keeps the field at least 120 dp wide on one line, else gives it a line of its own with
  the words under it. The desk's pool head is unchanged to the pixel (the 1920 × 1080 shot compared). Its runs:
  android-smoke 47965106368 green on both emulators, build-app 47965106335. The line is one composable, `PoolSearchLine`,
  which PoolPane and `PoolSearchTargetTest` both use: at the tablet's (240, 256, 288 dp), the phone dock's (336, 392) and
  the desk's (372) widths the field keeps ≥ `SEARCH_FIELD_MIN` (120 dp) across and, to a finger, ≥ `TouchMetrics.MIN_PITCH`
  down, a finger's tap on its centre focuses it and presses nothing beside it, and the desk keeps one line. With 4a's
  one-row layout put back it fails: "the field is 13.0 dp across at 256 dp on a tablet".

**Slice 4b, the other pages** (boards `02-decks`, `03-settings`, `06-ai`, `08-prep`; the rest by the same rules):
- **Decks** (board `02`): rows with their covers, the name and its standing, counts, tags in words, the date; the row's
  actions in the tags' place on hover; `New deck →` and `Import…` in the bar, the search on the page's first line.
- **Settings** (board `03`): the page's subject and where it is stored (`Stored on this computer · v…`) in the bar (a
  claim's `detail`); rows with no rule between them, the label in a three-module column.
- **Prep** (board `08`): the event's name in the bar, its five tabs after it (a claim's new `after`, `BarSlot.Claim`) and
  `New event…` on the right; the events down the left in words (the open one in ink, the days left beside each), no rule
  beside them; the plan's choices as word rows; the odds' figure in Title with its range and games in words (the range
  line gone); the countdown without squares; the policy's rules as lines; each check of `Ready to register` with
  `Not yet`, `To do` or `Done` before it. Its heads are Labels across the Practice, Drills, Decklist and Day tabs.
- **The Ai panel** (board `06`): the head in words — the name with its mark, the model's line (a press opens quick
  settings), the context's figure (`≈40k`, no cells), `Crew…`, `Seminar…`, `More…`; what were icons (the brain, the
  history, a new conversation, the setup, Close) are in `More…` on every form. `Teach…  Guide  About you…` under it.
  `You` and Ai's name over the words, both in the column (no grey box); what Ai did as one quiet line joined by ` · `,
  a failed step in ink (`Could not: …`); the fact-check as a quiet line that opens; card names under a reply as words.
  The foot has no rule: the face, its name and `( ·_· )  what it is doing` (changed at once, no crossfade), the field
  without a box, `Picture…  Speak  Talk` and `Enter sends  Send`. `AiName` sets the name in Label everywhere.
  Headings and bold words in replies are Medium (two weights).
- **Every page's drawn boxes and lines** that were chrome went (44 hairline boxes, a dozen dividers across the Ai panels,
  the Mapper, Shootout, Format, Siding, Prep, the seminar and effects views). **Chosen rows** are the triangle before the
  row (`FocusMark`), never an inverted row: the Mapper's starters and lines, Stress sets and hands, Puzzles and their goal
  chooser, Training's ladder; Training's verdict is `Passed`/`Not passed` in words; Shootout's answer boxes take a
  heavier rule on hover instead of inverting; the phone dock's tabs are words with a 2 dp rule under the one in use.
- **Kept, by board `22`**: marks on cards are plates (Siding's OUT/IN, Shootout's tags, the Mapper's `Set`), as the
  duel's ATK/DEF plate is; the Mapper's share bars and plots are data, not chrome.
- Not yet: Siding's and Format's own chrome beyond the boxes, the start screen, the reader's controls, `CardViewer`,
  `Showcase`; `SearchStudio` and the dialogs are slice 5. The builder's panes wait for `LAYOUT.md` (§6).
- **The caption's paper halo** (approved 2026-12-08): on a flat ground each glyph of the caption is stroked first in the
  ground's colour, `TriangleCursor.HALO` (2 dp) outside the letter, then drawn in ink, so it reads over a dense column;
  shaped by the letters, never a rectangle (`CursorLayer`, `CURSOR.md` §1). Over a card it is still paper edged in ink.
- **The site, the coordinator's five conditions** (the publisher is this branch's since 3½):
  1. a closed list of files: `SitePublish.FILES` is `index.html` and the mark's five; `SiteLawTest` pins the list, holds
     every `upload` to the page or a mark file, one `http.put` and no delete, post or patch;
  2. take-down leaves the icon files (it never deletes) and now says so: "The icon files stay, so the address keeps its
     icon.";
  3. a file there that the app did not write is named before Publish: each upload keeps git's blob hash of what it wrote
     (`SiteState.written`, in `<data>/site/site.json`); the dialog reads the repository's hashes as it opens, and
     `SitePublish.foreign` names each file Publish would write over that holds something else (a file an older build wrote
     counts as the app's by `pageHash`/`assetsHash`), in the dialog's words before the person says yes (Publish waits for
     the reading);
  4. only the person's click (`SiteLawTest`, unchanged);
  5. the icon links are relative and og:url and og:image are built from the site's own address (`SiteHeadTest`).
- **Merged**: `main` at 28651ae (the 3DS port retired, the emulator walk's retry when Android never starts the app) and
  `claude/neue-ui-material` at 6c42621 (`MATERIAL.md`, `LAYOUT.md`, their pages and tools); NEUE-UI §9.2 now points at
  `docs/neue-ui/MATERIAL.md`.

**Slice 4c, the builder's panes** (`docs/neue-ui/LAYOUT.md`, kai's layout 2, One side column):
- **The grid** is `PaneBudget` (core): margins 24, panes 32 apart, a pane of n modules is 120n − 16. The pool is 344
  (narrow 224), the side column 344 (Ai 464, narrow 344), Groups alone 224; the deck keeps at least 520. While the deck
  would fall under 520 the steps come in order: the pool narrows, the column narrows, the pool becomes a layer, the column
  becomes a layer (`PaneBudget.solve`). A pane the person hid stays hidden and its step is skipped.
- **The deck's box** is `DeckBox` (core): sections 24 apart, band gaps 24, a name line of 20 over each band of the main
  deck (§5), the lens row 32 (a finger's 56) and a foot of 24. `DeckColumn` reads them; its side padding, rules and grid
  padding are gone (the deck runs pane edge to pane edge).
- **The side column** (`BuilderPage.SideColumn`): Groups and the card (the Groups part twelve lines, 360, on the desk; on
  touch as tall as it needs, leaving the card part 240), Groups alone, the card alone (`CardPart`, `Inspector.kt`: the card
  140 wide with `Copies in the deck` and `Artwork i / n` beside it, then its name, kind, standing, figures, text and the
  folds), or Ai (the panel docks in the column's place on the builder; the shell docks it on every other page).
- **Layers** (`PaneLayer`): a pane that does not fit comes out over the deck from its own edge on paper, until Esc, Back, a
  press outside, or its word or key again. The lens row says `Show cards` at its start when the pool is a layer or
  hidden, and `Show groups`/`Show card`/`Show Ai` at its end.
- **Groups in the column**: actions under the chosen group alone (the isolated one, else the selected card's), rows on
  lines of 24 on the desk, `More…` on the New group row (Share of the deck… opens over the page, `sharesAt`; the seven
  palettes, the one in use chosen). `Hide` is on the Questions line.
- **The phone**: the dock's tabs are `Cards · Groups · Card` (Card shows the last card read). Its upright deck height counts
  the same name lines the deck draws (`nameLines`), or the side deck ran under the dock's rule.
- **The pool's head wraps** rather than run out of a 224 pane: `SearchLine`'s words (a tablet's `Hide` first among them)
  and the lists row are `FlowRow`s. At the desk's 344 the field takes its own line, the words under it: the word controls'
  8 dp inset (§7, slice 5) is what keeps them off the field's line.
- **`LayoutWidthsTest`** (core jvmTest) holds the panes, the steps, the hidden panes and the cards to LAYOUT.md's tables at
  1920, 1600, 1440, 1366 and 1280 (laptop), the tablet both ways and the phone. Groups-on is held to "never above the table
  + 0.5" and "never below `tools/budgets.json` `builderCards`" and prints its share of the plain card (decision (a),
  2026-12-08: kai's copy-set rule for Fitted outranks §6's 90 %; LAYOUT §6 amended with the measured shares).
- **The Ai panel's head** never cuts the model's name: under 400 dp the provider is dropped and `Crew…`/`Seminar…` fold
  into `More…`.
- **Prep**: a value that cannot be typed into (the countdown's date and days) is set in Label in its row; one that can
  stands in Text under its own Label (board `08` is silent; proposed in type and spacing only, shot `prep-paper`).
- **Paper on the page**: a new law in `NeueUiLawTest` counts `.background(…paper)` outside `Grounds.kt`; the builder's,
  the start screen's, setup's, the phone panel's, the viewer's, the showcase's and the frame meter's grounds go through
  `hold()`. The World's windows, the reader, Present, the shot and Chessy's layers are content and keep theirs for now.
- The ratchet falls by 22 more entries (the paper law's first falls among them), and the Inspector's capitals are gone
  (`titlecase()` for an attribute's first letter: sentence case, not capitals).
- Not yet: the tablet's pinned strip of page numerals (56 dp) still takes width from the builder (LAYOUT §1 says the rail
  never does) — asked of the coordinator.

**Slice 4c's follow-ups** (the coordinator's acceptance, 2026-12-08):
- The tablet keeps its strip pinned (decision (a)); LAYOUT §1 and §6 amended, and `LayoutWidthsTest` works the tablet's
  rows out on the window less its 56 dp (tablet 1280: deck 544 × 672, groups on 52.9, off 54.4; tablet 800: 696 × 1152,
  85.7 and 69.6). The strip's words are at the kit's 12, never the tablet's larger text, 4 dp in from each side.
- A tablet's pool head: Advanced is under Filters (in the filters' own panel) and the count shares the Text / Side line,
  four lines before the first card where there were six. The card part stands a section's gap below a finger's Groups part.
- The Ai composer's hint is shown whole or not at all (`WholeOrNothing`), never "Enter…". The model's "…" stays (the kit's
  opens mark).
- The rule for forms, now NEUE-UI §6.11: an editable value stands in Text under its own Label; a value that is only shown
  is set in Label in its row.
- `PaneLayerTest`: a press outside a pane's layer puts it away and a press on it does not; Esc (`dismiss()`) and Back
  (`canGoBack()`, `back()`) put a layer away first. `tools/shoot.sh --layer=pool|column` photographs one (with
  `--width=900`).

**Material, part one** (`docs/neue-ui/MATERIAL.md`, kai's choice of 2026-12-08; parts two and three follow):
- **The port** is `core/look/material/`: `MaterialTile` (`material.js`'s `Ground`), `MaterialField`, `MaterialTables`, kai's
  `MaterialSettings` in the page's round-five shape, and `FdMath` (an `expect`: `StrictMath` on the JVM and Android, the
  page's own maths on wasm). It keeps `material.js`'s expression order, its 32-bit stores (read back as doubles before they
  meet), JavaScript's `Math.round`, V8's `hypot`, `toInt()` for `| 0` and `Int` arithmetic for `Math.imul`.
- **Held by** `MaterialGoldenTest` (the tables' hashes, kai's colour table, every step of the five golden cases: 305
  hashes, identical), `MaterialProofTest` (the band 0.01735–0.06691 to the last bit, ink 8.98 : 1, quiet 4.63 : 1; the most
  colourful pixel 0.0247 in OKLab, under card art's 0.046; ten minutes of rest at step 30 draws the same hashes) and
  `MaterialCadenceTest` (15 steps a second of awake time, the remainder carried, a late step never made up twice, at most
  four steps a span, a wake starting the cadence afresh).
- **The look**: `NuLook.MATERIAL` (`"material"`), its tokens in `MaterialLook` (white ink, quiet at 62 %, the flat paper and
  veil from kai's colour table, the band); Master UI's views get Material's paper, so the legacy surfaces stand on the
  ground's colour, not Dark's black. `NeuePreferences.material` (synced, `AiSettings.INTERNAL`: the contrast proof holds for
  kai's values) and `materialMotion` (this device's). Settings › Look offers Light, Dark and Material, and Motion under
  Material; Material is written with the theme Dark, so an older build reads Dark. The bar's switch leaves Material for Light.
- **The ground** is `MaterialGround.kt` (`:table`, the one file in chrome allowed Material's colour and motion): the CPU path
  (§4.4), the tile stepped on a worker at the cadence, resting with `Ambient`, each step written into one of two bitmaps made
  once per size (`GroundPixels`: Skia's own pixel memory through a direct buffer on the desk, `setPixels` on Android; the
  Lounge's page gets Light and Dark only) and drawn with one `drawImage` in its own layer. The ladder's first three rungs
  (15, 7.5, 5 steps a second by the last 30 steps' cost, changed at most every 10 s). The window's pointer feeds it from the
  window's root, never consumed.
- `tools/shoot.sh --look=material` photographs it. Measured here (software Skia, 1920 × 1080, two runs each): the builder's
  repaint median 168.5 and 152.4 ms on Light, 171.8 and 147.2 on Material — the difference is inside this machine's
  run-to-run noise of about 16 ms, so the ground's frame cost is under what the studio can tell apart here (§4.4's 2 ms is
  for the next measure, in CI's studio); 0 frames a second at rest on both; the heap 11–14 MB more (the tile's arrays).
  Shots: `docs/neue-ui/shots/material-1/`.

**Material, part two** (the shader path, `MATERIAL.md` §4.3; the CPU path stays, as the fallback rung with its own ladder):
- **The inputs** are core's `MaterialShaderInputs` (the uniforms; the field as 24-bit fixed point; kai's colour table; a
  window of the near layer's hashes) after `MaterialTile.stepForShader` (the clock, the field and the pointer, no tile
  pixels), held to `material.js` by `MaterialShaderInputsTest` against `docs/neue-ui/material/golden/shader-inputs.json`
  (26 steps, written by `tools/neue-ui-material/shader-golden.js`).
- **The shader** is `tools/neue-ui-material/material.sksl`, carried in `:table` as `MaterialSksl.SOURCE` (generated;
  `MaterialShaderParityTest` holds it to the file and draws it in Skia's 32-bit floats against the port's tile: 99.9926 to
  99.9997 % of pixels identical, at most 10 of 255 apart, over the cases).
- **The seam** gained `ShaderUniforms.floats` (`uTrail[40]`) and, on `image`, `nearest` (texel centres, no filtering) and
  `data` (numbers, never converted). The field and the hashes are data: on Android a buffer (`setInputBuffer`, never
  colour-managed), on Skia an untagged image (Skiko 0.144.6 has no raw image shader; its window surfaces are sRGB and an
  untagged image is read as sRGB, so nothing is converted). The colour table is colour (§4.5): an sRGB bitmap, so a
  Display P3 window on Android converts it as every other sRGB colour. Unconfirmed on a wide-gamut device.
- **In the app** `MaterialGround` compiles it once; the worker steps by `stepForShader` and writes the field into one of two
  small images, and the hash window (the cells in view and 64 more each way) only when the near layer passes its margin,
  each buffer only as it is about to be shown; the window's thread makes the brush once a step and fills one rectangle. A
  brush that cannot be made (a driver's refusal) sets `shaderBroke`, and the ground starts again by the CPU path.
- **Each platform's path** (`Platform.groundShader`, read where the window's root composes):
  - Windows, macOS and Linux on a GPU renderer (Direct3D, Metal, OpenGL): the shader.
  - The desk in software (Settings' renderer Software, or Skiko falling back at start; `skiko.renderApi`,
    `WindowFrames.api()`): the CPU path, ladder rungs 1–3 at 10 % of a core. Skia would run the shader there too, pixel by
    pixel on the CPU, which costs more than the tile. A fallback to software after the first window is counted keeps the
    shader (drawn in software, right but dearer) until the next start.
  - Android 13 (API 33) and up: the shader. Android 12 and below: the CPU path (`compileStageShader` is null there).
  - The studio: the CPU path (Skia in software); `--material-shader=true` draws the shader in software to photograph it,
    and the studio prints which path drew (`material ground: the shader path`).
  - The Lounge's page (wasm): Light and Dark only, as before.
- **Held by** `MaterialGroundPathTest` (`:neue`): both paths, through the composable, draw the port's first step, 100.0000 %
  identical each, the hash window at its margin.
- Not measured: the shader path's cost on a GPU. Nothing here has one (CI's studio is software too); the first number is kai's
  desk's, or the soak's.
- **On Android** `MaterialShaderAndroidTest` (instrumented, API 33+) draws `material.sksl` through `RuntimeShader` and the
  hardware renderer against the port's tile, at the desk's bar (§9).

**Material, part three, first pieces** (`MATERIAL.md` §6, §10):
- **The yields** are `GroundRest` (`:table`, beside the ground): counted holds by reason — a carry (`NeueDrag.held`), the
  pool's and the conversation's scroll, the deck's zoom re-fit, zen's cards picked up or boxed, and the memory guard past
  its warning. `HoldGroundWhile` reads its state in a `snapshotFlow`, never in composition. Both loops rest on
  `GroundRest.awaitMoving`, which waits on `Ambient.awake` itself (`AmbientLoopLawTest` accepts it by name).
  `GroundRestTest` holds the counting and a ground that takes no step while held.
- **Hold and recede, live.** `MaterialTile.setHolds` places the hold grid after the tile is built (the same arithmetic;
  `MaterialGoldenTest.aHoldAndARecedeGivenLiveDrawAsTheGoldens`). The kit's menus, tips and notices stand on `holdOver()`:
  on Material the rect is held (two at most) and the ground drawn again over the page there, its alpha a 12 dp blur made
  of two gradients. Panes keep `hold()`, the flat paper, since two rects would not go round. `recede()` on Material counts
  a recede (the ground 0.03 darker, layers at 30 %, time at 0.4×, its colour table made again on the shader path) and draws
  the receded ground over the page at the veil's alpha. A still ground (motion off, or resting) draws its frame again when
  a hold or recede changes, with no time passing. `LocalMaterialGround` is provided round the window's content.
  `MaterialOverPageTest`: a menu and a dialog, through the kit, on both paths: 100.0 % of pixels the port's held and
  receded tiles, within 2 of 255.
- **Part follows a phone's tilt** (§12): `MaterialTile.tilt` is the parallax's target (`MaterialTiltTest`); on a phone the
  sensor (`rememberDeviceTilt`) is listened to only while the ground may move, and read by the worker once a step. Light and
  Wake still follow the finger.
- **Nothing native per step** (`MaterialAllocTest`): the ground's bitmaps come through one counted maker; a second of
  steps makes none on either path.
- **The budgets** (`tools/budgets.json`'s `materialGround`, read by `tools/budgets.py`): the studio's `--material-cost=true`
  measures the ground on its own into `material.ground.json`. `groundMs` is whole 1920 × 1080 repaints of the ground alone
  less flat paper, at most 2 ms. `groundShaderCpuPct` is the shader path's CPU half at 15 steps a second, at most 3 % of a
  core. The CPU path's share and rung are printed, not budgeted: its ladder holds it. The studio job measures it
  (`build-app.yml`). A page's median with Material on less off would bury 2 ms in its own noise (about 16 ms here).
- **The desk's bitmap is in Skia's native order** (`GroundPixels.jvm`, `ColorType.N32`, BGRA on every shipped desk). The
  first measure put the ground's draw at **2.19 ms a frame**, over its budget: the RGBA bitmap was converted pixel by pixel on
  every frame. In the native order it is **0.02 ms**; the worker swaps red and blue once a step as it writes. The pixels are
  the same (`MaterialGroundPathTest`: the CPU path 100.0000 %, 0 of 255 apart).
- Measured here (my word only, software Skia, 1920 × 1080): the ground's draw −0.83 to 0.02 ms a frame, within this machine's
  noise of the paper's; the shader path's CPU 1.38–1.51 % of a core (`material.js` in V8: 2.4 %); the CPU path's step 26.5 to
  27.9 ms, 40 % of a core at 15 steps: on rung 3 (5 steps a second) still 13.9 %, over its 10 %, so the desk lands on rung
  four, as §4.4 predicts.
- **Rung four** (§4.4): the ladder is core's `MaterialLadder` (`MaterialLadderTest`), judging every step's cost as kai's pixel
  would have it, so rung four's cheaper steps never lift it off rung four. Below 5 steps a second at kai's pixel the CPU path
  steps a tile at twice kai's pixel (made the first time it is needed), the two being one ground: `copyStateFrom` hands the
  clock, the field and its parity, the pointer, holds and recede between them whole (`MaterialRungTest`: a tile handed
  another's state steps as one that ran all along). Before the ground rests or yields, kai's pixel is drawn at that same
  moment, so the still frame is always kai's. `MaterialRungFourTest` drives it through the composable (the ladder told steps
  are dear): moving, every 2 × 2 block whole; resting, kai's pixel (99.5 % of blocks broken, as at the start). Not measured on
  a desk yet: what rung four costs there (§4.4's V8 figure: about 3 %). `MaterialGroundState.rung` says the rung.

**The tablet's double-tap** (red on 0a09952 and d43c23b, green on 85b4132): both reds hold the same trace — the first
tap SELECTs card 7, the second, handled 1.8 s and then 3.2 s later by the app's clock, SELECTs card 37 (same column, three
rows down) and no burst joins them. The keyboard wait (db55c7b) changed nothing (`keyboard=false`). The burst counts by the
events' own times, so a slow frame alone does not break it; the trace now says, per tap, what the burst found and left,
the press's place and the card's, and which surface counted it (`TapSurface.trace`), so the next red says which of the
burst's three tests failed (`TapBurst`: gap, place, the anchor). **76d601b's green run read it**: "SELECT @7" is the walk's
earlier tap at (760, 180) that lets the keyboard go, not half of the double-tap; the double-tap is TAP on card 37, then
DOUBLE_TAP on its neighbour (771, 366) counted as 37's, then REMOVE. So in the reds the double-tap's second tap was never
counted at all — no tap line — and ended some other way: held past the long-press timeout (counted in real time, while the
events' own times are 60 ms apart), cancelled, or read as a scroll. The trace now says every way a card touch ends
(`touch HOLD|CANCEL|SCROLL|DRAG`); the next red names it.

**Slice 5, first pieces** (dialogs, menus and drawers; the coordinator's list for it):
- **The controls carry no transition** (the perf session's ask: Settings' idle machinery was the old controls'
  `animate*AsState` and `LaunchedEffect`s). Neue UI's controls change state at once and collect no hover of their own;
  `HoverFrameTest` drives a pointer in and out of an `Action`, a `Choice.row` and a `Toggle` on a hand clock: the same pixels
  every frame, no frame asked once it has moved. `--perf=settings` on this machine (my word only, software Skia), main
  7c734a52 against this branch: 6,648 composables on opening against 5,303; `LaunchedEffect` ×461 against ×49;
  `animateValueAsState` ×219, `animateColorAsState` ×196, `animatedColor` ×194 and `animateDpAsState` ×22 against none; the
  first frame 597 ms against 560 on the first open, 328 and 409 against 313 and 336 after.
- **`Choice.row`'s options say no caption**: they show their words, which the cursor repeated beside them.
- **`flushStart()`**: a form's first word control flush with its Label (board `04-dialog`), laid out 8 dp narrower and
  placed 8 dp to the start, its press reaching past the column's edge; only the line's first word control takes it (a field
  has no inset). `FlushStartTest`. The dialogs' bodies take it as they are redone.
- **The pilot, `OpponentDialog`** (board `04-dialog`), and the grammar every dialog body after it takes:
  - **`Form { }`** (kit, `NuKit.kt`): the body's parts a line (24) apart, the only separation (§6.13). `MuDialog`'s body has
    none of its own: until a dialog says `Form` its parts touch. Left so on purpose — spacing every dialog at once mid-slice
    would have spread the not-yet-redone ones apart around their old `FieldLabel`s.
  - **`Labelled(label) { }`**: a part that is not typed into, its `Label` over what it holds (§6.11); `Field(…, label =)` is
    the typed kind.
  - Old to new: `FieldLabel(x)` + `MuInput(…)` → `Field(…, label = x)`; a `FieldLabel` hint → into the label's words
    (`Its cards, 2 of 3`) or a quiet `Words` under the part; `Small`/`Help` → `Words` (`ink45` → `quiet = true`; `ink70`
    is ink); `Micro` head → `Label`; `Mono`/a shown figure → `Label` in its row; `Segmented` → `Choice.row(…,
    Modifier.flushStart())`; `MuSelect` → `Choice.menu` (already flush); `MuSwitch` → `Toggle`; `MicroLink`/`MuButton` →
    `Action` (`primary` the last of the footer, a verb with its object; `opens` for `…`, `goes` for `→`; no icons, no
    sizes); `HRule` → doubled space (`Space()` inside a `Form`); a `.border` box → nothing (a selected thing says so in
    Medium or by its badge); `Mu.colors` goes. A row of actions under a part takes `Modifier.flushStart()` on the row.
  - Shots `slice-5/opponent-{paper,ink,before-paper}` (`--opponent=Labrynth`: the studio has Labrynth's art, not Snake-Eye's).
- **Redone on it** (this push): `QrDialog`, `VersionsDialog` (a version is its words, `Now` in Medium), `SideChoice`, the
  group set's rename, `CardPicker` (no picked border; its order badge says it), Solve this turn, `CourseMonitor`, Heavy
  Swarm's journal, `VoiceDialog` with `VoiceModelChoice`/`VoiceSettings` (so Settings and the start screen take them too),
  and `QuickSettings`. Shots `slice-5/{qr,versions,rename-set,journal,solve,quick,voice}-{paper,before}`, `quick-ink`;
  `--open=qr|versions|rename-set|journal` in the studio. The ratchet with the pilot: the kit 1,833 → 1,779, boxes and lines
  510 → 505, one family 393 → 388, two fills one quiet 287 → 284.
- **Ai's dialogs** (the next push): `ContextPanel` (figures in words: the one figure in Title, what fills it a table of
  names, tokens quiet and shares right, §6.14, §6.19; the cells are deleted), Fine Tuning and Learn About You's launchers,
  the brain (`MemoryDialog`: the open file in Medium, no fills; the editor a multi-line field with no box; the review's
  rule doubled space), the living guide and the end report (`LivingDoc`: the three scores are Figures with what moved, no
  meter; the history chart stays, as data, §6.19; section heads a number quiet and a name in Medium, two lines above, no
  rule; a contradicted number in Medium), and the replay library. The setup wizard's and Fine Tuning's big choice is
  **`Option`** (it was a second `Choice`, which clashed with the kit's): its title in Medium ink chosen, quiet not, what it
  does quiet under it, no box, no inversion, nothing on hover. Shots `slice-5/{ai-context,ai-teach,ai-about,ai-brain,
  ai-end,ai-guide,ai-wizard,replays}-{paper,before}`, `ai-brain-ink`; `--open=replays`. The ratchet: the kit 1,779 →
  1,705, one family 388 → 370, fills 246 → 238, two fills one quiet 284 → 280, boxes and lines 505 → 502, three sizes
  134 → 131, icons 184 → 182, two weights 12 → 10.
- **Test scores** (`TrustDialog`, `ShootoutAblationSection`): each section's head a number quiet and its title in Title, two
  lines above where the strong rule stood; the sets a line apart; a score is a Title; the verdict a Label (`Do it yourself`
  in ink, the others quiet; no badge); busy is `Working` (no breathing square); the ladder's and the puzzles' scales stay,
  as data (§6.19). Shots `slice-5/{ai-trust,ai-ladder}-{paper,before}`, `ai-trust-ink`.
- **The app's own confirms** (forget everything, remove your picture, delete the deck; Format's delete the web and remove
  the deck; the Decks page's keep the unsaved deck), each a verb with its object; **the update dialog** (Release page goes,
  the download is words and a figure, §6.15); **the covers picker** (the card's own count mark says its place, no box of
  our own); **the goal editor** (a form: the name, each group's ask a choice in its row, the condition with the groups'
  names as words that add them). Shots `slice-5/{delete-deck,update,goal}-{paper,before}`.
- **Present's Restyle and Build with Ai**: forms; the ideas and modules words that stay on while chosen; the switches
  `Toggle`s, flush. Shots `slice-5/{restyle,brief}-{paper,before}`; the studio's `--present-mode=brief`.
- **The crews' starts and the seminars**: Start a crew (a form: what to do, the preset, the budget with its field, the
  orchestrator and agents' models as `Choice.menu`, card effects); Heavy Swarm's start (each order's connections words that
  stay on while on, `Toggle(bar = true)`, with their model, Only and Up; its `return@forEachIndexed` out of a composable loop
  is gone); the seminars' start, list and reader (the recording plates above them are the page's chrome, left for it). Shots
  `slice-5/{crew-start,swarm-start,seminar-start,seminars}-{paper,before}`; the studio's `--open=swarm-start|seminar-start|
  seminars`. The kit 1,642 → 1,608.
- **Shootout, the Mapper, the Duel page, the phone's remote, the site, the Lounge, the World** (eighteen sites): Shootout's
  hands behind a number (a trial a part; its date and stratum quiet, the verdict a Label; Erase asks with the primary last),
  Into the guide (each line a `Toggle(bar = true)` named Write), the substitute picker, Trust (one form: the answer in Medium,
  the switch, then the parts — the ceiling in Medium when it caps the bar, the kinds with their bars as data, the bar and Sure
  from as menus, the audits, the details) and the rubric; the Mapper's Map again (the runs in the footer, `RunButtons`
  deleted), Save as puzzle (goals as words that stay on), Compare with… (Measured by, Against, the cut cards, Add, Copies;
  the result's three Titles; running is `Working` with the hands as its figure; its `return@Column`s became a `when`) and
  Search the ratios (a call is a Label, a better one in ink; no badge); New duel (where, each seat's deck and name, the online
  part's code a Title by its QR with no frame), Ai and combos (three blocks, each led by its name in Medium; every setting a
  `Labelled` with its help inside), Replays (column heads Labels with no rule; the chart stays, §6.19), Teach Ai and Ai vs
  Ai (each seat a part; More options an action that opens); the phone's Your desk and its Heavy Swarm section (each section
  a `Labelled`; every `return@forEach` out of a composable loop an `else`; the signing action last); Publish the guide; the
  Lounge's two; the World's new file, rename and delete (a path keeps the code face, §6.5 B). **`Choice.menu` takes no
  `flushStart`**: it has no side pad of its own, so the modifier pulled it a word's pad left of its label (seen in the first
  Trust shot, fixed before the push). Shots `slice-5/{so-trust,so-rubric,so-trials,map-compare,map-compared,map-ratios,
  duel-setup,duel-ai,duel-records,duel-match,duel-puzzle,lounge}-{paper,before}`, `duel-setup-ink`, `so-trust-ink`; the
  studio's `--open=duel-setup|duel-ai|trials|compare|save-puzzle`. The ratchet: the kit 1,608 → 1,414, boxes and lines 493
  → 476, one family 354 → 344, icons 180 → 179, three sizes 129 → 128, glyphs the family lacks 88 → 86.
- **The tablet's drifting double-tap, df3b85e's red**: the trace now names every touch's end, and the second press left no
  line at all on the main deck's surface — not a tap, not a hold, not a cancel's — though it landed where the green run's
  did, on the neighbour at (772, 424). So no deck card's handler took that press (a press something above has spent is not
  a card's; a cancelled gesture writes nothing). Two lines more for the next red, still tracing only: every press a deck
  card hears (`down …`, before it is read), and every finger press as it leaves the window's last pass with whether
  anything spent it (`window press … spent=`, `pressTrace` in `WindowPointer.kt`); the ring holds 24 lines now.
- **6fc3907's tablet red was the keyboard, not the double-tap**: the walk tapped away 4.7 s after asking for the keyboard,
  the emulator's took 6.1 s to come up, and Android cancels a hide asked for mid-show (`ImeTracker: onCancelled at
  PHASE_CLIENT_APPLY_ANIMATION`, then `show(ime(), fromIme=true)` finishing over a field that had let go). The walk now waits
  for the keyboard to be up (ten seconds at most) before tapping away, as a person types first. The same race can leave a
  real tablet's keyboard up over no field after a very quick tap away: a candidate, not fixed here.
- **Present's New and modules, the takes, the art crop, the picture, backups, the help, the search pop-out**: New deck
  profile (a form; how the deck is told three choices as the wizard's `Option` is, the name in Medium when chosen, no frame;
  the looks stay swatches, slides being content); a module (its title a field; a matchup a `Toggle(bar = true)`; the deck
  picker's card has no frame and no badge, its mark leads its name in Medium — and its `return@forEach` out of a composable
  loop is gone; shout-outs' fields named; ✕ and the arrows are Take off, Earlier and Later); Takes (a take is words and
  actions with no box; Render the primary until there is a video; the render running is `Working` with its percent, the
  frame beside it on a quiet ground); Camera and microphone (each device a part, its picker and words inside; the level a
  figure that follows the voice, not cells — §6.19; this is also the start step's, `RecordDevices`); the art crop (Cancel,
  Auto align, Whole card, Replace the art last; the drop ground a step darker while a picture is held over it, no frame);
  the picture's Close; Settings' Restore a backup (a backup a row, its date in Medium); the help (`HelpDialog`: no rule under
  each row, heads as Labels; the key table in two columns, rows two lines at most — it stood in seven columns of two
  scopes each, every row cut to a few letters, `slice-5/help-before`); the search pop-out (Text a `Toggle(bar = true)`; no rule under its bar; two gutters of space
  between its panes where `VRule`s stood; the listed card's tick stays, as a card's mark). Shots `slice-5/{present-new,
  present-add,takes,record-setup,rendering,crop,help,search-studio}-{paper,before}`, `present-new-ink`, `search-studio-ink`.
  Restore a backup is not shot (its open state is the Settings page's own `remember`). The ratchet: the kit 1,414 → 1,333,
  boxes and lines 476 → 455, icons 179 → 169, one family 344 → 339, two fills one quiet 279 → 272.
- **Not redone here, and why**: the Mapper's The board, The starter and Weights and filters and Stress's Through … are
  dialogs only on a phone, round the page's own panes (slice 4b's); Chessy's gift chest (`GiftDrawer`) is in the room the
  performance branch is working on. **The menus**: every one of the 32 files hands `MenuEntry` data to the kit's `Menu`,
  which draws board 05 since slice 2 (paper ground with no edge, entries a line, groups half a line apart, keys right in
  Label quiet; shots `slice-2/settings-menu-*`); their words were read, not changed.
- Next: slice 6, per the plan.
- **Slice 6, the Duel** (c2ff514, board 07-duel, §12): the score column, phases, chain, open piles, verb menu, life-point
  pad, bands, the Spotlight, the Shortcut window, the selection and order windows, the log, the inspector and the key
  table, the bar, the replay bar, Ai vs Ai's status, the online bar, Ai's cues and the microphone are words, Labels and
  actions on the ground held for them. The table's marks stay, quietly: zones a 1 dp quiet outline, pile names in Label,
  the focus the cursor's triangle at the card's corner, the Spotlight's and the Shortcut's dim and rings in
  `DuelTable.kt`; the marks on a card in `cards/CardMarks.kt`. A pick's name breaks between words, and a token's face
  under 72 dp sets its name in Label (f635aeb). Shots `slice-6/duel-*`, before and after.
- **Slice 6, the World** (55e146d, 0eeb2a8): every window keeps its ink title bar, its title in Label on ink with its
  tools in paper beside it, and a 1 dp ink edge for the 3 dp keep-out, all drawn in `WindowFrame.kt`; the taskbar, the
  launcher, the switcher, the tray, the phone's dock, the browser's chrome, Thoughts, Instruments, the Library, Files, the
  Editor, the Terminal and Ai's apps' widgets are words on the ground. Apps are named in chrome; their icons stay the
  desktop's own (`IconPaint.kt`). The paint's own words live in `WorldPaint.kt`. Thoughts says what it did in a word
  (19ee53b). Shots `slice-6/world-*`.
- **Slice 6, Present** (bdcc1ed, 19ee53b): the editor's bar is verbs in Text, Present last and in Medium; the properties
  panel is a form (Labels, Amounts, Choices, On Off); the sorter, the presenter console, the recording bar and the export
  lose their wells; a slide's edge on the page is one quiet line. The editor's marks over a slide (safe margin,
  selection, handles, camera frame, guides, marquee) are in `present/SlideMarks.kt`, named in the law; kai decides
  whether they stay. Shots `slice-6/present-*`, including `present-canvas-marks.png`.
- **Slice 7, the Lounge's page** (dac583d): the lobby, a room, its seats, Ai's line, the match, getting ready, kai's room
  settings, the chat and who is here are lines of words with their presses at the end; "Legal" / "Not legal" in words.
  The browser's shell (passcode, name, bar, the reconnecting note), its decks page and Settings › The Lounge use the
  kit. `tools/lounge/smoke.sh` clicks where the page now draws and passes end to end. Shots `slice-7/`. Not shot:
  Settings › The Lounge (too tall for one picture) and the siding strip between games.
- **Slice 8, the law switched over** (2026-12-08). Every page's chrome is on the kit (part one, 145 files). Master UI's
  kit, its theme files and `MasterUiLawTest` are gone, with their rules ported into `NeueUiLawTest` (part two). A dialog
  stands on a paper field (kai, 18:55Z). The law then refuses: the ratchet is deleted (§4). Content left in chrome's tree
  moved into files of its own, each named in the law with exactly the laws its drawing needs (the lead's ruling,
  2026-12-08; NEUE-UI §13's table; the app's mark, `shell/NeueMark.kt`, the eighteenth). Three came out split rather than named whole, because each held chrome: the chat's chart
  (`ChartMarks.kt` holds its marks; the title and the legend's words stay in `ChatBlocks.kt`), `Main.kt` (`CrashReport.kt`
  and `WindowIcons.kt`) and the deck's drop marks (in `Pieces.kt`, the bar drawn as a rect, a line). The one rule made
  precise rather than excused is `.copy(alpha =` on a receiver the file declares with a non-colour type (`val built:
  ElementState`). `theCrashReportIsThemeFree` holds the crash report to CLAUDE.md, and `namedAllowancesAreExact` fails an
  allowance a file no longer needs.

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

Started in slice 2: `NeueUiLawTest` counts each law's breaches by file (chrome only; content and the play marks' files
are outside) and fails when any count rises above `tools/neue-ui/ratchet.json`; a count that falls is printed for the file
to follow. After slice 2 (with main merged): boxes and lines 630, fills 318, icons 279, one family 445, two weights 21,
three sizes 145, two fills one quiet 435, no capitals 63, Master UI's kit 1,965 (its names, the forwarders' own
definitions included), glyphs the family lacks 111. Lower it with `-Dneue.ratchet.write=true` on `:neue:jvmTest` (the
test task hands the property on since slice 5; before, it never reached the test), or by hand. The write puts the laws in
the test's own order, so a hand edit that adds a law keeps that order or the next write moves its block. Slice 8 set every count to zero and it refuses.

**Gone in slice 8.** `tools/neue-ui/ratchet.json`, the test's writer and the Gradle property are deleted. `NeueUiLawTest`
now refuses any breach in chrome (`chromeKeepsEveryLaw`, a line a breach), and content left in chrome's tree lives in files
named in its `named` map, each with exactly the laws its drawing needs (`namedAllowancesAreExact` fails one it no longer
needs). `MasterUiLawTest` is deleted; its rules run in `NeueUiLawTest`.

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

0. **Now** (2026-12-08, evening): slices 1–8 are built and green on CI, and kai's decisions are in (a legal deck in
   words, the rail 232, the drawer's veil, the dice clear of the opening roll's words). Slice 8½, Material, is built
   (the look in Settings, the shader path, `hold` and `recede` live) and waits on kai's own eye. Slice 9, the docs, is
   under way: NEUE.md §2 and §2d, CLAUDE.md's Neue section, both READMEs and `docs/master-ui/` as history are written;
   §3's budget is re-measured; the README pictures (`shots.yml` on this branch, never on `main`) are what is left of it.
1. **Before "Neue UI whole" can be a release checkpoint** (the lead's decisions, 2026-12-08 evening): Material is held back
   from Settings and from Ai's settings until kai has seen it (built, not offered); the phone polish of slice 9's pass goes
   in first; `main` is merged once the perf session's `FaceCadenceTest` is deterministic there; then the release on both
   tracks, its notes saying the stored preferences that arrived (`look`, `logo`; no schema change, `OldDataTest` holds both).
   The APK is at v1.4.98: the next is v1.4.99, and the one after it v1.5.0.
2. **Owed** (the lead: not now): a studio scene of a Lounge room between games, so the siding strip (`SidingStrip`) is shot
   once. Settings › The Lounge is shot (`slice-9/settings-lounge.png`).
3. **Done for the checkpoint, kai's words of 2026-12-08 evening** (pictures in `slice-9/`):
   - *"the side deck foils seem to be warped"*: from slice 4c to slice 8 part one each section drew the old rule as 12 dp
     the fitter did not count, and the side deck was pressed to 64 × 69. A deck card is now laid out at its fitted size,
     unbounded, and `DeckAspectTest` composes the real `DeckColumn` at seven shapes and refuses a card off 59:86, a card in
     the paper under the deck, or two cards over each other (`side-deck-*.png`).
   - *"top left corner doesnt need the logo … the app icon itself though should be Ai"*: the corner is the page's title
     alone, and its press opens the index; `AppLogo.kt` is gone. The Logo setting left Settings (`logo` kept, internal,
     `OldDataTest`); the window's icon is Ai's but while Ai is disabled; the APK's launcher is Ai's mark, adaptive with a
     monochrome layer (`make_mark.py --app`'s `apk()`; `drawable-nodpi/ic_launcher_ai*.png`; the old cards foreground is
     deleted). The launcher component is unchanged, so a pinned icon stays.
   - *"Main 40 - Extra 15 - Side 15"*: the row over the main deck says the three counts on one line (`DeckCounts`), the
     longest form that fits, said in full to a screen reader; the 40–60 range and "out of range" are gone (NEUE.md §3).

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
  deck's Use (427 → 446), and CI's Browser job failed with "kai never heard the room's chat"; slice 2 moved them again
  (the chat 504 → 492, Sit 1104,345 → 1128,357, Use 1219,446 → 1224,448: a rule is now 12 px of space, and an action's
  target is its words plus a few pixels, no longer a box). The table's throw (668,635) held. Fix them from the job's
  `lounge-smoke` artifact (its numbered screenshots), and prove it locally: `./gradlew :guest:guestBundle
  -Pmastertool.android=true`, then `NODE_PATH=/opt/node-tools/node_modules tools/lounge/smoke.sh`.
- **A word control's padding is part of its width** (`Action`, each option of `Choice.row`: `WORD_PAD` either side), so
  in a column its words stand 8 dp in from the Label above them (Prep's plan, Settings), where the boards align them.
  Moving the words back by an offset would also move their hit area and close up the bar's gaps; the fix wants the hit
  area grown outside the layout bounds instead. Slice 5's, with the dialogs' fields.
- **A field at rest shows its start** (`FieldStartTest`, fixed on `da7ccbf`): a group's name field had kept a horizontal
  scroll from an earlier, narrower frame ("abrynth engine" at 900 dp). The kit's `Field` puts its caret at the start while
  unfocused, and at the end when focus arrives by keys, never by a press, which places it where it lands.
- **A finger's drifting double-tap lands in the gap between two cards** as often as on the neighbour, and no card's box
  reaches there. The tablet's walk failed on it three runs running (bddd4f0, da7ccbf, d355f23); the trace showed the first
  tap read card 37 and the second reached nothing; the shots measured the second tap at 772 dp, in the 11 dp gap between
  columns eight and nine (765 to 776.5), in green runs and red alike. Why it passed before is not known. Fixed by
  `gapTaps`: a finger's tap in a section's gaps counts with the section's taps (`GapTapTest`, which fails without it).
- `WindowHandoverTest.aHandoverCalledOffBringsTheTreeBack` is frame-timing and flaky on CI (failed once on `dbf48e2`, passed
  on its re-run and 3 of 3 locally). Re-run, don't chase it.

- **Maven Central answered about half of all requests with 429** in this container (2026-12-07), and Gradle stops at the
  first: a cold cache takes dozens of tries. A loop of `./gradlew …` with a short pause gets there (each try caches
  more); a local init script pointing at a mirror was refused by the permission system (kai's to approve, on the
  coordinator's list). **Let CI be the compiler**: push, read the job's log, fix forward with one push per fix.
- **Every push that touches `app/` cancels the branch's running build-app and android-smoke** (both are
  `cancel-in-progress`); pushes of `docs/` alone start neither. Batch code into one push and wait for both.
- **The "before" numbers** came from a git worktree at the slice's base (`git worktree add … 2ee03ec`) with only the
  studio's new flags copied in. That base still leaked native memory per frame (main's fix came later): its studio was
  killed (exit 137) after a few thousand frames, so each measure ran in its own process.
- **`NeueUiLawTest` writes its own ratchet** with `-Dneue.ratchet.write=true`; the first file was seeded by a Python port
  of its patterns (the build was not there yet). A merge of `main` can raise a count (main's Settings row did): lower or
  raise the file in the merge commit, never loosen a pattern.

## 8. CI and numbers at writing

**Slice 1**: build-app 47923458998 on `e4fa1a4`, every job green; Android smoke 47909918818 and 3DS 47909918940 green on
`dbf48e2`.

**Slice 4's runs of record**: 4a on `3dd8f95` — build-app 47962131157 green; android-smoke 47962131207 red on
pixel_tablet only (the search field, §2), fixed by `581b355`: android-smoke **47965106368** green on both emulators,
build-app **47965106335** green (its Browser job passed on the coordinator's one re-run after core's timing test
`DuelScaleTest.theBriefOnAFullTableAndTheMenusSpeed`, which this branch does not touch). 4b on `c5c3df1` (with the merges
of `main` 28651ae and `claude/neue-ui-material` 6c42621): build-app **47972884291** and android-smoke **47972884316**,
**every job green** (soak skipped as on every push). The studio job's budgets: every page within, 0 frames a second at
rest on all seven. Locally on the merge: `:core` 4,691 tests and `:neue` 417, no failure.

**Slice 4c's runs of record**: `84ddd1a` — build-app **47984377320** and android-smoke **47984377311**, every job green
(soak skipped); the studio's budgets: builder 102.2 ms median of 530, builder-ai 106.5, builder-chessy 110.8, builder-kai
104.4, 0 frames a second at rest on all seven pages (4b's run 47972884291 read the builder at 270.0 ms; runners differ, so
no cause is claimed). The touch fix `045e020` with the shots, head `8fa2422` — build-app **47987347900** and android-smoke
**47987347910**, every job green. Locally: `:core` 4,689 tests and `:neue` 417 (twice), no failure.

**Slice 2's run of record**: build-app **47945210990** and android-smoke **47945210864** on `d2c0d9b`, **every job green**:
Core tests, Neue Master Tool, Android APK, Studio shots and budgets, Mapper trainer, Browser (WebAssembly, with the Lounge
walk), and both emulator walks (pixel_7, pixel_tablet); soak skipped as on every push. Before it, `4314d99` (build-app
47940191490, android-smoke 47940191446) failed in two places, both fixed in that one push: the phone's walk found no
`Download` (an action's `…`/`→` had joined its name: now drawn apart, under `clearAndSetSemantics`, held by
`ScreenReaderTest.anActionIsNamedByItsWordsAloneNotItsEllipsisOrArrow`), and the Lounge walk's chat was never heard (a
field took presses only on its text line, and the walk's clicks had moved: §7). Earlier runs on `235ab3d`, `6e4772c`,
`ade5b88` and `68c21d9` were cancelled by the next push. The `:core` suite here: 4,692 tests, 0 failed, on the merge with
main.

**First frames** (the studio, `--measure-open=`, 1920 × 1080, software Skia on this machine; the first opening cold, then
the median of five; Settings is opened from the builder, the dialog and the menu over Settings):

| | before (2ee03ec, three runs) | after (slice 2) |
|---|---|---|
| Settings | cold 276–306 ms, median 208–248 ms | cold 221 ms, median 208 ms |
| A dialog (the delete confirmation) | cold 26–29 ms, median 22–23 ms | cold 29 ms, median 21 ms |
| A menu (Export's) | cold 26 ms, median 13.5 ms | cold 28 ms, median 7.7 ms |

No opening got slower; Settings' cold opening and the menu got faster. (Neither page falls idle within 40 frames in either
tree while input is fresh: Ai's face in the bar animates while `Ambient` is awake. At rest, after it settles, slice 2's
Settings asks for nothing: `restFps` 0.)

**The cursor's frames**: `CURSOR.md` §3 — 952 for 952 moves before, 26 after (100 over a denser sweep of 5,712 moves
crossing 31 targets).

**Settings at rest** (`--measure=true`): median repaint 7.1 ms before, 6.2 ms after; the builder, duel and phone numbers
are the `*.measure.json` beside the shots.
