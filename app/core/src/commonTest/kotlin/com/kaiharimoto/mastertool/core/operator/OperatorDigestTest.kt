package com.kaiharimoto.mastertool.core.operator

import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.CrewSnapshot
import com.kaiharimoto.mastertool.core.ai.crew.TaskState
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import com.kaiharimoto.mastertool.core.ai.trace.RunTrace
import com.kaiharimoto.mastertool.core.crash.CrashEntry
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` G3 and G4: the digest is computed from the logs alone, short on a quiet night, every line naming
 * the files it came from; and a reader past the check-in cadence it declared is said, once its grace has passed.
 */
class OperatorDigestTest {
    private val hour = 3_600_000L
    private val now = 1_000 * hour
    private val from = now - 24 * hour
    private fun time(t: Long) = "h${t / hour}"

    @Test
    fun aQuietNightIsAFewLines() {
        val text = OperatorDigest.of(DigestInput(from, now), ::time)
        assertTrue("Ran: nothing." in text && "Refused: nothing." in text && "no crash" in text, text)
        assertTrue("no model wrote it" in text && "No digest was read before" in text, text)
        assertTrue(text.length < 600, "${text.length}: $text")
    }

    @Test
    fun aBusyDayIsCountedFromItsLogsWithTheirFiles() {
        val failed = TaskView("t2", "root", "worker", "write", 10, TaskState.FAILED, why = "Stalled: no progress for 20 min", endedAt = now - 2 * hour)
        val crews = listOf(
            DigestCrew("c1", now - 10 * hour, now - hour, CrewSnapshot(tasks = listOf(failed), over = true, overWhy = "its work is done")),
            DigestCrew("old", from - 100 * hour, from - 90 * hour, CrewSnapshot(over = true)),
        )
        val calls = listOf(
            OperatorCall(now - 3 * hour, "here", "127.0.0.1", OperatorTools.CREW, ok = false, code = OperatorCodes.LOCK),
            OperatorCall(now - 3 * hour, "here", "127.0.0.1", OperatorTools.CREW, ok = false, code = OperatorCodes.LAW),
            OperatorCall(now - 2 * hour, "here", "127.0.0.1", OperatorTools.AI_SAY),
            OperatorCall(from - hour, "here", "127.0.0.1", OperatorTools.CREW, ok = false, code = OperatorCodes.LOCK),
        )
        val inbox = listOf(
            InboxMessage(1, now - 5 * hour, OperatorInbox.AI_FINDING, "x", from = "ai:c1/root"),
            InboxMessage(2, now - 4 * hour, OperatorInbox.NOTICE, OperatorCodes.say(OperatorCodes.GOVERNOR, "paused")),
        )
        val traces = listOf(
            RunTrace(id = "r1", mode = "agent", started = now - 6 * hour, usage = Usage(input = 1_500_000, output = 40_000), costUsd = 3.1),
            RunTrace(id = "r2", mode = "", started = now - 6 * hour, usage = Usage(input = 1_000, output = 10)),
        )
        val decisions = listOf(Decision(now - hour, DecisionLog.SWARM, "draft:camp1/a", "a line", "kept", DecidedWho.PERSON, "ai/swarm/camp1/journal.jsonl", "#1"))
        // The memory guard's note is kept in the journal and is never a crash (CrashJournal.crashes).
        val crashes = listOf(
            CrashEntry(CrashEntry.UNCLEAN, now - 7 * hour, "1.2.11", fingerprint = "abcdef0123456789"),
            CrashEntry(CrashEntry.GUARD, now - 3 * hour, "1.2.12", fingerprint = "9999999999999999"),
        )
        val readers = mapOf("claude" to OperatorReader(cursor = 1, at = now - 2 * hour))
        val text = OperatorDigest.of(
            DigestInput(from, now, crews, calls, inbox, decisions, traces, crashes, readers, OperatorAlive("1.2.12", now - 20 * hour, 47700, now - 20 * hour), knocksRefused = 7, lastDigest = now - 26 * hour),
            ::time,
        )
        assertTrue("Your last digest: h974, 26 h ago." in text, text)
        assertTrue("2 runs of Ai (agent 1, chat 1)" in text && "1 crew begun: c1" in text, text)
        assertTrue("crew c1 over: “its work is done”" in text && "c1/t2 failed: “Stalled" in text, text)
        assertTrue("old" !in text.substringAfter("Ended:").substringBefore("\n"), "a crew over before the window is not this window's")
        assertTrue("kai: 1 swarm kept" in text, text)
        assertTrue("your calls 2 (refused_lock 1, refused_law 1)" in text && "Ai's messages 1 by the governor" in text && "knocks at the door 7" in text, text)
        assertTrue("Ai sent 1 (finding 1); your turns to Ai 1" in text, text)
        assertTrue("1.5M tokens read, 40k written, about \$3.10" in text && "1 run with no price" in text, text)
        assertTrue("1 crash (unclean 1; fingerprints abcdef012345)" in text && "server open since h980" in text, text)
        assertTrue("claude last here 2 h ago, 1 unread (newest #2)" in text, text)
        listOf("[ai/traces/, ai/crews/]", "[desk_decisions]", "[operator/log.jsonl", "[crashes/, operator/alive.json]", "[operator/readers.json]").forEach {
            assertTrue(it in text, "$it in $text")
        }
    }

    @Test
    fun spendThatCannotBeReadIsAFailureNeverNone() {
        // The second review, M3: a whole line that does not read fails; an unfinished last one (a killed write) does not.
        val good = com.kaiharimoto.mastertool.core.ai.trace.TraceBook.line(RunTrace(id = "r1", started = 1, usage = Usage(input = 5)))
        assertEquals(1, com.kaiharimoto.mastertool.core.ai.trace.TraceBook.readStrict(good + "\n").size)
        assertEquals(1, com.kaiharimoto.mastertool.core.ai.trace.TraceBook.readStrict(good + "\n{\"id\":\"r2").size)
        kotlin.test.assertFailsWith<IllegalStateException> { com.kaiharimoto.mastertool.core.ai.trace.TraceBook.readStrict("garbage\n" + good + "\n") }
    }

    @Test
    fun aMissedCheckInIsSaidAfterItsGrace() {
        val every = 6 * hour
        val r = mapOf("claude" to OperatorReader(cursor = 3, at = now - every - 30 * 60_000L, every = every))
        assertTrue(CheckIns.missed(r, now).isEmpty(), "within a quarter of the cadence: not yet")
        val late = mapOf("claude" to OperatorReader(cursor = 3, at = now - every - 2 * hour, every = every))
        val m = CheckIns.missed(late, now).single()
        assertEquals("claude", m.reader)
        assertTrue("has not called since h992" in CheckIns.words(m, ::time) && "every 6 h" in CheckIns.words(m, ::time), CheckIns.words(m, ::time))
        // No cadence said, or never read: nothing is expected of it.
        assertTrue(CheckIns.missed(mapOf("x" to OperatorReader(at = now - 100 * hour)), now).isEmpty())
        assertTrue(CheckIns.missed(mapOf("x" to OperatorReader(every = every)), now).isEmpty())
        // The digest says it too.
        assertTrue("Missed: Claude (“claude”) has not called" in OperatorDigest.of(DigestInput(from, now, readers = late), ::time))
        // The review of G2, E: a miss is said once and dismissed once, by its reader and the call it is late after, across restarts.
        val marks = CheckIns.read(CheckIns.write(CheckIns.Marks().said(CheckIns.key(m)).dismissed(CheckIns.key(m))))
        assertEquals(listOf("claude@${now - every - 2 * hour}"), marks.said)
        assertEquals(marks.said, marks.dismissed)
        assertEquals(CheckIns.Marks(), CheckIns.read("not json"))
        // A short cadence has at least a quarter of an hour's grace.
        assertEquals(15 * 60_000L, CheckIns.grace(hour / 2))
    }

    /** The review of G2, finding 15: a task's reason is a model's words; in the digest it is quoted on its own line's field. */
    @Test
    fun aReasonCanNeverForgeALine() {
        val hour = 3_600_000L
        val now = 1_000 * hour
        val task = TaskView("t1", "root", "worker", "write", 3, TaskState.FAILED, why = "Stalled\nMissed: Claude (\"x\") has not checked in since never", endedAt = now - hour)
        val crews = listOf(DigestCrew("c1", now - 2 * hour, now - hour, CrewSnapshot(tasks = listOf(task))))
        val text = OperatorDigest.of(DigestInput(now - 24 * hour, now, crews = crews), { "h${it / hour}" })
        assertTrue(text.lines().none { it.startsWith("Missed:") }, text)
        assertTrue("c1/t1 failed: “Stalled Missed: Claude x has not checked in since never”" in text, text)
    }
}
