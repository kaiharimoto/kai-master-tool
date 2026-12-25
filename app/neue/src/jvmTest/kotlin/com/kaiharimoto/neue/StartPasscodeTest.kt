package com.kaiharimoto.neue

import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.mastertool.core.start.StartStep
import com.kaiharimoto.neue.ai.SecretStore
import com.kaiharimoto.neue.start.StartScreen
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/**
 * The setup's Lounge step left by Next (B756): a passcode typed there is kept as "Keep this passcode" keeps it, and one that
 * cannot be is said to be too short, the step still in hand and not marked done. Nothing typed is no reason to stay.
 */
@OptIn(ExperimentalTestApi::class)
class StartPasscodeTest {
    private fun setup(steps: List<StartStep>, press: ComposeUiTest.(NeueHolders) -> Unit) = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        // The keys are one file for every test of a run: none begins with another's passcode.
        SecretStore.remove(PASSCODE)
        try {
            val h = TestHolders.make(scope)
            h.neue.startSteps = steps
            setContent { NuTheme(NuLook.LIGHT) { if (h.neue.starting) StartScreen(h) } }
            press(h)
        } finally {
            scope.cancel()
            SecretStore.remove(PASSCODE)
        }
    }

    private fun ComposeUiTest.types(text: String) = onNode(hasSetTextAction()).performTextReplacement(text)

    private fun NeueHolders.done() = neue.prefs.start.done

    @Test
    fun nextKeepsWhatIsTypedAndStaysWithTheReasonWhereItCannot() = setup(listOf(StartStep.LOUNGE, StartStep.LOOK)) { h ->
        types("lantern")
        onNodeWithText("Next").performClick()
        onNodeWithText(SHORT).assertExists()
        onNodeWithText("1 of 2").assertExists()
        assertEquals(emptyList(), h.done())
        assertFalse(h.lounge.hasPasscode)

        types("lanternfish")
        onNodeWithText(SHORT).assertDoesNotExist()
        onNodeWithText("Next").performClick()
        onNodeWithText("2 of 2").assertExists()
        assertEquals(listOf("lounge"), h.done())
        waitUntil(timeoutMillis = 20_000) { h.lounge.hasPasscode }
    }

    @Test
    fun doneKeepsItToo() = setup(listOf(StartStep.LOUNGE)) { h ->
        types("short")
        onNodeWithText("Done").performClick()
        onNodeWithText(SHORT).assertExists()
        assertEquals(true, h.neue.starting)
        types("long enough now")
        onNodeWithText("Done").performClick()
        waitUntil(timeoutMillis = 20_000) { !h.neue.starting && h.lounge.hasPasscode }
    }

    @Test
    fun withNothingTypedNextGoesOnAndSkipPutsItOff() = setup(listOf(StartStep.LOUNGE, StartStep.LOOK)) { h ->
        onNodeWithText("Next").performClick()
        onNodeWithText("2 of 2").assertExists()
        onNodeWithText("Back").performClick()
        types("short")
        onNodeWithText("Skip").performClick()
        onNodeWithText("2 of 2").assertExists()
        assertEquals(listOf("lounge"), h.done())
    }

    private companion object {
        /** What the passcode's hash is kept as (`LoungeCenter`). */
        const val PASSCODE = "lounge:passcode"
        const val SHORT = "At least 8 characters: it stands between the internet and this computer"
    }
}
