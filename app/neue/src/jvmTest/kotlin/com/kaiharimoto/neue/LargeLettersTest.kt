package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteractionCollection
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.input.DeskWords
import com.kaiharimoto.neue.kit.Action
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuRow
import com.kaiharimoto.neue.kit.Notice
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.pages.ChosenRow
import com.kaiharimoto.neue.shell.HelpDialog
import com.kaiharimoto.neue.shell.PHONE_TABS
import com.kaiharimoto.neue.shell.TabBar
import com.kaiharimoto.neue.theme.NuGrid
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** What a phone's fixed places say with the system's largest letters: a page's name is whole, whatever else gives way (B532, B533, B535, B539). */
@OptIn(ExperimentalTestApi::class)
class LargeLettersTest {

    /** Every word laid out; a hint with no room is not. */
    private fun SemanticsNodeInteractionCollection.laid(): List<TextLayoutResult> = fetchSemanticsNodes().mapNotNull { node ->
        mutableListOf<TextLayoutResult>().also { node.config[SemanticsActions.GetTextLayoutResult].action!!(it) }.singleOrNull()
    }

    /** Skia calls a line cut where the words are one line; of more, it says that they went past the most they may have. */
    private val TextLayoutResult.cut get() = isLineEllipsized(lineCount - 1) || multiParagraph.didExceedMaxLines

    /** Every word drawn, and whether it is cut. */
    private fun SemanticsNodeInteractionCollection.words(): Map<String, Boolean> = laid().associate { it.layoutInput.text.text to it.cut }

    private val drawn = SemanticsMatcher.keyIsDefined(SemanticsActions.GetTextLayoutResult)

    @Test
    fun aMenusHintGivesWayToItsName() {
        for (letters in listOf(1f, 1.3f, 2f)) runComposeUiTest {
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters)) {
                    NuTheme(NuLook.LIGHT) {
                        Column(Modifier.width(304.dp)) {
                            MenuRow("Gameplay Mapper", {}, hint = "The end boards a deck can make")
                            MenuRow("Search", {}, hint = "/")
                        }
                    }
                }
            }
            val words = onAllNodes(drawn, useUnmergedTree = true).words()
            assertEquals(false, words["Gameplay Mapper"], "x$letters: $words")
            assertEquals(false, words["Search"], "x$letters: $words")
            assertEquals(false, words["/"], "x$letters: a hint with room is shown whole: $words")
        }
    }

    /** A note read "Tap reads a car…" beside All gestures, and one says why something was not done as well. */
    @Test
    fun aNoteIsReadToItsEnd() {
        val said = listOf(DeskWords.TOUCH_INTRO to "All gestures", "Your settings and your decks could not be kept: the disk is full. They will be tried again." to null, "Imported 60 cards" to "Undo")
        for (letters in listOf(1f, 1.3f, 2f, 2.6f)) for (wide in listOf(320, 411, 1024)) for ((words, action) in said) runComposeUiTest {
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalTouchFirst provides true) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.width(wide.dp)) { Notice(words, action, {}) } }
                }
            }
            val nodes = onAllNodes(drawn, useUnmergedTree = true)
            assertEquals(listOfNotNull(words, action).associateWith { false }, nodes.words(), "x$letters at $wide dp")
            assertTrue(nodes.fetchSemanticsNodes().all { it.boundsInRoot.right <= wide }, "x$letters at $wide dp: past its side")
        }
    }

    /** What fits beside its action stands where a row's middle puts it, to the pixel. */
    @Test
    fun aShortNoteStandsInTheMiddle() {
        for (density in listOf(1f, 1.25f, 1.5f, 2.625f, 3f)) for (touch in listOf(false, true)) {
            fun places(content: @Composable () -> Unit): List<Rect> {
                var at = emptyList<Rect>()
                runComposeUiTest {
                    setContent {
                        CompositionLocalProvider(LocalDensity provides Density(density, 1f), LocalTouchFirst provides touch) { NuTheme(NuLook.LIGHT) { Box { content() } } }
                    }
                    at = onAllNodes(drawn, useUnmergedTree = true).fetchSemanticsNodes().map { it.boundsInRoot }
                }
                return at
            }
            val row = places {
                Row(Modifier.padding(horizontal = NuGrid.gutter, vertical = NuGrid.unit * 2), Arrangement.spacedBy(NuGrid.gutter), Alignment.CenterVertically) {
                    Words("Imported 60 cards")
                    Action("Undo", {}, primary = true)
                }
            }
            assertEquals(2, row.size)
            assertEquals(row, places { Notice("Imported 60 cards", "Undo", {}) }, "at $density, touch $touch")
        }
    }

    @Test
    fun thePhonesTabsSayTheirPagesWhole() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        val neue = TestHolders.make(scope).neue
        for (letters in listOf(1f, 1.3f, 2f)) for (wide in listOf(360, 411)) runComposeUiTest {
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters)) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.width(wide.dp)) { TabBar(neue) } }
                }
            }
            val nodes = onAllNodes(drawn, useUnmergedTree = true)
            val cut = nodes.words().filterValues { it }.keys
            assertTrue(cut.isEmpty(), "x$letters at $wide dp: $cut")
            assertTrue(nodes.fetchSemanticsNodes().all { it.boundsInRoot.bottom <= PHONE_TABS.value && it.size.height > 0 }, "x$letters at $wide dp: under the bar")
        }
        scope.cancel()
    }

    @Test
    fun theHelpSaysWhatEachGestureDoesOnAPhone() {
        for (letters in listOf(1f, 2f)) runComposeUiTest {
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalTouchFirst provides true) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.size(360.dp, 640.dp)) { HelpDialog {} } }
                }
            }
            val laid = onAllNodes(drawn, useUnmergedTree = true).laid()
            val cut = laid.filter { it.cut }.map { it.layoutInput.text.text }
            assertTrue(cut.isEmpty(), "x$letters: $cut")
            // It read "U", with Two-finger tap over the rest (B535).
            val undo = laid.filter { it.layoutInput.text.text == "Undo" }
            assertTrue(undo.isNotEmpty() && undo.all { it.lineCount == 1 }, "x$letters: ${undo.map { it.lineCount }}")
        }
    }

    @Test
    fun aCardChosenForTheFieldIsNamedWholeWhateverItRestsOn() {
        val reasons = listOf("kept from your Side Deck", listOf("First", "Second", "Third").joinToString(" · ") { "$it Made-up Deck +12 (−3 to +27)" })
        for (letters in listOf(1f, 1.3f, 2f)) for (rests in reasons) runComposeUiTest {
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters)) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.width(328.dp)) { ChosenRow(3, "Made-up Side Card", rests) } }
                }
            }
            val laid = onAllNodes(drawn, useUnmergedTree = true).laid().associateBy { it.layoutInput.text.text }
            // A name left no width at all is not called cut: its room is measured.
            val name = laid.getValue("Made-up Side Card")
            assertTrue(name.size.width + 1 >= name.multiParagraph.maxIntrinsicWidth, "x$letters: ${name.size} of ${name.multiParagraph.maxIntrinsicWidth}")
            assertEquals(false, laid.getValue(rests).cut, "x$letters")
        }
    }
}
