package com.kaiharimoto.neue.builder

import androidx.compose.foundation.ScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.isSpecified
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.ai.chessy.ChessyPoint
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.input.MouseAction
import com.kaiharimoto.mastertool.core.input.MouseTarget
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.Selection
import com.kaiharimoto.neue.Studio
import com.kaiharimoto.neue.ai.chessy.chessySpot
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.LocalHardwareKeyboard
import com.kaiharimoto.neue.kit.MenuEntry
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tag
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.theme.GroundRest
import com.kaiharimoto.neue.theme.HoldGroundWhile
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.zen.zenDeep
import com.kaiharimoto.neue.zen.zenQuiet

/**
 * The card pool: search at the top, filters under it when asked for, results
 * below as a ruled grid of cards.
 *
 * The keyboard lives here too. With the caret in the search field ↑ and ↓ walk
 * the results and Enter adds the highlighted card — type a name, press Enter,
 * never touch the mouse. That is [NeueState.poolCursor].
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun PoolPane(
    state: DeckBuilderState,
    neue: NeueState,
    drag: NeueDrag,
    onSearchEffects: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    /** The height of everything above the results, for a phone's dock to rest on at its lowest (v1.3.5). */
    onHeader: ((Int) -> Unit)? = null,
) {
    val focus = remember { FocusRequester() }
    val touch = neue.touchFirst
    // A tablet: touch, not a phone (whose dock is wider and keeps its words as they are).
    val tablet = touch && !neue.phone
    val keyboard = LocalHardwareKeyboard.current
    LaunchedEffect(neue.focusSearchTick) {
        if (neue.focusSearchTick > 0) runCatching { focus.requestFocus() }
    }
    // Lying down a phone's lines scroll: what is typed in the search is seen, wherever they stood, and so are the filters as they
    // open (B1059).
    val lying = neue.phone && !neue.posture.isTall
    val lines = rememberScrollState()
    val head = remember { intArrayOf(0) }
    LaunchedEffect(neue.searchFocused, neue.focusSearchTick, state.query) {
        if (lying && neue.searchFocused) lines.scrollTo(0)
    }
    val open = remember { booleanArrayOf(neue.prefs.filtersOpen) }
    LaunchedEffect(neue.prefs.filtersOpen) {
        val opened = neue.prefs.filtersOpen && !open[0]
        open[0] = neue.prefs.filtersOpen
        if (!lying || !opened) return@LaunchedEffect
        // Once they are laid out: before, there is nothing to scroll to.
        withFrameNanos { }
        lines.scrollTo(head[0])
    }
    // The pool's place goes with it: hidden, or a phone's Groups tab, it takes no drop (the red team, 2026-10).
    DisposableEffect(drag) { onDispose { drag.registerPool(Rect.Zero) } }

    // Zen: the search and its controls fade with the chrome; the pool, cards and all, goes at ten seconds.
    val gutter = if (neue.phone || neue.indexStands) 0.dp else RAIL_GUTTER
    Column(
        modifier
            .zenDeep()
            // The soft keyboard pads the pool, never the deck (touch swarm, rec 10).
            .imePadding()
            .onGloballyPositioned { drag.registerPool(it.boundsInWindow()) }
            .chessySpot(ChessyPoint.POOL)
            // A deck card carried over the pool is let go here: the pool says so (touch swarm, rec 12).
            // (said in the count's line: `Let go to remove`, no frame round the pool)
            // aria-busy: the pool is the region that is working while the card pool syncs.
            .let { if (state.isSyncing) it.cursor(CursorMode.BUSY) else it }
            .padding(start = gutter),
    ) {
        PoolLines(lying, lines) {
            Column(
                Modifier.zenQuiet()
                    .let { m -> if (onHeader != null) m.onSizeChanged { onHeader(it.height) } else m }
                    .onSizeChanged { head[0] = it.height }
                    // A tablet's head keeps no inset at its end: the 32 dp between the panes is the gap there, and a 224 pool needs the
                    // width for its count beside Text and Side (four lines before the first card, the coordinator, 2026-12-08).
                    .padding(start = if (neue.phone) 12.dp else 16.dp, end = if (neue.phone) 12.dp else if (tablet) 0.dp else 16.dp, top = if (neue.phone) 4.dp else 12.dp, bottom = NuGrid.unit * 3),
                verticalArrangement = Arrangement.spacedBy(NuGrid.unit),
            ) {
                // Board `01-builder`, three lines: the search with `Filters…  Hide`; the lists with `Text  Side`; the count.
                PoolSearchLine(
                    query = state.query,
                    onQuery = {
                        state.onQueryChange(it)
                        neue.poolCursor = 0
                    },
                    placeholder = if (state.index.size > 0) "Search ${"%,d".format(state.index.size)} cards" else "Search cards",
                    touch = touch,
                    phone = neue.phone,
                    facets = state.filter.activeFacetCount,
                    filtersOpen = neue.prefs.filtersOpen,
                    onFilters = { neue.update { it.copy(filtersOpen = !it.filtersOpen) } },
                    onAdvanced = { neue.studio = Studio(focus = !neue.touchFirst) },
                    onHide = { neue.update { it.copy(poolVisible = false) } },
                    // A tablet's Advanced is under Filters, in the filters' own panel (the coordinator, 2026-12-08: a 224 pool's
                    // head took six lines before its first card).
                    advanced = !tablet,
                    focusRequester = focus,
                    onFocusChange = {
                        neue.searchFocused = it
                        state.onTextFieldFocusChanged(it)
                    },
                )
                val shown = state.results.size
                val meta = buildString {
                    // A tablet's 224 pool writes it as the kit's "i / n" ("Artwork 1 / 2"), so it fits beside Text and Side.
                    append(if (shown < state.matchCount) "$shown${if (tablet) " / " else " of "}${"%,d".format(state.matchCount)}" else "%,d".format(state.matchCount))
                    if (state.searchEffects && state.effectMatchCount > 0) append(" · ${state.effectMatchCount} by text")
                    // Side mode can be seen, not only the word's shade (rec 17).
                    if (touch && neue.prefs.poolToSide) append(" · double-tap adds to side")
                    // The pool's sync lives here since the title bar gave it up.
                    if (state.isSyncing) append(" · syncing")
                }
                // The lists, then Text and Side; in a pool too narrow for both on one line the two words take the next (slice 4c:
                // beside the lists in a row, a pool 224 wide cut "All cards" short). On a tablet the count shares their line.
                FlowRow(
                    horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    verticalArrangement = Arrangement.spacedBy(NuGrid.unit * 2),
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    ListsRow(neue)
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(NuGrid.unit * 2)) {
                        // Also the words printed on the card, and a pool that adds to the side deck (kai, 1.0.14): each a word that
                        // stays on, Medium while on (NEUE-UI §6.5).
                        Tip("Also match the words printed on the card. Prefix name: or text: to choose one") {
                            Toggle(state.searchEffects, onSearchEffects, name = "Text", bar = true)
                        }
                        Tip(if (neue.prefs.poolToSide) "Adding to the side deck. Shift adds to the main" else "Add to the side deck with right-click and Enter. Shift adds to the main") {
                            Toggle(neue.prefs.poolToSide, { on -> neue.update { it.copy(poolToSide = on) } }, name = if (touch && neue.prefs.poolToSide) "To side" else "Side", bar = true)
                        }
                    }
                    // Its own item, so where it does not fit beside them it takes the next line whole, never cut.
                    if (tablet) Label(if (drag.overPool) "Let go to remove" else meta, quiet = !drag.overPool)
                }
                if (!tablet) Label(if (drag.overPool) "Let go to remove" else meta, quiet = !drag.overPool)
            }
            if (neue.prefs.filtersOpen) {
                // A tablet's Advanced, under Filters: the search pop-out with every filter and the card read large.
                if (tablet) Action("Advanced", { neue.studio = Studio(focus = false) }, Modifier.padding(start = 16.dp), opens = true, caption = "Advanced search")
                // Every facet is a long panel: it scrolls within the upper part of the pool,
                // and the results keep the rest.
                val scroll = rememberScrollState()
                // On a phone at most a share of what is under the header, so a row of results stays (the red team, 2026-10).
                Box(Modifier.zenQuiet().fillMaxWidth().let { if (lying) it else if (neue.phone) it.filterRoom() else it.heightIn(max = FILTERS_MOST) }) {
                    // Read by the rules in force (Phase G): the panel says which, and offers Legal only and Genesys points.
                    FilterPanel(state.withRules(state.filter), { state.onFilterChange(it.copy(rules = null, today = "", banSource = null)) }, state.index, Modifier.let { if (lying) it else it.verticalScroll(scroll) }.padding(16.dp))
                    if (!lying) ScrollbarFor(scroll)
                }
            }
        }
        val grid = rememberLazyGridState()
        // Material's ground holds still while the pool scrolls (MATERIAL.md §6).
        HoldGroundWhile(GroundRest.Why.SCROLL) { grid.isScrollInProgress }
        // A finger scrolling the results is done typing (touch swarm, rec 10).
        val focusManager = androidx.compose.ui.platform.LocalFocusManager.current
        LaunchedEffect(grid.isScrollInProgress) {
            if (grid.isScrollInProgress && neue.touchFirst && neue.searchFocused) focusManager.clearFocus()
        }
        val cursor = neue.poolCursor.coerceIn(0, (state.results.size - 1).coerceAtLeast(0))
        // How many cards a row holds as drawn, for the arrow keys; and a selection the
        // arrows moved off the visible rows is scrolled back into view.
        LaunchedEffect(grid) {
            snapshotFlow { grid.layoutInfo.visibleItemsInfo.maxOfOrNull { it.column } }
                .collect { max -> if (max != null) neue.poolColumns = max + 1 }
        }
        val selectedRow = (neue.selection as? Selection.InPool)?.row
        LaunchedEffect(selectedRow) {
            val row = selectedRow ?: return@LaunchedEffect
            val visible = grid.layoutInfo.visibleItemsInfo
            if (visible.isNotEmpty() && (row < visible.first().index || row > visible.last().index)) grid.scrollToItem(row)
        }
        LaunchedEffect(cursor, state.results) {
            val visible = grid.layoutInfo.visibleItemsInfo
            if (visible.isNotEmpty() && (cursor < visible.first().index || cursor > visible.last().index)) {
                grid.scrollToItem(cursor)
            }
        }

        Box(Modifier.weight(1f).fillMaxWidth()) {
            when {
                state.index.size == 0 -> Column(Modifier.fillMaxSize().padding(16.dp), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                    // In words while it comes (NEUE-UI §6.15), where a hatch stood.
                    if (state.isSyncing) Working("Fetching the card pool") else Words(state.syncMessage ?: "No card pool yet")
                }
                state.results.isEmpty() -> Column(Modifier.padding(24.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    val list = neue.list(neue.prefs.poolList)
                    if (list != null && list.ids.isEmpty()) {
                        Title("Nothing on it yet.", maxLines = 2)
                        Words("Press L on any card, or use its menu, to put it on ${list.name}. Or search for cards to add.")
                        Action("Add cards", { neue.studio = Studio(list.id, focus = !neue.touchFirst) }, Modifier.flushStart())
                    } else {
                        Title("No matches.", maxLines = 2)
                        Words("Try fewer words, or turn off a filter.")
                    }
                }
                else -> {
                    val columns = neue.prefs.poolColumns
                    // The pool's taps are counted together: a double-tap adds, each tap after it adds again (rec 11).
                    val taps = rememberTapSurface(repeats = true)
                    val deckWidth = neue.deckCardWidth
                    // On phones use the actual pool width, including a narrow pane in landscape.
                    val target = if (deckWidth.isSpecified) deckWidth else 96.dp
                    LazyVerticalGrid(
                        columns = when {
                            neue.phone -> DeckSized(target, neue.phoneCardSize, columns)
                            columns > 0 -> GridCells.Fixed(columns)
                            else -> DeckSized(target)
                        },
                        state = grid,
                        modifier = Modifier.fillMaxSize().padding(end = 12.dp),
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(start = 16.dp, top = 12.dp, bottom = 16.dp, end = 4.dp),
                    ) {
                        itemsIndexed(state.results, key = { _, card -> card.id.value }) { i, card ->
                            val left = state.remaining(card)
                            // The keyboard's cursor in the results: never under the search pop-out, whose
                            // field has the keys (B604); on a tablet only with a keyboard, and
                            // then an outline, never a second selection (rec 17).
                            val cursorHere = neue.searchFocused && neue.studio == null && i == cursor
                            val selected = (neue.selection as? Selection.InPool)?.card?.id == card.id || cursorHere && !touch
                            val outlined = cursorHere && touch && keyboard
                            val held = drag.held?.let { it.from == null && it.card.id == card.id } == true
                            val press = rememberPress()
                            NeueCard(
                                card = card,
                                modifier = Modifier
                                    // Over its neighbours, so the selection's frame is seen whole (1.0.41).
                                    .zIndex(if (selected) 1f else 0f)
                                    .aspectRatio(CARD_RATIO)
                                    .cardPointer(
                                        card = card,
                                        neue = neue,
                                        drag = drag,
                                        from = null,
                                        index = i,
                                        target = MouseTarget.POOL,
                                        press = press,
                                        onAction = { action, at ->
                                            if (action == MouseAction.SELECT) neue.poolCursor = i
                                            CardActions.onPool(action, at, card, i, state, neue)
                                        },
                                        dragEnabled = left > 0,
                                        taps = taps,
                                    ),
                                motion = press::pose,
                                artChip = false,
                                format = state.format,
                                marks = state.marks,
                                copies = state.copiesInDeck(card.id),
                                selected = selected,
                                outlined = outlined,
                                dimmed = left <= 0 || held,
                                foil = neue.prefs.foil,
                            )
                        }
                    }
                    Box(Modifier.matchParentSize().zenQuiet()) { ScrollbarFor(grid) }
                }
            }
        }
    }
}

/** The most of the pool's height the filters take on the desk and tablet. */
private val FILTERS_MOST = 380.dp

/** On a phone the filters take at most this share of the room under the pool's header. */
private const val PHONE_FILTER_SHARE = 0.45f

/** The least of a row of cards that stays under the pool's own lines on a phone lying down, and the least of the lines: the search. */
private val ROW_STAYS = 64.dp
private val HEAD_LEAST = 56.dp

/**
 * The pool's own lines, and the filters under them. On a phone [lying] down they are most of its height, and all of it with larger
 * letters: a row of cards stays, and they scroll over it by [scroll] (B1059). Upright, the dock's Pool has the room.
 */
@Composable
private fun PoolLines(lying: Boolean, scroll: ScrollState, content: @Composable () -> Unit) {
    if (lying) Column(Modifier.rowStays().verticalScroll(scroll)) { content() } else content()
}

/** At most what leaves [ROW_STAYS] of the column, and never less than [HEAD_LEAST]. */
private fun Modifier.rowStays(): Modifier = layout { measurable, constraints ->
    val most = (constraints.maxHeight - ROW_STAYS.roundToPx()).coerceAtLeast(HEAD_LEAST.roundToPx()).coerceAtMost(constraints.maxHeight)
    val placeable = measurable.measure(constraints.copy(minHeight = 0, maxHeight = most))
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}

/** The filters' box on a phone: [FILTERS_MOST] or [PHONE_FILTER_SHARE] of what the column has left, whichever is less. */
private fun Modifier.filterRoom(): Modifier = layout { measurable, constraints ->
    var most = FILTERS_MOST.roundToPx()
    if (constraints.hasBoundedHeight) most = minOf(most, (constraints.maxHeight * PHONE_FILTER_SHARE).toInt())
    val cap = most.coerceIn(constraints.minHeight, constraints.maxHeight)
    val placeable = measurable.measure(constraints.copy(maxHeight = cap))
    layout(placeable.width, placeable.height) { placeable.place(0, 0) }
}

/** Empty paper between the window's edge and the pool, while the rail comes out at that edge. */
private val RAIL_GUTTER = 32.dp

/**
 * As many columns as cards of about [target] fill, rounded to the nearest:
 * a pool read at the deck's own scale. `Adaptive` would only ever round the
 * count down, and so draw every card larger than asked.
 */
private data class DeckSized(private val target: Dp, val phone: PhoneCardSize? = null, val requested: Int = 0) : GridCells {
    override fun Density.calculateCrossAxisCellSizes(availableSize: Int, spacing: Int): List<Int> {
        val want = target.roundToPx().coerceAtLeast(1)
        val count = phone?.poolColumns(availableSize.toDp().value, requested)
            ?: kotlin.math.round((availableSize + spacing).toFloat() / (want + spacing)).toInt().coerceIn(2, 12)
        val cell = (availableSize - spacing * (count - 1)) / count
        val extra = (availableSize - spacing * (count - 1)) % count
        return List(count) { if (it < extra) cell + 1 else cell }
    }
}

/**
 * What the pool is drawn from (kai, 1.0.19: "a custom list of cards … for
 * consideration and toggle the custom list"): every card, or one of the lists.
 * Each list is a tag with its count; a click shows it, a right-click edits or
 * deletes it, and **+ List** starts one. **Add cards** opens the search pop-out
 * adding to the list showing.
 */
@OptIn(ExperimentalLayoutApi::class, ExperimentalComposeUiApi::class)
@Composable
private fun ListsRow(neue: NeueState) {
    val lists = neue.prefs.cardLists
    val showing = neue.list(neue.prefs.poolList)
    // A finger's tags are 32dp and 12dp apart (touch swarm, rec 18); the desk's a size down.
    val touch = neue.touchFirst
    val gap = if (touch) TouchMetrics.CHIP_GAP.dp else 4.dp
    val tag = if (touch) Modifier else Modifier.height(24.dp)
    FlowRow(horizontalArrangement = Arrangement.spacedBy(gap), verticalArrangement = Arrangement.spacedBy(gap), itemVerticalAlignment = Alignment.CenterVertically) {
        Tag("All cards", showing == null && neue.likeness == null, { neue.showList(null) }, tag, caption = "Every card")
        // "Like this" (Phase G, G.7): its label as a tag, shown, until a press puts it away.
        neue.likeness?.let { like -> Tag(like.label, true, { neue.likeness = null }, tag, count = "${like.ids.size}", caption = "Every card") }
        lists.forEach { list ->
            var at by remember { mutableStateOf(Offset.Zero) }
            Tip(if (touch) "Hold to add cards to it or delete it" else "Right-click to add cards to it or delete it. L puts the card you are reading on it") {
                Tag(
                    list.name,
                    showing?.id == list.id,
                    { neue.showList(if (showing?.id == list.id) null else list.id) },
                    tag
                        .onGloballyPositioned { at = it.boundsInWindow().bottomLeft + Offset(0f, 4f) }
                        // Right-click, or a finger held on the tag (1.3.0).
                        .onContextMenu {
                            run {
                                neue.menu = MenuSpec(
                                    at,
                                    listOf(
                                        MenuEntry("Add cards…") { neue.studio = Studio(list.id, focus = !neue.touchFirst) },
                                        MenuEntry(if (showing?.id == list.id) "Show every card" else "Show in the pool", hint = "Shift L") { neue.showList(if (showing?.id == list.id) null else list.id) },
                                        MenuEntry("Delete “${list.name}”", danger = true, separatorBefore = true) { neue.deleteList(list.id) },
                                    ),
                                )
                            }
                        },
                    count = "${list.ids.size}",
                    caption = if (showing?.id == list.id) "Every card" else "Show",
                )
            }
        }
        Action("New list", { neue.showList(neue.newList()) })
        if (showing != null) Action("Add cards", { neue.studio = Studio(showing.id, focus = !neue.touchFirst) }, goes = true)
    }
}

/** The least width the pool's search field keeps on one line with its words; below it the field takes a line of its own. */
internal val SEARCH_FIELD_MIN = NuGrid.unit * 30

/**
 * The pool's search line (board `01-builder`): the field, `/`, `Filters…`, `Advanced…` and `Hide`. On a tablet Hide stands
 * before the field, so a tap beside Advanced never hides the pool (touch swarm, rec 17); a phone's dock is put away by its
 * grabber, not hidden (v1.3.5). On a narrow pool (a tablet's) the field takes a line of its own with the words under it:
 * in one row they once left it no width, and a finger's tap meant for it opened the filters (slice 4a's emulator walk).
 * `PoolSearchTargetTest` holds the field to a finger's size at the tablet's, the phone's and the desk's widths.
 */
@Composable
internal fun PoolSearchLine(
    query: String,
    onQuery: (String) -> Unit,
    placeholder: String,
    touch: Boolean,
    phone: Boolean,
    facets: Int,
    filtersOpen: Boolean,
    onFilters: () -> Unit,
    onAdvanced: () -> Unit,
    onHide: () -> Unit,
    /** Advanced among the words; a tablet's is under Filters instead. */
    advanced: Boolean = true,
    focusRequester: FocusRequester? = null,
    onFocusChange: (Boolean) -> Unit = {},
) {
    SearchLine(
        minField = SEARCH_FIELD_MIN,
        gap = NuGrid.unit * 2,
        // A tablet's Hide is the first of the words, so in a narrow pool it wraps with them rather than standing beside
        // two lines of them (slice 4c).
        lead = {},
        field = {
            Field(
                value = query,
                onValueChange = onQuery,
                placeholder = placeholder,
                focusRequester = focusRequester,
                onFocusChange = onFocusChange,
                modifier = Modifier.fillMaxWidth(),
                imeAction = androidx.compose.ui.text.input.ImeAction.Search,
            )
        },
    ) {
        if (touch && !phone) Tip("Hide the pool") { Action("Hide", onHide, caption = "Hide the pool") }
        Keys("/")
        // The filters, out under the search (Medium while out or in use), and the search pop-out (1.0.19).
        Action(
            if (facets > 0) "Filters $facets" else "Filters",
            onFilters,
            opens = true,
            toggled = filtersOpen || facets > 0,
            caption = if (filtersOpen) "Fold the filters" else "Every filter, under the search",
        )
        if (advanced) Tip("Advanced search: every filter, and the card read large", kbd = DeskShortcuts.chordFor(DeskAction.ADVANCED_SEARCH)?.let(DeskShortcuts::kbd)) {
            Action("Advanced", onAdvanced, opens = true, caption = "Advanced search")
        }
        // Hidden from where it stands (kai, 1.0.19), rather than from the window's bar.
        if (!touch) {
            Tip("Hide the pool", kbd = DeskShortcuts.chordFor(DeskAction.TOGGLE_POOL)?.let(DeskShortcuts::kbd)) {
                Action("Hide", onHide, caption = "Hide the pool")
            }
        }
    }
}

/**
 * The pool's search and its words: one line while the field keeps [minField], else the field on a line of its own and
 * [lead] and [trail] under it. A tablet's pool is narrow, and in one row the words squeezed the field to nothing, so a
 * tap meant for it landed on Filters (the emulator walk on slice 4a).
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun SearchLine(
    minField: Dp,
    gap: Dp,
    lead: @Composable () -> Unit,
    field: @Composable () -> Unit,
    trail: @Composable () -> Unit,
) {
    Layout(
        content = {
            Row(verticalAlignment = Alignment.CenterVertically) { lead() }
            Box { field() }
            // Its words wrap rather than run out of the pane: a pool 224 wide holds Hide, Filters and Advanced on two lines.
            FlowRow(
                horizontalArrangement = Arrangement.spacedBy(gap),
                verticalArrangement = Arrangement.spacedBy(gap),
                itemVerticalAlignment = Alignment.CenterVertically,
            ) { trail() }
        },
    ) { m, c ->
        val g = gap.roundToPx()
        val loose = c.copy(minWidth = 0, minHeight = 0)
        val leadP = m[0].measure(loose)
        val leadW = if (leadP.width > 0) leadP.width + g else 0
        val trailP = m[2].measure(if (c.hasBoundedWidth) loose.copy(maxWidth = (c.maxWidth - leadW).coerceAtLeast(0)) else loose)
        val width = if (c.hasBoundedWidth) c.maxWidth else leadW + minField.roundToPx() + g + trailP.width
        val room = width - leadW - trailP.width - g
        if (room >= minField.roundToPx()) {
            val fieldP = m[1].measure(Constraints(minWidth = room, maxWidth = room, maxHeight = c.maxHeight))
            val h = maxOf(leadP.height, fieldP.height, trailP.height)
            layout(width, h) {
                leadP.place(0, (h - leadP.height) / 2)
                fieldP.place(leadW, (h - fieldP.height) / 2)
                trailP.place(leadW + room + g, (h - trailP.height) / 2)
            }
        } else {
            val fieldP = m[1].measure(Constraints(minWidth = width, maxWidth = width, maxHeight = c.maxHeight))
            val second = maxOf(leadP.height, trailP.height)
            val h = fieldP.height + g + second
            layout(width, h) {
                fieldP.place(0, 0)
                val y = fieldP.height + g
                leadP.place(0, y + (second - leadP.height) / 2)
                trailP.place(leadW, y + (second - trailP.height) / 2)
            }
        }
    }
}
