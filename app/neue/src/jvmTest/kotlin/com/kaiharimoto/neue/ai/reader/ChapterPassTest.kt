package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.BookReview
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.ai.AiFiles
import java.nio.file.Files
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertFalse
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

class ChapterPassTest {
    private val raw = """{
        "title":"Deck", "futureRoot":true, "writingStyle":"Stay on the player's side.",
        "chapters":[
            {"id":"one","title":"Why play?","summary":"Make a decision.", "deckPrint":"old",
             "sections":[{"id":"intro","title":"Opening","blocks":[
                {"type":"text","id":"p","text":"You open [[Ogre]] in 58.9% of hands.","future":"keep"},
                {"type":"callout","id":"note","kind":"note","text":"Another point."},
                {"type":"future","text":"Untouchable"}
             ]}]},
            {"id":"two","title":"Deep dive","sections":[{"title":"Unrelated","blocks":[
                {"type":"text","text":"Another chapter"}
            ]}]}
        ]
    }"""
    private val path = GuideBook.path("first")
    private val book = assertNotNull(GuideBook.read(raw)).withIds()
    private val pass = ChapterPass("first", book, book.chapters.first())

    private fun fixture(test: AiFiles.() -> Unit) {
        val folder = Files.createTempDirectory("writing-pass").toFile()
        try {
            val files = AiFiles(folder)
            files.write(path, raw)
            files.write(GuideBook.path("other"), raw)
            files.test()
        } finally {
            folder.deleteRecursively()
        }
    }

    @Test
    fun requestIncludesOnlyThisChapterAndStyleWithoutAnyTools() {
        val request = pass.request(pass.batches.single(), "Keep the example", "test")
        assertTrue(request.tools.isEmpty())
        assertFalse(request.serverWeb)
        assertTrue("Stay on the player's side" in request.system)
        val message = request.history.single().text
        assertTrue("Keep the example" in message && "[[Ogre]]" in message)
        assertFalse("Another chapter" in message || "Untouchable" in message)
        assertEquals(listOf("summary", "text", "text"), pass.lines.map { it.field.key })
    }

    @Test
    fun everyRequestReceivesTheEndOfALongStyleFromAnExistingGuide() {
        val style = "Keep related sentences together. ".repeat(600) + "Last private instruction."
        val saved = book.copy(writingStyle = style)
        val review = ChapterPass("first", saved, saved.chapters.first())
        for (batch in review.batches) {
            val request = review.request(batch, "", "test")
            assertTrue(style in request.system)
            assertFalse("Last private instruction." in request.history.single().text)
        }
    }

    @Test
    fun reviewDoesNotWriteAndAcceptanceIsSelectiveAtomicAndScoped() = fixture {
        val draft = readPassChanges(pass.lines,
            """{"1":"Decide early.","2":"My opponent opens [[Ogre]] in 58.9% of hands.","3":"Skip this suggestion."}""")
        assertEquals(raw, read(path))
        // A synced change elsewhere survives, even when the user selected a different deck meanwhile.
        val newer = raw.replace("Another chapter", "Other device")
        write(path, newer)
        pass.apply(this, draft.take(2))
        val updated = assertNotNull(read(path))
        assertEquals(listOf("one"), BookReview.changes(newer, updated).map { it.chapter })
        assertTrue("Decide early." in updated && "My opponent opens [[Ogre]]" in updated)
        assertTrue("Other device" in updated && "Another point." in updated)
        assertTrue("futureRoot" in updated && "keep" in updated && "Untouchable" in updated)
        assertFalse("Skip this suggestion." in updated)
        assertEquals(raw, read(GuideBook.path("other")))
        val now = assertNotNull(GuideBook.read(updated))
        assertEquals(book.writingStyle, now.writingStyle)
        assertEquals("old", now.chapters.first().deckPrint)
    }

    @Test
    fun passageEditsLeaveTheImageAndExternalLinksOutOfThePromptAndIntactOnDisk() = fixture {
        val source = raw.replace(""""future":"keep"""", """
            "future":"keep", "links":[{"label":"Visit", "url":"https://example.org"}],
            "imageAsset":"sample.png", "imageAlt":"Author photograph"
        """)
        write(path, source)
        val opened = assertNotNull(GuideBook.read(source)).withIds()
        val chapter = opened.chapters.first()
        val before = chapter.sections.first().blocks.first() as Block.Text
        val review = ChapterPass("first", opened, chapter)
        val prompt = review.request(review.lines, "", "test").history.single().text
        assertFalse("sample.png" in prompt || "example.org" in prompt || "Author photograph" in prompt)
        val replacement = "An opponent opens [[Ogre]] in 58.9% of hands."
        review.apply(this, readPassChanges(review.lines, """{"2":"$replacement"}"""))
        val updated = assertNotNull(GuideBook.read(read(path)))
        assertEquals(before.copy(text = replacement), updated.chapters.first().sections.first().blocks.first())
    }

    @Test
    fun nestedPassagesKeepHandsAndChecklistStructure() = fixture {
        val source = raw.replace("""{"type":"future","text":"Untouchable"}""", """
            {"type":"hands","hands":[{"cards":["Ogre"],"verdict":"Keep.","answer":"Wait."}]},
            {"type":"checklist","title":"Before play","items":["Draw.","Check."]}
        """)
        write(path, source)
        val opened = assertNotNull(GuideBook.read(source)).withIds()
        val draft = ChapterPass("first", opened, opened.chapters.first())
        val rows = readPassChanges(draft.lines, """{"4":"Playable.","5":"Hold it.","7":"Check the field."}""")
        draft.apply(this, rows)
        val blocks = assertNotNull(GuideBook.read(read(path))).chapters.first().sections.first().blocks
        val hand = (blocks[2] as Block.Hands).hands.single()
        assertEquals(listOf("Ogre"), hand.cards)
        assertEquals("Playable.", hand.verdict)
        assertEquals("Hold it.", hand.answer)
        assertEquals(listOf("Draw.", "Check the field."), (blocks[3] as Block.Checklist).items)
    }

    @Test
    fun staleChapterRejectsTheWholeSelection() = fixture {
        val draft = readPassChanges(pass.lines, """{"1":"Decide early.","3":"Second edit."}""")
        val newer = raw.replace("Another point.", "Changed elsewhere.")
        write(path, newer)
        assertFailsWith<IllegalStateException> { pass.apply(this, draft) }
        assertEquals(newer, read(path))
    }

    @Test
    fun malformedOrOutOfScopeOutputCannotBeApplied() = fixture {
        for (bad in listOf(
            """{"4":"Outside this chapter"}""", """{"1":false}""", """{"1":""}""",
            """{"2":"My opponent opens [[Ogre]] in 59% of hands."}""",
            """{"2":"My opponent opens [[Ogre]] in 58.9 hands."}""",
            """{"2":"My opponent opens [[Other]] in 58.9% of hands."}""",
            """{"1":"This is “invented evidence”."}""", """{"1":"A claim (estimate)."}""",
        )) assertTrue(runCatching { readPassChanges(pass.lines, bad) }.isFailure)
        assertFailsWith<IllegalArgumentException> {
            pass.apply(this, listOf(PassChange(pass.lines[0], "New"), PassChange(pass.lines[1], "Missing card link")))
        }
        assertEquals(raw, read(path))
    }

    @Test
    fun generatedProgressAndUnwrittenChaptersAreNotEditable() {
        for (chapter in listOf(book.chapters.first().copy(id = "swarm-progress"), GuideBook.Chapter("plan", "Planned"))) {
            assertFailsWith<IllegalArgumentException> {
                ChapterPass("first", book.copy(chapters = listOf(chapter)), chapter)
            }
        }
    }

    /** A passage of numbers joined by commas is gone through once, whether a % follows or not. */
    @Test
    fun percentagesAreFoundOnceThroughALongRunOfNumbers() {
        assertEquals(listOf("12%", "3,5%", "5%", "58.9%"), percentages("58.9% of 100 hands, 3,5% or 12%, 1..5% and 7 %, 8.% 9"))
        val many = List(200_000) { "1" }.joinToString(",")
        assertEquals(emptyList(), percentages(many))
        assertEquals(listOf("$many%"), percentages("$many%"))
    }
}
