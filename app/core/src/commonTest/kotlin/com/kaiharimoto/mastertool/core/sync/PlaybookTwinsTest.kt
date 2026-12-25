package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits.Draft
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** What two devices each learn of one deck before they sync is all kept (B400). */
class PlaybookTwinsTest {
    private fun play(id: String, title: String, at: Long, body: String = "b", source: String = "") =
        Play(id, Play.Kind.PRINCIPLE, title, body = body, updatedAt = at, sources = if (source.isEmpty()) emptyList() else listOf(Source(source)))
    private fun book(next: Int, vararg p: Play, forwards: Map<String, String> = emptyMap()) = Playbook("deck", p.toList(), next, forwards)
    private fun merge(base: Playbook?, mine: Playbook, theirs: Playbook): Playbook {
        fun bytes(b: Playbook) = PlaybookCodec.write(b).encodeToByteArray()
        return PlaybookCodec.read(assertNotNull(SyncMerges.playbook(base?.let(::bytes), bytes(mine), bytes(theirs))).decodeToString(), "deck")!!
    }

    /** Merged on either device, it is the same: whose entries stand first is each device's own. */
    private fun both(base: Playbook?, a: Playbook, b: Playbook): Playbook {
        val (one, other) = merge(base, a, b) to merge(base, b, a)
        assertEquals(one.entries.toSet(), other.entries.toSet())
        assertEquals(one.entries.size, one.entries.map { it.id }.toSet().size, "an id each")
        return one
    }
    private fun Playbook.titles() = entries.map { it.title }.toSet()
    private fun Playbook.named(title: String) = entries.single { it.title == title }

    private val old = play("principle-1", "Old", 1)
    private val base = book(2, old)

    @Test
    fun aNewEntryHasAnIdNoOtherDeviceGives() {
        fun learned(title: String, body: String = "b") =
            PlaybookEdits.add(base, listOf(Draft(Play.Kind.PRINCIPLE, title, body, sources = listOf(Source("a made-up chapter")))), 5).book
        val (desk, phone) = learned("Lantern first") to learned("Compass first")
        assertNotEquals(desk.entries.last().id, phone.entries.last().id)
        assertTrue(Regex("principle-[0-9a-z]{5}-2").matches(desk.entries.last().id), desk.entries.last().id)
        assertEquals(setOf("Old", "Lantern first", "Compass first"), both(base, desk, phone).titles())
        assertEquals("principle-1", both(base, desk, phone).named("Old").id, "what was there keeps its id")
        // The same words learned on both are one entry.
        assertEquals(2, both(base, desk, learned("Lantern first")).size)
    }

    @Test
    fun twoEntriesOfOlderBuildsUnderOneIdBothStay() {
        val (a, b) = play("principle-2", "Lantern first", 6) to play("principle-2", "Compass first", 5)
        for (from in listOf(base, null)) both(from, book(3, old, a), book(3, old, b)).let {
            assertEquals(setOf("Old", "Lantern first", "Compass first"), it.titles())
            assertEquals("principle-2", it.named("Lantern first").id, "the newer keeps the id")
            assertEquals(3, it.next)
        }
        // With one title, and other words: both, where it is known that neither came from the other.
        val c = play("principle-2", "Lantern first", 7, body = "other words")
        assertEquals(3, both(base, book(3, old, a), book(3, old, c)).size)
    }

    @Test
    fun anEntryBothHadIsOneEntryStill() {
        val had = play("principle-2", "Lantern first", 5, source = "ch. 1")
        val edited = had.copy(title = "Lantern always first", body = "new words", updatedAt = 9)
        assertEquals(edited, both(book(3, old, had), book(3, old, had), book(3, old, edited)).entries.last())
        // Nothing known of before: one title and one source are one entry, its newer words standing.
        val again = had.copy(body = "new words", updatedAt = 9, sources = had.sources + Source("ch. 2"))
        assertEquals(again, both(null, book(3, old, had), book(3, old, again)).entries.last())
        // An entry put back as it was is a change, though its stamp is the older.
        val both = book(3, old, edited)
        assertEquals("b", both(both, book(3, old, had), book(4, old, edited, play("principle-3", "New", 10))).named("Lantern first").body)
    }

    @Test
    fun everyLaterMergeKnowsTheOneThatMoved() {
        val (a, b) = play("principle-2", "Lantern first", 6) to play("principle-2", "Compass first", 5)
        val merged = both(base, book(3, old, a), book(3, old, b))
        val titles = setOf("Old", "Lantern first", "Compass first")
        // The device that wrote the one that moved, before it has heard: as it was, and with more words since, beside its first.
        assertEquals(titles, both(base, merged, book(3, old, b)).titles())
        assertEquals(3, both(base, merged, book(3, old, b)).size)
        val more = b.copy(body = "more words", updatedAt = 8)
        assertEquals(setOf("b", "more words"), both(base, merged, book(3, old, more)).entries.filter { it.title == "Compass first" }.map { it.body }.toSet())
        // A third device that had it under the old id from before.
        for (theirs in listOf(b, more)) both(book(3, old, b), merged, book(4, old, theirs, play("principle-3", "New", 9))).let {
            assertEquals(titles + "New", it.titles())
            assertEquals(4, it.size)
            assertEquals(theirs.body, it.named("Compass first").body)
        }
        // An older build that took the other for it again, beside the one that moved.
        val taken = book(4, old, b, merged.named("Compass first"), play("principle-3", "New", 9))
        both(merged, merged, taken).let {
            assertEquals(titles + "New", it.titles())
            assertEquals(4, it.size)
        }
        // And a third entry of that id.
        both(base, merged, book(3, old, play("principle-2", "Needle first", 7))).let {
            assertEquals(titles + "Needle first", it.titles())
            assertEquals(4, it.size)
        }
    }

    @Test
    fun whatWasMergedIntoTheOneThatMovedFollowsIt() {
        val (a, b) = play("principle-2", "Lantern first", 6) to play("principle-2", "Compass first", 5)
        val m = both(base, book(4, old, a), book(4, old, b, forwards = mapOf("principle-3" to "principle-2")))
        assertEquals(m.named("Compass first").id, m.forward("principle-3"))
    }

    @Test
    fun oneThatEitherSideRemovedStaysGone() {
        val (a, b) = play("principle-2", "Lantern first", 6) to play("principle-2", "Compass first", 5)
        val merged = both(base, book(3, old, a), book(3, old, b))
        val without = merged.copy(entries = merged.entries.filter { it.title != "Compass first" })
        assertEquals(setOf("Old", "Lantern first"), both(merged, merged, without).titles())
    }
}
