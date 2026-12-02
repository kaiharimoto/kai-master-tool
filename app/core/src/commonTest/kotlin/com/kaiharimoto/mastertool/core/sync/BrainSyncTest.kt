package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.brain.sleep.Archived
import com.kaiharimoto.mastertool.core.ai.brain.sleep.BrainMarks
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Sleep's marks and archive between devices (2026-12, `W.md` §12.9): merged by their own rules, records left at home. */
class BrainSyncTest {
    private fun marks(m: BrainMarks) = SleepCodec.write(m).encodeToByteArray()

    @Test
    fun onlyTheMarksAndTheArchiveTravel() {
        assertTrue(InboundPath.brainSynced("brain/deck1/items.json"))
        assertTrue(InboundPath.brainSynced("brain/deck1/archive.json"))
        assertFalse(InboundPath.brainSynced("brain/deck1/sleep/3.json"), "a sleep's record is this device's")
        assertFalse(InboundPath.brainSynced("brain/deck1/checks.json"))
        assertFalse(InboundPath.aiPrivate("brain/deck1/items.json"))
        assertTrue(InboundPath.aiPrivate("brain/deck1/sleep/3.json"))
        assertTrue(InboundPath.aiPrivate("brain/deck1/admitted.json"), "an admission never travels")
        assertEquals("ai/brain/deck1/items.json", InboundPath.safe("ai/brain/deck1/items.json"))
        assertNull(InboundPath.safe("ai/brain/deck1/sleep/3.json"))
        assertEquals(ConflictRule.BRAIN_MARKS, Sync.rule("ai/brain/deck1/items.json"))
        assertEquals(ConflictRule.BRAIN_ARCHIVE, Sync.rule("ai/brain/deck1/archive.json"))
    }

    @Test
    fun aPinOnEitherDeviceIsKeptAndColdMarksMergeAsSets() {
        val base = BrainMarks(cold = setOf("p:a", "p:b"), pinned = setOf("p:x"))
        // This device: cooled c, took b's cold away. That device: pinned a, cooled d.
        val mine = BrainMarks(cold = setOf("p:a", "p:c"), pinned = setOf("p:x"), guideForwards = mapOf("g:1" to "g:2"))
        val theirs = BrainMarks(cold = setOf("p:a", "p:b", "p:d"), pinned = setOf("p:x", "p:a"), guideForwards = mapOf("g:3" to "g:4"))
        val merged = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(mine), marks(theirs))!!.decodeToString())!!
        assertEquals(setOf("p:x", "p:a"), merged.pinned)
        assertEquals(setOf("p:c", "p:d"), merged.cold, "b uncooled here, c and d cooled, a pinned there and so never cold")
        assertEquals(mapOf("g:1" to "g:2", "g:3" to "g:4"), merged.guideForwards)
        // Both orders agree, and a side that is not marks is no merge.
        val other = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(theirs), marks(mine))!!.decodeToString())!!
        assertEquals(merged, other)
        assertNull(SyncMerges.brainMarks(null, "not json".encodeToByteArray(), marks(mine)))
    }

    @Test
    fun theArchiveIsTheUnionOnceEach() {
        fun a(id: String, sleep: Int, at: Long) = Archived(Play(id, Play.Kind.PRINCIPLE, "t $id"), sleep, at = at)
        val mine = SleepCodec.writeArchive(listOf(a("p1", 1, 10), a("p2", 2, 20))).encodeToByteArray()
        val theirs = SleepCodec.writeArchive(listOf(a("p2", 2, 20), a("p3", 1, 15))).encodeToByteArray()
        val merged = SleepCodec.archive(SyncMerges.brainArchive(mine, theirs)!!.decodeToString())!!
        assertEquals(listOf("p1", "p3", "p2"), merged.map { it.play.id })
        assertNull(SyncMerges.brainArchive("[1".encodeToByteArray(), theirs))
    }
}
