package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.delay
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * O.4a, claims: one writer a thing across every crew — a second writer waits its turn (said in the log, waiting and
 * never stuck) or is refused when it said not to wait; a read never blocks; a claim goes with its task's end.
 */
class ClaimBoardTest {
    private val board = ClaimBoard()
    private fun TestScope.engine(id: String) = CrewEngine(id, backgroundScope, CrewBounds(), now = { testScheduler.currentTime }, atOnce = { 4 }, board = board)
    private val scout = Roles.SCOUT
    private val w = Claim("playbook:d1", write = true)

    @Test
    fun theBoardHoldsOneWriterAThingAndReadsNeverBlock() = runTest {
        assertNull(board.take("a", listOf(w), wait = false))
        assertEquals("playbook:d1 is being written by a", board.take("b", listOf(w), wait = false))
        assertNull(board.take("c", listOf(Claim("playbook:d1")), wait = false), "a read never blocks")
        assertNull(board.take("d", listOf(Claim("playbook:d2", write = true)), wait = false), "another thing is free")
        board.release("a")
        assertNull(board.take("b", listOf(w), wait = false))
        assertTrue(Claim.valid("world:w1/lib/x.js") && Claim.valid("ui") && !Claim.valid("files:/etc") && !Claim.valid("deck:"))
        assertEquals(w, Claim.parse("write playbook:d1"))
    }

    @Test
    fun aSecondWriterInAnotherCrewWaitsItsTurnAndSaysWhy() = runTest {
        val a = engine("crewA")
        val b = engine("crewB")
        val gate = CompletableDeferred<Unit>()
        val first = a.spawn(CrewEntry.ROOT, null, scout, "write it", null, "api", claims = listOf(w)) { gate.await(); CrewEngine.Outcome("done") }.task!!
        delay(10)
        var ran = false
        val second = b.spawn(CrewEntry.ROOT, null, scout, "write it too", null, "api", claims = listOf(w)) { ran = true; CrewEngine.Outcome("done") }.task!!
        delay(10)
        val waiting = b.snapshot().task(second)!!
        assertEquals(TaskState.QUEUED, waiting.state, "waiting its turn, never counted at work")
        assertEquals("playbook:d1 is being written by crewA/$first", waiting.waitingFor)
        assertTrue(!ran)
        // A reader in a third crew is not held up.
        val c = engine("crewC")
        val reader = c.spawn(CrewEntry.ROOT, null, scout, "read it", null, "api", claims = listOf(Claim("playbook:d1"))) { CrewEngine.Outcome("read") }.task!!
        assertEquals(TaskState.DONE, c.wait(listOf(reader), all = true, timeoutMs = 60_000).single().state, "a reader is never held up")
        // Told not to wait: refused at once, with why.
        val refused = b.spawn(CrewEntry.ROOT, null, scout, "write now or not", null, "api", claims = listOf(w), waitClaims = false) { CrewEngine.Outcome("x") }
        assertTrue(refused.refused!!.startsWith("playbook:d1 is being written by crewA/"), refused.refused)
        gate.complete(Unit)
        assertEquals(TaskState.DONE, b.wait(listOf(second), all = true, timeoutMs = 60_000).single().state)
        assertTrue(ran)
        assertEquals(emptyMap(), board.holders(), "every claim went with its task's end")
    }

    @Test
    fun aClaimThatNamesNothingIsRefusedAtSpawn() = runTest {
        val r = engine("crewD").spawn(CrewEntry.ROOT, null, scout, "x", null, "api", claims = listOf(Claim("files:/home", write = true))) { CrewEngine.Outcome("x") }
        assertTrue(r.refused!!.contains("is not a thing a task can claim"), r.refused)
        val none = CrewEngine("crewE", this.backgroundScope, CrewBounds(), now = { 0 }).spawn(CrewEntry.ROOT, null, scout, "x", null, "api", claims = listOf(w)) { CrewEngine.Outcome("x") }
        assertTrue(none.refused!!.contains("holds no claims"), none.refused)
    }
}
