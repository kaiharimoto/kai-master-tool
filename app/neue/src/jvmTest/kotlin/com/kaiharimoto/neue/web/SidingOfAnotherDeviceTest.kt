package com.kaiharimoto.neue.web

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.pages.SidingPage
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** B333: the Siding page open while another device's plans come goes on from those, and its next edit leaves them be. */
@OptIn(ExperimentalTestApi::class)
class SidingOfAnotherDeviceTest {
    @Test
    fun anEditAfterAnotherDevicesPlansCameKeepsThem() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val deck = Deck(main = List(3) { CardId(900000001) }, side = List(3) { CardId(900000002) })
            fun kept(siding: DeckSiding) = runBlocking { h.deps.deckRepository.save("fox", "Fox", deck, SidingCodec.write(null, siding)) }
            fun plans() = runBlocking { SidingCodec.read(h.deps.deckRepository.byId("fox")?.extended) }
            val mine = Matchup(id = "m", name = "Lantern")
            kept(DeckSiding(listOf(mine)))
            runComposeUiTest {
                waitUntil(timeoutMillis = 10_000) { h.webs.loaded }
                h.webs.side("fox")
                setContent {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.size(1600.dp, 1000.dp)) { SidingPage(h.webs, h.builder, h.neue, 0, onSave = {}) } }
                }
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Lantern").fetchSemanticsNodes().isNotEmpty() }
                val came = kept(DeckSiding(listOf(mine, Matchup(id = "n", name = "Marsh"))))
                runOnIdle { h.webs.came(came) }
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Marsh").fetchSemanticsNodes().isNotEmpty() }
                onAllNodes(hasSetTextAction())[0].performTextReplacement("Side the reeds")
                waitUntil(timeoutMillis = 10_000) { plans().matchups.any { m -> "Side the reeds" in listOf(m.note, m.first.note, m.second.note) } }
            }
            assertEquals(listOf("Lantern", "Marsh"), plans().matchups.map { it.name })
        } finally {
            scope.cancel()
        }
    }
}
