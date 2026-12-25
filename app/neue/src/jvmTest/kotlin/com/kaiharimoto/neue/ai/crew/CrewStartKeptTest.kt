package com.kaiharimoto.neue.ai.crew

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.ui.Modifier
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasAnyDescendant
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.flow.flow
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** B674: Start a swarm pressed as Ai begins to answer closed the dialog, began nothing, and lost what was written in it. */
@OptIn(ExperimentalTestApi::class)
class CrewStartKeptTest {
    private class Answers : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Read."), Usage(input = 10, output = 1)))
        }
    }

    /** What the button does as it is drawn now. */
    private fun ComposeUiTest.start(): () -> Boolean {
        waitForIdle()
        // The nearest around its words: the dialog and what is behind it are pressed too.
        val all = onAllNodes(hasClickAction() and (hasText("Start the swarm") or hasAnyDescendant(hasText("Start the swarm")))).fetchSemanticsNodes()
        return all.minBy { it.size.width * it.size.height }.config.getOrNull(SemanticsActions.OnClick)!!.action!!
    }

    @Test
    fun aStartThatBeganNothingKeepsItsWordsAndSaysWhy() = runComposeUiTest {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val ai = h.ai
            val conn = AiConnection("crew-start", "anthropic", model = "claude-opus-5-5")
            ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to Answers()
            h.neue.update(persist = false) { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) }
            ai.wizardOpen = false
            ai.crewProposal = CrewProposal(BRIEF, RunProfile.LOOK_ONLY)
            ai.crewStartOpen = true
            setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.width(1200.dp).height(1000.dp)) { CrewStartDialog(ai) } } }
            waitUntil(timeoutMillis = 20_000) { ai.crews.here }
            val was = ai.session?.id
            // Drawn before Ai answers, pressed after.
            val pressed = start()
            runOnIdle { ai.running = true; pressed() }
            waitForIdle()
            assertTrue(ai.crewStartOpen, "the dialog stays")
            assertEquals(was, ai.session?.id, "nothing began")
            onNodeWithText(BRIEF).assertExists()
            onNodeWithText("It has not started", substring = true).assertExists()
            // The answer over, the same words start it.
            runOnIdle { ai.running = false }
            val again = start()
            runOnIdle { again() }
            waitForIdle()
            assertFalse(ai.crewStartOpen)
            assertNull(ai.crewProposal)
            assertTrue(ai.session?.id != null && ai.session?.id != was)
        } finally {
            scope.cancel()
        }
    }

    private companion object {
        const val BRIEF = "Look at the made-up deck."
    }
}
