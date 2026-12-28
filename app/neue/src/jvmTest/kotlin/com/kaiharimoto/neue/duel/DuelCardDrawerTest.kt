package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.click
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.test.swipe
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.kit.LocalTouchFirst
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/** A card read on a phone held upright: the drawer over the table. */
@OptIn(ExperimentalTestApi::class)
class DuelCardDrawerTest {
    private class Host : TableHost {
        override val duel = Duels(MemoryDuelStore())
        override val cards = CardIndex.build(listOf(Card(id = CardId(CODE), name = "Made-up Reader", type = "Spell Card", frameType = "spell", description = LONG)))
        override val duelPrefs = DuelPrefs()
        override val foil = "off"
        override fun updateDuelPrefs(change: (DuelPrefs) -> DuelPrefs) = Unit
        override fun note(text: String) = Unit
        override fun menu(spec: MenuSpec) = Unit
        override val keysHere = true
        override val ai: TableAi? = null
        override val voice: TableVoice? = null
        override val cardExtra: (@Composable (Card) -> Unit)? = null
    }

    /** B1033: a long text ran past the drawer's foot, and nothing scrolled. B1034: *Read it* left the card's menu open behind it. */
    @Test
    fun aLongCardIsReadToItsEndAndItsMenuIsPutAway() = runDesktopComposeUiTest(360, 700) {
        val h = Host()
        h.duel.start(DuelHeader("read", 3, listOf(SeatSetup("One", List(40) { CODE }), SeatSetup("Two", List(40) { CODE }))))
        h.duel.inspected = h.duel.game!!.state.seats[0].hand[0]
        h.duel.verbStrip = true
        setContent {
            CompositionLocalProvider(LocalDensity provides Density(1f), LocalTouchFirst provides true) {
                NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(360.dp, 700.dp)) { h.duel.game?.let { DuelPlayArea(h, h.duel, it, FormFactor.PHONE, phone = true) } } }
            }
        }
        waitForIdle()
        onNodeWithText("Read it").performTouchInput { click() }
        waitForIdle()
        assertEquals("card", h.duel.drawer)
        assertFalse(h.duel.verbStrip)
        fun foot() = onNodeWithText(LONG).fetchSemanticsNode().let { it.positionInRoot.y + it.size.height }
        assertTrue(foot() > 700f, "${foot()}")
        repeat(6) {
            onRoot().performTouchInput { swipe(Offset(250f, 650f), Offset(250f, 200f), 100) }
            waitForIdle()
        }
        assertTrue(foot() <= 700f, "${foot()}")
    }

    private companion object {
        const val CODE = 900_000_001
        val LONG = "One more sentence of a long card. ".repeat(40) + "The end."
    }
}
