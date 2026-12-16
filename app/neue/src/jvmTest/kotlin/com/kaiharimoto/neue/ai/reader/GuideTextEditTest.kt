package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.ai.AiFiles
import java.nio.file.Files
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFailsWith
import kotlin.test.assertNotNull
import kotlin.test.assertNull
import kotlin.test.assertTrue

class GuideTextEditTest {
    private val file = GuideBook.path("deck")
    private val raw = """{
        "title":"Guide", "futureRoot":true, "updatedAt":50,
        "chapters":[{"title":"Chapter","sections":[{"title":"Section","blocks":[
          {"type":"text","id":"words","text":"Old paragraph","futureValue":"Keep"},
          {"type":"callout","id":"aside","kind":"note","text":"An aside"},
          {"type":"cards","id":"notes","cards":[{"card":"One","copies":3,"note":"Old note"},{"card":"Two"}]},
          {"type":"future","data":{"new":true}}
        ]}]}]
    }"""
    private val place = GuidePlace("chapter", "chapter/section")
    private fun AiFiles.book() = assertNotNull(GuideBook.read(read(file))).withIds()
    private fun AiFiles.edit(at: GuidePlace) = assertNotNull(book().editAt(at))
    private fun fixture(run: AiFiles.() -> Unit) {
        val dir = Files.createTempDirectory("guide-edit").toFile()
        try {
            val files = AiFiles(dir)
            files.write(file, raw)
            files.run()
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test
    fun aFirstDraftCanStartWithStyleButNeverReplaceAnUnreadableGuide() = fixture {
        val path = GuideBook.path("new")
        val fresh = assertNotNull(GuideBook("New").editAt(GuidePlace(style = true))).copy(newGuideTitle = "New")
        val voice = mapOf("writingStyle" to "Explain my play.")
        saveGuideText(this, "new", fresh, voice)
        val saved = assertNotNull(GuideBook.read(read(path)))
        assertTrue(saved.chapters.isEmpty())
        assertEquals("New", saved.title)
        assertEquals("Explain my play.", saved.writingStyle)
        write(path, "{broken")
        assertFailsWith<IllegalStateException> { saveGuideText(this, "new", fresh, voice) }
        assertEquals("{broken", read(path))
    }

    @Test
    fun writingStyleIsPrivateToTheBookAndConcurrentEditsNeedReview() = fixture {
        val at = GuidePlace(style = true)
        val original = edit(at)
        fun style(value: String) = mapOf("writingStyle" to value)
        saveGuideText(this, "deck", original, style("Pilot first."))
        assertEquals("Pilot first.", book().writingStyle)
        assertEquals("Guide", book().title)
        assertFailsWith<IllegalStateException> { saveGuideText(this, "deck", original, style("Different voice")) }
        val longStyle = "Keep the opening personal.\n".repeat(700) + "End with the original line."
        saveGuideText(this, "deck", edit(at), style(longStyle))
        assertEquals(longStyle, book().writingStyle)
        assertEquals(longStyle, edit(at).fields.single().value)
        saveGuideText(this, "deck", edit(at), style(""))
        assertEquals("", book().writingStyle)
        assertTrue("futureValue" in read(file)!!)
    }

    @Test
    fun reviewUpdatesOnlyTheSelectedDeckStampAndRetainsNewerFields() = fixture {
        write(file, raw.replace("\"chapters\":[", """
            "deckPrint":"original","notesHash":"notes","chapters":[
            {"id":"first","title":"First","deckPrint":"original","sections":[{"title":"Example"}]},
        """.trimIndent()))
        val initial = book()
        val chapter = initial.chapters.last()
        markGuideReviewed(this, "deck", chapter, "new")
        val after = book()
        assertTrue(after.updatedAt > initial.updatedAt)
        assertEquals(initial.copy(updatedAt = after.updatedAt, chapters = listOf(initial.chapters.first(), chapter.copy(deckPrint = "new"))), after)
        assertTrue("futureValue" in read(file)!!)
        assertTrue("futureRoot" in read(file)!!)
        assertFailsWith<IllegalStateException> { markGuideReviewed(this, "deck", chapter, "other") }
        assertEquals(after, book())
    }

    @Test
    fun reminderDoesNotMarkAnythingAsReviewedAndExpiresWithChanges() = fixture {
        val notice = reminderPath("deck")
        write(notice, reminderKey("deck print", "notes"))
        assertEquals(reminderKey("deck print", "notes"), read(notice))
        assertTrue(reminderKey("different", "notes") != read(notice))
        assertTrue(reminderKey("deck print", "different") != read(notice))
        assertNull(read(reminderPath("other")))
        assertEquals(raw, read(file))
    }

    @Test
    fun editingAParagraphKeepsTheOtherDevicesLabelAndUnknownData() = fixture {
        val base = edit(place.copy(block = "words"))
        saveGuideText(this, "deck", base, mapOf("label" to "Elsewhere"))
        saveGuideText(this, "deck", base, mapOf("text" to "First.\n\n**Then** [[One]].", "label" to ""))
        val book = book()
        assertTrue(book.updatedAt > 50)
        val blocks = book.chapters.single().sections.single().blocks
        assertEquals(Block.Text("First.\n\n**Then** [[One]].", "Elsewhere", "words"), blocks.first())
        assertTrue(blocks.last() is Block.Unknown)
        val root = GuideBook.json.parseToJsonElement(read(file)!!).jsonObject
        assertTrue("futureRoot" in root)
        val rawBlocks = root.getValue("chapters").jsonArray.single().jsonObject.getValue("sections")
            .jsonArray.single().jsonObject.getValue("blocks").jsonArray
        assertTrue("futureValue" in rawBlocks.first().jsonObject)
        assertTrue("data" in rawBlocks.last().jsonObject)
    }

    @Test
    fun titleChangesPersistImplicitIdsAndKeepOtherOpenEditorsValid() = fixture {
        val chapter = edit(GuidePlace("chapter"))
        val section = edit(place)
        val callout = edit(place.copy(block = "aside"))
        saveGuideText(this, "deck", chapter, mapOf("title" to "New chapter", "summary" to "A summary"))
        saveGuideText(this, "deck", section, mapOf("title" to "New section"))
        saveGuideText(this, "deck", callout, mapOf("text" to "New note"))
        val c = book().chapters.single()
        assertEquals("chapter", c.id)
        assertEquals("New chapter", c.title)
        assertEquals("A summary", c.summary)
        val s = c.sections.single()
        assertEquals(place.section, s.id)
        assertEquals("New section", s.title)
        assertEquals(Block.Callout("New note", "note", id = "aside"), s.blocks[1])
    }

    @Test
    fun concurrentReplacementDeletionAndUnparseableDataAreNeverOverwritten() = fixture {
        val base = edit(place.copy(block = "words"))
        for (incoming in listOf(
            raw.replace("Old paragraph", "Another device"),
            raw.replace("words", "new-id"),
            raw.replace("\"type\":\"text\"", "\"type\":\"callout\""),
            "not a guide",
        )) {
            write(file, incoming)
            assertFailsWith<IllegalStateException> { saveGuideText(this, "deck", base, mapOf("text" to "Own text")) }
            assertEquals(incoming, read(file))
        }
        write(file, raw)
        assertFailsWith<IllegalArgumentException> { saveGuideText(this, "deck", base, mapOf("text" to "  ")) }
        assertEquals(raw, read(file))
    }

    @Test
    fun cardNoteFollowsItsCardAfterReorderingAndNeverChangesTheCount() = fixture {
        val base = edit(place.copy(block = "notes", card = "One"))
        write(file, raw.replace(
            """{"card":"One","copies":3,"note":"Old note"},{"card":"Two"}""",
            """{"card":"Two","note":"Saved elsewhere"},{"card":"One","copies":2,"note":"Old note"}""",
        ))
        saveGuideText(this, "deck", base, mapOf("note" to "New note", "copies" to "1"))
        val cards = book().chapters.single().sections.single().blocks.filterIsInstance<Block.CardNotes>().single().cards
        assertEquals(listOf("Saved elsewhere", "New note"), cards.map { it.note })
        assertEquals(2, cards.last().copies)
        assertNull(book().editAt(place.copy(block = "notes", card = "Gone")))
    }

    @Test
    fun checklistItemsKeepTheirOrderAndIndependentChanges() = fixture {
        write(file, raw.replace(
            """{"type":"callout","id":"aside","kind":"note","text":"An aside"}""",
            """{"type":"checklist","id":"todo","items":["Read","Plan"]}""",
        ))
        val todo = edit(place.copy(block = "todo"))
        saveGuideText(this, "deck", todo, mapOf("items.0" to "Draw"))
        saveGuideText(this, "deck", todo, mapOf("items.1" to "Set", "title" to "First turn"))
        val list = book().chapters.single().sections.single().blocks.filterIsInstance<Block.Checklist>().single()
        assertEquals("First turn", list.title)
        assertEquals(listOf("Draw", "Set"), list.items)
    }

    @Test
    fun readerMarksKeepIndependentChangesAndDetectSameBlockConflicts() = fixture {
        val path = BookNotes.path("deck")
        val initial = BookNotes()
        val incoming = initial.note("words", "From desk", 1L)
        write(path, BookNotes.write(incoming))
        saveGuideMarks(this, "deck", initial, initial.highlight("aside", true, 2L))
        val current = BookNotes.read(read(path))
        assertEquals("From desk", current.of("words")?.note)
        assertEquals(true, current.of("aside")?.highlight)
        assertFailsWith<IllegalStateException> { saveGuideMarks(this, "deck", initial, initial.note("words", "From phone", 3L)) }
        assertEquals(current, BookNotes.read(read(path)))
        write(path, "Unreadable")
        assertFailsWith<IllegalStateException> { saveGuideMarks(this, "deck", initial, initial.highlight("aside", true, 4L)) }
        assertEquals("Unreadable", read(path))
    }

    @Test
    fun remoteSuggestionsRefreshWithoutSwitchingPassesOrWritingBack() {
        val pass = BookSuggestions.Pass("first", "Review", 1L)
        var disk = BookSuggestions(passes = listOf(pass))
        var writes = 0
        val ui = SuggestionsState(load = { disk }, save = { disk = it; writes++ }, initial = disk, book = { null })
        disk = disk.copy(passes = listOf(pass, BookSuggestions.Pass("second", "Second pass", 2L)))
        ui.refresh()
        assertEquals(disk, ui.doc)
        assertEquals("first", ui.pass)
        assertEquals(0, writes)
        disk = disk.copy(passes = disk.passes.drop(1))
        ui.refresh()
        assertEquals("second", ui.pass)
    }
}
