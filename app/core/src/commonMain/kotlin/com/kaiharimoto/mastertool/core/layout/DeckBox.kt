package com.kaiharimoto.mastertool.core.layout

/**
 * The deck in its box (`docs/neue-ui/LAYOUT.md` §5): the main deck, then the Extra and Side Decks below it, each fifteen
 * across, a whole gap apart and never scrolled. Groups off is [plain]; groups on is Fitted, [fitted]: `GroupBands`' bands
 * of blocks a gap apart, with a name line over each band. The builder's deck and `LayoutWidthsTest` both size by these, so
 * the card the spec's table promises is the card the app draws.
 */
object DeckBox {
    /** Between two sections. */
    const val SECTION_GAP = 24f

    /** Between two blocks and two bands with groups on. */
    const val BAND_GAP = 24f

    /** The line a band's group names are written on. */
    const val NAME_LINE = 20f

    const val MAIN_COLUMNS = 10
    const val OTHER_COLUMNS = 15

    /** A card's width over its height. */
    const val ASPECT = 813f / 1185f

    /** The main deck's card and the Extra and Side Decks' card (zero when neither is shown), in the box's unit. */
    data class Cards(val main: Float, val other: Float)

    private fun others(extra: Boolean, side: Boolean): List<SectionFitRequest> = buildList {
        repeat(listOf(extra, side).count { it }) { add(SectionFitRequest(count = OTHER_COLUMNS, columns = OTHER_COLUMNS, baselineCount = OTHER_COLUMNS, spacing = 0f)) }
    }

    private fun cards(fit: DeckFit): Cards = Cards(fit.sections.firstOrNull()?.cardWidth ?: 0f, fit.sections.getOrNull(1)?.cardWidth ?: 0f)

    /** Groups off: the main deck ten across, sized for forty from the start, the others fifteen across. */
    fun plain(width: Float, height: Float, mainCount: Int = 40, extra: Boolean = true, side: Boolean = true): Cards {
        val main = SectionFitRequest(count = mainCount, columns = MAIN_COLUMNS, baselineCount = 40, spacing = 0f)
        return cards(DeckFitter.plan(listOf(main) + others(extra, side), width, height, ASPECT, paneGap = SECTION_GAP))
    }

    /**
     * Groups on, Fitted: the main deck's positions [ids] keyed [keys] by group, in [order], as `GroupBands` lays them out
     * for the box, its blocks and bands [BAND_GAP] apart and a [NAME_LINE] over the bands; the plain deck when nothing is
     * grouped.
     */
    fun fitted(width: Float, height: Float, ids: List<Int>, keys: List<String?>, order: List<String>, extra: Boolean = true, side: Boolean = true): Cards {
        val others = listOf(extra, side).count { it }
        // GroupBands is handed the room its own model has: the box less the gaps between the sections and a name line,
        // which it does not count, or its floor (`AS_IS_SHARE`) is judged against room the cards will not have.
        val bands = GroupBands.layout(
            ids, keys, order, width to (height - SECTION_GAP * others - NAME_LINE).coerceAtLeast(1f), otherRows = others,
            cardAspect = 1f / ASPECT, gapX = BAND_GAP, gapY = BAND_GAP,
        ) ?: return plain(width, height, ids.size, extra, side)
        val pieces = bands.pieces()
        val cells = bands.columns * bands.rows
        val main = SectionFitRequest(
            count = cells,
            columns = bands.columns,
            baselineCount = cells,
            spacing = 0f,
            extraWidth = pieces.spanX * BAND_GAP,
            // A name line over each band (§5), and the gaps between the bands and between a stack's blocks.
            extraHeight = pieces.spanY * BAND_GAP + bands.blocks.map { it.band }.distinct().size * NAME_LINE,
        )
        return cards(DeckFitter.plan(listOf(main) + others(extra, side), width, height, ASPECT, paneGap = SECTION_GAP))
    }
}
