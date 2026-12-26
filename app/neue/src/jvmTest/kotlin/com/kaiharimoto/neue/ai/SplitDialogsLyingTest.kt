package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.hasScrollAction
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.course.CourseMonitor
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * B1262: a dialog of two parts stacked them on a phone lying down, 360 dp high: a course study's writing had no height under what it
 * read, and Ai's brain one line of the file under its files. They stand side by side there.
 * On a phone held upright they stay one under the other, however wide it is (critic A).
 */
@OptIn(ExperimentalTestApi::class)
class SplitDialogsLyingTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    /** The height in sight of what [dialog] lists, a row at a time. */
    private fun listed(what: String, open: (NeueHolders) -> Unit, dialog: @Composable (NeueHolders) -> Unit) = runSkikoComposeUiTest(Size(640f, 360f), Density(1f)) {
        val h = TestHolders.make(scope)
        h.neue.form = FormFactor.PHONE
        h.neue.posture = Posture.WIDE
        h.neue.touchOverride = true
        open(h)
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f), LocalPhone provides true, LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { dialog(h) } }
            }
        }
        val list = SemanticsMatcher.keyIsDefined(SemanticsActions.ScrollToIndex)
        waitUntil(timeoutMillis = 5_000) { onAllNodes(list, useUnmergedTree = true).fetchSemanticsNodes().isNotEmpty() }
        // Where the title goes with what stands under it, a finger on it has moved it out of the way.
        onRoot().performTouchInput { swipe(Offset(320f, 45f), Offset(320f, 5f)) }
        waitForIdle()
        val all = onAllNodes(list, useUnmergedTree = true).fetchSemanticsNodes().maxBy { it.size.height }
        assertTrue(all.boundsInRoot.height >= 40f, "$what: ${all.boundsInRoot.height} dp in sight")
        assertTrue(all.boundsInRoot.height >= all.size.height - 1f, "$what: its foot is out of sight, ${all.boundsInRoot} of ${all.size}")
    }

    /** Whether what scrolls in [dialog] stands side by side on a phone 540 by 960 dp, held upright. */
    private fun beside(open: (NeueHolders) -> Unit, dialog: @Composable (NeueHolders) -> Unit): Boolean {
        var beside = false
        runSkikoComposeUiTest(Size(540f, 960f), Density(1f)) {
            val h = TestHolders.make(scope)
            h.neue.form = FormFactor.PHONE
            h.neue.posture = Posture.TALL
            h.neue.touchOverride = true
            open(h)
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f), LocalPhone provides true, LocalTouchFirst provides true) {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { dialog(h) } }
                }
            }
            waitUntil(timeoutMillis = 5_000) { onAllNodes(hasScrollAction(), useUnmergedTree = true).fetchSemanticsNodes().size > 1 }
            val lefts = onAllNodes(hasScrollAction(), useUnmergedTree = true).fetchSemanticsNodes().map { it.positionInRoot.x }
            beside = lefts.max() - lefts.min() > 100f
        }
        return beside
    }

    private fun studied(h: NeueHolders) {
        val m = h.ai.courses.monitor
        m.reading("Lanterns, part 3", List(60) { "Line $it of the chapter." }.joinToString("\n"), "ch. 3")
        repeat(12) { m.note("notes", "ch. $it", "A made-up note", "Made-up words. ".repeat(20)) }
        m.open = true
    }

    @Test
    fun whatAStudyWritesIsSeenBesideWhatItReads() = listed("the writing", ::studied) { h -> CourseMonitor(h.ai) }

    @Test
    fun aBrainFileIsReadBesideTheFiles() = listed("the file", { h ->
        h.ai.memoryOpen = "MEMORY.md"
    }) { h -> MemoryDialog(h.ai) }

    @Test
    fun heldUprightAStudysPartsAreStacked() = assertFalse(beside(::studied) { h -> CourseMonitor(h.ai) })

    @Test
    fun heldUprightABrainsPartsAreStacked() = assertFalse(beside({ h -> h.ai.memoryOpen = "MEMORY.md" }) { h -> MemoryDialog(h.ai) })
}
