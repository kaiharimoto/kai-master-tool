package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.SemanticsNodeInteractionCollection
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.MenuRow
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals

/** What a phone's fixed places say with the system's largest letters: a page's name is whole, whatever else gives way (B532). */
@OptIn(ExperimentalTestApi::class)
class LargeLettersTest {

    /** Every word drawn, and whether it is cut. */
    private fun SemanticsNodeInteractionCollection.words(): Map<String, Boolean> = fetchSemanticsNodes().associate { node ->
        val laid = mutableListOf<TextLayoutResult>()
        node.config[SemanticsActions.GetTextLayoutResult].action!!(laid)
        laid.single().layoutInput.text.text to (laid.single().hasVisualOverflow || laid.single().isLineEllipsized(0))
    }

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
}
