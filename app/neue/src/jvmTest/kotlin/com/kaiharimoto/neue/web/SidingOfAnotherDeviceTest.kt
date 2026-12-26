package com.kaiharimoto.neue.web

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.data.StoredDeck
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidingCodec
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.pages.SidingPage
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.jsonObject
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull

/** B333: the Siding page open while another device's plans come goes on from those, and its next edit leaves them be. */
@OptIn(ExperimentalTestApi::class)
class SidingOfAnotherDeviceTest {
    /** The first matchup removed, another device's plans come, and the note's Undo pressed: what stands then. */
    private fun undone(h: NeueHolders, kept: (DeckSiding) -> StoredDeck, plans: () -> DeckSiding): List<String> {
        runComposeUiTest {
            setContent {
                NuTheme(NuLook.LIGHT) { Box(Modifier.size(1600.dp, 1000.dp)) { SidingPage(h.webs, h.builder, h.neue, 0, onSave = {}) } }
            }
            waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Remove").fetchSemanticsNodes().isNotEmpty() }
            onAllNodesWithText("Remove")[0].performClick()
            waitUntil(timeoutMillis = 10_000) { plans().matchups.map { it.name } == listOf("Marsh") }
            val came = kept(DeckSiding(plans().matchups + Matchup(id = "r", name = "Reed")))
            runOnIdle { h.webs.came(came) }
            runOnIdle { assertNotNull(h.neue.note).onAction() }
            waitUntil(timeoutMillis = 10_000) { plans().matchups.any { it.name == "Lantern" } }
        }
        return plans().matchups.map { it.name }
    }

    /** B1096: the last plan of a deck that still has the old tool's is taken out in the library, and on the builder where it is open. */
    @Test
    fun theLastPlanTakenOutStaysOut() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val old = Json.parseToJsonElement("""{"sidingPatterns":{"Marsh":{"out":["900000001"],"in":["900000002"]}}}""").jsonObject
            runBlocking {
                h.deps.deckRepository.save("fox", "Fox", Deck(main = List(3) { CardId(900000001) }), old)
                h.builder.load("fox")
                withTimeout(10_000) { while (h.builder.deckId != "fox") delay(10) }
                assertEquals(listOf("Marsh"), SidingCodec.read(h.builder.extendedNow()).matchups.map { it.name })
                h.webs.saveSiding("fox", DeckSiding.EMPTY, h.builder)
                assertEquals(DeckSiding.EMPTY, SidingCodec.read(h.builder.extendedNow()))
                withTimeout(10_000) { while (SidingCodec.read(h.deps.deckRepository.byId("fox")?.extended) != DeckSiding.EMPTY) delay(10) }
                assertEquals(old["sidingPatterns"], h.deps.deckRepository.byId("fox")?.extended?.get("sidingPatterns"))
            }
        } finally {
            scope.cancel()
        }
    }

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
            assertEquals(listOf("Lantern", "Marsh", "Reed"), undone(h, ::kept, ::plans))
        } finally {
            scope.cancel()
        }
    }

    /** B770: the page stayed on the matchup another device had taken away, and a note written there made one with no name. */
    @Test
    fun theMatchupInViewTakenAwayElsewhereLeavesThePageOnAnother() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope)
            val deck = Deck(main = List(3) { CardId(900000001) }, side = List(3) { CardId(900000002) })
            fun kept(vararg names: String) = runBlocking { h.deps.deckRepository.save("fox", "Fox", deck, SidingCodec.write(null, DeckSiding(names.map { Matchup(id = it, name = it) }))) }
            fun plans() = runBlocking { SidingCodec.read(h.deps.deckRepository.byId("fox")?.extended) }.matchups
            kept("Lantern", "Marsh")
            runComposeUiTest {
                waitUntil(timeoutMillis = 10_000) { h.webs.loaded }
                h.webs.side("fox")
                setContent {
                    NuTheme(NuLook.LIGHT) { Box(Modifier.size(1600.dp, 1000.dp)) { SidingPage(h.webs, h.builder, h.neue, 0, onSave = {}) } }
                }
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Marsh").fetchSemanticsNodes().isNotEmpty() }
                onAllNodesWithText("Marsh")[0].performClick()
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("vs Marsh").fetchSemanticsNodes().isNotEmpty() }
                val came = kept("Lantern")
                runOnIdle { h.webs.came(came) }
                waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Marsh").fetchSemanticsNodes().isEmpty() }
                onAllNodes(hasSetTextAction())[0].performTextReplacement("Side the reeds")
                waitUntil(timeoutMillis = 10_000) { plans().any { it.note == "Side the reeds" } }
            }
            assertEquals(listOf("Lantern" to "Side the reeds"), plans().map { it.name to it.note })
        } finally {
            scope.cancel()
        }
    }

    /** A web's deck copied out took the plans the page had last read, and not those Ai had written since (B938). */
    @Test
    fun aDeckCopiedOutTakesItsPlansAsTheyAre() {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Unconfined)
        try {
            val h = TestHolders.make(scope, library = Dispatchers.Unconfined)
            val deck = Deck(main = List(3) { CardId(900000001) })
            val shown = runBlocking { h.deps.deckRepository.save("fox", "Fox", deck, null) }
            h.webs.saveSiding("fox", DeckSiding(listOf(Matchup(id = "m", name = "Lantern"))), h.builder)
            var copy: String? = null
            h.webs.copyToLibrary(shown) { copy = it }
            val plans = SidingCodec.read(runBlocking { h.deps.deckRepository.byId(assertNotNull(copy)) }?.extended)
            assertEquals(listOf("Lantern"), plans.matchups.map { it.name })
        } finally {
            scope.cancel()
        }
    }
}
