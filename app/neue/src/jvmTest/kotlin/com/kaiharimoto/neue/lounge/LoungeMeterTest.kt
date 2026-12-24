package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.flow.toList
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A request in the Lounge counts against the day however it ends. */
class LoungeMeterTest {
    private var cut = 0L

    private fun metered(answers: suspend FlowCollector<BackendEvent>.() -> Unit) = LoungeMeter(object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow(answers)
    }) { cut += it }

    /** Four hundred characters of instructions: a hundred tokens. */
    private val request = TurnRequest("x".repeat(400), emptyList(), emptyList())

    private fun usage(model: ModelBackend): Usage? = runBlocking { model.turn(request).toList() }.filterIsInstance<BackendEvent.Finished>().single().usage

    @Test
    fun oneNobodyWaitsForCountsItsSize() = runBlocking {
        val model = metered { emit(BackendEvent.TextDelta("y".repeat(40))); awaitCancellation() }
        withTimeoutOrNull(100) { model.turn(request).collect {} }
        assertEquals(110, cut)
    }

    @Test
    fun oneWhoseSpendingIsNotToldCountsItsSize() {
        val answer = ChatTurn.user("z".repeat(80))
        val told = usage(metered { emit(BackendEvent.Finished(StopReason.END, answer)) })!!
        assertTrue(told.input == 100L && told.output >= 20, told.toString())
        assertEquals(0, cut)
    }

    @Test
    fun oneThatIsToldCountsThat() {
        assertEquals(Usage(input = 7, output = 3), usage(metered { emit(BackendEvent.Finished(StopReason.END, null, Usage(input = 7, output = 3))) }))
        assertEquals(0, cut)
    }

    @Test
    fun oneTurnedAwayBeforeAWordHasSpentNothing() = runBlocking {
        metered { emit(BackendEvent.Failed("no")) }.turn(request).collect {}
        assertEquals(0, cut)
        metered { emit(BackendEvent.TextDelta("y".repeat(40))); emit(BackendEvent.Failed("no")) }.turn(request).collect {}
        assertEquals(110, cut)
    }
}
