package com.kaiharimoto.neue.companion

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsNotEnabled
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performSemanticsAction
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.dp
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** The board runs against its own match. No app storage, card library, or active round is opened here. */
@OptIn(ExperimentalTestApi::class)
class MatchBoardTest {
    @Composable
    private fun Phone(match: MatchState, go: (CompanionPage) -> Unit = {}) {
        NuTheme(NuLook.LIGHT) {
            CompositionLocalProvider(LocalPhone provides true, LocalTouchFirst provides true) {
                Box(Modifier.width(360.dp)) { MatchBoard(match, go, {}) }
            }
        }
    }

    @Test
    fun keypadPreviewsBeforeApplyingToTheChosenPlayerAndUndoRestoresBothTotals() = runComposeUiTest {
        val writes = mutableListOf<CompanionSession>()
        val match = MatchState(CompanionSession()) { writes += it }
        setContent { Phone(match) }
        onNodeWithText("Opponent").performClick()
        onNodeWithText("Apply").assertIsNotEnabled()
        for (digit in listOf("2", "5", "00")) onNodeWithText(digit).performClick()
        onNodeWithText("8000 → 5500 LP", useUnmergedTree = true).assertExists()
        onNodeWithText("Add").performClick()
        onNodeWithText("8000 → 10500 LP", useUnmergedTree = true).assertExists()
        onNodeWithText("Subtract").performClick()
        runOnIdle { assertTrue(writes.isEmpty()) }
        onNodeWithText("Apply").performClick()
        runOnIdle { assertEquals(LifeTotals(8000, 5500), writes.single().totals) }
        onNodeWithText("Undo").performClick()
        runOnIdle { assertEquals(LifeTotals(), match.session.totals) }
    }

    @Test
    fun phoneFitsItsPrimaryActionsAndCustomTimeRequiresAValidConfirmation() = runComposeUiTest {
        val match = MatchState(CompanionSession()) {}
        var opened: CompanionPage? = null
        setContent { Phone(match) { opened = it } }
        for (label in listOf("Duel companion", "Standby", "More", "50:00", "Start", "Next game")) {
            val result = mutableListOf<TextLayoutResult>()
            onNodeWithText(label, useUnmergedTree = true).performSemanticsAction(SemanticsActions.GetTextLayoutResult) { it(result) }
            assertFalse(result.single().isLineEllipsized(0), label)
        }
        onNodeWithText("Time").performClick()
        onNode(hasSetTextAction()).performTextReplacement("0")
        onNodeWithText("Save").assertIsNotEnabled()
        onNode(hasSetTextAction()).performTextReplacement("32")
        runOnIdle { assertEquals(RoundTimer(), match.session.timer) }
        onNodeWithText("Save").performClick()
        onNodeWithText("32:00", useUnmergedTree = true).assertExists()
        onNodeWithText("+1 min").performClick()
        onNodeWithText("33:00", useUnmergedTree = true).assertExists()
        onNodeWithText("Standby").performClick()
        runOnIdle {
            assertEquals(CompanionPage.STANDBY, opened)
            assertEquals(RoundTimer(32, extension = 1), match.session.timer)
        }
    }
}
