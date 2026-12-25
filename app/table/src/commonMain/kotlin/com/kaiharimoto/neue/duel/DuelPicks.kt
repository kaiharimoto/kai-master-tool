package com.kaiharimoto.neue.duel

import androidx.compose.foundation.gestures.detectDragGestures
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelSeats
import com.kaiharimoto.mastertool.core.duel.DuelSelection
import com.kaiharimoto.mastertool.core.duel.DuelSight
import com.kaiharimoto.mastertool.core.duel.DuelState
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.nameOf
import com.kaiharimoto.mastertool.core.input.DeskAction
import com.kaiharimoto.mastertool.core.input.DeskShortcuts
import com.kaiharimoto.mastertool.core.layout.CardFrame
import com.kaiharimoto.mastertool.core.layout.DuelFrames
import com.kaiharimoto.mastertool.core.layout.DuelLayout
import com.kaiharimoto.mastertool.core.layout.DuelSpot
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.cards.TokenFace
import com.kaiharimoto.neue.cards.CountMark
import com.kaiharimoto.neue.cards.selectedLine
import androidx.compose.foundation.layout.wrapContentHeight
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.muClickable
import kotlin.math.roundToInt
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.Keys
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.holdOver
import com.kaiharimoto.neue.theme.NuGrid

// ---- Several cards, one move (1.0.90, kai: "let me select multiple cards on the field, graveyard, hand, and across
// graveyard and banished and perform an action with them. if put to the bottom of the deck or top of the deck, I can
// choose the order") -----------------------------------------------------------------------------------------------

/** Whether the table's eyes see [uid]: a card they do not is named by where it is, and offered only what needs no name. */
fun seenBy(s: DuelState, uid: Int, viewers: Set<Int>): Boolean = viewers.isEmpty() || viewers.any { DuelSight.sees(s, uid, it) }

/**
 * Whether [uid] is read by name to the person: the table's eyes see it, or it lies in the open pile ([strip]) and is their own,
 * whose face is drawn there though nobody "sees" a Deck ([DuelSeats.shown], B920). A card this table was never told is not.
 */
fun readBy(s: DuelState, uid: Int, viewers: Set<Int>, strip: Pair<Int, PileKind>?): Boolean = viewers.any { DuelSight.sees(s, uid, it) } ||
    (viewers.isNotEmpty() && s.cards[uid]?.code != 0 && DuelSeats.shown(s, uid, viewers, strip))

/** What every selected card can do together ([DuelSelection.verbs]), for the selection's bar and its keys. */
fun selectionVerbs(duels: Duels, s: DuelState, viewers: Set<Int>): List<DuelVerb> =
    DuelSelection.verbs(s, duels.selection.filter { it in s.cards }, duels.catalog, duels::seatFor, sees = { seenBy(s, it, viewers) })

/** A verb's words where it stands: Activate while a chain stands is a response, and says so (1.0.90). */
fun verbWords(v: DuelVerb, s: DuelState, several: Boolean = false): String = when {
    v == DuelVerb.ACTIVATE && s.chain.isNotEmpty() -> if (several) "Chain them" else "Chain it (link ${s.chain.size + 1})"
    else -> v.label
}

/** The key a verb answers to, written as this machine writes it. */
fun verbKey(v: DuelVerb): String? = VERB_KEYS[v]?.let { DeskShortcuts.chordFor(it) }?.let(DeskShortcuts::kbd)

private fun keyOf(a: DeskAction): String? = DeskShortcuts.chordFor(a)?.let(DeskShortcuts::kbd)

/**
 * Each selected card's place in the selection, "1/3", on the card as it lies (1.0.90): an ink box at its corner. A card in a
 * pile that is shut has no badge; the selection's bar lists it.
 */
@Composable
fun SelectionBadges(duels: Duels, s: DuelState, frames: List<CardFrame>) {
    val picked = duels.ordering?.order ?: duels.selection.toList()
    if (picked.size < 2) return
    // Measured first, drawn after: no return out of a lambda that draws (NonLocalReturnTest).
    val badges = picked.mapIndexedNotNull { i, uid -> frames.firstOrNull { it.uid == uid && it.shown }?.let { Triple(i, uid, it) } }
    badges.forEach { (i, uid, f) ->
        key(uid) {
            val box = seenBox(f)
            // A mark on the card (NEUE-UI §12): its place in the selection, in the card's corner.
            CountMark("${i + 1}/${picked.size}", Modifier.zIndex(f.z + 0.5f).offset((box.left + 3).dp, (box.top + 3).dp))
        }
    }
}

/**
 * The selection's bar (1.0.90): with two cards or more selected, a band over the near hand lists them in the order picked —
 * each by name when the table's eyes see it, else by where it is — and every verb they all take, each with its key; one
 * press does it to all of them, one undo. A card's chip takes it out; Clear (Esc) lets them all go.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun SelectionBar(h: TableHost, duels: Duels, s: DuelState, l: DuelLayout, viewers: Set<Int>, frames: List<CardFrame>) {
    val uids = duels.selection.filter { it in s.cards }
    if (uids.size < 2 || duels.ordering != null) return
    val verbs = selectionVerbs(duels, s, viewers)
    val cursor = duels.selCursor?.coerceIn(0, (verbs.size - 1).coerceAtLeast(0))
    val hand = l.pile(l.bottom, PileKind.HAND) ?: l.field
    val density = LocalDensity.current
    androidx.compose.ui.layout.Layout(
        content = {
            // On the ground held for it over the near hand, with no edge (NEUE-UI §6.9): how many, each card by name (a press
            // takes it out), then the verbs they all take.
            Column(
                Modifier.width(l.field.width.dp).holdOver().padding(vertical = 4.dp),
            ) {
                FlowRow(verticalArrangement = Arrangement.Center) {
                    Label("${uids.size} selected", Modifier.padding(start = 8.dp, end = 8.dp).heightIn(min = NuGrid.line).wrapContentHeight())
                    uids.forEachIndexed { i, uid ->
                        val label = DuelSelection.label(s, uid, seenBy(s, uid, viewers), duels.catalog, duels.bottom, duels.game?.header?.seed ?: 0L)
                        Row(
                            Modifier.heightIn(min = NuGrid.line).cursorPointer(caption = "Take it out").muClickable { duels.toggleSelect(uid) }
                                .padding(horizontal = 8.dp),
                            verticalAlignment = Alignment.CenterVertically,
                            horizontalArrangement = Arrangement.spacedBy(4.dp),
                        ) {
                            Label("${i + 1}", quiet = true)
                            Words(label.name, maxLines = 1)
                            label.coord?.let { Label(it, quiet = true) }
                        }
                    }
                }
                FlowRow {
                    if (verbs.isEmpty()) Words("Nothing they can all do together: take one out, or act on each.", Modifier.padding(horizontal = 8.dp), quiet = true)
                    verbs.forEachIndexed { i, v ->
                        val words = when (v) {
                            DuelVerb.DECK_TOP -> "Top of Deck, in order…"
                            DuelVerb.DECK_BOTTOM -> "Bottom of Deck, in order…"
                            DuelVerb.TARGET -> "Target each"
                            else -> verbWords(v, s, several = true)
                        }
                        VerbChip(words, verbKey(v), strong = cursor == i) { duels.verbAll(v) }
                    }
                    VerbChip("Clear", "Esc") { duels.clearSelection() }
                }
                if (cursor != null) Keys("↑ ↓ choose · Enter · Esc", Modifier.padding(horizontal = 8.dp))
            }
        },
        modifier = Modifier.zIndex(PICKS_Z),
    ) { measurables, constraints ->
        val p = measurables.first().measure(androidx.compose.ui.unit.Constraints())
        val px = density.density
        val x = l.field.left * px
        // Its foot on the near hand's top edge, or its head at the field's top: whichever covers less of what is picked and
        // of an open pile (1.0.90, the first picture: the bar over the hand hid the banished pile laid open under it).
        val hgt = p.height / px
        val low = (hand.top - hgt - 4f).coerceAtLeast(0f)
        val high = l.field.top + 4f
        fun covers(top: Float): Float {
            val band = com.kaiharimoto.mastertool.core.layout.Slot(l.field.left, top, l.field.width, hgt)
            fun over(a: com.kaiharimoto.mastertool.core.layout.Slot): Float {
                val w = minOf(a.right, band.right) - maxOf(a.left, band.left)
                val hh = minOf(a.bottom, band.bottom) - maxOf(a.top, band.top)
                return if (w > 0f && hh > 0f) w * hh else 0f
            }
            val strip = duels.strip?.let { stripGround(s, l, it) }?.let(::over) ?: 0f
            val picked = frames.filter { it.shown && it.uid in duels.selection }.sumOf { over(seenBox(it)).toDouble() }.toFloat()
            return strip * 4f + picked
        }
        val top = if (covers(high) < covers(low)) high else low
        layout(constraints.maxWidth, constraints.maxHeight) { p.place(x.roundToInt(), (top * px).roundToInt()) }
    }
}

/**
 * The ordering strip (1.0.90): several cards going onto a Deck, laid in a row as they will stand in it, **top first**, each
 * with its number. The order picked is the first order; a drag, or ← → to choose and Alt ← → to move, changes it; K and
 * Shift K say top or bottom; Enter puts them there, R in a random order, Alt K shuffles them in, Esc lets it go.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
fun OrderingStrip(h: TableHost, duels: Duels, s: DuelState, l: DuelLayout, viewers: Set<Int>) {
    val o = duels.ordering ?: return
    val order = o.order.filter { it in s.cards }
    if (order.isEmpty()) return
    val index = h.cards
    val n = order.size
    val gap = 10f
    val pad = 10f
    val cardW = minOf(l.card * 0.85f, (l.field.width - pad * 2 - gap * (n - 1)) / n).coerceAtLeast(28f)
    val cardH = cardW / CARD_RATIO
    val width = (cardW * n + gap * (n - 1) + pad * 2).coerceAtLeast(minOf(600f, l.field.width))
    val left = l.field.left + (l.field.width - width) / 2f
    val orderNow by rememberUpdatedState(order)
    val px = LocalDensity.current.density
    androidx.compose.ui.layout.Layout(
        content = { Box(
        // Over the middle of the field on the ground held for it, with no edge (NEUE-UI §6.9).
        Modifier.width(width.dp).holdOver().padding(pad.dp),
    ) {
        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Row(Modifier.fillMaxWidth().heightIn(min = 26.dp), verticalAlignment = Alignment.CenterVertically) {
                Label(DuelSelection.orderHead(o.bottom), Modifier.weight(1f))
                VerbChip("Top", keyOf(DeskAction.DUEL_DECK_TOP), strong = !o.bottom) { duels.orderTo(false) }
                VerbChip("Bottom", keyOf(DeskAction.DUEL_DECK_BOTTOM), strong = o.bottom) { duels.orderTo(true) }
            }
            Label(
                (if (o.bottom) "1 stands highest, $n is the Deck's bottom card" else "1 is the Deck's new top card, $n the lowest of them") + " · " + ORDER_HINT,
                quiet = true, maxLines = 2,
            )
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(gap.dp, Alignment.CenterHorizontally)) {
                order.forEachIndexed { i, uid ->
                    key(uid) {
                        var dx by remember { mutableStateOf(0f) }
                        val inst = s.cards.getValue(uid)
                        val sees = seenBy(s, uid, viewers)
                        val card = if (!sees || (inst.token && inst.code == 0)) null else index.byId(CardId(inst.code))
                        val chosen = i == o.cursor
                        Column(
                            Modifier.width(cardW.dp).zIndex(if (dx != 0f) 2f else 1f).graphicsLayer { translationX = dx * density }
                                .cursorPointer(caption = "Drag to reorder", emphasis = true)
                                .pointerInput(uid) {
                                    detectDragGestures(
                                        onDragStart = { duels.ordering = duels.ordering?.copy(cursor = orderNow.indexOf(uid).coerceAtLeast(0)) },
                                        onDragEnd = {
                                            val from = orderNow.indexOf(uid)
                                            val steps = (dx / (cardW + gap)).roundToInt()
                                            dx = 0f
                                            if (from >= 0 && steps != 0) duels.orderMove(steps, from)
                                        },
                                        onDragCancel = { dx = 0f },
                                    ) { ch, drag -> ch.consume(); dx += drag.x / density }
                                }
                                .muClickable { duels.ordering = duels.ordering?.copy(cursor = i) },
                            verticalArrangement = Arrangement.spacedBy(3.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            // The chosen card carries the selected line (NEUE-UI §12); its place in the order is a mark on it.
                            Box(Modifier.size(cardW.dp, cardH.dp).selectedLine(chosen)) {
                                when {
                                    card != null -> NeueCard(card, Modifier.fillMaxSize().padding(if (chosen) 3.dp else 0.dp), foil = "off")
                                    sees -> TokenFace(duels.catalog.nameOf(inst), Modifier.fillMaxSize())
                                    else -> CardBack(Modifier.fillMaxSize().padding(if (chosen) 3.dp else 0.dp))
                                }
                                CountMark("${i + 1}", Modifier.align(Alignment.TopStart))
                            }
                            val label = DuelSelection.label(s, uid, sees, duels.catalog, duels.bottom, duels.game?.header?.seed ?: 0L)
                            Label(label.name, quiet = !chosen)
                        }
                    }
                }
            }
            FlowRow(horizontalArrangement = Arrangement.spacedBy(6.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                VerbChip(if (o.bottom) "Put them on the bottom" else "Put them on top", "Enter", strong = true) { duels.commitOrdering() }
                VerbChip("Random order", keyOf(DeskAction.DUEL_REVEAL)) { duels.orderRandom() }
                VerbChip("Shuffle in", keyOf(DeskAction.DUEL_DECK_SHUFFLE)) { duels.orderShuffle() }
                VerbChip("Cancel", "Esc") { duels.ordering = null }
            }
        }
    } },
        modifier = Modifier.zIndex(PICKS_Z),
    ) { measurables, constraints ->
        val p = measurables.first().measure(androidx.compose.ui.unit.Constraints())
        // In the middle of the field, over it, as an open pile lies.
        val top = (l.field.top + (l.field.height - p.height / px) / 2f).coerceAtLeast(0f)
        layout(constraints.maxWidth, constraints.maxHeight) { p.place((left * px).roundToInt(), (top * px).roundToInt()) }
    }
}

/** The ordering strip's keys, as its foot does not have room to say: ← → choose, Alt ← → move. */
val ORDER_HINT: String get() = "← → choose · ${keyOf(DeskAction.DUEL_ORDER_EARLIER) ?: "Alt ←"} ${keyOf(DeskAction.DUEL_ORDER_LATER) ?: "Alt →"} move · drag"

// ---- The chain by keys (1.0.90) ------------------------------------------------------------------------------------

/** What Enter offers on a link in the chain well. */
enum class LinkItem(val label: String) {
    RESOLVE("Resolve"),
    /** The newest link made by a Shortcut, resolved through the engine (Phase D §5½ 3); Resolve, by hand, stays first. */
    RESOLVE_WRITTEN("Resolve as written"),
    RESOLVE_ALL("Resolve the whole chain"),
    NEGATE("Negate"),
    TARGET("Target with it"),
    READ("Read it"),
    /** A finger's hold on the well only (2026-10, the red team): the mouse's right-click, which a finger has not. */
    CLEAR("Clear the chain"),
}

/** The items for link [i] of the table shown, a written link's Resolve as written among them (Phase D §5½ 3). */
fun Duels.linkItemsFor(s: DuelState, i: Int): List<LinkItem> =
    linkItems(s, i, written = i == s.chain.size - 1 && shortcuts()?.written(s, i + 1) == true, clear = chainMenuByHold)

/**
 * The items for link [i] (0-based): only the newest link resolves — and, [written] by a Shortcut, resolves as written too;
 * a negated link is not negated twice.
 */
fun linkItems(s: DuelState, i: Int, written: Boolean = false, clear: Boolean = false): List<LinkItem> {
    val link = s.chain.getOrNull(i) ?: return emptyList()
    return buildList {
        if (i == s.chain.size - 1) {
            add(LinkItem.RESOLVE)
            if (written) add(LinkItem.RESOLVE_WRITTEN)
            if (s.chain.size > 1) add(LinkItem.RESOLVE_ALL)
        }
        if (!link.negated) add(LinkItem.NEGATE)
        if (link.uid != null && link.uid in s.cards) {
            add(LinkItem.TARGET)
            add(LinkItem.READ)
        }
        if (clear) add(LinkItem.CLEAR)
    }
}

/** The key beside an item, where it has one. */
private fun linkKey(item: LinkItem): String? = when (item) {
    LinkItem.RESOLVE -> keyOf(DeskAction.DUEL_RESOLVE)
    LinkItem.RESOLVE_ALL -> keyOf(DeskAction.DUEL_RESOLVE_ALL)
    else -> null
}

/** Link [i]'s [item] done; the menu goes. */
fun runLinkItem(duels: Duels, s: DuelState, i: Int, item: LinkItem) {
    duels.chainMenu = null
    when (item) {
        LinkItem.RESOLVE -> duels.resolveChain()
        LinkItem.RESOLVE_WRITTEN -> duels.resolveByShortcut(all = false)
        LinkItem.RESOLVE_ALL -> duels.resolveAll()
        LinkItem.NEGATE -> duels.negate(i + 1)
        LinkItem.TARGET -> {
            duels.linkTarget = s.chain.getOrNull(i)?.uid
            duels.problem = null
        }
        LinkItem.READ -> s.chain.getOrNull(i)?.uid?.let { duels.inspected = it }
        LinkItem.CLEAR -> duels.act(DuelAction.ChainClear)
    }
}

/** Enter's menu on a link in the chain well (1.0.90): ↑↓ choose, Enter does it, Esc closes. Beside the well. */
@Composable
fun ChainMenu(duels: Duels, s: DuelState, l: DuelLayout, viewers: Set<Int>) {
    val i = duels.chainMenu ?: return
    val items = duels.linkItemsFor(s, i)
    val well = l[DuelSpot.Chain] ?: return
    if (items.isEmpty()) return
    val cursor = duels.chainCursor.coerceIn(0, items.size - 1)
    val link = s.chain[i]
    val name = link.uid?.let { u -> s.cards[u]?.let { if (seenBy(s, u, viewers)) duels.catalog.nameOf(it) else "a set card" } } ?: link.note.ifBlank { "an effect" }
    val density = LocalDensity.current
    androidx.compose.ui.layout.Layout(
        content = {
            // A menu (05-menu) beside the well, on the ground held for it with no edge.
            Column(Modifier.width(220.dp).holdOver().padding(vertical = 4.dp)) {
                Label("Chain Link ${i + 1} · $name", Modifier.padding(horizontal = 8.dp), maxLines = 2)
                items.forEachIndexed { k, item ->
                    VerbChip(item.label, linkKey(item), strong = k == cursor, modifier = Modifier.fillMaxWidth()) { runLinkItem(duels, s, i, item) }
                }
                // Keys only where there are keys (2026-10, the red team).
                Keys("↑ ↓ choose · Enter · Esc", Modifier.padding(horizontal = 8.dp))
            }
        },
        modifier = Modifier.zIndex(PICKS_Z),
    ) { measurables, constraints ->
        val p = measurables.first().measure(androidx.compose.ui.unit.Constraints())
        val px = density.density
        val right = well.right * px + 6f * px
        val x = if (right + p.width <= l.width * px) right else well.left * px - 6f * px - p.width
        val y = (well.top * px).coerceIn(0f, (l.height * px - p.height).coerceAtLeast(0f))
        layout(constraints.maxWidth, constraints.maxHeight) { p.place(x.roundToInt().coerceAtLeast(0), y.roundToInt()) }
    }
}

/** A link's card waiting for what it targets (1.0.90): a band over the near hand saying how, as an attack's does. */
@Composable
fun LinkTargetBand(duels: Duels, s: DuelState, l: DuelLayout, from: Int) {
    val hand = l.pile(l.bottom, PileKind.HAND) ?: l.field
    val name = s.cards[from]?.let { duels.catalog.nameOf(it) } ?: return
    Row(
        // Over the near hand on the ground held for it, with no edge, as an attack's band (NEUE-UI §6.9).
        Modifier.zIndex(DuelFrames.Z_STRIP + 3f).offset(l.field.left.dp, hand.top.dp).width(l.field.width.dp)
            .holdOver().padding(start = 8.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        // A finger taps, and has no Enter or Esc to be told of (2026-10, the red team); its Cancel is a line's height.
        val touch = LocalTouchFirst.current
        Words(if (touch) "Target with $name: tap a card" else "Target with $name: click a card, or walk to it and Enter", Modifier.weight(1f), maxLines = 2)
        if (!touch) Keys("Esc")
        Action("Cancel", { duels.linkTarget = null }, caption = "Stop targeting")
    }
}

/** Over the open pile, the arrows and the score column; under a carried card (100). */
private const val PICKS_Z = 86f
