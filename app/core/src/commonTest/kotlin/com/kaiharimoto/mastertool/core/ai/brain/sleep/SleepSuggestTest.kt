package com.kaiharimoto.mastertool.core.ai.brain.sleep

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** W.3e: a sleep is suggested when the deck changed, much is new, or a week has passed with something learned. */
class SleepSuggestTest {
    private fun book(n: Int, at: Long) = Playbook("d", List(n) { Play("principle-$it", Play.Kind.PRINCIPLE, "p$it", updatedAt = at) }, n + 1)
    private val day = SleepFind.DAY

    @Test
    fun suggestedOnlyForAReason() {
        assertNull(SleepSuggest.why(null, book(5, 1), "", 10 * day), "a small brain with no sleep: nothing yet")
        assertTrue(SleepSuggest.why(null, book(30, 1), "", 10 * day)!!.contains("no sleep yet"))
        val last = SleepRecord(3, "d", 10 * day, deckPrint = "p1")
        assertNull(SleepSuggest.why(last, book(5, 1), "p1", 11 * day), "nothing new, the same deck")
        assertEquals("the deck changed since sleep 3", SleepSuggest.why(last, book(5, 1), "p2", 11 * day))
        assertTrue(SleepSuggest.why(last, book(31, 11 * day), "p1", 12 * day)!!.startsWith("31 entries new"))
        assertNull(SleepSuggest.why(last, book(2, 11 * day), "p1", 12 * day), "two new: not yet a week")
        assertTrue(SleepSuggest.why(last, book(2, 11 * day), "p1", 18 * day)!!.startsWith("a week since sleep 3"))
    }
}
