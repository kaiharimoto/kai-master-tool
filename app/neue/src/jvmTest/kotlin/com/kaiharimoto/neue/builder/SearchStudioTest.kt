package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredWidth
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsFocused
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasImeAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performImeAction
import androidx.compose.ui.test.performKeyInput
import androidx.compose.ui.test.performMouseInput
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.Studio
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

@OptIn(ExperimentalTestApi::class)
class SearchStudioTest {
    @Test
    fun desktopKeepsThePickedCardWhileThePointerReadsAcrossTheIndex() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            h.neue.studio = Studio()
            setContent {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.requiredWidth(900.dp)) { SearchStudio(h.builder, h.neue) }
                }
            }
            val trap = hasText("Infinite Impermanence") and hasClickAction()
            val extra = hasText("Accesscode Talker") and hasClickAction()
            waitUntil(timeoutMillis = 5_000) { onAllNodes(trap).fetchSemanticsNodes().isNotEmpty() }
            onNode(trap).performClick()
            onNode(extra).performMouseInput { moveTo(center) }
            onNodeWithText("Add to main deck").performClick()
            runOnIdle {
                assertEquals(listOf(10045474), h.builder.deck.main.map { it.value })
                assertTrue(h.builder.deck.extra.isEmpty())
            }
            onNodeWithText("Trap").performClick()
            val search = onNode(hasImeAction(ImeAction.Search))
            search.performClick()
            search.performTextReplacement("accesscode")
            search.performImeAction()
            waitUntil(timeoutMillis = 5_000) { onAllNodes(hasText("No matches.")).fetchSemanticsNodes().isNotEmpty() }
            runOnIdle { assertTrue(h.builder.deck.extra.isEmpty()) }
        } finally {
            scope.cancel()
        }
    }

    @Test
    fun submitSelectsTheLatestMatchAndOnlyNamedActionsChangeTheDeckOrList() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val id = h.neue.newList("Candidates")
            h.neue.studio = Studio(listId = id)
            setContent {
                NuTheme(NuLook.LIGHT) {
                    Box(Modifier.width(420.dp)) { SearchStudio(h.builder, h.neue) }
                }
            }
            val search = onNode(hasImeAction(ImeAction.Search))
            val oldMatch = hasText("Ash Blossom & Joyous Spring") and hasClickAction()
            val newMatch = hasText("Accesscode Talker") and hasClickAction()
            search.performClick()
            search.performTextReplacement("ash")
            waitUntil(timeoutMillis = 5_000) { onAllNodes(oldMatch).fetchSemanticsNodes().isNotEmpty() }

            search.performTextReplacement("accesscode")
            search.performKeyInput { keyDown(Key.Enter) }
            waitUntil(timeoutMillis = 5_000) { onAllNodes(newMatch).fetchSemanticsNodes().isNotEmpty() }
            onNode(newMatch).assertIsFocused()
            onNode(newMatch).performKeyInput { keyUp(Key.Enter) }
            onNode(newMatch).assertIsFocused()
            runOnIdle {
                assertTrue(h.neue.list(id)!!.ids.isEmpty())
                assertTrue(h.builder.deck.extra.isEmpty())
            }
            onNode(newMatch).performClick()
            onNodeWithText("Add to extra deck").performClick()
            onNodeWithText("Put on Candidates").performClick()
            runOnIdle {
                assertEquals(listOf(86066372), h.neue.list(id)!!.ids)
                assertEquals(listOf(86066372), h.builder.deck.extra.map { it.value })
            }
            onNodeWithText("Results").performClick()
            search.performClick()
            search.performTextReplacement("ash")
            search.performImeAction()
            waitUntil(timeoutMillis = 5_000) { onAllNodes(oldMatch).fetchSemanticsNodes().isNotEmpty() }
            onNode(oldMatch).assertIsFocused()
            onNode(oldMatch).performClick()
            onNodeWithText("Add to side").performClick()
            runOnIdle {
                assertEquals(listOf(86066372), h.neue.list(id)!!.ids)
                assertEquals(listOf(14558127), h.builder.deck.side.map { it.value })
                assertTrue(h.builder.deck.main.isEmpty())
            }
            onNodeWithText("Results").performClick()
            search.performClick()
            search.performTextReplacement("definitely absent")
            search.performImeAction()
            waitUntil(timeoutMillis = 5_000) { onAllNodes(hasText("No matches.")).fetchSemanticsNodes().isNotEmpty() }
            runOnIdle { assertEquals(1, h.builder.deck.side.size) }
        } finally {
            scope.cancel()
        }
    }
}
