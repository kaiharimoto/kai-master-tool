package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.crew.Unwatched
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryChange
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.memory.Persona
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.neue.ai.AiFiles
import com.kaiharimoto.neue.ai.UnreadableFile
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.brainRead
import com.kaiharimoto.neue.ai.dropReviewsOf
import com.kaiharimoto.neue.ai.carryLearning
import com.kaiharimoto.neue.ai.crew.CrewReviews
import com.kaiharimoto.neue.ai.foldIntoWeb
import com.kaiharimoto.neue.ai.keepReview
import com.kaiharimoto.neue.ai.offerCourseReview
import com.kaiharimoto.neue.ai.orSaid
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.reviewSnapshot
import com.kaiharimoto.neue.ai.saveByHand
import com.kaiharimoto.neue.ai.settleTuning
import com.kaiharimoto.neue.ai.undoEntry
import com.kaiharimoto.neue.ai.undoReview
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.shootout.bench.WriteUpEntry
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import java.io.File
import java.io.IOException
import java.nio.file.Files
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/**
 * B523: a file of Ai's that is there and cannot be read (another program holds it, the disk refuses) is never taken for one
 * that is not there: nothing is written over it, no undo deletes it, and the person is told.
 */
class UnreadFileTest {
    private val deck = "d-unread"
    private val guide = AiMemory.path(MemoryKind.GUIDE, deck)
    private val own = "# Guide\n\n- The person's line\n"

    private fun holders() = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))

    /** Every read of [path] fails while [does] runs, as one does while another program holds the file. */
    private fun <T> AiFiles.holding(path: String, does: () -> T): T {
        val held = file(path)
        words = { f: File -> if (f == held) throw IOException("held") else f.readText() }
        try {
            return does()
        } finally {
            words = { it.readText() }
        }
    }

    @Test
    fun aFailedReadIsNotAnAbsentFile() {
        val files = AiFiles(Files.createTempDirectory("ai").toFile())
        assertNull(files.readToChange(guide), "not there")
        files.write(guide, own)
        files.holding(guide) {
            assertNull(files.read(guide))
            assertTrue(files.unreadable(guide))
            assertFailsWith<UnreadableFile> { files.readToChange(guide) }
            assertFailsWith<UnreadableFile> { files.write(guide, "- new\n") }
            assertFailsWith<UnreadableFile> { files.putBack(guide, null) }
            assertFailsWith<UnreadableFile> { files.putBack(guide, "- new\n") }
        }
        // Readable again, but what is held was made of nothing: still refused, until it is read.
        assertFailsWith<UnreadableFile> { files.write(guide, "- new\n") }
        assertEquals(own, files.read(guide))
        files.write(guide, "- new\n")
        assertEquals("- new\n", files.readToChange(guide))
        // Deleted while unread: there is nothing to lose.
        files.holding(guide) { files.read(guide) }
        files.delete(guide)
        files.write(guide, own)
        assertEquals(own, files.read(guide))
        // What is new and whole is written whatever is there.
        files.holding(guide) { files.read(guide) }
        files.write(guide, "- whole\n", whole = true)
        assertEquals("- whole\n", files.read(guide))
    }

    @Test
    fun aMemoryOfAFileThatCannotBeReadIsNotSavedOverIt() {
        val files = holders().ai.files
        files.write(guide, own)
        files.holding(guide) {
            val doc = files.memory(MemoryKind.GUIDE, deck, "Deck")
            assertFailsWith<UnreadableFile> { files.save(MemoryKind.GUIDE, deck, doc.copy(entries = listOf("Ai's"))) }
        }
        files.write("SOUL.md", "# Mine\n")
        files.holding("SOUL.md") { files.soul("Ai") }
        assertEquals("# Mine\n", files.read("SOUL.md"))
    }

    @Test
    fun undoLeavesAGuideItCannotReadAndTheReviewWaits() {
        val h = holders()
        val files = h.ai.files
        val text = "# Guide\n\n- The person's line\n- Ai's line\n"
        files.write(guide, text)
        val change = MemoryChange(guide, added = listOf("Ai's line"), removed = emptyList())
        assertTrue(h.ai.offerCourseReview(mapOf(guide to own), listOf(change)))
        files.holding(guide) {
            h.ai.undoEntry(guide, "Ai's line", added = true)
            h.ai.undoReview()
        }
        assertEquals(text, files.read(guide))
        assertEquals(listOf(change), h.ai.review)
        assertTrue(h.neue.note?.message.orEmpty().contains("could not be read"), "${h.neue.note?.message}")
        h.ai.undoReview()
        assertNull(h.ai.review)
        assertFalse("Ai's line" in files.read(guide).orEmpty())
        assertTrue("The person's line" in files.read(guide).orEmpty())
    }

    /** B732: a lesson that ended took the place of a study's review, whose Undo was then nowhere. */
    @Test
    fun aLessonsReviewLeavesTheOneItCameOver() {
        val h = holders()
        val files = h.ai.files
        files.write(guide, "$own- The study's line\n")
        val study = MemoryChange(guide, added = listOf("The study's line"), removed = emptyList())
        for (answer in listOf<(AiState) -> Unit>({ it.keepReview() }, { it.undoReview() }, { it.undoEntry("USER.md", "The lesson's line", added = true) })) {
            assertTrue(h.ai.offerCourseReview(mapOf(guide to own), listOf(study)))
            h.ai.tuneBefore = h.ai.reviewSnapshot()
            files.write("USER.md", "- The lesson's line\n")
            h.ai.settleTuning()
            assertEquals(listOf("USER.md"), h.ai.review.orEmpty().map { it.path }, "the newest first")
            assertFalse(h.ai.offerCourseReview(mapOf(guide to own), listOf(study)), "one at a time")
            answer(h.ai)
            assertEquals(listOf(study), h.ai.review, "the study's is before the person again")
            h.ai.undoReview()
            assertNull(h.ai.review)
            assertEquals(own.trim(), files.read(guide).orEmpty().trim())
            files.write(guide, "$own- The study's line\n")
            files.delete("USER.md")
        }
        // Its deck gone meanwhile: its Undo would write the guide again.
        assertTrue(h.ai.offerCourseReview(mapOf(guide to own), listOf(study)))
        h.ai.tuneBefore = h.ai.reviewSnapshot()
        files.write("USER.md", "- The lesson's line\n")
        h.ai.settleTuning()
        h.ai.dropReviewsOf(setOf(guide))
        assertEquals(listOf("USER.md"), h.ai.review.orEmpty().map { it.path })
        h.ai.keepReview()
        assertNull(h.ai.review)
    }

    @Test
    fun aReviewNeverListsAGuideThatCouldNotBeReadWhenItBegan() {
        val h = holders()
        val files = h.ai.files
        files.write(guide, own)
        h.ai.tuneBefore = files.holding(guide) { h.ai.reviewSnapshot() }
        h.ai.settleTuning()
        assertTrue(h.ai.review.orEmpty().none { it.path == guide }, "the person's own line is not Ai's to undo")
    }

    @Test
    fun anEditByHandIsNotSavedOverAFileThatCannotBeRead() {
        val h = holders()
        val files = h.ai.files
        files.write(guide, own)
        files.holding(guide) {
            assertNull(h.ai.orSaid { h.ai.saveByHand(guide, null, "- typed\n") })
        }
        assertEquals(own, files.read(guide))
        h.ai.saveByHand(guide, null, "- typed\n")
        assertTrue(files.read(guide).orEmpty().let { "typed" in it && "The person's line" in it })
    }

    /** Sync takes a file with nothing in it for one a power cut left, and would bring the old one back (B1265). */
    @Test
    fun aFileClearedByHandIsNotLeftWithNothingInIt() {
        val h = holders()
        val files = h.ai.files
        for ((path, held) in listOf(Persona.FILE to "calm\n", guide to "- One\n")) {
            files.write(path, held)
            h.ai.saveByHand(path, held, "")
            assertEquals("\n", files.read(path), path)
        }
    }

    @Test
    fun aDeckCopiedNeverLosesWhatTheCopyHad() {
        val h = holders()
        val files = h.ai.files
        val copy = AiMemory.path(MemoryKind.GUIDE, "d-copy")
        val web = AiMemory.path(MemoryKind.WEB, "w-1")
        files.write(guide, "- from\n")
        files.write(copy, own)
        files.write(AiMemory.path(MemoryKind.DECK, deck), "- a note\n")
        files.write(web, own)
        files.holding(copy) { h.ai.carryLearning(deck, "d-copy") }
        files.holding(web) { h.ai.foldIntoWeb(deck, "Deck", "w-1") }
        assertEquals(own, files.read(copy))
        assertEquals(own, files.read(web))
    }

    @Test
    fun aPlaybookThatCannotBeReadIsNoEmptyOneAndTheBrainIsReadWholeOrNotAtAll(): Unit = runBlocking {
        val h = holders()
        val files = h.ai.files
        val play = Play("principle-1", Play.Kind.PRINCIPLE, "Go second", sources = listOf(Source("chapter 1")), updatedAt = 1)
        files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, listOf(play), 1)))
        files.write(guide, own)
        files.holding(PlaybookPaths.of(deck)) { assertNull(h.ai.playbookStored(deck)) }
        for (path in listOf(guide, PlaybookPaths.of(deck))) {
            files.holding(path) { runBlocking { assertNull(h.ai.brainRead(deck), path) } }
        }
        assertEquals(1, h.ai.brainRead(deck)!!.book.entries.size)
    }

    @Test
    fun aCrewsRecordOfWhatItReadOutsideIsNeverForgotten() {
        val h = holders()
        val reviews = h.ai.crews.reviews
        val c = "c-unread"
        reviews.taint(c, "root", listOf("web_fetch"))
        val path = "crews/$c/outside.json"
        assertTrue(h.ai.files.file(path).isFile)
        val before = h.ai.files.read(path)
        h.ai.files.holding(path) {
            assertTrue(reviews.outsideOf(c, "root").isNotEmpty(), "not to be read is tainted, never clean")
            reviews.taint(c, "scout", listOf("web_search"))
        }
        assertEquals(before, h.ai.files.read(path))
    }

    @Test
    fun whatIsToldWhileACrewsRecordDoesNotReadWaitsForIt() {
        val h = holders()
        val reviews = h.ai.crews.reviews
        val c = "c-meanwhile"
        reviews.begunHere(c)
        val told = ArrayList<String>()
        reviews.onTaint = { _, sources -> told += sources }
        h.ai.files.holding("crews/$c/outside.json") {
            reviews.taint(c, "scout", listOf("web_search"))
            reviews.arrived(c)
            assertTrue("web_search" in reviews.outsideOf(c, "scout"))
            assertEquals(setOf(Unwatched.ARRIVED), reviews.unknownOf(c) - Unwatched.NOT_BEGUN_HERE)
        }
        assertEquals(listOf("web_search"), told)
        assertEquals(listOf("web_search"), reviews.outsideOf(c, "scout"))
        // Written down by that look: another run of the app knows it.
        val later = CrewReviews(h.ai)
        assertEquals(listOf("web_search"), later.outsideOf(c, "scout"))
        assertEquals(setOf(Unwatched.ARRIVED), later.unknownOf(c))
    }

    @Test
    fun whatACrewsRecordRefusesToTakeIsStillKnown() {
        val h = holders()
        val reviews = h.ai.crews.reviews
        val folder = h.ai.files.file("crews/c-refused")
        folder.parentFile.mkdirs()
        folder.writeText("in the way")
        assertTrue(runCatching { reviews.taint("c-refused", "scout", listOf("web_search")) }.isFailure, "whatever read it goes no further")
        assertEquals(listOf("web_search"), reviews.outsideOf("c-refused", "scout"))
        assertTrue(folder.delete())
        assertEquals(listOf("web_search"), reviews.outsideOf("c-refused", "scout"))
        assertEquals(listOf("web_search"), CrewReviews(h.ai).outsideOf("c-refused", "scout"))
    }

    @Test
    fun theResultsAreNotWrittenIntoAGuideOrProofsThatCannotBeRead(): Unit = runBlocking {
        val h = holders()
        val files = h.ai.files
        while (h.builder.index.cards.isEmpty()) delay(20)
        val pool = h.builder.index.cards.filter { !it.isExtraDeck }.map { it.id }.take(2)
        val cards = Deck(main = pool.flatMap { id -> List(20) { id } })
        h.deps.deckRepository.save(deck, "Deck", cards)
        val s = h.shootout
        withContext(Dispatchers.Main) { s.prepare(deck, null) }
        until { s.bench != null }
        val ledger = Ledger.path(deck)
        val line = WriteUpEntry("Going first wins 60%.", Proof("shootout", "{}"))
        val write = suspend { withContext(Dispatchers.Main) { s.deckReading.keepWriteUp(listOf(line)) } }
        files.write(guide, own)
        files.write(ledger, "[]")
        // Proofs that were read and say nothing this version knows are as little an empty list (B660).
        val torn = """[{"entry":"It opens 40% of"""
        files.write(ledger, torn, whole = true)
        h.neue.note = null
        write()
        until { h.neue.note != null }
        assertTrue(h.neue.note!!.message.contains("cannot read what it says"), h.neue.note!!.message)
        assertEquals(torn, files.read(ledger))
        assertEquals(own, files.read(guide))
        files.write(ledger, "[]", whole = true)
        for (path in listOf(guide, ledger)) {
            h.neue.note = null
            val held = files.file(path)
            files.words = { f -> if (f == held) throw IOException("held") else f.readText() }
            write()
            until { h.neue.note != null }
            files.words = { it.readText() }
            assertTrue(h.neue.note!!.message.contains("nothing was written"), h.neue.note!!.message)
            assertEquals(own, files.read(guide), path)
            assertEquals("[]", files.read(ledger), path)
        }
        h.neue.note = null
        write()
        until { h.neue.note != null }
        assertTrue(files.read(guide).orEmpty().let { "The person's line" in it && "wins 60%" in it })
        // Undo while the guide is held changes nothing, and says so; after, it is as it was.
        val undo = h.neue.note!!.onAction
        val written = files.read(guide)
        h.neue.note = null
        val held = files.file(guide)
        files.words = { f -> if (f == held) throw IOException("held") else f.readText() }
        undo()
        until { h.neue.note != null }
        files.words = { it.readText() }
        assertEquals(written, files.read(guide))
        h.neue.note = null
        undo()
        until { h.neue.note != null }
        assertEquals(own, files.read(guide))
    }

    private suspend fun until(done: () -> Boolean) = withTimeout(20_000) { while (!done()) delay(20) }
}
