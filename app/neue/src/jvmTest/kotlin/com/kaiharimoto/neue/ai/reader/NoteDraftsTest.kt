package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Column
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.BookNotes
import com.kaiharimoto.mastertool.core.ai.report.book.Faces
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.ai.AiDocs
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals

@OptIn(ExperimentalTestApi::class)
class NoteDraftsTest {
    @Test
    fun aNoteHalfWrittenIsThereAgainWhenItsRowIs() = runComposeUiTest {
        val flow = BookFlow.of(Faces.of(AiDocs.bookType()), GuideBook("Guide"), grid = BookGrid.PHONE, scroll = BookFlow.Scroll.PHONE)
        val drafts = NoteDrafts()
        var shown by mutableStateOf(true)
        var notes by mutableStateOf(BookNotes())
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalNoteDrafts provides drafts, LocalTouchFirst provides true) {
                    if (shown) Marked(flow, "a", notes.of("a"), 1f, { null }, notes, false) { notes = it; true }
                }
            }
        }
        // The row goes, scrolled out of sight or with the reader, and comes again.
        fun again() {
            shown = false
            waitForIdle()
            shown = true
            waitForIdle()
        }
        onNodeWithText("Note").performClick()
        onNode(hasSetTextAction()).performTextReplacement("Say it")
        again()
        onNode(hasSetTextAction()).assertTextContains("Say it")
        // Changed elsewhere meanwhile, it is asked about as before.
        notes = notes.note("a", "Theirs", 5)
        again()
        onNodeWithText("Keep draft").performClick()
        onNodeWithText("Keep").performClick()
        assertEquals("Say it", notes.of("a")?.note)
        again()
        onNode(hasSetTextAction()).assertDoesNotExist()
        // Cancelled, or with nothing written in it, it is not there again.
        onNodeWithText("Edit note").performClick()
        onNode(hasSetTextAction()).performTextReplacement("Other")
        onNodeWithText("Cancel").performClick()
        again()
        onNode(hasSetTextAction()).assertDoesNotExist()
        onNodeWithText("Edit note").performClick()
        again()
        onNode(hasSetTextAction()).assertDoesNotExist()
        assertEquals("Say it", notes.of("a")?.note)
    }

    /** Two notes and two guides: each its own words, the second gone on with first, and none in the other guide. */
    @Test
    fun eachNoteKeepsItsOwnWordsAndItsOwnGuide() = runComposeUiTest {
        val flow = BookFlow.of(Faces.of(AiDocs.bookType()), GuideBook("Guide"), grid = BookGrid.PHONE, scroll = BookFlow.Scroll.PHONE)
        val guides = mapOf("one" to NoteDrafts(), "two" to NoteDrafts())
        var guide by mutableStateOf("one")
        var notes by mutableStateOf(BookNotes())
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalNoteDrafts provides guides.getValue(guide), LocalTouchFirst provides true) {
                    key(guide) {
                        Column { for (block in listOf("a", "b")) Marked(flow, block, notes.of(block), 1f, { null }, notes, false) { notes = it; true } }
                    }
                }
            }
        }
        onAllNodesWithText("Note")[0].performClick()
        onNode(hasSetTextAction()).performTextReplacement("The first")
        onNodeWithText("Note").performClick()
        onAllNodes(hasSetTextAction())[1].performTextReplacement("The second")
        guide = "two"
        waitForIdle()
        onNode(hasSetTextAction()).assertDoesNotExist()
        guide = "one"
        waitForIdle()
        onAllNodes(hasSetTextAction())[0].assertTextContains("The first")
        onAllNodes(hasSetTextAction())[1].performTextReplacement("The second on")
        onAllNodesWithText("Keep")[1].performClick()
        onNodeWithText("Keep").performClick()
        assertEquals(listOf("The first", "The second on"), listOf("a", "b").map { notes.of(it)?.note })
    }
}
