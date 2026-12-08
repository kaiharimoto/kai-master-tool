package com.kaiharimoto.neue

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.padding
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.getBoundsInRoot
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.Choice
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.kit.flushStart
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * A word control that starts a line in a form stands flush with its Label (board `04-dialog`: "Often" under "Plays first"),
 * where its own 8 dp put it in from the edge, and still answers a press on the 8 dp past it.
 */
@OptIn(ExperimentalTestApi::class)
class FlushStartTest {
    @Test
    fun aChoiceRowUnderItsLabelStandsFlushWithIt() = runComposeUiTest {
        setContent {
            NuTheme(NuLook.LIGHT) {
                Column(Modifier.padding(40.dp)) {
                    Label("Plays first")
                    Choice.row("Often", listOf("Often", "Sometimes", "Never"), { it }, onSelect = {}, modifier = Modifier.flushStart())
                    Label("Inset")
                    Choice.row("Often", listOf("Often", "Sometimes", "Never"), { it }, onSelect = {})
                }
            }
        }
        val label = onNodeWithText("Plays first").getBoundsInRoot().left
        val flush = onAllText("Often")[0]
        val inset = onAllText("Often")[1]
        assertEquals(label.value, flush.value, 0.5f, "the first word stands where its Label does")
        assertTrue(inset.value - label.value > 7f, "without it the words stand 8 dp in, as before")
        // The option's press reaches the 8 dp past the column's edge: its clickable starts there.
        val hit = onAllNodes(androidx.compose.ui.test.hasText("Often")).fetchSemanticsNodes()[0].boundsInRoot.left / density.density
        assertEquals(label.value - 8f, hit, 0.5f, "the hit area reaches 8 dp past the edge")
    }

    private fun androidx.compose.ui.test.ComposeUiTest.onAllText(text: String) =
        onAllNodes(androidx.compose.ui.test.hasText(text), useUnmergedTree = true).fetchSemanticsNodes().filter { it.children.isEmpty() }.map { it.boundsInRoot.left.let { px -> androidx.compose.ui.unit.Dp(px / density.density) } }
}
