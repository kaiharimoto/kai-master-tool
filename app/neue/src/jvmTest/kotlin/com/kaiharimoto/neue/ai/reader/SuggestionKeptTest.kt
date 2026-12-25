package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertTextContains
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions
import com.kaiharimoto.mastertool.core.ai.report.book.BookSuggestions.Editor
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** Keep lets the words written for a suggestion go only once the file has them (B844): until then they stay in their field. */
@OptIn(ExperimentalTestApi::class)
class SuggestionKeptTest {
    private val block = Block.Text("Some words.", id = "b")
    private val book = GuideBook("Guide", chapters = listOf(
        GuideBook.Chapter("c", "Chapter", sections = listOf(GuideBook.Section("s", "Section", listOf(block)))),
    ))
    private val target = BookSuggestions.Target("c", "s", "b")

    private enum class Trouble { UNREACHED, UNKNOWN, UNWRITTEN }

    /** What a file that this version cannot read reads as. */
    private val unknown = BookSuggestions.read("spoilt")

    /** A pass with one comment in it, which [then] may have changed. */
    private fun one(then: (BookSuggestions) -> BookSuggestions = { it }): BookSuggestions {
        val pass = Editor.newPass(BookSuggestions(), "p", at = 1)
        return then(Editor.suggest(pass, book, "one", "p", BookSuggestions.COMMENT, target, text = "First words", at = 2))
    }

    /** [begun] opens a field in what [part] shows and "Second words" are written there: kept, with each trouble and then with none. */
    private fun held(start: BookSuggestions, begun: ComposeUiTest.() -> Unit, part: Int = 0) = runComposeUiTest {
        var trouble: Trouble? = null
        var disk = start
        val state = SuggestionsState(
            load = { if (trouble == Trouble.UNREACHED) null else if (trouble == Trouble.UNKNOWN) unknown else disk },
            save = { if (trouble == Trouble.UNWRITTEN) error("no room") else disk = it },
            initial = start, book = { book },
        )
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalTouchFirst provides true) {
                    Column(Modifier.verticalScroll(rememberScrollState())) {
                        when (part) {
                            0 -> BlockSuggestions(state, target, block, 0f)
                            1 -> SuggestOutline(book, state, wide = true)
                            else -> SuggestionsStrip(state, "Ai") {}
                        }
                    }
                }
            }
        }
        begun()
        fun mine() = onAllNodes(hasSetTextAction()).let { all -> all[all.fetchSemanticsNodes().lastIndex] }
        mine().performTextReplacement("Second words")
        for (each in Trouble.entries) {
            trouble = each
            onNodeWithText("Keep").performScrollTo().performClick()
            waitForIdle()
            assertEquals(start, disk, "$each")
            mine().assertTextContains("Second words")
        }
        trouble = null
        onNodeWithText("Keep").performScrollTo().performClick()
        waitForIdle()
        onNodeWithText("Keep").assertDoesNotExist()
        assertEquals(1, Regex("Second words").findAll(BookSuggestions.write(disk)).count())
    }

    private fun ComposeUiTest.press(word: String) {
        onAllNodesWithText(word)[0].performScrollTo().performClick()
    }

    @Test
    fun aChange() = held(BookSuggestions(), { press("Suggest a change") })

    @Test
    fun aComment() = held(BookSuggestions(), { press("Comment") })

    @Test
    fun aReasonToStrikeOut() = held(BookSuggestions(), { press("Strike out") })

    @Test
    fun aReply() = held(one(), { press("Reply") })

    @Test
    fun anEdit() = held(one(), { press("Edit") })

    @Test
    fun aReopening() {
        val signed = BookSuggestions.Signed(by = BookSuggestions.AI, name = "Ai", at = 3)
        val declined = one { BookSuggestions.Writer.answer(it, book, "one", BookSuggestions.DECLINED, "No.", signed = signed).first }
        held(declined, { press("Reopen") })
    }

    @Test
    fun aTitle() = held(BookSuggestions(), { press("Rename") }, part = 1)

    @Test
    fun aPassSName() = held(one(), { press("Rename") }, part = 2)

    @Test
    fun aPassIsWorkedInOnlyOnceTheFileHasIt() {
        var disk = one()
        var reached = false
        val s = SuggestionsState(load = { disk.takeIf { reached } }, save = { disk = it }, initial = disk, book = { book })
        s.newPass()
        s.saveNow()
        assertEquals("p" to 0L, s.pass to s.saved)
        reached = true
        s.newPass()
        assertEquals(disk.latest?.id, s.pass)
        assertEquals(2, disk.passes.size)
    }

    /** What a writer or another device made of a suggestion while words were written for it: they are kept, or stay and it is said. */
    @Test
    fun aSuggestionThatBecameAnotherMeanwhileLosesNoWords() {
        val signed = BookSuggestions.Signed(by = BookSuggestions.AI, name = "Ai", at = 3)
        val withdrawn = one { Editor.withdraw(it, "one", at = 3) }
        val declined = one { BookSuggestions.Writer.answer(it, book, "one", BookSuggestions.DECLINED, "No.", signed = signed).first }
        for (seen in listOf(false, true)) {
            var disk = one()
            var said = ""
            val s = SuggestionsState(load = { disk }, save = { disk = it }, initial = disk, book = { book }, moved = { said = it })
            fun meanwhile(now: BookSuggestions) {
                disk = now
                if (seen) s.refresh()
            }
            fun kept(words: String) = words in BookSuggestions.write(disk)
            meanwhile(withdrawn)
            // The words of one still open here go into the file with what it became there.
            assertEquals(!seen, s.edit("one", "Second words"), "edited, $seen")
            assertEquals(!seen, kept("Second words"))
            assertEquals(if (seen) "This suggestion was withdrawn meanwhile: reply to it or reopen it to say more." else "", said)
            meanwhile(declined)
            if (seen) {
                meanwhile(one())
                assertTrue(s.reopen("one", "Third words") && kept("Third words"), "open already")
            }
            meanwhile(BookSuggestions())
            for (keep in listOf<() -> Boolean>({ s.comment("one", "Fourth") }, { s.reopen("one", "Fourth") })) {
                assertEquals(false, keep(), "taken back, $seen")
                assertEquals("This suggestion was taken back meanwhile, so nothing was added to it.", said)
            }
            assertEquals(BookSuggestions(), disk)
        }
    }
}
