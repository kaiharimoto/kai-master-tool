package com.kaiharimoto.mastertool.core.input

import com.kaiharimoto.mastertool.core.input.KeyboardState.HIDDEN
import com.kaiharimoto.mastertool.core.input.KeyboardState.MOVING
import com.kaiharimoto.mastertool.core.input.KeyboardState.SHOWN
import kotlin.test.Test
import kotlin.test.assertEquals

class KeyboardLetGoTest {
    /** Each step's answer, for the steps in order. */
    private fun run(vararg steps: Pair<KeyboardState, Long?>): List<Boolean> {
        val rule = KeyboardLetGo()
        return steps.map { (state, session) -> rule.next(state, session) }
    }

    @Test
    fun aShownKeyboardPutAwayLetsGoOfTheFieldItServed() {
        // A tap on the search: the keyboard slides up, stands, and the person swipes it away.
        assertEquals(listOf(false, false, false, true), run(MOVING to 1L, SHOWN to 1L, MOVING to 1L, HIDDEN to 1L))
    }

    @Test
    fun aShowThatFailedLetsGoOfNothing() {
        // The tablet walk of d396821: the first show failed (the inset rose and fell, never settled up) and the second
        // finished over the field. The field keeps its focus throughout.
        assertEquals(listOf(false, false, false, false, false), run(MOVING to 1L, HIDDEN to 1L, MOVING to 1L, SHOWN to 1L, SHOWN to 1L))
    }

    @Test
    fun aCloseSeenLateLetsGoOfNothingTakenAfterIt() {
        // The phone walk of b2d66a9: field 1's keyboard stood up and was put away, but the close reached the rule only after
        // field 2 had taken focus. Field 2 keeps it.
        assertEquals(listOf(false, false), run(SHOWN to 1L, HIDDEN to 2L))
    }

    @Test
    fun aFieldSwitchedToWithTheKeyboardUpIsServedToo() {
        // From the deck's name to the search without the keyboard going down: putting it away lets go of the search.
        assertEquals(listOf(false, false, true), run(SHOWN to 1L, SHOWN to 2L, HIDDEN to 2L))
    }

    @Test
    fun withNoFieldNothingLetsGo() {
        assertEquals(listOf(false, false), run(SHOWN to null, HIDDEN to null))
        // A keyboard that stood up with no field of the app's (the system's own) serves nothing a later field could lose.
        assertEquals(listOf(false, false, false), run(SHOWN to null, HIDDEN to 1L, HIDDEN to 1L))
    }

    @Test
    fun aKeyboardStandingWithNoTypingServesNoFieldTakenUnderIt() {
        // The phone walk of f554866: the system's PIN prompt had its keyboard up, the app had no text focus, and a field was
        // tapped while that keyboard's inset still stood; it went down and the field was let go of. Now it keeps its focus.
        assertEquals(listOf(false, false, false), run(SHOWN to null, SHOWN to 4L, HIDDEN to 4L))
        // Once that keyboard has gone down, the field's own keyboard serves it as any other.
        assertEquals(
            listOf(false, false, false, false, false, true),
            run(SHOWN to null, SHOWN to 4L, HIDDEN to 4L, MOVING to 4L, SHOWN to 4L, HIDDEN to 4L),
        )
        // A keyboard left up after typing ended (Done, then a field tapped before it went down) serves the new field nothing.
        assertEquals(listOf(false, false, false, false), run(SHOWN to 1L, SHOWN to null, SHOWN to 2L, HIDDEN to 2L))
    }

    @Test
    fun theTraceSaysWhatItServes() {
        val rule = KeyboardLetGo()
        rule.next(SHOWN, 5L)
        assertEquals("serves typing 5", rule.words())
        rule.next(SHOWN, null)
        assertEquals("serves nobody (it stood with no typing)", rule.words())
        rule.next(HIDDEN, null)
        assertEquals("serves nobody", rule.words())
    }

    @Test
    fun aCloseIsAnsweredOnce() {
        // Two settled closes in a row (a recomposition, a second read): the field lets go once.
        assertEquals(listOf(false, true, false), run(SHOWN to 3L, HIDDEN to 3L, HIDDEN to 3L))
    }
}
