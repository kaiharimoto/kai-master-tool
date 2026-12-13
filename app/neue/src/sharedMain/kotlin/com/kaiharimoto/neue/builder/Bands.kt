package com.kaiharimoto.neue.builder

import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.layout.BandLayout
import com.kaiharimoto.mastertool.core.layout.BandMemory
import com.kaiharimoto.mastertool.core.layout.BandSolves
import com.kaiharimoto.mastertool.core.layout.GroupArrangement
import com.kaiharimoto.mastertool.core.layout.GroupBands
import com.kaiharimoto.mastertool.core.layout.GroupRows
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.mastertool.ui.deckbuilder.DeckBuilderState
import com.kaiharimoto.neue.NeueState
import kotlin.math.roundToInt

/**
 * The main deck's bands of group blocks (1.0.37, `GroupBands`), when the groups are out
 * as Fitted or Separate: one layout the deck and the phone's measure of it both read, and
 * the memory that keeps an edit from reshuffling the deck (`BandMemory`), per deck.
 *
 * Plain state, not snapshot state: it is worked out from the deck, the keys and the pane,
 * which are the things that recompose.
 */
internal class BandCache {
    private var deck: String? = null
    private var inputs: Any? = null
    private var result: BandLayout? = null

    /** The bands last laid out, for the screenshot to draw what the builder shows. */
    val last: BandLayout? get() = result
    private data class Fitted(val ids: List<Int>, val keys: List<String?>, val order: List<String>, val setOrder: List<Int>)
    private var fitted: Fitted? = null

    /** A guide can reuse these exact cells only while the deck, role assignments and both orders still match. */
    fun fittedFor(deckId: String, main: List<CardId>, groups: DeckGroups): BandLayout? {
        if (deck != deckId || fitted == null) return null
        val wanted = Fitted(main.map { it.value }, main.map(groups::groupOf), groups.ordered().map { it.id }, groups.fitted.map { it.value })
        return result?.takeIf { fitted == wanted }
    }
    private var memory: BandMemory? = null
    private var room: Any? = null

    /** The deck's bands as solved at each width (1.0.92): a pinch on the gaps re-weighs them rather than solving again. */
    private val solves = BandSolves()

    fun layout(
        deckId: String?,
        ids: List<Int>,
        keys: List<String?>,
        order: List<String>,
        pane: Pair<Float, Float>,
        otherRows: Int,
        gaps: Pair<Float, Float>,
        setOrder: List<Int>,
        /** Separate (1.0.40): each group on rows of its own ([GroupRows]); else fitted bands. */
        separate: Boolean,
        columns: Int? = null,
    ): BandLayout? {
        if (deckId != deck) {
            deck = deckId
            memory = null
            inputs = null
        }
        val key = listOf(ids, keys, order, pane, otherRows, gaps, setOrder, separate, columns)
        if (key == inputs) return result
        inputs = key
        fitted = if (separate) null else Fitted(ids, keys, order, setOrder)
        // The memory is for edits: a new pane (a window resized, a tablet turned, the extra
        // deck shown) is laid out afresh, or the first frame's size would hold for ever.
        val here = listOf(pane, otherRows, gaps, separate, columns)
        if (here != room) memory = null
        room = here
        val widths = columns?.let { it..it }
        fun rows() = GroupRows.layout(ids, keys, order, pane, otherRows, gapY = gaps.second, setOrder = setOrder, widths = widths)
        result = if (separate) rows() else {
            GroupBands.layout(
                ids, keys, order, pane, otherRows, memory = memory, gapX = gaps.first, gapY = gaps.second,
                setOrder = setOrder, solves = solves, widths = widths,
            ) ?: if (columns != null || setOrder.isNotEmpty()) rows() else null
        }
        result?.let { memory = it.memory }
        return result
    }
}

/** Whether the main deck is laid out in bands now: the groups out, Fitted or Separate, not being drawn up. */
internal fun bandsOn(state: DeckBuilderState, neue: NeueState, phoneColumns: Int?): Boolean =
    state.lens == Lens.ROLES && state.groupDraft == null && (phoneColumns == null || neue.phone) &&
        neue.prefs.arrangement != GroupArrangement.AS_IS

/**
 * The main deck's bands, or null to lay it out as it reads. [paneWidth] × [paneHeight] is
 * the room the deck has, in pixels; on a phone the deck is measured to its width, so
 * the pane is the plain deck's own height at that width there. Quantised, so a resize
 * does not lay the deck out again every pixel. [gapX] and [gapY] are the gaps between
 * blocks across and down, in pixels.
 */
internal fun mainBands(
    state: DeckBuilderState,
    neue: NeueState,
    phoneColumns: Int?,
    paneWidth: Float,
    paneHeight: Float,
    gapX: Float,
    gapY: Float,
): BandLayout? {
    if (!bandsOn(state, neue, phoneColumns)) return null
    val keying = state.keying(DeckSection.MAIN)
    if (keying.keyOfCell.none { it != null }) return null
    val ids = state.deck[DeckSection.MAIN].map { it.value }
    val others = listOf(neue.prefs.extraVisible, neue.prefs.sideVisible).count { it }
    // The phone fixes a readable column count, so only the width constrains its scrollable rows.
    val height = if (phoneColumns == null) paneHeight else {
        val rows = (ids.size + phoneColumns - 1) / phoneColumns
        paneWidth * ((rows + others) * CARD_TALL / phoneColumns) + gapY * 2
    }
    fun step(v: Float) = ((v / 40f).roundToInt() * 40).toFloat().coerceAtLeast(40f)
    return neue.bandCache.layout(
        state.deckId, ids, keying.keyOfCell, keying.keyOrder, step(paneWidth) to step(height), others, gapX to gapY,
        state.groups.fitted.map { it.value },
        separate = neue.prefs.arrangement == GroupArrangement.SEPARATE,
        columns = phoneColumns,
    )
}

/** A card's height over its width. */
private const val CARD_TALL = 86f / 59f
