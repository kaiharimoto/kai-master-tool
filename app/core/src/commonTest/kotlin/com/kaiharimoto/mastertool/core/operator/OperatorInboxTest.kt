package com.kaiharimoto.mastertool.core.operator

import kotlinx.coroutines.async
import kotlinx.coroutines.test.runTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** `docs/operator/REDTEAM.md` S4a: the inbox Claude waits on — ordered, bounded, kept across a restart, and waited on. */
class OperatorInboxTest {
    @Test
    fun messagesAreReadAfterACursorAndIdsRiseAcrossARestart() = runTest {
        var now = 0L
        val lines = mutableListOf<String>()
        val box = OperatorInbox({ now }) { lines += it }
        box.post(OperatorInbox.CREW_ENDED, "crew c1 finished", listOf("crew:c1"))
        now += 1_000
        box.post(OperatorInbox.TASK_ENDED, "crew c2 · task t1 failed: Stalled", listOf("crew:c2"))
        assertEquals(listOf(1L, 2L), box.after(0).map { it.id })
        assertEquals(listOf(2L), box.after(1).map { it.id })
        // A restart reads the file back: the next id goes on from it.
        val again = OperatorInbox({ now })
        again.restore(lines.asSequence())
        assertEquals(2L, again.last)
        assertEquals(3L, again.post(OperatorInbox.NOTICE, "hello")!!.id)
    }

    @Test
    fun filesThatAreThereAndDoNotReadAreNoEmptyInbox() = runTest {
        var reads = false
        val (said, written) = mutableListOf<String>() to mutableListOf<String>()
        val old = OperatorInbox.line(InboxMessage(4, 0, OperatorInbox.NOTICE, "Before."))
        val box = OperatorInbox({ 0L }, saveAi = { written += it }, failed = { said += it }, load = { if (reads) OperatorInbox.Kept(sequenceOf(old)) else error("It is held.") }, append = { written += it })
        assertEquals("It is held.", box.unread())
        assertNull(box.post(OperatorInbox.NOTICE, "hello"))
        assertTrue(box.after(0).isEmpty() && box.fromAi().isEmpty() && box.everything().isEmpty())
        val draft = InboxMessage(0, 0, OperatorInbox.AI_DONE, "Done.", from = "ai:s/root")
        val refused = box.postAi(draft) { _, _ -> ChannelVerdict(true) } as OperatorInbox.Judged.Refused
        assertTrue("It is held." in refused.verdict.why && refused.notice == null)
        assertTrue(runCatching { box.holdTurn("s", 1, emptyList()) }.isFailure)
        // Said once, and nothing written over them.
        assertEquals(1, said.size, said.toString())
        assertTrue(written.isEmpty(), written.toString())
        reads = true
        assertNull(box.unread())
        assertEquals(listOf(4L, 5L), box.post(OperatorInbox.NOTICE, "hello").let { box.after(0).map { it.id } })
    }

    @Test
    fun theSameThingSaidTwiceInAMinuteIsOneMessageAndAnHourIsBounded() = runTest {
        var now = 0L
        val box = OperatorInbox({ now })
        assertTrue(box.post(OperatorInbox.QUESTION, "t1 asks: delete?", listOf("crew:c1")) != null)
        assertNull(box.post(OperatorInbox.QUESTION, "t1 asks: delete?", listOf("crew:c1")))
        // Nor does being cut as it is kept make it another.
        val long = "why ".repeat(OperatorInbox.WORDS)
        assertTrue(box.post(OperatorInbox.CRASH, long, listOf("crash:1\nagain")) != null)
        assertNull(box.post(OperatorInbox.CRASH, long, listOf("crash:1\nagain")))
        now += OperatorInbox.SAME_MS
        assertTrue(box.post(OperatorInbox.QUESTION, "t1 asks: delete?", listOf("crew:c1")) != null)
        repeat(OperatorInbox.PER_HOUR + 10) { box.post(OperatorInbox.NOTICE, "n$it") }
        assertEquals(OperatorInbox.PER_HOUR, box.after(0, 1_000).size)
        now += OperatorInbox.HOUR_MS
        box.post(OperatorInbox.NOTICE, "next hour")
        assertTrue(box.after(0, 1_000).any { "were not kept" in it.words }, "the dropped are counted aloud")
    }

    @Test
    fun aWaitReturnsWhenAMessageArrivesAndOtherwiseTimesOut() = runTest {
        val box = OperatorInbox({ 0L })
        assertTrue(box.wait(0, 1_000).isEmpty())
        val waiting = async { box.wait(0, 60_000) }
        box.post(OperatorInbox.CRASH, "unclean on 1.2.12", listOf("crash:1"))
        assertEquals("unclean on 1.2.12", waiting.await().single().words)
    }

    @Test
    fun onlyWhatWasLetGoIsSaidToBe() = runTest {
        var now = 0L
        val box = OperatorInbox({ now })
        assertFalse(box.missed(0))
        // Ai's message first, then the app's own: none is gone, though the app's first is not number one.
        box.holdTurn("c1", 7, emptyList())
        box.post(OperatorInbox.CREW_ENDED, "crew c1 finished", listOf("crew:c1"))
        assertFalse(box.missed(0))
        repeat(OperatorInbox.KEEP) { now += OperatorInbox.HOUR_MS; box.post(OperatorInbox.NOTICE, "n$it") }
        assertTrue(box.missed(0) && box.missed(1))
        assertFalse(box.missed(2))
    }

    @Test
    fun readersKeepTheirCursors() {
        val text = OperatorReader.write(mapOf("claude" to OperatorReader(7, 99)))
        assertEquals(7L, OperatorReader.read(text)["claude"]!!.cursor)
        assertTrue(OperatorReader.read("not json").isEmpty())
    }
}
