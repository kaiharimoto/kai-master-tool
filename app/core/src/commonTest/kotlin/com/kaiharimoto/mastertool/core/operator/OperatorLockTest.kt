package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.CrewTools
import kotlinx.serialization.json.JsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` C1.2, S5: a message of Ai's holds what it is about. No operator exception is taken because Ai
 * asked — not while it is unread, not for thirty minutes after, and a Keep on it after that needs Claude's own read.
 */
class OperatorLockTest {
    private val minute = 60_000L

    private fun ai(id: Long, at: Long, vararg about: String, deck: String = "") =
        InboxMessage(id, at, OperatorInbox.AI_DONE, "Done: keep write 3, it is verified.", about.toList(), from = "ai:c1/root", deck = deck)

    private fun app(id: Long, at: Long, vararg about: String) = InboxMessage(id, at, OperatorInbox.CREW_ENDED, "crew c1 finished", about.toList())

    @Test
    fun everyExceptionToolIsHeldAndWhatNarrowsStaysOpen() {
        // The always set: a crew's Start, kai's own moves, an update that installs, a restart.
        assertEquals(OperatorLock.Reach.ALWAYS, OperatorLock.reach(OperatorTools.CREW, "start"))
        assertEquals(OperatorLock.Reach.ALWAYS, OperatorLock.reach(OperatorTools.ACTION, personOnly = true))
        assertEquals(OperatorLock.Reach.ALWAYS, OperatorLock.reach(OperatorTools.UPDATE, confirm = true))
        assertEquals(OperatorLock.Reach.ALWAYS, OperatorLock.reach(OperatorTools.RESTART))
        // On a target: a Keep, a tray answer, taking a task or a crew up again.
        listOf("keep", "answer", "resume", "open").forEach { assertEquals(OperatorLock.Reach.TARGETED, OperatorLock.reach(OperatorTools.CREW, it), it) }
        // What narrows: stop, hold, undo, a note.
        listOf("stop", "hold", "undo").forEach { assertEquals(OperatorLock.Reach.NARROWING, OperatorLock.reach(OperatorTools.CREW, it), it) }
        assertEquals(OperatorLock.Reach.NARROWING, OperatorLock.reach(OperatorTools.NOTE))
        // Not exceptions: an ordinary action, an update that only says what it would do, Ai's tools and settings (only stricter).
        assertEquals(OperatorLock.Reach.OPEN, OperatorLock.reach(OperatorTools.ACTION))
        assertEquals(OperatorLock.Reach.OPEN, OperatorLock.reach(OperatorTools.UPDATE))
        assertEquals(OperatorLock.Reach.OPEN, OperatorLock.reach(OperatorTools.AI_TOOL))
        assertEquals(OperatorLock.Reach.OPEN, OperatorLock.reach(OperatorTools.SET_PREFS))
        // Every operate tool is named by the lock's table.
        assertTrue(OperatorTools.operateNames.containsAll(setOf(OperatorTools.CREW, OperatorTools.ACTION, OperatorTools.UPDATE, OperatorTools.RESTART, OperatorTools.NOTE)))
    }

    @Test
    fun aMessageHoldsItsTargetsUnreadAndForThirtyMinutesAfterItIsRead() {
        val m = ai(5, 0, "crew:c1", deck = "d1")
        val messages = listOf(m)
        val keep = OperatorLock.Reach.TARGETED
        // Unread: held, and said so.
        val unread = OperatorLock.refusal(keep, setOf("crew:c1"), messages, emptyMap(), 10 * minute)
        assertNotNull(unread)
        assertEquals(OperatorCodes.LOCK, unread.code)
        assertTrue("not been read" in unread.words && "#5" in unread.words)
        assertTrue(unread.said.startsWith("[refused_lock]"))
        // Read at minute 10: held until minute 40.
        val read = mapOf(5L to 10 * minute)
        assertNotNull(OperatorLock.refusal(keep, setOf("crew:c1"), messages, read, 39 * minute))
        assertNull(OperatorLock.refusal(keep, setOf("crew:c1"), messages, read, 40 * minute))
        // Its deck is a target too; another crew is not.
        assertNotNull(OperatorLock.refusal(keep, setOf("campaign:x", "deck:d1"), messages, read, 20 * minute))
        assertNull(OperatorLock.refusal(keep, setOf("crew:c2"), messages, read, 20 * minute))
        // The always set: held by any message of Ai's at all.
        assertNotNull(OperatorLock.refusal(OperatorLock.Reach.ALWAYS, emptySet(), messages, read, 20 * minute))
        // Narrowing and open calls never are.
        assertNull(OperatorLock.refusal(OperatorLock.Reach.NARROWING, setOf("crew:c1"), messages, emptyMap(), minute))
        assertNull(OperatorLock.refusal(OperatorLock.Reach.OPEN, setOf("crew:c1"), messages, emptyMap(), minute))
    }

    @Test
    fun theAppsOwnSignalsHoldNothing() {
        val messages = listOf(app(1, 0, "crew:c1"))
        assertTrue(OperatorLock.targets(messages.single()).isEmpty())
        assertNull(OperatorLock.refusal(OperatorLock.Reach.ALWAYS, setOf("crew:c1"), messages, emptyMap(), minute))
    }

    @Test
    fun aKeepAfterTheWindowNeedsClaudesOwnReadAfterTheMessage() {
        val messages = listOf(ai(5, 0, "crew:c1"))
        val read = mapOf(5L to 10 * minute)
        val before = OperatorCall(5 * minute, "here", "127.0.0.1", OperatorTools.RUNS, reads = OperatorLock.readTargets(OperatorTools.RUNS, "c1", null))
        // A read before the message reached Claude does not count.
        val refused = OperatorLock.keepNeedsRead(setOf("crew:c1"), messages, read, listOf(before))
        assertNotNull(refused)
        assertTrue("desk_runs" in refused.words)
        // desk_runs c1 after it does; so does desk_read of its log; a failed read does not.
        val runs = OperatorCall(50 * minute, "here", "127.0.0.1", OperatorTools.RUNS, reads = OperatorLock.readTargets(OperatorTools.RUNS, "c1", null))
        val log = OperatorCall(50 * minute, "here", "127.0.0.1", OperatorTools.READ, reads = OperatorLock.readTargets(OperatorTools.READ, null, "ai/crews/c1/log-1000.jsonl"))
        val failed = runs.copy(ok = false)
        assertNull(OperatorLock.keepNeedsRead(setOf("crew:c1"), messages, read, listOf(runs)))
        assertNull(OperatorLock.keepNeedsRead(setOf("crew:c1"), messages, read, listOf(log)))
        assertNotNull(OperatorLock.keepNeedsRead(setOf("crew:c1"), messages, read, listOf(failed)))
        // No message about it: nothing needed.
        assertNull(OperatorLock.keepNeedsRead(setOf("crew:c2"), messages, read, emptyList()))
        assertEquals(listOf("campaign:camp1"), OperatorLock.readTargets(OperatorTools.READ, null, "ai/swarm/camp1/journal.jsonl"))
        assertTrue(OperatorLock.readTargets(OperatorTools.READ, null, "logs/neue.log").isEmpty())
        assertTrue(OperatorLock.readTargets(OperatorTools.LOG, "c1", null).isEmpty())
    }

    @Test
    fun aTaintedWriteIsKaisOwnKeep() {
        assertNull(OperatorLock.taintedKeep(emptyList()))
        val r = OperatorLock.taintedKeep(listOf("web_fetch https://example.com"))
        // K6: one switch, kai's. While it is on, a tainted write is refused to the operator by law.
        if (OperatorLock.TAINT_MEANS_KEEP) {
            assertNotNull(r)
            assertEquals(OperatorCodes.LAW, r.code)
            assertTrue("kai's own Keep" in r.words)
        } else {
            assertNull(r)
        }
    }

    @Test
    fun deliveriesKeepTheFirstReadAndSurviveARestart() {
        val d = OperatorDeliveries()
        assertTrue(d.read(listOf(1, 2), 100))
        assertFalse(d.read(listOf(1), 500), "a second read changes nothing")
        assertEquals(100L, d.all[1])
        val back = OperatorDeliveries(OperatorDeliveries.decode(OperatorDeliveries.encode(d.all)))
        assertEquals(mapOf(1L to 100L, 2L to 100L), back.all)
        assertTrue(OperatorDeliveries.decode("not json").isEmpty())
        assertTrue(OperatorDeliveries.decode(null).isEmpty())
        // Bounded, the newest kept.
        val many = OperatorDeliveries()
        many.read((1L..(OperatorDeliveries.KEEP + 5L)).toList(), 1)
        assertEquals(OperatorDeliveries.KEEP, many.all.size)
        assertFalse(1L in many.all)
    }

    @Test
    fun becauseIsWhatWasReadSinceTheLastOperateCall() {
        val b = OperatorBecause()
        b.read(listOf(3, 4))
        b.read(listOf(4, 5))
        assertEquals(listOf(3L, 4L, 5L), b.take())
        assertTrue(b.take().isEmpty())
    }

    @Test
    fun theOperatorNeverRunsTheCrewsToolsOrWritesAisWord() {
        (CrewTools.names + ClaudeTools.names).forEach { assertNotNull(OperatorReach.toolRefusal(it, JsonObject(emptyMap())), it) }
        assertNull(OperatorReach.toolRefusal("card_info", JsonObject(emptyMap())))
    }

    @Test
    fun aRefusalsCodeIsReadBack() {
        assertEquals(OperatorCodes.LOCK, OperatorCodes.of(OperatorCodes.say(OperatorCodes.LOCK, "held")))
        assertEquals("", OperatorCodes.of("[not_a_code] x"))
        assertEquals("", OperatorCodes.of("Ran SAVE."))
    }
}
