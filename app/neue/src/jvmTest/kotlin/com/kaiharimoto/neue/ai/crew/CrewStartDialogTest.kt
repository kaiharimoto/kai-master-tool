package com.kaiharimoto.neue.ai.crew

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performTextInput
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.crew.CrewForm
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** B674. Ai beginning to answer between the last frame and the press closed the dialog, started nothing and lost the brief. */
@OptIn(ExperimentalTestApi::class)
class CrewStartDialogTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    /** Overnight says that it goes on to the end of its minutes without asking; the others that they ask once. */
    @Test
    fun overnightSaysThatItDoesNotAsk() = runDesktopComposeUiTest(1200, 1200) {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) }
        h.ai.crewStartOpen = true
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(1200.dp, 1200.dp)) { CrewStartDialog(h.ai) } }
            }
        }
        for (id in CrewForm.OFFERED) {
            waitForIdle()
            onAllNodes(hasText(presetName(id)) and hasClickAction()).onFirst().fetchSemanticsNode().config[SemanticsActions.OnClick].action!!.let { runOnIdle { it() } }
            waitForIdle()
            val alone = if (id == RunProfile.OVERNIGHT) 1 else 0
            // It begins on a night's time and not on the others' half hour (B1399).
            assertEquals(1, onAllNodes(hasSetTextAction() and hasText(if (alone == 1) "480" else "30")).fetchSemanticsNodes().size, "$id's minutes")
            assertEquals(alone, onAllNodes(hasText("to the end of its minutes without asking you", substring = true)).fetchSemanticsNodes().size, id)
            assertEquals(1 - alone, onAllNodes(hasText("you are asked once", substring = true)).fetchSemanticsNodes().size, id)
        }
    }

    @Test
    fun aSwarmThatCouldNotStartLeavesTheDialogAndTheBrief() = runDesktopComposeUiTest(1200, 1200) {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, connections = listOf(conn), active = conn.id)) }
        h.ai.crewStartOpen = true
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(1200.dp, 1200.dp)) { CrewStartDialog(h.ai) } }
            }
        }
        waitForIdle()
        onAllNodes(hasSetTextAction()).onFirst().performTextInput("Read what I wrote")
        waitForIdle()
        val start = onAllNodes(hasText("Start the swarm") and hasClickAction(), useUnmergedTree = false).onFirst()
            .fetchSemanticsNode().config[SemanticsActions.OnClick].action!!
        runOnIdle {
            h.ai.running = true
            start()
        }
        waitForIdle()
        assertTrue(h.ai.crewStartOpen)
        assertEquals(1, onAllNodes(hasText("Read what I wrote")).fetchSemanticsNodes().size)
        assertEquals(1, onAllNodes(hasText("Wait for the answer under way."), useUnmergedTree = true).fetchSemanticsNodes().size, "and it says why")
        assertEquals(null, h.ai.session?.takeIf { it.turns.isNotEmpty() })
        h.ai.running = false
    }
}
