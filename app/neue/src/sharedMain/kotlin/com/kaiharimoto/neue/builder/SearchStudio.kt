package com.kaiharimoto.neue.builder

import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.itemsIndexed
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import com.kaiharimoto.mastertool.core.input.DeskTouch
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.PointerEventType
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.MuText
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.onPointer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.EffectKinds
import com.kaiharimoto.mastertool.core.search.SearchOutcome
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.Mono
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.theme.LocalMuFonts
import com.kaiharimoto.neue.theme.Mu
import com.kaiharimoto.neue.theme.MuType
import com.kaiharimoto.neue.theme.NuGrid
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * The search pop-out (kai, 1.0.19: "an advanced card search pop out that focuses
 * the screen on searching with a dedicated layout. it should incorporate elements
 * from the inspector as well"). The window given over to one question — which
 * card? — in three columns:
 *
 * - **the filters**, every one of them, always open (`FilterPanel`, the pool's own);
 * - **the results**, many to a row and a thousand deep, rather than the pool's 150;
 * - **the card**, read large: the inspector's picture, artwork switch, heading,
 *   text, what it is filed under (a click filters by it, here), what it does
 *   (`EffectKinds`), the copies in the deck — and the actions.
 *
 * It keeps its own query and filter, starting from the pool's, so a search here
 * does not disturb the pool. It adds to the deck, or — opened on a list, which is
 * how kai asked for cards to get onto one ("a separate pop out that lets you
 * search and add cards to the list") — to that list: a double-click is the add,
 * a right-click the card's whole menu. Esc or Done closes it.
 */
@OptIn(ExperimentalComposeUiApi::class, ExperimentalLayoutApi::class)
@Composable
fun SearchStudio(state: DeckBuilderState, neue: NeueState) {
    val studio = neue.studio ?: return
    val c = Mu.colors
    val list = neue.list(studio.listId)
    val memory = neue.studioMemory
    var query by remember { mutableStateOf(memory?.query ?: state.query) }
    var filter by remember { mutableStateOf(memory?.filter ?: state.filter.copy(onlyIds = null)) }
    var onlyList by remember { mutableStateOf(memory?.onlyList ?: false) }
    LaunchedEffect(query, filter, onlyList) { neue.studioMemory = com.kaiharimoto.neue.StudioMemory(query, filter, onlyList) }
    var outcome by remember { mutableStateOf(SearchOutcome.EMPTY) }
    val listIds = list?.ids
    LaunchedEffect(query, filter, onlyList, listIds, state.index, state.format, state.searchEffects) {
        delay(90)
        val f = state.withRules(filter).copy(format = state.format, onlyIds = if (onlyList && listIds != null) listIds.toSet() else null)
        val scope = if (state.searchEffects) SearchScope.ALL else SearchScope.NAMES
        outcome = withContext(Dispatchers.Default) { state.index.search(query, f, scope, limit = STUDIO_LIMIT) }
    }
    var hovered by remember { mutableStateOf<Card?>(null) }
    var picked by remember { mutableStateOf<Card?>(null) }
    val reading = hovered ?: picked ?: outcome.cards.firstOrNull()
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (studio.focus) runCatching { focus.requestFocus() } }

    // What a double-click and Enter do: into the deck, or onto the list.
    fun primary(card: Card) {
        if (list != null) neue.toggleOnList(card, list.id) else CardActions.add(state, card)
    }

    // Narrower than a filter column, the results and a reading pane side by side (a phone,
    // v1.3.5): the results alone, the filters a sheet over them, and a tapped card read
    // in a sheet of its own.
    var filtersOut by remember { mutableStateOf(false) }
    var readingOut by remember { mutableStateOf(false) }
    // Narrow, a tap's sheet waits out the double-tap, which adds instead (the red team, 2026-10:
    // the sheet came up under the second tap). As `NeueState.viewSoon` waits on a phone's tap.
    val sheetScope = rememberCoroutineScope()
    val readSoon = remember { arrayOfNulls<Job>(1) }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .background(c.paper)
            // The page under it hears nothing while this is up.
            .pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } },
    ) {
        val narrow = maxWidth < 760.dp
        Column(Modifier.fillMaxSize()) {
            if (narrow) {
                Row(
                    Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Field(value = query, onValueChange = { query = it }, modifier = Modifier.weight(1f), placeholder = if (list != null) "Add to ${list.name}" else "A name, or text:", focusRequester = focus, onFocusChange = { neue.searchFocused = it }, onSubmit = { outcome.cards.firstOrNull()?.let(::primary) }, imeAction = androidx.compose.ui.text.input.ImeAction.Search)
                    Action("Done", { neue.studio = null }, primary = true)
                }
                FlowRow(
                    Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    Label(if (outcome.truncated) "${outcome.cards.size} of ${"%,d".format(outcome.matchCount)}" else "%,d".format(outcome.matchCount))
                    Toggle(state.searchEffects, state::onSearchEffectsChange, name = "Text", bar = true)
                    val facets = filter.activeFacetCount
                    Action(if (facets > 0) "Filters ($facets)" else "Filters", { filtersOut = true })
                    if (list != null) {
                        Choice.row(onlyList, listOf(false, true), { if (it) "On the list · ${list.ids.size}" else "Every card" }, { onlyList = it })
                    }
                }
            } else Row(
                Modifier.fillMaxWidth().height(72.dp).padding(horizontal = 32.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(20.dp),
            ) {
                Label(if (list != null) "Adding to ${list.name}" else "Search")
                Field(value = query, onValueChange = { query = it }, modifier = Modifier.weight(1f), placeholder = "A name, or words from the text — name: and text: choose one", focusRequester = focus, onFocusChange = { neue.searchFocused = it }, onSubmit = { outcome.cards.firstOrNull()?.let(::primary) }, textStyle = MuType.h2(LocalMuFonts.current), imeAction = androidx.compose.ui.text.input.ImeAction.Search)
                Label(if (outcome.truncated) "${outcome.cards.size} of ${"%,d".format(outcome.matchCount)}" else "%,d".format(outcome.matchCount))
                Tip("Also match the words printed on the card") {
                    Toggle(state.searchEffects, state::onSearchEffectsChange, name = "Text", bar = true)
                }
                if (list != null) {
                    Choice.row(onlyList, listOf(false, true), { if (it) "On the list · ${list.ids.size}" else "Every card" }, { onlyList = it })
                }
                Action("Done", { neue.studio = null }, primary = true)
            }
            // No rule under the bar: the space under it says where the page begins (§6.13).
            Row(Modifier.weight(1f).fillMaxWidth()) {
                // The filters, always open.
                val filterScroll = rememberScrollState()
                if (!narrow) {
                    Box(Modifier.width(340.dp).fillMaxHeight()) {
                        FilterPanel(state.withRules(filter), { filter = it.copy(rules = null, today = "", banSource = null) }, state.index, Modifier.verticalScroll(filterScroll).padding(24.dp))
                        ScrollbarFor(filterScroll)
                    }
                    Space(width = NuGrid.pane)
                }
                // The results.
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    val grid = rememberLazyGridState()
                    LaunchedEffect(query, filter, onlyList) { grid.scrollToItem(0) }
                    if (outcome.cards.isEmpty()) {
                        Column(Modifier.padding(32.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            MuText(if (onlyList) "Nothing on it yet." else "No matches.", style = MuType.h1(LocalMuFonts.current))
                            Words(if (onlyList) "Show every card, find one, and double-click it to put it on the list." else "Try fewer words, or turn off a filter.")
                        }
                    } else {
                        val taps = rememberTapSurface(repeats = false)
                        LazyVerticalGrid(
                            columns = GridCells.Adaptive(if (narrow) 96.dp else 132.dp),
                            state = grid,
                            modifier = Modifier.fillMaxSize().padding(end = if (narrow) 0.dp else 12.dp),
                            contentPadding = PaddingValues(if (narrow) 12.dp else 24.dp),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                            verticalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            itemsIndexed(outcome.cards, key = { _, card -> card.id.value }) { _, card ->
                                val onList = listIds?.contains(card.id.value) == true
                                var origin by remember { mutableStateOf(Offset.Zero) }
                                Box(
                                    Modifier
                                        .aspectRatio(CARD_RATIO)
                                        .onGloballyPositioned { origin = it.positionInWindow() }
                                        .onPointer(PointerEventType.Enter) { hovered = card }
                                        .onPointer(PointerEventType.Exit) { if (hovered == card) hovered = null }
                                        .onContextMenu { local -> neue.menu = MenuSpec(origin + local, CardActions.poolMenu(card, state, neue)) }
                                        .surfaceTaps(taps, onTap = {
                                            picked = card
                                            readSoon[0]?.cancel()
                                            if (narrow) {
                                                readSoon[0] = sheetScope.launch {
                                                    delay(DeskTouch.PHONE_VIEW_MS)
                                                    readingOut = true
                                                }
                                            }
                                        }, onDoubleTap = {
                                            readSoon[0]?.cancel()
                                            picked = card
                                            primary(card)
                                        })
                                        .cursorPointer(caption = if (list != null) (if (onList) "Take off" else "Put on") else "Read"),
                                ) {
                                    NeueCard(
                                        card = card,
                                        modifier = Modifier.fillMaxSize(),
                                        format = state.format,
                                        marks = state.marks,
                                        copies = state.copiesInDeck(card.id),
                                        selected = card == picked,
                                        dimmed = list == null && state.remaining(card) <= 0,
                                        foil = neue.prefs.foil,
                                    )
                                    // On the list: an inverted tick in the corner, the way a chosen cover is numbered.
                                    if (onList) {
                                        Box(Modifier.align(Alignment.TopStart).padding(6.dp).background(c.ink).padding(horizontal = 6.dp, vertical = 2.dp)) {
                                            Mono("✓", color = c.paper)
                                        }
                                    }
                                }
                            }
                        }
                        ScrollbarFor(grid)
                    }
                }
                if (!narrow) {
                    Space(width = NuGrid.pane)
                    // The card, read large.
                    Box(Modifier.width(420.dp).fillMaxHeight()) {
                        reading?.let { card -> Reading(card, state, neue, list?.id, { filter = it }, filter) }
                    }
                }
            }
        }
        // Narrow: the filters and the card read each come up as a sheet over the results.
        if (narrow && (filtersOut || readingOut && picked != null)) {
            Column(Modifier.fillMaxSize().background(c.paper)) {
                Row(
                    Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Label(if (filtersOut) "Filters" else "Card", Modifier.weight(1f), quiet = true)
                    Action("Results", { filtersOut = false; readingOut = false }, primary = true)
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (filtersOut) {
                        val sheetScroll = rememberScrollState()
                        FilterPanel(state.withRules(filter), { filter = it.copy(rules = null, today = "", banSource = null) }, state.index, Modifier.verticalScroll(sheetScroll).padding(16.dp))
                        ScrollbarFor(sheetScroll)
                    } else {
                        picked?.let { card -> Reading(card, state, neue, list?.id, { filter = it; readingOut = false }, filter) }
                    }
                }
            }
        }
    }
}

/** How many results the pop-out lists: enough to scroll through a whole archetype and then some. */
private const val STUDIO_LIMIT = 1000

/**
 * The card being read in the pop-out: the inspector's parts, and what can be done
 * with it — into the deck, onto the side, onto or off the list.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Reading(card: Card, state: DeckBuilderState, neue: NeueState, listId: String?, onFilter: (CardFilter) -> Unit, filter: CardFilter) {
    val c = Mu.colors
    val scroll = rememberScrollState()
    Box(Modifier.fillMaxSize()) {
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            NeueCard(card, Modifier.fillMaxWidth().aspectRatio(CARD_RATIO), format = state.format, foil = neue.prefs.foil, marks = state.marks)
            ArtSwitch(card, neue)
            CardHeading(card, standing = state.standingOf(card))
            SelectionContainer { Words(card.description.ifBlank { "No card text." }) }
            // The actions, the add first — or the list's, when the pop-out is adding to one.
            val home = card.requiredSection()
            val left = state.remaining(card)
            val list = neue.list(listId) ?: neue.activeList
            FlowRow(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                val onList = list != null && card.id.value in list.ids
                if (listId != null && list != null) {
                    Action(if (onList) "Take off ${list.name}" else "Put on ${list.name}", { neue.toggleOnList(card, list.id) }, primary = true)
                }
                Action("Add to ${home.displayName.lowercase()} deck", { CardActions.add(state, card) }, primary = true, enabled = left > 0 && state.canDrop(card, null, home), reason = if (left <= 0) "No copies left" else "${home.displayName} deck is full")
                Action("Add to side", { CardActions.add(state, card, toSide = true) }, enabled = left > 0 && state.canDrop(card, null, DeckSection.SIDE), reason = if (left <= 0) "No copies left" else "Side deck is full")
                if (listId == null) {
                    Action(if (list == null) "Put on a new list" else if (onList) "Take off ${list.name}" else "Put on ${list.name}", { neue.toggleOnList(card, list?.id) })
                }
            }
            // What it is filed under: a click narrows the results to it, here.
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Label("Filed under", quiet = true)
                FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    card.race?.let { race ->
                        if (card.category == CardCategory.MONSTER) {
                            Action(race, { onFilter(filter.copy(races = filter.races + race)) }, Modifier.height(24.dp), toggled = race in filter.races, caption = "Filter")
                        } else {
                            Action(race, { onFilter(filter.copy(properties = filter.properties + race)) }, Modifier.height(24.dp), toggled = race in filter.properties, caption = "Filter")
                        }
                    }
                    if (card.category == CardCategory.MONSTER && card.attribute != Attribute.UNKNOWN) {
                        val a = card.attribute
                        Action(a.name.lowercase().replaceFirstChar { it.uppercase() }, { onFilter(filter.copy(attributes = filter.attributes + a)) }, Modifier.height(24.dp), toggled = a in filter.attributes, caption = "Filter")
                    }
                    card.archetype?.let { a -> Action(a, { onFilter(filter.copy(archetypes = filter.archetypes + a)) }, Modifier.height(24.dp), toggled = a in filter.archetypes, caption = "Filter") }
                }
            }
            val kinds = remember(card) { EffectKinds.of(card) }
            if (kinds.isNotEmpty()) {
                Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                    Label("What it does", quiet = true)
                    FlowRow(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                        kinds.forEach { kind -> Action(kind.label, { onFilter(filter.copy(effects = filter.effects + kind)) }, Modifier.height(24.dp), toggled = kind in filter.effects, caption = "Filter") }
                    }
                }
            }
            Space(height = NuGrid.line)
            Copies(card, state)
        }
        ScrollbarFor(scroll)
    }
}
