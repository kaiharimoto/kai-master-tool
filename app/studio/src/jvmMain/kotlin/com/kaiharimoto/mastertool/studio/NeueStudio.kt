package com.kaiharimoto.mastertool.studio

import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Decisions
import com.kaiharimoto.mastertool.core.ai.proposals.Proposals
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.Expect
import com.kaiharimoto.mastertool.core.ai.Role
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.deck.DeckVersions
import com.kaiharimoto.mastertool.core.duel.lounge.LoungeWire
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.builder.legalityRules
import com.kaiharimoto.neue.builder.CardActions
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.eval.EvalLog
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.eval.EvalRun
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.avatar.AvatarPlay
import com.kaiharimoto.mastertool.core.ai.avatar.Expression
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.providers.ModelNames
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.SetupStep
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookSample
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Editor
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Target
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Writer
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.board.DuelPhase
import com.kaiharimoto.mastertool.core.data.PoolProgress
import com.kaiharimoto.mastertool.core.deck.GroupStats
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelCardInfo
import com.kaiharimoto.mastertool.core.duel.DuelCatalog
import com.kaiharimoto.mastertool.core.duel.DuelGame
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.search.SearchPlayer
import com.kaiharimoto.mastertool.core.duel.search.ladder.Bench
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderBook
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderCodec
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderGame
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPair
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderPlayers
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderSeeds
import kotlinx.coroutines.delay
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.DuelVerbs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.ResponseWindow
import com.kaiharimoto.mastertool.core.duel.Place
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ZoneKind
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.ComboBook
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.duel.dice.DiceSim
import com.kaiharimoto.mastertool.core.duel.dice.DiceStage
import com.kaiharimoto.mastertool.core.duel.dice.DiceThrow
import com.kaiharimoto.mastertool.core.duel.dice.Quat
import com.kaiharimoto.mastertool.core.duel.dice.V3
import com.kaiharimoto.mastertool.core.duel.dice.Toss
import com.kaiharimoto.mastertool.core.duel.net.DuelHost
import com.kaiharimoto.mastertool.core.duel.net.DuelMirror
import com.kaiharimoto.mastertool.core.duel.text.DuelNotation
import com.kaiharimoto.mastertool.core.layout.DuelFocus
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
import com.kaiharimoto.mastertool.core.layout.Revealed
import com.kaiharimoto.mastertool.core.model.CardArt
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.motion.ZenArrangement
import com.kaiharimoto.mastertool.core.motion.ZenPhase
import com.kaiharimoto.mastertool.core.motion.ZenPick
import com.kaiharimoto.mastertool.core.perf.RestSettle
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.prep.DrillStat
import com.kaiharimoto.mastertool.core.prep.IsoDate
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.PrepProfile
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.present.Presentation
import com.kaiharimoto.mastertool.core.present.Themes
import com.kaiharimoto.mastertool.core.present.edit.PresentEdits
import com.kaiharimoto.mastertool.core.present.stage.WebcamZone
import com.kaiharimoto.mastertool.core.search.EffectKind
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.mastertool.core.start.StartPrefs
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.mastertool.core.sync.SyncPrefs
import com.kaiharimoto.mastertool.core.ydk.YdkeCodec
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.ai.Attachments
import com.kaiharimoto.neue.ai.LivingDoc
import com.kaiharimoto.neue.ai.Question
import com.kaiharimoto.neue.ai.openWizard
import com.kaiharimoto.neue.ai.previewTuning
import com.kaiharimoto.neue.ai.bookChanged
import com.kaiharimoto.neue.ai.previewVoice
import com.kaiharimoto.neue.ai.askTune
import com.kaiharimoto.neue.art.ArtCropping
import com.kaiharimoto.neue.duel.Duels
import com.kaiharimoto.neue.duel.TableNet
import com.kaiharimoto.neue.duel.Replay
import com.kaiharimoto.neue.duel.dice.DiceCarry
import com.kaiharimoto.neue.duel.dice.RESTING
import com.kaiharimoto.neue.duel.dice.DIE_HOME
import com.kaiharimoto.neue.kit.Ambient
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.pages.GuideExport
import com.kaiharimoto.neue.phoneMenu
import com.kaiharimoto.neue.playMenu
import com.kaiharimoto.mastertool.core.present.modules.ModuleInput
import com.kaiharimoto.mastertool.core.present.modules.SideMatchup
import com.kaiharimoto.mastertool.core.present.modules.SideTurn
import com.kaiharimoto.mastertool.core.present.modules.MatchRow
import com.kaiharimoto.mastertool.core.present.modules.RoundRow
import com.kaiharimoto.mastertool.core.present.modules.Shoutout
import com.kaiharimoto.mastertool.core.present.modules.GroupOdds
import com.kaiharimoto.mastertool.core.present.modules.Modules
import com.kaiharimoto.mastertool.core.present.modules.Pick
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.data.CardRepository
import com.kaiharimoto.mastertool.core.data.DatabaseFactory
import com.kaiharimoto.mastertool.core.data.DeckRepository
import com.kaiharimoto.mastertool.core.data.PreferencesRepository
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.prefs.NeuePreferences
import com.kaiharimoto.mastertool.core.prefs.NeueTheme
import com.kaiharimoto.mastertool.core.remote.HttpClientFactory
import com.kaiharimoto.mastertool.core.remote.YgoProDeckApi
import com.kaiharimoto.mastertool.core.update.DesktopOs
import com.kaiharimoto.mastertool.core.update.GitHubReleaseApi
import com.kaiharimoto.mastertool.core.update.NeueUpdateChecker
import com.kaiharimoto.mastertool.core.update.Release
import com.kaiharimoto.mastertool.core.update.UpdateChecker
import com.kaiharimoto.mastertool.ui.AppDependencies
import com.kaiharimoto.mastertool.ui.DeckFileAccess
import com.kaiharimoto.mastertool.ui.ImportedFile
import com.kaiharimoto.mastertool.ui.configureImageLoader
import com.kaiharimoto.mastertool.ui.update.AppUpdater
import com.kaiharimoto.mastertool.ui.update.InstallOutcome
import com.kaiharimoto.neue.Drawer
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.theme.MaterialGroundState
import com.kaiharimoto.neue.NeueRoot
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.platform.PickedFile
import com.kaiharimoto.neue.prep.PrepTab
import com.kaiharimoto.neue.rememberHolders
import com.kaiharimoto.neue.shot.ShotStyle
import com.kaiharimoto.neue.start.StudioStart
import com.kaiharimoto.neue.update.NeueUpdates
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.swing.Swing
import org.jetbrains.skia.EncodedImageFormat
import com.kaiharimoto.neue.platform.Platform
import java.io.File
import java.util.UUID
import java.util.TimeZone

/**
 * Neue Master Tool, photographed.
 *
 * The same idea as the play-stage studio — the real root composable, real
 * card art, a clock advanced by hand, no window — pointed at the desktop app.
 * One run is one picture, named by `--name`:
 *
 * ```
 * tools/shoot.sh --neue --page=builder --theme=ink --width=2560 --height=1440 --name=builder-ink
 * ```
 *
 * `--page` is decks, builder, odds, stats or settings. `--select=main:3` puts
 * a card in the inspector (`--inspect=<passcode>` any card of the pool); `--hover=x,y` moves the pointer there (fractions of
 * the frame); `--lens=roles`, `--palette`, `--drawer=issues|groups`, `--genesys=true`, `--legal-as-of=`,
 * `--query=ash` and `--scale=1.25` set the rest of the scene.
 */
fun neueMain(args: Array<String>) {
    val map = args.mapNotNull { arg -> arg.removePrefix("--").split("=", limit = 2).let { if (it.size == 2) it[0] to it[1] else it[0] to "true" } }.toMap()
    diceFrames = map["duel-dice-frames"]?.toIntOrNull()
    val width = map["width"]?.toInt() ?: 1920
    val height = map["height"]?.toInt() ?: 1080
    val density = map["density"]?.toFloat() ?: 1f
    val out = File(map["out"] ?: "../shots").apply { mkdirs() }
    val name = map["name"] ?: "neue-${map["page"] ?: "builder"}"
    val data = File(map["data"] ?: File(System.getProperty("user.home"), ".cache/mastertool-studio").path).apply { mkdirs() }
    // --scene=<folder>: the made-up builder scene (tools/rust/builder_scene.py; BuilderScene), its pool seeded and its deck
    // imported, so nothing is drawn from YGOPRODeck.
    val sceneDir = map["scene"]?.let { File(it) }
    val deck = File(map["deck"] ?: sceneDir?.let { File(it, "deck.ydkx").path } ?: "../ydk/lab.ydkx")
    // --chessy[=grin,fangs]: Chessy's sheet through the app's renderer, no app around her (ChessyStudio)
    if (map["chessy"] != null) return chessyShot(map, out, if (map["name"] != null) name else "chessy")
    // --kit=specimen: the kit on one page, no app around it (Neue UI, slice 2; KitStudio)
    if (map["kit"] != null) return kitShot(map, out, if (map["name"] != null) name else "kit")
    // --specimen=r0: the type and the three looks alone, with what was measured, for the Rust rewrite's trials (SpecimenStudio)
    if (map["specimen"] != null) return specimenShot(map, out)
    // --material-cost=true: Material's ground measured on its own, for tools/budgets.py's materialGround (MaterialStudio)
    if (map["material-cost"] == "true") return materialCostShot(map, out, if (map["name"] != null) name else "material")

    // --material-shader=true: Material's ground by its shader (MATERIAL.md §4.3), run by Skia in software here, pixel by pixel,
    // to photograph the path a GPU desk draws; without it the studio draws the CPU path, as a software desk does.
    if (map["material-shader"] == "true") System.setProperty("neue.groundShader", "true")

    if (sceneDir != null) BuilderScene.seed(File(data, "neue-" + DatabaseFactory.DATABASE_NAME), sceneDir, System.currentTimeMillis())
    val deps = dependencies(data, deck)
    runBlocking { println("[neue-studio] card pool: ${deps.cardRepository.sync(force = false)}") }

    var holders: NeueHolders? = null
    runBlocking(Dispatchers.Swing) {
        val scene = ImageComposeScene(width, height, Density(density), coroutineContext = coroutineContext) {
            Scene(deps, data) { holders = it }
        }
        try {
            val clock = FrameClock(scene, pauseMillis = (map["pause"] ?: "6").toLong())
            clock.run(20)
            val h = holders ?: error("the scene never composed")
            h.neue.update {
                it.copy(
                    // --look=material: Material's ground (docs/neue-ui/MATERIAL.md), written as the app writes it (theme Dark).
                    theme = if (map["theme"] == "ink" || map["look"] == "material") NeueTheme.INK else NeueTheme.PAPER,
                    look = map["look"]?.takeIf { it == "material" },
                    // --contrast=high: any look in High contrast (NEUE-UI §9).
                    contrast = if (map["contrast"] == "high") NeuePreferences.CONTRAST_HIGH else it.contrast,
                    // --material-motion=false: Material's first step held still (time 0, no pointer), which is material.js's
                    // first step for the same window: laid beside `tools/neue-ui-material/still.js`'s picture of it.
                    materialMotion = map["material-motion"] != "false",
                    scale = map["scale"]?.toFloat() ?: 1f,
                    filtersOpen = map["filters"] == "true",
                    poolWidth = map["pool"]?.toFloat() ?: it.poolWidth,
                    // The Groups panel's slides turn every 6 s of real time while autoplay is on, so the slide a shot shows
                    // depended on how long the run took: two shots of one commit differed 2.6-2.8 % (runs 47973471452 and
                    // 47976189113), a false "moved" on the contact sheet. Held still unless asked, as kai has them
                    // (desk_prefs, 2026-12-08); --slides-auto=true turns them again.
                    slidesAutoplay = map["slides-auto"] == "true",
                    // The made-up scene draws its faces with no foil, so no shader moves a pixel of the Rust rewrite's
                    // reference. Not a --foil flag: tools/configs/kai.json waits on the studio reading one ("foil-off"),
                    // and its budgets were set against shots with the foil on.
                    foil = if (sceneDir != null) "off" else it.foil,
                )
            }
            whoAndWhat(h, deps, map)
            // --settings-scroll=N: Settings scrolled N pixels, for a section below its first screen (The Lounge, the operator).
            h.neue.studioSettingsScroll = map["settings-scroll"]?.toIntOrNull()
            // --lens=roles etc. is below; --dock=PEEK|HALF|FULL sets the phone's pool dock.
            map["dock"]?.let { d -> h.neue.update { it.copy(phoneDockStop = d.uppercase()) } }
            // --opponent=NAME with no web (slice 5): New opponent over the builder's own deck's Siding. The editor reads the
            // name once, as it is first composed, so it is typed before the page is chosen.
            if (map["ydkw"] == null) map["opponent"]?.let { h.webs.newOpponent = it }
            h.neue.page = when (map["page"]) {
                "decks" -> Page.DECKS
                "siding" -> Page.SIDING
                "format" -> Page.FORMAT
                "prep" -> Page.PREP
                "present" -> Page.PRESENT
                "duel" -> Page.DUEL
                "world" -> Page.WORLD
                "shootout" -> Page.SHOOTOUT
                "mapper" -> Page.MAPPER
                "settings" -> Page.SETTINGS
                else -> Page.BUILDER
            }
            // The webs are read at the app's start, which the studio does not run: for pages that show them.
            if (map["page"] == "siding" || map["page"] == "format" || map["page"] == "prep") {
                h.webs.load()
                h.prep.load()
                clock.run(30)
            }
            // --grow=0.4: the deck drawn that small first and then full size — the cards grow
            // after their pictures were decoded, as they do when the window is maximised on
            // opening. Before DecodeSize they kept the small decode and looked blurry.
            map["grow"]?.toFloatOrNull()?.let { z -> h.neue.update { it.copy(deckZoom = z) } }
            clock.run((map["settle"] ?: "150").toInt())
            if (map["grow"] != null) {
                h.neue.update { it.copy(deckZoom = 1f) }
                clock.run(60)
            }

            // --save: the deck into the library, so `01 Decks` has a row; --covers=0,1,2 puts
            // those main-deck cards on its cover; --default marks it the deck that opens first.
            if (map["save"] == "true") {
                h.builder.save()
                clock.run(20)
                val id = h.builder.deckId
                map["covers"]?.let { spec ->
                    val raw = spec.split(",").mapNotNull { h.builder.deck[DeckSection.MAIN].getOrNull(it.trim().toInt())?.value }
                    if (id != null) h.neue.update { it.copy(covers = it.covers + (id to raw)) }
                }
                if (map["default"] == "true" && id != null) h.neue.update { it.copy(defaultDeckId = id) }
                println("[neue-studio] saved as $id; covers ${h.neue.prefs.covers[id]}; default ${h.neue.prefs.defaultDeckId}")
            }
            // --duel=two|one|solo: the builder's deck against itself on the duel table (1.0.74), dealt from a
            // fixed seed; --duel-play=true plays a turn's worth of moves on both sides; --duel-know=seat hides
            // the far hand; --duel-strip=gy|deck|extra|banished opens that pile of the near seat.
            map["duel"]?.let { mode ->
                val b = h.builder
                val main = b.deck.main.map { it.value }
                val extra = b.deck.extra.map { it.value }
                val index = b.index
                h.duel.catalog = DuelCatalog { code ->
                    index.byId(CardId(code))?.let(DuelCardInfo::of)
                }
                h.neue.update {
                    it.copy(duel = it.duel.copy(
                        twoSided = mode != "one",
                        knowledge = if (map["duel-know"] == "seat") DuelPrefs.KNOW_SEAT else DuelPrefs.KNOW_ALL,
                        // --duel-facing=true: the far seat's cards turned to face them (1.0.78).
                        facing = map["duel-facing"] == "true",
                        // --duel-coords=true: every place's coordinate at its corner (1.0.87).
                        coordinates = map["duel-coords"] == "true",
                    ))
                }
                val solo = mode == "solo"
                // --duel-dice=rest|held|flying|settled|choose|over: the opening roll (1.0.87) — the dice resting in front of each
                // field, held in the hand over the near field, the near seat's throw mid-flight (the far seat's landed),
                // the near seat's landed (the far still to throw), or both landed and the near seat choosing.
                val dice = map["duel-dice"]
                fun header(seed: Long) = DuelHeader(
                    id = "studio",
                    seed = seed,
                    seats = listOf(
                        // The made-up scene names nobody and no real card.
                        SeatSetup(if (sceneDir != null) "You" else "Kai", main, extra, deckId = if (map["duel-combos"] != null) "studio" else null),
                        if (solo) SeatSetup("Rival") else SeatSetup("Rival", main, extra),
                    ),
                    solo = solo,
                    openingRoll = dice != null,
                )
                // For the choice, a seed whose first round the near seat wins; for the flight, one that does not tie.
                val seed = if (dice == null) 7L else (7L..400L).first { sd ->
                    var g = DuelGame.start(header(sd))
                    g = g.act(DuelAction.OpeningRoll(0), 0).game
                    g = g.act(DuelAction.OpeningRoll(1), 1).game
                    g.state.opening?.winner == 0
                }
                h.duel.start(header(seed))
                // --duel-combos=true: the near seat's deck is a kept one with two combos, for --open=duel-ai: one its hand can
                // play, one that needs a card still in its deck.
                map["duel-combos"]?.let { studioCombos(h); h.duel.combosOpen = it == "open" }
                if (map["duel-play"] == "true") studioDuelMoves(h, if (sceneDir != null) "Anything on that?" else "Ash on that?")
                // --duel-search=true: Search in Ai's seat at kai's table (Phase E, E.3b) — the top seat, its turn begun; the shot
                // once it has played it.
                if (map["duel-search"] == "true") {
                    h.neue.update { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiPlayer = DuelPrefs.SEARCH, aiPlays = true, aiSeat = 1, aiPace = 0, aiStrength = DuelPrefs.FAST)) }
                    h.duel.act(DuelAction.EndTurn, 0)
                    h.duel.bottom = 0
                }
                // --duel-chain=N: N links on the chain (the near hand's cards, then the field's), for the chain well under
                // the table's windows (1.1.9); --duel-lp=near|far opens the life-point pad over it.
                map["duel-chain"]?.toIntOrNull()?.let { n ->
                    val d = h.duel
                    val st = d.game!!.state
                    val pool = st.seats[0].hand.map { 0 to it } + st.onField().mapNotNull { u -> st.cards[u]?.let { it.controller to u } }
                    for ((seat, u) in pool) {
                        if (d.game!!.state.chain.size >= n) break
                        if (d.game!!.state.chain.any { it.uid == u }) continue
                        d.act(DuelAction.ChainAdd(seat, u), seat)
                    }
                    println("[neue-studio] chain: ${d.game!!.state.chain.size} links")
                }
                map["duel-lp"]?.let { h.duel.lpPad = if (it == "far") 1 else 0 }
                // --duel-drawer=card|log: that drawer open, where the rails are drawers (a phone).
                map["duel-drawer"]?.let { h.duel.drawer = it }
                map["duel-strip"]?.let { k ->
                    val kind = when (k) {
                        "deck" -> PileKind.DECK
                        "extra" -> PileKind.EXTRA
                        "banished" -> PileKind.BANISHED
                        else -> PileKind.GY
                    }
                    h.duel.openPile(0, kind)
                }
                // --duel-attack=arm|declared: the Battle Phase, the near seat's first face-up Attack Position monster
                // waiting for what it attacks (its band), or attacking their first monster (the battle chip) (1.0.86).
                map["duel-attack"]?.let { how ->
                    val d = h.duel
                    d.bottom = 0
                    d.act(DuelAction.Phase(DuelPhase.BATTLE), 0)
                    val st = d.game!!.state
                    val mine = st.onField().firstOrNull { DuelVerbs.canAttack(st, 0, it) }
                    val theirs = st.onField().firstOrNull { u -> st.cards[u]?.controller == 1 && st.placeOf(u).let { it is Place.Zone && it.kind != ZoneKind.SPELL && it.kind != ZoneKind.FIELD } && st.cards[u]?.faceUp == true }
                    if (mine != null) {
                        d.verb(mine, DuelVerb.DEFAULT)
                        if (how == "declared") d.attack(theirs)
                    }
                    println("[neue-studio] attack: ${how} with $mine at $theirs; attacking ${d.attacking}; chip ${d.game?.let { com.kaiharimoto.mastertool.core.duel.DuelBattle.pending(it, d.catalog) }}")
                }
                // --duel-setup=true: the setup dialog over the duel; --duel-over=true: the far seat has conceded.
                if (map["duel-setup"] == "true") h.duel.setupOpen = true
                if (map["duel-over"] == "true") h.duel.act(DuelAction.Concede(1), 1)
                // --duel-defense=true: the near seat's first face-up Attack Position monster turned to Defense
                // (1.0.87), for the ATK / DEF plate on a card lying across.
                if (map["duel-defense"] == "true") {
                    val st = h.duel.game!!.state
                    st.seats[0].monsters.filterNotNull().firstOrNull { st.cards[it]?.pos == CardPosition.FACE_UP_ATK }
                        ?.let { println("[neue-studio] defense: $it turned ${h.duel.verb(it, com.kaiharimoto.mastertool.core.duel.DuelVerb.POSITION)}") }
                }
                // --duel-select=near|far: a card on that side's field selected, its verb strip out (1.0.78).
                map["duel-select"]?.let { side ->
                    val g = h.duel.game!!
                    val seat = if (side == "far") 1 else 0
                    val uid = g.state.seats[seat].monsters.firstOrNull { it != null } ?: g.state.seats[seat].hand.firstOrNull()
                    if (uid != null) {
                        h.duel.inspected = uid
                        h.duel.selection = setOf(uid)
                        h.duel.verbStrip = true
                    }
                }
                // Several cards, one move (1.0.90): --duel-multi=true selects across the near GY and banished pile (two
                // cards banished first) with the banished pile laid open, its badges and the selection's bar showing;
                // --duel-order=top|bottom opens the ordering strip on three of them.
                if (map["duel-multi"] == "true" || map["duel-order"] != null) {
                    val d = h.duel
                    d.bottom = 0
                    val st0 = d.game!!.state
                    d.act(st0.seats[0].deck.take(2).map { DuelAction.Move(it, Place.Pile(0, PileKind.BANISHED), CardPosition.FACE_UP_ATK, "banish") }, 0)
                    val st = d.game!!.state
                    val gy = st.seats[0].gy
                    val ban = st.seats[0].banished
                    val picked = listOfNotNull(gy.getOrNull(0), ban.getOrNull(0), gy.getOrNull(1), ban.getOrNull(1))
                    picked.forEach { d.toggleSelect(it) }
                    if (map["duel-order"] != null) {
                        val three = listOfNotNull(gy.getOrNull(0), ban.getOrNull(0), st.seats[0].hand.firstOrNull())
                        d.clearSelection()
                        three.forEach { d.toggleSelect(it) }
                        d.verbAll(if (map["duel-order"] == "bottom") DuelVerb.DECK_BOTTOM else DuelVerb.DECK_TOP)
                        d.orderMove(1)
                    } else {
                        d.openPile(0, PileKind.BANISHED)
                    }
                    println("[neue-studio] multi: selection ${d.selection}, ordering ${d.ordering}")
                }
                // The chain by keys (1.0.90): --duel-chain-focus=N builds a chain of three and walks the keys' focus onto its
                // link N in the chain well; --duel-chain-menu=true opens Enter's menu there.
                map["duel-chain-focus"]?.let { spec ->
                    val d = h.duel
                    d.bottom = 0
                    val st = d.game!!.state
                    val near = st.seats[0].hand.firstOrNull()
                    val far = st.onField().firstOrNull { st.cards[it]?.controller == 1 }
                    near?.let { d.act(DuelAction.ChainAdd(0, it), 0) }
                    st.onField().firstOrNull { st.cards[it]?.controller == 0 }?.let { d.act(DuelAction.ChainAdd(0, it), 0) }
                    val n = d.game!!.state.chain.size
                    val link = ((spec.toIntOrNull() ?: n) - 1).coerceIn(0, (n - 1).coerceAtLeast(0))
                    d.focusOn(DuelFocus.Slot.Link(link))
                    if (map["duel-chain-menu"] == "true") { d.chainMenu = link; d.chainCursor = 0 }
                    println("[neue-studio] chain: ${d.game!!.state.chain.size} links (far $far), focus ${d.focus}, menu ${d.chainMenu}")
                }
                // --duel-focus=m3|h2|ogy|…: Command mode's ring on that coordinate, as the arrows would leave it (1.0.87);
                // --duel-focus-menu=true opens the card's verbs as Enter does, --duel-pick=h2 picks that card up first.
                map["duel-focus"]?.let { coord ->
                    val d = h.duel
                    val st = d.game!!.state
                    val shape = DuelFocus.Shape(twoSided = h.neue.prefs.duel.twoSided)
                    fun slotFor(c: String) = DuelFocus.cells(st, d.bottom, shape).map { it.slot }
                        .firstOrNull { DuelFocus.label(it, d.bottom) == c }
                    map["duel-pick"]?.let { p -> slotFor(p)?.let { d.picked = DuelFocus.uidAt(st, it) } }
                    val slot = slotFor(coord)
                    d.focusOn(slot)
                    val uid = d.focusUid()
                    if (map["duel-focus-menu"] == "true" && uid != null) {
                        d.inspected = uid
                        d.selection = setOf(uid)
                        d.verbStrip = true
                        d.verbCursor = 1
                    }
                    println("[neue-studio] focus: $coord -> $slot, card $uid, picked ${d.picked}")
                }
                // Command mode's Spotlight (1.0.87): --duel-spot=s_h2_m3 (underscores for spaces) opens it holding that line (--duel-spot alone: empty;
                // --duel-spot=attack: the Battle Phase and an attack the table can make); --duel-spot-state=listening|answer|many
                // (listening: the microphone's bars, the words so far from --duel-heard; answer: the line made, so a question
                // answers; many: the line as given, joined with ";"); --duel-heard="summon ash blossom to monster three" runs
                // the heard words through the real wiring (normalize, classify, shown to confirm).
                val spotState = map["duel-spot-state"]
                if (map["duel-spot"] != null || map["duel-heard"] != null || spotState != null) {
                    val d = h.duel
                    d.bottom = 0
                    // Shot arguments are split on spaces: an underscore stands for one ("s_h2_m3").
                    var line = map["duel-spot"]?.takeIf { it != "true" }?.replace('_', ' ') ?: ""
                    if (line == "attack") {
                        d.act(DuelAction.Phase(DuelPhase.BATTLE), 0)
                        val st = d.game!!.state
                        val mine = st.onField().firstOrNull { DuelVerbs.canAttack(st, 0, it) }
                        val theirs = st.onField().firstOrNull { u -> st.cards[u]?.controller == 1 && st.cards[u]?.faceUp == true && st.placeOf(u).let { it is Place.Zone && (it.kind == ZoneKind.MONSTER || it.kind == ZoneKind.EMZ) } }
                        fun at(u: Int?) = u?.let { DuelNotation.coordOf(st, it, 0, d.game!!.header.seed) }
                        line = "a ${at(mine) ?: "m1"} ${at(theirs) ?: "direct"}"
                    }
                    val heard = map["duel-heard"]?.replace('_', ' ')
                    // A few lines made before, for the empty box's Recent.
                    listOf("draw", "s h1 m3", "bp").forEach { d.rememberLine(it) }
                    when (spotState) {
                        "listening" -> {
                            d.openSpotlight(mode = com.kaiharimoto.mastertool.core.duel.text.Spotlight.Mode.LISTENING)
                            d.spotlight = d.spotlight?.copy(heard = heard ?: "summon ash blossom to")
                            d.spotlightLevels = listOf(0.02f, 0.05f, 0.11f, 0.16f, 0.09f, 0.14f, 0.12f, 0.06f, 0.15f, 0.1f, 0.04f, 0.13f, 0.08f, 0.03f)
                        }
                        "answer" -> {
                            if (heard != null) com.kaiharimoto.neue.duel.spotHeard(h.table, heard)
                            else { d.openSpotlight(line.ifEmpty { "their field" }, swallow = null); com.kaiharimoto.neue.duel.spotEnter(h.table, keep = false) }
                        }
                        else -> if (heard != null) com.kaiharimoto.neue.duel.spotHeard(h.table, heard) else d.openSpotlight(line, swallow = null)
                    }
                    println("[neue-studio] spotlight: ${d.spotlight}")
                }
                // --duel-shortcut=which|pick|pick2|place|extra|target|order|declare: the Shortcut window (Phase D §5¾) on the
                // reserved-range samples' table (`FxSamples`), stood at that question.
                map["duel-shortcut"]?.let { shot -> studioShortcut(h, shot) }
                // --duel-replay=N: the duel as a replay, stood at entry N (or halfway), with a note there.
                map["duel-replay"]?.let { spec ->
                    val g = h.duel.game!!
                    val at = spec.toIntOrNull() ?: (g.cursor / 2)
                    h.duel.replay = Replay("studio", g.record("Studio duel"), at)
                    h.duel.note(if (sceneDir != null) "A trap here would have stopped the whole line" else "Ash here would have stopped the whole line")
                    // --duel-review=bar|library: the misplay finder (F.1) — marks on the timeline, the step just played judged, or
                    // the library's monthly chart. The judgements are made up for the picture; the review itself is ReviewTest's.
                    map["duel-review"]?.let { how -> studioReview(h, g, at, how) }
                }
                // --duel-net=guest: the same duel as the guest's seat is sent it over the network — its own view only; host|join:
                // New duel at a table opened or looked for; waits|asked: the host's table, waiting or asked to take back.
                map["duel-net"]?.let { how -> studioNet(h, how, if (sceneDir != null) "Robin" else "Kai") }
                // --duel-ai=search|model: "Ai and combos", for that player.
                map["duel-ai"]?.let { player -> studioAiDialog(h, player) }
                h.neue.page = Page.DUEL
                clock.run(120)
                if (map["duel-search"] == "true") {
                    // The search plays on the table's own clock: until its turn is over, or a minute.
                    var waited = 0
                    while (waited < 60_000 && (h.searchSeat.thinking || h.duel.game?.state?.active == 1)) {
                        delay(200)
                        waited += 200
                        clock.run(2)
                    }
                    val g = h.duel.game!!
                    println("[neue-studio] search at the table: turn ${g.state.turn}, ${g.played.count { it.by?.engine == SearchPlayer.VERSION }} moves by the search")
                }
                if (dice != null) studioDice(h, dice, clock)
                // --duel-chance=landed|flying|held|far|home|carried|stowed: the table's die and coin (1.0.96) — both seats' thrown and lying on the
                // field, the near seat's coin mid-flip, or the near seat's die carried in the hand.
                map["duel-chance"]?.let { studioChance(h, it, clock) }
                val g = h.duel.game!!
                println("[neue-studio] duel: ${g.cursor} entries, field ${g.state.onField().size}, hands ${g.state.seats.map { it.hand.size }}, lp ${g.state.seats.map { it.lp }}")
            }
            // --duel-match=dialog|live|over: Ai vs Ai (`docs/phases/C.md` §6) — the start dialog, a match being watched (the second
            // seat mid-turn), or one played to its end; scripted players through the real referee, no model called.
            map["duel-match"]?.let { studioMatch(h, it, clock, madeUp = sceneDir != null) }
            // --duel-solve=dialog|replay: Solve this turn (Phase E, E.2) on the dealt duel's turn 2 — the dialog, or its line as a replay.
            map["duel-solve"]?.let { studioSolve(h, it, clock) }
            // --lounge=closed|open: the Lounge's dialog on the Duel page (docs/LOUNGE.md) — before it is opened, or open with a
            // passcode set and a room made (the door really listens on its port while the studio runs).
            map["lounge"]?.let { mode ->
                val lounge = h.lounge
                if (mode == "open") {
                    lounge.setPasscode("studio-passcode")
                    lounge.update { it.copy(address = "https://duel.labrynth.info", tunnel = false) }
                    clock.run(60)
                    Thread.sleep(1500)
                    clock.run(20)
                    lounge.openLounge()
                    clock.run(20)
                    lounge.client?.ask(LoungeWire.Create("Locals"))
                    clock.run(20)
                    lounge.client?.ask(LoungeWire.Enter(null))
                }
                lounge.dialogOpen = true
                clock.run(60)
                println("[neue-studio] lounge: open=${lounge.open} problem=${lounge.problem} members=${lounge.client?.lounge?.members?.size}")
            }
            // --duel-records=demo: Replays opened on a tally of finished duels — against people at several settings, and Ai vs Ai
            // by models and decks (the design review, finding 11).
            map["duel-records"]?.let { studioRecords(h, clock, madeUp = sceneDir != null) }
            // --present=demo: a deck profile of the builder's deck (1.0.70), opened in the editor;
            // --present-style=spotlight|slides|buildup, --present-theme=arena|neon|…, --present-webcam=tr|tl|br|bl|left|right|off,
            // --present-slide=N the slide in view, --present-mode=library|edit|play|overview|notes, and
            // --present-frames=N,K: from that slide, the next click and N stills K frames apart;
            // --present-module=TYPE: a module's slides from sample data; --present-names=made-up: a made-up speaker, for the
            // pictures the Rust rewrite keeps.
            if (map["present"] == "demo") {
                val style = when (map["present-style"]) {
                    "slides" -> Presentation.STYLE_SLIDES
                    "buildup" -> Presentation.STYLE_BUILD_UP
                    else -> Presentation.STYLE_SPOTLIGHT
                }
                val webcam = when (map["present-webcam"] ?: "br") {
                    "off" -> WebcamZone()
                    "tr" -> WebcamZone(true, WebcamZone.TOP_RIGHT)
                    "tl" -> WebcamZone(true, WebcamZone.TOP_LEFT)
                    "bl" -> WebcamZone(true, WebcamZone.BOTTOM_LEFT)
                    "left" -> WebcamZone(true, WebcamZone.LEFT_COLUMN)
                    "right" -> WebcamZone(true, WebcamZone.RIGHT_COLUMN)
                    else -> WebcamZone(true, WebcamZone.BOTTOM_RIGHT)
                }
                val snap = PresentEdits.snapshot(
                    h.builder.deck, h.builder.groups, h.builder.deckName, h.builder.deckId, h.neue.prefs.groupArrangement,
                    h.neue.prefs.arts, 0, System.currentTimeMillis(),
                )
                var p = PresentEdits.newProfile(
                    "pstudio", "${h.builder.deckName} deck profile", snap, style, map["present-theme"]?.let { Themes.named(it)?.id } ?: Themes.MASTER,
                    webcam, if (map["present-names"] == "made-up") "Robin Example" else "kai", System.currentTimeMillis(), kotlin.random.Random(7),
                )
                // A note on each group's step, as a creator would write it.
                p = p.copy(slides = p.slides.map { sl ->
                    val f = sl.deck ?: return@map sl
                    if (f.all) sl else sl.copy(deck = f.copy(note = "Why these: what they open, what they need, and the line they start."))
                })
                // --present-module=SIDING|MATCHUPS|PERFORMERS|…: that module's slides after the title, from sample
                // data made of the deck's own cards (1.0.71), the first of them in view.
                var moduleFirst: String? = null
                map["present-module"]?.uppercase()?.let { type ->
                    val ids = h.builder.deck.main.map { it.value }.distinct()
                    val side = h.builder.deck.side.map { it.value }.distinct().ifEmpty { ids.takeLast(3) }
                    fun pick(i: Int, note: String) = Pick(ids[i % ids.size], note)
                    val input = ModuleInput(
                        title = "",
                        matchups = listOf(
                            SideMatchup("Snake-Eye", SideTurn(ids.take(2), side.take(2), "Their board is one big turn: stop it early."), SideTurn(ids.drop(2).take(2), side.take(2), "Break the board, then out-grind."), "The most played deck."),
                            SideMatchup("Yubel", SideTurn(ids.take(1), side.take(1), "Keep the board small."), SideTurn(ids.take(1), side.takeLast(1), "Out them with removal."), ""),
                        ),
                        rows = listOf(
                            MatchRow("Snake-Eye", 0.6, 10, 0.4, 10, 0.5, 10, 0.55, 10, 0.52, 20, 30),
                            MatchRow("Yubel", 0.7, 8, 0.5, 8, 0.6, 8, 0.6, 8, 0.6, 16, 20),
                            MatchRow("Fiendsmith", 0.4, 6, 0.3, 6, 0.35, 6, 0.4, 6, 0.37, 12, 25),
                        ),
                        expected = 0.54,
                        strong = listOf(pick(0, "Opened every hand it touched"), pick(3, "Live in every matchup")),
                        weak = listOf(pick(5, "Dead going second"), pick(7, "Too slow against Yubel")),
                        picks = listOf(pick(1, "The starter"), pick(2, "Extends through a hand trap"), pick(4, "The payoff")),
                        rounds = listOf(RoundRow(1, "Snake-Eye", "Won"), RoundRow(2, "Yubel", "Won"), RoundRow(3, "Fiendsmith", "Lost"), RoundRow(4, "Tenpai", "Won")),
                        record = "3–1",
                        placement = "Top 8",
                        shoutouts = listOf(Shoutout(null, "Locals crew", "@locals", "Testing every week"), Shoutout(null, "Card shop", "@shop", "Hosting the event")),
                        odds = GroupStats.of(h.builder.deck, h.builder.groups, { h.builder.index.byId(it) }).groups.map { g ->
                            GroupOdds(g.name, g.opening, g.openingSecond, g.main + g.extra + g.side, g.color)
                        },
                        code = YdkeCodec.encode(h.builder.deck),
                    ).let { if (type == Modules.TOURNAMENT) it.copy(title = "Regional Qualifier", subtitle = "2026-09-20 · 120 players · Tier 2") else it }
                    val made = Modules.generate(type, input, System.currentTimeMillis(), kotlin.random.Random(4))
                    var after = 0
                    made.forEach { sl -> p = PresentEdits.addSlide(p, sl, after); after++ }
                    moduleFirst = made.firstOrNull()?.id
                }
                // --present-camera=big: a Big camera slide after the title, in view; =custom: the slide in view's
                // camera in a box of its own, picked (the editor's audit, B5/B6).
                var cameraFirst: String? = null
                if (map["present-camera"] == "big") {
                    val big = com.kaiharimoto.mastertool.core.present.SlideLayouts.slide(com.kaiharimoto.mastertool.core.present.SlideLayouts.CAMERA_BIG, kotlin.random.Random(5))
                    p = PresentEdits.addSlide(p, big, 0)
                    cameraFirst = big.id
                }
                h.present.create(p)
                moduleFirst?.let { h.present.slideId = it }
                cameraFirst?.let { h.present.slideId = it }
                map["present-slide"]?.toIntOrNull()?.let { n -> p.slides.getOrNull(n)?.let { h.present.slideId = it.id } }
                h.neue.page = Page.PRESENT
                clock.run(80)
                studioEditor(h, map, clock)
                when (map["present-mode"]) {
                    "library" -> { h.present.close(); clock.run(60) }
                    "new" -> { h.present.creating = true; clock.run(60) }
                    "restyle" -> { h.present.restyling = true; clock.run(40) }
                    "brief" -> { h.present.briefing = true; clock.run(40) }
                    // A module's dialog open (1.1.x): --present-add=COMBO|PERFORMERS|ODDS|….
                    "add" -> { h.present.addingModule = map["present-add"]?.uppercase() ?: Modules.COMBO; clock.run(90) }
                    "style" -> { h.present.restyleBefore = h.present.open; clock.run(20) }
                    "play", "overview", "notes" -> {
                        h.present.present(h.present.slideIndex)
                        clock.run(90)
                        if (map["present-mode"] == "overview") { h.present.toggleOverview(); clock.run(90) }
                        if (map["present-mode"] == "notes") { h.present.toggleNotes(); clock.run(30) }
                    }
                    // The presenter's console in this window, the slides in a window of their own (1.1.x): the
                    // studio draws this window only. --present-console-next=true takes one click first.
                    "console" -> {
                        h.present.output.slidesWindow = true
                        h.present.present(h.present.slideIndex)
                        clock.run(60)
                        if (map["present-console-next"] == "true") { h.present.next(); clock.run(60) }
                        if (map["present-console-pen"] == "true") {
                            h.present.togglePen()
                            h.present.playing?.ink = listOf(listOf(300f to 300f, 600f to 420f, 900f to 330f))
                            clock.run(20)
                        }
                    }
                }
                // --present-export=pdf|png|thumb: a real export through the export overlay (1.1.x), the file
                // written to the out folder beside the shot.
                map["present-export"]?.let { kind ->
                    val shown = h.present.open?.slides?.indices?.filter { h.present.open?.slides?.get(it)?.hidden == false }.orEmpty()
                    val job = when (kind) {
                        "png" -> com.kaiharimoto.neue.present.ExportJob(com.kaiharimoto.neue.present.ExportJob.PNG, shown) { file, _, bytes -> File(out, "$name-$file").writeBytes(bytes); "Saved $file" }
                        "thumb" -> com.kaiharimoto.neue.present.ExportJob(com.kaiharimoto.neue.present.ExportJob.THUMBNAIL, listOf(h.present.slideIndex)) { file, _, bytes -> File(out, "$name-$file").writeBytes(bytes); "Saved $file" }
                        else -> com.kaiharimoto.neue.present.ExportJob(com.kaiharimoto.neue.present.ExportJob.PDF, shown) { file, _, bytes -> File(out, "$name-$file").writeBytes(bytes); "Saved $file" }
                    }
                    h.present.exporting = job
                    // Each slide waits for its art by the frame clock: turn it until the job is done.
                    var frames = 0
                    while (h.present.exporting != null && frames < 60 * 60 * 4) { clock.run(30); frames += 30 }
                    println("[neue-studio] present export $kind: ${if (h.present.exporting == null) "written" else "timed out"} after $frames frames")
                }
                // --present-view=N: slide N drawn as the picture Ai's present_view sends a model that sees (1.1.x).
                map["present-view"]?.toIntOrNull()?.let { n ->
                    val p = h.present.open
                    if (p != null) {
                        var image: androidx.compose.ui.graphics.ImageBitmap? = null
                        var answered = false
                        // Unconfined: the request is made at once, and the answer lands as the window draws it.
                        val asked = kotlinx.coroutines.CoroutineScope(kotlinx.coroutines.Dispatchers.Unconfined).launch {
                            image = h.present.output.picture(p, n)
                            answered = true
                        }
                        var frames = 0
                        while (!answered && frames < 60 * 40) { clock.run(30); frames += 30 }
                        asked.cancel()
                        val bytes = image?.let { com.kaiharimoto.neue.platform.encodePng(it) }
                        if (bytes != null) File(out, "$name-view.png").writeBytes(bytes)
                        println("[neue-studio] present view of slide $n: ${if (bytes != null) "${image?.width}×${image?.height}" else "none"} after $frames frames")
                    }
                }
                // --present-record=setup|countdown|bar|paused|takes|rendering|render: recording a take (1.1.13).
                studioRecord(h, map, clock, out, name)
                map["present-frames"]?.let { spec ->
                    val (n, k) = spec.split(",").map { it.toInt() }
                    if (h.present.playing == null) { h.present.present(h.present.slideIndex); clock.run(90) }
                    h.present.next()
                    val dir = File(out, "$name-frames").apply { mkdirs() }
                    repeat(n) { i ->
                        clock.run(k)
                        val still = clock.frame().encodeToData(EncodedImageFormat.PNG) ?: error("no encode")
                        File(dir, "%03d.png".format(i)).writeBytes(still.bytes)
                    }
                    println("[neue-studio] present: $n frames in ${dir.name}")
                }
                println("[neue-studio] present: ${p.slides.size} slides, ${p.deck?.groups?.size ?: 0} groups, style ${p.style}")
            }
            // --effects=pane|request|viewer (Phase D step 2, `EffectsStudio.kt`): the Effects app on a seeded library, Ai's
            // request card in the chat, or a card held large with Write its effect; --effects=goldfish|goldfish-result|
            // goldfish-target|goldfish-replay the goldfish tab (Phase D step 4, `GoldfishStudio.kt`).
            map["effects"]?.let { studioEffects(h, it, map, clock) }
            // --world=demo: a world seeded onto Ai World's page (1.0.97), a board of every kind; --world=fresh, an empty one.
            if (map["world"] == "demo" || map["world"] == "fresh") {
                studioWorld(h, map)
                h.neue.page = Page.WORLD
                clock.run(120)
                // --world-desk=fresh|several|working|launcher|notices|switcher, --world-avatar=icon|travel|caret|terminal|home,
                // --world-avatar-t=0.5: the desktop's scenes (DESKTOP.md §12.4, `DeskStudio.kt`).
                map["world-desk"]?.let { studioDesk(h, it, map, clock) }
                // --world-app=…: one app of the desktop in its window, maximised (agent C, `WorldAppsStudio.kt`).
                studioWorldApps(h, map, clock)
            }
            // --shootout=demo: Shootout's page with answers given (1.1.2, `ShootoutStudio.kt`): --shootout-target=alone|matchup,
            // --shootout-view=trial|results|setup, --shootout-answers=N.
            if (map["shootout"] == "demo") studioShootout(h, map, clock)
            // --seminar=recording|list|review: a seminar recorded, the list, the reader (2026-12), on any page.
            studioSeminar(h, map, clock)
            // --mapper=demo: Gameplay Mapper on our own scripts for a few of the deck's cards (Phase M, `MapperStudio.kt`):
            // --mapper-look=gallery|table|map, --mapper-tab=starters, --mapper-hands=N, --mapper-weights=negates:2,hand:1.
            if (map["mapper"] == "demo") studioMapper(h, map, clock)
            // --puzzles=demo|empty|save: the Mapper's Puzzles tab, or the Duel page's Save as puzzle (M4, `StudioPuzzles.kt`).
            map["puzzles"]?.let { studioPuzzles(h, it, clock) }
            // --ydkw=path: a web of decks opened, as Format's Open a .ydkw does (1.0.33);
            // --web-deck=N then puts its N-th deck on the builder, to show the bar's switcher.
            // --start=new|update[:N]: the setup offered on opening (1.0.69), as someone new sees it or someone
            // updating from before sync; :N opens it on its N-th step.
            map["start"]?.let { spec ->
                val fresh = spec.startsWith("new")
                h.decksKnown = !fresh
                h.neue.update { it.copy(start = StartPrefs(seen = if (fresh) "" else "1.0.60")) }
                h.neue.startSteps = if (fresh) StartStep.entries.toList()
                else listOf(StartStep.PLAY, StartStep.SYNC, StartStep.AI, StartStep.ART)
                StudioStart.at = spec.substringAfter(':', "0").toIntOrNull() ?: 0
                clock.run(20)
            }
            // --sync=<folder>: this run as a device syncing with a folder (1.0.68) — what it sent and took, and
            // the decks it holds after; --device=Name names it. Two runs with different --data and XDG_DATA_HOME
            // are two devices meeting in one folder.
            map["sync"]?.let { folder ->
                h.webs.load()
                h.prep.load()
                clock.run(30)
                h.neue.update { it.copy(sync = it.sync.copy(service = SyncPrefs.FOLDER, folder = folder, deviceName = map["device"] ?: "Studio")) }
                h.sync.syncNow()
                clock.run(10)
                var waited = 0
                while ((h.sync.running || h.sync.last == null && h.sync.problem == null) && waited < 600) { clock.run(5); waited++ }
                val decks = kotlinx.coroutines.runBlocking { h.deps.deckRepository.all() }
                println("[neue-studio] sync: ${h.sync.problem ?: h.sync.last?.let { com.kaiharimoto.neue.sync.describe(it) }}")
                println("[neue-studio] sync: ${decks.size} decks here: ${decks.joinToString { it.entry.name }}")
                println("[neue-studio] sync: theme ${h.neue.prefs.theme}, ${h.webs.library.webs.size} webs, ai files ${java.io.File(com.kaiharimoto.neue.platform.Platform.dataDir, "ai").walkTopDown().count { it.isFile }}")
            }
            // --book=pdf|slides|json|all: the sample reader's guide (a Labrynth list as a book) written to shots/ (1.0.67);
            // --book-sample=textbook: the sample with the textbook's chapters (docs/guide/TEXTBOOK.md).
            map["book"]?.let { which ->
                val book = if (map["book-sample"] == "textbook") BookSample.textbook else BookSample.labrynth
                val dir = java.io.File(map["out"] ?: "shots").also { it.mkdirs() }
                if (which == "pdf" || which == "all") {
                    val bytes = kotlinx.coroutines.runBlocking { AiDocs.bookBytes(h, book) }
                    java.io.File(dir, "book.pdf").writeBytes(bytes)
                    println("[neue-studio] book: ${bytes.size / 1024} KiB to ${dir}/book.pdf")
                }
                if (which == "slides" || which == "all") {
                    val bytes = kotlinx.coroutines.runBlocking { AiDocs.bookBytes(h, book, slides = true) }
                    java.io.File(dir, "book-slides.pdf").writeBytes(bytes)
                    println("[neue-studio] book: ${bytes.size / 1024} KiB to ${dir}/book-slides.pdf")
                }
                if (which == "json" || which == "all") {
                    java.io.File(dir, "book.json").writeText(GuideBook.write(book))
                    println("[neue-studio] book: json to ${dir}/book.json")
                }
            }
            // --site=dir: the sample guide as the site's publish writes it — the page with its head, and the outside mark's
            // files beside it (NEUE-UI §17) — to a folder, as if the folder were the repository.
            map["site"]?.let { path ->
                val dir = java.io.File(path).also { it.mkdirs() }
                val book = com.kaiharimoto.mastertool.core.site.SitePublish.bookFor(BookSample.labrynth)
                val head = com.kaiharimoto.mastertool.core.site.SiteHead
                val page = head.into(
                    kotlinx.coroutines.runBlocking { AiDocs.bookHtml(h, book, notes = com.kaiharimoto.mastertool.core.site.SitePublish.NOTES) },
                    book.title, head.description(book.title, "Labrynth"), "https://labrynth.info",
                )
                java.io.File(dir, com.kaiharimoto.mastertool.core.site.SitePublish.PAGE).writeText(page)
                head.ASSETS.forEach { name ->
                    java.io.File(dir, name).writeBytes(kotlinx.coroutines.runBlocking { com.kaiharimoto.neue.site.siteFile(name) })
                }
                val tags = Regex("<(?:link|meta) [^>]*(?:icon|og:|twitter:)[^>]*>").findAll(page).count()
                println("[neue-studio] site: index.html (${page.length / 1024} KiB, $tags head tags) and ${head.ASSETS.size} files to $dir: ${head.ASSETS.joinToString()}")
            }
            map["ydkw"]?.let { path ->
                h.webs.open(java.io.File(path).readText()) { made -> println("[neue-studio] opened web ${made?.name}: ${made?.entries?.size} decks") }
                clock.run(40)
                map["web-deck"]?.toIntOrNull()?.let { n ->
                    h.webs.selected?.deckIds?.getOrNull(n)?.let { id ->
                        h.openDeck(id)
                        h.neue.page = when (map["page"]) { "format" -> Page.FORMAT; else -> Page.BUILDER }
                        clock.run(60)
                    }
                }
                // --siding=N: the web's N-th deck in the siding editor (1.0.35); --against=M on its M-th deck,
                // or --against=m:ID on a matchup made by name (1.0.49).
                // --matchups=true: the web's Matchups table instead.
                // --siding-view=art|list: how Siding and its guide show a plan (1.0.49).
                map["siding-view"]?.let { v -> h.neue.update { it.copy(sidingView = v) } }
                // --siding-extra=true: the Extra Deck shown to side out from (1.0.51).
                map["siding-extra"]?.let { v -> h.neue.update { it.copy(sidingExtra = v == "true") } }
                // --opponent=NAME: Siding opens New opponent with NAME typed, its suggestions under it (1.0.49).
                map["opponent"]?.let { h.webs.newOpponent = it }
                map["siding"]?.toIntOrNull()?.let { n ->
                    val ids = h.webs.selected?.deckIds.orEmpty()
                    ids.getOrNull(n)?.let { id -> h.webs.side(id, map["against"]?.let { a -> a.toIntOrNull()?.let(ids::getOrNull) ?: a }) }
                    h.neue.page = Page.SIDING
                    clock.run(60)
                }
                // --guide=path: the siding guide of the deck --siding names, written to path as a PDF (1.0.36).
                map["guide"]?.let { path ->
                    val web = h.webs.selected
                    val id = h.webs.sidingDeckId
                    if (web != null && id != null) {
                        val decks = h.webs.decks(web)
                        decks.firstOrNull { it.entry.id == id }?.let { me ->
                            val bytes = GuideExport.build(h.webs, web, decks, me, h.builder, h.neue, h.art, h.customArt)
                            java.io.File(path).writeBytes(bytes)
                            println("[neue-studio] guide: ${bytes.size / 1024} KiB to $path")
                        }
                    }
                }
                if (map["matchups"] == "true") {
                    h.webs.showMatchups = true
                    h.neue.page = Page.FORMAT
                    clock.run(60)
                }
            }
            // --prep-demo=true (with --ydkw): an event on the opened web's field, a fortnight out, with a
            // practice log and two drills, for pictures of the Prep page (1.0.50); --prep-tab=PLAN|PRACTICE|DRILLS|DECKLIST|DAY.
            if (map["prep-demo"] == "true") {
                val web = h.webs.selected
                val mine = web?.entries?.firstOrNull { it.mine }?.deckId
                val foes = web?.entries?.filter { it.deckId != mine }.orEmpty()
                val today = IsoDate.epochDay(h.prep.today()) ?: 0L
                val event = PrepEvent(
                    "ev-demo", "Regional Qualifier", IsoDate.of(today + 12), tier = 2, attendance = 96,
                    webId = web?.id, deckId = mine, decklist = PrepEvent.DECKLIST_PAPER,
                    deadline = IsoDate.of(today + 10), checkIn = "Saturday 9:00, closes 9:45",
                    checked = listOf("id", "dice"),
                    otherShare = 10, otherWin = 45,
                )
                var doc = h.prep.doc.put(event).copy(active = event.id, profile = PrepProfile(prepPlayer(map), "0412345678", "USA"))
                // A week of practice: the mirror close, the loose matchup worse going second.
                val results = listOf("W", "L", "W", "W", "L", "W", "L", "L", "W", "D", "W", "L")
                val names = foes.map { f -> f.deckId to (h.webs.decks(web!!).firstOrNull { it.entry.id == f.deckId }?.entry?.name ?: "Opponent") } +
                    listOf(prepLoose(map).let { it to it })
                results.forEachIndexed { n, r ->
                    val (key, name) = names[n % names.size]
                    doc = doc.record(
                        TestGame(
                            "g$n", 1_000L * n, mine, key, name,
                            if (n % 2 == 0) TestGame.FIRST else TestGame.SECOND,
                            game = 1 + n % 3, result = r, minutes = if (key == names.last().first) 19 else 12,
                            reason = if (r == "L") TestGame.REASON_INTERRUPTED else null,
                        ),
                    )
                }
                doc = doc.record(TestGame("r1", 99_000, mine, names.first().first, names.first().second, "", result = "W", note = "2–1", eventId = event.id, round = 1))
                // Two more rounds, so the Day tab scores what the odds said before each (F.2).
                names.getOrNull(1)?.let { (k, n) -> doc = doc.record(TestGame("r2", 99_500, mine, k, n, "", result = "L", note = "1–2", eventId = event.id, round = 2)) }
                names.last().let { (k, n) -> doc = doc.record(TestGame("r3", 99_800, mine, k, n, "", result = "W", note = "2–0", eventId = event.id, round = 3)) }
                doc = doc.copy(drills = mapOf("m1:FIRST" to DrillStat(3, 2, 1, 2)))
                // --side-choose=demo (G2.2): games against each deck of the field with their opening hands, the Side Deck's cards
                // winning more often when opened, so "Choose for the field…" has evidence to choose from.
                if (map["side-choose"] == "demo" && mine != null) {
                    val stored = h.webs.stored(mine)
                    val side = stored?.entry?.deck?.side.orEmpty().map { it.value }.distinct()
                    val main = stored?.entry?.deck?.main.orEmpty().map { it.value }.distinct()
                    names.dropLast(1).forEachIndexed { o, (key, name) ->
                        // Against each: one Side Deck card in the first eight hands, nearly always won; one Main Deck card in the
                        // middle eight, mostly lost without it.
                        val good = side.getOrNull(o % side.size.coerceAtLeast(1))
                        val weak = main.getOrNull((o * 5) % main.size.coerceAtLeast(1))
                        val filler = main.filter { it != weak }
                        repeat(16) { k ->
                            val hand = filler.drop((k * 2) % filler.size.coerceAtLeast(1)).take(4) + listOfNotNull(good.takeIf { k < 8 }, weak.takeIf { k in 4..11 })
                            val win = when {
                                k < 8 -> k != 3
                                k < 12 -> false
                                else -> k % 2 == 0
                            }
                            doc = doc.record(
                                TestGame(
                                    "s$o-$k", 50_000L + o * 100 + k, mine, key, name, if (k % 3 == 0) TestGame.SECOND else TestGame.FIRST,
                                    game = 2, result = if (win) "W" else "L", opening = hand, source = TestGame.SOURCE_PERSON,
                                ),
                            )
                        }
                    }
                    h.webs.sidingDeckId = mine
                    h.webs.chooseSide = true
                }
                h.prep.commit(doc)
                map["prep-tab"]?.let { t -> h.prep.tab = PrepTab.valueOf(t.uppercase()) }
                h.neue.page = if (map["side-choose"] == "demo") Page.SIDING else Page.PREP
                clock.run(60)
                // --duel-review=drills: the kept replay's review, under the id it was kept by (F.3), and the Drills tab on it.
                studioDrills?.let { judged ->
                    val id = h.duel.replays.firstOrNull { it.name == "Studio duel" }?.id
                    if (id != null) h.reviews.put(ReviewBook(id, decisions = judged))
                    println("[neue-studio] mistake drills under ${id ?: "no kept replay"}")
                    h.prep.drillMistakes = true
                    clock.run(60)
                }
            }
            // --ledger-demo=true (with --ydkw and --prep-demo, Phase G, G.8): three versions of your deck, the games spread over
            // them with opening hands and bricks, some against Ai, and two against an earlier list of a deck of the web.
            if (map["ledger-demo"] == "true") {
                val web = h.webs.selected
                val decks = web?.let { h.webs.decks(it) }.orEmpty()
                val mine = decks.firstOrNull { d -> web?.entries?.firstOrNull { it.mine }?.deckId == d.entry.id }
                val foe = decks.firstOrNull { it.entry.id != mine?.entry?.id }
                if (mine != null && foe != null) {
                    val byId = h.builder.index::byId
                    val day = 86_400_000L
                    val now = System.currentTimeMillis()
                    val main = mine.entry.deck.main
                    val other = foe.entry.deck.main.distinct().filter { it !in main }
                    fun variant(k: Int) = mine.entry.deck.copy(main = main.dropLast(k) + other.take(k))
                    val decksAt = listOf(variant(3), variant(1), mine.entry.deck)
                    decksAt.forEachIndexed { i, d -> h.versions.record(mine.entry.id, d, mine.entry.name, now - (20 - i * 9) * day, byId) }
                    val prints = decksAt.map { DeckVersions.print(it, byId) }
                    var doc = h.prep.doc
                    val practice = doc.games.filter { it.round == null }
                    doc = doc.copy(games = doc.games.map { g ->
                        val i = practice.indexOf(g)
                        if (i < 0) g else g.copy(
                            deckPrint = prints[minOf(2, i / 4)],
                            opening = main.drop((i * 7) % (main.size - 5)).take(5).map { it.value },
                            reason = if (g.result == TestGame.LOSS && i % 3 == 0) TestGame.REASON_BRICK else g.reason,
                        )
                    })
                    // Against Ai at the Duel page, beside the people's games.
                    listOf("W", "W", "L", "W", "L", "W").forEachIndexed { k, r ->
                        doc = doc.record(TestGame("ai$k", 200_000L + k, mine.entry.id, foe.entry.id, foe.entry.name, if (k % 2 == 0) TestGame.FIRST else TestGame.SECOND, result = r, deckPrint = prints[2], source = TestGame.SOURCE_AI))
                    }
                    // An earlier list of the same deck, from a web since re-imported.
                    val foeCards = (foe.entry.deck.main + foe.entry.deck.extra).distinct().map { it.value }
                    listOf("L", "W").forEachIndexed { k, r ->
                        doc = doc.record(TestGame("old$k", 150_000L + k, mine.entry.id, "web-old-$k", foe.entry.name + " (old list)", TestGame.FIRST, result = r, deckPrint = prints[1], source = TestGame.SOURCE_PERSON, opponentCards = foeCards.drop(1)))
                    }
                    h.prep.commit(doc)
                    if (map["versions"] == "true") h.neue.versionsOf = mine.entry.id to mine.entry.name
                }
                clock.run(120)
            }
            // --field-demo=true (with --ydkw): the web's own decks kept as the field last read, four lists each, so the
            // inspector's field line and Format's interaction block have something to read (Phase G, G.5).
            if (map["field-demo"] == "true") {
                val web = h.webs.selected
                val decks = web?.let { h.webs.decks(it) }.orEmpty()
                val places = listOf("Winner", "Top 4", "Top 8", "Top 16")
                val lists = decks.flatMapIndexed { d, stored ->
                    places.mapIndexed { p, place ->
                        com.kaiharimoto.mastertool.core.ai.meta.StoredList(
                            1000 + d * 10 + p, stored.entry.name, "Demo Regional ${p + 1}", place, 96,
                            main = stored.entry.deck.main.map { it.value }.let { m -> if (p == 3 && m.size > 40) m.dropLast(1) else m },
                            extra = stored.entry.deck.extra.map { it.value }, side = stored.entry.deck.side.map { it.value },
                            daysAgo = 3 + p * 6,
                        )
                    }
                }
                h.field.keep(com.kaiharimoto.mastertool.core.ai.meta.FieldSnapshot(System.currentTimeMillis(), "TCG", 2, 45, null, lists))
                clock.run(120)
            }
            // --event=true (with --ydkw, and --prep-demo for games): Format's web as the event (Phase G, G.5).
            if (map["event"] == "true") {
                h.webs.showEvent = true
                h.neue.page = Page.FORMAT
                clock.run(120)
            }
            // --check: Settings → Offline → Check for updates, asked for real, and its answer.
            if (map["check"] == "true") {
                h.builder.checkCardPool()
                var waited = 0
                do {
                    clock.run(10)
                    waited += 10
                } while ((h.builder.checkingPool || h.builder.poolCheck == null) && waited < 3000)
                println("[neue-studio] check: ${h.builder.poolCheck}")
            }
            // --update=downloading|saving: Update now, pressed for real, and the picture taken
            // while it is at that step — the bars in the title bar and in Settings.
            map["update"]?.let { step ->
                h.builder.refreshCardPool(force = true)
                var waited = 0
                while (waited < 6000) {
                    clock.run(1)
                    waited++
                    val at = h.builder.poolProgress
                    if (step == "saving" && at is PoolProgress.Saving && at.done > 0) break
                    if (step != "saving" && at is PoolProgress.Downloading && at.bytes > 4_000_000) break
                }
                println("[neue-studio] update: ${h.builder.poolProgress} after $waited frames")
            }
            if (map["side"] == "true") h.neue.update { it.copy(poolToSide = true) }
            if (map["extra"] == "false") h.neue.update { it.copy(extraVisible = false) }
            if (map["sideshown"] == "false") h.neue.update { it.copy(sideVisible = false) }
            map["zoom"]?.toFloatOrNull()?.let { z -> h.neue.update { it.copy(deckZoom = z) } }
            map["gap"]?.toFloatOrNull()?.let { g -> h.neue.update { it.copy(groupGap = g) } }
            map["group-palette"]?.let { id -> h.neue.update { it.copy(groupPalette = id) } }
            // --arrange=as_is|fitted|separate: how the groups stand when they are out (1.0.37).
            map["arrange"]?.let { a -> h.neue.update { it.copy(groupArrangement = a.uppercase()) } }
            // --art=auto: the first main-deck card printed with more than one artwork, selected,
            // with its second artwork chosen — the inspector shows "Art 2 of n" and the deck the picture.
            if (map["art"] == "auto") {
                val ids = h.builder.deck[DeckSection.MAIN]
                val at = ids.indexOfFirst { id -> (h.builder.index.byId(id)?.let { CardArt.arts(it).size } ?: 0) > 1 }
                val card = ids.getOrNull(at)?.let(h.builder.index::byId)
                if (card != null) {
                    val next = CardArt.step(card, null, 1)
                    h.neue.update { it.copy(arts = it.arts + (card.id.value to next.value)) }
                    h.neue.selection = Selection.InDeck(card, DeckSection.MAIN, at)
                }
                println("[neue-studio] art: ${card?.name} at main $at, ${card?.let { com.kaiharimoto.mastertool.core.model.CardArt.arts(it) }}")
            } else map["art"]?.toIntOrNull()?.let { passcode ->
                // --art=46986414: that card, searched for in the pool and selected, on its second artwork.
                val card = h.builder.index.byId(CardId(passcode))
                if (card != null) {
                    val next = CardArt.step(card, null, 1)
                    h.neue.update { it.copy(arts = it.arts + (card.id.value to next.value)) }
                    h.builder.onQueryChange(card.name)
                    h.neue.selection = Selection.InPool(card, 0)
                }
                println("[neue-studio] art: ${card?.name}, ${card?.let { com.kaiharimoto.mastertool.core.model.CardArt.arts(it) }}")
            }
            map["query"]?.let { h.builder.onQueryChange(it) }
            map["lens"]?.let { wanted -> Lens.entries.firstOrNull { it.name.equals(wanted, true) }?.let(h.builder::useLens) }
            map["select"]?.let { spec ->
                val (sectionName, index) = spec.split(":").let { it[0] to it[1].toInt() }
                val section = DeckSection.entries.first { it.name.equals(sectionName, true) }
                val id = h.builder.deck[section].getOrNull(index)
                val card = id?.let(h.builder.index::byId)
                if (card != null) h.neue.selection = Selection.InDeck(card, section, index)
            }
            // --like=main:3 (Phase G, G.7): that copy selected and the cards like it in the pool; --like=group:<name> a group's.
            map["like"]?.let { spec ->
                val (kind, rest) = spec.split(":", limit = 2).let { it[0] to it.getOrElse(1) { "0" } }
                val deck = h.builder.deck
                if (kind == "group") {
                    val g = h.builder.groups.groups.firstOrNull { it.name.equals(rest, true) } ?: h.builder.groups.groups.firstOrNull()
                    val members = (deck.main + deck.extra + deck.side).filter { g != null && h.builder.groups.groupOf(it) == g.id }.mapNotNull(h.builder.index::byId).distinctBy { it.id }
                    if (g != null) h.neue.showLike(h.builder, members, "Like ${g.name}")
                } else {
                    val section = DeckSection.entries.first { it.name.equals(kind, true) }
                    val index = rest.toInt()
                    val card = deck[section].getOrNull(index)?.let(h.builder.index::byId)
                    if (card != null) {
                        h.neue.selection = Selection.InDeck(card, section, index)
                        h.neue.showLike(h.builder, listOf(card), "Like ${card.name}", freed = card)
                    }
                }
            }
            // --inspect=72270339: that card, searched for in the pool and selected, so the inspector reads it (1.0.88).
            map["inspect"]?.toIntOrNull()?.let { passcode ->
                val card = h.builder.index.byId(CardId(passcode))
                if (card != null) {
                    h.builder.onQueryChange(card.name)
                    h.neue.selection = Selection.InPool(card, 0)
                    // --inspect-view: opened large too, as a phone reads it (a phone has no inspector).
                    if (map["inspect-view"] == "true") h.neue.viewing = com.kaiharimoto.neue.Viewing(card, null, 0)
                }
                println("[neue-studio] inspect: ${card?.name} (${card?.description?.length} characters)")
            }
            // Zen is set by hand here: idleness is measured in wall-clock time, and a
            // studio run is minutes of it for seconds of frames.
            h.zenAuto = false
            if (map["immersive"] == "true") h.neue.immersive = true
            if (map["pinned"] == "true") h.neue.update { it.copy(railPinned = true) }
            map["reveal"]?.let { spec ->
                val parts = spec.split(",")
                h.neue.revealed = Revealed(left = "left" in parts, top = "top" in parts, bottom = "bottom" in parts)
            }
            if (map["palette"] == "true") h.neue.paletteOpen = true
            // --confirm-delete=true: the question before a deck is deleted, a dialog of words and two actions.
            if (map["confirm-delete"] == "true") h.neue.confirmDelete = "studio" to h.builder.deckName
            // --updatedialog: the update dialog on a made-up release, as a phone must be able to reach its Install.
            if (map["updatedialog"] == "true") h.updates.offer(h.updates.sample())
            // --phonemenu: the phone's overflow menu, open.
            if (map["phonemenu"] == "true") h.neue.menu = MenuSpec(androidx.compose.ui.geometry.Offset(width.toFloat(), 48f), h.phoneMenu(androidx.compose.ui.geometry.Offset(width.toFloat(), 48f)))
            // --showcase=N (and --showart): main deck card N full screen, the whole card or its art.
            map["showcase"]?.toIntOrNull()?.let { i ->
                h.builder.deck[DeckSection.MAIN].getOrNull(i)?.let(h.builder.index::byId)?.let { h.neue.showcase = it }
            }
            // --view=N: main deck card N opened large.
            map["view"]?.toIntOrNull()?.let { i ->
                val id = h.builder.deck[DeckSection.MAIN].getOrNull(i)
                h.builder.index.byId(id ?: return@let)?.let { card -> h.neue.viewing = com.kaiharimoto.neue.Viewing(card, DeckSection.MAIN, i) }
            }
            // --crop=N (and --crop-picture=path): your own art for main deck card N, the picture laid in (1.0.34).
            map["crop"]?.toIntOrNull()?.let { i ->
                val id = h.builder.deck[DeckSection.MAIN].getOrNull(i)
                val picture = map["crop-picture"]?.let { java.io.File(it) }?.takeIf { it.isFile }?.let { PickedFile(it.name, it.readBytes()) }
                h.builder.index.byId(id ?: return@let)?.let { card -> h.neue.cropping = ArtCropping(card, picture) }
            }
            // --group-palettes=true: the Groups panel's palettes opened out (with --groups).
            if (map["group-palettes"] == "true") h.neue.groupPalettesOpen = true
            // --history: a few edits, then the history menu open, to see it list them.
            if (map["history"] == "true") {
                val deck = h.builder.deck
                deck.main.firstOrNull()?.let(h.builder.index::byId)?.let { c -> h.builder.addCard(c, DeckSection.MAIN) }
                deck.side.firstOrNull()?.let(h.builder.index::byId)?.let { c -> h.builder.removeAt(c, DeckSection.SIDE, 0) }
                clock.run(10)
                h.neue.menu = MenuSpec(androidx.compose.ui.geometry.Offset(width * 0.5f, 48f), com.kaiharimoto.neue.builder.historyMenu(h.builder))
            }
            // --groups: the Groups button pressed — the Roles lens, the deck in pieces, the panel.
            if (map["groups"] == "true") h.setGroups(true)
            if (map["groups"] == "false") h.setGroups(false)
            if (map["help"] == "true") h.neue.helpOpen = true
            // Ai's panel (1.0.43): --ai=panel (a sample conversation), empty, wizard (--ai-step=KEY:anthropic), setup (the first setup, the same steps), tune or review.
            studioAiOf(h, map, clock)
            // Ai's face (1.0.52): --ai-face=wink (any of the twenty), --ai-working="Searching cards" for a turn at work.
            map["ai-working"]?.let { h.ai.pretendWorking(it) }
            map["ai-face"]?.let { id ->
                Expression.byId(id)?.let { h.ai.express(it, 8) }
            }
            if (map["ai"] != null || map["ai-face"] != null) {
                h.lastInput = System.nanoTime()
                h.ai.tickFace()
            }
            // --list=N: a list of the first N main-deck cards, shown in the pool (1.0.19).
            map["list"]?.toIntOrNull()?.let { n ->
                val id = h.neue.newList()
                val ids = h.builder.deck[DeckSection.MAIN].distinct().take(n).map { it.value }
                h.neue.update { p -> p.copy(cardLists = p.cardLists.map { if (it.id == id) it.copy(ids = ids) else it }) }
                h.neue.showList(id)
                println("[neue-studio] list $id with ${ids.size} cards")
            }
            // --filters=true: the pool's filter panel open; --effect=SEARCH,NEGATE picks effect kinds.
            if (map["filters"] == "true") h.neue.update { it.copy(filtersOpen = true) }
            map["effect"]?.let { spec ->
                val kinds = spec.split(",").mapNotNull { k -> EffectKind.entries.firstOrNull { it.name.equals(k.trim(), true) } }.toSet()
                h.builder.onFilterChange(h.builder.filter.copy(effects = kinds))
            }
            if (map["nopool"] == "true") h.neue.update { it.copy(poolVisible = false) }
            if (map["noinspector"] == "true") h.neue.update { it.copy(inspectorVisible = false) }
            // --studio=deck|list: the search pop-out, adding to the deck or to the list made by --list.
            map["studio"]?.let { mode -> h.neue.studio = com.kaiharimoto.neue.Studio(if (mode == "list") h.neue.prefs.poolList else null) }
            map["drawer"]?.let { h.neue.drawer = Drawer.ISSUES }
            // --genesys=true / --legal-as-of=2025-05-01: what the builder checks against (1.1.1).
            if (map["genesys"] == "true") h.neue.update { it.copy(genesys = true) }
            map["legal-as-of"]?.let { day -> h.neue.update { it.copy(legalAsOf = day) } }
            // The studio draws without the app's effects, so the rules the effect would set are set here.
            if (map["genesys"] != null || map["legal-as-of"] != null) {
                h.builder.rules = kotlinx.coroutines.runBlocking { h.legalityRules(h.neue.prefs, h.builder.format) }
                // The overflow's rows read the rules: made again now they are set.
                if (map["phonemenu"] == "true") h.neue.menu = MenuSpec(androidx.compose.ui.geometry.Offset(width.toFloat(), 48f), h.phoneMenu(androidx.compose.ui.geometry.Offset(width.toFloat(), 48f)))
            }
            // --playmenu=true: the phone's "Play:" row opened, TCG, OCG or Genesys (1.1.8).
            if (map["playmenu"] == "true") h.neue.menu = MenuSpec(androidx.compose.ui.geometry.Offset(width.toFloat(), 48f), h.playMenu())
            if (map["goal"] == "true") h.builder.newGoal()
            // --questions=demo (Phase G, G.3): two questions on the deck's groups, drawn over the groups and in the inspector.
            if (map["questions"] == "demo") {
                val b = h.builder
                val gs = b.groups.ordered()
                if (gs.isNotEmpty()) {
                    b.newGoal(); b.setGoalName("Opens"); b.setGoalAsk(gs[0].id, com.kaiharimoto.mastertool.core.hand.Ask.AT_LEAST_1); b.saveGoal()
                    b.newGoal(); b.setGoalName("No brick")
                    b.setGoalCondition(gs.take(2).joinToString(" | ") { "\"${it.name}\">=1" } + " & Ungrouped<=2"); b.saveGoal()
                }
                if (map["questions-edit"] == "true") b.openGoal()
            }
            clock.run((map["frames"] ?: "90").toInt())
            // --takeover=<seconds>[,<seconds>…]: Chessy's takeover held still at each moment over the app (no sound); every
            // moment but the last is written as <name>-t<seconds>.png, the last as the run's own picture.
            map["takeover"]?.split(",")?.mapNotNull { it.trim().toFloatOrNull() }?.takeIf { it.isNotEmpty() }?.let { moments ->
                h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
                for ((k, at) in moments.withIndex()) {
                    h.ai.takeovers.freeze(at)
                    clock.run((map["takeover-frames"] ?: "24").toInt())
                    if (k < moments.size - 1) clock.frame().encodeToData(EncodedImageFormat.PNG)?.let { File(out, "$name-t$at.png").writeBytes(it.bytes) }
                }
            }
            // --chessy-amie=pet|tickle|bell|ear|hug|sulk|toys|yarn|mouse|feather|catnip|finger (with --persona=chessy): her petting mode open, that hand
            // (or those toys) played through it.
            // --chessy-gifts=heart,photo,note:visits,card:… (with --chessy-amie): her gifts already given, for the drawer's picture
            map["chessy-gifts"]?.let { ids -> h.neue.update { it.copy(ai = it.ai.copy(chessyGifts = ids.split(",").filter { s -> s.isNotBlank() }.associateWith { 1 })) } }
            // gift (the box glitching in), gift-open:<id> (that gift out), drawer (the chest's drawer) show her gifts.
            map["chessy-amie"]?.let { demo ->
                h.ai.amieDemo = demo
                h.ai.openAmie()
                clock.run((map["amie-frames"] ?: "50").toInt())
            }
            // --chessy-crew="edit_deck:Editing+the+deck>Added+3+Ash+Blossom;search_cards:Searching+cards" (with --persona=chessy; + is a space):
            // her copies sent out as those tools ran, each saying its line (or, after >, what came of it), held there for the picture.
            map["chessy-crew"]?.let { spec ->
                for (job in spec.split(";").filter { it.isNotBlank() }) {
                    val tool = job.substringBefore(":")
                    val line = job.substringAfter(":").substringBefore(">").replace("+", " ")
                    val id = h.ai.crew.act(tool, null, line)
                    if (id == null) println("[neue-studio] chessy crew: no spot on screen for $tool")
                    job.substringAfter(">", "").replace("+", " ").takeIf { it.isNotBlank() }?.let { said ->
                        h.ai.crew.copies.firstOrNull { it.id == id }?.let { it.say = said; it.mood = Expression.DONE }
                    }
                    clock.run(20)
                }
                clock.run(40)
            }
            map["zen"]?.let { phase ->
                h.neue.immersive = true
                clock.run(30)
                h.neue.zen = if (phase == "quiet") ZenPhase.QUIET else ZenPhase.DEEP
                // The fades take under three seconds; then the float runs for as long as asked.
                clock.run(((map["zen-seconds"] ?: "4").toFloat() * 60).toInt())
                // --zen-groups=true|false: the corner's Groups toggle, pressed, and time for the pieces to open.
                map["zen-groups"]?.let { on ->
                    h.zen.groups = on == "true"
                    map["zen-gap"]?.toFloatOrNull()?.let { h.zen.gapScale = it }
                    clock.run(90)
                    println("[neue-studio] zen groups ${h.zen.groups}, amount ${h.zen.groupsAmount}")
                }
                // --zen-moves=0:12,6;1:1150,15: carry main-deck card N by dx,dy (window pixels, at
                // rest scale) and let it go, as a hand would; where it settled is logged.
                map["zen-moves"]?.let { spec ->
                    spec.split(";").filter { it.isNotBlank() }.forEach { step ->
                        val (n, d) = step.split(":")
                        val (dx, dy) = d.split(",").map { it.toFloat() }
                        val key = ZenArrangement.key(0, n.toInt())
                        h.zen.move(key, dx, dy)
                        val result = h.zen.arrangement.drop(key, h.zen.homes)
                        h.zen.arranged++
                        println("[neue-studio] zen card $n moved ($dx, $dy): $result, now at ${h.zen.arrangement.offsetOf(key)}")
                    }
                    clock.run(4)
                }
                // --zen-drags=drag@0.1,0.1>0.5,0.4;shift-click@0.3,0.3;dbl@0.4,0.3: real pointer
                // gestures in deep zen, through the app's own handlers — a box over the table, a
                // card carried, Shift, a double-click. What was picked out, and where the carried
                // cards settled, is logged; a still mid-gesture and one after.
                map["zen-drags"]?.let { spec ->
                    var t = System.nanoTime() / 1_000_000
                    suspend fun step(frames: Int) { clock.run(frames); t += frames * 16L }
                    val primary = androidx.compose.ui.input.pointer.PointerButtons(isPrimaryPressed = true)
                    val none = androidx.compose.ui.input.pointer.PointerButtons()
                    spec.split(";").filter { it.isNotBlank() }.forEachIndexed { i, gesture ->
                        val (kind, where) = gesture.split("@")
                        // A point is a fraction of the window, or `k12` — the middle of the card keyed 12
                        // where it is drawn now — with an optional `+dx,dy` in fractions after it.
                        fun point(p: String): Offset {
                            if (!p.startsWith("k")) return p.split(",").map { it.toFloat() }.let { Offset(it[0] * width, it[1] * height) }
                            val key = p.drop(1).substringBefore("+").toInt()
                            val r = ZenPick.rectOf(key, h.zen.homes, h.zen.arrangement, h.zen.stage, h.zen.pivot.x, h.zen.pivot.y)
                                ?: error("no card keyed $key")
                            val by = p.substringAfter("+", "").takeIf { it.isNotBlank() }?.split(",")?.map { it.toFloat() }
                            return Offset((r[0] + r[2]) / 2f + (by?.get(0) ?: 0f) * width, (r[1] + r[3]) / 2f + (by?.get(1) ?: 0f) * height)
                        }
                        val points = where.split(">").map(::point)
                        val mods = androidx.compose.ui.input.pointer.PointerKeyboardModifiers(isShiftPressed = kind.startsWith("shift"))
                        val from = points.first()
                        val to = points.last()
                        scene.sendPointerEvent(PointerEventType.Move, from, timeMillis = t, keyboardModifiers = mods)
                        step(2)
                        val presses = if (kind == "dbl") 2 else 1
                        repeat(presses) {
                            scene.sendPointerEvent(PointerEventType.Press, from, timeMillis = t, buttons = primary, keyboardModifiers = mods, button = androidx.compose.ui.input.pointer.PointerButton.Primary)
                            step(1)
                            if (kind.endsWith("drag")) {
                                for (k in 1..16) {
                                    val at = from + (to - from) * (k / 16f)
                                    scene.sendPointerEvent(PointerEventType.Move, at, timeMillis = t, buttons = primary, keyboardModifiers = mods)
                                    step(1)
                                    if (k == 12) {
                                        val mid = clock.frame().encodeToData(EncodedImageFormat.PNG)
                                        if (mid != null) File(out, "$name-zen$i-mid.png").writeBytes(mid.bytes)
                                        println("[neue-studio] zen $i $kind mid: picked ${h.zen.selection.sorted()}, carrying ${h.zen.carrying.sorted()}, box ${h.zen.marquee}")
                                    }
                                }
                            }
                            scene.sendPointerEvent(PointerEventType.Release, to, timeMillis = t, buttons = none, keyboardModifiers = mods, button = androidx.compose.ui.input.pointer.PointerButton.Primary)
                            step(2)
                        }
                        step(20)
                        val moved = h.zen.homes.keys.filter { h.zen.arrangement.isMoved(it) }.sorted()
                        println("[neue-studio] zen $i $kind: picked ${h.zen.selection.sorted()}; moved $moved; " +
                            moved.joinToString { "$it@${h.zen.arrangement.offsetOf(it)}/g${h.zen.arrangement.membershipOf(it, h.zen.homes.getValue(it).membership).group}" })
                        val still = clock.frame().encodeToData(EncodedImageFormat.PNG)
                        if (still != null) File(out, "$name-zen$i.png").writeBytes(still.bytes)
                    }
                }
                // --zen-frames=N,K: N stills, K frames apart, for a GIF of the float.
                map["zen-frames"]?.let { spec ->
                    val (n, k) = spec.split(",").map { it.toInt() }
                    val dir = File(out, "$name-frames").apply { mkdirs() }
                    repeat(n) { i ->
                        clock.run(k)
                        val still = clock.frame().encodeToData(EncodedImageFormat.PNG) ?: error("no encode")
                        File(dir, "%03d.png".format(i)).writeBytes(still.bytes)
                    }
                    println("[neue-studio] $n frames in ${dir.name}")
                }
            }
            map["hover"]?.let { spec ->
                val (x, y) = spec.split(",").map { it.toFloat() }
                scene.sendPointerEvent(PointerEventType.Move, Offset(x * width, y * height))
                // A second move, so the pointer has arrived rather than appeared: Enter then Move.
                scene.sendPointerEvent(PointerEventType.Move, Offset(x * width + 1f, y * height))
                clock.run(60)
            }

            // --hovers=card@0.3,0.2;undo@0.47,0.02: the family cursor at each point, one still
            // apiece, and what it resolved to in the log — the frame, the caret, the bar, ✕.
            map["hovers"]?.let { spec ->
                spec.split(";").filter { it.isNotBlank() }.forEach { step ->
                    val (label, where) = step.split("@")
                    val (fx, fy) = where.split(",").map { it.toFloat() }
                    val at = Offset(fx * width, fy * height)
                    scene.sendPointerEvent(PointerEventType.Move, at)
                    scene.sendPointerEvent(PointerEventType.Move, at + Offset(1f, 0f))
                    clock.run(30)
                    val (mode, hook) = h.cursor.debugResolve()
                    println("[neue-studio] hover $label at ($fx, $fy): $mode ${hook ?: ""}")
                    val still = clock.frame().encodeToData(EncodedImageFormat.PNG)
                    if (still != null) File(out, "$name-hover-$label.png").writeBytes(still.bytes)
                }
            }

            // --mouse=right@0.1,0.3;left-hold@0.5,0.5: real presses, with real buttons, at fractions
            // of the frame; after each the deck's counts and any open menu are logged, so a gesture
            // that does nothing shows up as numbers that did not move. `wheel@x,y` (down, a notch)
            // and `wheel-up@x,y` scroll instead, with a still mid-glide (`-mouse<i>-mid.png`).
            // --matchup=Yubel:89631139,14558127,23434538 — the builder's deck given a matchup made
            // by name and three cards (1.0.42), and the Siding page open on it.
            map["matchup"]?.let { spec ->
                val (who, cards) = spec.split(":")
                val covers = cards.split(",").mapNotNull { it.trim().toIntOrNull() }.map { CardId(it) }
                val id = h.builder.deckId
                if (id != null) {
                    val now = SidingCodec.read(h.builder.extendedNow())
                    h.webs.saveSiding(id, now.put(com.kaiharimoto.mastertool.core.siding.Matchup("m-studio", who, covers = covers)), h.builder)
                }
                h.webs.load()
                h.neue.page = Page.SIDING
                clock.run(60)
            }
            // --drags=drag@m3>m7+0.3,0;hold-drag@m5>m9 — real presses through the builder's drag:
            // a point is `m12`/`e3`/`s0` (the middle of that card of the main, extra or side deck)
            // with an optional `+dx,dy` in the card's own widths and heights, or window fractions.
            // `hold-drag` waits 36 frames (~600 ms) before moving. Each is logged and undone.
            map["drags"]?.let { spec ->
                var t = System.nanoTime() / 1_000_000
                suspend fun step(frames: Int) { clock.run(frames); t += frames * 16L }
                val primary = androidx.compose.ui.input.pointer.PointerButtons(isPrimaryPressed = true)
                val none = androidx.compose.ui.input.pointer.PointerButtons()
                fun order(section: DeckSection) = h.builder.deck[section].map { it.value }
                fun point(p: String): Offset {
                    val section = when (p.firstOrNull()) { 'm' -> DeckSection.MAIN; 'e' -> DeckSection.EXTRA; 's' -> DeckSection.SIDE; else -> null }
                        ?: return p.split(",").map { it.toFloat() }.let { Offset(it[0] * width, it[1] * height) }
                    val index = p.drop(1).substringBefore("+").toInt()
                    val r = h.drag.boxOf(section, index) ?: error("no card $p")
                    val by = p.substringAfter("+", "").takeIf { it.isNotBlank() }?.split(",")?.map { it.toFloat() }
                    return Offset(r.center.x + (by?.get(0) ?: 0f) * r.width, r.center.y + (by?.get(1) ?: 0f) * r.height)
                }
                spec.split(";").filter { it.isNotBlank() }.forEachIndexed { i, gesture ->
                    val (kind, where) = gesture.split("@")
                    val (a, b) = where.split(">")
                    val from = point(a)
                    val to = point(b)
                    val before = order(DeckSection.MAIN)
                    val fittedBefore = h.builder.groups.fitted.map { it.value }
                    scene.sendPointerEvent(PointerEventType.Move, from, timeMillis = t)
                    step(2)
                    scene.sendPointerEvent(PointerEventType.Press, from, timeMillis = t, buttons = primary, button = androidx.compose.ui.input.pointer.PointerButton.Primary)
                    step(if (kind == "hold-drag") 36 else 1)
                    var mid = ""
                    for (k in 1..16) {
                        val at = from + (to - from) * (k / 16f)
                        scene.sendPointerEvent(PointerEventType.Move, at, timeMillis = t, buttons = primary)
                        step(1)
                    }
                    step(2)
                    mid = "held ${h.drag.held?.card?.name}@${h.drag.held?.from}/${h.drag.held?.index}, hover ${h.drag.hover}, mark ${h.drag.mark}, preview ${h.drag.preview}, viewing ${h.neue.viewing?.card?.name}"
                    clock.frame().encodeToData(EncodedImageFormat.PNG)?.let { File(out, "$name-drag$i-mid.png").writeBytes(it.bytes) }
                    scene.sendPointerEvent(PointerEventType.Release, to, timeMillis = t, buttons = none, button = androidx.compose.ui.input.pointer.PointerButton.Primary)
                    step(20)
                    val after = order(DeckSection.MAIN)
                    val names = { ids: List<Int> -> ids.map { id -> h.builder.index.byId(CardId(id))?.name?.take(10) ?: "$id" } }
                    val changed = before.indices.filter { before.getOrNull(it) != after.getOrNull(it) }
                    println("[neue-studio] drag $i $kind $a>$b: $mid")
                    println("[neue-studio] drag $i moved: ${if (before == after) "nothing" else "positions ${changed.first()}..${changed.last()}: ${names(before.slice(changed.first()..changed.last()))} -> ${names(after.slice(changed.first()..changed.last()))}"}")
                    clock.frame().encodeToData(EncodedImageFormat.PNG)?.let { File(out, "$name-drag$i.png").writeBytes(it.bytes) }
                    val fittedAfter = h.builder.groups.fitted.map { it.value }
                    if (fittedAfter != fittedBefore) println("[neue-studio] drag $i fitted: ${names(fittedBefore)} -> ${names(fittedAfter)}")
                    if (before != after || fittedAfter != fittedBefore) { h.builder.undo(); step(10) }
                    h.neue.viewing = null
                    step(4)
                }
            }
            map["mouse"]?.let { spec ->
                fun counts() = "main ${h.builder.deck[DeckSection.MAIN].size} extra ${h.builder.deck[DeckSection.EXTRA].size} side ${h.builder.deck[DeckSection.SIDE].size}" +
                    "; pool ${h.neue.prefs.poolVisible} inspector ${h.neue.prefs.inspectorVisible}; group palettes ${h.neue.groupPalettesOpen} (${h.neue.prefs.groupPalette}); zoom ${h.neue.prefs.deckZoom}"
                spec.split(";").filter { it.isNotBlank() }.forEachIndexed { i, step ->
                    val (kind, where) = step.split("@")
                    val (fx, fy) = where.split(",").map { it.toFloat() }
                    val at = Offset(fx * width, fy * height)
                    if (kind.startsWith("wheel")) {
                        val before = counts()
                        scene.sendPointerEvent(PointerEventType.Move, at)
                        clock.run(4)
                        scene.sendPointerEvent(PointerEventType.Scroll, at, scrollDelta = Offset(0f, if (kind == "wheel-up") -1f else 1f))
                        clock.run(3)
                        clock.frame().encodeToData(EncodedImageFormat.PNG)?.let { File(out, "$name-mouse$i-mid.png").writeBytes(it.bytes) }
                        clock.run(30)
                        println("[neue-studio] mouse $i $kind at ($fx, $fy): $before -> ${counts()}")
                        clock.frame().encodeToData(EncodedImageFormat.PNG)?.let { File(out, "$name-mouse$i.png").writeBytes(it.bytes) }
                        return@forEachIndexed
                    }
                    val secondary = kind.startsWith("right") || kind.startsWith("shift-right")
                    val shift = kind.startsWith("shift")
                    val hold = kind.endsWith("hold")
                    val buttons = androidx.compose.ui.input.pointer.PointerButtons(isPrimaryPressed = !secondary, isSecondaryPressed = secondary)
                    val button = if (secondary) androidx.compose.ui.input.pointer.PointerButton.Secondary else androidx.compose.ui.input.pointer.PointerButton.Primary
                    val mods = androidx.compose.ui.input.pointer.PointerKeyboardModifiers(isShiftPressed = shift)
                    val before = counts()
                    scene.sendPointerEvent(PointerEventType.Move, at)
                    clock.run(4)
                    scene.sendPointerEvent(PointerEventType.Press, at, buttons = buttons, keyboardModifiers = mods, button = button)
                    clock.run(if (hold) 50 else 3)
                    scene.sendPointerEvent(PointerEventType.Release, at, buttons = androidx.compose.ui.input.pointer.PointerButtons(), keyboardModifiers = mods, button = button)
                    clock.run(30)
                    println("[neue-studio] mouse $i $kind at ($fx, $fy): $before -> ${counts()}; menu ${h.neue.menu != null}; viewing ${h.neue.viewing?.card?.name}")
                    val still = clock.frame().encodeToData(EncodedImageFormat.PNG)
                    if (still != null) File(out, "$name-mouse$i.png").writeBytes(still.bytes)
                    h.neue.menu = null; h.neue.viewing = null
                }
            }
            if (map["deckshot"] == "all") {
                // Every shape the picture can take, from the one snapshot.
                val model = h.shots.snapshot(h.builder, h.neue)
                ShotStyle.entries.forEach { style ->
                    val (shot, missing) = h.shots.picture(model.copy(style = style))
                    val file = File(out, "$name-deckshot-${style.name.lowercase()}.png")
                    file.writeBytes(shot)
                    println("[neue-studio] ${file.name}  ${shot.size / 1024} KiB  $missing without a picture")
                }
            }
            if (map["deckshot"] == "true") {
                // The shared picture, drawn by the app's own code rather than photographed off the window.
                val (shot, missing) = h.shots.picture(h.shots.snapshot(h.builder, h.neue))
                val file = File(out, "$name-deckshot.png")
                file.writeBytes(shot)
                println("[neue-studio] ${file.name}  ${shot.size / 1024} KiB  $missing without a picture")
            }
            // Neue UI's own measures and the picture's last touches (moved out: the main function passed the JVM's 64 KB).
            neueUiShot(map, scene, clock, h, width, height, out, name)
            // --perf=zen|pointer|open: the performance work's measures (PerfStudio), written to <name>-<kind>.perf.txt.
            map["perf"]?.let { PerfStudio.run(it, scene, clock, h, width, height, out, name, rounds = map["perf-rounds"]?.toIntOrNull() ?: 20) }
            // --measure: the page's frame and memory budget (Phase I, I.7; F5). Once settled: whether it still asks for frames
            // with nothing moving, 30 whole repaints timed (each frame asked for is the window repainted), and the heap after a
            // collection — written beside the picture as <name>.measure.json, for tools/budgets.py.
            if (map["measure"] == "true") {
                val idle = !scene.hasInvalidations()
                repeat(5) { clock.timed() }
                val times = List(30) { clock.timed() / 1e6 }.sorted()
                // Frames asked for over real seconds, drawn only when the scene asks (docs/PERFORMANCE.md §1): awake, as a
                // person at the window sees it, and at rest (`Ambient`: no input for its minute). A loop that sleeps
                // between frames (a face's calm step) is caught here, where the snapshot above misses it.
                // Who waited for each frame asked for at rest, read before it is drawn (a loop that asks once in a while is gone
                // by the window's end).
                val waitedAtRest = java.util.concurrent.ConcurrentHashMap<String, Int>()
                var noting = false
                // A frame, as a window would draw one: not a coroutine of the app resuming from a delay, which hasInvalidations()
                // also counts and which a window only runs (FrameAskers.wantsFrame); the resumed coroutine runs on the scene's
                // dispatcher while the studio waits (delay), and nothing is drawn for it.
                val asks = { scene.hasInvalidations() && (FrameAskers.wantsFrame(scene) ?: true) }
                val wait: suspend () -> Unit = { delay(2) }
                suspend fun asked(ms: Long): Double {
                    val started = System.nanoTime()
                    val frames = RestSettle.count(System::nanoTime, asks, {
                        if (noting) {
                            FrameAskers.of(scene).ifEmpty { listOf("no frame waiter") }.forEach { waitedAtRest.merge(it, 1, Int::plus) }
                            FrameAskers.recomposerWork(scene).forEach { waitedAtRest.merge("recomposer: $it", 1, Int::plus) }
                            waitedAtRest.merge("flags: " + FrameAskers.sceneFlags(scene).sorted().joinToString(","), 1, Int::plus)
                        }
                        clock.timed()
                    }, wait, ms * 1_000_000)
                    return frames * 1e9 / (System.nanoTime() - started)
                }
                // Before a rest window, what ends by itself is run out in the studio's own frames (RestSettle, docs/PERFORMANCE.md
                // §2.2f): faces fall asleep and finish their entrance, a slide's crossfade or the deck's lean ends. Bounded in
                // frames, not wall time, so a slow machine reads as a fast one; past the bound the window opens anyway and counts,
                // and names, what still asks.
                suspend fun settle(what: String) {
                    val s = RestSettle.settle(System::nanoTime, asks, { clock.timed() }, wait)
                    println("[neue-studio] $name $what settled in ${s.frames} frames" + if (s.bounded) ", still asking at the bound: the window counts it" else "")
                }
                val restMs = (map["rest-ms"] ?: "3000").toLong()
                // --ai-working=true: Ai at work through the rest (a run in hand, nothing streaming): kai's PC overnight. The work
                // keeps nothing ambient awake (docs/PERFORMANCE.md §2.2b).
                if (map["ai-working"] == "true") {
                    // its setter is the run's own: set as a run in hand sets it
                    @Suppress("UNCHECKED_CAST")
                    (h.ai.javaClass.getDeclaredField("running\$delegate").apply { isAccessible = true }.get(h.ai) as androidx.compose.runtime.MutableState<Boolean>).value = true
                }
                // --leave=x,y: the pointer crosses to (x,y) and leaves the window two frames later, as a person's does on the
                // way to another window or monitor, before the page rests (kai's PC, 1.2.20: the cursor's snap, left mid-way,
                // asked for every vsync until the pointer came back; docs/PERFORMANCE.md §2.2b).
                map["leave"]?.split(',')?.mapNotNull { it.trim().toFloatOrNull() }?.takeIf { it.size == 2 }?.let { (lx, ly) ->
                    scene.sendPointerEvent(androidx.compose.ui.input.pointer.PointerEventType.Move, androidx.compose.ui.geometry.Offset(lx, ly))
                    clock.run(2)
                    scene.sendPointerEvent(androidx.compose.ui.input.pointer.PointerEventType.Exit, androidx.compose.ui.geometry.Offset(lx, ly))
                    // A second and a half of frame time for what the leaving set going and ends by itself (the deck's lean
                    // fading out takes about a second): the studio's raster is too slow for its settle to see it through.
                    clock.run(90)
                }
                Ambient.input()
                val awakeFps = asked(restMs)
                // --rest=away: rest as nobody can see the window (minimised, locked, ten minutes idle), where zen's float holds
                // too (docs/PERFORMANCE.md §2.2); the minute of rest is what zen floats through for someone watching.
                // --rest=unfocused: the window's focus lost with input fresh, as a person's switch to another window rests it.
                when (map["rest"]) {
                    "away" -> Ambient.gone()
                    "unfocused" -> Ambient.rest()
                    else -> Ambient.restNow()
                }
                // Rest begins with a settle (above): the law is about what follows. A 5 s wall-time cap opened the window inside a
                // slide's crossfade or the lean on a slow runner (chessy-room 0.3–2.0 a second, chessy-kai parked 1.0, 2026-12-08).
                settle("at rest")
                // Every write to snapshot state during the rest window, by the first frame of ours that made it: a loop that
                // sleeps with `delay` and writes state asks for frames with no waiter for FrameAskers to see.
                val writers = java.util.concurrent.ConcurrentHashMap<String, Int>()
                val watch = androidx.compose.runtime.snapshots.Snapshot.registerGlobalWriteObserver { _ ->
                    val ours = Throwable().stackTrace.firstOrNull { it.className.startsWith("com.kaiharimoto.") && !it.className.contains(".studio.") }
                    writers.merge(ours?.let { "${it.className.substringAfterLast('.')}.${it.methodName}(${it.fileName}:${it.lineNumber})" } ?: "outside the app", 1, Int::plus)
                }
                // And what a nested snapshot applied (a write made inside `withMutableSnapshot`, which the write observer cannot see).
                val applied = androidx.compose.runtime.snapshots.Snapshot.registerApplyObserver { changed, _ ->
                    changed.forEach { o -> writers.merge("applied ${o.toString().take(140)}", 1, Int::plus) }
                }
                val restStarted = System.nanoTime()
                println("[neue-studio] $name flags while idle: " + FrameAskers.sceneFlags(scene).sorted().joinToString(","))
                noting = true
                val restFps = try { asked(restMs) } finally { watch.dispose(); applied.dispose(); noting = false }
                println("[neue-studio] $name rest window ${(System.nanoTime() - restStarted) / 1_000_000} ms")
                // Who still waits for a frame at rest, by the line it waits on: the law's failure names its cause.
                val askers = if (restFps > 0) {
                    waitedAtRest.entries.sortedByDescending { it.value }.map { (w, n) -> "×$n waited at $w" } +
                        writers.entries.sortedByDescending { it.value }.map { (w, n) -> "wrote state ×$n at $w" }
                } else {
                    emptyList()
                }
                askers.forEach { println("[neue-studio] $name asks for frames at rest: $it") }
                // --park=x,y: rest again with the pointer left still over the window at (x,y), as a person's mouse lies on the desk
                // overnight. Compose sends a synthetic move after every layout while the pointer is inside the window
                // (SyntheticEventSender), and those must not count as input (docs/PERFORMANCE.md §2.2a).
                val parked = map["park"]?.split(',')?.mapNotNull { it.trim().toFloatOrNull() }?.takeIf { it.size == 2 }?.let { (px, py) ->
                    scene.sendPointerEvent(androidx.compose.ui.input.pointer.PointerEventType.Move, androidx.compose.ui.geometry.Offset(px, py))
                    clock.run(10)
                    Ambient.restNow()
                    settle("parked")
                    waitedAtRest.clear()
                    noting = true
                    val fps = try { asked(restMs) } finally { noting = false }
                    val since = Ambient.sinceInputMs()
                    println("[neue-studio] $name parked at $px,$py: ${"%.1f".format(java.util.Locale.ROOT, fps)} frames a second at rest; last input $since ms ago; awake ${Ambient.awake}")
                    if (fps > 0) waitedAtRest.entries.sortedByDescending { it.value }.forEach { (w, n) -> println("[neue-studio] $name parked, asks for frames: ×$n waited at $w") }
                    fps
                }
                // --natural-rest=x,y;x,y…: the app's own clock (Ambient.watch, idle after 2 s here, not a minute), from awake with
                // the pointer left at each place in turn: does it reach rest by itself, and who keeps it from it (kai's PC on
                // 1.2.20 never rested with Chessy on the builder).
                // A place followed by "out" (x,y,out): the pointer is moved there, then leaves the window two frames later, as a
                // person's does when they go to another window or monitor.
                map["natural-rest"]?.split(';')?.mapNotNull { pt -> pt.split(',').map { it.trim() } }?.filter { it.size >= 2 }?.let { places ->
                    val keep = Ambient.idleAfterMs
                    Ambient.idleAfterMs = 2_000L
                    val watcher = launch { Ambient.watch() }
                    try {
                        for (place in places) {
                            val px = place[0].toFloat()
                            val py = place[1].toFloat()
                            scene.sendPointerEvent(androidx.compose.ui.input.pointer.PointerEventType.Move, androidx.compose.ui.geometry.Offset(px, py))
                            if (place.getOrNull(2) == "out") {
                                clock.run(2)
                                scene.sendPointerEvent(androidx.compose.ui.input.pointer.PointerEventType.Exit, androidx.compose.ui.geometry.Offset(px, py))
                            }
                            Ambient.input()
                            waitedAtRest.clear()
                            noting = true
                            val first = try { asked(4_000) } finally { noting = false }
                            val awakeAfter = Ambient.awake
                            val since = Ambient.sinceInputMs()
                            val askedBy = waitedAtRest.entries.sortedByDescending { it.value }.take(6).joinToString("; ") { (w, n) -> "×$n $w" }
                            waitedAtRest.clear()
                            noting = true
                            val then = try { asked(3_000) } finally { noting = false }
                            println("[neue-studio] $name natural rest at $px,$py: ${"%.1f".format(java.util.Locale.ROOT, first)} frames/s over the first 4 s, awake after them $awakeAfter, last input $since ms before; then ${"%.1f".format(java.util.Locale.ROOT, then)} frames/s, awake ${Ambient.awake}, last input ${Ambient.sinceInputMs()} ms before")
                            println("[neue-studio] $name natural rest at $px,$py, first 4 s asked by: $askedBy")
                            waitedAtRest.entries.sortedByDescending { it.value }.take(6).forEach { (w, n) -> println("[neue-studio] $name natural rest at $px,$py, then asked by: ×$n $w") }
                        }
                    } finally {
                        watcher.cancel()
                        Ambient.idleAfterMs = keep
                    }
                }
                val rt = Runtime.getRuntime()
                repeat(2) { System.gc(); Thread.sleep(150) }
                val heap = (rt.totalMemory() - rt.freeMemory()) / (1024 * 1024)
                fun ms(x: Double) = "%.1f".format(java.util.Locale.ROOT, x)
                val json = "{\"name\":\"$name\",\"width\":$width,\"height\":$height,\"frames\":${times.size}," +
                    "\"medianMs\":${ms(times[times.size / 2])},\"p95Ms\":${ms(times[(times.size * 95) / 100])},\"worstMs\":${ms(times.last())}," +
                    "\"heapMb\":$heap,\"idle\":$idle,\"awakeFps\":${ms(awakeFps)},\"restFps\":${ms(restFps)},\"restMs\":$restMs," +
                    (parked?.let { "\"parkedRestFps\":${ms(it)}," } ?: "") +
                    "\"askers\":[${askers.joinToString(",") { "\"" + it.replace("\\", "/").replace("\"", "'") + "\"" }}]}"
                File(out, "$name.measure.json").writeText(json + "\n")
                println("[neue-studio] $name measured: $json")
            }
            SemanticsDump.saveShot(clock.frame(), scene, File(out, "$name.png"), "${width}x$height @${density}x", map["semantics"])
            MaterialGroundState.lastPath?.let { println("[neue-studio] material ground: the $it path") }
            // --carry-measure=true: F1's guard (tools/budgets.json's carryMost), the most composables one move of a carried card
            // runs. After the picture, so the carry's undo never reaches it; added to the measure the rest wrote.
            if (map["measure"] == "true" && map["carry-measure"] == "true") {
                val (most, mean) = PerfStudio.carryComposables(scene, clock, h) ?: error("$name: no deck to carry a card across")
                val mean1 = "%.1f".format(java.util.Locale.ROOT, mean)
                println("[neue-studio] $name carry: most $most composables a move, 90th percentile ${PerfStudio.p90}, mean $mean1, ${PerfStudio.big} moves over 500; the pickup ${PerfStudio.pickup}")
                val measured = File(out, "$name.measure.json")
                measured.writeText(
                    measured.readText().replaceFirst(
                        "\"askers\":[",
                        "\"carryP90\":${PerfStudio.p90},\"carryMost\":$most,\"carryMean\":$mean1,\"carryBig\":${PerfStudio.big},\"carryPickup\":${PerfStudio.pickup},\"askers\":[",
                    ),
                )
            }
        } finally {
            scene.close()
        }
    }
    kotlin.system.exitProcess(0)
}

@Composable
private fun Scene(deps: AppDependencies, data: File, publish: (NeueHolders) -> Unit) {
    val h = rememberHolders(deps) { scope ->
        NeueUpdates(NeueUpdateChecker(GitHubReleaseApi(HttpClientFactory.create()), "studio", DesktopOs.LINUX), scope)
    }
    DisposableEffect(Unit) {
        configureImageLoader(File(data, "card-art").absolutePath)
        h.layout.start { prefs ->
            h.builder.onFormatChange(prefs.format)
            h.builder.onSearchEffectsChange(prefs.searchEffects)
        }
        h.builder.start()
        h.builder.importFromFile()
        publish(h)
        onDispose { }
    }
    NeueRoot(h, launchEffects = false)
    StudioTalk.over?.invoke()
}

private fun dependencies(data: File, deck: File): AppDependencies {
    val database = DatabaseFactory.create(StudioDriverFactory(File(data, "neue-" + DatabaseFactory.DATABASE_NAME).absolutePath))
    return AppDependencies(
        cardRepository = CardRepository(
            database = database,
            api = YgoProDeckApi(HttpClientFactory.create()),
            clock = System::currentTimeMillis,
            ioDispatcher = Dispatchers.IO,
        ),
        deckRepository = DeckRepository(database = database, clock = System::currentTimeMillis, ioDispatcher = Dispatchers.IO),
        preferencesRepository = PreferencesRepository(database = database, ioDispatcher = Dispatchers.IO),
        fileAccess = object : DeckFileAccess {
            override suspend fun importDeck(): ImportedFile? = runCatching { ImportedFile(deck.name, deck.readText()) }.getOrNull()
            override suspend fun exportDeck(suggestedName: String, content: String) = com.kaiharimoto.mastertool.ui.Exported.PutAway
            override suspend fun shareDeck(suggestedName: String, content: String) = Unit
        },
        updateChecker = UpdateChecker(GitHubReleaseApi(HttpClientFactory.create()), "studio"),
        updater = object : AppUpdater {
            override val currentVersionName = "studio"
            override val canInstallInPlace = false
            override suspend fun downloadAndInstall(release: Release, onProgress: (Float?) -> Unit) = InstallOutcome.HandedToInstaller
            override fun openReleasePage(url: String) = Unit
        },
        newDeckId = { UUID.randomUUID().toString() },
        now = System::currentTimeMillis,
        offsetAt = { TimeZone.getDefault().getOffset(it).toLong() },
        imageCacheDir = File(data, "card-art").absolutePath,
    )
}

/** Entry point for `:studio:shootNeue`. */
object NeueStudio {
    @JvmStatic
    fun main(args: Array<String>) = neueMain(args)
}


/** Ai's panel as the studio draws it: open, with a sample conversation, empty, or at a wizard step. */
/**
 * [sample] `textbook` opens the reader on `BookSample.textbook` (docs/guide/TEXTBOOK.md) instead of the Labrynth sample;
 * [readerAt] lands it on the first block of that kind (`chart`, `lookup`, `stepper`, `formula`, `claim`…).
 */
/**
 * The studio's Editor Suggestions on [book] (kai's corrections, 2026-12-08): "First read", a chapter renamed and cleared once
 * the writer's change was in (its record folded), the chapters reordered and declined with a reason, a change to a block's
 * words with a thread between the person and the writer, a section struck out; and "Second read", open, with a comment. The
 * writer's lines are signed as the code signs them, with [writer]'s name and the demo connection's model.
 */
private fun studioSuggestions(book: GuideBook, writer: String, model: String, connection: String): BookSuggestions {
    val signed = { at: Long -> BookSuggestions.Signed(BookSuggestions.AI, writer, model, connection, at = at) }
    val ch = book.chapters
    val first = ch.first()
    val text = ch.flatMap { c -> c.sections.flatMap { s -> s.blocks.map { b -> Triple(c, s, b) } } }.first { it.third is Block.Text }
    val words = (text.third as Block.Text).text.replace("[[", "").replace("]]", "")
    var s = Editor.newPass(BookSuggestions(), "p-1", "First read", at = 1)
    s = Editor.suggest(s, book, "s-1", "p-1", BookSuggestions.RETITLE, Target(first.id), title = "The deck at a glance", was = first.title, at = 2)
    s = Editor.suggest(s, book, "s-2", "p-1", BookSuggestions.MOVE, Target(), order = ch.map { it.id }.let { ids -> listOf(ids[1], ids[0]) + ids.drop(2) }, text = "Lessons before the deck list.", at = 3)
    s = Editor.suggest(s, book, "s-3", "p-1", BookSuggestions.CHANGE, Target(text.first.id, text.second.id, text.third.id), text = "Say why this comes first, in one sentence.", was = words.take(60), at = 4)
    ch.getOrNull(1)?.sections?.lastOrNull()?.let { sec -> s = Editor.suggest(s, book, "s-4", "p-1", BookSuggestions.DELETE, Target(ch[1].id, sec.id), text = "Says the opener again.", at = 5) }
    // The writer's answers: the retitle cleared against the book as the writer left it, the move declined, a question asked.
    val renamed = book.copy(chapters = ch.map { if (it.id == first.id) it.copy(title = "The deck at a glance") else it })
    s = Writer.answer(s, renamed, "s-1", BookSuggestions.DONE, changed = first.id, signed = signed(1_765_230_000_000)).first
    s = Writer.answer(s, book, "s-2", BookSuggestions.DECLINED, why = "The deck list teaches the cards the lessons name.", signed = signed(1_765_230_060_000)).first
    s = Writer.comment(s, "s-3", "Do you mean its first sentence, or the whole paragraph?", signed(1_765_230_120_000)).first
    s = Editor.comment(s, "s-3", "The first sentence.", at = 1_765_230_180_000)
    s = Editor.newPass(s, "p-2", "Second read", at = 1_765_231_000_000)
    s = Editor.suggest(s, book, "s-5", "p-2", BookSuggestions.COMMENT, Target(text.first.id), text = "Too long for what it teaches.", at = 1_765_231_060_000)
    return s
}

private fun studioAi(h: com.kaiharimoto.neue.NeueHolders, mode: String, step: String?, sample: String? = null, readerAt: String? = null, suggest: String? = null, marks: String? = null) {
    val ai = h.ai
    h.neue.update {
        it.copy(ai = it.ai.copy(
            panelOpen = true,
            connections = listOf(AiConnection("anthropic-demo", "anthropic", "Anthropic", "claude-opus-5-5")),
            active = "anthropic-demo",
        ))
    }
    // --ai=setup: the first setup, the whole window (1.0.45) — Ai asked for with no connection.
    if (mode == "setup") h.neue.update { it.copy(ai = it.ai.copy(connections = emptyList(), active = null)) }
    // --ai=saved (1.0.59): Setup pressed with connections made opens on them; with --ai-step=KEY:compatible, the person's own presets.
    if (mode == "saved") {
        h.neue.update {
            it.copy(ai = it.ai.copy(connections = it.ai.connections + listOf(
                AiConnection("compatible-mimo", "compatible", "Xiaomi MiMo", "mimo-v2-pro", "https://api.xiaomimimo.com/v1"),
                AiConnection("compatible-work", "compatible", "Work gateway", "gpt-5", "https://llm.example.com/v1"),
            )))
        }
    }
    // 2026-12: a Claude Code connection on an alias, so the head shows the alias and the model that answered.
    if (mode == "queue" || mode == "orchestrator") {
        h.neue.update {
            it.copy(ai = it.ai.copy(
                connections = it.ai.connections + AiConnection("claude-code-demo", "claude-code", "", "fable"),
                active = "claude-code-demo",
            ))
        }
    }
    when (mode) {
        // --ai=talk --ai-step=<file>: a conversation written in a file, for the Rust rewrite's pictures (`StudioTalk`).
        "talk" -> StudioTalk.show(h, File(requireNotNull(step) { "--ai=talk needs --ai-step=<file>" }))
        // 2026-12: two messages queued while it works, read at its next step; the head says which model answered.
        "queue" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-queue", title = "Side for Maliss", connection = "claude-code-demo",
                    turns = listOf(
                        ChatTurn.user("Side this deck for a field of Maliss and Mitsurugi."),
                        ChatTurn.assistant("Reading the deck and the field first."),
                        ChatTurn(
                            com.kaiharimoto.mastertool.core.ai.Role.USER,
                            listOf(Part.ToolResult("t-1", "get_deck", "{}", summary = "Read the open deck", queued = listOf("Keep three Ash Blossom whatever you do."))),
                        ),
                    ),
                    createdAt = now, updatedAt = now,
                ),
            )
            ai.pretendWorking("Reading the field's lists")
            ai.pretendQueued(listOf("And write the plan for going second as well", "Then check the Side Deck stays at fifteen"), midRun = true, answered = "claude-fable-5-2")
            ai.draft = "Also"
        }
        "orchestrator" -> {
            ai.crewStartOpen = true
        }
        "wizard", "setup", "saved" -> {
            ai.openWizard()
            step?.let { spec ->
                ai.wizard.saved = false
                val (name, provider) = spec.split(':').let { it[0] to it.getOrNull(1) }
                Providers.byId(provider)?.let { p ->
                    ai.wizard.kind = p.kind
                    ai.wizard.choose(p)
                    if (name == "MODEL") {
                        ai.wizard.models = listOf("claude-opus-5-5", "claude-sonnet-5-5", "claude-fable-5-1", "claude-haiku-4-5")
                        ai.wizard.model = "claude-opus-5-5"
                    }
                }
                SetupStep.entries.firstOrNull { it.name == name }?.let { ai.wizard.step = it }
            }
        }
        "panel" -> {
            val now = System.currentTimeMillis()
            fun result(name: String, summary: String) = Part.ToolResult("t-$name", name, "{}", summary = summary)
            ai.preview(
                AiSession(
                    id = "studio",
                    title = "Tune for YCS",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("Tune this for a field full of Maliss and Mitsurugi, and group it."),
                        ChatTurn.assistant("Let me look at the list first."),
                        ChatTurn(com.kaiharimoto.mastertool.core.ai.Role.USER, listOf(result("get_deck", "Read the open deck"), result("search_cards", "Found 12 cards for “negate”"))),
                        ChatTurn.assistant(
                            "## The plan\n\nYour engine is tight — the flex slots are the problem.\n\n" +
                                "- **+1** [[Infinite Impermanence]]: Maliss lives on its link plays.\n" +
                                "- **−1** [[Nibiru, the Primal Being]]: Mitsurugi rarely summons five times.\n\n" +
                                "Grouped into *Starters*, *Extenders*, *Hand traps* and *Bricks*.",
                        ),
                        ChatTurn(com.kaiharimoto.mastertool.core.ai.Role.USER, listOf(result("edit_deck", "+1 Infinite Impermanence, −1 Nibiru, the Primal Being"), result("set_groups", "Grouped the deck: Starters, Extenders, Hand traps, Bricks"))),
                        ChatTurn.assistant("Done — one step of undo if you want it back."),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
        }
        // --ai=tables (1.0.65): tables of two, four and six columns laid out to the panel — fitted, wrapped, stacked.
        "tables" -> {
            val now = System.currentTimeMillis()
            val reply = """Here is how your flex slots compare.

| Card | Why |
| --- | --- |
| [[Infinite Impermanence]] | Stops Maliss's first link play and still works from the hand going second. |
| [[Dominus Impulse]] | Answers a quick effect without needing a set trap first. |

| Matchup | Going first | Going second | Share |
| --- | --- | --- | ---: |
| Maliss | Floodgates, hold Welcome | Impermanence, Dominus | 22% |
| Mitsurugi | Big Welcome early | Ash, Droll | 18% |
| Ryzeal | Lady on board | Nibiru, Veiler | 12% |

| Card | Copies | Role | Opens | Dead going second | Side out vs |
| --- | ---: | --- | ---: | --- | --- |
| [[Arianna the Labrynth Servant]] | 3 | Starter | 34% | No | Nothing |
| [[Big Welcome Labrynth]] | 3 | Engine | 34% | Sometimes | Mitsurugi |

The long reasons sit under the first table only where they must; the third is too wide for the panel, so it reads a row at a time."""
            ai.preview(
                AiSession(
                    id = "studio-tables",
                    title = "Flex slots",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("Compare my flex slots and the matchups."),
                        ChatTurn.assistant(reply),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
        }
        // --ai=heard (1.0.65): a read-back in Learn About You, what it heard above the question.
        "heard" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-heard",
                    title = "Learn About You",
                    connection = "anthropic-demo",
                    mode = AiSession.MODE_PROFILE,
                    turns = listOf(
                        ChatTurn.user("Let's do Learn About You."),
                        ChatTurn.assistant("You've built three Labrynth lists this month and Las Vegas is on the 12th — let me check I've got you right."),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
            ai.previewTuning(
                Question(
                    "Anything to correct?",
                    listOf("All right", "Fix something"),
                    false,
                    heard = listOf(
                        "You're taking the no-floodgate Labrynth to Las Vegas, aiming for top cut.",
                        "You test on DuelingBook with two friends on weeknights.",
                        "You want short answers, and tables when it's numbers.",
                        "[[Dominus Impulse]] is your favourite tech going second.",
                    ),
                ),
                null,
            )
        }
        // --ai=videokey (1.0.62): a video linked with no Gemini key; the key's box stands in the chat.
        "videokey" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-video",
                    title = "Learn from a deck profile",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("Learn the deck from this deck profile: https://youtu.be/aB-CdefgH1I"),
                        ChatTurn(
                            com.kaiharimoto.mastertool.core.ai.Role.USER,
                            listOf(Part.ToolResult("t-video", "watch_video", "{}", isError = true, summary = "Watching a video needs a Gemini API key")),
                        ),
                        ChatTurn.assistant(
                            "To watch it I need a **Gemini key** — Gemini is the model that can watch a YouTube video, frames and sound. " +
                                "It's free: make one below, paste it, and ask me again. We'll keep chatting on this model.",
                        ),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
            ai.videoKeyAsked = true
        }
        // "What can you do?" (1.0.46): --ai=demo, with --ai-step=N for the scene (from 1), written out whole.
        "demo" -> {
            ai.demoStill = (step?.toIntOrNull() ?: 1) - 1
            ai.demoOpen = true
        }
        // Fine Tuning's launcher (1.0.48): teach it, or let it study, and how hard.
        "teach" -> ai.tuneAsk = true
        // A study in progress: thinking out loud, a plan, a question with the card it is about.
        "study" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-study",
                    title = "Study",
                    connection = "anthropic-demo",
                    mode = AiSession.MODE_STUDY,
                    turns = listOf(
                        ChatTurn.user("Study “lab” yourself, and think out loud so I can learn with you. Intensity: Standard."),
                        ChatTurn(
                            com.kaiharimoto.mastertool.core.ai.Role.ASSISTANT,
                            listOf(
                                Part.Reasoning("Labrynth is a trap deck: the Furniture monsters set traps and Lady Labrynth recycles them. The engine is 23 cards, so the ratio of Furniture to Normal Traps matters most."),
                                Part.Activity("archetype_guide", "Read how Labrynth plays: Playing style, Weaknesses"),
                                Part.Activity("rulings", "Read 14 rulings for Lady Labrynth of the Silver Castle"),
                                Part.Text(
                                    "Reading [[Arianna the Labrynth Servant]]: when a Normal Trap resolves she adds a Labrynth card and can Special Summon — **so she is a one-card starter going first**.\n\n" +
                                        "The lists at recent events run 3 Arianna and 2 Ariane; yours runs 3 and 3. I'll ask you why.",
                                ),
                            ),
                        ),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
            ai.todos = listOf("[x] Read every card", "[x] Read the archetype's page", "[>] Check the key rulings", "[ ] Compare with tournament lists", "[ ] Write the guide")
            h.builder.index.byName("Arianna the Labrynth Servant")?.let { card ->
                ai.previewTuning(Question("You run 3 [[Arianna the Labrynth Servant]] and 3 Ariane. Which is your real starter?", listOf("Arianna", "Ariane", "Both, depends on the hand"), false, listOf(card)), null)
            }
        }
        // Its thinking above a reply, and a plan in hand (1.0.47).
        "reason" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-reason",
                    title = "Ratios",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("Should I play a third Called by the Grave?"),
                        ChatTurn(
                            com.kaiharimoto.mastertool.core.ai.Role.ASSISTANT,
                            listOf(
                                Part.Reasoning(
                                    "The deck has 9 hand traps and 2 Called by the Grave. The field is mostly Snake-Eye and Yubel, which lean on hand traps less than on board breakers going second.\n" +
                                        "A third Called helps when they open Ash into my starter, which is 1 in 3 games at most. Worth checking the odds of drawing 2 with 3 in the deck.",
                                ),
                                Part.Text("Checking how often a third copy shows up next to the first.\n\nAt 3 copies you open at least one **33.8%** of the time going first, and two at once only **2.8%**: the third is live, not a brick. Keep it if Ash is common at your event."),
                            ),
                        ),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
            ai.todos = listOf("[x] Read the deck", "[x] Work out the odds", "[>] Weigh it against the field", "[ ] Suggest the cut")
        }
        // A reply with a table, a chart and a strip of cards (1.0.46).
        "chart" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-chart",
                    title = "Odds",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("How likely am I to open a starter, and what do I side against Snake-Eye?"),
                        ChatTurn.assistant(
                            "## Your openers\n\n| Starters | Going first | Going second |\n| --- | ---: | ---: |\n| 9 | 78% | 83% |\n| 12 | 88% | 91% |\n| 15 | 94% | 96% |\n\n" +
                                "```chart\n{\"type\": \"bar\", \"title\": \"At least one starter in the opening hand\", \"labels\": [\"9\", \"12\", \"15\"], " +
                                "\"series\": [{\"name\": \"Going first\", \"values\": [78, 88, 94]}, {\"name\": \"Going second\", \"values\": [83, 91, 96]}], \"unit\": \"%\"}\n```\n\n" +
                                "Against **Snake-Eye**, bring these in going second:\n\n```cards\n3 Nibiru, the Primal Being\n2 Dominus Impulse\n1 Called by the Grave\n```",
                        ),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
        }
        // Phase G, G.9: a change proposed with its numbers, as the chat draws deck_propose's card.
        "proposal" -> {
            val now = System.currentTimeMillis()
            val p = Proposal(
                id = "prop-studio", deckId = h.builder.deckId ?: "studio",
                title = "Ash Blossom over Droll & Lock Bird",
                ops = listOf(
                    ProposalOp("remove", "Droll & Lock Bird", 1),
                    ProposalOp("add", "Ash Blossom & Joyous Spring", 1),
                ),
                why = "Going second the deck opens with an answer to a starter 61.0% of the time; with the third Ash it is 64.2%, and Droll's two other copies still answer the searchers.",
                evidence = listOf("hand_odds: Hand traps>=1 going second 61.0% → 64.2%", "shootout_results: Droll rated below Ash against Snake-Eye"),
                expect = listOf(Expect("Opens with interaction going second", 61.0, 64.2)),
                at = now,
            )
            ai.preview(
                AiSession(
                    id = "studio-proposal",
                    title = "One change",
                    connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("What one change would you make for the regional?"),
                        ChatTurn(Role.ASSISTANT, listOf(Part.Text("I measured it first."), Part.ToolUse("t1", "deck_propose", JsonObject(emptyMap()))), now),
                        ChatTurn(Role.USER, listOf(Part.ToolResult("t1", "deck_propose", "Proposed.\n" + Proposals.embed(p), summary = "Proposed “${p.title}”")), now),
                        ChatTurn.assistant("One change: the third **Ash Blossom** for a **Droll & Lock Bird**. Apply it on the card if you agree; nothing changes until you do."),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
        }
        // 1.0.54: the living guide, the session's end, the brain, quick settings, the profile, a petted face.
        "guide", "refactor", "end", "brain", "quick", "profile", "about", "petted" -> studioAi154(h, mode)
        // 1.0.99: Test scores (named Trust then), with sample runs — hand odds checked, rulings relied on, decklists not run
        // yet, the checker's catch rate, the puzzles done yourself: each verdict shown once.
        "trust" -> {
            val ai = h.ai
            val conn = ai.prefs.connection?.id ?: "anthropic-demo"
            fun sample(set: EvalSet, missEvery: Int, tries: Int, at: Long) =
                EvalRun(
                    set.id, conn, "claude-opus-5-5", at, tries,
                    set.items.mapIndexed { i, item ->
                        val pass = (i + 1) % missEvery != 0
                        val miss = when (item.grader) {
                            is Grader.YesNo -> if ((item.grader as Grader.YesNo).expected) "no (expected yes)" else "yes (expected no)"
                            is Grader.Planted -> if ((item.grader as Grader.Planted).hasError) "missed (0 other claims marked wrong)" else "false alarm: a true claim marked wrong"
                            is Grader.Puzzle -> "not solved: their LP 1200, the goal 0"
                            else -> "74.5% (expected 74.2%)"
                        }
                        ItemOutcome(item.id, if (pass) tries else 0, tries, pass, if (pass) "right" else miss)
                    },
                    tokensIn = set.items.size * 5_200L * tries, tokensOut = set.items.size * 420L * tries,
                )
            val now = System.currentTimeMillis()
            val runs = listOf(
                sample(EvalSets.handOdds(), 6, 3, now - 86_400_000),
                sample(EvalSets.rulings(), 25, 1, now - 3_600_000),
                sample(EvalSets.planted(), 5, 1, now - 600_000),
                // The puzzles too, so the scale has a score on it.
                sample(EvalSets.byId(EvalSets.PUZZLES)!!, 2, 1, now - 300_000),
            )
            ai.files.write(EvalLog.path(conn), EvalLog.write(runs))
            ai.evalVersion++
            // --ai-step=open: the odds, the checker and the puzzles opened out to their details and misses.
            if (step == "open") ai.trustExpanded = setOf(EvalSets.HAND_ODDS, EvalSets.PLANTED, EvalSets.PUZZLES)
            // --ai-step=confirm: hand odds' Run asking first what it will spend, in tokens and at list prices.
            if (step == "confirm") ai.trustAsking = EvalSets.HAND_ODDS
            ai.trustOpen = true
        }
        // Phase E, E.4: the ladder in Test scores. --ai-step=<path> reads that book (a measured ladder.json), else a sample.
        "ladder" -> {
            val book = step?.let { File(it) }?.takeIf { it.exists() }?.let { LadderCodec.decode(it.readText()) } ?: studioLadder()
            val dir = File(Platform.dataDir, "duel").also { it.mkdirs() }
            File(dir, LadderCodec.FILE).writeText(LadderCodec.encode(book))
            h.ai.trustOpen = true
        }
        // 1.0.67: the reader's guide, the sample book open in the reader; --ai=reader-lines lands on the first line,
        // reader-lessons on the lessons, reader-empty is a deck with no book.
        "reader", "reader-lines", "reader-lessons", "reader-roles", "reader-empty" -> {
            val deckId = h.builder.deckId ?: "studio-lab"
            val path = GuideBook.path(deckId)
            if (mode == "reader-empty") {
                h.ai.files.delete(path)
            } else {
                // --book-sample=<path>: a guide of its own, for the Rust reader's made-up one (fixtures/ui/reader/).
                val own = sample?.let { File(it) }?.takeIf { it.isFile }?.let { GuideBook.read(it.readText()) }
                val book = own ?: if (sample == "textbook") BookSample.textbook else BookSample.labrynth
                h.ai.files.write(path, GuideBook.write(book))
                // --reader-marks=<path>: the person's marks on it, and --reader-suggest=<path> its suggestions, the mode on.
                marks?.let { File(it) }?.takeIf { it.isFile }?.let { h.ai.files.write(BookNotes.path(deckId), it.readText()) }
                // --reader-suggest=true (Editor Suggestions, 2026-12-08): the reader in the mode, with two passes — made here,
                // the studio's own sample, never by anything the app ships; signed as the demo connection would sign it.
                // --reader-suggest=move: the same, the outline scrolled to First read's declined move and its thread.
                if (suggest != null) {
                    val connection = h.neue.prefs.ai.connection
                    val kept = File(suggest).takeIf { it.isFile }?.let { BookSuggestions.read(it.readText()) }
                    val sample = kept ?: studioSuggestions(
                        book.withIds(), h.ai.name, ModelNames.label(connection?.model.orEmpty(), connection?.provider.orEmpty()),
                        connection?.label.orEmpty(),
                    )
                    h.ai.files.write(BookSuggestions.path(deckId), BookSuggestions.write(sample))
                    h.neue.suggesting = true
                    if (suggest == "move") h.neue.suggestionShown = "s-2"
                }
                // Where the reader opens: the Lessons chapter, or the first line with its boards (frame A's rows); with
                // --reader-at=<kind> or <kind>:<of>, the first block of that kind ("lookup:cannons" the Cannons table, not
                // Small World's, which comes first in the sample). Ids as the reader gives them (withIds).
                val ided = book.withIds()
                val kindAt = readerAt?.let { at ->
                    val (k, of) = at.split(':', limit = 2).let { it[0] to it.getOrNull(1) }
                    ided.chapters.flatMap { it.sections }.flatMap { it.blocks }.firstOrNull { b ->
                        val j = GuideBook.json.encodeToJsonElement(com.kaiharimoto.mastertool.core.ai.report.book.Block.serializer(), b) as? kotlinx.serialization.json.JsonObject
                        fun field(name: String) = (j?.get(name) as? kotlinx.serialization.json.JsonPrimitive)?.content
                        field("type") == k && (of == null || field("of") == of)
                    }?.id
                }
                val target = kindAt ?: when (mode) {
                    "reader-lessons" -> ided.chapters.firstOrNull { it.title == "Lessons" }?.id
                    "reader-roles" -> ided.chapters.flatMap { it.sections }.flatMap { it.blocks }
                        .firstOrNull { it is com.kaiharimoto.mastertool.core.ai.report.book.Block.CardNotes }?.id
                    "reader-lines" -> ided.chapters.flatMap { it.sections }.flatMap { it.blocks }
                        .firstOrNull { it is com.kaiharimoto.mastertool.core.ai.report.book.Block.Line && it.frames }?.id
                    else -> null
                }
                // The reader finds it in its own rows, laid out with the deck, its marks and the window's grid: a row worked out
                // here, on a flow with none of them, landed two blocks early on a phone (2026-12-08).
                h.ai.bookPlaces.remove(deckId)
                if (target != null) h.ai.bookLanding[deckId] = target
            }
            h.ai.bookChanged()
            h.neue.reading = deckId
        }
        // 1.0.55: a picture sent and read into a deck, the new layouts, pictures waiting to go.
        "picture", "visual", "attach" -> studioAi155(h, mode)
        // 1.0.56: a long conversation, its start summarised, the gauge; --ai=context opens the panel.
        // 1.0.57: listening with the words arriving, talk mode speaking, the model's download asked for.
        "listening", "talk", "voice" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-157", title = "Voice", connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("What do I side in against Snake-Eye going second?"),
                        ChatTurn.assistant("Two [[Infinite Impermanence]] for your two [[Labrynth Cooclock]]: their turn is a chain of Special Summons, and Impermanence stops the first one."),
                    ),
                    createdAt = now, updatedAt = now,
                ),
            )
            when (mode) {
                "listening" -> {
                    ai.draft = "and what about going first against Fiendsmith"
                    ai.previewVoice(listening = true, level = 0.08f, talk = false, speaking = false)
                }
                "talk" -> ai.previewVoice(listening = false, level = 0f, talk = true, speaking = true)
                else -> ai.voiceAsk = true
            }
        }
        // 1.0.58: an answer checked against the card text, one claim wrong, and the correction under it.
        "checked" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-158", title = "Siding", connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("What do I side in against Snake-Eye going second?"),
                        ChatTurn.assistant(
                            "Bring in two [[Infinite Impermanence]]: it negates their first monster's effect, and you can activate it from your hand at any time. " +
                                "Keep [[Ash Blossom & Joyous Spring]] for [[Snake-Eye Ash]]'s search.",
                        ),
                        ChatTurn(com.kaiharimoto.mastertool.core.ai.Role.USER, listOf(Part.Context("check"))),
                        ChatTurn.assistant(
                            "**Correction:** [[Infinite Impermanence]] can be activated from the hand only if you control no cards — so going second it works on your opponent's first turn, before you play anything. The siding advice stands.",
                        ),
                    ),
                    checks = listOf(
                        FactCheck.Check(
                            1,
                            listOf(
                                FactCheck.Claim("Infinite Impermanence negates a monster's effects", FactCheck.Verdict.OK, source = "card text"),
                                FactCheck.Claim("It can be activated from the hand at any time", FactCheck.Verdict.WRONG, "only if you control no cards", "card text"),
                                FactCheck.Claim("Ash Blossom negates Snake-Eye Ash's search", FactCheck.Verdict.OK, source = "rulings"),
                            ),
                        ),
                    ),
                    createdAt = now, updatedAt = now,
                ),
            )
        }
        "context", "summarised" -> {
            val now = System.currentTimeMillis()
            val talk = (1..8).flatMap { i ->
                listOf(
                    ChatTurn.user("Question $i about the siding against Snake-Eye.", at = now - (9 - i) * 60_000L),
                    ChatTurn.assistant("Answer $i: bring in [[Infinite Impermanence]] going second, and keep the traps for their turn.", at = now - (9 - i) * 60_000L + 1),
                )
            }
            val system = ai.previewSystem()
            ai.preview(
                AiSession(
                    id = "studio-156", title = "Siding", connection = "anthropic-demo", system = system,
                    turns = talk, summary = "They play Labrynth and are siding against Snake-Eye: Impermanence in going second, traps held for the opponent's turn; they fear backrow removal.",
                    summarized = 10, context = 128_400,
                    usage = Usage(input = 180_000, output = 9_400, cacheRead = 610_000, cacheWrite = 90_000),
                    createdAt = now, updatedAt = now,
                ),
            )
            if (mode == "context") ai.contextOpen = true
        }
        // Fine Tuning (phase 3): the interview mid-way, a question on the table; or its review.
        "tune", "review" -> {
            val now = System.currentTimeMillis()
            ai.preview(
                AiSession(
                    id = "studio-tune",
                    title = "Fine Tuning",
                    connection = "anthropic-demo",
                    mode = AiSession.MODE_TUNE,
                    turns = listOf(
                        ChatTurn.user("Let's do Fine Tuning."),
                        ChatTurn.assistant("Good — a few questions, one at a time, and I'll remember the answers. First, the event."),
                        ChatTurn.user("A regional in three weeks, about 200 players."),
                        ChatTurn.assistant("Noted. Which deck are you taking, and how well do you know it?"),
                    ),
                    createdAt = now,
                    updatedAt = now,
                ),
            )
            if (mode == "tune") {
                ai.previewTuning(Question("Going first or second — which do you choose when you win the roll?", listOf("First", "Second", "Depends on the matchup"), false), null)
            } else {
                ai.previewTuning(
                    null,
                    listOf(
                        MemoryChange("USER.md", listOf("Regional in three weeks, about 200 players.", "Plays Branded Dracotail; knows it well.", "Chooses to go second."), listOf("Plays Branded.")),
                        MemoryChange("MEMORY.md", listOf("Explain lines with the cards named, not in general."), emptyList()),
                    ),
                )
            }
        }
        else -> Unit
    }
}


/** A guide, its sessions and a profile for the studio's pictures of 1.0.54, in the studio's own data folder. */
private fun studioAi154(h: com.kaiharimoto.neue.NeueHolders, mode: String) {
    val ai = h.ai
    val deckId = h.builder.deckId ?: "studio-lab"
    val deckName = h.builder.deckName
    val guide = """# How $deckName plays

- Goals: Resolve [[Big Welcome Labrynth]] on the opponent's turn with [[Lady Labrynth of the Silver Castle]] on the field, so every Normal Trap draws or summons.
- Goals: Grind: each trap resolved is a card, and the Furniture keeps the traps coming back.
- Game plan: Going first, set two traps and hold a Furniture; going second, play hand traps and set up for the next turn.
- Lines: [[Arianna the Labrynth Servant]] alone: summon, activate a set Welcome, add [[Labrynth Labyrinth]] — two cards from one.
- Lines: [[Labrynth Chandraglier]] to the grave returns a trap after it resolves.
- Connections: [[Arianna the Labrynth Servant]] and [[Ariane the Labrynth Servant]] each answer a trap resolving — Arianna searches, Ariane destroys.
- Connections: [[Lovely Labrynth of the Silver Castle]] sets any Normal Trap from the grave, so every trap spent is a trap again.
- Card roles: [[Welcome Labrynth]] is the engine's key: a starter that is also an interruption.
- Card roles: [[Labrynth Stovie Torbie]] and [[Labrynth Cooclock]] are the recursion; they cost nothing to keep in hand.
- Weak points: Backrow removal before the Furniture resolve, and decks that never summon.
- Weak points: Opening only Normal Traps and no Furniture: the traps are slow.
- Side deck: Against Snake-Eye bring in more backrow removal; the matchup is about keeping the traps alive.
- Insights: A third Welcome Labrynth over the second Stovie Torbie: it is both a starter and an answer.
- Open questions: Which trap to set first when both Big Welcome and Welcome are in hand?
- Sources: The card text and the rules primer; no guides or lists.
"""
    ai.files.write(AiMemory.path(MemoryKind.GUIDE, deckId), guide)
    val day = 86_400_000L
    val now = System.currentTimeMillis()
    val reports = listOf(
        Triple(SessionReport.STUDIED, Triple(38, 30, 34), 9 * day),
        Triple(SessionReport.TAUGHT, Triple(56, 44, 47), 4 * day),
        Triple(SessionReport.PRINCIPLES, Triple(71, 55, 52), 0L),
    ).mapIndexed { i, (m, s, ago) ->
        SessionReport(
            deckId, deckName, now - ago, m, "standard",
            summary = listOf(
                "Read every card and the archetype's page; the spine is Furniture into Normal Traps.",
                "You taught it why three Ariane: the destruction answers backrow going second.",
                "Worked out from the text alone how each trap turns into a card, and where the chain breaks.",
            )[i],
            learned = listOf("Arianna is a one-card starter.", "Big Welcome is the payoff, not the start.", "Lovely recycles every trap spent."),
            insights = listOf("Run a third Welcome Labrynth.", "Cut the second Stovie Torbie."),
            openQuestions = listOf("Which trap to set first with Big Welcome and Welcome in hand?"),
            understanding = s.first, playing = s.second, mirror = s.third,
            why = "The lines follow from the text and are legal; the timing against hand traps is untested, and a mirror turns on who sets first.",
            questions = if (m == SessionReport.STUDIED) emptyList() else listOf(
                SessionReport.Asked("You run 3 Arianna and 3 Ariane. Which is your real starter?", "Arianna, always; Ariane is for going second."),
                SessionReport.Asked("What do you fear most across the table?", "Backrow removal before my Furniture resolve."),
            ),
            startedAt = now - ago - 1_500_000,
        )
    }
    ai.files.deleteReports(deckId)
    reports.forEach { ai.files.addReport(it) }
    ai.files.write(
        "USER.md",
        """# What I know about you

- Goals: Top a Regional this season with Labrynth, then a YCS.
- Goals: Learn the deck well enough to play without notes at the table.
- Preferences: Short answers with the cards named; tables for odds, not paragraphs.
- Preferences: Likes going second; hates coin-flip hand-trap wars.
- Workflow: Builds on the desk on Sunday, tests on the tablet midweek, sides on the phone at events.
- How you play: Careful with the chain; tends to over-extend into board breakers.
- Decks: Labrynth (main), Snake-Eye (testing).
- Events: A Regional in three weeks, about 200 players.
""",
    )
    ai.deckNames = mapOf(deckId to deckName)
    when (mode) {
        "guide" -> ai.docOpen = LivingDoc.Guide(deckId, deckName)
        // Refactor guide (1.0.66): the launcher, on its fourth way in.
        "refactor" -> ai.askTune(AiSession.MODE_REFACTOR)
        "profile" -> ai.docOpen = LivingDoc.Profile
        "about" -> ai.profileAsk = true
        "quick" -> ai.quickOpen = true
        "brain" -> ai.memoryOpen = AiMemory.path(MemoryKind.GUIDE, deckId)
        "end" -> {
            ai.endReport = reports.last()
            ai.previewTuning(
                null,
                listOf(MemoryChange(
                    AiMemory.path(MemoryKind.GUIDE, deckId),
                    listOf("Connections: Lovely Labrynth of the Silver Castle sets any Normal Trap from the grave.", "Open questions: Which trap to set first?"),
                    emptyList(),
                )),
            )
        }
        "petted" -> {
            ai.preview(
                AiSession(
                    id = "studio-petted", title = "Hello", connection = "anthropic-demo",
                    turns = listOf(ChatTurn.user("Hi."), ChatTurn.assistant("Hello — what are we building today?")),
                    createdAt = now, updatedAt = now,
                ),
            )
            ai.touched(AvatarPlay.Reaction(Expression.LOVE, 600.0, "I could get used to this."))
        }
    }
    // The guide and the last report as PDFs, in the real fonts and chosen art, beside the shots.
    if (mode == "guide" || mode == "end") runCatching {
        kotlinx.coroutines.runBlocking {
            val dir = java.io.File("../shots").apply { mkdirs() }
            dir.resolve("ai-guide.pdf").writeBytes(AiDocs.guideBytes(h, deckId, deckName))
            dir.resolve("ai-report.pdf").writeBytes(AiDocs.reportBytes(h, reports.last()))
        }
    }.onFailure { System.err.println("studio: the PDFs failed: $it") }
}


/** The studio's pictures of 1.0.55: a decklist screenshot read into a deck, each new layout, the composer's waiting pictures. */
private fun studioAi155(h: com.kaiharimoto.neue.NeueHolders, mode: String) {
    val ai = h.ai
    val now = System.currentTimeMillis()
    val shot = java.io.File("../docs/shots/neue-builder.png").takeIf { it.isFile }?.readBytes()
    val deck = h.builder.deck
    fun name(id: CardId) = h.builder.index.byId(id)?.name
    fun counted(ids: List<CardId>) =
        ids.groupingBy { it }.eachCount().entries.mapNotNull { (id, n) -> name(id)?.let { "$n $it" } }.joinToString("\n")
    val main = deck.main.mapNotNull(::name).distinct()
    val sessionId = "studio-155"
    when (mode) {
        "attach" -> {
            ai.preview(
                AiSession(
                    id = sessionId, title = "Pictures", connection = "anthropic-demo",
                    turns = listOf(ChatTurn.user("Hi."), ChatTurn.assistant("Hello — what are we building today?")),
                    createdAt = now, updatedAt = now,
                ),
            )
            ai.draft = "Is this list any good against Snake-Eye?"
            shot?.let { bytes ->
                kotlinx.coroutines.runBlocking { Attachments.prepare(PickedFile("screenshot.png", bytes)) }
                    ?.let { a -> ai.previewAttached(listOf(a, a)) }
            }
        }
        "picture" -> {
            val image = shot?.let { ai.files.putImage(sessionId, it, "image/png", 1920, 1080) }
            val call = Part.ToolResult("t1", "resolve_cards", "{}", summary = "Read ${main.size} cards off the picture, 1 to check")
            ai.preview(
                AiSession(
                    id = sessionId, title = "A picture", connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("What deck is this? Build it for me.", images = listOfNotNull(image)),
                        ChatTurn(com.kaiharimoto.mastertool.core.ai.Role.USER, listOf(call)),
                        ChatTurn.assistant(
                            "It's a **Labrynth** list with a hand-trap package — here is what I read off the screenshot:\n\n" +
                                "```deck\nMain:\n${counted(deck.main)}\nExtra:\n${counted(deck.extra)}\nSide:\n${counted(deck.side)}\n```\n\n" +
                                "One card I read from its art alone; say if it is wrong and I'll fix it before building.",
                        ),
                    ),
                    createdAt = now, updatedAt = now,
                ),
            )
        }
        "visual" -> {
            val a = main.getOrElse(0) { "Arianna the Labrynth Servant" }
            val b = main.getOrElse(1) { "Labrynth Labyrinth" }
            val c = main.getOrElse(2) { "Big Welcome Labrynth" }
            val d = main.getOrElse(3) { "Welcome Labrynth" }
            val e = main.getOrElse(4) { "Lady Labrynth of the Silver Castle" }
            ai.preview(
                AiSession(
                    id = sessionId, title = "Lines", connection = "anthropic-demo",
                    turns = listOf(
                        ChatTurn.user("Show me your best line, the board it ends on, and what you'd change."),
                        ChatTurn.assistant(
                            "## The line\n\n```line\n1. [[$a]] — Normal Summon it; it searches the card that starts the chain.\n" +
                                "2. [[$b]] — Activate it; the field spell sets up the rest of the turn.\n" +
                                "3. [[$c]] — Set it; on their turn it summons from the deck.\n4. [[$d]] — The interruption: it answers their first play.\n```\n\n" +
                                "## Where it ends\n\n```board\nMonsters: $a, -, $e, -, -\nSpells/Traps: $c (set), $d (set), -, -, -\nField: $b\nHand: ${main.getOrElse(5) { a }}\nGY: $d\n```\n\n" +
                                "## What I'd change\n\n```compare\nOut:\n1 $e\nIn:\n1 $d\n```\n\nA second copy of [[$d]] opens more often than the boss it replaces.",
                        ),
                    ),
                    createdAt = now, updatedAt = now,
                ),
            )
        }
    }
}

/**
 * A turn's worth of moves on both sides of the studio's duel, through the same verbs a right-click
 * runs: the first cards of each hand played as they would be by default, an Extra Deck monster with a
 * material under it, a mill, a chain link with a target, life points paid, a ping.
 */
private fun studioDuelMoves(h: com.kaiharimoto.neue.NeueHolders, asked: String) {
    val d = h.duel
    fun state() = d.game!!.state
    d.act(DuelAction.Phase(DuelPhase.MAIN1), 0)
    for (seat in 0..1) {
        if (state().solo && seat == 1) break
        d.bottom = seat
        state().seats[seat].hand.take(3).forEach { uid -> d.verb(uid, DuelVerb.DEFAULT) }
        state().seats[seat].extra.firstOrNull()?.let { x ->
            if (d.verb(x, DuelVerb.SUMMON)) {
                state().seats[seat].hand.firstOrNull()?.let { m -> d.verb(m, DuelVerb.ATTACH, host = x) }
            }
        }
        d.act(state().seats[seat].deck.take(2).map { DuelAction.Move(it, Place.Pile(seat, PileKind.GY), how = "send") }, seat)
    }
    d.bottom = 0
    val theirs = state().onField().firstOrNull { state().cards[it]?.controller == 1 }
    val mine = state().onField().firstOrNull { state().cards[it]?.controller == 0 }
    if (theirs != null && mine != null) {
        d.act(DuelAction.ChainAdd(1, theirs, targets = listOf(mine)), 1)
        d.act(DuelAction.Ping(0, DuelAction.PING_WAIT, uid = theirs), 0)
    }
    d.act(DuelAction.Lp(1, delta = -1500), 1)
    d.act(DuelAction.Thinking(1, true), 1)
    d.act(DuelAction.Chat(0, asked), 0)
    // 1.0.79: a lock written down, a token with stats, and the other seat asking to move on.
    d.run("lock Synchro Monsters only from the Extra Deck")
    d.run("token sheep atk 0 def 0 def")
    d.bottom = 1
    d.run("bp")
    d.bottom = 0
}

/** `--ai=<mode>` with what goes with it, out of the shot's own method, which the JVM holds to 64 KB. */
private suspend fun studioAiOf(h: NeueHolders, map: Map<String, String>, clock: FrameClock) {
    map["ai"]?.let { mode ->
        val suggest = map["reader-suggest"]?.takeIf { it == "true" || it == "move" || File(it).isFile }
        studioAi(h, mode, map["ai-step"], map["book-sample"], map["reader-at"], suggest, map["reader-marks"])
    }
    // --recovered=<folder>: the originals sync kept of the guide open (book.json, notes.json), as a sync leaves them.
    map["recovered"]?.let { studioRecovered(h, File(it), clock) }
}

/** Originals in their own folder and one real sync with an empty place, which is what makes the reader offer them. */
private suspend fun studioRecovered(h: NeueHolders, from: File, clock: FrameClock) {
    val deckId = h.builder.deckId ?: "studio-lab"
    for (kind in listOf("book", "notes")) {
        val text = File(from, "$kind.json").readText()
        val hash = com.kaiharimoto.mastertool.core.sync.Sha256.hex(text)
        val leaf = GuideBook.path(deckId).substringAfterLast('/').removeSuffix("book.json") + "$kind.json"
        h.ai.files.write("guide-recovery/$leaf/$hash.json", text)
    }
    // The settings first, as the app reads them: what is changed before that is put back to what was stored.
    h.neue.start()
    var reads = 0
    while (!h.neue.ready && reads++ < 200) {
        clock.run(1)
        delay(25)
    }
    val place = java.nio.file.Files.createTempDirectory("neue-studio-sync").toFile()
    h.sync.update { it.copy(service = com.kaiharimoto.mastertool.core.sync.SyncPrefs.FOLDER, folder = place.path, auto = false) }
    h.neue.update { it.copy(touchIntroSeen = true) }
    // Read by the app as it opens, and by nothing in a shot; a sync waits for all three.
    if (!h.webs.loaded) h.webs.load()
    if (!h.prep.loaded) h.prep.load()
    h.sync.syncNow()
    var looks = 0
    while (h.sync.guideRecoveries(deckId).size < 2 && looks++ < 60) {
        // The sync waits for what the window reads as it opens.
        clock.run(1)
        delay(100)
    }
    println("[neue-studio] ${h.sync.guideRecoveries(deckId).size} recovered copies; ${h.sync.problem ?: "synced"}")
    h.neue.note = null
    // Written since, so no time of day is said.
    h.ai.bookChanged()
}

/**
 * The opening roll photographed (1.0.87, `--duel-dice`): real throws through the real holder, the frame clock run by
 * hand to the moment asked for. The throws are fixed drags, so every run takes the same picture.
 */
private suspend fun studioDice(h: NeueHolders, how: String, clock: FrameClock) {
    val d = h.duel
    d.bottom = 0
    val layout = d.tableLayout ?: return
    val stage = DiceStage(layout)
    val held = RESTING
    val near = DiceThrow.fromDrag(
        V3(6.5, 7.0), held, V3(13.0, -21.0), 3.0,
    )
    val far = DiceThrow.fromDrag(
        V3(13.0, 7.0), held, V3(-9.0, -19.0), -2.0,
    )
    when (how) {
        "held" -> {
            // Over the near field, a little turned in the hand.
            val at = stage.toTable(0, V3(9.0, 5.5, 0.0))
            val turn = Quat(0.93, 0.25, 0.2, 0.18).normalized()
            d.diceCarry = DiceCarry(0, at.x.toFloat(), at.y.toFloat(), held.map { (turn * it).normalized() })
            clock.run(4)
        }
        "flying" -> {
            d.throwDice(1, far)
            clock.run(240)
            d.throwDice(0, near)
            // A tenth of a second and a little: in the air, tumbling, before the first bounce.
            clock.run(diceFrames ?: 7)
        }
        "settled" -> {
            d.throwDice(0, near)
            clock.run(240)
        }
        // 1.1.9: thrown straight at the middle, so the dice come to rest where the opening roll's panel stands — drawn over it.
        "over" -> {
            d.throwDice(0, DiceThrow.fromDrag(V3(9.4, 7.0), held, V3(0.5, -27.0), 1.0))
            clock.run(diceFrames ?: 240)
        }
        "choose" -> {
            // The near seat first, as the seed was chosen for: it wins and chooses.
            d.throwDice(0, near)
            clock.run(30)
            d.throwDice(1, far)
            clock.run(260)
        }
        else -> clock.run(2)
    }
    println("[neue-studio] dice: $how · ${d.game?.state?.opening}")
}

/** The table's die and coin photographed (1.0.96, `--duel-chance`): fixed throws through the real holder. */
private suspend fun studioChance(h: NeueHolders, how: String, clock: FrameClock) {
    val d = h.duel
    d.bottom = 0
    val layout = d.tableLayout ?: return
    val stage = DiceStage(layout)
    when (how) {
        "held" -> {
            val at = stage.toTable(0, V3(6.0, 5.0, 0.0))
            d.chanceCarry = com.kaiharimoto.neue.duel.dice.ChanceCarry(0, false, at.x.toFloat(), at.y.toFloat(), Quat(0.93, 0.25, 0.2, 0.18).normalized())
            clock.run(4)
        }
        // 1.1.9: thrown across the middle — the near seat's die and the far seat's coin each landed on the other's field.
        "far" -> {
            d.throwChance(0, coin = false, toss = Toss.die(V3(9.0, 7.0), DIE_HOME, V3(1.5, -25.0), 3.0, DiceSim.ACROSS))
            d.throwChance(1, coin = true, toss = Toss.coin(V3(12.0, 7.0), Quat.IDENTITY, V3(-1.0, -38.0), -2.0, DiceSim.ACROSS))
            clock.run(420)
        }
        // 1.1.9: the near die lying out, picked up and carried — over its home ("home") or across the field ("carried").
        "home", "carried" -> {
            d.throwChance(0, coin = false, toss = Toss.die(V3(5.0, 6.5), DIE_HOME, V3(12.0, -16.0), 3.0, DiceSim.ACROSS))
            clock.run(420)
            val home = stage.home(0)
            val (x, y) = if (how == "home" && home != null) home.die else stage.toTable(0, V3(9.0, 3.0, 0.0)).let { it.x.toFloat() to it.y.toFloat() }
            d.chanceCarry = com.kaiharimoto.neue.duel.dice.ChanceCarry(0, false, x, y, Quat(0.93, 0.25, 0.2, 0.18).normalized())
            clock.run(4)
        }
        // 1.1.9: both thrown, then the near seat's put back by `stow` — the log's line, the pieces home.
        "stowed" -> {
            d.throwChance(0, coin = false, toss = Toss.die(V3(5.0, 6.5), DIE_HOME, V3(12.0, -16.0), 3.0, DiceSim.ACROSS))
            d.throwChance(0, coin = true, toss = Toss.coin(V3(4.0, 6.5), Quat.IDENTITY, V3(10.0, -12.0), -2.0, DiceSim.ACROSS))
            clock.run(420)
            println("[neue-studio] stow: ${d.run("stow")}")
            clock.run(4)
        }
        "flying" -> {
            val toss = Toss.coin(V3(5.0, 6.5), Quat.IDENTITY, V3(8.0, -14.0), 2.0)
            d.throwChance(0, coin = true, toss = toss)
            clock.run(diceFrames ?: 14)
            println("[neue-studio] chance in the air: ${d.chanceRolling}; run ${com.kaiharimoto.mastertool.core.duel.dice.TossRuns.of(com.kaiharimoto.mastertool.core.duel.dice.DiceSim.Shape.COIN, toss).duration}s; stamped ${d.game?.state?.chance?.firstOrNull()?.toss == toss}")
        }
        else -> {
            d.throwChance(0, coin = false, toss = Toss.die(V3(5.0, 6.5), DIE_HOME, V3(12.0, -16.0), 3.0))
            d.throwChance(0, coin = true, toss = Toss.coin(V3(4.0, 6.5), Quat.IDENTITY, V3(10.0, -12.0), -2.0))
            d.throwChance(1, coin = false)
            d.throwChance(1, coin = true)
            clock.run(420)
        }
    }
    println("[neue-studio] chance: $how · ${d.game?.state?.chance?.map { "${it.seat}:${if (it.coin) (if (it.heads) "heads" else "tails") else it.value}" }}")
}

/** `--duel-combos=true`: two combos kept with the near seat's deck, by the names of the cards it was dealt. */
private fun studioCombos(h: NeueHolders) {
    val s = h.duel.game?.state ?: return
    fun name(uid: Int) = h.duel.catalog.nameOf(s.cards.getValue(uid))
    val hand = s.seats[0].hand.map(::name)
    val away = s.seats[0].deck.map(::name).first { it !in hand }
    val lines = ComboBook(
        listOf(
            Combo("c1", "Opening line", "studio", hand.take(2), listOf("summon ${hand[0]} to m1", "set ${hand[1]} to s2", "end"), created = 1),
            Combo("c2", "Going second, into a full board", "studio", listOf(away), listOf("summon $away to m3"), created = 2),
        ),
    )
    runBlocking { h.duel.changeCombos("studio") { lines } }
}

/** `--duel-dice-frames=N`: how many frames into the near seat's throw a flying shot is taken. */
private var diceFrames: Int? = null

/**
 * The Shortcut window (Phase D §5¾) for `--duel-shortcut=which|pick|pick2|place|extra|target|order|declare`: the reserved
 * range's sample cards (`FxSamples`, the window's mockups' "Gatekeeper"), on a two-seat table — or a one-player table where
 * the use resolves at once (extra, order, declare) — the Shortcut started and answered up to the question to photograph.
 * Their facts stand over the pool's, so a name declared may be any card that exists.
 */
private fun studioShortcut(h: com.kaiharimoto.neue.NeueHolders, shot: String) {
    val d = h.duel
    val index = h.builder.index
    val samples = com.kaiharimoto.mastertool.core.duel.effects.FxSamples
    val U = com.kaiharimoto.mastertool.core.duel.effects.FxSamples.U
    val facts = com.kaiharimoto.mastertool.core.duel.effects.FxFacts(
        { code -> samples.facts[code] ?: index.byId(CardId(code))?.let { com.kaiharimoto.mastertool.core.duel.effects.FxFacts.of(it) } },
    )
    val names: (String) -> List<Int> = { w -> listOfNotNull(index.byName(w)?.id?.value) + samples.cards.filter { it.name.equals(w.trim(), ignoreCase = true) }.map { it.id.value } }
    val written = samples.written(names, facts)
    d.writtenEffects = { written }
    val solo = shot in setOf("extra", "order", "declare")
    h.neue.update { it.copy(duel = it.duel.copy(twoSided = !solo)) }
    d.game = samples.game(solo = solo)
    d.bottom = 0
    // The duel's catalog reads a card the pool does not hold off the written effects' facts.
    d.useIndex(index)
    val part = d.shortcutPart
    fun pick(vararg uids: Int) {
        val q = part.question?.decision as? com.kaiharimoto.mastertool.core.duel.effects.Decision.Cards ?: return
        uids.forEach { u -> q.among.indexOf(u).takeIf { it >= 0 }?.let(part::togglePick) }
    }

    when (shot) {
        "which" -> d.useShortcut(U.HERALD)
        // A two-seat table: the activation is a link the other seat may answer, and the summon is asked as it resolves.
        "pick" -> {
            d.useShortcut(U.HERALD, "call")
            d.resolveByShortcut(all = false)
            pick(U.VELL_GY)
        }
        "pick2" -> {
            d.useShortcut(U.HERALD, "rally")
            d.resolveByShortcut(all = false)
            pick(U.VELL_HAND, U.VELL_GY)
        }
        "place" -> {
            d.useShortcut(U.HERALD, "rally")
            d.resolveByShortcut(all = false)
            pick(U.VELL_HAND, U.VELL_GY)
            part.confirm()
            part.choosePosition(com.kaiharimoto.mastertool.core.board.CardPosition.FACE_UP_DEF)
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_3)
            part.choosePosition(com.kaiharimoto.mastertool.core.board.CardPosition.FACE_UP_ATK)
            part.cursor = 2
        }
        "extra" -> {
            d.useShortcut(U.GATE)
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_S3)
        }
        "target" -> {
            d.useShortcut(U.HERALD, "sweep")
            pick(U.SENTRY)
            d.openPile(1, PileKind.GY)
        }
        "order" -> {
            d.useShortcut(U.TOLL)
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_S3)
            pick(U.ECHO_DECK_1, U.ECHO_DECK_2)
            part.confirm()
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_YES)
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_YES)
        }
        "declare" -> {
            d.useShortcut(U.OATH)
            part.key(com.kaiharimoto.mastertool.core.input.DeskAction.SHORTCUT_S3)
            part.typed = "Gate"
        }
    }
    println("[neue-studio] shortcut $shot: ${part.question?.decision} · problem ${d.problem}")
}


/**
 * A sample ladder for the studio (E.4): every pair on its deals, each seat, the stronger player winning the share of
 * deals given — a picture of the section, never a measurement.
 */
private fun studioLadder(): LadderBook {
    val share = mapOf(
        LadderPair(LadderPlayers.FAST, LadderPlayers.GREEDY) to 0.85,
        LadderPair(LadderPlayers.BLANK_FAST, LadderPlayers.GREEDY) to 0.8,
        LadderPair(LadderPlayers.FAST, LadderPlayers.BLANK_FAST) to 0.6,
        LadderPair(LadderPlayers.STRONG, LadderPlayers.FAST, LadderSeeds.COUNT / 2) to 0.6,
        LadderPair(LadderPlayers.V1_FAST, LadderPlayers.FAST) to 0.65,
        LadderPair(LadderPlayers.V1_FAST, LadderPlayers.GREEDY) to 0.85,
    )
    var book = LadderBook()
    for (p in LadderPlayers.pairs) {
        val q = share.entries.firstOrNull { it.key.a == p.a && it.key.b == p.b }?.value ?: 0.5
        for (seed in LadderSeeds.all.take(p.seeds)) for (first in listOf(true, false)) {
            val players = if (first) listOf(p.a, p.b) else listOf(p.b, p.a)
            val strong = ((seed.n * 37 + if (first) 11 else 23) % 100) / 100.0 < q
            val winner = players.indexOf(if (strong) p.a else p.b)
            book = book.with(LadderGame(seed.n, players, winner, "lp", 6 + seed.n % 4, Bench.print, 0L))
        }
    }
    return book
}

/** The judgements the drills picture puts under the kept replay once it is saved (`--duel-review=drills`, F.3). */
private var studioDrills: List<Judged>? = null

/** The duel as the guest's seat is sent it over the network, its own view only (`--duel-net=guest`); [peer] is who hosts it. */
private fun studioGuest(h: NeueHolders, peer: String) {
    studioLinked(h)
    val g = h.duel.game!!
    val u = DuelHost.update(g, 1, 0, g.header.seed, h.duel.catalog)
    h.duel.role = Duels.NetRole.GUEST
    h.duel.remote = DuelMirror.game(u.view, g.header)
    h.duel.remoteLines = u.lines
    h.duel.remoteWaiting = 1
    h.duel.peer = peer
    h.duel.netStatus = "Playing $peer over the network"
    h.duel.bottom = 1
}

/** The other device is there, as far as the table's words go: with no network under it the peer would read as gone. */
private fun studioLinked(h: NeueHolders) {
    h.duel.network = object : TableNet by h.duel.network {
        override val linked: Boolean get() = true
    }
}

/** A table of two devices with no network under it (`--duel-net`): what its row and New duel say of it. */
private fun studioNet(h: NeueHolders, how: String, peer: String) {
    if (how == "guest") return studioGuest(h, peer)
    val d = h.duel
    d.role = if (how == "join") Duels.NetRole.GUEST else Duels.NetRole.HOST
    when (how) {
        "host" -> { d.netCode = "K7Q2-M9XA-3FBCP"; d.netStatus = "Waiting for someone to join"; d.setupOpen = true }
        "join" -> { d.netStatus = "Joining\u2026"; d.setupOpen = true }
        else -> {
            studioLinked(h)
            d.peer = peer
            d.netStatus = "Playing $peer over the network"
            val g = d.game!!
            d.game = g.copy(state = g.state.copy(window = ResponseWindow(0, 1, g.cursor - 1), proposal = null))
            if (how == "asked") d.takeBackAsked = 1
        }
    }
}

/** "Ai and combos" with Ai on (`--duel-ai`), its seat played by [player]. */
private fun studioAiDialog(h: NeueHolders, player: String) {
    h.neue.update { it.copy(ai = it.ai.copy(enabled = true), duel = it.duel.copy(aiPlayer = player)) }
    h.duel.combosOpen = true
}

/** The misplay finder's picture (F.1): a made-up review of the studio's replay, and for `library` a year of months. */
private fun studioReview(h: NeueHolders, g: DuelGame, at: Int, how: String) {
    val ds = Decisions.of(g)
    val marks = listOf(Mark.BLUNDER, null, Mark.MISTAKE, null, Mark.INACCURACY, null)
    val judged = ds.mapIndexed { k, d ->
        val m = marks[k % marks.size]
        Judged(
            d.at, d.seat, Provenance.PERSON,
            played = "End the turn", best = if (m == null) "End the turn" else "Battle Phase",
            line = if (m == null) emptyList() else listOf("Battle Phase", "Example Knight attacks directly", "End Phase"),
            drop = when (m) { Mark.BLUNDER -> 38.6; Mark.MISTAKE -> 11.2; Mark.INACCURACY -> 6.0; null -> 1.4 },
            mark = m?.name, worlds = 8,
        )
    }.let { js -> js.filter { it.at < at }.lastOrNull()?.let { last -> js.map { if (it.at == last.at) it.copy(mark = Mark.BLUNDER.name, drop = 38.6, best = "Battle Phase", line = listOf("Battle Phase", "Example Knight attacks directly", "End Phase")) else it } } ?: js }
    // teach: the far seat Ai's, with a deck of its own, so its misplays are lessons for that deck's playbook.
    val taught = if (how != "teach") judged else judged.map { it.copy(by = if (it.seat == 1) Provenance.AI else it.by, knows = "self", turn = 1, phase = "Main 1") }
    if (how == "teach") h.duel.replay = h.duel.replay!!.let { r ->
        r.copy(record = r.record.copy(header = r.record.header.copy(seats = r.record.header.seats.map { it.copy(deckId = "far", deckName = "Tin Harbour") })))
    }
    if (how == "teach") h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) }
    h.reviews.put(ReviewBook("studio", g.header.id, "search-v0", "Fast", 1_790_000_000_000, 1_790_000_000_000, taught))
    // drills (F.3, with --prep-demo): the replay kept in the library, its review under the kept replay's id, the Drills tab
    // turned to Your mistakes — each judged with the ways a drill chooses from.
    if (how == "drills") {
        h.duel.saveReplay("Studio duel")
        h.duel.replay = null
        val ways = listOf(Way("Battle Phase", 0.0), Way("End the turn", 38.6), Way("Set Welcome Labrynth", 3.4), Way("Normal Summon Arianna", 17.9))
        studioDrills = judged.map { it.copy(turn = 3, phase = "Main 1", ways = if (it.mark != null) ways else emptyList()) }
    }
    if (how == "library") {
        val month = 2_629_800_000L
        listOf(9 to 2, 14 to 4, 22 to 4, 18 to 2, 25 to 2, 31 to 2).forEachIndexed { k, (n, bad) ->
            val ds2 = List(n) { i -> Judged(i, 0, Provenance.PERSON, mark = if (i < bad) Mark.MISTAKE.name else null) }
            h.reviews.put(ReviewBook("old$k", played = 1_774_000_000_000 + k * month, decisions = ds2))
        }
        h.duel.saveReplay("Studio duel")
        h.duel.libraryOpen = true
    }
}

/** Who `--prep-demo`'s last games are against, a deck of no web: a made-up one with `--prep-names=made-up`, for the pictures the Rust rewrite keeps. */
private fun prepLoose(map: Map<String, String>): String = if (map["prep-names"] == "made-up") "Paper Comet" else "Snake-Eye Fire King"

/** Whose decklist it is, the same way. Out here because `neueMain` is at the JVM's limit for one method. */
private fun prepPlayer(map: Map<String, String>): String = if (map["prep-names"] == "made-up") "Robin Example" else "Kai Harimoto"

/**
 * Neue UI's studio flags (slices 2–4c): `--measure-open`, `--sweep`, `--open`, `--open-at`, `--point`. Their own function: with
 * main's `--perf` beside them, `neueMain`'s body passed the JVM's 64 KB method limit (the merge of checkpoint 2).
 */
private suspend fun neueUiShot(map: Map<String, String>, scene: ImageComposeScene, clock: FrameClock, h: NeueHolders, width: Int, height: Int, out: File, name: String) {
    // --gestures=right@x,y;drag@x,y>x,y;key@ctrl+z;move@x,y;rest@ms (the Rust rewrite's builder): kept, and the deck logged after
    // each step (GestureStudio). Here, not in neueMain, which is at the JVM's limit for one method.
    map["gestures"]?.let { GestureStudio.run(it, scene, clock, h, width, height) }
    // --companion=<script>: the Duel Companion worked by its words, its shots in --out (CompanionStudio).
    map["companion"]?.let { CompanionStudio.run(File(it), scene, clock, h, out) }
    // --measure-open=settings|dialog|menu (Neue UI, slice 2): the first frame after opening Settings from the builder,
    // a dialog (the delete confirmation) or a menu (Export's, over Settings), timed 9 times after one to warm; the
    // first (cold) and the median of the rest, and how many frames it took to fall idle (at most 40). Written as
    // <name>-open-<what>.json beside the picture.
    map["measure-open"]?.split(",")?.filter { it.isNotBlank() }?.forEach { what ->
        fun close() {
            h.neue.menu = null
            h.neue.confirmDelete = null
            if (what == "settings") h.neue.page = Page.BUILDER
        }
        fun open() {
            when (what) {
                "settings" -> h.neue.page = Page.SETTINGS
                "dialog" -> h.neue.confirmDelete = "studio" to "lab"
                "menu" -> h.neue.menu = MenuSpec(Offset(width * 0.45f, height * 0.3f), CardActions.exportMenu(h.builder, h.neue))
                else -> error("--measure-open=$what: settings, dialog or menu")
            }
        }
        if (what != "settings") { h.neue.page = Page.SETTINGS; clock.run(30) }
        val firsts = mutableListOf<Double>()
        val settles = mutableListOf<Int>()
        repeat(6) {
            close(); clock.run(20)
            open()
            firsts += clock.timed() / 1e6
            var n = 1
            while (scene.hasInvalidations() && n < 40) { clock.timed(); n++ }
            settles += n
        }
        val cold = firsts.first()
        val warm = firsts.drop(1).sorted()
        fun ms(x: Double) = "%.1f".format(java.util.Locale.ROOT, x)
        val json = "{\"name\":\"$name\",\"open\":\"$what\",\"coldMs\":${ms(cold)},\"medianMs\":${ms(warm[warm.size / 2])}," +
            "\"worstMs\":${ms(warm.last())},\"framesToIdle\":${settles.drop(1).sorted()[settles.size / 2 - 1]}}"
        File(out, "$name-open-$what.json").writeText(json + "\n")
        println("[neue-studio] opened $what: $json")
        close(); h.neue.page = Page.SETTINGS
        clock.run(20)
    }
    // --sweep=true (Neue UI, slice 2): the pointer swept across the page in 8 px steps, row after row, as a mouse
    // crosses it; after each move, whether the window asks for a frame (each one is the window repainted) and
    // whether the cursor's target changed. The cursor's budget (`docs/neue-ui/CURSOR.md`): no frame for a move that
    // stays on its target, one for a target entered. Written as <name>-sweep.json.
    if (map["sweep"] == "true") {
        // --cursor=system: as where the platform shows the triangle as its own pointer (the app draws the caption
        // alone); --cursor=drawn: as where it cannot (the app draws the pointer too, in its own layer).
        map["cursor"]?.let { h.cursor.drawsTriangle = it != "system" }
        var moves = 0
        var asked = 0
        var changes = 0
        var entered = 0
        var lastTarget: Any? = h.cursor.debugTarget()
        val waiters = sortedMapOf<String, Int>()
        val cursorBefore = h.cursor.framesAsked
        var last: Any? = h.cursor.debugResolve()
        clock.run(10)
        val rows = (map["sweep-rows"] ?: "4").toInt()
        for (r in 0 until rows) {
            val y = height * (0.08f + 0.84f * r / (rows - 1).coerceAtLeast(1))
            val xs = generateSequence(8f) { it + 8f }.takeWhile { it < width - 8f }.toList()
            for (x in if (r % 2 == 0) xs else xs.reversed()) {
                scene.sendPointerEvent(PointerEventType.Move, Offset(x, y))
                moves++
                val now = h.cursor.debugResolve()
                if (now != last) { changes++; last = now }
                val target = h.cursor.debugTarget()
                if (target !== lastTarget) { entered++; lastTarget = target }
                // A frame the window would draw (FrameAskers.wantsFrame: not a coroutine waking from a delay), and who
                // waited for it: the cursor's own are counted by the cursor (NeueCursor.framesAsked).
                if (scene.hasInvalidations() && (FrameAskers.wantsFrame(scene) ?: true)) {
                    asked++
                    FrameAskers.of(scene).ifEmpty { listOf("no frame waiter: state read in a draw or a layout") }.forEach { waiters.merge(it, 1, Int::plus) }
                    clock.timed()
                }
            }
        }
        val cursorFrames = h.cursor.framesAsked - cursorBefore
        val who = waiters.entries.sortedByDescending { it.value }.take(6).joinToString(",") { (k, v) -> "\"" + k.replace("\"", "'") + "\":" + v }
        val json = "{\"name\":\"$name\",\"cursor\":\"${if (h.cursor.drawsTriangle) "drawn" else "system"}\",\"moves\":$moves,\"framesAsked\":$asked," +
            "\"cursorFrames\":$cursorFrames,\"cursorChanges\":$changes,\"targetsEntered\":$entered,\"waiters\":{$who}}"
        File(out, "$name-sweep.json").writeText(json + "\n")
        println("[neue-studio] swept: $json")
        scene.sendPointerEvent(PointerEventType.Exit, Offset(-1f, -1f))
        clock.run(10)
    }
    // --open=menu|dialog (Neue UI, slice 2): Export's menu over the page, or the delete confirmation, left open for the picture.
    // --open-at=x,y (fractions): where the menu opens, to put it over the densest words of a page.
    val openAt = map["open-at"]?.split(",")?.map { it.toFloat() }?.let { (fx, fy) -> Offset(fx * width, fy * height) } ?: Offset(width * 0.45f, height * 0.3f)
    when (map["open"]) {
        "menu" -> { h.neue.menu = MenuSpec(openAt, CardActions.exportMenu(h.builder, h.neue)); clock.run(10) }
        "dialog" -> { h.neue.confirmDelete = "studio" to "lab"; clock.run(20) }
        // Slice 5's dialogs, each as the app opens it: the deck as QR codes, its versions (with --save=true, so it has an
        // id), the group set renamed, Heavy Swarm's journal.
        "qr" -> { CardActions.showQr(h.builder.deckName, h.builder.document(), emptyList(), h.neue); clock.run(30) }
        "versions" -> { h.builder.deckId?.let { h.neue.versionsOf = it to h.builder.deckName }; clock.run(90) }
        "rename-set" -> { h.neue.renamingSet = h.builder.groupSets.current.id; clock.run(20) }
        "journal" -> { h.swarm.journalOpen = true; clock.run(60) }
        "replays" -> { h.ai.replays.open = true; clock.run(60) }
        // Heavy Swarm's start on the builder's deck (with --save=true, so it has an id).
        "swarm-start" -> { h.builder.deckId?.let { h.swarm.startDeck = it }; clock.run(60) }
        // The seminars: their start (with --save=true, so the deck can be recorded) and their list.
        "seminar-start" -> { h.seminars.asking = true; clock.run(40) }
        "seminars" -> { h.seminars.listOpen = true; clock.run(60) }
        // The Duel page's New duel and Ai and combos (with --page=duel), Shootout's hands behind a number (with
        // --shootout=demo), the Mapper's Compare with… before a run (with --mapper=demo), and Save as puzzle (with --duel=two).
        "duel-setup" -> { h.duel.setupOpen = true; clock.run(40) }
        "duel-ai" -> { h.duel.combosOpen = true; clock.run(40) }
        "trials" -> { h.shootout.behind = com.kaiharimoto.mastertool.core.shootout.bench.Behind.All; clock.run(60) }
        "compare" -> { h.mapper.comparing = true; clock.run(60) }
        "save-puzzle" -> { h.puzzles.saving = true; clock.run(30) }
    }
    // --point=x,y (fractions): the pointer there at the end, for the cursor and its caption in the picture.
    map["point"]?.let { spec ->
        val (fx, fy) = spec.split(",").map { it.toFloat() }
        scene.sendPointerEvent(PointerEventType.Move, Offset(fx * width, fy * height))
        clock.run(4)
        println("[neue-studio] pointer at $spec: ${h.cursor.debugResolve()} ${h.cursor.pointer}")
    }
}

/**
 * The form, the panes out, who is the assistant and the library, before a page is chosen. A function of its own because
 * [neueMain]'s is as long as the JVM lets a method be: the next flag goes here too.
 */
private suspend fun whoAndWhat(h: NeueHolders, deps: AppDependencies, map: Map<String, String>) {
    // --form=phone: Neue as a phone draws itself (v1.3.5), whatever the desk is.
    if (map["form"] == "phone") {
        h.neue.formOverride = FormFactor.PHONE
        h.neue.form = FormFactor.PHONE
    }
    // --layer=pool|column: a builder pane out over the deck as a layer (LAYOUT.md §2), at a width that makes it one
    // (--width=900 puts both panes in layers).
    when (map["layer"]) {
        "pool" -> h.neue.poolOut = true
        "column" -> h.neue.columnOut = true
    }
    // --scene-foil=true|holo|classic: the made-up scene with the foil on its faces, which is off there unless asked for;
    // --foil-names=foil|outline|printed: how a card's name is drawn.
    map["scene-foil"]?.let { v -> h.neue.update { it.copy(foil = if (v == "true") Foils.HOLO else v) } }
    map["foil-names"]?.let { v -> h.neue.update { it.copy(foilNames = v) } }
    // --phone-cards=compact|standard|large: a phone's enlarged cards.
    map["phone-cards"]?.let { size -> h.neue.phoneCardSize = PhoneCardSize.valueOf(size.uppercase()) }
    // --persona=chessy: Chessy in Ai's place (her face wherever Ai's is)
    map["persona"]?.let { p -> h.neue.update { it.copy(ai = it.ai.copy(persona = p)) } }
    // --logo=ai|basic: the stored logo field, no longer read since 2026-12-08 (NEUE-UI §16: the corner has no logo and
    // the app's icon is Ai's); --ai-off=true: Ai disabled, so every trace of Ai hidden.
    map["logo"]?.let { v -> h.neue.update { it.copy(logo = v) } }
    if (map["ai-off"] == "true") h.neue.update { it.copy(ai = it.ai.copy(enabled = false)) }
    // --touch=true: a tablet's touch idioms on the desk (a finger's switches, hints that say tap).
    map["touch"]?.let { h.neue.touchOverride = it == "true" }
    // --library=empty: no saved deck, and Auto save off so there stays none. The scene's deck is a changed one, which Auto
    // save has written by the time the first frames are drawn.
    if (map["library"] == "empty") {
        h.neue.update { it.copy(autoSave = false) }
        deps.deckRepository.all().forEach { deps.deckRepository.delete(it.entry.id) }
    }
}
