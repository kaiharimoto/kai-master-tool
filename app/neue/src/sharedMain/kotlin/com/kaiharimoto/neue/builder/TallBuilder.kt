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
import androidx.compose.runtime.derivedStateOf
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
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.input.CursorMode
import com.kaiharimoto.mastertool.core.layout.PhoneDeck
import com.kaiharimoto.mastertool.core.layout.PhoneCardSize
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
import com.kaiharimoto.neue.zen.LocalZen
import com.kaiharimoto.neue.zen.zenQuiet
import kotlin.math.roundToInt

/** The dock selector and tab row are each a full touch target. */
private val GRABBER = PhoneDeck.ROW_DP.dp
private val DOCK_TABS = PhoneDeck.ROW_DP.dp

/** How far ahead of a released flick the dock aims, so a short fast throw reaches its stop. */
private const val FLICK_SECONDS = 1f / 12f

/**
 * The builder on an upright phone (v1.3.5, kai's pick): the deck on top, the pool
 * docked along the bottom under the thumbs.
 *
 * *The pool goes where the thumbs are.* On a tablet the pool is a pane down the
 * left; on a 412dp phone there is no left to put it in, and the top of the
 * screen is where a thumb cannot go. The deck fits above the pool by default.
 * Larger sizes scroll in [DeckColumn]. The pool is a dock
 * with three stops ([PoolDock]): the deck alone, half the screen, or all of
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
    val focus = LocalFocusManager.current
    BoxWithConstraints(Modifier.fillMaxSize()) {
        var header by remember { mutableIntStateOf(0) }
        val available = (maxWidth.value - PhoneDeck.MARGIN_DP * 2).coerceAtLeast(1f)
        val poolColumns = neue.phoneCardSize.poolColumns(available, neue.prefs.poolColumns)
        val metrics = with(density) {
            val scale = 1.dp.toPx()
            val shape = PhoneDeck.dock(
                maxHeight.value, header / scale, available / poolColumns * (86f / 59f),
                overview = neue.phoneCardSize == PhoneCardSize.OVERVIEW,
            )
            shape.copy(
                windowHeight = maxHeight.toPx(), chrome = shape.chrome * scale,
                minDeck = shape.minDeck * scale, halfResults = shape.halfResults * scale,
            )
        }
        val stored = PoolStop.entries.firstOrNull { it.name == neue.prefs.phoneDockStop } ?: PoolStop.HALF
        // Typing is a stop the dock is in, never one it is set to: a process killed with the
        // keyboard up does not come back with the pool over the whole deck.
        val typing = neue.searchFocused
        val settled = if (typing) PoolDock.whileTyping() else stored
        // Only on the way out of the field: a dock left at its lowest stays there on opening.
        var wasTyping by remember { mutableStateOf(false) }
        fun choose(stop: PoolStop) {
            // A deliberate stop wins over the usual return from a search.
            wasTyping = false
            focus.clearFocus()
            neue.update { it.copy(phoneDockStop = stop.name) }
        }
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
        // Zen floats the deck over the whole window, so it stands over the dock then, as it does over the desk's panes; under
        // a dock at Pool it has no room of its own, and is laid out as at Split while nobody can see it there (B1187).
        val zen = LocalZen.current
        val afloat by remember(zen) { derivedStateOf { zen.asleep || zen.deep > 0f } }
        val fitted = if (afloat && settled == PoolStop.FULL) PoolStop.HALF else settled
        val deckHeight = with(density) { PoolDock.deckHeight(fitted, metrics).toDp() }

        // Over the dock until it is back at its place, or its foot goes under the dock's paper on the way (B1058). Under a dock at
        // Pool it has no place to come back to: it goes as the pool comes, and comes as the pool goes. The layer is the page's
        // size, since one of the deck's own would cut what floats past it.
        Box(
            Modifier.zIndex(if (afloat) 1f else 0f).fillMaxSize()
                .graphicsLayer { alpha = if (settled == PoolStop.FULL) (zen.deep / POOL_FADE).coerceIn(0f, 1f) else 1f },
        ) {
            DeckColumn(state, neue, drag, Modifier.fillMaxWidth().height(deckHeight))
        }

        Box(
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
        Column(Modifier.fillMaxSize()) {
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
                                choose(stop)
                                dock.animateTo(PoolDock.height(stop, metrics), tween(NuMotion.PANEL, easing = NuMotion.ease))
                            } else {
                                dragging = null
                            }
                        },
                    ),
                contentAlignment = Alignment.Center,
            ) {
                Row(Modifier.zenQuiet().fillMaxSize().padding(horizontal = PhoneDeck.MARGIN_DP.dp)) {
                    DockTab("Deck", settled == PoolStop.PEEK, Modifier.weight(1f)) { choose(PoolStop.PEEK) }
                    DockTab("Split", settled == PoolStop.HALF, Modifier.weight(1f)) { choose(PoolStop.HALF) }
                    DockTab("Pool", settled == PoolStop.FULL, Modifier.weight(1f)) { choose(PoolStop.FULL) }
                }
            }
            PhonePool(state, neue, drag, onSearchEffects, Modifier.fillMaxWidth().weight(1f), onHeader = { header = it })
        }
        ZenShield(zen.asleep)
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
    // The dock's tabs (LAYOUT.md §7): Cards, Groups while the groups are on, and Details — the card part, keeping the last
    // card read. The groups turned on, or a group being drawn up, is the Groups tab; off, the cards.
    var tab by remember { mutableStateOf(if (groups) DockPane.GROUPS else DockPane.CARDS) }
    LaunchedEffect(groups, state.groupDraft != null, editingFromChat) { tab = if (groups) DockPane.GROUPS else if (tab == DockPane.GROUPS) DockPane.CARDS else tab }
    var lastRead by remember { mutableStateOf<com.kaiharimoto.mastertool.core.model.Card?>(null) }
    neue.inspected?.let { if (it != lastRead) SideEffect { lastRead = it } }
    Column(modifier) {
        Row(Modifier.zenQuiet().fillMaxWidth().height(DOCK_TABS).padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            if (editingFromChat) DockTab("Chat", false, Modifier.weight(1f)) {
                focus.clearFocus()
                neue.showBuilderAiGroups(false)
            }
            DockTab("Cards", tab == DockPane.CARDS, Modifier.weight(1f)) { tab = DockPane.CARDS }
            if (groups) DockTab("Groups", tab == DockPane.GROUPS, Modifier.weight(1f), count = state.groups.groups.size) { tab = DockPane.GROUPS }
            DockTab("Details", tab == DockPane.CARD, Modifier.weight(1f)) { tab = DockPane.CARD }
        }
        Box(Modifier.fillMaxWidth().weight(1f)) {
            when {
                tab == DockPane.GROUPS && groups -> GroupsPanel(state, neue, Modifier.zenQuiet().fillMaxSize(), fillWidth = true)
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

/** How far toward the middle a deck with no place of its own is whole. */
private const val POOL_FADE = 0.5f

/** The phone dock's three tabs (LAYOUT.md §7). */
private enum class DockPane { CARDS, GROUPS, CARD }
