package com.kaiharimoto.neue.builder

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.kit.LocalPhone
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertTrue

/**
 * B1059: on a phone lying down the pool's own lines took all of its height, at 360 dp with ordinary letters and past it with
 * larger ones, and it had no card to add. A row of cards stays, and the lines scroll over it.
 */
@OptIn(ExperimentalTestApi::class)
class PoolLyingTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    @Test
    fun aRowOfThePoolsCardsStaysAndItsLinesScrollOverIt() {
        for ((size, letters) in listOf(Size(640f, 308f) to 1f, Size(640f, 360f) to 1f, Size(800f, 360f) to 1.3f, Size(800f, 360f) to 2f, Size(640f, 308f) to 2.6f)) runSkikoComposeUiTest(size, Density(1f, letters)) {
            mainClock.autoAdvance = false
            val at = "${size.width} by ${size.height}, letters $letters"
            val h = TestHolders.make(scope)
            h.neue.form = FormFactor.PHONE
            h.neue.posture = Posture.WIDE
            h.neue.touchOverride = true
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides true, LocalTouchFirst provides true) {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.fillMaxSize().background(Nu.colors.paper)) { BuilderPage(h.builder, h.neue, h.drag, {}) }
                    }
                }
            }
            mainClock.advanceTimeBy(2_000)
            waitForIdle()
            val names = h.builder.results.map { it.name }.toSet()
            assertTrue(names.isNotEmpty(), "the pool has cards, $at")
            // The deck has none, so these are the pool's.
            val cards = onAllNodes(SemanticsMatcher("a card") { node -> node.config.getOrNull(SemanticsProperties.ContentDescription)?.any { it in names } == true })
            fun row() = cards.fetchSemanticsNodes().maxOfOrNull { it.boundsInRoot.height } ?: 0f
            assertTrue(row() >= 48f, "${row()} dp of a card, $at")
            val search = onNodeWithText("Search ${h.builder.index.size}", substring = true, useUnmergedTree = true).fetchSemanticsNode().boundsInRoot.center
            for (words in listOf("Advanced", "Side")) {
                fun whole(): Boolean {
                    val line = onNodeWithText(words, substring = true, useUnmergedTree = true).fetchSemanticsNode()
                    // Its own line high, and all of it in sight.
                    return line.size.height >= 16 * letters && line.boundsInRoot.height >= line.size.height - 1f
                }
                // A finger on the search, drawn up a little at a time.
                repeat(12) {
                    if (whole()) return@repeat
                    onAllNodes(isRoot()).onFirst().performTouchInput { swipe(search, search - Offset(0f, 40f), 200) }
                    mainClock.advanceTimeBy(700)
                    waitForIdle()
                }
                assertTrue(whole(), "$words is out of reach, $at")
                assertTrue(row() >= 48f, "${row()} dp of a card by $words, $at")
            }
        }
    }
}
