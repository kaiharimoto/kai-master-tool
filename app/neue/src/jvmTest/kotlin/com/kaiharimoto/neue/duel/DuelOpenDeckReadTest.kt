package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.DuelPrefs
import com.kaiharimoto.mastertool.core.duel.PileKind
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.kit.MenuSpec
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals

/**
 * One's own Deck laid open is read card by card, in the panel and by the keys' tag, as its faces are drawn on the table (B920:
 * the panel said "A face-down card" of each). Closed, the same card says nothing; the other seat's says nothing open or closed.
 */
@OptIn(ExperimentalTestApi::class)
class DuelOpenDeckReadTest {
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

    private val near = setOf(0)

    private fun table() = Host().also {
        it.duel.start(DuelHeader("open", 3, listOf(SeatSetup("One", List(40) { MINE }), SeatSetup("Two", List(40) { THEIRS }))))
    }

    /** What the panel and the keys' tag say of the third card of [seat]'s Deck, with the Deck of [open] laid open. */
    private fun reads(seat: Int, open: Int?, never: Boolean = false, says: (panel: Boolean, tag: String) -> Unit) = runComposeUiTest {
        val h = if (never) Host().also { it.duel.start(DuelHeader("open", 3, listOf(SeatSetup("One", List(40) { 0 }), SeatSetup("Two", List(40) { 0 })))) } else table()
        val d = h.duel
        val uid = d.game!!.state.seats[seat].deck[2]
        d.inspected = uid
        open?.let { d.openPile(it, PileKind.DECK) }
        setContent { NuTheme(NuLook.LIGHT) { Box(Modifier.requiredSize(320.dp, 700.dp)) { DuelInspector(h, d, d.game!!, near) } } }
        waitForIdle()
        says(count("#$MINE") + count("#$THEIRS") > 0 && count(SHUT) == 0, focusName(d.game!!.state, uid, near, d.strip, d.catalog))
    }

    private fun ComposeUiTest.count(words: String) = onAllNodesWithText(words).fetchSemanticsNodes().size

    @Test
    fun onesOwnOpenDeckIsRead() = reads(0, open = 0) { panel, tag -> assertEquals(true to "#$MINE", panel to tag) }

    @Test
    fun closedItIsNot() = reads(0, open = null) { panel, tag -> assertEquals(false to "face-down", panel to tag) }

    @Test
    fun theOthersIsNotOpenOrClosed() = listOf(null, 0, 1).forEach { open ->
        reads(1, open) { panel, tag -> assertEquals(false to "face-down", panel to tag, "open: $open") }
    }

    @Test
    fun aCardThisTableWasNeverToldIsNot() = reads(0, open = 0, never = true) { panel, tag -> assertEquals(false to "face-down", panel to tag) }

    private companion object {
        const val MINE = 900000001
        const val THEIRS = 900000002
        const val SHUT = "A face-down card"
    }
}
