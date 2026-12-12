package com.kaiharimoto.mastertool.core.layout

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class PhoneDeckTest {
    private fun deck(width: Float, size: PhoneCardSize, counts: List<Int> = listOf(40, 15, 15)): DeckFit {
        val across = width - PhoneDeck.MARGIN_DP * 2
        val columns = size.columns(across)
        val gaps = PhoneDeck.gapRoom(across, columns, PhoneDeck.ROW_DP.toFloat())
        return DeckFitter.stack(
            counts.map { SectionFitRequest(it, columns, PhoneDeck.BASELINE, 0f, extraWidth = gaps) },
            across, 350f, 59f / 86f,
        )
    }

    @Test
    fun phoneWidthsKeepFingerSizedFacesEvenWithGroupsOrDesktopPoolColumns() {
        for (width in listOf(320f, 360f, 375f, 390f, 412f, 430f, 480f, 640f)) {
            val across = width - PhoneDeck.MARGIN_DP * 2
            assertTrue(across / PhoneCardSize.OVERVIEW.poolColumns(across, 15) >= 48f)
            for (size in PhoneCardSize.entries.filter { it != PhoneCardSize.OVERVIEW }) {
                val layout = deck(width, size)
                assertFalse(layout.fits)
                for (grid in layout.sections) assertTrue(grid.cardWidth >= 48f, "$width $size $grid")
                assertTrue(across / size.poolColumns(across, 15) >= 48f)
            }
        }
    }

    @Test
    fun pinchChangesOneSizeAndStopsAtTheEnds() {
        val standard = PhoneCardSize.STANDARD
        assertEquals(4, standard.columns(328f))
        assertEquals(5, standard.columns(380f))
        assertEquals(standard, standard.pinch(1.05f))
        assertEquals(PhoneCardSize.COMPACT, standard.pinch(0.6f))
        assertEquals(PhoneCardSize.OVERVIEW, standard.pinch(0.6f).pinch(0.6f))
        assertEquals(PhoneCardSize.OVERVIEW, PhoneCardSize.OVERVIEW.pinch(0.7f))
        assertEquals(PhoneCardSize.COMPACT, PhoneCardSize.OVERVIEW.pinch(1.4f))
        assertEquals(PhoneCardSize.LARGE, standard.pinch(1.7f).pinch(1.7f))
        assertTrue(PhoneCardSize.LARGE.columns(358f) < standard.columns(358f))
    }

    @Test
    fun emptySectionsReserveOneRowAndResizingKeepsTheCurrentSection() {
        val short = deck(390f, PhoneCardSize.STANDARD, listOf(2, 0, 0))
        assertEquals(listOf(1, 1, 1), short.sections.map { it.rows })
        val from = deck(390f, PhoneCardSize.STANDARD)
        val to = deck(390f, PhoneCardSize.LARGE)
        for (section in 0..2) {
            val top = PhoneDeck.sectionTop(from, section)
            assertEquals(PhoneDeck.sectionTop(to, section), PhoneDeck.reflow(from, to, top))
        }
    }

    @Test
    fun deckStopLeavesOnlyTheSelectorAndSplitKeepsOneDeckRow() {
        for (height in listOf(500f, 610f, 720f, 810f)) {
            val dock = PhoneDeck.dock(height, 96f, 120f)
            assertEquals(48f, PoolDock.height(PoolStop.PEEK, dock))
            assertTrue(PoolDock.deckHeight(PoolStop.HALF, dock) >= 168f)
            assertEquals(height, PoolDock.height(PoolStop.FULL, dock))
        }
    }

    @Test
    fun overviewKeepsMainExtraAndSideAboveThePoolInSplit() {
        for ((width, height) in listOf(320f to 400f, 360f to 490f, 412f to 625f, 430f to 730f)) {
            val dock = PhoneDeck.dock(height, 128f, 105f, overview = true)
            val room = PoolDock.deckHeight(PoolStop.HALF, dock)
            assertTrue(room >= height * 0.55f - 1f)
            assertTrue(height - room >= PhoneDeck.ROW_DP * 2)
            for (main in listOf(40, 60)) {
                val requests = listOf(main, 15, 15).mapIndexed { i, count ->
                    SectionFitRequest(count, if (i == 0) 10 else 15, 1, 0f, chromeHeight = 10f)
                }
                val layout = DeckFitter.plan(requests, width - 32f, room - 48f, 59f / 86f)
                assertTrue(layout.fits)
                assertEquals(listOf(main / 10, 1, 1), layout.sections.map { it.rows })
            }
        }
    }
}
