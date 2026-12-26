package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.brain.BrainItems
import com.kaiharimoto.mastertool.core.ai.memory.MemoryDoc
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.neue.ai.oneJob
import com.kaiharimoto.neue.ai.sleepDecide
import com.kaiharimoto.neue.ai.sleepLight
import com.kaiharimoto.neue.ai.sleeps
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** W.3a through the app: a light sleep kept as its record, a change kept writes the brain whole, and undo takes it back. */
class SleepHolderTest {
    @Test
    fun aLightSleepIsKeptAsItsRecordAndEachChangeIsThePersons(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = h.ai
        val deck = "sleep-deck"
        val a = Play("principle-1", Play.Kind.PRINCIPLE, "Go second into floodgates", sources = listOf(Source("chapter 1")), updatedAt = 1)
        val b = a.copy(id = "principle-2", sources = listOf(Source("replay 2")))
        ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(a, b), 3)))
        val r = ai.sleepLight(deck).getOrThrow()
        assertEquals(1, r.n)
        val merge = r.ops.single { it.kind == SleepOp.MERGE }
        assertEquals(SleepOp.PROPOSED, merge.status)
        // Nothing changed until the person keeps it.
        assertEquals(2, PlaybookCodec.read(ai.files.read(PlaybookPaths.of(deck)), deck)!!.entries.size)
        assertEquals(listOf(1), ai.sleeps(deck).map { it.n })

        val kept = ai.sleepDecide(deck, 1, merge.n, keep = true).getOrThrow()
        assertEquals(SleepOp.KEPT, kept.ops.single { it.n == merge.n }.status)
        val book = PlaybookCodec.read(ai.files.read(PlaybookPaths.of(deck)), deck)!!
        assertEquals(listOf("principle-1"), book.entries.map { it.id })
        assertEquals("principle-1", book.forward("principle-2"))
        assertTrue(ai.files.read(PlaybookPaths.of(deck).removeSuffix(".json") + ".md").orEmpty().contains("Go second into floodgates"))
        assertEquals(listOf("principle-2"), SleepCodec.archive(ai.files.read(SleepPaths.archive(deck)))!!.map { it.play.id })

        ai.sleepDecide(deck, 1, merge.n, keep = false).getOrThrow()
        val back = PlaybookCodec.read(ai.files.read(PlaybookPaths.of(deck)), deck)!!
        assertEquals(listOf(a, b), back.entries)
        assertTrue(back.forwards.isEmpty())
        assertEquals(emptyList(), SleepCodec.archive(ai.files.read(SleepPaths.archive(deck))))

        // A second sleep: the first's changes are folded in, and can no longer be kept or undone.
        ai.sleepLight(deck).getOrThrow()
        assertTrue(ai.sleepDecide(deck, 1, merge.n, keep = true).isFailure)
        ai.files.deleteLearning(deck)
        assertTrue(!ai.files.file(SleepPaths.dir(deck)).exists(), "Sleep's folder goes with the deck")
    }

    /** B1141: a later version's record, with a word this one does not know, is a sleep all the same: the next is not written over it. */
    @Test
    fun aSleepThatCannotBeReadKeepsItsNumberAndItsFile(): Unit = runBlocking {
        val ai = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).ai
        val deck = "later-sleep-deck"
        val a = Play("principle-1", Play.Kind.PRINCIPLE, "Go second into floodgates", sources = listOf(Source("chapter 1")), updatedAt = 1)
        ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(a, a.copy(id = "principle-2", sources = listOf(Source("replay 2")))), 3)))
        val merge = ai.sleepLight(deck).getOrThrow().ops.single { it.kind == SleepOp.MERGE }
        val later = ai.files.read(SleepPaths.record(deck, 1))!!.replace("PRINCIPLE", "A_LATER_BUILDS_WORD")
        assertEquals(null, SleepCodec.record(later))
        ai.files.write(SleepPaths.record(deck, 2), later)

        // It is the latest sleep, though nobody here can read it: what the one before proposed is folded in.
        assertTrue(ai.sleepDecide(deck, 1, merge.n, keep = true).isFailure)
        assertEquals(3, ai.sleepLight(deck).getOrThrow().n)
        assertEquals(later, ai.files.read(SleepPaths.record(deck, 2)), "and nothing is written over it")
        ai.files.deleteLearning(deck)
    }

    /** W.3e: one learning job a deck — a second sleep on the same deck is refused while one works; another deck is free. */
    @Test
    fun oneSleepADeckAtATime(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = h.ai
        ai.files.write(PlaybookPaths.of("a"), PlaybookCodec.write(Playbook("a", emptyList(), 1)))
        ai.files.write(PlaybookPaths.of("b"), PlaybookCodec.write(Playbook("b", emptyList(), 1)))
        val gate = kotlinx.coroutines.CompletableDeferred<Unit>()
        val first = async(Dispatchers.Default) { ai.oneJob("a", awake = false) { gate.await() } }
        kotlinx.coroutines.delay(200)
        assertEquals("A sleep is already working on this deck.", ai.sleepLight("a").exceptionOrNull()?.message)
        assertTrue(ai.sleepLight("b").isSuccess, "another deck is free")
        gate.complete(Unit)
        first.await()
        assertTrue(ai.sleepLight("a").isSuccess, "free again once it ends")
    }

    /**
     * The review of 7e31419e: keeping a distil writes the guide with its forwards, so a later Keep and a later sleep are not
     * refused for "a guide entry left", and Undo puts the guide back.
     */
    @Test
    fun keepingADistilWritesTheGuideAndUndoPutsItBack(): Unit = runBlocking {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val ai = h.ai
        val deck = "distil-deck"
        ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, emptyList(), 1)))
        val old = listOf("Game plan: open with the engine first.", "Game plan: lead with the engine.", "Game plan: start with the engine when you can.")
        val guide = AiMemory.path(MemoryKind.GUIDE, deck)
        ai.files.write(guide, MemoryDoc(listOf("# Guide"), old).render())
        val made = "Game plan: open with the engine."
        val r = ai.sleepLight(deck).getOrThrow()
        val distil = SleepOp(
            (r.ops.maxOfOrNull { it.n } ?: 0) + 1, SleepOp.DISTIL, emptyList(), why = "one thing said three ways",
            guideBefore = old, guideAfter = listOf(made), guideForwards = old.associate { BrainItems.guideId(it) to BrainItems.guideId(made) }, by = SleepOp.AI,
        )
        ai.files.write(SleepPaths.record(deck, r.n), SleepCodec.write(r.copy(ops = r.ops + distil)))
        val kept = ai.sleepDecide(deck, r.n, distil.n, keep = true).getOrThrow()
        assertEquals(SleepOp.KEPT, kept.ops.single { it.n == distil.n }.status, kept.ops.single { it.n == distil.n }.refused)
        assertEquals(listOf(made), AiMemory.parse(ai.files.read(guide)!!).entries, "the guide holds the distilled entry")
        // Undo puts the three back.
        ai.sleepDecide(deck, r.n, distil.n, keep = false).getOrThrow()
        assertEquals(old.toSet(), AiMemory.parse(ai.files.read(guide)!!).entries.toSet())
        // Kept again, then a later sleep is not refused.
        ai.sleepDecide(deck, r.n, distil.n, keep = true).getOrThrow()
        assertTrue(ai.sleepLight(deck).isSuccess, "a later sleep is not refused")
    }

    /** B1141: the folder of a deck's sleeps does not list, though they stand in it: none is written over one. */
    @Test
    fun noSleepIsWrittenWhereOneStandsThatWasNotListed(): Unit = runBlocking {
        val ai = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default)).ai
        val deck = "unlisted-sleep-deck"
        val a = Play("principle-1", Play.Kind.PRINCIPLE, "Go second into floodgates", sources = listOf(Source("chapter 1")), updatedAt = 1)
        ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(a, a.copy(id = "principle-2", sources = listOf(Source("replay 2")))), 3)))
        ai.sleepLight(deck).getOrThrow()
        val record = ai.files.file(SleepPaths.record(deck, 1))
        val stood = record.readText()
        val folder = record.parentFile
        folder.setReadable(false)
        try {
            // Windows, and one who may read everything, list it all the same: nothing to try there.
            org.junit.Assume.assumeTrue(folder.list() == null)
            assertEquals("This deck's sleeps could not be read just now, so none was made. Try again.", ai.sleepLight(deck).exceptionOrNull()?.message)
        } finally {
            folder.setReadable(true)
        }
        assertEquals(stood, record.readText())
        assertEquals(listOf(1), ai.sleeps(deck).map { it.n })
    }
}
