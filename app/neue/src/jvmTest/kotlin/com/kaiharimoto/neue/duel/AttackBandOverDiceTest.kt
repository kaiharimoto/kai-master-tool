package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toPixelMap
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.DuelVerb
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.layout.FormFactor
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The coin and the die at home reach into the band that says what an attack waits for: the band is over them, and its words are
 * drawn the same with the two thrown out onto the table (B921: at a desk they hid the line's first words).
 */
@OptIn(ExperimentalTestApi::class)
class AttackBandOverDiceTest {
    private class Host : TableHost {
        override val duel = Duels(MemoryDuelStore())
        override val cards = CardIndex.EMPTY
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

    @Test
    fun whatAnAttackWaitsForIsSaidOverTheCoinAndTheDie() = runDesktopComposeUiTest(1600, 932) {
        val h = Host()
        val d = h.duel
        d.start(DuelHeader("dice", 3, listOf(SeatSetup("One", List(40) { 900000001 })), solo = true))
        val mine = d.game!!.state.seats[0].hand.first()
        assertTrue(d.verb(mine, DuelVerb.SUMMON, seat = 0), d.problem.orEmpty())
        d.attacking = mine
        setContent {
            NuTheme(NuLook.LIGHT) {
                Box(Modifier.requiredSize(1600.dp, 932.dp)) { DuelPlayArea(h, d, d.shown!!, FormFactor.DESK, phone = false) }
            }
        }
        waitForIdle()
        assertEquals(1, onAllNodesWithText("Attacking with", substring = true).fetchSemanticsNodes().size)
        val home = words(d)
        assertTrue(home.toSet().size > 1, "the words are drawn")
        for (coin in listOf(false, true)) assertTrue(d.throwChance(0, coin), d.problem.orEmpty())
        waitForIdle()
        assertTrue(home == words(d), "something lies over the words")
    }

    /** The band's first half as it is drawn: where the words are. */
    private fun ComposeUiTest.words(d: Duels): List<Color> {
        val l = d.tableLayout!!
        val left = l.field.left.toInt() + 2
        val top = l.pile(l.bottom, PileKind.HAND)!!.top.toInt() + 1
        val pixels = onRoot().captureToImage().toPixelMap()
        return (top until top + 18).flatMap { y -> (left until left + (l.field.width / 2).toInt()).map { x -> pixels[x, y] } }
    }
}
