package com.kaiharimoto.neue.lounge

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.match.AgentPlayer
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.FlowCollector
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeoutOrNull
import java.io.File
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** A request in the Lounge counts against the day however it ends. */
class LoungeMeterTest {
    private val dir = Files.createTempDirectory("lounge-meter").toFile()
    private val file = File(dir, "ai-spend.json")
    private val spending = LoungeSpending(dir) { "2026-12-24" }
    private val spent: Long? get() = spending.now()?.tokens

    private fun metered(answers: suspend FlowCollector<BackendEvent>.() -> Unit) = LoungeMeter(object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest): Flow<BackendEvent> = flow { answers() }
    }, spending)

    /** Four hundred characters of instructions: a hundred tokens. */
    private val request = TurnRequest("x".repeat(400), emptyList(), emptyList())

    private fun ask(answers: suspend FlowCollector<BackendEvent>.() -> Unit) = runBlocking { metered(answers).turn(request).collect {} }

    @Test
    fun oneNobodyWaitsForCountsItsSize() = runBlocking {
        val model = metered { emit(BackendEvent.TextDelta("y".repeat(40))); awaitCancellation() }
        withTimeoutOrNull(100) { model.turn(request).collect {} }
        assertEquals(110, spent)
    }

    @Test
    fun oneWhoseSpendingIsNotToldCountsItsSize() {
        ask { emit(BackendEvent.Finished(StopReason.END, null, text = "z".repeat(80))) }
        assertEquals(120, spent)
    }

    @Test
    fun oneThatIsToldCountsThat() {
        ask { emit(BackendEvent.Finished(StopReason.END, null, Usage(input = 7, output = 3))) }
        assertEquals(10, spent)
    }

    @Test
    fun oneTurnedAwayBeforeAWordHasSpentNothing() {
        ask { emit(BackendEvent.Failed("no")) }
        assertEquals(0, spent)
        ask { emit(BackendEvent.TextDelta("y".repeat(40))); emit(BackendEvent.Failed("no")) }
        assertEquals(110, spent)
    }

    @Test
    fun oneUnderWayCountsBeforeItIsOver() {
        ask {
            assertEquals(100, spent)
            assertFalse(file.exists(), "and is not written down yet")
            emit(BackendEvent.Finished(StopReason.END, null, Usage(input = 7, output = 3)))
        }
        assertEquals(10, spent)
        assertTrue("\"tokens\":10" in file.readText())
    }

    /** While the day's file cannot be read nothing is lost: it is counted once it can be. */
    @Test
    fun whatCannotBeWrittenDownIsKeptUntilItCanBe() {
        // A folder where the file should be is there and does not read.
        val elsewhere = Files.createTempDirectory("lounge-unread").toFile()
        val there = File(elsewhere, "ai-spend.json").apply { mkdirs() }
        val day = LoungeSpending(elsewhere) { "2026-12-24" }
        day.begun(100)
        day.over(100, 40)
        assertNull(day.now())
        there.delete()
        there.writeText("""{"day":"2026-12-24","tokens":5}""")
        assertEquals(45, day.now()?.tokens)
        assertTrue("\"tokens\":45" in there.readText())
    }

    @Test
    fun aRefusedKeyIsSaidInAWordOfOurOwn() = runBlocking {
        fun said(failure: BackendEvent.Failed): String? {
            val model = metered { emit(failure) }
            val player = AgentPlayer(model, "", emptyList(), "", "", 2, 0, { 0L }, AiSession(id = "s", title = "", createdAt = 0, updatedAt = 0))
            return runBlocking { model.cue(player, "Play", ToolRunner { error("no tool is called") }) }.failed?.let(LoungeMeter::whyNot)
        }
        assertEquals("the provider refused the connection", said(BackendEvent.Failed("bad key ab12", auth = true)))
        assertEquals("the provider could not answer", said(BackendEvent.Failed("bad request")))
        assertEquals(LoungeMeter.SILENT, LoungeMeter.whyNot("The model stopped without an answer."))
    }
}
