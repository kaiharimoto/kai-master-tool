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
        val merged = SleepCodec.archive(SyncMerges.brainArchive(null, mine, theirs)!!.decodeToString())!!
        assertEquals(listOf("p1", "p3", "p2"), merged.map { it.play.id })
        assertNull(SyncMerges.brainArchive(null, "[1".encodeToByteArray(), theirs))
    }

    /** The review of slice 9: an unpin on one device, the other untouched, stays unpinned after the sync. */
    @Test
    fun anUnpinOnOneSideStaysWhenTheOtherLeftItAlone() {
        val base = BrainMarks(pinned = setOf("p:x", "p:y"))
        val mine = BrainMarks(pinned = setOf("p:y"))
        val theirs = base
        val merged = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(mine), marks(theirs))!!.decodeToString())!!
        assertEquals(setOf("p:y"), merged.pinned)
        val back = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(theirs), marks(mine))!!.decodeToString())!!
        assertEquals(setOf("p:y"), back.pinned, "the same from the other device")
    }

    /** A pin added on one side while the other unpins something else: both changes kept. With no base, the union. */
    @Test
    fun aPinAddedHereAndAnUnpinThereBothStay() {
        val base = BrainMarks(pinned = setOf("p:x"))
        val mine = BrainMarks(pinned = setOf("p:x", "p:n"))
        val theirs = BrainMarks(pinned = emptySet())
        val merged = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(mine), marks(theirs))!!.decodeToString())!!
        assertEquals(setOf("p:n"), merged.pinned)
        val first = SleepCodec.marks(SyncMerges.brainMarks(null, marks(mine), marks(theirs))!!.decodeToString())!!
        assertEquals(setOf("p:x", "p:n"), first.pinned)
    }

    /** An undo takes an entry out of the archive: on the other device, untouched, it stays out; one archived there stays. */
    @Test
    fun anUndoneArchiveEntryStaysOut() {
        fun a(id: String, sleep: Int, at: Long) = Archived(Play(id, Play.Kind.PRINCIPLE, "t $id"), sleep, at = at)
        fun w(l: List<Archived>) = SleepCodec.writeArchive(l).encodeToByteArray()
        val base = listOf(a("p1", 1, 10), a("p2", 1, 10))
        val mine = listOf(a("p2", 1, 10))
        val theirs = base + a("p3", 2, 30)
        val merged = SleepCodec.archive(SyncMerges.brainArchive(w(base), w(mine), w(theirs))!!.decodeToString())!!
        assertEquals(listOf("p2", "p3"), merged.map { it.play.id })
        val back = SleepCodec.archive(SyncMerges.brainArchive(w(base), w(theirs), w(mine))!!.decodeToString())!!
        assertEquals(listOf("p2", "p3"), back.map { it.play.id }, "both devices agree")
    }

    /**
     * The review of the brain's finish: an undo removes a guide forward; on the other device, untouched but for an unrelated pin,
     * the forward stays gone. A forward both changed goes to the greater text, the same on both devices.
     */
    @Test
    fun anUndoneForwardStaysGone() {
        val base = BrainMarks(guideForwards = mapOf("g:1" to "g:2", "g:5" to "g:6"))
        val undone = BrainMarks(guideForwards = mapOf("g:5" to "g:6"))
        val pinnedThere = base.copy(pinned = setOf("p:x"))
        val merged = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(undone), marks(pinnedThere))!!.decodeToString())!!
        assertEquals(mapOf("g:5" to "g:6"), merged.guideForwards)
        assertEquals(setOf("p:x"), merged.pinned)
        val back = SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(pinnedThere), marks(undone))!!.decodeToString())!!
        assertEquals(merged, back, "both devices agree")
        // Both changed one key: the greater text, either way round; with no base, the union.
        val a = BrainMarks(guideForwards = mapOf("g:1" to "g:3"))
        val c = BrainMarks(guideForwards = mapOf("g:1" to "g:4"))
        assertEquals("g:4", SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(a), marks(c))!!.decodeToString())!!.guideForwards["g:1"])
        assertEquals("g:4", SleepCodec.marks(SyncMerges.brainMarks(marks(base), marks(c), marks(a))!!.decodeToString())!!.guideForwards["g:1"])
        assertEquals(setOf("g:1", "g:5"), SleepCodec.marks(SyncMerges.brainMarks(null, marks(undone), marks(a))!!.decodeToString())!!.guideForwards.keys)
    }
}
