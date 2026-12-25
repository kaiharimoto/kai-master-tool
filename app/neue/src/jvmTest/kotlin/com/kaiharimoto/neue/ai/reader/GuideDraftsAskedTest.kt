package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasContentDescription
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performScrollTo
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.GuideFacts
import com.kaiharimoto.mastertool.core.ai.report.book.GuideHome
import com.kaiharimoto.mastertool.core.ai.report.book.KeyTagline
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals

/** B328: what was written in a guide's design or its key tagline is asked about before it is let go. */
@OptIn(ExperimentalTestApi::class)
class GuideDraftsAskedTest {
    private var closed = 0
    private val facts = GuideFacts(0, emptyList(), emptyList(), 0.0, 0.0, 0.0, emptyList(), emptyList())

    private fun shown(dialog: @Composable (NeueHolders) -> Unit, run: ComposeUiTest.() -> Unit) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            runComposeUiTest {
                setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.size(900.dp, 740.dp)) { dialog(h) } } }
                run()
            }
        } finally {
            scope.cancel()
        }
    }

    /** Cancel, gone back on, and then meant; the field still holds [words] between. */
    private fun ComposeUiTest.asked(words: String) {
        onNodeWithText("Cancel").performClick()
        assertEquals(0, closed, "it was let go unasked")
        onNodeWithText("Discard your unsaved changes?").assertExists()
        onNodeWithText("Keep editing").performClick()
        onNode(hasSetTextAction() and hasText(words)).assertExists()
        onNodeWithText("Cancel").performClick()
        onNodeWithText("Discard draft").performClick()
        assertEquals(1, closed)
    }

    @Test
    fun aDesignWrittenInIsAskedAbout() = shown({ h ->
        GuideHomeEditor(h, "deck", GuideBook("Guide"), null, GuideHome(enabled = true), saved = {}, close = { closed++ })
    }) {
        onNode(hasSetTextAction() and hasContentDescription("Custom CSS")).performScrollTo().performTextReplacement(".intro {}")
        asked(".intro {}")
    }

    @Test
    fun aTaglineWrittenInIsAskedAbout() = shown({ h ->
        KeyTaglineEditor(h.ai, "deck", KeyTagline(KeyTagline.CUSTOM, "Kept"), facts) { closed++ }
    }) {
        onNode(hasSetTextAction() and hasText("Kept")).performTextReplacement("Light one")
        asked("Light one")
    }

    @Test
    fun whatWasWrittenForAnotherTemplateCountsToo() {
        val kept = KeyTagline(KeyTagline.CUSTOM, "Kept")
        val other = KeyTagline(KeyTagline.DECK_SIZE, "Forty")
        assertEquals(false, taglineChanged(kept, kept.template, listOf(kept)))
        assertEquals(true, taglineChanged(kept, kept.template, listOf(kept, other)))
        assertEquals(false, taglineChanged(kept, kept.template, listOf(kept, other.copy(text = ""))))
        assertEquals(true, taglineChanged(kept, KeyTagline.NONE, listOf(kept)))
    }

    @Test
    fun nothingWrittenIsNotAskedAbout() = shown({ h ->
        KeyTaglineEditor(h.ai, "deck", KeyTagline(KeyTagline.CUSTOM, "Kept"), facts) { closed++ }
    }) {
        onNodeWithText("Cancel").performClick()
        assertEquals(1, closed)
    }
}
