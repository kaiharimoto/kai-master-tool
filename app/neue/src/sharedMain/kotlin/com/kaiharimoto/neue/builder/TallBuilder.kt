package com.kaiharimoto.neue.builder

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.gestures.Orientation
import androidx.compose.foundation.gestures.draggable
import androidx.compose.foundation.gestures.rememberDraggableState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.input.TouchMetrics
import com.kaiharimoto.mastertool.core.layout.DockMetrics
import com.kaiharimoto.mastertool.core.layout.PoolDock
import com.kaiharimoto.mastertool.core.layout.PoolStop
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import com.kaiharimoto.neue.cursor.cursor
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.hold
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.NuMotion
import kotlin.math.roundToInt

/**
 * The dock's grabber: a finger's target (`TouchMetrics.ICON`, the red team, 2026-10: 24 was
 * under a thumb's width), with the same small bar drawn in its middle. The dock's furniture
 * is measured with it, so its peek grows to match.
 */
private val GRABBER = TouchMetrics.ICON.dp

/** The least of the results the dock at half shows: a row of the pool's cards (`DockMetrics.halfResults`). */
private val HALF_RESULTS = 120.dp

/** The Cards and Groups tabs over the pool, when the groups are out. */
private val DOCK_TABS = 40.dp

/** The least of the deck the dock at half leaves, when the deck is taller than the window allows. */
private val MIN_DECK = 200.dp

/** How far ahead of a released flick the dock aims, so a short fast throw reaches its stop. */
private const val FLICK_SECONDS = 1f / 12f

/**
 * The builder on an upright phone (v1.3.5, kai's pick): the deck on top, the pool
 * docked along the bottom under the thumbs.
 *
 * *The pool goes where the thumbs are.* On a tablet the pool is a pane down the
 * left; on a 412dp phone there is no left to put it in, and the top of the
 * screen is where a thumb cannot go. So the deck takes the top — fitted width
 * first and scrolling ([DeckColumn], five cards across) — and the pool is a dock
 * with three stops ([PoolDock]): its search alone, half the screen, or all of
 * it. A finger in the search field takes it to the top, since typing means the
 * pool; letting go brings the deck back, never all the way down over the
 * results just found ([PoolDock.afterTyping]).
 *
 * There is no inspector: a tap on a card opens it large, with every action
 * beside it ([com.kaiharimoto.neue.NeueState.viewSoon]). The Groups panel is the
 * dock's second tab while the groups are out.
 */
@Composable
fun TallBuilder(state: DeckBuilderState, neue: NeueState, drag: NeueDrag, onSearchEffects: (Boolean) -> Unit) {
    val density = LocalDensity.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        var header by remember { mutableIntStateOf(0) }
        val groups = groupsOn(state) || neue.phoneAiGroups
        val chrome = with(density) { (GRABBER + (if (groups) DOCK_TABS else 0.dp)).toPx() } + header
        // The deck at its own height, 10×4 at the width of the screen (kai, v1.3.6): at HALF the
        // pool has everything under it.
        val natural = naturalDeckHeight(state, neue, maxWidth)
        val metrics = with(density) {
            val window = maxHeight.toPx()
            val deck = natural.toPx().coerceAtMost((window - chrome).coerceAtLeast(0f))
            DockMetrics(windowHeight = window, chrome = chrome, minDeck = minOf(MIN_DECK.toPx(), deck), deck = deck, halfResults = HALF_RESULTS.toPx())
        }
        val stored = PoolStop.entries.firstOrNull { it.name == neue.prefs.phoneDockStop } ?: PoolStop.HALF
        // Typing is a stop the dock is in, never one it is set to: a process killed with the
        // keyboard up does not come back with the pool over the whole deck.
        val typing = neue.searchFocused
        val settled = if (typing) PoolDock.whileTyping() else stored
        // Only on the way out of the field: a dock left at its lowest stays there on opening.
        var wasTyping by remember { mutableStateOf(false) }
        LaunchedEffect(typing) {
            if (wasTyping && !typing) {
                val after = PoolDock.afterTyping(stored)
                if (after != stored) neue.update { it.copy(phoneDockStop = after.name) }
            }
            wasTyping = typing
        }
        // Non-null only while a thumb is on the grabber: the deck is sized against the
        // settled stop, so a drag moves one surface rather than re-fitting every card.
        var dragging by remember { mutableStateOf<Float?>(null) }
        // The dock's height on its way to the stop. Let go, it starts from where the thumb left
        // it, never from the old stop (the red team, 2026-10: it snapped back, then slid).
        val target = PoolDock.height(settled, metrics)
        val dock = remember { Animatable(target) }
        LaunchedEffect(target) {
            if (dragging == null) dock.animateTo(target, tween(NuMotion.PANEL, easing = NuMotion.ease))
        }
        // Read where the dock is laid out, never in composition: a glide relays the dock, it does not recompose the page.
        fun live() = dragging ?: dock.value
        val deckHeight = with(density) { PoolDock.deckHeight(settled, metrics).toDp() }

        DeckColumn(state, neue, drag, Modifier.fillMaxWidth().height(deckHeight))

        Column(
            Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                // Outside the height, so the keyboard lifts the dock rather than eating its field.
                .imePadding()
                .layout { measurable, constraints ->
                    val h = live().roundToInt().coerceAtLeast(constraints.minHeight)
                        .let { if (constraints.hasBoundedHeight) it.coerceAtMost(constraints.maxHeight) else it }
                    val placeable = measurable.measure(constraints.copy(minHeight = h, maxHeight = h))
                    layout(placeable.width, h) { placeable.place(0, 0) }
                }
                // The dock's paper over the deck, no rule along its top (board `09-phone-builder`).
                .hold(),
        ) {
            val grab = rememberDraggableState { delta ->
                val from = live()
                dragging = (from - delta).coerceIn(PoolDock.height(PoolStop.PEEK, metrics), PoolDock.height(PoolStop.FULL, metrics))
            }
            Box(
                Modifier
                    .fillMaxWidth()
                    .height(GRABBER)
                    .cursor(CursorMode.DRAG, caption = "Pool")
                    .draggable(
                        grab,
                        Orientation.Vertical,
                        onDragStopped = { velocity ->
                            val released = dragging
                            if (released != null) {
                                // From where it was let go, to the stop it was thrown at.
                                dock.snapTo(released)
                                dragging = null
                                val stop = PoolDock.nearest(released - velocity * FLICK_SECONDS, metrics)
                                neue.update { it.copy(phoneDockStop = stop.name) }
                                dock.animateTo(PoolDock.height(stop, metrics), tween(NuMotion.PANEL, easing = NuMotion.ease))
                            } else {
                                dragging = null
                            }
                        },
                    )
                    // A tap steps it: down to half from the top, up to half from the bottom, and up from half.
                    .muClickable {
                        val next = when (stored) {
                            PoolStop.PEEK -> PoolStop.HALF
                            PoolStop.HALF -> PoolStop.FULL
                            PoolStop.FULL -> PoolStop.HALF
                        }
                        neue.update { it.copy(phoneDockStop = next.name) }
                    },
                contentAlignment = Alignment.Center,
            ) {
                // No grabber bar (NEUE-UI §1): the strip itself drags and steps the dock, and the cursor names it.
            }
            PhonePool(state, neue, drag, onSearchEffects, Modifier.fillMaxWidth().weight(1f), onHeader = { header = it })
        }
    }
}

/**
 * The phone's pool, docked or in its pane (v1.3.5): the pool, and — while the groups
 * are out — a second tab with the Groups panel the width of the window, since a phone
 * has no room for it beside the deck.
 */
@Composable
fun PhonePool(
    state: DeckBuilderState,
    neue: NeueState,
    drag: NeueDrag,
    onSearchEffects: (Boolean) -> Unit,
    modifier: Modifier = Modifier,
    onHeader: ((Int) -> Unit)? = null,
) {
    val editingFromChat = neue.phoneAiGroups
    val focus = LocalFocusManager.current
    val groups = groupsOn(state) || editingFromChat
    // The dock's tabs (LAYOUT.md §7): Cards, Groups while the groups are on, and Card — the card part, keeping the last
    // card read. The groups turned on, or a group being drawn up, is the Groups tab; off, the cards.
    var tab by remember { mutableStateOf(if (groups) DockPane.GROUPS else DockPane.CARDS) }
    LaunchedEffect(groups, state.groupDraft != null, editingFromChat) { tab = if (groups) DockPane.GROUPS else if (tab == DockPane.GROUPS) DockPane.CARDS else tab }
    var lastRead by remember { mutableStateOf<com.kaiharimoto.mastertool.core.model.Card?>(null) }
    neue.inspected?.let { if (it != lastRead) SideEffect { lastRead = it } }
    Column(modifier) {
        Row(Modifier.fillMaxWidth().height(DOCK_TABS).padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (editingFromChat) DockTab("Chat", false, Modifier.weight(1f)) {
                focus.clearFocus()
                neue.showBuilderAiGroups(false)
            }
            DockTab("Cards", tab == DockPane.CARDS, Modifier.weight(1f)) { tab = DockPane.CARDS }
            if (groups) DockTab("Groups", tab == DockPane.GROUPS, Modifier.weight(1f), count = state.groups.groups.size) { tab = DockPane.GROUPS }
            DockTab("Card", tab == DockPane.CARD, Modifier.weight(1f)) { tab = DockPane.CARD }
        }
        Box(Modifier.fillMaxWidth().weight(1f)) {
            when {
                tab == DockPane.GROUPS && groups -> GroupsPanel(state, neue, Modifier.fillMaxSize(), fillWidth = true)
                tab == DockPane.CARD -> CardPart(state, neue, Modifier.fillMaxSize().padding(horizontal = 16.dp, vertical = 8.dp), shown = lastRead)
                else -> PoolPane(state, neue, drag, onSearchEffects, Modifier.fillMaxSize(), onHeader = onHeader)
            }
        }
    }
}

@Composable
private fun DockTab(label: String, active: Boolean, modifier: Modifier, count: Int? = null, onClick: () -> Unit) {
    // The tab in use in Medium ink, the others Regular quiet (NEUE-UI §6.5; board `09-phone-builder`): no rule under it.
    Row(
        modifier
            .fillMaxHeight()
            .padding(vertical = 4.dp)
            .semantics { selected = active }
            .cursorPointer(caption = label)
            .muClickable(onClick = onClick),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Words(label, medium = active, quiet = !active, maxLines = 1)
        if (count != null) Words(" $count", medium = active, quiet = !active, maxLines = 1)
    }
}

/** The phone dock's three tabs (LAYOUT.md §7). */
private enum class DockPane { CARDS, GROUPS, CARD }
