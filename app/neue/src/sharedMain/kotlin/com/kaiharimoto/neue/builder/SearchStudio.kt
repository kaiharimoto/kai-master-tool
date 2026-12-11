package com.kaiharimoto.neue.builder

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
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
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.selection.SelectionContainer
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusProperties
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardCategory
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.core.search.CardFilter
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.mastertool.core.search.EffectKinds
import com.kaiharimoto.mastertool.core.search.SearchOutcome
import com.kaiharimoto.mastertool.core.search.SearchScope
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Field
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.kit.ScrollbarFor
import com.kaiharimoto.neue.kit.Space
import com.kaiharimoto.neue.kit.Tip
import com.kaiharimoto.neue.kit.Title
import com.kaiharimoto.neue.kit.Toggle
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.onContextMenu
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuType
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext

/**
 * The search pop-out (kai, 1.0.19: "an advanced card search pop out that focuses
 * the screen on searching with a dedicated layout. it should incorporate elements
 * from the inspector as well"). The window given over to one question — which
 * card? — in three columns:
 *
 * - **the filters**, every one of them, always open (`FilterPanel`, the pool's own);
 * - **the results**, a named index with portraits, up to a thousand cards;
 * - **the card**, read large: the inspector's picture, artwork switch, heading,
 *   text, what it is filed under (a click filters by it, here), what it does
 *   (`EffectKinds`), the copies in the deck — and the actions.
 *
 * It keeps its own query and filter, starting from the pool's, so a search here
 * does not disturb the pool. Searching and choosing a result only read it.
 * The reading pane and the card's context menu name each destination explicitly.
 */
@OptIn(ExperimentalComposeUiApi::class, ExperimentalLayoutApi::class)
@Composable
fun SearchStudio(state: DeckBuilderState, neue: NeueState) {
    val studio = neue.studio ?: return
    val list = neue.list(studio.listId)
    val memory = neue.studioMemory
    var query by remember { mutableStateOf(memory?.query ?: state.query) }
    var filter by remember { mutableStateOf(memory?.filter ?: state.filter.copy(onlyIds = null)) }
    var onlyList by remember { mutableStateOf(memory?.onlyList ?: false) }
    LaunchedEffect(query, filter, onlyList) { neue.studioMemory = com.kaiharimoto.neue.StudioMemory(query, filter, onlyList) }
    val listIds = list?.ids
    val allowed = remember(onlyList, listIds) { listIds?.takeIf { onlyList }?.toSet() }
    val rules = state.rulesInForce
    val appliedFilter = remember(filter, rules, state.today, allowed) {
        state.withRules(filter).copy(format = rules.format, onlyIds = allowed)
    }
    val request = StudioQuery(query, state.index, appliedFilter, if (state.searchEffects) SearchScope.ALL else SearchScope.NAMES)
    var settled by remember(request) { mutableStateOf<SearchOutcome?>(null) }
    val outcome = settled
    var picked by remember { mutableStateOf<Int?>(null) }
    val reading = remember(outcome, picked) {
        outcome?.cards?.let { cards -> cards.firstOrNull { it.id.value == picked } ?: cards.firstOrNull() }
    }
    var focusAt by remember { mutableStateOf<Int?>(null) }
    var readingOut by remember { mutableStateOf<Int?>(null) }
    var submitted by remember { mutableStateOf(0) }
    var submitPending by remember { mutableStateOf(false) }
    val submit: () -> Unit = { submitPending = true; submitted++ }
    LaunchedEffect(request, submitted) {
        val enter = submitPending
        submitPending = false
        focusAt = null
        if (!enter) delay(90)
        val found = withContext(Dispatchers.Default) { request.index.search(request.text, request.filter, request.scope, limit = STUDIO_LIMIT) }
        settled = found
        if (readingOut != null && found.cards.none { it.id.value == readingOut }) readingOut = null
        if (enter) {
            picked = found.cards.firstOrNull()?.id?.value
            if (picked != null) focusAt = 0
        } else if (found.cards.none { it.id.value == picked }) {
            picked = found.cards.firstOrNull()?.id?.value
        }
    }
    val focus = remember { FocusRequester() }
    LaunchedEffect(Unit) { if (studio.focus) runCatching { focus.requestFocus() } }

    // Narrower than a filter column, the results and a reading pane side by side (a phone,
    // v1.3.5): the results alone, the filters a sheet over them, and a tapped card read
    // in a sheet of its own.
    var filtersOut by remember { mutableStateOf(false) }
    var focusReading by remember { mutableStateOf(false) }
    val count = when {
        outcome == null -> "Searching…"
        outcome.truncated -> "${outcome.cards.size} of ${"%,d".format(outcome.matchCount)}"
        else -> "%,d".format(outcome.matchCount)
    }
    BoxWithConstraints(
        Modifier
            .fillMaxSize()
            .hold()
            // The page under it hears nothing while this is up.
            .pointerInput(Unit) { awaitPointerEventScope { while (true) awaitPointerEvent() } },
    ) {
        val narrow = maxWidth < 760.dp
        val compact = maxWidth < 1150.dp
        val paneGap = if (compact) 12.dp else NuGrid.pane
        val filterWidth = if (compact) maxWidth * 0.22f else 340.dp
        val readerWidth = if (compact) maxWidth * 0.28f else 420.dp
        val scroll = key(request) { rememberLazyListState() }
        val sheet = narrow && (filtersOut || readingOut != null && reading?.id?.value == readingOut)
        if (!sheet) Column(Modifier.fillMaxSize()) {
            if (narrow) {
                Row(
                    Modifier.fillMaxWidth().padding(start = 12.dp, end = 12.dp, top = 8.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Field(value = query, onValueChange = { query = it }, modifier = Modifier.weight(1f), placeholder = if (list != null) "Add to ${list.name}" else "A name, or text:", focusRequester = focus, onFocusChange = { neue.searchFocused = it }, onSubmit = submit, onImeSearch = submit, imeAction = androidx.compose.ui.text.input.ImeAction.Search)
                    Action("Done", { neue.studio = null }, primary = true)
                }
                FlowRow(
                    Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp),
                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp),
                    itemVerticalAlignment = Alignment.CenterVertically,
                ) {
                    Label(count)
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
                Field(value = query, onValueChange = { query = it }, modifier = Modifier.weight(1f), placeholder = "A name, or words from the text — name: and text: choose one", focusRequester = focus, onFocusChange = { neue.searchFocused = it }, onSubmit = submit, onImeSearch = submit, textStyle = NuType.title(LocalNuFonts.current), imeAction = androidx.compose.ui.text.input.ImeAction.Search)
                Label(count)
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
                    Box(Modifier.width(filterWidth).fillMaxHeight()) {
                        FilterPanel(state.withRules(filter), { filter = it.copy(rules = null, today = "", banSource = null) }, state.index, Modifier.verticalScroll(filterScroll).padding(24.dp))
                        ScrollbarFor(filterScroll)
                    }
                    Space(width = paneGap)
                }
                Box(Modifier.weight(1f).fillMaxHeight()) {
                    if (outcome != null && outcome.cards.isEmpty()) {
                        val emptyList = onlyList && list?.ids?.isEmpty() == true
                        Column(Modifier.padding(32.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            Title(if (emptyList) "Nothing on it yet." else "No matches.", maxLines = 2)
                            Words(if (emptyList) "Show every card, choose one, and put it on the list from the reading pane." else "Try fewer words, or turn off a filter.")
                        }
                    } else if (outcome != null) {
                        LaunchedEffect(request, focusAt) {
                            val target = focusAt
                            if (target != null && scroll.layoutInfo.visibleItemsInfo.none { it.index == target }) scroll.scrollToItem(target)
                        }
                        LazyColumn(
                            state = scroll,
                            modifier = Modifier.fillMaxSize(),
                            contentPadding = PaddingValues(if (narrow) 12.dp else 24.dp),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            itemsIndexed(outcome.cards, key = { _, card -> card.id.value }) { index, card ->
                                val chosen = card.id == reading?.id
                                val rowFocus = remember { FocusRequester() }
                                var enterStartedHere by remember { mutableStateOf(false) }
                                if (focusAt == index) {
                                    LaunchedEffect(card.id, focusAt) {
                                        rowFocus.requestFocus()
                                        focusAt = null
                                    }
                                }
                                var origin by remember { mutableStateOf(Offset.Zero) }
                                Row(
                                    Modifier.fillMaxWidth()
                                        .focusRequester(rowFocus)
                                        .focusProperties { canFocus = chosen }
                                        .onPreviewKeyEvent { event ->
                                            if (event.key == Key.Enter || event.key == Key.NumPadEnter) {
                                                if (event.type == KeyEventType.KeyDown) enterStartedHere = true
                                                if (event.type == KeyEventType.KeyUp && enterStartedHere) {
                                                    enterStartedHere = false
                                                    picked = card.id.value
                                                    readingOut = card.id.value.takeIf { narrow }
                                                    focusReading = true
                                                }
                                                return@onPreviewKeyEvent true
                                            }
                                            val step = when (event.key) {
                                                Key.DirectionUp -> -1
                                                Key.DirectionDown -> 1
                                                else -> return@onPreviewKeyEvent false
                                            }
                                            if (event.type == KeyEventType.KeyDown) {
                                                val next = (index + step).coerceIn(outcome.cards.indices)
                                                picked = outcome.cards[next].id.value
                                                focusAt = next
                                            }
                                            true
                                        }
                                        .onGloballyPositioned { origin = it.positionInWindow() }
                                        .onContextMenu { local -> neue.menu = MenuSpec(origin + local, CardActions.poolMenu(card, state, neue)) }
                                        .semantics { selected = chosen }
                                        .cursorPointer(caption = "Read", showsWords = true)
                                        .muClickable(role = Role.Button) {
                                            picked = card.id.value
                                            readingOut = card.id.value.takeIf { narrow }
                                        },
                                    verticalAlignment = Alignment.CenterVertically,
                                    horizontalArrangement = Arrangement.spacedBy(12.dp),
                                ) {
                                    NeueCard(card, Modifier.width(34.dp).aspectRatio(CARD_RATIO), format = state.format, marks = state.marks,
                                        copies = state.copiesInDeck(card.id), foil = neue.prefs.foil)
                                    Column(Modifier.weight(1f)) {
                                        Words(card.name, medium = chosen)
                                        Label(card.type, quiet = true, maxLines = 2)
                                    }
                                    if (listIds?.contains(card.id.value) == true) Label("On list", quiet = true)
                                }
                            }
                        }
                        ScrollbarFor(scroll)
                    }
                }
                if (!narrow) {
                    Space(width = paneGap)
                    // The card, read large.
                    Box(Modifier.width(readerWidth).fillMaxHeight()) {
                        reading?.let { card -> key(card.id) { Reading(card, state, neue, list?.id, { filter = it }, filter, focusReading) { focusReading = false } } }
                    }
                }
            }
        }
        // Narrow: the filters and the card read each come up as a sheet over the results.
        if (sheet) {
            Column(Modifier.fillMaxSize().hold()) {
                Row(
                    Modifier.fillMaxWidth().height(56.dp).padding(horizontal = 12.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Label(if (filtersOut) "Filters" else "Card", Modifier.weight(1f), quiet = true)
                    Action("Results", {
                        filtersOut = false
                        readingOut = null
                        focusAt = reading?.let { outcome?.cards?.indexOf(it) }?.takeIf { it >= 0 }
                    }, primary = true)
                }
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    if (filtersOut) {
                        val sheetScroll = rememberScrollState()
                        FilterPanel(state.withRules(filter), { filter = it.copy(rules = null, today = "", banSource = null) }, state.index, Modifier.verticalScroll(sheetScroll).padding(16.dp))
                        ScrollbarFor(sheetScroll)
                    } else {
                        reading?.let { card -> Reading(card, state, neue, list?.id, { filter = it; readingOut = null }, filter, focusReading) { focusReading = false } }
                    }
                }
            }
        }
    }
}

private data class StudioQuery(val text: String, val index: CardIndex, val filter: CardFilter, val scope: SearchScope)

/** How many results the pop-out lists: enough to scroll through a whole archetype and then some. */
private const val STUDIO_LIMIT = 1000

/**
 * The card being read in the pop-out: the inspector's parts, and what can be done
 * with it — into the deck, onto the side, onto or off the list.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Reading(card: Card, state: DeckBuilderState, neue: NeueState, listId: String?, onFilter: (CardFilter) -> Unit, filter: CardFilter, focusHeading: Boolean, didFocus: () -> Unit) {
    val scroll = rememberScrollState()
    val heading = remember { FocusRequester() }
    LaunchedEffect(focusHeading) {
        if (focusHeading) { heading.requestFocus(); didFocus() }
    }
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val portrait = minOf((maxWidth - 48.dp).coerceAtLeast(1.dp), maxHeight * 0.45f * CARD_RATIO)
        Column(Modifier.fillMaxSize().verticalScroll(scroll).padding(24.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
            NeueCard(card, Modifier.width(portrait).aspectRatio(CARD_RATIO), format = state.format, foil = neue.prefs.foil, marks = state.marks)
            ArtSwitch(card, neue)
            Box(Modifier.focusRequester(heading).cursor(CursorMode.DEFAULT, label = card.name, showsWords = true).focusable()) {
                CardHeading(card, standing = state.standingOf(card))
            }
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
            SelectionContainer { Words(card.description.ifBlank { "No card text." }) }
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
                        Action(attributeWords(a), { onFilter(filter.copy(attributes = filter.attributes + a)) }, Modifier.height(24.dp), toggled = a in filter.attributes, caption = "Filter")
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
