package com.kaiharimoto.neue.ai.crew

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel

/** B1195: the comma of "2,50" was let go of as it was typed, and the budget was 250 dollars. */
@OptIn(ExperimentalTestApi::class)
class SwarmBudgetTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun whatIsTypedStaysAndWhatItComesToIsSaid() = runComposeUiTest {
        val h = TestHolders.make(scope)
        h.ai.crewProposal = CrewProposal("Read the newest lists.", "look-only", dollars = 2.0)
        h.ai.crewStartOpen = true
        setContent { NuTheme(NuLook.LIGHT) { CrewStartDialog(h.ai) } }
        waitForIdle()
        fun said(words: String) = onAllNodes(hasText(words) and !hasSetTextAction()).fetchSemanticsNodes().size
        assertEquals(1, said("$2.00"))
        onNode(hasSetTextAction() and hasText("2.00")).performTextReplacement("2,50")
        waitForIdle()
        assertEquals(1, onAllNodes(hasSetTextAction() and hasText("2,50")).fetchSemanticsNodes().size)
        assertEquals(1, said("$2.50"))
        onNode(hasSetTextAction() and hasText("2,50")).performTextReplacement("12,3456")
        waitForIdle()
        assertEquals(0, said("$2.50") + said("$123,456.00"))
    }

    /** A field that sorts a sum's characters itself reads it by another rule than `Dollars`. */
    @Test
    fun noFieldForASumLetsGoOfWhatIsTyped() {
        val own = Regex("""isDigit\(\) \|\| \w+ == '\.'""")
        val found = File("src").walk().filter { it.extension == "kt" && "Test" !in it.path && own.containsMatchIn(it.readText()) }
        assertEquals(emptyList(), found.map(File::getName).toList())
    }
}
