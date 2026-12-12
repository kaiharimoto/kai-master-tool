package com.kaiharimoto.mastertool.core.layout

import com.kaiharimoto.mastertool.core.input.CarryOffset
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

class DragStabilityTest {
    private fun boxes(count: Int) = List(count) { i -> ItemBox(i, 100f * i, 0f, 100f * (i + 1), 140f) }

    @Test
    fun repeatedMouseAndTouchSamplesKeepTheSameTargetUntilTheNextInterior() {
        for (touch in listOf(false, true)) {
            val drag = DeckReorder.Session(boxes(5), source = 0)
            fun move(x: Float): DeckReorder.Landing {
                // Simulate the actual pointer path. The finger rides below the card.
                val pointer = CarryOffset.carried(x, if (touch) 152f else 70f, 100f, 140f, touch, 1f)
                val (dx, dy) = CarryOffset.dropPoint(pointer)
                return drag.at(dx, dy)
            }
            val second = move(151f)
            assertEquals(1 to true, second.edge)
            assertEquals(listOf(1, 0, 2, 3, 4), second.order)
            repeat(60) {
                assertEquals(second, move(197f))
                assertEquals(second, move(204f))
            }
            val third = move(214f)
            assertEquals(2 to true, third.edge)
            assertEquals(listOf(1, 2, 0, 3, 4), third.order)
            assertEquals(third, move(197f))
            assertEquals(second, move(165f))
            assertNull(move(50f).order)
        }
    }

    @Test
    fun reverseTravelAndPastEndAlwaysReferToTheOriginalCards() {
        val drag = DeckReorder.Session(boxes(5), source = 3)
        assertEquals(1 to false, drag.at(150f, 70f).edge)
        assertEquals(listOf(3, 0, 1, 2, 4), drag.at(50f, 70f).order)
        assertEquals(listOf(0, 1, 2, 4, 3), drag.at(510f, 70f).order)
        drag.leave()
        assertNull(drag.at(99f, 70f).order)
    }

    @Test
    fun groupedMoveUsesAnEntireSetAndKeepsRefusalsThroughGutters() {
        val ids = listOf(1, 1, 2, 2, 2, 3)
        val drag = DeckReorder.Session(boxes(6), 1, ids, List(5) { "A" } + "B", ids.distinct())
        assertNull(drag.at(50f, 70f).edge)
        val next = drag.at(250f, 70f)
        assertEquals(4 to true, next.edge)
        assertEquals(listOf(2, 1, 3), next.order)
        assertEquals(next, drag.at(350f, 70f))
        assertEquals(next, drag.at(450f, 70f))
        val rejected = drag.at(550f, 70f)
        assertFalse(rejected.accepted)
        assertNull(rejected.order)
        assertEquals(rejected, drag.at(493f, 70f))
        assertEquals(next, drag.at(450f, 70f))
    }

    @Test
    fun aStackedTargetUsesTheOuterCopyInReadingOrder() {
        val cells = listOf(
            ItemBox(0, 100f, 140f, 200f, 280f),
            ItemBox(1, 100f, 0f, 200f, 140f),
            ItemBox(2, 0f, 0f, 100f, 140f),
        )
        val drag = DeckReorder.Session(cells, 2, listOf(2, 2, 1), List(3) { "A" }, listOf(1, 2))
        assertEquals(0 to true, drag.at(150f, 70f).edge)
        assertEquals(0 to true, drag.at(150f, 210f).edge)
    }

    @Test
    fun explicitOrderSurvivesAHoleBetweenTriplesInBothGroupLayouts() {
        val ids = listOf(1, 1, 1, 3, 2, 2, 2)
        val keys = List(ids.size) { "A" }
        val wanted = listOf(1, 2, 3)
        val pane = 400f to 900f
        val packed = GroupBands.pack(listOf(1 to 3, 2 to 3, 3 to 1), 4, fixedOrder = true)!!
        assertTrue(packed.moves == 0)
        val fitted = GroupBands.layout(ids, keys, listOf("A"), pane, widths = 4..4, setOrder = wanted)
        val separate = GroupRows.layout(ids, keys, listOf("A"), pane, widths = 4..4, setOrder = wanted)
        assertEquals(wanted, fitted?.setOrder(ids))
        assertEquals(wanted, separate?.setOrder(ids))
    }
}
