package com.kaiharimoto.neue.mapper

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.effects.goldfish.GoldfishWords
import com.kaiharimoto.mastertool.core.duel.mapper.BoardCards
import com.kaiharimoto.mastertool.core.duel.mapper.BoardEntry
import com.kaiharimoto.mastertool.core.duel.mapper.BoardPreset
import com.kaiharimoto.mastertool.core.duel.mapper.BoardQuery
import com.kaiharimoto.mastertool.core.duel.mapper.BoardTraits
import com.kaiharimoto.mastertool.core.duel.mapper.MapLine
import com.kaiharimoto.mastertool.core.duel.mapper.MapperLines
import com.kaiharimoto.mastertool.core.duel.mapper.MapperView
import com.kaiharimoto.mastertool.core.duel.mapper.MapperView.Moment
import com.kaiharimoto.mastertool.core.duel.mapper.MapperWords
import com.kaiharimoto.mastertool.core.duel.mapper.StarterTable
import com.kaiharimoto.mastertool.core.duel.mapper.train.TrainState
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.model.BanStatus
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.Note
import com.kaiharimoto.neue.Page
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.builder.TapSurface
import com.kaiharimoto.neue.builder.surfaceTaps
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.FocusMark
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.effects.goldfishDeck
import com.kaiharimoto.neue.effects.goldfishKit
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Amount
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.EmptyState
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.NuDialog
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.pages.EndsOrLines
import com.kaiharimoto.neue.pages.PageHeader
import com.kaiharimoto.neue.shootout.lyingDown
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuGrid
import kotlin.math.max

/** Before any board, there is nothing to map again. */
private val UNMAPPED = setOf(Moment.NO_DECK, Moment.LOADING, Moment.UNREADABLE, Moment.FIRST_RUN)

/** The page's width under which its tabs and its turns stand on the page and not in the bar. */
private val BAR_ROOM = 1080.dp

/** The page's width, in dp, under which its panes are not one beside another. */
private val PANES_ROOM = 840.dp

/**
 * 10 Gameplay Mapper (Phase M step M1, `docs/phases/M.md` §6; kai: "it would find optimized endboards from a library that
 * it found during runs … a range of boards based on what the user wants like a filter system with adjustable weights"):
 * the open deck's board library going first or second, chosen by the person's filters and weights — nothing ranks a board
 * in advance — with the boards nothing beats marked and each board's share of dealt hands; the inspector reads a board in
 * full and plays any of its lines on the Duel page. The Starters tab is the starter table: every engine card and pair, what
 * it reaches, how often it is opened.
 *
 * **The design run** (M.md §6½, kai: "information hierarchy, density control, and layouts … smart and adaptive … intuitive
 * to the user of what they're looking at"): the page leads with what the moment needs ([MapperView.Moment]: the two runs
 * before any board, the count once before any share, the library after), asks what the board should do in one press
 * ([MapperView.ASKS], the weights folded behind them), draws the library at three densities and in sections named by what
 * their boards share, and opens the inspector only for a board chosen.
 *
 * Runs (dealt hands, the starter table) are the holder's ([Mappers]), off the frame thread, with their progress and Stop.
 * Master UI throughout: paper and ink, the cards the only colour, and nothing moves but them.
 */
@Composable
fun MapperPage(h: NeueHolders) {
    val m = h.mapper
    LaunchedEffect(h.builder.deckId, h.decksReload) { m.open(h.builder.deckId) }
    LaunchedEffect(Unit) { if (!h.effects.loaded) h.effects.reloadNow() }
    // A phone, and an upright tablet or a narrow window: no room for a pane beside another, so what is chosen opens over the list.
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val phone = LocalPhone.current || maxWidth < PANES_ROOM
        SideEffect {
            m.narrow = phone
            if (!phone) m.inspecting = false
        }
        val moment = moment(h)
        // On a phone lying down the page's own lines and a tab's took all of its height, and no board or starter had a row (B1250):
        // the page scrolls there, and what a tab lists under them is as high as the page.
        val lying = lyingDown(h)
        val high = maxHeight
        val lists = when (m.tab) {
            MapperTab.LIBRARY -> moment !in UNMAPPED
            MapperTab.STARTERS -> m.side.starters != null && (moment == Moment.FIRST_RUN || moment !in UNMAPPED)
            else -> false
        }
        val room = high.takeIf { lying }
        Column(Modifier.fillMaxSize().let { if (lying) it.verticalScroll(rememberScrollState()) else it }) {
            PageHeader(numeral = 10, title = "Gameplay Mapper", subtitle = subtitle(h), barRoom = BAR_ROOM) { HeaderActions(h, phone) }
            // Puzzles are positions, not the deck's boards: no deck's runs over them.
            if (m.tab != MapperTab.PUZZLES && m.tab != MapperTab.TRAINING) RunLine(h, phone, moment)
            Box((if (!lying) Modifier.weight(1f) else if (lists) Modifier else Modifier.height(high)).fillMaxWidth()) {
                if (m.tab == MapperTab.PUZZLES) PuzzlesTab(h, phone) else if (m.tab == MapperTab.TRAINING) TrainingTab(h, phone) else when (moment) {
                    Moment.NO_DECK -> EmptyState("Nothing to map yet.", "Save the deck first: its boards are kept with it.") {
                        Action("Save the deck", { h.builder.save { h.decksReload++ } }, Modifier.flushStart(), primary = true, goes = true)
                    }
                    Moment.LOADING -> Working("Reading the deck's boards", modifier = Modifier.padding(32.dp))
                    Moment.UNREADABLE -> EmptyState(
                        "This deck's boards could not be read.",
                        "${m.side.unreadable.joinToString()} was written by a newer version: update the app to read it. Nothing is written over it.",
                    )
                    Moment.FIRST_RUN -> if (m.tab == MapperTab.STARTERS && m.side.starters != null) StartersTab(h, phone, room) else FirstRun(h, phone)
                    else -> when (m.tab) {
                        MapperTab.LIBRARY -> LibraryTab(h, phone, moment, room)
                        MapperTab.STARTERS -> StartersTab(h, phone, room)
                        MapperTab.STRESS -> StressTab(h, phone)
                        MapperTab.PUZZLES -> PuzzlesTab(h, phone)
                        MapperTab.TRAINING -> TrainingTab(h, phone)
                    }
                }
            }
        }
        CompareDialog(h)
        RatioDialog(h)
        // Over the page: in its column it had only what the page's head left, and on a phone lying down no room for its runs.
        if (phone && m.runSettings && m.tab != MapperTab.PUZZLES && m.tab != MapperTab.TRAINING && moment !in UNMAPPED) MapAgain(h)
        if (phone && m.inspecting) {
            val e = m.selected?.let { m.side.library.byKey[it] }
            val row = m.starter?.let { s -> m.starterRows().firstOrNull { it.cards == s } }
            when {
                m.tab == MapperTab.LIBRARY && e != null -> NuDialog("The board", { m.inspecting = false }) { BoardInspector(h, e) }
                m.tab == MapperTab.STARTERS && row != null -> NuDialog("The starter", { m.inspecting = false }) { StarterInspector(h, row) }
                else -> m.inspecting = false
            }
        }
    }
}

/** Where the person is on this page: what it leads with. */
private fun moment(h: NeueHolders): Moment {
    val m = h.mapper
    return MapperView.moment(
        hasDeck = h.builder.deckId != null,
        loaded = m.loaded,
        unreadable = m.side.unreadable.isNotEmpty(),
        boards = m.side.library.boards.size,
        counted = m.counted != null,
    )
}

private fun subtitle(h: NeueHolders): String {
    val m = h.mapper
    if (m.tab == MapperTab.PUZZLES) return h.puzzles.puzzles.size.let { "$it puzzle${if (it == 1) "" else "s"}" }
    if (m.tab == MapperTab.TRAINING) return trainingSubtitle(h)
    val lib = m.side.library
    val parts = mutableListOf(h.builder.deckName.ifBlank { "No deck" }, if (m.first) "Going first" else "Going second")
    if (m.loaded) {
        parts += "${GoldfishWords.count(lib.live.size)} boards"
        val stale = lib.boards.size - lib.live.size
        if (stale > 0) parts += "$stale stale"
        m.counted?.let { parts += "${GoldfishWords.count(it.hands)} hands counted" }
    }
    return parts.joinToString(" · ")
}

/** A key's chord as the table writes it, else [fallback]. */
private fun keyOf(action: DeskAction, fallback: String) = DeskShortcuts.chordFor(action)?.let(DeskShortcuts::kbd) ?: fallback

@Composable
private fun KeyCap(text: String) {
    if (!LocalPhone.current) Keys(text)
}

/** Library | Starters, and going first | second. */
@Composable
private fun HeaderActions(h: NeueHolders, phone: Boolean) {
    val m = h.mapper
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Choice.row(m.tab, MapperTab.shown(MapperTrainer.possible), { it.words }, { m.tab = it })
        KeyCap(
            "${keyOf(DeskAction.MAPPER_LIBRARY, "L")} ${keyOf(DeskAction.MAPPER_STARTERS, "S")} ${keyOf(DeskAction.MAPPER_STRESS, "T")} ${keyOf(DeskAction.MAPPER_PUZZLES, "P")}" +
                if (MapperTrainer.possible) " ${keyOf(DeskAction.MAPPER_TRAINING, "N")}" else "",
        )
    }
    if (m.tab != MapperTab.PUZZLES && m.tab != MapperTab.TRAINING) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
        Choice.row(m.first, listOf(true, false), { if (it) "Going first" else "Going second" }, { side(h, it) })
        KeyCap(keyOf(DeskAction.MAPPER_SIDE, "G"))
    }
}

/** The other side's library on screen: the board and starter chosen belong to one side. */
private fun side(h: NeueHolders, first: Boolean) {
    val m = h.mapper
    if (m.first == first) return
    m.first = first
    m.selected = null
    m.starter = null
    m.only = null
}

// ---- runs -------------------------------------------------------------------------------------------------------

/**
 * The runs, as the moment needs them: while one runs, its progress and Stop; before any board, nothing here (the page
 * itself is the two runs, [FirstRun]); after, one quiet line — what the library was counted from, and Map hands and Map
 * the starters beside it, the hands and seed folded away. What the last run said stays under it until dismissed.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RunLine(h: NeueHolders, phone: Boolean, moment: Moment) {
    val m = h.mapper
    val pad = if (phone) 16.dp else 32.dp
    val running = m.running
    val quiet = running == null && moment in UNMAPPED
    if (quiet && m.said == null) return
    Column(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        if (running != null) {
            val p = m.progress
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                // Progress in words and a figure (§6.15): what runs, how far, how long.
                val words = buildString {
                    append(running.kind.words)
                    if (!running.first) append(" going second")
                    if (p != null && p.total > 0) append(": ${GoldfishWords.count(p.done)} of ${GoldfishWords.count(p.total)}")
                    if (p != null && p.ms >= 1000) append(" · ${p.ms / 1000} s")
                }
                Words(words, Modifier.weight(1f), maxLines = 2)
                Action("Stop", m::stop)
                KeyCap(keyOf(DeskAction.MAPPER_STOP, "Ctrl ."))
            }
        } else if (!quiet) {
            val why = remember(h.builder.deck, h.effects.loaded, h.effects.revision, m.loaded, m.first, m.side, m.running) { refusal(h) }
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                Words(countedFrom(h), Modifier.weight(1f), maxLines = 1)
                if (phone) {
                    Action("Map again", { m.runSettings = true }, opens = true)
                } else {
                    Action(if (m.runSettings) "Hide hands and seed" else "Hands and seed", { m.runSettings = !m.runSettings })
                    Action("Map hands", { runHands(h) }, enabled = why == null, reason = why)
                    KeyCap(keyOf(DeskAction.MAPPER_RUN, "R"))
                    Action("Map the starters", { runStarters(h) }, enabled = why == null, reason = why)
                    KeyCap(keyOf(DeskAction.MAPPER_RUN_STARTERS, "Shift R"))
                }
            }
            if (!phone && m.runSettings) RunSettings(h, phone)
        }
        m.said?.let { said ->
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Words(said, Modifier.weight(1f, fill = false), maxLines = 3)
                Action("Dismiss", { m.said = null })
            }
        }
    }
    Space(height = NuGrid.line / 2)
}

/** A phone's way to map again (board 04): hands and seed in the form, the two runs in the footer, the primary last. */
@Composable
private fun MapAgain(h: NeueHolders) {
    val m = h.mapper
    val why = remember(h.builder.deck, h.effects.loaded, h.effects.revision, m.loaded, m.first, m.side, m.running) { refusal(h) }
    NuDialog(
        "Map again", { m.runSettings = false },
        footer = {
            Action("Map the starters", { runStarters(h); m.runSettings = false }, enabled = why == null, reason = why)
            Action("Map hands", { runHands(h); m.runSettings = false }, primary = true, enabled = why == null, reason = why)
        },
    ) { RunSettings(h, phone = true) }
}

/** What the library on screen was counted from, in a line: "Counted from 500 hands dealt with seed 1". */
private fun countedFrom(h: NeueHolders): String {
    val m = h.mapper
    val run = m.counted
    return if (run == null) "${GoldfishWords.count(m.side.library.live.size)} boards found by the starter table and earlier runs"
    else "Counted from ${GoldfishWords.count(run.hands)} hands dealt with seed ${run.seed}" +
        if (run.incomplete > 0) " · ${GoldfishWords.count(run.incomplete)} not searched to the end, so each share is at least what it says" else ""
}

/** How many hands, the seed and Re-roll. */
@Composable
private fun RunSettings(h: NeueHolders, phone: Boolean) {
    val m = h.mapper
    val default = if (h.neue.phone) Mappers.PHONE_HANDS else Mappers.DESK_HANDS
    // Two typed values, each named over its field (§6.5 B), and Re-roll on their foot line.
    Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(NuGrid.gutter)) {
        Field(m.handsText ?: default.toString(), { t -> m.handsText = t.filter(Char::isDigit).take(5) }, Modifier.width(72.dp), label = "Hands")
        Field(m.seedText, { t -> m.seedText = t.filter { it.isDigit() || it == '-' }.take(18) }, Modifier.width(if (phone) 88.dp else 120.dp), label = "Seed")
        Action("Re-roll", { m.reroll() })
    }
}

private fun refusal(h: NeueHolders): String? {
    val m = h.mapper
    if (!h.effects.loaded) return "Reading the written effects"
    return m.refusal(h.goldfishDeck(), h.goldfishKit(), m.first)
}

internal fun runHands(h: NeueHolders) {
    val m = h.mapper
    if (m.busy || !h.effects.loaded) return
    val phone = h.neue.phone
    m.startHands(h.goldfishDeck(), h.goldfishKit(), m.hands(if (phone) Mappers.PHONE_HANDS else Mappers.DESK_HANDS))
}

internal fun runStarters(h: NeueHolders) {
    val m = h.mapper
    if (m.busy || !h.effects.loaded) return
    m.startStarters(h.goldfishDeck(), h.goldfishKit())
}

/**
 * Before any board: the page is the two runs, in the order that answers most soonest — the starters (what each engine
 * card makes, alone and with a partner), then dealt hands (how often the deck gets there) — each saying what it answers.
 */
@Composable
private fun FirstRun(h: NeueHolders, phone: Boolean) {
    val m = h.mapper
    val why = remember(h.builder.deck, h.effects.loaded, h.effects.revision, m.loaded, m.first, m.side, m.running) { refusal(h) }
    val side = if (m.first) "going first" else "going second"
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(horizontal = if (phone) 16.dp else 32.dp, vertical = if (phone) 20.dp else 40.dp),
        verticalArrangement = Arrangement.spacedBy(20.dp),
    ) {
        Title("What can this deck make $side?", Modifier.widthIn(max = 720.dp), maxLines = 3)
        Words(
            "Two runs answer it, and both are kept with the deck. Only cards with written effects play: the Effects app on the World page writes them.",
            Modifier.widthIn(max = 640.dp),
        )
        Column(Modifier.widthIn(max = 720.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
            StepBox(1, "Map the starters", "Every engine card alone, then every pair: the boards each makes, and what two make that neither makes alone. Quick, and the first boards in the library.") {
                Action("Map the starters", { runStarters(h) }, primary = true, enabled = why == null && !m.busy, reason = why ?: "A run is going")
                KeyCap(keyOf(DeskAction.MAPPER_RUN_STARTERS, "Shift R"))
            }
            StepBox(2, "Map dealt hands", "Deal hands and map each one: how often the deck reaches each kind of board, the share every board is shown with.") {
                Action("Map hands", { runHands(h) }, enabled = why == null && !m.busy, reason = why ?: "A run is going")
                KeyCap(keyOf(DeskAction.MAPPER_RUN, "R"))
                if (!phone) RunSettings(h, phone)
            }
            if (phone) RunSettings(h, phone)
        }
        if (why != null) Words(why, quiet = true)
    }
}

/** One numbered step: its numeral in the module before its words, what it is, what it answers, its buttons. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun StepBox(n: Int, title: String, line: String, actions: @Composable () -> Unit) {
    Row(Modifier.fillMaxWidth().padding(16.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        Label(n.toString().padStart(2, '0'), quiet = true)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(title)
            Words(line)
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                actions()
            }
        }
    }
}

// ---- the library --------------------------------------------------------------------------------------------------

/**
 * The library: what to ask of a board and how to see the answer over it, the boards in sections, and — only for a board
 * chosen — the inspector beside them. The weights, bounds and card rules stand on the left only while asked for ([Mappers.tuning]).
 * [high]: how high the boards are where the page scrolls, on a phone lying down.
 */
@Composable
private fun LibraryTab(h: NeueHolders, phone: Boolean, moment: Moment, high: Dp?) {
    val m = h.mapper
    val lib = m.side.library
    val boards = m.ordered()
    if (phone) {
        Column(Modifier.fillMaxSize()) {
            AskBar(h, phone = true, boards.size)
            if (moment == Moment.UNCOUNTED) UncountedNote(h, phone = true) else DepthStrip(h, phone = true)
            Boards(h, boards, phone = true, if (high != null) Modifier.height(high) else Modifier.weight(1f))
        }
        if (m.tuning) NuDialog("Weights and filters", { m.tuning = false }) { QueryPanel(h, Modifier.fillMaxWidth()) }
        return
    }
    // Panes are known by what they hold and stand a gutter apart (§6.13): no rule between them.
    Row(Modifier.fillMaxSize()) {
        if (m.tuning) {
            QueryPanel(h, Modifier.width(280.dp).fillMaxHeight())
            Space(width = NuGrid.gutter)
        }
        Column(Modifier.weight(1f).fillMaxHeight()) {
            AskBar(h, phone = false, boards.size)
            if (moment == Moment.UNCOUNTED) UncountedNote(h, phone = false) else DepthStrip(h, phone = false)
            Boards(h, boards, phone = false, Modifier.weight(1f))
        }
        val e = m.selected?.let { lib.byKey[it] }
        if (e != null) {
            Space(width = NuGrid.gutter)
            Box(Modifier.width(380.dp).fillMaxHeight()) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp)) { BoardInspector(h, e) }
            }
        }
    }
}

/** Once, over the library, while no dealt hands were counted on it: every share waits on that one run. */
@Composable
private fun UncountedNote(h: NeueHolders, phone: Boolean) {
    Row(
        // A note in words over the library, no box round it (Neue UI).
        Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Words("How often each board is made waits on dealt hands: the starter table found them, a run of hands counts them.", Modifier.weight(1f))
        if (!phone) Action("Map hands", { runHands(h) }, primary = true)
    }
}

/**
 * What to ask of a board, in one press ([MapperView.ASKS], or "Your own" once the weights are moved), and how to see the
 * answer: the count, the order and the density, each with its key.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun AskBar(h: NeueHolders, phone: Boolean, count: Int) {
    val m = h.mapper
    val q = m.query
    val asked = MapperView.askOf(q.weights)
    val pad = if (phone) 16.dp else 24.dp
    Column(Modifier.fillMaxWidth().padding(horizontal = pad, vertical = 10.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
        // The asks are one choice (§6.5 A): the one in force in Medium, the rest quiet, each saying what it weighs.
        val asks: @Composable () -> Unit = {
            Label("Lead with")
            MapperView.ASKS.forEach { a -> key(a.id) { Action(a.name, { m.ask(a) }, toggled = asked?.id == a.id, caption = askWords(a)) } }
            Action(if (asked == null) "Your own: ${yourOwn(q)}" else "Your own", { m.tuning = true }, toggled = asked == null, caption = "Set the weights yourself")
        }
        if (phone) {
            Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalAlignment = Alignment.CenterVertically) { asks() }
        } else {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp), itemVerticalAlignment = Alignment.CenterVertically) {
                asks()
                Spacer(Modifier.width(6.dp))
                Action("Weights and filters", { m.tuning = !m.tuning }, toggled = m.tuning)
                KeyCap(keyOf(DeskAction.MAPPER_TUNE, "W"))
            }
        }
        // What narrows the library, each in Medium and a press that takes it off: the reader always sees it.
        FlowRow(horizontalArrangement = Arrangement.spacedBy(10.dp), verticalArrangement = Arrangement.spacedBy(8.dp), itemVerticalAlignment = Alignment.CenterVertically) {
            Words(countWords(h, count), maxLines = 1)
            m.only?.let { only -> Action(only.words, { m.only = null }, toggled = true, caption = "Show every board") }
            narrowings(h).forEach { (words, off) -> Action(words, off, toggled = true, caption = "Take off") }
            if (phone) {
                Action("Weights and filters", { m.tuning = true }, opens = true)
            }
        }
        if (phone) {
            Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Choice.menu(m.order, MapperView.Order.entries, { it.words }, { m.order = it }, Modifier.weight(1f), name = "order")
                Choice.row(m.show(count, phone = true), listOf(MapperShow.OVERVIEW, MapperShow.CARDS), { it.words }, { m.chosenShow = it })
            }
        } else {
            // Beside a board's own pane there is no room for both: the ways to show them had no width (B953).
            EndsOrLines(8.dp, start = {
                Label("Order")
                Choice.row(m.order, MapperView.Order.entries, { it.words }, { m.order = it })
                KeyCap(keyOf(DeskAction.MAPPER_ORDER, "O"))
            }) {
                Label("Show")
                Choice.row(m.show(count, phone = false), MapperShow.entries, { it.words }, { m.chosenShow = it })
                KeyCap("${keyOf(DeskAction.MAPPER_DENSER, "-")} ${keyOf(DeskAction.MAPPER_LOOSER, "=")}")
            }
        }
    }
    Space(height = NuGrid.line / 2)
}

/** The weights on screen in a few words, for the "Your own" chip: "negates ×2, kept in hand ×0.5". */
private fun yourOwn(q: BoardPreset): String =
    q.weights.filterValues { it != 0.0 }.entries.sortedByDescending { kotlin.math.abs(it.value) }.take(2)
        .joinToString(", ") { (k, w) -> "${MapperView.label(k, 2)} ×${trim(kotlin.math.abs(w))}${if (w < 0) " less" else ""}" }
        .ifEmpty { "nothing asked" }

/** What an ask weighs, for its caption. */
private fun askWords(a: BoardPreset): String =
    a.weights.entries.sortedByDescending { it.value }.joinToString(", ") { (k, w) -> "${MapperView.label(k, 2)} ×${trim(w)}" }

/** "27 boards · 2 unbeaten", with stale and hidden boards said. */
private fun countWords(h: NeueHolders, count: Int): String {
    val m = h.mapper
    val lib = m.side.library
    val front = m.ranked().count { it.front }
    val hidden = lib.boards.size - count
    return buildString {
        append(GoldfishWords.count(count)).append(if (count == 1) " board" else " boards")
        if (front > 0) append(" · ").append(front).append(" unbeaten")
        if (hidden > 0) append(" · ").append(GoldfishWords.count(hidden)).append(" left out")
    }
}

/** The bounds and card rules on screen, each a chip and its way off: the reader always sees what narrows the library. */
private fun narrowings(h: NeueHolders): List<Pair<String, () -> Unit>> {
    val m = h.mapper
    val q = m.query
    return q.filters.map { f ->
        val words = buildString {
            if (f.min != null) append("At least ${MapperView.unit(f.head, f.min!!.toInt())}")
            if (f.max != null) append(if (f.min != null) ", at most ${f.max!!.toInt()}" else "At most ${MapperView.unit(f.head, f.max!!.toInt())}")
        }
        words to { m.query = m.query.copy(id = "", name = "", filters = m.query.filters - f) }
    } + q.uses.map { id -> "With ${name(h, id)}" to { m.query = m.query.copy(id = "", name = "", uses = m.query.uses - id) } } +
        q.avoids.map { id -> "Without ${name(h, id)}" to { m.query = m.query.copy(id = "", name = "", avoids = m.query.avoids - id) } } +
        (if (q.stale) listOf("Stale shown" to { m.query = m.query.copy(id = "", name = "", stale = false) }) else emptyList())
}

/** Presets, weights, bounds, cards and stale boards: what the library is chosen by, beside it while asked for. */
@Composable
private fun QueryPanel(h: NeueHolders, modifier: Modifier) {
    val m = h.mapper
    val q = m.query
    Column(modifier.verticalScroll(rememberScrollState()).padding(horizontal = 20.dp, vertical = 16.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Label("Weights and filters", Modifier.weight(1f))
            if (!LocalPhone.current) Action("Fold away", { m.tuning = false })
        }
        PresetPicker(h)
        if (q.by == BoardPreset.AI && q.why.isNotBlank()) Words("${h.ai.name}: ${q.why}")
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Label("Weights")
            Words("Right: more is better. Left: less is. Nothing ranks a board until you say what you want.", quiet = true)
            // The weighted traits first: what is asked stands above what is not.
            val heads = BoardTraits.HEADS.sortedBy { if ((q.weights[it] ?: 0.0) != 0.0) 0 else 1 }
            heads.forEach { head -> key(head) { WeightRow(h, head) } }
        }
        Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
            Label("At least")
            (BoardTraits.MORE_IS_BETTER + "bodies").forEach { head ->
                key(head) {
                    val min = q.filters.firstOrNull { it.head == head }?.min?.toInt() ?: 0
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        // A bound not set is off: quiet (§4).
                        Words(MapperWords.head(head), Modifier.weight(1f), quiet = min == 0, maxLines = 1)
                        Amount(min, { m.bound(head, it) }, min = 0, max = 9, name = MapperWords.head(head))
                    }
                }
            }
        }
        CardRules(h)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            Words("Show stale boards", Modifier.weight(1f))
            Toggle(q.stale, { m.query = q.copy(id = "", name = "", stale = it) }, name = "Show stale boards")
        }
        val lib = m.side.library
        if (lib.boards.size > lib.live.size && !m.busy) {
            Action("Play every line again on the deck as it is", { m.startCheck(h.goldfishDeck(), h.goldfishKit()) }, Modifier.flushStart())
        }
    }
}

/** The presets: chosen from a menu, saved under a name, deleted. Ai's are marked as Ai's. */
@Composable
private fun PresetPicker(h: NeueHolders) {
    val m = h.mapper
    val q = m.query
    var naming by remember { mutableStateOf<String?>(null) }
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("Preset")
        val all = m.presets.all
        val chosen = all.firstOrNull { it.id == q.id && q.id.isNotEmpty() }
        val options = listOf<String?>(null) + all.map { it.id }
        Choice.menu(chosen?.id, options, { id ->
            if (id == null) "Your own" else all.firstOrNull { it.id == id }?.let { p -> p.name + if (p.by == BoardPreset.AI) " · ${h.ai.name}'s" else "" } ?: "?"
        }, { id -> if (id != null) m.choosePreset(id) }, Modifier.fillMaxWidth(), name = "preset")
        val name = naming
        if (name != null) {
            Field(name, { naming = it.take(60) }, Modifier.fillMaxWidth(), placeholder = "Name it", dense = true, onSubmit = {
                m.savePreset(name)
                naming = null
            })
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                Action("Cancel", { naming = null })
                Action("Save", { m.savePreset(name); naming = null }, primary = true, enabled = name.isNotBlank(), reason = "Name it first")
            }
        } else {
            Row(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Action("Save as a preset", { naming = chosen?.name ?: "" }, opens = true)
                if (chosen != null && chosen.id != BoardPreset.DEFAULT.id) Action("Delete it", { m.deletePreset(chosen.id) })
            }
        }
    }
}

/** One trait's weight on its line: less is better to more is better, nothing in the middle, stepped or dragged. */
@Composable
private fun WeightRow(h: NeueHolders, head: String) {
    val m = h.mapper
    val w = m.query.weights[head] ?: 0.0
    Row(verticalAlignment = Alignment.CenterVertically) {
        // A trait not weighed is off: quiet (§4).
        Words(MapperWords.head(head), Modifier.weight(1f), quiet = w == 0.0, maxLines = 1)
        Amount(w.toFloat(), { v -> m.weigh(head, (Math.round(v * 2f) / 2.0)) }, range = -2f..2f, steps = 7, name = MapperWords.head(head), valueText = weightWords(w))
    }
}

private fun weightWords(w: Double): String = when {
    w == 0.0 -> "—"
    w > 0 -> "more ×${trim(w)}"
    else -> "less ×${trim(-w)}"
}

private fun trim(x: Double): String = if (x == Math.floor(x)) x.toInt().toString() else x.toString()

/** The cards boards must use or must not, each with its way off. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun CardRules(h: NeueHolders) {
    val m = h.mapper
    val q = m.query
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        Label("Cards")
        if (q.uses.isEmpty() && q.avoids.isEmpty()) {
            Words("Right-click a card on a board (hold it, with a finger) for only the boards with it, or without it.", quiet = true)
        }
        FlowRow(Modifier.flushStart(), horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
            q.uses.forEach { id -> Action("With ${name(h, id)}", { m.query = q.copy(id = "", name = "", uses = q.uses - id) }, toggled = true, caption = "Take off") }
            q.avoids.forEach { id -> Action("Without ${name(h, id)}", { m.query = q.copy(id = "", name = "", avoids = q.avoids - id) }, toggled = true, caption = "Take off") }
        }
    }
}


/** One thing in the library's list: a section's heading, or a board with its place in the order. */
private sealed interface Item {
    data class Heading(val title: String, val count: Int, val n: Int) : Item
    data class Board(val r: BoardQuery.Ranked, val at: Int) : Item
}

/** [boards] cut into the sections a reader can name ([MapperView.sections]), flattened for one lazy list. */
private fun flatten(h: NeueHolders, boards: List<BoardQuery.Ranked>, coarse: Boolean): List<Item> {
    val m = h.mapper
    var at = 0
    return MapperView.sections(boards, m.order, m.query.weights, coarse) { m.shareOf(it) }.mapIndexed { n, s -> n to s }.flatMap { (n, s) ->
        val head = if (s.title.isEmpty()) emptyList() else listOf<Item>(Item.Heading(s.title, s.boards.size, n))
        head + s.boards.map { Item.Board(it, at++) }
    }
}

/** The library as [Mappers.show] draws it, the chosen board kept in view. */
@Composable
private fun Boards(h: NeueHolders, boards: List<BoardQuery.Ranked>, phone: Boolean, modifier: Modifier) {
    val m = h.mapper
    val show = m.show(boards.size, phone)
    val list = remember(boards, m.order, m.query.weights, m.counted, show) { flatten(h, boards, coarse = show == MapperShow.OVERVIEW) }
    Box(modifier.fillMaxWidth()) {
        when {
            boards.isEmpty() -> EmptyState("No board passes.", "Take a filter or a card off (their chips are over the library), or show the stale boards.")
            show == MapperShow.MAP -> BoardPlot(h, boards)
            show == MapperShow.ROWS -> BoardRows(h, list)
            else -> BoardGrid(h, list, overview = show == MapperShow.OVERVIEW, phone)
        }
    }
}

/** A board chosen: read in the inspector (a phone's opens over the list); a second tap plays its cheapest line. */
private fun Modifier.boardTaps(h: NeueHolders, taps: TapSurface, e: BoardEntry): Modifier = this
    .surfaceTaps(taps, onTap = { choose(h, e.key) }, onDoubleTap = { choose(h, e.key); e.lines.firstOrNull()?.let { replay(h, it) } })
    .cursorPointer(caption = "Read")

/** [key] chosen, or let go when it was the one chosen (a second press closes the inspector on the desk). */
private fun choose(h: NeueHolders, key: String) {
    val m = h.mapper
    m.selected = key
    if (m.narrow) m.inspecting = true
}

/** A section's heading: what its boards share, and how many. */
@Composable
private fun Heading(item: Item.Heading, phone: Boolean) {
    Row(
        Modifier.fillMaxWidth().padding(top = 12.dp, bottom = 2.dp, start = if (phone) 4.dp else 0.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Label(item.title)
        Label(if (item.count == 1) "1 board" else "${item.count} boards", quiet = true)
    }
}

/** Cards and the overview: tiles in a grid, a heading across the whole row over each section. */
@Composable
private fun BoardGrid(h: NeueHolders, list: List<Item>, overview: Boolean, phone: Boolean) {
    val m = h.mapper
    val taps = remember { TapSurface(repeats = false) }
    val state = rememberLazyGridState()
    LaunchedEffect(m.selected) {
        val at = list.indexOfFirst { it is Item.Board && it.r.entry.key == m.selected }
        if (at >= 0 && state.layoutInfo.visibleItemsInfo.none { it.index == at }) state.scrollToItem(at)
    }
    val cell = when {
        overview && phone -> 104.dp
        overview -> 196.dp
        phone -> 300.dp
        else -> 300.dp
    }
    LazyVerticalGrid(
        GridCells.Adaptive(cell),
        Modifier.fillMaxSize(),
        state = state,
        contentPadding = PaddingValues(start = if (phone) 12.dp else 24.dp, end = if (phone) 12.dp else 24.dp, top = 4.dp, bottom = 24.dp),
        horizontalArrangement = Arrangement.spacedBy(if (overview) 8.dp else 12.dp),
        verticalArrangement = Arrangement.spacedBy(if (overview) 8.dp else 12.dp),
    ) {
        list.forEach { cell ->
            when (cell) {
                is Item.Heading -> item(key = "h:${cell.n}", span = { GridItemSpan(maxLineSpan) }) { Heading(cell, phone) }
                is Item.Board -> item(key = cell.r.entry.key) {
                    if (overview) OverviewTile(h, cell.r, cell.at, taps, phone) else BoardTile(h, cell.r, cell.at, taps)
                }
            }
        }
    }
}

/**
 * A board as a tile, read top to bottom in the order a player asks: how much of what I asked for (the leads, large), what
 * is on the field (the art), how often I get it (the share, as a bar), what else it holds (in words, zeros left out), and
 * where it stands (its place, whether nothing beats it, its shortest line).
 */
@Composable
private fun BoardTile(h: NeueHolders, r: BoardQuery.Ranked, i: Int, taps: TapSurface) {
    val m = h.mapper
    val e = r.entry
    val selected = m.selected == e.key
    val leads = MapperView.leads(e.traits, m.query.weights)
    Column(
        Modifier.fillMaxWidth().boardTaps(h, taps, e).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Row(verticalAlignment = Alignment.Top) {
            Leads(leads, big = true, Modifier.weight(1f))
            Place(i, selected)
        }
        FieldStrip(h, e.cards, cardWidth = 46.dp, most = 6)
        ShareBar(h, e)
        val rest = MapperView.rest(e.traits, leads)
        if (rest.isNotEmpty()) Words("Also $rest", maxLines = 2)
        Footer(r)
    }
}

/**
 * A tile's place in the order, and — chosen — the focus triangle before it (§6.6), as a chosen row has: no outline round
 * the tile. The chosen place in ink, the rest quiet.
 */
@Composable
private fun Place(i: Int, selected: Boolean) {
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        FocusMark(selected)
        Label((i + 1).toString().padStart(2, '0'), quiet = !selected)
    }
}

/**
 * The densest tile: the field's art, then a line of the numbers its section's heading does not say (the overview's sections
 * cut by the heaviest ask alone), whether nothing beats it, and its share. A phone's three to a row keep the art and the
 * share only.
 */
@Composable
private fun OverviewTile(h: NeueHolders, r: BoardQuery.Ranked, i: Int, taps: TapSurface, phone: Boolean) {
    val m = h.mapper
    val e = r.entry
    val selected = m.selected == e.key
    val leads = MapperView.leads(e.traits, m.query.weights).let { if (m.order == MapperView.Order.ASKED) it.drop(1) else it }.take(2)
    Column(
        Modifier.fillMaxWidth().boardTaps(h, taps, e).padding(8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        FieldStrip(h, e.cards, cardWidth = if (phone) 24.dp else 32.dp, most = if (phone) 3 else 5, words = false)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            // Chosen, the focus triangle stands before its numbers (§6.6): no outline round the tile.
            FocusMark(selected)
            if (!phone) Label(leads.joinToString("  ") { "${it.value} ${MapperWords.short(it.head).lowercase()}" }, Modifier.weight(1f))
            else Spacer(Modifier.weight(1f))
            if (r.front && !phone) Unbeaten()
            m.shareOf(e)?.let { Words(MapperView.pct(it), maxLines = 1) }
        }
        // A phone's tile is three to a row: the word takes a line of its own.
        if (r.front && phone) Unbeaten()
    }
}

/** The numbers a board leads with: each a large figure and its word, what was asked in ink, the rest quiet. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Leads(leads: List<MapperView.Lead>, big: Boolean, modifier: Modifier = Modifier) {
    FlowRow(modifier, horizontalArrangement = Arrangement.spacedBy(if (big) 14.dp else 10.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
        leads.forEach { l ->
            Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                if (big) Title(l.value.toString(), quiet = !l.asked) else Words(l.value.toString(), quiet = !l.asked, maxLines = 1)
                Label(MapperView.label(l.head, l.value), Modifier.padding(bottom = if (big) 4.dp else 2.dp), quiet = !l.asked)
            }
        }
    }
}

/** The share of hands, in its number (§6.15: words before graphics); a press makes it a filter. Nothing when uncounted (said once, over the list). */
@Composable
private fun ShareBar(h: NeueHolders, e: BoardEntry) {
    val m = h.mapper
    val share = m.shareOf(e) ?: return
    Row(
        Modifier.fillMaxWidth().cursorPointer(caption = "Boards with at least this much").muClickable { m.atLeast(e) },
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Words("${MapperView.pct(share)} of hands", maxLines = 1)
    }
}

/** Where a board stands: nothing beats it, stale, its shortest line. */
@Composable
private fun Footer(r: BoardQuery.Ranked) {
    val e = r.entry
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
        if (r.front) Unbeaten()
        if (e.stale) Label("Stale")
        Spacer(Modifier.weight(1f))
        MapperView.shortest(e)?.let { Label(if (it == 1) "1 move" else "$it moves", quiet = true) }
    }
}

/** The Pareto front, in a word a player reads: nothing beats it on everything asked at once. */
@Composable
private fun Unbeaten() {
    Box(Modifier.cursor(CursorMode.DEFAULT, caption = "No board beats it on everything you asked for at once")) { Label("Unbeaten") }
}

// Rows: one line a board, the numbers asked for first and in ink, the rest after, then the share and the line's length.

@Composable
private fun BoardRows(h: NeueHolders, list: List<Item>) {
    val m = h.mapper
    val taps = remember { TapSurface(repeats = false) }
    val state = rememberLazyListState()
    LaunchedEffect(m.selected) {
        val at = list.indexOfFirst { it is Item.Board && it.r.entry.key == m.selected }
        if (at >= 0 && state.layoutInfo.visibleItemsInfo.none { it.index == at }) state.scrollToItem(at)
    }
    val w = m.query.weights
    val heads = remember(w) { TABLE_HEADS.sortedBy { if ((w[it] ?: 0.0) != 0.0) 0 else 1 } }
    // A table (§6.14): the header as labels, rows on lines, no rules; what was asked in ink, the rest quiet.
    Column(Modifier.fillMaxSize()) {
        Row(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 12.dp), verticalAlignment = Alignment.CenterVertically) {
            // The triangle's room, so the heads stand over their columns.
            FocusMark(false, Modifier.padding(end = 8.dp))
            Label("#", Modifier.width(40.dp), quiet = true)
            Label("Field", Modifier.weight(1f), quiet = true)
            heads.forEach { head ->
                val asked = (w[head] ?: 0.0) != 0.0
                Box(Modifier.width(56.dp).cursor(CursorMode.DEFAULT, caption = MapperWords.head(head))) {
                    Label(MapperWords.short(head), quiet = !asked)
                }
            }
            Label("Hands", Modifier.width(120.dp), quiet = true)
            Label("Moves", Modifier.width(52.dp), quiet = true)
        }
        LazyColumn(Modifier.fillMaxSize(), state = state, contentPadding = PaddingValues(bottom = 24.dp)) {
            list.forEach { row ->
                when (row) {
                    is Item.Heading -> item(key = "h:${row.n}") { Box(Modifier.padding(horizontal = 24.dp)) { Heading(row, phone = false) } }
                    is Item.Board -> item(key = row.r.entry.key) {
                        val r = row.r
                        val e = r.entry
                        val selected = m.selected == e.key
                        Row(
                            Modifier.fillMaxWidth().boardTaps(h, taps, e).padding(horizontal = 24.dp, vertical = 6.dp),
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            // The chosen row marked by the small triangle (NEUE-UI §6.6).
                            FocusMark(selected, Modifier.padding(end = 8.dp))
                            Label((row.at + 1).toString().padStart(2, '0'), Modifier.width(40.dp), quiet = !selected)
                            Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                FieldStrip(h, e.cards, cardWidth = 28.dp, most = 9)
                                if (r.front) Unbeaten()
                            }
                            heads.forEach { head ->
                                val v = e.traits[head]?.toInt()
                                val asked = (w[head] ?: 0.0) != 0.0
                                Words(if (v == null) "—" else if (v == 0 && !asked) "·" else v.toString(), Modifier.width(56.dp), medium = asked, quiet = !asked, maxLines = 1)
                            }
                            Words(m.shareOf(e)?.let { MapperView.pct(it) } ?: "—", Modifier.width(120.dp), quiet = m.shareOf(e) == null, maxLines = 1)
                            Words(MapperView.shortest(e)?.toString() ?: "—", Modifier.width(52.dp), maxLines = 1)
                        }
                    }
                }
            }
        }
    }
}

private val TABLE_HEADS = listOf("interruptions", "negates", "removal", "handInterruptions", "bodies", "set", "hand")

// The map: two traits across and up, every board a square at its point, the boards nothing beats filled; the boards at
// the chosen point listed under it.

@Composable
private fun BoardPlot(h: NeueHolders, ranked: List<BoardQuery.Ranked>) {
    val m = h.mapper
    val c = Nu.colors
    val heads = BoardTraits.HEADS
    val points = remember(ranked, m.plotX, m.plotY) {
        ranked.groupBy { r -> (r.entry.traits[m.plotX] ?: 0.0).toInt() to (r.entry.traits[m.plotY] ?: 0.0).toInt() }
    }
    val chosen = m.selected?.let { k -> ranked.firstOrNull { it.entry.key == k } }
    val at = chosen?.let { (it.entry.traits[m.plotX] ?: 0.0).toInt() to (it.entry.traits[m.plotY] ?: 0.0).toInt() }
    Column(Modifier.fillMaxSize().padding(20.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Label("Up")
            Choice.menu(m.plotY, heads, MapperWords::head, { m.plotY = it }, Modifier.width(180.dp), name = "trait up")
            Label("Across")
            Choice.menu(m.plotX, heads, MapperWords::head, { m.plotX = it }, Modifier.width(180.dp), name = "trait across")
        }
        val maxX = max(1, points.keys.maxOfOrNull { it.first } ?: 1)
        val maxY = max(1, points.keys.maxOfOrNull { it.second } ?: 1)
        val most = points.values.maxOfOrNull { it.size } ?: 1
        Row(Modifier.weight(1f).fillMaxWidth()) {
            Column(Modifier.fillMaxHeight().width(24.dp), verticalArrangement = Arrangement.SpaceBetween) {
                Label(maxY.toString(), quiet = true)
                Label("0", quiet = true)
            }
            BoxWithConstraints(Modifier.weight(1f).fillMaxHeight()) {
                val ink = c.ink
                // The map is a chart of data (NEUE-UI §6.19): its squares are its marks, in ink. Its faint grid, a wash, is
                // gone; the squares stand on whole numbers, read against the axes' figures.
                Canvas(
                    Modifier.fillMaxSize()
                        .cursor(CursorMode.POINTER, caption = "Read")
                        .pointerInput(points, maxX, maxY) {
                            detectTapGestures { p ->
                                val gx = Math.round(p.x / size.width * (maxX + 1) - 0.5f)
                                val gy = Math.round((1f - p.y / size.height) * (maxY + 1) - 0.5f)
                                val near = points.keys.minByOrNull { (x, y) -> (x - gx) * (x - gx) + (y - gy) * (y - gy) } ?: return@detectTapGestures
                                points[near]?.firstOrNull()?.let { choose(h, it.entry.key) }
                            }
                        },
                ) {
                    drawBoardPoints(points.map { (xy, boards) -> PlotPoint(xy.first, xy.second, boards.size, boards.any { it.front }) }, maxX, maxY, most, at, ink)
                }
            }
        }
        Row(Modifier.fillMaxWidth().padding(start = 24.dp), horizontalArrangement = Arrangement.SpaceBetween) {
            Label("0", quiet = true)
            Label(maxX.toString(), quiet = true)
        }
        Words("A square is every board at that point, larger where there are more; filled where one is unbeaten.", quiet = true)
        val here = at?.let { points[it] }.orEmpty()
        if (here.isNotEmpty()) {
            val taps = remember { TapSurface(repeats = false) }
            Label("${here.size} at ${MapperWords.head(m.plotX).lowercase()} ${at!!.first}, ${MapperWords.head(m.plotY).lowercase()} ${at.second}")
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalAlignment = Alignment.CenterVertically) {
                here.take(4).forEach { r ->
                    key(r.entry.key) {
                        val sel = r.entry.key == m.selected
                        // The chosen board marked by the focus triangle before its cards (§6.6); the rest bare.
                        Row(Modifier.boardTaps(h, taps, r.entry).padding(8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                            FocusMark(sel)
                            FieldStrip(h, r.entry.cards, cardWidth = 30.dp, most = 6)
                        }
                    }
                }
                if (here.size > 4) Label("+${here.size - 4}", quiet = true)
            }
        }
    }
}

// ---- a board ------------------------------------------------------------------------------------------------------

/**
 * A board's field as card art, left to right: face-up monsters (a token named in a frame), set monsters, face-up Spells and
 * Traps, then the Set ones marked Set. At most [most]; the rest counted. An empty field is said in [words], or drawn as an
 * empty card where words do not fit (the overview).
 */
@Composable
internal fun FieldStrip(h: NeueHolders, cards: BoardCards, cardWidth: Dp, most: Int, words: Boolean = true) {
    val tokens = cards.tokens.toMutableList()
    val shown = buildList {
        cards.monsters.forEach { add(Shown(it, token = if (it == 0) tokens.removeFirstOrNull() ?: "Token" else null)) }
        cards.setMonsters.forEach { add(Shown(it, set = true)) }
        cards.spells.forEach { add(Shown(it)) }
        cards.set.forEach { add(Shown(it, set = true)) }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
        if (shown.isEmpty()) {
            if (words) Words("Nothing on the field", quiet = true)
            else Box(Modifier.size(cardWidth, cardWidth / CARD_RATIO), contentAlignment = Alignment.Center) { Label("—", quiet = true) }
        }
        shown.take(most).forEachIndexed { i, s -> key(i, s.id) { BoardCard(h, s, cardWidth) } }
        if (shown.size > most) Label("+${shown.size - most}", quiet = true)
    }
}

internal data class Shown(val id: Int, val set: Boolean = false, val token: String? = null)

/** One card of a board: its art, a Set one marked, a token as its name in a frame; a card's rule on its menu. */
@Composable
internal fun BoardCard(h: NeueHolders, s: Shown, width: Dp, rules: Boolean = false) {
    val size = Modifier.size(width, width / CARD_RATIO)
    val card = if (s.id == 0) null else h.builder.index.byId(CardId(s.id))
    var origin by remember { mutableStateOf(Offset.Zero) }
    val menu = if (rules && card != null) Modifier
        .onGloballyPositioned { origin = it.positionInWindow() }
        .onContextMenu { local ->
            h.neue.menu = MenuSpec(origin + local, listOf(
                MenuEntry("Only boards with ${card.name}") { h.mapper.card(s.id, use = true) },
                MenuEntry("Only boards without it") { h.mapper.card(s.id, use = false) },
            ))
        }
        .cursor(CursorMode.DEFAULT, caption = "Right-click: with or without", emphasis = true)
    else Modifier
    Box(menu) {
        when {
            s.token != null || card == null -> Box(size.padding(2.dp), contentAlignment = Alignment.Center) {
                Label(s.token ?: "#${s.id}", maxLines = 3)
            }
            else -> {
                val unmarked = remember(card) { card.copy(tcgBanStatus = BanStatus.UNLIMITED, ocgBanStatus = BanStatus.UNLIMITED) }
                NeueCard(unmarked, size, format = h.builder.format, foil = h.neue.prefs.foil, dimmed = s.set)
            }
        }
        if (s.set && width >= 36.dp) {
            // The word over the dimmed art, on a ground that stands over it (§6.9): no ink block.
            Box(Modifier.align(Alignment.TopStart).holdOver().padding(horizontal = 3.dp)) { Label("Set") }
        }
    }
}



/**
 * The board in full, in the order a player reads it: how much of what was asked, how often, how to make it (Play, first),
 * what it trades against the first board, its zones as art, everything it measures (zeros in one line), its starters.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun BoardInspector(h: NeueHolders, e: BoardEntry) {
    val m = h.mapper
    val name: (Int) -> String = { name(h, it) }
    val order = m.ordered()
    val at = order.indexOfFirst { it.entry.key == e.key }
    val rank = order.getOrNull(at)
    Column(verticalArrangement = Arrangement.spacedBy(18.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Title(if (at >= 0) "Board ${(at + 1).toString().padStart(2, '0')}" else "The board", Modifier.weight(1f))
            if (rank?.front == true) Unbeaten()
            if (e.stale) Label("Stale")
            if (!LocalPhone.current) Action("Close", { m.selected = null })
        }
        if (e.stale) Words("The deck or its effects changed since a run reached this board. Map again, or play every line again, to know whether it still lands.", medium = true)
        Leads(MapperView.leads(e.traits, m.query.weights, most = 4), big = true)
        InspectorShare(h, e)
        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
            Label(if (e.lines.size == 1) "How to make it" else "How to make it · ${e.lines.size} lines, shortest first")
            if (e.lines.isEmpty()) Words("No line found on the deck as it is: it was found on another version of the deck.")
            e.lines.forEachIndexed { i, l ->
                key(i) {
                    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            val n = MapperView.moves(l)
                            Words("From ${l.starter.joinToString(" + ") { name(it) }}", Modifier.weight(1f), maxLines = 2)
                            Label(if (n == 1) "1 move" else "$n moves", quiet = true)
                            // Taught to Ai (wave 1): the person's pick, played again first so only a line that still lands is kept.
                            if (h.neue.prefs.ai.enabled && !e.stale && m.deckId != null) {
                                Tip("Teach ${h.ai.name} this line: it joins the deck's playbook, with the engine's proof") {
                                    Action(
                                        "Teach ${h.ai.name}",
                                        { teach(h, e, l) },
                                        enabled = m.opening == null,
                                        reason = "A line is being opened",
                                    )
                                }
                            }
                            // Play is the one to press: last on its line (§6.2), Medium on the shortest.
                            Action(
                                if (m.opening == l) "Opening" else "Play",
                                { replay(h, l) },
                                primary = i == 0,
                                goes = m.opening != l,
                                enabled = m.opening == null,
                                reason = "A line is being opened",
                            )
                            if (i == 0) KeyCap(keyOf(DeskAction.MAPPER_REPLAY, "Enter"))
                        }
                        Words(MapperWords.line(l, name).substringAfter(": "), quiet = true)
                    }
                }
            }
        }
        val top = order.firstOrNull()
        if (top != null && at > 0) {
            val trade = MapperView.versus(e.traits, top.entry.traits, m.query.weights)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("Against board 01")
                // Each trade starts with its figure ("2 more negates"), so the sentence needs no capital made for it.
                Words(if (trade.isEmpty()) "It measures the same: only its cards differ." else trade.joinToString(", ") + ".")
            }
        }
        Zones(h, e.cards)
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Label("Everything it measures")
            val heads = e.traits.heads()
            val some = heads.filter { (e.traits[it] ?: 0.0) != 0.0 }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(14.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                some.forEach { head -> Words(MapperView.unit(head, e.traits[head]!!.toInt())) }
            }
            val none = heads - some.toSet()
            if (none.isNotEmpty()) Words("None: ${none.joinToString(", ") { MapperWords.head(it).lowercase() }}", quiet = true)
        }
        if (e.starters.isNotEmpty()) {
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("Starters that reach it")
                e.starters.take(STARTERS_SHOWN).forEach { s -> Words(s.joinToString(" + ") { name(it) }, maxLines = 2) }
                if (e.starters.size > STARTERS_SHOWN) Words("and ${e.starters.size - STARTERS_SHOWN} more", quiet = true)
            }
        }
    }
}

/** The share, large, with its range and what a press does; or why there is none yet. */
@Composable
private fun InspectorShare(h: NeueHolders, e: BoardEntry) {
    val m = h.mapper
    val run = m.counted
    if (run == null) {
        Words("Map dealt hands to count how many make at least this much.", quiet = true)
        return
    }
    val share = run.atLeast(e.traits)
    Column(
        Modifier.fillMaxWidth().cursorPointer(caption = "Boards with at least this much").muClickable { m.atLeast(e) },
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        // The one figure in Title, its words beside it (§6.15): no bar under it.
        Row(verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            Title(MapperView.pct(share.share))
            Words("of hands make at least this", Modifier.padding(bottom = 3.dp))
        }
        Words("${GoldfishWords.count(share.hits)} of ${GoldfishWords.count(share.of)} hands · 95 %: ${GoldfishWords.interval(share.hits, share.of)} · press: only boards with at least this much", quiet = true)
    }
}

private const val STARTERS_SHOWN = 8

/** The zones of a board, each a row of art with its name: the field, the Set cards, the hand, the GY, banished. */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Zones(h: NeueHolders, cards: BoardCards) {
    val tokens = cards.tokens.toMutableList()
    val zones = listOf(
        "Monsters" to (cards.monsters.map { Shown(it, token = if (it == 0) tokens.removeFirstOrNull() ?: "Token" else null) } + cards.setMonsters.map { Shown(it, set = true) }),
        "Spells and Traps" to (cards.spells.map { Shown(it) } + cards.set.map { Shown(it, set = true) }),
        "Hand" to cards.hand.map { Shown(it) },
        "GY" to cards.gy.map { Shown(it) },
        "Banished" to cards.banished.map { Shown(it) },
    )
    val under = cards.under.mapNotNull { s ->
        val host = s.substringBefore(':').toIntOrNull() ?: return@mapNotNull null
        val mats = s.substringAfter(':', "").split('+').mapNotNull { it.toIntOrNull() }
        if (mats.isEmpty()) null else "Under ${name(h, host)}: ${mats.joinToString(", ") { name(h, it) }}"
    }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        zones.filter { it.second.isNotEmpty() }.forEach { (words, shown) ->
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Label("$words · ${shown.size}")
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    shown.forEachIndexed { i, s -> key(i, s.id) { BoardCard(h, s, 52.dp, rules = true) } }
                }
            }
        }
        under.forEach { Words(it) }
        if (cards.lp > 0) Words("${cards.lp} LP left")
    }
}

/** [line] played again on the deck as it is and opened on the Duel page as a replay, unsaved unless kept. */
internal fun replay(h: NeueHolders, line: MapLine) {
    val m = h.mapper
    val deck = h.goldfishDeck()
    m.replay(line, deck.main, deck.extra, h.goldfishKit()) { r ->
        val game = r.game
        if (game == null) {
            h.neue.note = Note("The line could not be played: ${r.problem ?: "the hand could not be dealt"}")
        } else {
            h.duel.openGame("Gameplay Mapper: ${line.starter.joinToString(" + ") { name(h, it) }}, going ${if (line.deal.first) "first" else "second"}", game)
            h.neue.go(Page.DUEL)
            r.problem?.let { h.neue.note = Note("The line stopped short: $it") }
        }
    }
}

/**
 * [line] of [entry] taught to Ai (wave 1, `MapperLines`): played again on the deck as it is, and kept in the deck's playbook
 * only when it still plays whole — with the engine's proof on it — or said why not.
 */
internal fun teach(h: NeueHolders, entry: BoardEntry, line: MapLine) {
    val m = h.mapper
    val deckId = m.deckId ?: return
    val name: (Int) -> String = { name(h, it) }
    val draft = MapperLines.draft(entry, line, name) ?: run {
        h.neue.note = Note("This board cannot be taught: it is stale, or its line makes no move")
        return
    }
    val learn = AiLearn(h, h.ai)
    if (MapperLines.ref(entry.key, line.deal.first) in learn.refs(deckId)) {
        h.neue.note = Note("${h.ai.name} already knows this line")
        return
    }
    val deck = h.goldfishDeck()
    m.replay(line, deck.main, deck.extra, h.goldfishKit()) { r ->
        if (r.game == null || r.problem != null) {
            h.neue.note = Note("Not taught: the line no longer plays on the deck as it is (${r.problem ?: "the hand could not be dealt"})")
        } else {
            val library = m.sides[line.deal.first]?.library?.library.orEmpty()
            // Played again on the deck as it is: its print now is what the proof is of.
            val print = deck.fingerprint
            val said = learn.keep(deckId, listOf(draft)) { play -> MapperLines.check(play, line, library, System.currentTimeMillis(), print) }
            h.neue.note = Note(said.lineSequence().firstOrNull().orEmpty().ifBlank { "Taught" })
        }
    }
}

/** [n] with thousands marked, as the goldfish writes counts. */
private fun count(n: Long): String = n.toString().reversed().chunked(3).joinToString(",").reversed()

internal fun name(h: NeueHolders, id: Int): String = if (id == 0) "Token" else h.builder.index.byId(CardId(id))?.name ?: "#$id"

// ---- the starters -------------------------------------------------------------------------------------------------

@Composable
private fun StartersTab(h: NeueHolders, phone: Boolean, high: Dp?) {
    val m = h.mapper
    val t = m.side.starters
    if (t == null) {
        EmptyState(
            "No starter table yet ${if (m.first) "going first" else "going second"}.",
            "Map the starters: every engine card alone, then every pair, each beside cards that do nothing, with the boards it reaches and how often it is opened.",
        ) {
            Action("Map the starters", { runStarters(h) }, Modifier.flushStart(), primary = true, enabled = !m.busy, reason = "A run is going")
        }
        return
    }
    val rows = m.starterRows()
    val stale = t.stale(m.side.library.deck, m.side.library.library)
    Row(Modifier.fillMaxSize()) {
        Column(Modifier.weight(1f).fillMaxHeight()) {
            Row(Modifier.fillMaxWidth().padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
                Words(
                    "${rows.size} starters, ${count(t.moves)} engine moves" + (if (t.stopped) " · stopped before the end" else "") + (if (stale) " · the deck changed since: map again" else ""),
                    Modifier.weight(1f), maxLines = 2,
                )
            }
            Space(height = NuGrid.line / 2)
            StarterOddsLine(h, rows, phone)
            Space(height = NuGrid.line / 2)
            // A table (§6.14): the header as labels over the columns, the rows on lines, no rules between them.
            if (!phone) {
                Row(Modifier.fillMaxWidth().padding(start = 24.dp, end = 24.dp, top = 8.dp, bottom = 12.dp)) {
                    FocusMark(false, Modifier.padding(end = 8.dp))
                    Label("Starter", Modifier.weight(1f), quiet = true)
                    Label("Opened", Modifier.width(72.dp), quiet = true)
                    Label("Boards", Modifier.width(64.dp), quiet = true)
                    Label("Only together", Modifier.width(110.dp), quiet = true)
                    Label("Without it", Modifier.width(88.dp), quiet = true)
                }
            }
            val taps = remember { TapSurface(repeats = false) }
            val print = remember(h.builder.deck, h.builder.index) { h.goldfishDeck().fingerprint }
            LazyColumn(if (high != null) Modifier.fillMaxWidth().height(high) else Modifier.fillMaxSize()) {
                items(rows, key = { it.cards.joinToString(",") }) { row ->
                    StarterRowView(h, row, phone, taps, print)
                }
            }
        }
        // The inspector stands beside the table only for a starter chosen: until then the table has the width.
        val row = m.starter?.let { s -> rows.firstOrNull { it.cards == s } }
        if (!phone && row != null) {
            Space(width = NuGrid.gutter)
            Box(Modifier.width(380.dp).fillMaxHeight()) {
                Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(24.dp)) { StarterInspector(h, row) }
            }
        }
    }
}

@Composable
private fun StarterRowView(h: NeueHolders, row: StarterTable.Row, phone: Boolean, taps: TapSurface, print: String) {
    val m = h.mapper
    val selected = m.starter == row.cards
    val lib = m.side.library
    // The best board it reaches by the weights on screen, and whether the person's groups call it a starter (Phase G, G5).
    val best = remember(row, lib, m.query) {
        BoardQuery.rank(row.ends.mapNotNull { lib.byKey[it] }, m.query.copy(filters = emptyList(), uses = emptyList(), avoids = emptyList(), stale = true)).firstOrNull()
    }
    val groups = h.builder.groups
    val inStarters = row.cards.size == 1 && groups.groupOf(CardId(row.cards[0]))?.let { groups.byId(it)?.name }?.contains("starter", ignoreCase = true) == true
    val without = withoutWords(h, row, print)
    Row(
        Modifier.fillMaxWidth()
            .surfaceTaps(taps, onTap = {
                m.starter = row.cards
                if (phone) m.inspecting = true
            }, onDoubleTap = { showBoards(h, row) })
            .cursorPointer(caption = "Read")
            .padding(horizontal = if (phone) 16.dp else 24.dp, vertical = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // The chosen starter marked by the small triangle (§6.6), as a chosen board's row is.
        if (!phone) FocusMark(selected)
        row.cards.forEach { id -> key(id) { BoardCard(h, Shown(id), if (phone) 30.dp else 34.dp) } }
        Column(Modifier.weight(1f)) {
            Words(row.cards.joinToString(" + ") { name(h, it) } + if (inStarters) "  · in Starters" else "", medium = selected, maxLines = 2)
            best?.let { Words("Best: ${MapperWords.traits(it.entry.traits)}", quiet = true, maxLines = 1) }
            if (phone) Words(
                "Opened ${GoldfishWords.pct(row.odds)} · ${row.ends.size} boards" + (if (row.together.isNotEmpty()) " · ${row.together.size} only together" else "") +
                    if (without.isNotEmpty()) " · without it $without" else "",
            )
            if (!row.complete) Words("Not searched to the end: there may be more", quiet = true)
        }
        if (!phone) {
            Words(GoldfishWords.pct(row.odds), Modifier.width(72.dp), maxLines = 1)
            Words(row.ends.size.toString(), Modifier.width(64.dp), maxLines = 1)
            Words(if (row.cards.size > 1) row.together.size.toString() else "", Modifier.width(110.dp), maxLines = 1)
            Words(without, Modifier.width(88.dp), maxLines = 1)
        }
    }
}

/** A starter's boards, only, on the Library tab. */
private fun showBoards(h: NeueHolders, row: StarterTable.Row) {
    val m = h.mapper
    m.only = Mappers.Only("Only ${row.cards.joinToString(" + ") { name(h, it) }}", row.ends.toSet())
    m.tab = MapperTab.LIBRARY
    m.inspecting = false
}

@Composable
private fun StarterInspector(h: NeueHolders, row: StarterTable.Row) {
    val m = h.mapper
    val lib = m.side.library
    Column(verticalArrangement = Arrangement.spacedBy(16.dp)) {
        Title(row.cards.joinToString(" + ") { name(h, it) }, maxLines = 3)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            row.cards.forEach { id -> key(id) { BoardCard(h, Shown(id), 72.dp) } }
        }
        Words(
            "Opened in ${GoldfishWords.pct(row.odds)} of hands ${if (m.first) "going first" else "going second"}. Mapped beside " +
                (if (row.fodder.isEmpty()) "nothing else" else row.fodder.joinToString(", ") { name(h, it) } + ", which do nothing") +
                ": ${row.ends.size} boards" + (if (row.complete) "." else ", not searched to the end."),
        )
        val best = remember(row, lib, m.query) { BoardQuery.rank(row.ends.mapNotNull { lib.byKey[it] }, m.query.copy(filters = emptyList(), uses = emptyList(), avoids = emptyList(), stale = true)) }
        if (best.isNotEmpty()) {
            Label("Its best boards, by your weights")
            best.take(4).forEach { r ->
                key(r.entry.key) {
                    Column(
                        Modifier.fillMaxWidth().cursorPointer(caption = "Read").muClickable { m.selected = r.entry.key; m.tab = MapperTab.LIBRARY }.padding(8.dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        FieldStrip(h, r.entry.cards, cardWidth = 32.dp, most = 7)
                        Words(MapperWords.traits(r.entry.traits))
                    }
                }
            }
        } else {
            Words("None of its boards is in the library: it was kept only as the best of each field.", quiet = true)
        }
        if (row.cards.size > 1) {
            Words(
                if (row.together.isEmpty()) "Neither card adds a board the other does not make alone."
                else "${row.together.size} of its boards neither card makes alone: what each extends in the other.",
            )
        }
        Action("Its boards in the library", { showBoards(h, row) }, Modifier.flushStart(), goes = true)
    }
}

// ---- keys -----------------------------------------------------------------------------------------------------------

/** Gameplay Mapper's keys, from its table, the palette and the menus alike. */
internal fun runMapper(h: NeueHolders, action: DeskAction) {
    val m = h.mapper
    when (action) {
        DeskAction.GO_MAPPER -> h.neue.go(Page.MAPPER)
        DeskAction.MAPPER_LIBRARY -> { h.neue.go(Page.MAPPER); m.tab = MapperTab.LIBRARY }
        DeskAction.MAPPER_STARTERS -> { h.neue.go(Page.MAPPER); m.tab = MapperTab.STARTERS }
        DeskAction.MAPPER_STRESS -> { h.neue.go(Page.MAPPER); m.tab = MapperTab.STRESS }
        DeskAction.MAPPER_PUZZLES -> { h.neue.go(Page.MAPPER); m.tab = MapperTab.PUZZLES }
        // Training is the desk's alone: elsewhere the key says why.
        DeskAction.MAPPER_TRAINING -> if (MapperTrainer.possible) { h.neue.go(Page.MAPPER); m.tab = MapperTab.TRAINING } else h.neue.note = Note(MapperTrainer.why)
        DeskAction.MAPPER_SIDE -> side(h, !m.first)
        DeskAction.MAPPER_PREV -> when (m.tab) {
            MapperTab.PUZZLES -> stepPuzzle(h, -1)
            MapperTab.TRAINING -> stepVersion(h, -1)
            else -> m.step(-1)
        }
        DeskAction.MAPPER_NEXT -> when (m.tab) {
            MapperTab.PUZZLES -> stepPuzzle(h, 1)
            MapperTab.TRAINING -> stepVersion(h, 1)
            else -> m.step(1)
        }
        DeskAction.MAPPER_REPLAY -> when (m.tab) {
            MapperTab.LIBRARY -> m.selected?.let { m.side.library.byKey[it] }?.lines?.firstOrNull()?.let { replay(h, it) }
            MapperTab.STARTERS -> m.starter?.let { s -> m.starterRows().firstOrNull { it.cards == s } }?.let { showBoards(h, it) }
            MapperTab.STRESS -> m.shownSet()?.let { runStress(h, it) }
            // The line when this run solved it, else the position.
            MapperTab.PUZZLES -> shownPuzzle(h)?.let { p -> if (h.puzzles.solvedNow(p.id)?.met == true) h.puzzles.playLine(p.id) else h.puzzles.openPosition(p.id) }
            // A ladder row's verdict opened or closed.
            MapperTab.TRAINING -> h.training.let { t -> t.chosen = if (t.chosen == null) t.ladder.versions.maxOfOrNull { it.version } else null }
        }
        DeskAction.MAPPER_RUN -> if (m.tab == MapperTab.PUZZLES) shownPuzzle(h)?.let { h.puzzles.solve(it.id) } else { h.neue.go(Page.MAPPER); runHands(h) }
        DeskAction.MAPPER_RUN_STARTERS -> { h.neue.go(Page.MAPPER); runStarters(h) }
        DeskAction.MAPPER_STOP -> when {
            m.tab == MapperTab.PUZZLES -> h.puzzles.stop()
            m.tab == MapperTab.TRAINING && h.trainingStarted && h.training.running -> h.training.pause(TrainState.PERSON)
            else -> m.stop()
        }
        DeskAction.MAPPER_DENSER, DeskAction.MAPPER_LOOSER -> if (m.tab == MapperTab.LIBRARY) {
            m.stepDensity(denser = action == DeskAction.MAPPER_DENSER, boards = m.ordered().size, phone = m.narrow)
        }
        DeskAction.MAPPER_ORDER -> MapperView.Order.entries.let { all -> m.order = all[(m.order.ordinal + 1) % all.size] }
        DeskAction.MAPPER_TUNE -> { m.tab = MapperTab.LIBRARY; m.tuning = !m.tuning }
        DeskAction.MAPPER_COMPARE -> { h.neue.go(Page.MAPPER); m.comparing = true }
        else -> Unit
    }
}

/** Esc and Back on page 10: the phone's inspector, then a starter's boards, then the board chosen, then the weights. */
internal fun dismissMapper(h: NeueHolders): Boolean {
    if (h.neue.page != Page.MAPPER || h.neue.hasTop || h.overlays.isOpen || h.textFocus.any) return false
    if (!h.mapperStarted) return false
    val m = h.mapper
    when {
        m.searchingRatios -> m.closeRatios()
        m.comparing -> m.closeCompare()
        m.inspecting -> m.inspecting = false
        m.only != null -> m.only = null
        m.selected != null && m.tab == MapperTab.LIBRARY -> m.selected = null
        m.starter != null && m.tab == MapperTab.STARTERS -> m.starter = null
        m.stressStarter != null && m.tab == MapperTab.STRESS -> m.stressStarter = null
        m.tab == MapperTab.PUZZLES && h.puzzlesStarted && h.puzzles.selected != null -> h.puzzles.selected = null
        m.tab == MapperTab.TRAINING && h.trainingStarted && h.training.chosen != null -> h.training.chosen = null
        m.tuning && m.tab == MapperTab.LIBRARY -> m.tuning = false
        else -> return false
    }
    return true
}

/** The puzzle the tab shows: the one chosen, else the newest. */
private fun shownPuzzle(h: NeueHolders) = h.puzzles.let { z -> z.selected?.let(z::byId) ?: z.puzzles.firstOrNull() }

/** The puzzle above or below the one shown. */
private fun stepPuzzle(h: NeueHolders, by: Int) {
    val z = h.puzzles
    val all = z.puzzles
    if (all.isEmpty()) return
    val at = all.indexOfFirst { it.id == shownPuzzle(h)?.id }.coerceAtLeast(0)
    z.selected = all[(at + by).coerceIn(0, all.size - 1)].id
}
