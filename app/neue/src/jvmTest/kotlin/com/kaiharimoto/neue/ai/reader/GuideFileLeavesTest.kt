package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.swarm.ProgressChapter
import com.kaiharimoto.mastertool.core.ai.swarm.RegionalView
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.present.ProfileService
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking

/** What a guide's file leaves behind: a campaign's own chapters (B165), and never in silence the pictures it has none of (B168). */
class GuideFileLeavesTest {
    private val id = "test-file-leaves-" + UUID.randomUUID().toString().take(8)

    private fun chapter(id: String, vararg blocks: Block) =
        GuideBook.Chapter(id, "Chapter $id", sections = listOf(GuideBook.Section("$id/s", "First turn", blocks.toList())))

    private fun book(vararg chapters: GuideBook.Chapter) = GuideBook("A guide", updatedAt = 1_700_000_000_000L, chapters = chapters.toList())

    private fun with(run: suspend (NeueHolders) -> Unit) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            runBlocking { run(TestHolders.make(scope)) }
        } finally {
            scope.cancel()
        }
    }

    @Test fun aCampaignsOwnChaptersStayHomeInTheSlidesAndTheDeckProfileToo() = with { h ->
        val mine = chapter("ch", Block.Text("Begin with the first card.", id = "a"))
        val plain = book(mine)
        val whole = book(mine, chapter(ProgressChapter.ID, Block.Text("Zanzibar", id = "b")), chapter(RegionalView.ID, Block.Text("Zanzibar", id = "c")))
        assertContentEquals(AiDocs.slidesFile(h, id, plain, null), AiDocs.slidesFile(h, id, whole, null))
        h.ai.files.write(GuideBook.path(id), GuideBook.write(whole))
        try {
            assertEquals(listOf("ch"), assertNotNull(ProfileService(h).book(id)).chapters.map { it.id })
        } finally {
            h.ai.files.delete(GuideBook.path(id))
        }
    }

    @Test fun theCardsWithNoPictureAreCountedOnce() = with { h ->
        val cards = h.builder.index.cards.take(2).map { it.name }
        val named = book(chapter("ch", Block.Text("Begin with [[${cards[0]}]], then [[${cards[1]}]] and [[${cards[0]}]] again. [[Nobody's card]].", id = "a")))
        for (make in listOf<suspend (MutableSet<String>) -> Unit>(
            { AiDocs.bookFile(h, id, named, null, false, it) }, { AiDocs.slidesFile(h, id, named, null, it) }, { AiDocs.bookPage(h, id, named, null, false, it) },
        )) {
            val without = mutableSetOf<String>()
            make(without)
            assertEquals(cards.toSet(), without)
        }
        val none = mutableSetOf<String>()
        AiDocs.bookFile(h, id, book(chapter("ch", Block.Text("No card at all.", id = "a"))), null, false, none)
        assertEquals(emptySet(), none)
    }

    @Test fun whatIsSaidOfAFileSaysWhatItLacks() {
        assertEquals("Saved a.pdf", AiDocs.lacking("Saved a.pdf", 0, shared = false))
        assertEquals("Saved a.pdf · 3 without a picture", AiDocs.lacking("Saved a.pdf", 3, shared = false))
        // Not kept after all, or not to be kept: the same as before.
        assertEquals(null, AiDocs.lacking(null, 3, shared = false))
        assertEquals("a.pdf could not be saved there", AiDocs.lacking("a.pdf could not be saved there", 3, shared = false))
        // Handed to another app, which says nothing itself.
        assertEquals("The guide is ready · 3 without a picture", AiDocs.lacking(null, 3, shared = true))
        assertEquals(null, AiDocs.lacking(null, 0, shared = true))
    }
}
