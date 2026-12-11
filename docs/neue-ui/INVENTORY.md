# Neue UI — the inventory

What Master UI draws today, and what each thing is *for*. Neue UI keeps every purpose and drops every box, line, border,
fill, rule, icon and divider that carried one: the purposes in §5 are the list that type, space and alignment must now
carry. `NEUE-UI.md` is the system that carries them; `PLAN.md` the order it is built in.

Counted on `main` at 618733c (2026-12-07). The counts are made by `tools/neue-ui/inventory.py`, which reads the same
sources as `MasterUiLawTest` (`app/neue/src`, `app/table/src`, `app/guest/src`, tests left out) with regular
expressions in its style; run it again to see what a slice has removed.

## 1. The totals

| What is drawn | Calls | Files | What it is in Master UI |
|---|---:|---:|---|
| `.background(…)` | 375 | 107 | fills: ink blocks (inversion), hover washes (`ink06`), paper under overlays |
| `.border(…)` | 306 | 99 | the 1 px outline of buttons, fields, selects, cards in lists, dialogs, menus |
| `drawRect` / `drawOutline` | 207 | 52 | drawn boxes: zones, insert bars, slider thumbs, tab underlines, piece outlines |
| `drawLine` | 190 | 61 | hairlines under rows, field underlines, slider tracks, arrows |
| `HRule` / `VRule` | 135 / 20 | 40 / 13 | rules between sections, rows and panes |
| Icons (`MuIcon`, `Icons.*`) | 182 | 41 | 37 stroked icons (Lucide shapes) on buttons and bars |
| `IconButton` | 91 | 29 | an icon in a 28–36 px square, ghost or outlined |
| `Inverted` | 28 | 20 | emphasis by inversion: an ink block with paper words |
| `Badge`, `Kbd` | 13, 19 | 8, 10 | a count in an ink block; a key in an outlined box |
| `Progress`, `Meter`, `Hatch`, `Breathe` | 16, 3, 11, 47 | 14, 3, 8, 27 | a bar, cells, a hatched block, a breathing square for "working" |
| scrollbars | 3 | 3 | the desktop's thin ink thumb on every scrolled column |
| `ink12` / `ink06` used | 200 / 87 | 78 / 50 | the hairline grey and the hover wash: the two tones that exist only to draw lines and fills |

In all: **168 files draw something; 148 of them are chrome (1,441 marks) and 20 are content (205 marks)** — card faces
and foil, group markers, Ai's face, Chessy and her takeover, slides, the World's paint, zen, the dice. Content keeps
drawing (NEUE-UI §11); the 1,441 marks of chrome are what Neue UI replaces.

## 2. The kit, component by component

`app/table/src/commonMain/kotlin/com/kaiharimoto/neue/` — `theme/` and `kit/` (shared with the Lounge's web page), and
`cursor/`. Uses are counted across the app.

| Component | Uses | What it draws | What it is for |
|---|---:|---|---|
| `MuColors` | — | paper, ink and five alphas of ink (`ink70` `ink45` `ink25` `ink12` `ink06`), `overlay` (paper 90 %), High contrast | tone: hierarchy of words, outlines, hairlines, washes |
| `MuType` | — | Inter 96/56/32/20/14/13/12/11 in 400/500/700, JetBrains Mono for numbers, micro caps +0.08 em | hierarchy; numbers that line up |
| `MuSpace`, `MuShell`, `MuMotion` | — | a 4-step spacing scale; 48 bar, 232 rail; one easing, three durations | rhythm; the shell; motion |
| `MuButton` (PRIMARY, SECONDARY, SUBTLE, GHOST × SM/MD/LG) | 732 | an ink block or a 1 px box with micro-caps words, inverting on hover; 30 % when disabled | affording a press; ranking actions (primary vs the rest); hover; toggled state; disabled |
| `IconButton` | 91 | an icon in a square, ghost or outlined; ink block when toggled | a press where words did not fit; toggled state |
| `MicroLink` | 119 | micro-caps words, `ink45`, ink on hover | a quiet press |
| `MuInput` (+ `BasicTextField`) | 159 | an underline, ink on focus; placeholder in `ink45` | where to type; focus; empty vs filled |
| `MuSelect` | 72 | a bordered trigger with ▼; a ruled, framed list; the row under the pointer inverted | choosing one of many; that it opens; the highlighted choice |
| `Segmented` | 121 | a row of boxed words, rules between, the chosen one inverted | choosing one of few; which is chosen |
| `WordToggle` | (in Segmented's count) | a boxed word, inverted when on | on and off |
| `MuSwitch` | 81 | a 36 × 18 box with a square knob | on and off |
| `MuCheckbox` | 7 | a 14 px box, filled when checked | ticked or not |
| `MuSlider`, `Stepper` | 27 | a track (two lines), a square thumb; a boxed − n + | a value in a range |
| `MuTabs` | 4 | a hairline under the row, a 2 px bar under the chosen tab | which view is shown |
| `MenuRow`, `MenuColumn`, `MenuEntry` | 266 | a framed column, hairlines between rows, the hovered row inverted, separators as rules | a list of actions; the one under the pointer; groups of actions |
| `MuDialog` | 72 (52 files) | a paper veil over the window, a framed box, title, footer buttons | interrupting; focus on one task; occluding the page |
| `MuDrawer` | 4 | a veil, a panel from the right with a rule under its head | a side task over the page |
| `Tip` | 138 | an ink box with paper words, under or above its control | naming an unlabelled control; its key; why it is disabled |
| `ToastBox` | 4 | an ink box | a passing note with an action |
| `Overlays`, `AnchoredBox`, `MenuLayer` | — | the window's own layer for menus (under the cursor) | occluding without a `Popup` |
| `Badge` | 13 | a count in an inverted block | a count that must be noticed |
| `Tag` | 61 | a boxed word, inverted when chosen, with a count | a filter that can be chosen |
| `Kbd` | 19 | a key in a 1 px box, mono | a shortcut |
| `HRule`, `VRule` | 155 | a 1 px rule, `ink12` or ink | separating sections, rows, panes |
| `Progress`, `Meter` | 19 | a bar on a track; cells | how far a job has gone; how many of n |
| `Hatch`, `drawHatch` | 11 | 45° hatching, moving when live | "estimate", "waiting", "working" |
| `Breathe` | 47 | a square that breathes | working |
| `EmptyState` | 29 | a title and words | nothing here yet, and what to do |
| `SectionTitle`, `Strip`, `Stat`, `FieldLabel` | 50 | numbered titles, a labelled strip with a rule, label over value | naming a block; a figure |
| `MuText`, `Micro`, `Mono`, `Numeral`, `H1`, `H2`, `Body`, `RowText`, `Small`, `Help`, `Hint` | ~1,000 | the type scale | words |
| `Icons` (37 shapes), `Mark`/`NeueMark` | 182 | stroked icons; the app's mark | naming an action without words; the app |
| `FamilyCursor` (Crop caption) | every target | trim marks round the pointer, framing what is under it, a micro-caps caption in an ink block | hover; what a press does; disabled and why; busy; drag value |
| `muClickable`, `onPointer`, `keepsPresses`, `onContextMenu`, … | — | nothing | the pointer and finger grammar (kept as is) |
| `Scrollbars` | 3 | a thin ink thumb | where you are in a long column; dragging through it |

## 3. Chrome drawn, by file

Every file that draws a box, line, border, fill, rule, icon or divider, most first; content last. `ink12` and `ink06`
are the two greys that exist only to draw lines and washes. Generated by `tools/neue-ui/inventory.py`.

| file | source set | border | fill | rect | line | rule | vrule | icon | iconbtn | invert | badge | kbd | progress | meter | hatch | breathe | scroll | ink12 | ink06 | marks |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| `neue/duel/ShortcutWindow.kt` | table:commonMain | 25 | 16 | 10 | 4 |  |  |  |  |  |  |  |  |  |  |  |  | 4 |  | 55 |
| `neue/mapper/MapperPage.kt` | neue:sharedMain | 9 | 12 | 3 | 2 | 8 | 3 |  |  | 4 | 3 | 1 | 1 |  |  | 2 |  | 13 |  | 48 |
| `neue/shell/Shell.kt` | neue:sharedMain | 2 | 6 |  | 3 | 9 |  | 13 | 2 | 3 |  | 1 | 1 |  |  | 5 |  |  | 1 | 45 |
| `neue/kit/Controls.kt` | table:commonMain | 10 | 12 | 3 | 5 |  |  | 5 | 3 | 1 |  |  |  |  |  |  |  | 2 | 4 | 39 |
| `neue/duel/DuelChrome.kt` | table:commonMain | 12 | 14 |  |  |  |  | 5 | 5 |  |  |  |  |  |  |  |  |  |  | 36 |
| `neue/ai/AiChat.kt` | neue:sharedMain | 13 | 7 |  | 4 |  |  | 5 | 5 |  |  |  |  |  |  |  |  | 9 | 3 | 34 |
| `neue/world/browser/TabStripView.kt` | neue:sharedMain | 3 | 9 | 1 | 8 |  |  | 4 | 4 |  |  |  |  |  |  |  |  | 3 | 1 | 29 |
| `neue/builder/BuilderPage.kt` | neue:sharedMain |  | 5 |  | 1 |  | 3 | 12 | 7 |  |  |  |  |  |  |  |  | 2 | 1 | 28 |
| `neue/effects/GoldfishPane.kt` | neue:sharedMain | 10 | 5 |  |  | 6 |  | 3 | 1 |  | 1 |  | 1 |  | 1 |  |  | 4 | 2 | 28 |
| `neue/kit/Parts.kt` | table:commonMain | 5 | 7 | 1 | 3 | 1 | 1 |  |  |  | 1 | 1 | 1 | 1 | 4 | 1 |  | 2 |  | 27 |
| `neue/mapper/TrainingTab.kt` | neue:sharedMain | 5 | 2 | 4 | 2 | 7 | 2 |  |  | 2 |  |  | 1 |  |  | 2 |  | 6 |  | 27 |
| `neue/duel/Spotlight.kt` | table:commonMain | 3 | 8 | 5 |  |  |  | 4 |  | 1 |  | 3 |  |  |  |  |  | 2 |  | 24 |
| `neue/pages/SidingEditor.kt` | neue:sharedMain | 5 | 14 |  |  |  |  | 5 |  |  |  |  |  |  |  |  |  | 5 | 3 | 24 |
| `neue/prep/PrepPage.kt` | neue:sharedMain | 3 | 3 |  |  | 6 |  | 8 | 2 |  |  |  |  | 1 |  |  |  | 3 | 1 | 23 |
| `neue/present/PresentEditor.kt` | neue:sharedMain | 1 | 6 |  |  |  |  | 11 | 5 |  |  |  |  |  |  |  |  | 4 |  | 23 |
| `neue/shell/Palette.kt` | neue:sharedMain | 1 | 3 |  |  | 10 |  |  |  | 1 |  | 8 |  |  |  |  |  |  |  | 23 |
| `neue/builder/GroupsPanel.kt` | neue:sharedMain | 6 | 5 |  | 1 |  |  | 6 | 4 |  |  |  |  |  |  |  |  | 1 |  | 22 |
| `neue/shell/PhoneShell.kt` | neue:sharedMain |  | 5 |  | 3 | 2 |  | 7 | 3 | 1 |  |  |  |  |  | 1 |  |  |  | 22 |
| `neue/duel/DuelTable.kt` | table:commonMain | 8 | 8 | 1 | 4 |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 21 |
| `neue/present/PropsPanel.kt` | neue:sharedMain | 4 |  |  |  |  |  | 13 | 4 |  |  |  |  |  |  |  |  | 4 |  | 21 |
| `neue/builder/CardViewer.kt` | neue:sharedMain | 2 | 3 |  |  | 7 |  | 4 | 4 |  |  |  |  |  |  |  |  |  |  | 20 |
| `neue/duel/DuelReplay.kt` | neue:sharedMain |  |  | 4 | 9 | 6 |  |  |  |  | 1 |  |  |  |  |  |  | 2 |  | 20 |
| `neue/ai/TrustDialog.kt` | neue:sharedMain |  |  | 2 | 5 | 8 |  |  |  |  | 2 |  |  |  |  | 2 |  |  |  | 19 |
| `neue/duel/DuelPage.kt` | neue:sharedMain |  | 1 |  | 1 |  | 1 | 9 | 6 |  |  | 1 |  |  |  |  |  | 2 |  | 19 |
| `neue/present/SlideCanvas.kt` | neue:sharedMain | 1 | 1 | 10 | 3 |  |  | 2 | 2 |  |  |  |  |  |  |  |  |  | 1 | 19 |
| `neue/ai/AiPanel.kt` | neue:sharedMain |  | 1 |  | 2 |  | 1 | 8 | 6 |  |  |  |  |  |  |  |  | 1 |  | 18 |
| `neue/duel/DuelPicks.kt` | table:commonMain | 8 | 8 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 16 |
| `neue/kit/Overlays.kt` | table:commonMain | 2 | 7 |  | 2 | 1 |  | 2 | 2 |  |  |  |  |  |  |  |  |  |  | 16 |
| `neue/world/browser/BrowserApp.kt` | neue:sharedMain | 1 | 2 |  | 2 |  |  | 6 | 5 |  |  |  |  |  |  |  |  | 2 | 1 | 16 |
| `neue/ai/ChatBlocks.kt` | neue:sharedMain | 4 | 2 | 3 | 5 |  |  |  |  |  |  |  |  |  |  | 1 |  | 8 | 1 | 15 |
| `neue/shootout/ShootoutPage.kt` | neue:sharedMain | 5 | 5 |  |  |  | 1 |  |  | 1 |  | 1 |  |  |  | 2 |  |  |  | 15 |
| `neue/shootout/ShootoutResultsView.kt` | neue:sharedMain | 1 |  | 4 | 5 | 4 |  |  |  |  |  |  |  |  |  | 1 |  | 2 |  | 15 |
| `neue/shootout/ShootoutVersusView.kt` | neue:sharedMain | 2 | 2 |  |  | 8 |  |  |  |  |  |  |  |  |  | 3 |  | 2 |  | 15 |
| `neue/world/desk/Launcher.kt` | neue:sharedMain | 3 | 9 |  | 2 |  |  |  |  | 1 |  |  |  |  |  |  |  | 2 | 4 | 15 |
| `neue/pages/DecksPage.kt` | neue:sharedMain | 1 | 5 |  | 1 |  |  | 5 | 1 | 1 |  |  |  |  |  |  |  | 1 | 4 | 14 |
| `neue/ai/SetupWizard.kt` | neue:sharedMain | 3 | 2 |  | 1 | 1 |  |  |  |  | 1 |  |  |  |  | 5 |  | 2 | 1 | 13 |
| `neue/ai/reader/BookReader.kt` | neue:sharedMain |  | 6 |  |  | 2 |  | 3 | 2 |  |  |  |  |  |  |  |  |  | 1 | 13 |
| `neue/builder/DeckColumn.kt` | neue:sharedMain | 6 | 5 |  |  | 1 |  |  |  |  |  |  |  |  | 1 |  |  |  | 3 | 13 |
| `neue/mapper/StressTab.kt` | neue:sharedMain | 3 | 2 |  |  | 4 | 2 |  |  | 2 |  |  |  |  |  |  |  | 4 |  | 13 |
| `neue/pages/FormatPage.kt` | neue:sharedMain | 2 | 4 |  | 1 |  |  | 6 |  |  |  |  |  |  |  |  |  | 2 | 3 | 13 |
| `neue/world/apps/AppWindow.kt` | neue:sharedMain | 6 | 4 |  |  | 2 |  |  |  |  |  |  | 1 |  |  |  |  | 3 | 3 | 13 |
| `neue/art/ArtCropDialog.kt` | neue:sharedMain | 1 | 2 | 8 |  |  |  |  |  |  |  |  |  |  | 1 |  |  |  | 2 | 12 |
| `neue/builder/PoolPane.kt` | neue:sharedMain | 1 |  |  |  | 2 |  | 3 | 3 |  |  | 1 |  |  | 1 | 1 |  |  |  | 12 |
| `neue/present/ModuleDialog.kt` | neue:sharedMain | 2 | 1 |  |  |  |  | 5 | 4 |  |  |  |  |  |  |  |  | 1 |  | 12 |
| `neue/world/library/LibraryApp.kt` | neue:sharedMain | 2 | 6 |  | 2 |  |  |  |  | 1 |  |  |  |  |  | 1 |  | 7 | 4 | 12 |
| `neue/builder/GroupSlides.kt` | neue:sharedMain | 2 | 5 |  |  |  |  | 2 | 2 |  |  |  |  |  |  |  |  |  | 3 | 11 |
| `neue/duel/DuelCards.kt` | table:commonMain | 4 | 4 |  |  |  |  |  |  |  | 3 |  |  |  |  |  |  |  |  | 11 |
| `neue/duel/DuelRails.kt` | table:commonMain | 3 | 1 |  |  | 2 |  | 2 | 2 |  |  | 1 |  |  |  |  |  |  |  | 11 |
| `neue/present/PresentPage.kt` | neue:sharedMain | 2 | 1 | 3 |  |  |  | 4 | 1 |  |  |  |  |  |  |  |  |  | 1 | 11 |
| `neue/cursor/FamilyCursor.kt` | table:commonMain |  |  | 10 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 10 |
| `neue/duel/DuelLog.kt` | table:commonMain | 3 | 4 |  |  | 3 |  |  |  |  |  |  |  |  |  |  |  |  | 2 | 10 |
| `neue/lounge/LoungeLobby.kt` | table:commonMain | 7 | 2 |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 6 |  | 10 |
| `neue/mapper/PuzzleTab.kt` | neue:sharedMain | 2 | 2 |  |  | 2 | 1 |  |  | 2 |  |  |  |  |  | 1 |  | 3 |  | 10 |
| `neue/pages/SettingsPage.kt` | neue:sharedMain |  | 1 |  | 2 |  |  | 3 |  |  |  |  | 1 |  |  | 3 |  | 2 |  | 10 |
| `neue/prep/EventOddsView.kt` | neue:sharedMain | 1 |  | 4 | 5 |  |  |  |  |  |  |  |  |  |  |  |  | 2 |  | 10 |
| `neue/shootout/ShootoutTeachViews.kt` | neue:sharedMain | 2 | 1 |  |  | 2 |  |  |  |  |  | 1 |  |  |  | 4 |  |  |  | 10 |
| `neue/world/desk/Taskbar.kt` | neue:sharedMain | 1 | 4 | 1 | 2 |  |  |  |  | 1 |  |  |  |  |  | 1 |  | 3 | 1 | 10 |
| `neue/ai/CardLayouts.kt` | neue:sharedMain | 5 | 3 |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  | 4 | 1 | 9 |
| `neue/ai/LivingDoc.kt` | neue:sharedMain | 1 | 4 | 1 | 1 |  |  | 2 |  |  |  |  |  |  |  |  |  | 1 |  | 9 |
| `neue/builder/SearchStudio.kt` | neue:sharedMain |  | 3 |  |  | 3 | 2 | 1 |  |  |  |  |  |  |  |  |  | 2 |  | 9 |
| `neue/present/record/TakesDialog.kt` | neue:sharedMain | 4 | 3 |  |  |  |  |  |  |  |  |  | 1 | 1 |  |  |  | 3 |  | 9 |
| `neue/shootout/ShootoutPatternsView.kt` | neue:sharedMain |  |  | 1 | 4 | 4 |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 9 |
| `neue/world/desk/WorldPhone.kt` | neue:sharedMain |  | 5 |  | 3 |  |  |  |  |  |  |  |  |  |  | 1 |  | 3 | 1 | 9 |
| `neue/ai/EvalPictures.kt` | neue:sharedMain |  |  | 7 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 8 |
| `neue/builder/Inspector.kt` | neue:sharedMain |  | 1 |  |  | 1 |  | 3 | 3 |  |  |  |  |  |  |  |  |  |  | 8 |
| `neue/shootout/ShootoutAxis.kt` | neue:sharedMain |  |  | 4 | 4 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 8 |
| `neue/shootout/ShootoutTrustView.kt` | neue:sharedMain | 1 |  | 1 | 3 | 2 |  |  |  |  |  |  |  |  |  | 1 |  | 1 |  | 8 |
| `neue/world/browser/BrowserPages.kt` | neue:sharedMain | 4 | 2 |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  | 5 | 2 | 8 |
| `neue/world/desk/WorldDeskPage.kt` | neue:sharedMain |  | 4 | 1 | 1 |  |  | 1 |  | 1 |  |  |  |  |  |  |  | 1 |  | 8 |
| `neue/pages/SidingBoard.kt` | neue:sharedMain | 4 | 2 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 7 |
| `neue/seminar/SeminarViews.kt` | neue:sharedMain | 4 | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 7 |
| `neue/world/desk/WindowFrame.kt` | neue:sharedMain | 1 | 3 | 1 | 1 |  |  |  |  | 1 |  |  |  |  |  |  |  | 2 |  | 7 |
| `neue/NeueApp.kt` | neue:sharedMain |  | 2 | 3 |  |  |  |  |  |  |  |  | 1 |  |  |  |  |  | 1 | 6 |
| `neue/ai/MemoryDialog.kt` | neue:sharedMain | 4 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 4 | 1 | 6 |
| `neue/ai/reader/DrawingView.kt` | neue:sharedMain |  | 2 | 3 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 | 6 |
| `neue/builder/TallBuilder.kt` | neue:sharedMain |  | 3 |  | 2 |  |  |  |  | 1 |  |  |  |  |  |  |  |  |  | 6 |
| `neue/present/record/RecordViews.kt` | neue:sharedMain | 3 | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 6 |
| `neue/start/StartScreen.kt` | neue:sharedMain |  | 2 |  |  | 3 | 1 |  |  |  |  |  |  |  |  |  |  | 1 |  | 6 |
| `neue/world/apps/InstrumentsApp.kt` | neue:sharedMain | 2 | 2 |  | 1 |  |  |  |  | 1 |  |  |  |  |  |  |  | 2 | 1 | 6 |
| `neue/ai/SetupScreen.kt` | neue:sharedMain |  | 2 |  |  | 2 | 1 |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 5 |
| `neue/builder/Pieces.kt` | neue:sharedMain |  |  | 5 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 5 |
| `neue/duel/DuelVoice.kt` | neue:sharedMain | 1 | 2 |  |  |  |  | 2 |  |  |  |  |  |  |  |  |  | 1 |  | 5 |
| `neue/pages/EventView.kt` | neue:sharedMain | 2 |  | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  | 3 |  | 5 |
| `neue/present/SlideExport.kt` | neue:sharedMain | 2 | 2 |  |  |  |  |  |  |  |  |  | 1 |  |  |  |  |  |  | 5 |
| `neue/shootout/ShootoutReadingView.kt` | neue:sharedMain |  |  |  |  | 4 |  |  |  |  |  |  |  |  |  | 1 |  |  |  | 5 |
| `guest/DecksPage.kt` | guest:wasmJsMain | 3 |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 2 |  | 4 |
| `guest/GuestApp.kt` | guest:wasmJsMain |  | 3 |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  | 4 |
| `neue/ai/PictureViews.kt` | neue:sharedMain | 3 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |  | 4 |
| `neue/builder/Showcase.kt` | neue:sharedMain |  | 2 |  |  |  |  | 1 | 1 |  |  |  |  |  |  |  |  |  |  | 4 |
| `neue/duel/DuelOnline.kt` | neue:sharedMain | 2 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 4 |
| `neue/duel/DuelPlayArea.kt` | table:commonMain | 1 | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |  | 4 |
| `neue/mapper/MapperCompare.kt` | neue:sharedMain | 1 |  |  |  | 1 |  |  |  |  |  |  | 1 |  |  | 1 |  |  |  | 4 |
| `neue/pages/Matchups.kt` | neue:sharedMain | 2 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 4 |
| `neue/present/play/PresentStage.kt` | neue:sharedMain | 1 | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 4 |
| `neue/present/play/PresenterConsole.kt` | neue:sharedMain | 2 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 4 |
| `neue/shot/DeckShot.kt` | neue:sharedMain |  | 3 |  |  |  |  |  |  |  |  |  |  |  | 1 |  |  |  | 1 | 4 |
| `neue/world/apps/ThoughtsApp.kt` | neue:sharedMain |  | 1 |  | 3 |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 4 |
| `neue/Main.kt` | neue:jvmMain | 2 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 3 |
| `neue/ai/ContextPanel.kt` | neue:sharedMain | 1 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 3 |
| `neue/builder/Filters.kt` | table:commonMain | 2 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 3 |
| `neue/builder/Questions.kt` | neue:sharedMain | 1 |  |  |  |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  | 3 |
| `neue/duel/DuelAi.kt` | neue:sharedMain |  |  |  |  | 3 |  |  |  |  |  |  |  |  |  |  |  |  |  | 3 |
| `neue/effects/EffectsApp.kt` | neue:sharedMain | 2 |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 3 |
| `neue/kit/Icons.kt` | table:commonMain |  |  | 2 |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 3 |
| `neue/kit/Scrollbars.skiko.kt` | table:skikoMain |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 3 |  |  | 3 |
| `neue/mapper/Mappers.kt` | neue:sharedMain |  |  |  |  |  |  |  |  |  |  |  | 3 |  |  |  |  |  |  | 3 |
| `neue/mapper/RatioPanel.kt` | neue:sharedMain |  |  |  |  |  |  |  |  |  | 1 |  | 1 |  |  | 1 |  |  |  | 3 |
| `neue/pages/SideCoveragePanel.kt` | neue:sharedMain | 1 |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 3 |
| `neue/shell/Drawers.kt` | neue:sharedMain |  | 1 |  | 1 |  |  |  |  | 1 |  |  |  |  |  |  |  | 1 |  | 3 |
| `neue/shot/ShotDesigns.kt` | neue:sharedMain |  | 2 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 3 |
| `neue/world/apps/AppTools.kt` | neue:sharedMain |  |  |  |  |  |  | 1 | 1 |  |  |  |  |  |  | 1 |  |  |  | 3 |
| `neue/world/system/FilesApp.kt` | neue:sharedMain |  | 1 |  |  |  |  | 1 | 1 |  |  |  |  |  |  |  |  |  | 1 | 3 |
| `neue/ai/AiDemoView.kt` | neue:sharedMain |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 2 |
| `neue/ai/ShootoutAblationSection.kt` | neue:sharedMain |  |  |  |  | 1 |  |  |  |  |  |  |  |  |  | 1 |  |  |  | 2 |
| `neue/ai/avatar/AiMarquee.kt` | neue:sharedMain |  | 1 |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 2 |
| `neue/ai/course/CourseMonitor.kt` | neue:sharedMain |  |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/builder/DeckMotion.kt` | neue:sharedMain |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 1 |  |  |  |  | 2 |
| `neue/builder/GroupSetMenu.kt` | neue:sharedMain | 1 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 2 |
| `neue/duel/AiVsAi.kt` | neue:sharedMain |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |  |  |  | 2 |
| `neue/duel/Concede.kt` | table:commonMain | 1 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/duel/SolveTurn.kt` | neue:sharedMain |  |  |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/lounge/SidingStrip.kt` | table:commonMain | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/pages/PageHeader.kt` | neue:sharedMain |  |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/prep/MistakeDrills.kt` | neue:sharedMain | 1 |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 2 |
| `neue/qr/QrDialog.kt` | neue:sharedMain |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/shootout/ShootoutBar.kt` | neue:sharedMain |  |  |  | 1 |  | 1 |  |  |  |  |  |  |  |  |  |  | 2 |  | 2 |
| `neue/world/system/EditorApp.kt` | neue:sharedMain |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  | 1 |  | 1 |  | 2 |
| `neue/world/system/TerminalApp.kt` | neue:sharedMain |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  | 1 |  | 1 |  | 2 |
| `neue/ai/FxRequestCard.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/ai/ProposalCard.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/ai/QueuedRows.kt` | neue:sharedMain |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 |
| `neue/ai/QuickSettings.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/ai/course/CourseStrip.kt` | neue:sharedMain |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/ai/course/ReplayLibraryDialog.kt` | neue:sharedMain |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/builder/LegalityRules.kt` | neue:sharedMain |  |  |  |  |  |  |  |  |  |  |  | 1 |  |  |  |  |  |  | 1 |
| `neue/duel/PositionGlyph.kt` | table:commonMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/kit/Scrollbars.android.kt` | table:androidMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/lounge/LoungeTableAi.kt` | table:commonMain |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/mapper/SeriesPanel.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/pages/OpponentDialog.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/prep/LedgerViews.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 1 |
| `neue/present/CardPicker.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 1 |
| `neue/present/Restyle.kt` | neue:sharedMain |  |  |  |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/shell/FrameMeter.kt` | neue:sharedMain |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/sync/SyncSettings.kt` | neue:sharedMain |  |  |  |  |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/theme/Mu.kt` | table:commonMain |  |  |  |  |  |  |  |  | 1 |  |  |  |  |  |  |  |  |  | 1 |
| `neue/versions/VersionsDialog.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 1 |
| `neue/world/WorldPage.kt` | neue:sharedMain | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/ai/chessy/TakeoverInk.kt` *(content)* | neue:sharedMain | 2 | 1 | 28 | 13 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 44 |
| `neue/world/WorldPaint.kt` *(content)* | neue:sharedMain | 2 | 5 | 10 | 6 |  |  |  |  |  |  |  |  |  |  |  |  | 5 | 2 | 23 |
| `neue/present/paint/SlidePaint.kt` *(content)* | neue:sharedMain |  |  | 15 | 7 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 22 |
| `neue/ai/chessy/PetToysInk.kt` *(content)* | neue:sharedMain |  |  | 2 | 17 |  |  |  |  |  |  |  |  |  |  |  |  | 10 | 6 | 19 |
| `neue/present/paint/SlideColors.kt` *(content)* | neue:sharedMain | 4 | 1 | 12 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 18 |
| `neue/cards/NeueCard.kt` *(content)* | table:commonMain | 2 | 8 | 3 |  |  |  |  |  |  |  |  |  |  | 1 |  |  |  | 1 | 14 |
| `neue/ai/chessy/TakeoverLayer.kt` *(content)* | neue:sharedMain | 3 | 2 | 8 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 13 |
| `neue/ai/chessy/ChessyAmieLayer.kt` *(content)* | neue:sharedMain |  | 2 | 1 | 6 |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 3 | 9 |
| `neue/ai/chessy/GiftInk.kt` *(content)* | neue:sharedMain | 3 | 5 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 8 |
| `neue/ai/chessy/ChessyCrew.kt` *(content)* | neue:sharedMain | 1 | 1 |  | 5 |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 7 |
| `neue/ai/chessy/GiftDrawer.kt` *(content)* | neue:sharedMain | 3 | 2 | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |  | 6 |
| `neue/duel/dice/OpeningDice.kt` *(content)* | table:commonMain | 1 | 2 |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 1 | 5 |
| `neue/duel/dice/TableChance.kt` *(content)* | table:commonMain |  | 1 |  | 4 |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 | 5 |
| `neue/world/desk/DeskAvatar.kt` *(content)* | neue:sharedMain | 1 | 1 | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 4 |
| `neue/cards/Foil.kt` *(content)* | table:commonMain |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/world/desk/IconPaint.kt` *(content)* | neue:sharedMain |  |  | 2 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 2 |
| `neue/ai/chessy/ChessyInk.kt` *(content)* | table:commonMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/cards/Holo.kt` *(content)* | table:commonMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/zen/ZenShadows.android.kt` *(content)* | neue:androidMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |
| `neue/zen/ZenShadows.jvm.kt` *(content)* | neue:jvmMain |  |  | 1 |  |  |  |  |  |  |  |  |  |  |  |  |  |  |  | 1 |

168 files: 148 chrome (1441 marks), 20 content (205 marks).

## 4. Every screen and dialog

### Pages (`Page`, the rail's index)

| | Page | What its chrome draws today |
|---|---|---|
| `01` | **Builder** (`BuilderPage`, `PoolPane`, `GroupsPanel`, `Inspector`, `CardViewer`, `DeckLens`) | the 48 bar's boxed buttons and icons; the pool's underline search, boxed `All cards` tag, switches, scrollbar; the lens row's boxed Groups, Set ▾, foil, Extra, Side, segmented As is / Fitted / Separate; rules between main, extra and side; group outlines (5 px, colour) and name tabs; the selected card's frame; Questions and Groups as boxed rows with icon buttons; the slides box with bars; the palette select |
| `02` | **Decks** (`DecksPage`; the guest's `DecksPage` too) | a table with rules, covers, tags, row actions as icons and a ⋯ menu |
| `03` | **Siding** (`SidingPage`, `SidingEditor`, `SidingBoard`, `SideCoveragePanel`) | segmented Art \| List, OUT/IN marks on cards, boxed plan rows, switches |
| `04` | **Format** (`FormatPage`, `MatchupTable`, `OpponentDialog`) | webs as boxed lists, a matchup table with rules, star marks |
| `05` | **Prep** (`PrepPage`) | tabs, a countdown, boxed checklist, meters, a rounds table with rules |
| `06` | **Present** (`PresentPage`, `PresentEditor`, `PropsPanel`, `PresenterConsole`, record bar, Takes) | an editor's toolbars of icons, a properties panel of boxed fields; the slides themselves are content |
| `07` | **Duel** (`DuelPage`, `DuelTable`, `DuelChrome`, `DuelRails`, `DuelLog`, `Spotlight`, `ShortcutWindow`, `VerbStrip`) | the zones' outlines, the phase column's boxes, the LP block, the log's rules, the Spotlight's framed box, the Shortcut window, verb buttons, Kbd boxes |
| `08` | **World** (`WorldDeskPage`, `WindowFrame`, `Taskbar`, `Launcher`, the system apps, `TabStripView`) | windows with ink title bars and keep-out edges, a taskbar, icons (`IconPaint`), tab strips |
| `09` | **Shootout** (`ShootoutPage`, `ShootoutBar`, results, trust, teach) | hand trials as cards, rating axes and ranges (charts), boxed choices 1–5 |
| `10` | **Mapper** (`MapperPage`, tabs Stress, Puzzles, Training, `RatioPanel`, `SeriesPanel`) | the busiest chrome after the Shortcut window: rules, boxes, badges, tables |
| — | **Settings** (`SettingsPage`) | sections with rules, switches, segmented, selects, sliders |
| — | **Start** (`StartScreen`), **Ai setup** (`AiSetupScreen`, `SetupWizard`) | boxed steps, buttons |
| — | **The shell** (`Shell`, `PhoneShell`, `Drawers`, `PageHeader`, the rail, `TabBar`, `PhoneBar`) | the bar's rule, the rail's rule and numerals, the phone's tab bar and ⋯ |
| — | **Ai** (`AiPanel`, `AiChat`, `FaceStrip`, `ContextPanel`, `MemoryDialog`, `QuickSettings`, the reader `BookReader`) | message rows with rules, boxed tool calls, a context gauge, boxed composer |
| — | **The Lounge's page** (`:guest`) | the table's chrome and the kit, as in Neue |
| — | **The palette** (`Palette`, `NeuePalette`) and **zen's corner** | a framed column, rules, Kbd boxes |

### Dialogs (`MuDialog`, 72 call sites in 52 files)

Ai vs Ai · Your own art · Build with Ai · Choose the cards (CardPicker) · Ai's context · Studying / Exam (CourseMonitor) ·
Start a swarm / Ai proposes a swarm · Keep the unsaved deck? · Covers for a deck · Ai and combos · New duel · Replays ·
Teach Ai from this duel · Delete / Remove a web or deck (Format) · Rename the set · Delete a World file · How a deck plays
(LivingDoc) · What Ai knows about you · The Lounge (two) · Compare with… · The board · The starter · Map again · Weights
and filters · Ai's brain · Fine Tuning report · a module's name (Present) · Forget everything · Remove your picture ·
Delete deck · the update (`Neue Master Tool x.y.z`) · New / Edit opponent · Picture · Make the deck slides again? ·
Delete a presentation · New deck profile · Save as puzzle · the QR code · New / Edit a question · Ai · settings (Quick
settings) · Search the ratios · Your desk (remote) · Replays (library) · Restyle · Record a seminar · Seminars · a
seminar · Restore a backup · Into the guide · Shootout results · Trust · Rubric · Choose its substitute · Choose for the
field · Publish the guide · Solve this turn · Through a set (Stress) · The advisor's journal · Start a campaign · Takes ·
Delete a take · Camera and microphone · How Ai scores on questions · Fine Tuning · Learn About You · Versions of a deck ·
Voice on this computer / Speak your moves · Search studio (`SearchStudio`, Ctrl Shift F) · the art crop · the card viewer.

Drawers and sheets: `MuDrawer` (3 files), `GiftDrawer`, `PoolDock` (phone), `Showcase` (phone, full screen).
Menus: every `MenuColumn` (32 files: right-click menus on cards, rows, groups, the bar's ▾ menus, Export, Import,
Table ▾, Set ▾), the select lists, `GroupSetMenu`, the phone's overflow (`phoneMenu`).

## 5. What the boxes and lines are for — the purposes Neue UI must carry

Every mark above does one or more of these. This is the list `NEUE-UI.md` answers, purpose by purpose (its §6).

| Purpose | Carried today by | Where it matters most |
|---|---|---|
| **Separating** one region from the next | `HRule`/`VRule` between panes and sections, pane edges, the bar's bottom rule, card list borders | the builder's four columns; main / extra / side; the duel's log and inspector |
| **Grouping** what belongs together | boxed rows (Groups, Questions), framed dialogs and menus, a table's rules, the slides box | the Groups panel; Settings; Prep's rounds; the Mapper |
| **Ranking** actions (primary, secondary, quiet) | ink-filled PRIMARY, outlined SECONDARY, SUBTLE, GHOST, `MicroLink` | Save, New duel, a dialog's footer |
| **Affording a press** — this can be pressed | the button's box; an icon's square; the cursor's frame | every bar; every row action |
| **Hover** — this is what a press would hit | inversion (`ink` fill), the `ink06` wash, the cursor's frame and caption | buttons, menu rows, segmented, cards |
| **Pressed** | the cursor's marks fill; nothing else (no ripple) | — |
| **Selected / chosen / on** | inversion (Segmented, Tag, WordToggle, a toggled button), the tab's underline, the switch's knob, the checkbox's fill, the selected card's frame | lens and arrangement; TCG/OCG/Genesys; the pool's filters; the deck |
| **Focus** (the keyboard's place) | the input's ink underline; the duel's focus ring (a box); the selection frame | the pool's search; the duel by keys; every dialog |
| **Disabled**, and why | 30 % alpha on the whole control; the cursor's ✕ and reason | Save with nothing to save; redo |
| **Error / warning** | words, an inverted ✕ on a failing card (`CardMarks`), red never | the legality ✓; a field that refuses |
| **Progress / busy** | `Progress` bars, `Meter`, `Hatch`, `Breathe`, the cursor's busy state | the pool's download, art library, Ai working, a swarm |
| **Estimate / uncertainty** | hatching | odds, ranges |
| **Occluding** — this sits over the page | paper veil + framed box (dialogs), framed columns (menus), ink boxes (tips, toasts) | every dialog, menu, tooltip |
| **Scroll position** | the scrollbar thumb | the pool's 14,000 cards; the log; Settings |
| **Drop target** | insert bars, outlined zones, a highlighted section | the deck; the duel's zones; groups |
| **Naming without words** | 37 icons; the sun and the moon; the mark | the bar; the rail's foot; row actions |
| **Identity of a region** (this is the Duel's log, this is the pool) | a pane's edge plus its title strip | every multi-pane page |
| **A key** | `Kbd` boxes | the palette, help, the duel's keys |
| **A count to notice** | `Badge` | the log's unread, a step's count |
| **Data** (charts, ranges, rates) | bars and axes | the slides box, Shootout's axes, the misplay chart, Ai's ```chart blocks |

Two kinds of mark are **content**, not chrome, and stay: the cards (art, foil, the face, the back, group markers on the
deck) and the pictures the app makes for the person (Ai's face, Chessy, slides, the World's windows' content, dice,
charts of data). The marks on cards and play surfaces — the frame round a selected card, group outlines and name
tabs, the duel's zones, World's windows — stay on kai's word (2026-12-07), redrawn to sit quietly: `NEUE-UI.md` §12.
