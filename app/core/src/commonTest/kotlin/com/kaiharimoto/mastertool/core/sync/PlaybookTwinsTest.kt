package com.kaiharimoto.mastertool.core.sync

import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookEdits.Draft
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookIds
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import kotlin.random.Random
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

    /** One device took out its own entry, or merged it away, before it met the other's of the same id: the other's is not it. */
    @Test
    fun oneTakenOutBeforeItMetTheOtherTakesNothingWithIt() {
        val (a, c) = play("principle-2", "Lantern first", 5) to play("principle-2", "Compass first", 6)
        val had = book(3, old, a)
        val there = both(base, had, book(3, old, c))
        assertEquals("principle-2", there.named("Compass first").id)
        assertEquals(setOf("Old", "Compass first"), both(had, book(3, old), there).titles())
        // Sleep merged it into another here: neither the successor's words nor the other's are written over.
        both(had, book(3, old, forwards = mapOf("principle-2" to "principle-1")), there).let {
            assertEquals(setOf(old, c), it.entries.toSet())
            assertEquals("principle-1", it.forward(there.named("Lantern first").id))
        }
        // Where the other had changed it since it was told apart, it is as gone.
        val changed = there.copy(entries = there.entries.map { if (it.title == "Lantern first") it.copy(body = "new words", updatedAt = 9) else it })
        assertEquals(setOf("Old", "Compass first"), both(had, book(3, old), changed).titles())
        // An older build there dropped it when it took the other: the other stays all the same.
        assertEquals(setOf("Old", "Compass first"), both(had, book(3, old), book(3, old, c)).titles())
        // And the other taken out there: the one that moved is the one both had.
        both(had, book(3, old, a.copy(body = "new words", updatedAt = 9)), there.copy(entries = there.entries.filter { it.title != "Compass first" })).let {
            assertEquals(listOf("b", "new words"), it.entries.map { e -> e.body })
        }
    }

    /** Sleep merged away what no other device ever had: the forward is not of another's entry with that id. */
    @Test
    fun oneMergedAwayBeforeItEverSyncedForwardsNoOther() {
        val c = play("principle-2", "Compass first", 6)
        val slept = book(3, old.copy(body = "both"), forwards = mapOf("principle-2" to "principle-1"))
        both(base, slept, book(3, old, c)).let {
            assertEquals(setOf("Old" to "both", "Compass first" to "b"), it.entries.map { e -> e.title to e.body }.toSet())
            assertEquals("principle-1", it.forward("principle-2"))
            // The device that wrote the other knows it again.
            assertEquals(2, both(book(3, old, c), it, book(3, old, c)).entries.size)
        }
    }

    /** Edited before it was told apart and after: neither its words here nor those both had are what it is known by there. */
    @Test
    fun oneEditedBeforeAndAfterItWasToldApartIsKnownAgain() {
        val had = play("principle-2", "Lantern first", 5, source = "ch. 1")
        val c = play("principle-2", "Compass first", 9, source = "ch. 2")
        val there = both(base, book(3, old, had.copy(body = "before", updatedAt = 6)), book(3, old, c))
        val after = there.copy(entries = there.entries.map { if (it.title == "Lantern first") it.copy(body = "after", updatedAt = 10) else it })
        both(book(3, old, had), book(3, old, had.copy(body = "here", updatedAt = 8)), after).let {
            assertEquals(setOf("Old", "Lantern first", "Compass first"), it.titles())
            assertEquals("after", it.named("Lantern first").body)
        }
        // With no sign of it left there, two that share neither a title nor a source are two.
        assertEquals(setOf("Old", "Lantern first", "Compass first"), both(book(3, old, had), book(3, old, had.copy(body = "here", updatedAt = 8)), book(3, old, c)).titles())
    }

    @Test
    fun aSourceAddedOnOneSideOutlivesNewWordsOnTheOther() {
        val had = play("principle-2", "Lantern first", 5, source = "ch. 1")
        val refs = { b: Playbook -> b.named("Lantern first").sources.map { it.ref }.toSet() }
        val sourced = had.copy(sources = had.sources + Source("ch. 2"), updatedAt = 6)
        val worded = had.copy(body = "new words", updatedAt = 7)
        both(book(3, old, had), book(3, old, sourced), book(3, old, worded)).let {
            assertEquals("new words", it.named("Lantern first").body)
            assertEquals(setOf("ch. 1", "ch. 2"), refs(it))
        }
        // One taken away stays away.
        assertEquals(setOf("ch. 1"), refs(both(book(3, old, sourced), book(3, old, had.copy(updatedAt = 8)), book(3, old, sourced.copy(body = "new words", updatedAt = 7)))))
    }

    /**
     * Three devices on one store, their first entries of before numbered alike: whatever they add, edit and take away in
     * whatever order, nothing is lost that nobody took away, nothing taken away comes back but what another device had changed
     * since, and all of them agree.
     */
    @Test
    fun threeDevicesLoseNothingAndBringNothingBack() {
        for (seed in 1..1_500) assertEquals(emptyList<String>() to emptyList(), three(seed, sleeps = false), "seed $seed")
    }

    /**
     * And where they merge as Sleep does: an edit of one merged away lands on what it was merged into, as it is meant to. What is
     * left takes three devices that each merged another entry of one old id, and is one run in some thousands.
     */
    @Test
    fun threeDevicesThatSleepLoseNextToNothing() {
        val lost = (1..1_500).filter { three(it, sleeps = true).first.isNotEmpty() }
        assertTrue(lost.size <= 1, "$lost")
    }

    /** What one run of three devices lost, and what it brought back. */
    private fun three(seed: Int, sleeps: Boolean): Pair<List<String>, List<String>> {
        val r = Random(seed)
        val start = book(2, play("principle-1", "Old", 1, source = "ch. 0"))
        val books = MutableList(3) { start }
        val bases = MutableList<Playbook?>(3) { start }
        var cloud = start
        val met = MutableList(3) { false }
        val (made, taken) = mutableSetOf("Old") to mutableSetOf<String>()
        val changed = mutableSetOf<String>()
        val merged = mutableListOf<Pair<String, String>>()
        fun intoIt(title: String, seen: Set<String> = emptySet()): Set<String> =
            merged.filter { it.second == title && it.first !in seen }.flatMap { intoIt(it.first, seen + title) + it.first }.toSet()
        var clock = 2L
        fun syncs(d: Int) {
            cloud = merge(bases[d], books[d], cloud)
            books[d] = cloud
            bases[d] = cloud
            met[d] = true
        }
        repeat(18) {
            val d = r.nextInt(3)
            val own = books[d]
            clock++
            when (r.nextInt(if (own.entries.isEmpty()) 2 else if (sleeps) 6 else 5)) {
                0 -> syncs(d)
                1 -> {
                    val title = "Made ${made.size}"
                    made += title
                    val new = play("principle-${own.next}", title, clock, source = "ch. ${r.nextInt(3)}")
                    books[d] = own.copy(entries = own.entries + if (met[d]) new.copy(id = PlaybookIds.of(new, own.next)) else new, next = own.next + 1)
                }
                2, 3 -> own.entries.random(r).let { p ->
                    changed += p.title
                    books[d] = own.copy(entries = own.entries.map { if (it.id == p.id) it.copy(body = "words $clock", updatedAt = clock) else it })
                }
                4 -> own.entries.random(r).let { p ->
                    taken += p.title
                    books[d] = own.copy(entries = own.entries.filter { it.id != p.id })
                }
                else -> own.entries.shuffled(r).take(2).takeIf { it.size == 2 }?.let { (p, into) ->
                    taken += p.title
                    merged += p.title to into.title
                    books[d] = own.copy(entries = own.entries.filter { it.id != p.id }, forwards = own.forwards + (p.id to into.id))
                }
            }
        }
        repeat(2) { (0..2).forEach(::syncs) }
        for (b in books) {
            assertEquals(books[0].entries.toSet(), b.entries.toSet(), "seed $seed")
            assertEquals(b.entries.size, b.entries.map { it.id }.toSet().size, "seed $seed")
        }
        val there = books[0].entries.map { it.title }
        val lost = (made - taken).filter { it !in there && intoIt(it).none { from -> from in changed } }
        return lost to there.filter { it in taken && it !in changed }
    }
}
