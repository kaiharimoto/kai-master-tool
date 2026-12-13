package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.assertIsSelected
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performScrollToIndex
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class GuideContentsTest {
    private val book = GuideBook("Guide", chapters = listOf(
        GuideBook.Chapter("start", "Why play this deck", sections = listOf(
            GuideBook.Section("five", "Opening five"),
        )),
        GuideBook.Chapter("lines", "Playing second", sections = listOf(
            GuideBook.Section("arias", "Arias and Back Jack"),
            GuideBook.Section("beyond", "After the first turn"),
        )),
    ))

    @Test
    fun railLeavesRoomForThePageAndArrivesWithTheFirstChapter() {
        assertEquals(0f, guideRailRoom(390f))
        assertEquals(0f, guideRailRoom(999f))
        assertEquals(BookGrid.DESK.width, 1000f - guideRailRoom(1000f))
        assertEquals(BookGrid.WIDE.width, 1600f - guideRailRoom(1600f))
        assertEquals(0f, guideRailOpacity(0, 0))
        assertEquals(0f, guideRailOpacity(700, 1000))
        assertEquals(.5f, guideRailOpacity(425, 1000), .001f)
        assertEquals(1f, guideRailOpacity(150, 1000), .001f)
        assertEquals(1f, guideRailOpacity(0, 1000))
    }

    @Test
    fun scrollingFromTheCoverFadesTheRailInThenPinsItUntilReturningToTheCover() = runComposeUiTest {
        lateinit var list: LazyListState
        setContent {
            list = rememberLazyListState()
            LazyColumn(Modifier.size(300.dp, 400.dp).testTag("guide"), state = list) {
                items(6) { Box(Modifier.size(300.dp, 200.dp)) }
            }
        }
        fun opacity() = runOnIdle { guideRailOpacity(list.guideRailTop(2), list.layoutInfo.viewportEndOffset) }
        val guide = onNodeWithTag("guide")
        assertEquals(0f, opacity())
        guide.performScrollToIndex(1)
        assertTrue(opacity() in 0.3f..0.4f)
        guide.performScrollToIndex(2)
        assertEquals(1f, opacity())
        guide.performScrollToIndex(3)
        assertEquals(1f, opacity())
        guide.performScrollToIndex(0)
        assertEquals(0f, opacity())
    }

    @Test
    fun searchIncludesOtherChaptersButDoesNotChooseTheirContextHeadingOnSubmit() {
        fun titles(query: String) = guideTitles(book, glossary = true, chapter = 0, query = query)
        assertEquals(listOf("start", "five", "lines", BookFlow.GLOSSARY), titles("  ").map { it.id })
        assertEquals(listOf("lines", "arias"), titles("  jack   AriaS ").map { it.id })
        assertEquals("arias", titles("Back").first { it.match }.id)
        assertEquals("arias", titles("second Arias").first { it.match }.id)
        assertEquals("lines", titles("playing").single().id)
        assertEquals(BookFlow.GLOSSARY, titles("Gloss").single().id)
    }

    @Test
    fun narrowDrawerJumpsToTheExactSectionByTouchOrKeyboardSearch() = runComposeUiTest {
        val destinations = mutableListOf<String>()
        setContent {
            NuTheme(NuLook.LIGHT) {
                CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                    Box(Modifier.size(260.dp, 300.dp)) {
                        GuideContents(book, false, 0, "five", { destinations.add(it) }) { Words("Synced") }
                    }
                }
            }
        }
        onNodeWithText("Opening five").assertIsSelected()
        onNodeWithText("Arias and Back Jack").assertDoesNotExist()
        val field = onNode(hasSetTextAction())
        field.performTextReplacement("ARIAS")
        onNodeWithText("Playing second").assertIsDisplayed()
        onNodeWithText("Arias and Back Jack").assertIsDisplayed()
        onNodeWithText("Arias and Back Jack").performClick()
        field.performTextReplacement("first turn")
        field.performImeAction()
        field.performTextReplacement("Why play")
        field.performImeAction()
        runOnIdle { assertEquals(listOf("arias", "beyond", "start"), destinations) }
    }

    @Test
    fun railFollowsTheChapterAndEnterUsesTheFirstActualMatch() = runComposeUiTest {
        var current by mutableStateOf(0 to "five")
        val destinations = mutableListOf<String>()
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.size(280.dp, 400.dp)) {
                    GuideContents(book, false, current.first, current.second, { destinations.add(it) }) {}
                }
            }
        }
        onNodeWithText("Opening five").assertIsSelected()
        runOnIdle { current = 1 to "beyond" }
        onNodeWithText("Opening five").assertDoesNotExist()
        onNodeWithText("Playing second").assertIsSelected()
        onNodeWithText("After the first turn").assertIsSelected()
        val field = onNode(hasSetTextAction())
        field.performClick()
        field.performTextReplacement("nothing here")
        onNodeWithText("No matching titles").assertIsDisplayed()
        field.performKeyInput { keyDown(Key.Escape); keyUp(Key.Escape) }
        onNodeWithText("After the first turn").assertIsSelected()
        field.performTextReplacement("Opening")
        field.performKeyInput { keyDown(Key.Enter); keyUp(Key.Enter) }
        runOnIdle { assertEquals(listOf("five"), destinations) }
    }
}
