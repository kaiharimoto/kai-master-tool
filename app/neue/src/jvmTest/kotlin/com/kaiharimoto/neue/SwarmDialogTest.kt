package com.kaiharimoto.neue

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.neue.ai.swarm.SwarmJournalDialog
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob

/**
 * The off-path review: Heavy Swarm's dialogs open in the session the switch is turned on. The holder is built after the
 * dialog first drew (it returned early then), and the journal asked open: it opens, because `swarmStarted` is state.
 */
@OptIn(ExperimentalTestApi::class)
class SwarmDialogTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @Test
    fun theJournalOpensWhenTheHolderIsBuiltAfterTheDialogFirstDrew() = runComposeUiTest {
        val h = TestHolders.make(scope)
        setContent { NuTheme(NuLook.LIGHT) { SwarmJournalDialog(h) } }
        waitForIdle()
        assertEquals(0, onAllNodes(hasText("The advisor's journal")).fetchSemanticsNodes().size)
        runOnIdle { h.swarm.journalOpen = true }
        waitForIdle()
        assertEquals(1, onAllNodes(hasText("The advisor's journal")).fetchSemanticsNodes().size)
    }
}
