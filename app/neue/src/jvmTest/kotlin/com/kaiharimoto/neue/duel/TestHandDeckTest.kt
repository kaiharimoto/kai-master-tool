package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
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

/** B189: a table for one says which deck it deals, where a duel for two says who sits there. */
@OptIn(ExperimentalTestApi::class)
class TestHandDeckTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private fun table(name: String, solo: Boolean = true, form: FormFactor = FormFactor.DESK, width: Int = 1600, looked: ComposeUiTest.(NeueHolders) -> Unit) =
        runDesktopComposeUiTest(width, 900) {
            val h = TestHolders.make(scope)
            runOnUiThread {
                h.builder.adoptDeck(Deck(main = List(40) { CardId(900_000_001) }), name)
                testHand(h, solo)
            }
            setContent {
                CompositionLocalProvider(LocalDensity provides Density(1f)) {
                    NuTheme(NuLook.LIGHT) {
                        Box(Modifier.requiredSize(width.dp, 900.dp)) {
                            h.duel.game?.let { DuelPlayArea(NeueTableHost(h), h.duel, it, form, phone = form == FormFactor.PHONE) }
                        }
                    }
                }
            }
            waitForIdle()
            looked(h)
        }

    private fun ComposeUiTest.nodes(words: String) = onAllNodesWithText(words, useUnmergedTree = true).fetchSemanticsNodes()

    @Test
    fun aTestHandSaysWhichDeckItDeals() = table("Paper Comet") {
        assertEquals(1, nodes("Paper Comet").size)
        assertEquals(0, nodes("Player 1").size)
    }

    @Test
    fun aDuelForTwoSaysWhoSitsThere() = table("Paper Comet", solo = false) {
        assertTrue(nodes("Player 1").isNotEmpty() && nodes("Player 2").isNotEmpty())
        assertEquals(0, nodes("Paper Comet").size)
    }

    @Test
    fun aDeckWithNoNameLeavesTheSeats() = table(" ") { assertEquals(1, nodes("Player 1").size) }

    /** Its name goes on under itself where a phone has no room for it beside the table, and is never cut by the window's edge. */
    @Test
    fun aLongDecksNameStaysInTheWindow() = table("Radiant Lantern Midrange for Sunday", form = FormFactor.PHONE, width = 411) {
        val name = nodes("Radiant Lantern Midrange for Sunday").single().boundsInRoot
        val points = nodes("8000").single().boundsInRoot
        assertTrue(name.right <= 411f && name.height > 32f, "$name")
        assertTrue(name.top >= points.bottom - 1f, "$name under $points")
    }
}
