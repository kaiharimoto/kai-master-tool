# How the app came to be

Release-by-release history that `CLAUDE.md` carried until 2026-12-08, moved here so that a session does not read it
every time (`docs/harness/PLAN.md`, item 6). Each line is as it was, under the feature it described, and the rules
stayed in `CLAUDE.md`; `tools/harness/claude_split.py` proves no line was lost or reworded on the way. Read the
feature's part of `CLAUDE.md` first: these paragraphs continue it, and a name they use may be explained there.

## Siding, from the pages

  **Siding is visual** (1.0.49): the deck to side from is laid out like the builder
  (`SidingBoard`, every copy, marked OUT/IN on itself), **Art | List**
  (`NeuePreferences.sidingView`) shows the plans as a picture per copy or as counted rows,
  and the PDF guide follows it (`GuideStyle`); a new opponent's name suggests its cards
  (`OpponentGuess`), and a matchup's actions are buttons, not a ⋯ menu.
  **The deck to side from fits the window** (1.0.51, `BoardFit`): plans above, capped at half
  the height; below, the Main Deck ten across with the Side Deck beside it, no scrolling; the
  Extra Deck behind a toggle (`sidingExtra`) offered only when the Side Deck holds Extra Deck cards.
  **The board has the builder's groups** (2026-10, `SidingLayout`: Groups on, As is / Fitted / Separate, `sidingGroups`,
  `sidingArrangement`), **a click marks that copy** (`SidePlan.outCopies`/`inCopies`, `SidingMarks`), and How they side
  against you is a switch (`sidingTheirs`, off).

## Format

  Beside the plan, **how they side against you**: the opponent's own plan for the
  answering turn, as pictures. The web's page lists your matchups (`MatchupTable`).

  **The siding guide** (1.0.36) is a PDF written by our own `core/pdf` (`PdfDocument`,
  `TrueType`: the app's Inter and JetBrains Mono embedded whole, real text with a
  `ToUnicode` map, RGB pictures) laid out by `SidingGuide` (core, tested) to kai's
  mockup: at a glance, then two matchups a page with both turns and **their plan**.
  `GuideExport` gathers the pictures (the chosen artworks) and `deliverFile` saves and
  opens it on the desk, shares it on Android. `tools/shoot.sh --guide=path` writes one.

## The library

  **Auto save** waits on `DeckBuilderState.dirty`. The arrow keys walk the
  selection (`GridStep`); `↑`/`↓` are the pool's results keys too, and walk the
  results only in the search field or with nothing selected. Each group's name
  is written once, on the longest top edge of its pieces (`labelEdge`, 1.0.22;
  `NAME_TAB`, declared to the fitter), and
  the lens row stays put when the wheel shrinks the deck. `NEUE.md` §3, §4, §4f.

## Ai, the assistant

  **Fine Tuning** (1.0.45): **Tune** in the panel's head starts an interview
  (`AiSession.MODE_TUNE`, `ask_user` chips) that writes to memory as it goes; **Finish**
  shows the change entry by entry (`MemoryReview`, `ReviewDialog`) to keep or undo. A
  conversation left after four messages is reflected on once (`AiState.reflect`, API
  connections only, `AiSession.reflected`), its memory writes undoable from a note.

  **The first setup takes the whole window** (`AiSetupScreen`, while `NeueState.aiSetup`:
  Ai asked for with no connection), its words in `SetupGuide` (core, tested per
  provider). **On the builder Ai takes the inspector's place** (`NeueState.aiDocked`).

  Setup ends on **Start chatting** and **What can you do?** (`AiDemo`); the name renames in
  place from the panel's head; the panel docks in immersive mode too.

  **1.0.48, Fine Tuning is about the deck**: `TuneLauncher` — the person teaches it
  (`fine-tuning`) or it studies the deck itself (`self-study`), at a `TuneIntensity` — both
  writing the deck's guide (`MemoryKind.GUIDE`, `guides/<id>.md`), read while it is open.
  **Any OpenAI-compatible provider with a key** (1.0.53, `Providers.compatible`, presets in
  `compatiblePresets`): address, key and the person's own name per connection, many side by side.

  **1.0.54, what it learns, written down**: **Learn it from first principles** (`MODE_PRINCIPLES`,
  skill `first-principles`: card text and rules only; `AiTools.FIRST_PRINCIPLES_BARRED` neither
  offered nor answered); every deck session ends with `session_report` (`SessionReport`: learned,
  insights, questions asked, and understanding / playing / mirror scores out of 100 with why),
  kept in `<data>/ai/reports/<deck>.json` (`ReportLog`) and deleted with the deck; **the living
  guide** (`GuideDoc` sorts the guide by its labels; `LivingDocDialog`) and each report as Master
  UI PDFs (`ReportPdf`, core, on `core/pdf`; `AiDocs`); **Learn About You** (`MODE_PROFILE`,
  `learn-about-you`, into `USER.md`, now 5000 characters); **quick settings** from the model's
  name in the panel's head (`QuickSettings`); **its brain** (`MemoryDialog`) from the bar's name
  button beside the marquee, which is only a line now; and **the face answers a hand**
  (`AvatarPlay`: taps, a double tap, poking, petting, holding, staring).

  **1.0.56, context**: the loop reports each call's usage (`AgentEvent.Round`), kept as
  `AiSession.context`; `Usage.read` is the whole on every wire (OpenAI's cached tokens split out
  as Anthropic's are); the window is `ContextWindows` unless `AiConnection.window` says; the gauge
  in the panel's head opens `ContextPanel` (`ContextBreakdown`, Compact now, Clear old tool
  results via `clearedBefore`, Start fresh via `carriedFrom`); Ai has `context_status`, `compact`
  and `recall` (`Recall`). The estimate counts the tool specs.

  `VoiceProbeTest` transcribes a real recording when `NEUE_WHISPER_MODEL`/`NEUE_WHISPER_WAV` are set.

  **1.0.59**: **a player's lists** — the deck API cannot filter by player, so `ygopro_player` reads
  the site's player search, the player's page and `/deck/<number>` (`PlayerPages`, tested on captures;
  `YgoProDeckLiveTest` behind `NEUE_LIVE_YGOPRODECK`), and `ygopro_deck` reads any number. **Setup asks
  nothing twice**: with a connection made the wizard opens on Your connections (use one, add, close),
  a key given before is filled in, saved OpenAI-compatible services are presets under **Yours**, and a
  connection set up again replaces its twin (`SavedConnections`). **On Android the bar's Ai is
  `AiBadge`** — face and name in a box, no running line; held, it opens the brain.
  **1.0.60**: a player search that matches one player is **a 303 to their page**, not a list — read
  as that player (`YgoProDeckDecks.players` keeps where a request lands); the list is capped at 25.
  **1.0.61**: the chat follows only a reader at the end (`ChatFollow`), and a thought watched open
  stays open when filed; **while Ai works on Android, `AiWorkService`** (a data-sync foreground
  service with a wake lock, through `Platform.working`) keeps the answer alive out of sight, and
  "Ai answered" is posted when it lands there; `Unreachable` words a failed lookup.

  The `deck-from-video` skill writes the guide from it.

  **1.0.64**: the bar's Ai is the face alone, and `AiMark` (the art, drawn still) stands by every
  mention of Ai's name (`AiName`).

  **1.0.66**: one Fine Tuning run may add `TuneIntensity.guideBudget` to the guide (Deep 20,000;
  `GuideBudget`); **Refactor guide** (`MODE_REFACTOR`, skill `refactor-guide`) rewrites the whole guide
  with the memory tool's `rewrite` (`GuideRewrite`, only in that mode), reviewed on Finish. The reader's
  guide went through two explorations; kai kept the lessons cover and the board after each play.

  **Its look is frame A** (2026-12, `docs/guide/FORMAT.md`, the boards in `docs/guide/frame-a/` win): Instrument Sans in
  three sizes on `BookGrid`, laid out once by `BookFlow` for the PDF, the slides, the HTML and the reader; anything drawn but
  words goes inside `Ink.group("card"|"mark"|"edges")`, or `BookFrameATest` fails.
  **The web page has two layouts** (4 Dec): the phone's grid and `BookGrid.DESK`, a contents button in the sticky head, a rail
  from 1232 px; the deck list is every copy as printed cards, Extra and Side Decks after the roles. **Nothing in a piece may
  overlap or reach outside it**: `BookLayoutLawTest` (a new block or layout goes into its stress book).
  **The interactive book** (1.1.87): a puzzle hand's answer waits for Show the answer and is graded by the person, checklist
  ticks are kept, odds switch between five and six cards — ticks and grades are marks too (`Mark.ticks`, `got`, `missed`).

  `tools/shoot.sh --ai=panel|empty|wizard|setup|tune|review|chart|demo|reason|teach|study|guide|refactor|end|brain|quick|profile|about|petted|picture|visual|attach|summarised|context|listening|talk|voice|checked|reader|reader-lines|reader-lessons|reader-roles|reader-empty --ai-step=KEY:anthropic` photographs it; `--book=pdf|json` writes the sample book.


## Duel

  **1.0.78, a roomier table** (kai's notes): the duel's row is the window's bar (`DuelBarItems`, folds in immersive;
  `TitleBar(switches = false)` on Duel), no seat bars — names, LP and the turn in the score column (`DuelLayout.score`),
  `DuelPrefs.facing` turns their cards round, the inspector is art and text with the keys pinned, verbs stand beside
  the selected card (`VerbStrip`), open piles lie in rows over the field (`DuelFrames.stripGrid`, ≥ 80 % of each card)
  and close on a press outside or a card carried out, and a press on the table releases a text field (`releasesTyping`).

  **1.0.80, Ai in the log**: the log's box is the duel's conversation with Ai (`AiSession.MODE_DUEL`, `AiState.sendDuel`,
  `DuelLog.kt`), Ai reading the table only when cued (`cueAi`: Your move, Catch up, No response, Respond/Done, Over to you;
  `Duels.aiRead`), its thinking behind a switch (`aiThinking`), its questions in the log's foot with No response; Insert
  here (`Duels.insertPast`, `Past`, `duel_act` `at`), Save as combo from two picked lines, a finished duel logged to Prep.

  The chain resolves whole: a resolved link's card waits (`DuelState.resolved`) and the chain's Normal Spells and Traps go
  to the GY together with the last link (`DuelVerbs.resolve`, `Keep`). **1.0.83**: attacks by drag in the Battle Phase
  (onto their monster, or their hand for a direct attack; `DuelAction.Attack`, `DuelState.attacks`, a heavy arrow).

  **1.0.84**: New duel clears Ai's side of the log too, and **New topic** (the log's head) starts Ai afresh mid-game,
  keeping the table's moves (`Duels.newTopic`, `sendDuel(fresh = true)`).

  **1.0.86** (three feature agents beside two red teams): attack is a verb (`DuelVerb.ATTACK`, `Shift A`, `Duels.attacking`,
  `DropSpot.Score`) with a battle chip (`DuelBattle`, a suggestion only); the phone's phases fold to Next / End (`DuelLayout.phasesCompact`);
  another seat's open pile is Target-only (`DuelSeats`); Ai's cues by key (`Y`, `Shift Y`, Esc stops, 1–6 answer; `AiCue.primary`);
  undo skips talk (`DuelGame.undoMove`); the table draws for a turn (`TurnStart`, `DuelPrefs.autoDraw`; to Main 1 by itself until 1.0.93); token uids and lock
  ids are stamped on commit (`DuelIds`), dice keyed to the roll (`forRoll`); the log folded once (`DuelFolds`); `Secrets` covers
  short names and Ai's questions. The second red-team pass on 1.0.85 is in `DuelRedTeamTest` and `DuelTriggersTest`.

  `--duel-focus=`, `--duel-coords`, `--duel-spot=attack|s_h2_m3`, `--duel-spot-state=listening|answer|many`, `--duel-heard=`.

  **kai's table notes (1.0.87)**: a hand monster's effect reveals it while the chain stands (`DuelSight.onChain`) unless its
  text pays with it (`DuelCardInfo.handCost`); the Deck is backs; top / shuffled in / bottom (K, Alt K, Shift K; the Deck's
  thirds, `DeckPart`); chance is `DuelAction.Pick` (`discard random`, `random oh to gy`); a monster dropped on a monster goes
  on top (`Move.over`); the ATK/DEF plate sits inside the card's foot (`StatPlate`); the inspector's art fills its column.

  **The opening roll (1.0.88)**: two 3D dice a seat, dragged and thrown (`core/duel/dice`: `DiceSim` rigid bodies, plain
  `Double` maths so host and guest agree; `DieFaces.relabel` puts the stamped value on the face physics left up — the values
  are `DuelRandom`'s, stamped on commit with the throw in `OpeningRoll`); higher sum chooses (`GoFirst`), a tie rolls again;
  `DuelState.opening` holds the turn back until then; the log names numbers only once the dice land (`Duels.diceRolling`);
  Shift R / `roll`; `DuelPrefs.openingRoll`. `--duel-dice=rest|flying|settled|choose`.

  **The chain by keys, several cards at once (1.0.90)**: `Shift Q` resolves the whole chain (`DuelVerbs.resolveAll`); the chain
  well is a focus cell (`DuelFocus.Slot.Link`, ↑/↓ walk links) and Enter on a link offers Resolve / Negate / Target with it / Read
  (`ChainMenu`); `DuelAction.Negate` marks `ChainLink.negated` (an activated Spell/Trap to the GY with it); Y with no Ai is No
  response (`DUEL_PASS`, `DeskAction.WITHOUT_AI`). **Selection** (`core/duel/DuelSelection`): Ctrl/⌘ click toggles, Shift click a
  run, Shift Space the focus, a finger's hold starts select mode; badges "2/4", the bar over the hand offers the verbs every card
  takes (a card the eyes cannot see only `blindVerbs`), one verb one group; K / Shift K on several opens the **ordering strip**
  (top first as they will stand; Alt ←/→, drag, R random, Alt K shuffle in). Typed: `g gy1 h2 ban1`, `k gy1 gy3` (gy1 on top),
  `kb …`, `negate 2`, `resolve all`. `--duel-multi=true`, `--duel-order=top|bottom`, `--duel-chain-focus=N --duel-chain-menu=true`.

  **kai's table notes (1.0.93)**: the table draws for a turn and the phases are the player's (`TurnStart` makes the draw
  alone); no hand is seen before the opening roll is decided (`DuelSight.sees`, `beforeTurnOne`); a Main Deck card goes to the
  Extra Deck only face-up (`CardInst.extraDeck` from the deal, `DuelRules.MAIN_TO_EXTRA`; the drop and verb only for a
  Pendulum); a card facing the other seat wears its plate at its own foot; a set card wears its back at half opacity; a card
  over the Deck shrinks and fades (`overDeck`); one button puts the log and the card away together (`DuelPrefs.logShown`).

  **The hand held (1.0.94)**: the near hand's card is 1.25× the field's on the window's bottom edge with a fifth below it
  (`DuelLayouter.HAND_SCALE`/`HAND_CUT`, `DuelLayout.handCard`; the table stands on the bottom edge), overlapping and riffling
  round the card under the pointer or the keys (`DuelFrames.held`, `riffle`); the life-point pad closes on a press outside.

  **1.0.95**: their hand is held the same at the top edge (`farHandCard`, `held(fromTop)`); the card back wears the foil
  (`LocalCardFoil`); a face-up Normal Trap's Default is Set, and the word is **Default**; a card joining the chain lifts and
  shines a holo star (`drawFoilStar`, `TableCard.flash`); the opening dice rest on the S/T row in crop marks (`RestMarks`) and
  roll over the middle row (`DiceSim.INNER`).

  **1.0.96, a die and a coin at the table**: each seat's beside its Extra Deck (`DiceStage.home`); click to roll or flip from
  the corner, drag to carry and throw (`TableChance`, `fling`); `DiceSim.Shape.COIN`, `Toss`, `TossRuns`; `Dice`/`Coin` carry
  an optional `toss` stamped after the value, `DuelState.chance` holds where they landed until the next move (`DuelChanceTest`).

  **1.1.9**: put back by a carry home, a double-click, Alt R or `stow` (`DuelAction.Stow`, social); a hand's throw crosses onto their field (`Toss.reach` = `DiceSim.ACROSS`, none = `INNER`; the opening roll keeps `INNER`), folded onto what a window draws (`DiceStage.shown`); the opening dice draw over their panel; the chain well's words are `DuelFrames.Z_CHAIN`, under every window.

  **Shortcut at the table** (Phase D step 2, `D.md` §5¾.14): the Shortcut window is the table's `Chooser`, asking by replay
  (`ShortcutAsking`; words and placement `text/ShortcutWindow`, `PositionGlyphs`; `DuelShortcuts` part, `DeskScope.SHORTCUT_WINDOW`),
  handed written effects at `Duels.writtenEffects` (`FxSamples` in the reserved range until the library); `--duel-shortcut=which|…|declare`.

  `tools/shoot.sh --page=duel --duel=two --duel-play=true [--duel-replay=N] [--duel-facing=true] [--duel-select=near]`;
  `--duel-match=dialog|live|over` for Ai vs Ai.

  **Suggestions scored, past formats** (G2.3, `G2.md` §7): `ProposalScore` holds every applied proposal with a win-rate range to
  the games since (eight a side; held, and Brier of "it helps"), Test scores' last section and `proposals_scored`; every field
  read is kept by its day (`FieldArchive`, `<data>/field/archive/`, device-only) and a past day re-reads its own copy;
  `past_format`.

  **The ratios searched** (G2.4, `G2.md` §8): `RatioSearch` — ±1 swaps between engine cards only (a hand trap of your own
  has no opponent to answer), the same hands each, fixed before, called by Holm over the family (`calls`); `FieldHold` puts
  the suite's field cards in the other seat's hand at share × opening chance, drawn from seed and hand (paired), and
  `CompareSetup.against` asks such a hand again through it (`StressSearch.test`, `MapCache.stressed`). The Mapper's Search the
  ratios (`RatioDialog`), `deck_ratios`.

## Present

  `tools/shoot.sh --page=present --present=demo …` photographs it (`--present-mode=restyle` the dialog,
  `--present-record=setup|countdown|bar|paused|takes|rendering|render` recording).

## Shootout

  `core/shootout/store`: `<data>/shootout/<deck>/alone.json` and `<opponent deck>.json`, an append-only versioned
  `ShootoutLog` keeping Ai's fields (`judge`, `sawAi`, `ai`) and plan fingerprints from day one (`OldDataTest`); synced,
  backed up, deleted with the deck. `neue/shootout/Shootouts` (lazy, `h.shootout`) runs every fit off the frame thread and
  writes each answer as it is given. Keys `DeskScope.SHOOTOUT`; mouse and finger `ShootoutMouse`/`ShootoutTouch`.

  `tools/shoot.sh --page=shootout --shootout=demo --shootout-target=matchup --shootout-view=trial|results`.

  S4.5 **each plan its own deck** (1.1.93): an older plan's sided hands are read as that plan's — its own starting-point
  offset and reading of each card it changed (`ModelSpec.plans`, `Layout.planCard`, `Trial.plan`, `PlanPrint.delta`) — so a
  changed plan's old hands never speak for the new one's changed cards (`ShootoutPlansTest`).

## The Lounge

  **1.1.49**: a room plays the best of three (`Room.bestOf`, `MatchScore`, `LoungeMatch`: siding card for card, the loser
  choosing, `SidingStrip`); decks are checked by kai's builder rules (`LoungeLegality`, `DeckInfo.issues`, a room's
  `legalOnly`); the page's editor has `FilterPanel` (now in `:table`).

  **1.1.49**, too: Ai's answers stream into the log (`AgentPlayer.onText`, `Talk.streaming`); a deck kai brings from the library
  keeps its id (`Kept.library`, kai's saves only) and Ai playing it reads its guide, combos and playbook for its own seat;
  `Room.aiStrength` (Fast/Strong/Max); kai's *Just me* on the Duel page (`LoungeAiHears`); `LoungeLivePlaytest` runs only
  with `NEUE_LIVE_LOUNGE=1` and a key.

  **1.1.50**: Concede is a button (the page's bar, your own LP pad, Table ▾; `ConcedeButton`, `Duels.canConcede`), an ended
  duel says so over the table (`DuelOverBar`), `DuelView.conceded` reaches guests; every room says where Ai stands
  (`AiRow`, `Lounge.aiOff`), and the log's box says why Ai is absent (`TableHost.aiHint`).

## Gameplay Mapper

  **Lingering negation** is `Op.NegateEffects` (`FxState.negated`, `FxTable.negated`, `FxLink.life`).

## Effects written for the cards the person asked for

  **Cards that play themselves** (`DuelPrefs.autoEffects`, off by default, `D.md` §5½ 4): an Activate default becomes the
  card's Shortcut only through `DuelVerbs.defaultWith` (`FxTrust.playsItself`: trusted, no open warning, played by you); with
  the switch off `DuelVerbs.default` is untouched (`AutoEffectsTest`).

## The port: Neue on Android and on the Mac

1. **Neue first** (done): `:builder` extracted so Neue needs nothing of the
   tablet's look; `:desktopApp` deleted (never released — Neue is the desktop
   app); the tablet and play-stage docs moved to `docs/classic/`; README and this
   file lead with Neue.

3. **Neue is the APK** (v1.3.0, done), tablet landscape first: `MainActivity`
   renders `NeueRoot` on the same database; touch has its own table beside
   `DeskMouse`, and every hover-only affordance a touch equivalent; `:ui` and the
   studio's tablet task are deleted; an emulator smoke test runs in CI. A phone
   layout for Neue is a later phase.

A phone layout for the APK shipped in v1.3.5 (`NEUE.md` §1c). Next: play mode
rebuilt inside Neue.
