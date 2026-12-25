package com.kaiharimoto.neue.ai.reader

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
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** The words of a suggestion half written (B844): there again with their row and with the reader, in their own guide alone. */
@OptIn(ExperimentalTestApi::class)
class SuggestionDraftsTest {
    private val book = GuideBook("Guide", chapters = listOf(
        GuideBook.Chapter("c", "Chapter", sections = listOf(GuideBook.Section("s", "Section", listOf(Block.Text("Some words.", id = "b"))))),
    ))
    private val target = BookSuggestions.Target("c", "s", "b")

    private class Desk(val drafts: SuggestionDrafts, val book: GuideBook) {
        var disk = BookSuggestions()
        var writes = 0

        /** The reader opened: its state is made anew, over the same file and the app's drafts. */
        fun open() = SuggestionsState(load = { disk }, save = { disk = it; writes++ }, initial = disk, book = { book }, drafts = drafts)
    }

    @Test
    fun aSuggestionHalfWrittenIsThereAgainAndInItsOwnGuide() = runComposeUiTest {
        val desks = mapOf("one" to Desk(SuggestionDrafts(), book), "two" to Desk(SuggestionDrafts(), book))
        var opening by mutableStateOf("one" to 0)
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalTouchFirst provides true) {
                    key(opening) { BlockSuggestions(desks.getValue(opening.first).open(), target, book.chapters[0].sections[0].blocks[0], 0f) }
                }
            }
        }
        fun open(guide: String) {
            opening = guide to opening.second + 1
            waitForIdle()
        }
        onNodeWithText("Suggest a change").performClick()
        // The block's own words are there to be chosen from; the last field is the person's.
        fun mine() = onAllNodes(hasSetTextAction()).let { all -> all[all.fetchSemanticsNodes().lastIndex] }
        mine().performTextReplacement("Plainer")
        open("two")
        onNodeWithText("Suggest a change").assertExists()
        onNodeWithText("Plainer").assertDoesNotExist()
        open("one")
        mine().assertTextContains("Plainer")
        assertEquals(0, desks.getValue("one").writes, "nothing is kept by itself")
        onNodeWithText("Keep").performClick()
        assertEquals(listOf("Plainer"), desks.getValue("one").disk.items.map { it.text })
        open("one")
        onNodeWithText("Suggest a change").assertExists()
        // Cancelled, or opened and left empty, it is not there again.
        onAllNodesWithText("Comment")[0].performClick()
        mine().performTextReplacement("Hm")
        onNodeWithText("Cancel").performClick()
        open("one")
        onNodeWithText("Hm").assertDoesNotExist()
        onAllNodesWithText("Comment")[0].performClick()
        open("one")
        onNodeWithText("Suggest a change").assertExists()
        assertEquals(1, desks.getValue("one").disk.items.size)
    }

    @Test
    fun wordsHalfWrittenGoOnInThePassTheyWereBegunIn() {
        val desk = Desk(SuggestionDrafts(), book)
        val s = desk.open()
        s.newPass()
        val first = s.pass
        s.newPass()
        s.open(first)
        assertEquals(desk.disk.latest?.id, desk.open().pass, "with nothing half written, the latest")
        s.open(first)
        desk.drafts.asked("pass|$first").write(SuggestionDraft("Better", "Pass 1"))
        val again = desk.open()
        assertEquals(first, again.pass)
        assertTrue(again.namesPass)
    }
}
