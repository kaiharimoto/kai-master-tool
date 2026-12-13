package com.kaiharimoto.mastertool.core.ai.report

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookProse
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideLink
import com.kaiharimoto.mastertool.core.ai.report.book.GuideReadingHtml
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class GuideTextMediaTest {
    private val example = Block.Text(
        "Opening words.", id = "intro", links = listOf(GuideLink("<Site>", "https://example.org/@name?x=1&y=2")),
        imageAsset = "intro.jpg", imageAlt = "Photo of \"A\" & B",
    )

    private fun guide(block: Block.Text) = GuideBook("Sample", chapters = listOf(
        GuideBook.Chapter("one", "Introduction", part = "Part one", sections = listOf(
            GuideBook.Section("s", "Opening", listOf(block)),
        )),
    ))

    @Test fun portableFieldsSurviveIdsAndProsePassesWithoutChangingOlderBooks() {
        val plain = GuideBook.write(guide(Block.Text("Plain")))
        assertFalse("imageAsset" in plain || "links" in plain || "imageAlt" in plain)
        val book = guide(example)
        assertEquals(book, GuideBook.read(GuideBook.write(book))?.withIds())
        val before = book.chapters.single()
        val after = guide(example.copy(text = "New words.")).chapters.single()
        assertTrue(BookProse.check(before, after).isEmpty())
        assertEquals(after, BookProse.kept(before, after.copy(part = "")))
        for (block in listOf(example.copy(imageAsset = ""), example.copy(imageAlt = ""), example.copy(links = emptyList()))) {
            assertTrue(BookProse.check(before, guide(block).chapters.single()).isNotEmpty())
        }
    }

    @Test fun articleEmbedsOnlyTheNamedPhotoAndEscapesAllAuthorFields() {
        val body = GuideReadingHtml.render(guide(example), null, imageBytes = { name ->
            assertEquals("intro.jpg", name)
            byteArrayOf(1, 2, 3)
        })
        assertTrue("""alt="Photo of &quot;A&quot; &amp; B" src="data:image/jpeg;base64,AQID"""" in body)
        assertTrue("""href="https://example.org/@name?x=1&amp;y=2" target="_blank" rel="noopener noreferrer">&lt;Site&gt;""" in body)
        val noPack = GuideReadingHtml.render(guide(example), null)
        assertFalse("cg-photo" in noPack)
        assertTrue("Opening words." in noPack && "cg-links" in noPack)
    }

    @Test fun unsafeLinksAndImagePathsNeverReachTheReaderOrTheAssetLookup() {
        val bad = listOf(
            "javascript:alert(1)", "file:///path", "http://example.org", "//example.org",
            "https://user@example.org", "https://example.org\n/redirect", "https://x.org/\"test", "https://x.org\\bad",
        ).map { GuideLink("Test", it) } + GuideLink("", "https://example.org")
        for (path in listOf("../intro.jpg", "https://example.org/intro.jpg", "folder/a.png", "a\\b.webp", "test.svg", "data:image/png;base64,AQID")) {
            val body = GuideReadingHtml.render(guide(example.copy(imageAsset = path, links = bad)), null,
                imageBytes = { error("Unsafe asset passed to lookup") })
            assertFalse("cg-links" in body || "cg-photo" in body)
        }
    }
}
