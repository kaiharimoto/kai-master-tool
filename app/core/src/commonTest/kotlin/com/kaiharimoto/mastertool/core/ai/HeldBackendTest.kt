package com.kaiharimoto.mastertool.core.ai

import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals

class HeldBackendTest {
    private var off = false
    private val given = mutableListOf<Boolean>()

    /** Says [events], and the settings change before the [most]th of them. */
    private fun says(ownLoop: Boolean, events: List<BackendEvent>, most: Int) = object : ModelBackend {
        override val runsOwnLoop = ownLoop
        override fun turn(request: TurnRequest) = flow {
            given += request.serverWeb
            events.forEachIndexed { n, e ->
                if (n == most) off = true
                emit(e)
            }
        }
    }

    /** What two turns come to, Ai turned off ([ai]) or its web alone. */
    private suspend fun told(ownLoop: Boolean, events: List<BackendEvent>, most: Int, ai: Boolean): List<BackendEvent> {
        off = false
        given.clear()
        val held = HeldBackend(says(ownLoop, events, most), ended = { HeldBackend.AI_OFF.takeIf { ai && off } }, web = { !off })
        val asked = TurnRequest("", emptyList(), emptyList(), serverWeb = true)
        return held.turn(asked).toList() + held.turn(asked).toList()
    }

    private val whole = BackendEvent.Finished(StopReason.END, null, Usage())
    private val lost = BackendEvent.Lost(null, whole = false)
    private fun text(words: String) = BackendEvent.TextDelta(words)
    private fun seen(name: String) = BackendEvent.ToolSeen(name, "")

    @Test
    fun whatWasStoppedIsSaidInOneSentence() {
        assertEquals(null, HeldBackend.stopped("Ai", emptyList()))
        assertEquals("Ai is off, which stopped its answer.", HeldBackend.stopped("Ai", listOf("its answer")))
        assertEquals("Ai is off, which stopped its answer, 2 agents and a match.", HeldBackend.stopped("Ai", listOf("its answer", "2 agents", "a match")))
    }

    @Test
    fun itsWebIsAskedAboutAtEveryRound() = runTest {
        val events = listOf(text("a"), whole)
        told(false, events, 9, ai = false)
        assertEquals(listOf(true, true), given)
        assertEquals(events + events, told(false, events, 1, ai = false), "the round it came in goes on")
        assertEquals(listOf(true, false), given)
    }

    @Test
    fun aPlansAppIsEndedWhereItReachesForTheWebAndNotBefore() = runTest {
        val events = listOf(text("a"), seen("TodoWrite"), text("b"), seen("WebSearch"), whole)
        assertEquals(events.take(4) + lost + BackendEvent.Failed(HeldBackend.WEB_CLOSED) + events, told(true, events, 1, ai = false))
        assertEquals(listOf(true, false), given)
        assertEquals(events + events, told(true, events, 9, ai = false))
    }

    /** One that holds its web is ended by what was tightened alone; what else takes the web does so from its next request. */
    @Test
    fun itsWebIsTakenFromItsNextRequestWhereNothingWasTightened() = runTest {
        val events = listOf(text("a"), seen("WebSearch"), whole)
        off = false
        val held = HeldBackend(says(true, events, 1), web = { !off }, webEnds = { true })
        val asked = TurnRequest("", emptyList(), emptyList(), serverWeb = true)
        assertEquals(events + events, held.turn(asked).toList() + held.turn(asked).toList())
        assertEquals(listOf(true, false), given)
    }

    @Test
    fun itIsAskedNothingMoreOnceItIsEnded() = runTest {
        val events = listOf(text("a"), text("b"), whole)
        val ended = BackendEvent.Failed(HeldBackend.AI_OFF)
        assertEquals(listOf(text("a"), text("b"), lost, ended, ended), told(false, events, 1, ai = true))
        assertEquals(1, given.size, "the second was never asked")
        assertEquals(events + ended, told(false, events, 2, ai = true), "an answer that came whole is kept, and paid for")
    }
}
