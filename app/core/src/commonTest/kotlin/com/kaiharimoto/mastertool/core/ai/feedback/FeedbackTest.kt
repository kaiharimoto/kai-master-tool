package com.kaiharimoto.mastertool.core.ai.feedback

import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessage
import com.kaiharimoto.mastertool.core.ai.remote.RemoteMessages
import com.kaiharimoto.mastertool.core.ai.remote.Nonces
import com.kaiharimoto.mastertool.core.ai.remote.SignatureCheck
import com.kaiharimoto.mastertool.core.operator.DigestInput
import com.kaiharimoto.mastertool.core.operator.OperatorDigest
import com.kaiharimoto.mastertool.core.sync.ConflictRule
import com.kaiharimoto.mastertool.core.sync.Sync
import com.kaiharimoto.mastertool.core.sync.SyncMerges
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * AUTONOMY §3 and A14: the person's one-tap feedback — a line a tap, merged by id across devices, the newest tap on a target
 * the person's word, and the digest's sentence when they have been quiet. The phone's tap is signed over the change it showed.
 */
class FeedbackTest {
    private val day = 24 * 3_600_000L
    private fun tap(id: String, at: Long, target: String = Feedback.crew("c1", 1), kind: String = Feedback.GOOD, via: String = Feedback.DESK) =
        Tap(id, at, target, kind, via)

    @Test
    fun tapsAreKeptByIdAndTheNewestOnATargetIsThePersonsWord() {
        val mine = listOf(tap("a", 1), tap("b", 5, kind = Feedback.NOT_GOOD))
        val theirs = listOf(tap("a", 1), tap("c", 3, target = Feedback.swarm("camp", 4), via = "phone:Kai's phone"))
        val all = Feedback.merge(mine, theirs)
        assertEquals(listOf("a", "c", "b"), all.map { it.id }, "each once, oldest first")
        assertEquals(Feedback.NOT_GOOD, Feedback.latest(all)[Feedback.crew("c1", 1)]?.kind, "the person changed their mind")
        // Through sync's own rule.
        assertEquals(ConflictRule.FEEDBACK, Sync.rule("ai/" + Feedback.FILE))
        val merged = SyncMerges.feedback(Feedback.write(mine).encodeToByteArray(), Feedback.write(theirs).encodeToByteArray()).decodeToString()
        assertEquals(all, Feedback.read(merged))
    }

    @Test
    fun aLineNotKnownHereIsPassedBy() {
        val text = Feedback.line(tap("a", 1)) + "\n{broken\n" + Feedback.line(tap("b", 2, kind = "love")) + "\n" +
            Feedback.line(tap("c", 3, target = "deck:d1/1")) + "\n" + Feedback.line(tap("d", 4, target = "crew:c1/0")) + "\n"
        assertEquals(listOf("a"), Feedback.read(text).map { it.id })
    }

    @Test
    fun quietMeansHeldToFixesAndMeasurementAndTheDigestSaysSo() {
        val now = 30 * day
        assertTrue(Feedback.held(emptyList(), now), "never a tap: held")
        assertTrue("never tapped feedback" in Feedback.digest(emptyList(), now - day, now))
        val recent = listOf(tap("a", now - 2 * day), tap("b", now - 3 * 3_600_000L, kind = Feedback.NOT_NOW))
        assertFalse(Feedback.held(recent, now))
        val said = Feedback.digest(recent, now - day, now)
        assertEquals("Feedback: 1 tap (good 0, not good 0, not now 1). [ai/feedback.jsonl]", said)
        val old = listOf(tap("a", now - 9 * day))
        assertTrue("No word from kai for 9 days: hold the loop to fixes and measurement" in Feedback.digest(old, now - day, now))
        // In the digest itself.
        val digest = OperatorDigest.of(DigestInput(now - day, now, feedback = old)) { "t$it" }
        assertTrue("No word from kai for 9 days" in digest && "[ai/feedback.jsonl]" in digest, digest)
        assertFalse("Feedback:" in OperatorDigest.of(DigestInput(now - day, now)) { "t$it" }, "no file read, no line")
    }

    @Test
    fun thePhonesTapIsSignedOverTheChangeItShowed() {
        val m = RemoteMessage.Feedback("c1", "3", Feedback.GOOD, print = "pr3")
        assertEquals("feedback" to "c1/3/good/pr3", RemoteMessages.approves(m))
        assertNull(RemoteMessages.shape(m, emptySet()))
        assertNotNull(RemoteMessages.shape(m.copy(kind = "love"), emptySet()))
        assertNotNull(RemoteMessages.shape(m.copy(change = "x"), emptySet()))
        assertNotNull(RemoteMessages.shape(m.copy(print = ""), emptySet()), "an older phone's unsigned print is refused")
        assertNotNull(RemoteMessages.ambiguity(m.copy(conversation = "a/b")))
        assertTrue(RemoteMessages.words(m, asked = "guides/d1.md, +1 entries")!!.startsWith("Mark this change of Ai's good"))
        // Unsigned, the door refuses it.
        assertNotNull(RemoteMessages.refusal(m, "p1", ByteArray(0), emptySet(), Nonces(), 0, SignatureCheck { _, _, _ -> false }))
    }
}
