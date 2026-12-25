package com.kaiharimoto.mastertool.core.ai.crew

import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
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

    /** A role that may start its own kind: the line of work the starter-and-child rule is about (O.4b's workers). */
    private val helper = AgentRole("helper", "helps", "help", emptySet(), spawns = setOf("helper"), looksOnly = false)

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
        assertTrue(refused.refused!!.endsWith("this was not to wait."), refused.refused)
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

    /** All or nothing: two tasks asking for {A, B} and {B, A} never each hold one and wait on the other. */
    @Test
    fun claimsAreTakenAllOrNothingSoCrossedAsksBothFinish() = runTest {
        val e = engine("crewX")
        val a = Claim("playbook:A", write = true)
        val b = Claim("playbook:B", write = true)
        val ids = listOf(listOf(a, b), listOf(b, a)).map { cs ->
            e.spawn(CrewEntry.ROOT, null, scout, "both", null, "api", claims = cs) { delay(1_000); CrewEngine.Outcome("ok") }.task!!
        }
        assertEquals(listOf(TaskState.DONE, TaskState.DONE), e.wait(ids, all = true, timeoutMs = 60_000).map { it.state })
        assertEquals(emptyMap(), board.holders())
    }

    /**
     * A starter's claim is shared with the task it started (one line of work), and both finish; a task in another line
     * waits as usual; a claim held further up the line is refused at spawn, never queued.
     */
    @Test
    fun aChildSharesItsStartersClaimAndAnotherLineWaits() = runTest {
        val e = engine("crewY")
        val done = CompletableDeferred<Unit>()
        var child: String? = null
        var grandchildRefusal: String? = null
        val parent = e.spawn(CrewEntry.ROOT, null, helper, "write and delegate", null, "api", claims = listOf(w)) { work ->
            val c = e.spawn(work.task, helper, helper, "help write", null, "api", claims = listOf(w)) { inner ->
                grandchildRefusal = e.spawn(inner.task, helper, helper, "help more", null, "api", claims = listOf(w)) { CrewEngine.Outcome("x") }.refused
                CrewEngine.Outcome("helped")
            }.task!!
            child = c
            e.wait(listOf(c), all = true, timeoutMs = 60_000)
            done.await()
            CrewEngine.Outcome("written")
        }.task!!
        delay(100)
        assertEquals(TaskState.DONE, e.snapshot().task(child!!)!!.state, "the child ran under its starter's claim")
        // The grandchild may share its own starter's claim, but its starter's starter holds it too: refused at spawn,
        // never queued behind a task that waits on it.
        assertTrue(grandchildRefusal.orEmpty().contains("held by a task that started this one"), grandchildRefusal)
        // Another line in the crew waits for the line holding it.
        val other = e.spawn(CrewEntry.ROOT, null, scout, "another line", null, "api", claims = listOf(w)) { CrewEngine.Outcome("later") }.task!!
        delay(100)
        assertEquals(TaskState.QUEUED, e.snapshot().task(other)!!.state)
        done.complete(Unit)
        assertEquals(TaskState.DONE, e.wait(listOf(parent, other), all = true, timeoutMs = 60_000).last().state)
    }

    /** A holder that ended without letting go is released when someone waits on it, and said. */
    @Test
    fun aLeakedClaimIsLetGoAndSaid() = runTest {
        val leaked = mutableListOf<String>()
        val board = ClaimBoard(alive = { it != "gone/t1" }, onLeak = { leaked += it })
        assertNull(board.take("gone/t1", listOf(w), wait = false))
        assertNull(board.take("live/t1", listOf(w), wait = true))
        assertEquals(listOf("gone/t1"), leaked)
        assertEquals(setOf("live/t1"), board.holders().keys)
    }

    /** A World and a file inside it are one thing to write (B405); two files of it are not. */
    @Test
    fun aWorldAndAFileOfItHaveOneWriter() = runTest {
        val (world, file, other) = listOf("world:w1", "world:w1/lib/a.js", "world:w1/lib/a.json").map { Claim(it, write = true) }
        val board = ClaimBoard()
        assertNull(board.take("a", listOf(file), wait = false))
        assertEquals("world:w1 is being written by a", board.take("b", listOf(world), wait = false))
        assertNull(board.take("b", listOf(other, Claim("world:w10", write = true)), wait = false))
        board.release("a")
        board.release("b")
        assertNull(board.take("b", listOf(world), wait = false))
        assertEquals("world:w1/lib/a.js is being written by b", board.take("a", listOf(file), wait = false))
    }

    /** One file of a World has one writer, however it was spelt (B405), and is claimed by the path it is written at. */
    @Test
    fun aFileOfAWorldSpeltAnotherWayIsTheSameFile() = runTest {
        for (spelt in listOf("w1/./lib/a.js", "w1/lib//a.js", "w1/lib\\a.js")) assertEquals("world:w1/lib/a.js", Claim.parse("write world:$spelt")?.resource, spelt)
        for (unsafe in listOf("w1/", "w1/../a.js", "w1/a/../b.js", "w1/.hidden")) assertNull(Claim.parse("write world:$unsafe"), unsafe)
        val board = ClaimBoard()
        assertNull(board.take("a", listOf(Claim.parse("write world:w1/lib/a.js")!!), wait = false))
        assertEquals("world:w1/lib/A.js is being written by a", board.take("b", listOf(Claim.parse("write world:w1/./lib/A.js")!!), wait = false))
        assertTrue(!Claim.covers("deck:D", "deck:d"))
        val asked = ClaimScope.needed("world_write", buildJsonObject { put("path", "./lib//a.js") }, null, null, "w1")
        assertEquals(listOf("world:w1/lib/a.js"), asked)
        assertNull(ClaimScope.writeRefusal("world_write", asked, listOf(Claim("world:w1/lib/a.js", true))))
        assertNull(ClaimScope.needed("world_write", buildJsonObject { put("path", "../a.js") }, null, null, "w1"))
    }
}
