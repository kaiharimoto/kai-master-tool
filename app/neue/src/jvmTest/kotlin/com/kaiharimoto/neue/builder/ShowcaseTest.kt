package com.kaiharimoto.neue.builder

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * A card shown full screen, its art alone (B880): the card is drawn several times the window's size so that its art covers it.
 * Held to the window's size it stood above the window, and on a desk nothing of it was seen.
 */
@OptIn(ExperimentalTestApi::class)
class ShowcaseTest {
    /** How many of a grid of the window's points have nothing of the card on them, its art alone shown. */
    private fun bare(width: Int, height: Int): Int {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        var bare = 0
        try {
            val card = Card(CardId(900_000_001), "Made-up Starter", "Effect Monster", "effect", "")
            val h = TestHolders.make(scope, cards = listOf(card))
            h.neue.showcase = card
            runDesktopComposeUiTest(width, height) {
                setContent {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.size(width.dp, height.dp)) { Showcase(h.builder, h.neue) } }
                }
                waitForIdle()
                onNodeWithText("Art").performClick()
                waitForIdle()
                // It stands in the other look, on that look's paper.
                val paper = NuColors.of(NuLook.DARK, false).paper
                val pixels = onRoot().captureToImage().toPixelMap()
                for (i in 1..9) for (j in 1..9) if (pixels[width * i / 10, height * j / 10] == paper) bare++
            }
        } finally {
            scope.cancel()
        }
        return bare
    }

    @Test
    fun itsArtAloneCoversADesksWindow() = assertEquals(0, bare(1600, 900))

    @Test
    fun itsArtAloneCoversAPhonesUprightAndLyingDown() = assertEquals(listOf(0, 0), listOf(bare(400, 860), bare(860, 400)))
}
