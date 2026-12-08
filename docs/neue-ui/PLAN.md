# Neue UI — the plan

The order Master UI is replaced in, what each slice proves, and what ships when. `NEUE-UI.md` is the system;
`INVENTORY.md` what is being replaced (1,441 marks of chrome in 148 files). **Master UI is replaced, not kept as an
option**: at the end there is one look, in Light and Dark, and Material — the in-between, designed in its own round
(`claude/neue-ui-material`, ending in `docs/neue-ui/material/MATERIAL.md`) — built from its spec.

## 1. How each slice is proved

- **CI green on every job** of `build-app.yml` on `claude/neue-ui`, and `android-smoke.yml` dispatched on the branch for
  every slice that touches what the APK draws (all of them but docs).
- **Studio shots** for desk, tablet and phone, in Light and Dark (`tools/shoot.sh … --theme=`; the phone at
  `--form=phone --width=1080 --height=2400 --density=2.625`), compared with `tools/compare.py` against the slice before,
  and against the boards in `docs/neue-ui/boards/` by eye. The `studio` job's frame and memory budgets
  (`tools/budgets.json`) must hold: **nothing in the kit requests frames at rest** (state changes are instant, §5) and a
  modifier on every card stays a `Modifier.Node`.
- **No page gets slower** (kai, 2026-12-07: cards stutter today and opening things is slow). Each restyled page is
  measured against the same page on `main` with the studio's frame budget (`--measure=true`, the `studio` job's
  `*.measure.json`): frame time and memory at rest and while the deck moves, and the time to open the page and its
  heaviest dialog. A slice that moves any of them the wrong way is not done.
- **`:table` stays portable**: nothing in the kit leans on the JVM (`SharedPortabilityTest`; the `web` job compiles it for
  wasmJs). The Lounge's page draws the same kit.
- **A ratchet** from slice 2: `NeueUiLawTest` runs from the start in *counting* mode — it reports each law's breaches by
  file and fails if any count **rises** over the number committed in `tools/neue-ui/ratchet.json`. Each slice lowers the
  numbers; slice 8 sets them all to zero and the test refuses for good. `MasterUiLawTest` keeps running until then.
  (Done in slice 8: the ratchet, its file and `MasterUiLawTest` are deleted, and the test refuses.)

## 2. The slices, in dependency order

| # | Slice | What changes | Done when |
|---|---|---|---|
| 1 | **Tokens and fonts** | `NuColors`, `NuType`, `NuGrid`, `NuMotion`, `NuTheme` in `:table`'s `theme/`. Instrument Sans moves from `neue`'s resources to `:table`'s (`guide_instrumentsans_*.ttf`, so the kit and `BookType` read one copy; `tools/fonts/instrument_sans.py --check` follows the path), with the Inter fallback. `MuColors`/`MuType`/`MuTheme` become views of the new tokens (`ink70` → ink, `ink45` → quiet, `ink25`/`ink12`/`ink06` → their nearest until their users go). The preference `look` (§3). | The app runs in Instrument Sans at three sizes with today's components; every old name compiles; shots of all pages in both looks |
| 2 | **The kit** | `Action`, `Glyph`, `Field`, `Choice.row`/`.menu`, `Toggle`, `Amount`, `Menu` on a ground, `NuDialog`, `NuDrawer`, `Note`, `Keys`, `Working`, `Label`/`Words`/`Title`/`Figure`; **the triangle cursor** (§8: `NeueCursor` in `neue/cursor/`, its placement arithmetic in core with tests, its spec
`docs/neue-ui/CURSOR.md`; Crop caption, `FamilyCursor` and `CropCaption`'s frame deleted, the hooks kept), tooltips into
its caption, and focus as the small triangle (§6.6). The kit draws on a `Ground` (§9.2) with Light and Dark as flat
grounds. The `Mu*` components become forwarders onto them (deprecated, same signatures). `ScreenReaderTest` on the new kit. The ratchet starts. | Every screen already looks Neue wherever it used kit components; `ScreenReaderTest`, `KeepsPressesTest` green; a kit board shot against `00-specimen`; **first-frame time** for opening Settings, a dialog and a menu, before and after, from the studio (the numbers handed to the performance session's budget file); **the cursor's frames** across a Settings sweep, before and after (`CURSOR.md`); a menu opened over Settings or Prep, where an edgeless ground is hardest to read (if it fails: more padding or the local `hold`, never an edge) |
| 3 | **The shell and bars** | `Shell`, `PhoneShell`, the rail, `TitleBar`, `PageHeader`, `TabBar`, `PhoneBar`, `Drawers`, the palette (`Palette`, `NeuePalette`), zen's corner; icons out of the bars (words, §3.3), `MacChrome`'s menu unchanged; **Chessy's line** (NEUE-UI §15: `chessy` in JetBrains Mono with her mood's emoticon, `ChessyFaces` in core with a coverage test, the ears mark out of chrome, in the bar, the panel's head, bylines, Settings, the phone's bar) in kai's chosen treatment | `01-builder`'s bar and the phone's bars match the boards; immersive and the handover still pass `WindowHandoverTest` |
| 3½ | **The logo and the outside mark** | NEUE-UI §16: `NeuePreferences.logo` (`"ai"`/`"basic"`, synced, `AiSettings`, `OldDataTest`), the bar's logo, the window and Dock icon live, Android's two launcher aliases, the installers' icons as Ai, the basic logo when Ai is disabled. §17: the mark's SVG and PNGs (generated from `AvatarGeometry`, like the boards' face), the site's head and asset files in `core/site` (tested in `SitePublishTest`; publishing stays kai's click), the connector's icon handed to the coordinator | the setting switches the in-app logo and window icon live; a site published in the studio carries the head and files |
| 4 | **The pages** | Builder (`PoolPane`, `DeckLens`, `GroupsPanel`, `Inspector`, `CardViewer`, the slides box → numbers), Decks, Siding, Format, Prep, Settings, Start, Shootout, Mapper (busiest), the Ai panel and chat (`AiChat`, `FaceStrip`, `ContextPanel`), the reader's controls | Each page against its board, desk and phone, both looks |
| 5 | **Dialogs, menus and drawers** | the 72 `MuDialog` sites (one look already from slice 2; this slice redoes their bodies: fields, choices, footers on the grid), the 32 menu files, `SearchStudio`, the art crop, the update dialog | `04-dialog`, `05-menu` match; Back closes every one (`Overlays.dialogs`) |
| 6 | **The chrome of Duel, World and Present** | Duel: the bar items, score column, phases, log, keys, `VerbStrip`, `Spotlight`, `ShortcutWindow` (the most-boxed file, 55 marks), the chooser, the LP pad; the zones redrawn (§12: quiet 1 dp outlines, names in Label). World: taskbar, launcher, `TabStripView`, the system apps' chrome; windows redrawn (§12: title in Label, 1 dp edge). Present: the editor's toolbars and `PropsPanel` (the slides are content). The builder's piece outlines, tabs and selected card are redrawn in slice 4 (§12) | `07-duel` matches; `DuelFeedbackTest`, typed duel, the Lounge smoke walk green |
| 7 | **The Lounge's page** | `:guest`'s own screens (`DecksPage`, lobby, rooms) onto the kit; the table is already done in slice 6 | `tools/lounge/smoke.sh` green; a web shot |
| 8 | **The law switched over** | `NeueUiLawTest` refuses (ratchet at zero); `MasterUiLawTest` deleted; the `Mu*` forwarders and `Icons.kt`, `HRule`, `Progress`, `Hatch`, `Breathe`, `Micro` and Inter-as-the-face deleted (Inter stays for the PDFs); `Mono` becomes chessy's line alone, JetBrains Mono held by the law to it and to code (content) | no `Mu` name left in `neue/`, `table/`, `guest/`; the test green |
| 8½ | **Material** | from `MATERIAL.md` once kai has chosen: its ground (`MaterialGround`, a shader or tile), its `ink`/`quiet`, `recede`, `hold`, `still`; the `look` value `material`; its two exceptions in the law; its frame budget in `tools/budgets.json` | the ground's contrast measured over its band in a test; still under reduced motion; stops unfocused |
| 9 | **Docs** | `NEUE.md` §2 rewritten for Neue UI, §3's budget re-measured; `CLAUDE.md`'s Neue section; `docs/master-ui/` marked history; `README` pictures re-shot (`shots.yml` on the branch before the fast-forward) | — |

Slices 4, 5 and 6 can run in parallel once 3 is green (subagents allowed), each a set of independent files; one finished
CI run per SHA reported.

**Merging.** The performance and operator branches land on `main` first; this branch merges `main` when told (never a
rebase). They touch the kit: the forwarders keep the `Mu*` API source-compatible through slice 7, so their code compiles
unchanged on this branch. Slice 8 is the one place compatibility ends; anything they add with `Mu*` after slice 8 has to
move, and the coordinator hears of it first.

## 3. Stored data

- **`NeuePreferences.look: String = "light"`** — new, synced (`SyncedPrefs.SYNCED`), described in `AiSettings`. Values
  `light`, `dark`, later `material`; unknown values read as `light`. **`theme: NeueTheme` stays** and is written as the
  nearest of `PAPER`/`INK` on every save, so an older build — which decodes the whole document or falls back to every
  default — reads a document it can decode and a sensible theme. On first read of a document with no `look`, `look` is
  taken from `theme`. `OldDataTest` gets both shapes (a document with only `theme`; one with `look = "material"` and
  `theme = PAPER` read by today's decoder). `NeuePreferencesTest` holds the mapping.
- **`contrast`** keeps its values (`standard`, `high`).
- **Present's themes** keep their ids (`paper`, `ink`; `PresentPrefs.startTheme`/`themeChosen` untouched). Their names in
  the editor may become "Neue Light"/"Neue Dark" — names only, never ids — and the slides themselves are content.
- Nothing else stored changes: no schema, no deck payload, no file under `<data>`.

## 4. What ships, when

- **No release until slice 6 is green.** A release between slices would put half the app in each look — the "style
  whiplash" kai named for the guide. The branch carries the work; the coordinator sees each slice by its shots.
- **One release on both tracks after slice 8** (the coordinator's call, 2026-12-07: no early desktop pre-release unless kai
  asks; kai's PC updates from the neue track) (neue-v and v, next patches; the APK because `:table`, `:builder` and
  `sharedMain` change), its notes saying the stored-preference change (`look`) and that Master UI is gone.
- Slice 9's docs ride the release; `NEUE.md` and `CLAUDE.md` change only in their Neue UI sections.

## 5. kai's answers (2026-12-07), and what they changed

| Decision | kai said | The plan |
|---|---|---|
| **Material** | an in-between version: a subtle, coloured, animated pixel matrix; its own design round | the system gives it slots (`NEUE-UI` §9.2); slice 8½ builds it from `MATERIAL.md`; no token here assumes a flat ground |
| **The rule's reach** | chrome only; marks on cards and play surfaces stay, redrawn quietly | `NEUE-UI` §12; board `22-play-marks`; slices 4 and 6 redraw them |
| **The cursor** | a new one, a triangle, captions kept with no box | `NEUE-UI` §8; board `21-cursor`; slice 2 builds it and deletes Crop caption |

## 6. Risks

- **Discoverability of words-as-buttons.** A verb at a line's end reads as a press on a page of words; the boards are
  the test, and kai's eye on them. If a page proves ambiguous, the answer is placement and `…`/`→`, never a box.
- **Width.** Words are wider than icons. The builder bar on the board uses about 1,100 px of 1,920 for its actions; slice 3 measures it at 1366 and 1280, and under what fits groups
  move into `More…` as the phone's do (the rule in §3.3), and the bar's shortest form is a studio shot at 1280.
- **Hover is the caption alone.** With no frame round a target, a word that is pressable says so only through the
  caption beside the triangle; if kai finds a row of verbs too quiet under the pointer, the answer is a fuller caption,
  never a box.
- **Ratchet churn with two other branches** landing kit changes: the ratchet file is merged like code, and a rise from a
  merge is fixed in the merge commit.
