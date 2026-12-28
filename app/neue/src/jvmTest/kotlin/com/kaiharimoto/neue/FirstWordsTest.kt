package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.input.DeskWords
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull

/**
 * The first words to a finger, of what it does to a card, are the builder's: on Duel a card pressed and held says what it can
 * do, and does not open large as they have it (B1280).
 */
class FirstWordsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun theyAreLeftOnTheBuilder() {
        val neue = TestHolders.make(scope).neue
        neue.note = Note(DeskWords.TOUCH_INTRO, "All gestures")
        neue.go(Page.BUILDER)
        assertEquals(DeskWords.TOUCH_INTRO, neue.note?.message)
        neue.go(Page.DUEL)
        assertEquals(Page.DUEL, neue.page)
        assertNull(neue.note)
    }

    @Test
    fun anyOtherNoteGoesAlong() {
        val neue = TestHolders.make(scope).neue
        neue.note = Note("Saved")
        neue.go(Page.DUEL)
        assertEquals("Saved", neue.note?.message)
    }
}
