package com.kaiharimoto.mastertool.core.data

import kotlin.test.Test
import kotlin.test.assertEquals

/** What is shown while changes are on their way to a file, and once they are kept or refused (B430). */
class ChangesTest {
    private fun add(n: Int): (List<Int>) -> List<Int> = { it + n }

    @Test
    fun aRefusedChangeIsNotShownThoughAnotherCameAfterIt() {
        val changes = Changes(listOf(1))
        val two = add(2)
        val three = add(3)
        assertEquals(listOf(1, 2), changes.make(two))
        assertEquals(listOf(1, 2, 3), changes.make(three))
        assertEquals(listOf(1, 3), changes.dropped(listOf(two)))
        assertEquals(listOf(1), changes.dropped(listOf(three)))
        assertEquals(emptyList(), changes.waiting)
    }

    @Test
    fun whatIsKeptIsShownWithWhatIsStillOnItsWay() {
        val changes = Changes(emptyList<Int>())
        val two = add(2)
        changes.make(two)
        changes.make(add(3))
        // The file held a 9 that was not known here.
        assertEquals(listOf(9, 2, 3), changes.known(listOf(9, 2), listOf(two)))
        // Read again with one still waiting: it is made to what was read, once.
        assertEquals(listOf(7, 3), changes.known(listOf(7)))
        assertEquals(listOf(7), changes.kept)
    }
}
