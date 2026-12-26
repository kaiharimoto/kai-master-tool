package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.SemanticsMatcher
import androidx.compose.ui.test.runSkikoComposeUiTest
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.unit.Density
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.layout.Posture
import com.kaiharimoto.neue.TestHolders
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
import kotlin.test.assertTrue

/** B1257: in a duel for two on a phone lying down, End turn was cut in half, and the phase now was not named. */
@OptIn(ExperimentalTestApi::class)
class PhasesLyingTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    /** The page on windows of 640, 800, 844 and 915 dp, less the bar over it and the strip beside it. */
    @Test
    fun endTurnAndThePhaseNowAreWhole() {
        for (size in listOf(Size(584f, 304f), Size(744f, 304f), Size(788f, 334f), Size(859f, 356f))) for (letters in listOf(1f, 1.3f, 2f)) {
            runSkikoComposeUiTest(size, Density(1f)) {
                mainClock.autoAdvance = false
                val h = TestHolders.make(scope)
                runOnUiThread {
                    h.neue.form = FormFactor.PHONE
                    h.neue.posture = Posture.WIDE
                    h.neue.touchOverride = true
                    h.neue.update(persist = false) { it.copy(duel = it.duel.copy(openingRoll = false)) }
                    h.duel.openingRoll = false
                    h.duel.start(DuelHeader("u1", 3, listOf(SeatSetup("Sam", List(40) { 1 }), SeatSetup("Far", List(40) { 2 }))))
                }
                setContent {
                    CompositionLocalProvider(LocalDensity provides Density(1f, letters), LocalPhone provides true, LocalTouchFirst provides true) {
                        NuTheme(NuLook.LIGHT) { Box(Modifier.fillMaxSize()) { DuelPage(h) } }
                    }
                }
                repeat(10) { mainClock.advanceTimeBy(100); waitForIdle() }
                val now = h.duel.game!!.state.phase.label + "…"
                for (words in listOf("End turn", now)) {
                    val node = onAllNodes(SemanticsMatcher(words) { n -> n.config.getOrNull(SemanticsProperties.Text)?.any { it.text == words } == true }, useUnmergedTree = true)
                        .fetchSemanticsNodes().filter { it.size.height > 0 && it.positionInRoot.x > size.width / 2 }.let { all -> assertTrue(all.size == 1, "$words, $size, $letters: ${all.map { it.boundsInRoot }}"); all.single() }
                    val at = "$words, $size, letters $letters"
                    val laid = mutableListOf<TextLayoutResult>()
                    node.config[SemanticsActions.GetTextLayoutResult].action!!(laid)
                    val tall = laid.single().multiParagraph.height
                    assertTrue(tall >= 19f && node.size.height >= tall - 1f, "$at: ${node.size.height} of $tall high")
                    assertTrue(node.positionInRoot.x + laid.single().multiParagraph.maxIntrinsicWidth <= size.width + 1f, "$at: past the window's edge")
                    val press = generateSequence<SemanticsNode>(node) { it.parent }.first { SemanticsActions.OnClick in it.config }
                    val box = press.boundsInRoot
                    assertTrue(box.height >= maxOf(20f, tall - 1f) && box.width >= 48f, "$at: pressed at $box, $tall high")
                    assertTrue(node.positionInRoot.y >= box.top - 1f && node.positionInRoot.y + tall <= box.bottom + 1f, "$at: its words leave its box")
                }
            }
        }
    }
}
