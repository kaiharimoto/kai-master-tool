package com.kaiharimoto.mastertool.core.layout

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class ClearOfTest {

    private val table = Slot(0f, 0f, 1000f, 600f)
    private val want = Slot(350f, 240f, 300f, 140f)

    @Test
    fun aClearWindowStaysWhereItIsWanted() {
        val far = listOf(Slot(20f, 20f, 40f, 40f), Slot(900f, 500f, 40f, 40f))
        assertEquals(want, ClearOf.place(want, far, table))
    }

    @Test
    fun aDieOnTheWordsMovesTheWindowClearOfIt() {
        // A die resting over the window's lower left, where "Go second" stands (the studio's opening roll, 2026-12-08).
        val die = Slot(330f, 340f, 50f, 50f)
        val at = ClearOf.place(want, listOf(die), table)
        assertFalse(ClearOf.overlaps(at, die.inflated(8f)), "still under the die: $at")
        assertEquals(want.width, at.width)
        assertEquals(want.height, at.height)
        assertTrue(at.left >= table.left && at.top >= table.top && at.right <= table.right && at.bottom <= table.bottom)
        // Up is nearer than sideways: the window keeps its column.
        assertEquals(want.left, at.left)
        assertTrue(at.top < want.top)
    }

    @Test
    fun theNearestClearPlaceIsTaken() {
        val die = Slot(450f, 360f, 40f, 40f) // just under the window's bottom edge
        val at = ClearOf.place(want, listOf(die), table)
        // The bottom must clear the die's top less its gap: 360 − 8 = 352, so the window rises 28 to 212 (a step is 8: 32).
        assertEquals(want.top - 32f, at.top)
        assertEquals(want.left, at.left)
    }

    @Test
    fun sidewaysWhenUpAndDownAreBlocked() {
        // Too little room between these two for the window: it must step out of their column.
        val above = Slot(400f, 0f, 200f, 250f)
        val below = Slot(400f, 370f, 200f, 230f)
        val die = Slot(480f, 300f, 40f, 40f)
        val at = ClearOf.place(want, listOf(above, below, die), table)
        assertFalse(listOf(above, below, die).any { ClearOf.overlaps(at, it.inflated(8f)) })
        assertTrue(at.left != want.left)
    }

    @Test
    fun nowhereClearKeepsTheWindowWhereItWasWanted() {
        val everything = listOf(table.inflated(10f))
        assertEquals(want, ClearOf.place(want, everything, table))
    }

    @Test
    fun touchingIsNotOverlapping() {
        assertFalse(ClearOf.overlaps(Slot(0f, 0f, 10f, 10f), Slot(10f, 0f, 10f, 10f)))
        assertTrue(ClearOf.overlaps(Slot(0f, 0f, 10f, 10f), Slot(9f, 9f, 10f, 10f)))
    }
}
