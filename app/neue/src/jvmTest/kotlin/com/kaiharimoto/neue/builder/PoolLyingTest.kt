package com.kaiharimoto.neue.builder

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isRoot
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.performTextInput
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
        // The page's own height: a phone's, less its bar.
        for ((size, letters) in listOf(Size(640f, 260f) to 1f, Size(640f, 312f) to 1f, Size(800f, 312f) to 1.3f, Size(800f, 312f) to 2f, Size(640f, 260f) to 2.6f)) runSkikoComposeUiTest(size, Density(1f, letters)) {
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
            val field = SemanticsMatcher.keyIsDefined(SemanticsActions.SetText)
            val (own, box) = onAllNodes(field).fetchSemanticsNodes().first { search in it.boundsInRoot }.let { it.id to it.boundsInRoot }
            // The paper at the end of the lines: a finger here is a mouse to the desk's tips, which come out over a word and stay.
            val from = Offset(box.right - 10f, search.y)
            for (words in listOf("Advanced", "Side")) {
                fun whole(): Boolean {
                    val line = onNodeWithText(words, substring = true, useUnmergedTree = true).fetchSemanticsNode()
                    // Its own line high, and all of it in sight.
                    return line.size.height >= 16 * letters && line.boundsInRoot.height >= line.size.height - 1f
                }
                // A finger, drawn up a little at a time.
                repeat(30) {
                    if (whole()) return@repeat
                    onAllNodes(isRoot()).onFirst().performTouchInput { swipe(from, from - Offset(0f, 40f), 200) }
                    mainClock.advanceTimeBy(700)
                    waitForIdle()
                }
                assertTrue(whole(), "$words is out of reach, $at")
                assertTrue(row() >= 48f, "${row()} dp of a card by $words, $at")
            }
            fun rest() {
                mainClock.advanceTimeBy(700)
                waitForIdle()
            }
            fun away() = repeat(6) {
                onAllNodes(isRoot()).onFirst().performTouchInput { swipe(from, from - Offset(0f, 40f), 200) }
                rest()
            }
            // Asked for, and typed in from wherever the lines stand, the search is in sight.
            fun sought() = onAllNodes(field).fetchSemanticsNodes().first { it.id == own }.let { it.boundsInRoot.height / it.size.height }
            away()
            assertTrue(sought() < 0.7f, "${sought()} of the search is still there, $at")
            runOnUiThread { h.neue.focusSearch() }
            rest()
            assertTrue(sought() >= 0.95f, "${sought()} of the search, asked for, $at")
            away()
            assertTrue(sought() < 0.7f, "it stays where a finger puts it, $at")
            onNode(SemanticsMatcher("the search") { it.id == own }).performTextInput("a")
            rest()
            assertTrue(sought() >= 0.95f, "${sought()} of the search, typed in, $at")

            // And the filters come into sight as they open, over the same row.
            runOnUiThread { h.neue.update { it.copy(filtersOpen = true) } }
            rest()
            val first = onAllNodes(hasText("Order"), useUnmergedTree = true).fetchSemanticsNodes().maxOfOrNull { it.boundsInRoot.height } ?: 0f
            assertTrue(first >= 16f, "$first dp of the filters, $at")
            assertTrue(row() >= 48f, "${row()} dp of a card by the filters, $at")
        }
    }
}
