# Neue UI — the plan

The order Master UI is replaced in, what each slice proves, and what ships when. `NEUE-UI.md` is the system;
`INVENTORY.md` what is being replaced (1,441 marks of chrome in 148 files). **Master UI is replaced, not kept as an
option**: at the end there is one look, in Light and Dark (and Material when kai has said what it is).

## 1. How each slice is proved

- **CI green on every job** of `build-app.yml` on `claude/neue-ui`, and `android-smoke.yml` dispatched on the branch for
  every slice that touches what the APK draws (all of them but docs).
- **Studio shots** for desk, tablet and phone, in Light and Dark (`tools/shoot.sh … --theme=`; the phone at
  `--form=phone --width=1080 --height=2400 --density=2.625`), compared with `tools/compare.py` against the slice before,
  and against the boards in `docs/neue-ui/boards/` by eye. The `studio` job's frame and memory budgets
  (`tools/budgets.json`) must hold: **nothing in the kit requests frames at rest** (state changes are instant, §5) and a
  modifier on every card stays a `Modifier.Node`.
- **`:table` stays portable**: nothing in the kit leans on the JVM (`SharedPortabilityTest`; the `web` job compiles it for
  wasmJs). The Lounge's page draws the same kit.
- **A ratchet** from slice 2: `NeueUiLawTest` runs from the start in *counting* mode — it reports each law's breaches by
  file and fails if any count **rises** over the number committed in `tools/neue-ui/ratchet.json`. Each slice lowers the
  numbers; slice 8 sets them all to zero and the test refuses for good. `MasterUiLawTest` keeps running until then.

## 2. The slices, in dependency order

| # | Slice | What changes | Done when |
|---|---|---|---|
| 1 | **Tokens and fonts** | `NuColors`, `NuType`, `NuGrid`, `NuMotion`, `NuTheme` in `:table`'s `theme/`. Instrument Sans moves from `neue`'s resources to `:table`'s (`guide_instrumentsans_*.ttf`, so the kit and `BookType` read one copy; `tools/fonts/instrument_sans.py --check` follows the path), with the Inter fallback. `MuColors`/`MuType`/`MuTheme` become views of the new tokens (`ink70` → ink, `ink45` → quiet, `ink25`/`ink12`/`ink06` → their nearest until their users go). The preference `look` (§3). | The app runs in Instrument Sans at three sizes with today's components; every old name compiles; shots of all pages in both looks |
| 2 | **The kit** | `Action`, `Glyph`, `Field`, `Choice.row`/`.menu`, `Toggle`, `Amount`, `Menu` on a ground, `NuDialog`, `NuDrawer`, `Note`, `Keys`, `Working`, `Label`/`Words`/`Title`/`Figure`; the cursor's caption in Label and tooltips into the caption (§8, per kai's answer); focus as the marks (§6.6). The `Mu*` components become forwarders onto them (deprecated, same signatures). `ScreenReaderTest` on the new kit. The ratchet starts. | Every screen already looks Neue wherever it used kit components; `ScreenReaderTest`, `KeepsPressesTest` green; a kit board shot against `00-specimen` |
| 3 | **The shell and bars** | `Shell`, `PhoneShell`, the rail, `TitleBar`, `PageHeader`, `TabBar`, `PhoneBar`, `Drawers`, the palette (`Palette`, `NeuePalette`), zen's corner; icons out of the bars (words, §3.3), `MacChrome`'s menu unchanged | `01-builder`'s bar and the phone's bars match the boards; immersive and the handover still pass `WindowHandoverTest` |
| 4 | **The pages** | Builder (`PoolPane`, `DeckLens`, `GroupsPanel`, `Inspector`, `CardViewer`, the slides box → numbers), Decks, Siding, Format, Prep, Settings, Start, Shootout, Mapper (busiest), the Ai panel and chat (`AiChat`, `FaceStrip`, `ContextPanel`), the reader's controls | Each page against its board, desk and phone, both looks |
| 5 | **Dialogs, menus and drawers** | the 72 `MuDialog` sites (one look already from slice 2; this slice redoes their bodies: fields, choices, footers on the grid), the 32 menu files, `SearchStudio`, the art crop, the update dialog | `04-dialog`, `05-menu` match; Back closes every one (`Overlays.dialogs`) |
| 6 | **The chrome of Duel, World and Present** | Duel: the bar items, score column, phases, log, keys, `VerbStrip`, `Spotlight`, `ShortcutWindow` (the most-boxed file, 55 marks), the chooser, the LP pad; zones per kai (§12). World: taskbar, launcher, `TabStripView`, the system apps' chrome; windows per kai. Present: the editor's toolbars and `PropsPanel` (the slides are content) | `07-duel` matches; `DuelFeedbackTest`, typed duel, the Lounge smoke walk green |
| 7 | **The Lounge's page** | `:guest`'s own screens (`DecksPage`, lobby, rooms) onto the kit; the table is already done in slice 6 | `tools/lounge/smoke.sh` green; a web shot |
| 8 | **The law switched over** | `NeueUiLawTest` refuses (ratchet at zero); `MasterUiLawTest` deleted; the `Mu*` forwarders and `Icons.kt`, `HRule`, `Progress`, `Hatch`, `Breathe`, `Micro`, `Mono`, JetBrains Mono and Inter-as-the-face deleted (Inter stays as fallback only) | no `Mu` name left in `neue/`, `table/`, `guest/`; the test green |
| 9 | **Docs** | `NEUE.md` §2 rewritten for Neue UI, §3's budget re-measured; `CLAUDE.md`'s Neue section; `docs/master-ui/` marked history; `README` pictures re-shot (`shots.yml` on the branch before the fast-forward) | — |

Slices 4, 5 and 6 can run in parallel once 3 is green; each is a set of independent files.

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
- **One release on both tracks after slice 8** (neue-v and v, next patches; the APK because `:table`, `:builder` and
  `sharedMain` change), its notes saying the stored-preference change (`look`) and that Master UI is gone.
- If kai wants to live in it sooner, a **desktop pre-release after slice 6** is the one honest early point (every page
  and dialog done, the Lounge page and the law still to come). That is the coordinator's and kai's call.
- Slice 9's docs ride the release; `NEUE.md` and `CLAUDE.md` change only in their Neue UI sections.

## 5. Open, and what each answer changes

| Decision (kai's) | If kai says… | The plan changes… |
|---|---|---|
| **Material** (NEUE-UI §9) | a system material / a drawn surface / dynamic colours | a slice 2b after the kit: a third `NuColors` constructor and, for a system material, per-OS work in `neue/jvmMain` and `androidMain` (none on the web) |
| **The four lines and frames** (§12) | rule applied to any of them | that item moves into the slice that owns it (the builder's deck in 4, the duel's zones in 6, World's windows in 6); the boards' B or C becomes the spec |
| **The cursor** (§8) | simplify / drop | slice 2 draws the caption bare, or removes `FamilyCursor` and puts hover and focus on words (§6.6 2); `CropCaption` and its tests stay or go with it |

## 6. Risks

- **Discoverability of words-as-buttons.** A verb at a line's end reads as a press on a page of words; the boards are
  the test, and kai's eye on them. If a page proves ambiguous, the answer is placement and `…`/`→`, never a box.
- **Width.** Words are wider than icons. The builder bar on the board uses about 1,100 px of 1,920 for its actions; slice 3 measures it at 1366 and 1280, and under what fits groups
  move into `More…` as the phone's do (the rule in §3.3), and the bar's shortest form is a studio shot at 1280.
- **Hover without the cursor** (if kai drops it): needs a hover state on every action — the one place Neue UI would have
  to recolour words.
- **Ratchet churn with two other branches** landing kit changes: the ratchet file is merged like code, and a rise from a
  merge is fixed in the merge commit.
