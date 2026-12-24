package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsOff
import androidx.compose.ui.test.assertIsOn
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking

/** A guide saved as a file leaves the person's highlights and notes behind unless they ask for them (B169). */
class GuideFileMarksTest {
    private val id = "test-file-marks-" + UUID.randomUUID().toString().take(8)
    private val plain = GuideBook("A guide", updatedAt = 1_700_000_000_000L, chapters = listOf(
        GuideBook.Chapter("ch", "The opening", sections = listOf(GuideBook.Section("s", "First turn", listOf(
            Block.Text("Begin with the first card.", id = "a"), Block.Text("Then set the second.", id = "b"),
            Block.Checklist(listOf("Shuffle", "Cut"), id = "c"),
        )))),
    ))
    private val designed = plain.copy(home = GuideHome(enabled = true, artwork = "none"))
    private val notes = BookNotes().note("a", "Zanzibar", 1).highlight("b", true, 2).tick("c", 0, true, 3)

    private fun with(run: suspend (NeueHolders) -> Unit) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            runBlocking { run(TestHolders.make(scope)) }
        } finally {
            scope.cancel()
        }
    }

    @Test fun aGuideWithNoneIsSavedAsItWasWhicheverIsChosen() = with { h ->
        assertFalse(AiDocs.hasMarks(h, id, plain))
        for (book in listOf(plain, designed)) {
            val pdf = AiDocs.bookBytes(h, book)
            val page = AiDocs.bookHtml(h, book)
            for (asked in listOf(false, true)) {
                assertContentEquals(pdf, AiDocs.bookFile(h, id, book, null, asked))
                assertEquals(page, AiDocs.bookPage(h, id, book, null, asked))
            }
        }
    }

    @Test fun aGuideWithSomeSaysNothingOfThemUnlessAsked() = with { h ->
        h.ai.files.write(BookNotes.path(id), BookNotes.write(notes))
        assertTrue(AiDocs.hasMarks(h, id, plain))
        // A chapter of Heavy Swarm's never leaves the app: there is nothing to ask of it.
        assertFalse(AiDocs.hasMarks(h, id, plain.copy(chapters = plain.chapters.map { it.copy(id = "swarm-progress") })))
        for (book in listOf(plain, designed)) {
            // As one with no marks at all, so neither a word of a note nor a highlight's bar can be in it.
            val pdf = AiDocs.bookBytes(h, book)
            val page = AiDocs.bookHtml(h, book)
            assertContentEquals(pdf, AiDocs.bookFile(h, id, book, null, false))
            assertEquals(page, AiDocs.bookPage(h, id, book, null, false))
            assertFalse("Zanzibar" in page)
            assertFalse(pdf.contentEquals(AiDocs.bookFile(h, id, book, null, true)))
            val asked = AiDocs.bookPage(h, id, book, null, true)
            assertTrue("Zanzibar" in asked)
            // What was ticked is not what was asked for.
            h.ai.files.write(BookNotes.path(id), BookNotes.write(notes.remove("c")))
            assertEquals(asked, AiDocs.bookPage(h, id, book, null, true))
            h.ai.files.write(BookNotes.path(id), BookNotes.write(notes))
        }
    }

    @OptIn(ExperimentalTestApi::class)
    @Test fun theSwitchFitsAPhoneAndSaysWhatItDoes() = runComposeUiTest {
        var on by mutableStateOf(false)
        setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(312.dp, 200.dp)) { ExportMarks(on) { on = it } } } }
        onNodeWithText("Include my highlights and notes").assertIsDisplayed()
        onNodeWithContentDescription("Include my highlights and notes").assertIsOff()
        onNodeWithText("On", useUnmergedTree = true).assertIsDisplayed().performClick()
        onNodeWithContentDescription("Include my highlights and notes").assertIsOn()
        assertTrue(on)
    }
}
