package com.kaiharimoto.mastertool.core.layout

import kotlin.math.roundToInt

/** Overview fits all sections. Enlarged sizes stack full-width rows that scroll. */
enum class PhoneCardSize(val label: String) {
    OVERVIEW("Overview"), COMPACT("Compact"), STANDARD("Standard"), LARGE("Large");

    /** [widthDp] excludes the margins. Standard keeps four or five cards across on 320–430 dp phones. */
    fun columns(widthDp: Float): Int {
        if (!widthDp.isFinite() || widthDp <= 0f) return 1
        val standard = (widthDp / 72f).toInt().coerceIn(1, 10)
        return when (this) {
            OVERVIEW -> 10
            COMPACT -> (widthDp / 56f).toInt().coerceIn(1, 12)
            STANDARD -> standard
            LARGE -> (widthDp / 104f).toInt().coerceIn(1, (standard - 1).coerceAtLeast(1))
        }
    }

    /** A fixed count chosen on desktop can otherwise make the phone pool too small for a finger. */
    fun poolColumns(widthDp: Float, requested: Int): Int {
        val limit = if (this == OVERVIEW) COMPACT.columns(widthDp) else columns(widthDp)
        return if (requested > 0) requested.coerceAtMost(limit) else limit
    }

    /** One step on release. Small variations in finger spacing leave the grid alone. */
    fun pinch(ratio: Float): PhoneCardSize = when {
        ratio >= 1.18f -> entries.getOrNull(ordinal + 1) ?: this
        ratio <= 0.84f -> entries.getOrNull(ordinal - 1) ?: this
        else -> this
    }
}

/** Geometry for a phone's grid, scroll position and dock. Pixel inputs unless marked dp. */
object PhoneDeck {
    const val MARGIN_DP = 16
    const val ROW_DP = 48
    /** Leave one drop row in an empty section. A partial deck reserves no rows for cards it does not have. */
    const val BASELINE = 1

    fun gapRoom(width: Float, columns: Int, touch: Float): Float =
        minOf(width * 0.25f, (width - columns * touch).coerceAtLeast(0f))

    fun sectionTop(layout: DeckFit, index: Int): Int = layout.sections.take(index).sumOf { it.paneHeight.roundToInt() }

    /** Preserve the approximate reading row when changing size, including in Extra and Side. */
    fun reflow(before: DeckFit, after: DeckFit, top: Int): Int {
        if (top <= 0 || before.sections.size != after.sections.size) return top
        val section = before.sections.indices.lastOrNull { sectionTop(before, it) <= top } ?: return 0
        val old = before.sections[section]
        val next = after.sections[section]
        if (old.cardHeight <= 0 || next.columns <= 0) return 0
        val row = ((top - sectionTop(before, section)) / old.cardHeight).toInt().coerceAtMost((old.rows - 1).coerceAtLeast(0))
        return sectionTop(after, section) + ((row * old.columns / next.columns) * next.cardHeight).roundToInt()
    }

    /** Split shows the stop selector, tabs, search and one row of results when space allows. */
    fun dock(windowDp: Float, headerDp: Float, cardHeightDp: Float, overview: Boolean = false) = DockMetrics(
        windowHeight = windowDp,
        chrome = ROW_DP.toFloat(),
        // A tall header or a saved pool column count must not squeeze an overview down to a single row.
        minDeck = if (overview) windowDp * 0.55f else ROW_DP + cardHeightDp.coerceIn(120f, 176f),
        halfResults = ROW_DP + headerDp + cardHeightDp + 12f,
    )
}
