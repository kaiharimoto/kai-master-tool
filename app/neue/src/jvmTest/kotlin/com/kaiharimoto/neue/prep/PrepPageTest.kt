package com.kaiharimoto.neue.prep

import kotlin.test.assertTrue
import kotlinx.serialization.json.JsonObject
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.model.Card
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.test.ComposeUiTest
import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.hasSetTextAction
import androidx.compose.ui.test.onAllNodesWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.performTextReplacement
import androidx.compose.ui.test.runDesktopComposeUiTest
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prep.PrepDoc
import com.kaiharimoto.mastertool.core.prep.PrepEvent
import com.kaiharimoto.mastertool.core.prep.TestGame
import com.kaiharimoto.mastertool.core.siding.DeckSiding
import com.kaiharimoto.mastertool.core.siding.Matchup
import com.kaiharimoto.mastertool.core.siding.SidePlan
import com.kaiharimoto.mastertool.core.web.DeckWeb
import com.kaiharimoto.mastertool.core.web.WebEntry
import com.kaiharimoto.mastertool.core.web.WebLibrary
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.effects.LocalEffectsHolders
import com.kaiharimoto.neue.theme.NuLook
import com.kaiharimoto.neue.theme.NuTheme
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking

/** Prep's page while something changes under it, or is typed in it, a letter at a time. */
@OptIn(ExperimentalTestApi::class)
class PrepPageTest {
    private val lantern = CardId(900_000_001)
    private val reed = CardId(900_000_002)

    private fun prepared(tab: PrepTab, cards: List<Card>? = null, does: ComposeUiTest.(NeueHolders) -> Unit) {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
        try {
            val h = TestHolders.make(scope, cards = cards) { library, prefs ->
                library.save("prep-fox", "Fox", Deck(main = List(3) { lantern }, side = List(3) { reed }), null)
                library.save("prep-owl", "Owl", Deck(main = List(3) { reed }), null)
                prefs.saveWebs(WebLibrary(listOf(DeckWeb("w", "The field", entries = listOf(WebEntry("prep-fox", mine = true), WebEntry("prep-owl", share = 40))))))
                fun game(id: String, print: String?) = TestGame(id, 1, "prep-fox", "prep-owl", "Owl", TestGame.FIRST, result = TestGame.WIN, deckPrint = print)
                prefs.savePrep(PrepDoc(listOf(PrepEvent("e", "Regional", "2030-01-05", webId = "w", deckId = "prep-fox")), listOf(game("a", null), game("b", "an older one")), active = "e"))
            }
            h.prep.load()
            h.prep.tab = tab
            runDesktopComposeUiTest(width = 1600, height = 3000) {
                waitUntil(timeoutMillis = 10_000) { h.prep.loaded && h.webs.loaded }
                setContent {
                    NuTheme(NuLook.LIGHT) {
                        CompositionLocalProvider(LocalEffectsHolders provides h) { Box(Modifier.requiredSize(1600.dp, 3000.dp)) { PrepPage(h.prep, h.webs, h.builder, h.neue, 0) } }
                    }
                }
                does(h)
            }
        } finally {
            scope.cancel()
        }
    }

    /** B775: each letter was trimmed as it came, so a space never stood long enough for the word after it. */
    @Test
    fun aSpaceTypedInWhenTheListIsDueStays() = prepared(PrepTab.PLAN) { h ->
        for (typed in listOf("Friday", "Friday ", "Friday n")) {
            onAllNodes(hasSetTextAction())[5].performTextReplacement(typed)
            waitForIdle()
            assertEquals(typed, h.prep.active?.deadline)
        }
    }

    /** B1014: with no card pool every card of the deck was an issue of its own, to the person and to Ai. */
    @Test
    fun aDeckWhoseCardsHaveNotComeIsNotSaidToFail() = prepared(PrepTab.PLAN, cards = emptyList()) { h ->
        fun says(words: String) = onAllNodesWithText(words, substring = true).fetchSemanticsNodes().size
        waitUntil(timeoutMillis = 10_000) { says("The deck is not checked yet") == 1 }
        assertEquals(0, says("The deck is not legal") + says("Passcode"))
        val told = runBlocking { h.ai.host.run(Part.ToolUse("t", "prep_state", JsonObject(emptyMap()))) }.content
        assertTrue("· The deck is not checked yet: " in told && "Passcode" !in told, told)
    }

    /** B776: the plans Ai writes while the page is open are checked as they come. */
    @Test
    fun plansWrittenWhileItIsOpenAreCheckedAtOnce() = prepared(PrepTab.PLAN) { h ->
        fun says(words: String) = onAllNodesWithText(words).fetchSemanticsNodes().isNotEmpty()
        waitUntil(timeoutMillis = 10_000) { says("No siding plans yet") }
        runOnIdle { h.webs.saveSiding("prep-fox", DeckSiding(listOf(Matchup("m", "Owl", "prep-owl", first = SidePlan(out = listOf(lantern))))), h.builder) }
        waitUntil(timeoutMillis = 10_000) { says("Plans that are not card for card") }
    }

    /** B777: one version's games read once, and the page at rest after: its odds were worked out again and again. */
    @Test
    fun aVersionChosenComesToRest() = prepared(PrepTab.PRACTICE) {
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("Unknown").fetchSemanticsNodes().isNotEmpty() }
        onAllNodesWithText("Unknown")[0].performClick()
        val still = mutableListOf<Long>()
        repeat(40) {
            waitForIdle()
            Thread.sleep(50)
            still += mainClock.currentTime
        }
        assertEquals(1, still.takeLast(10).distinct().size, "the page is drawn on and on: $still")
    }

    /** B984: the event was moved to the web's copy of a deck, called the same, and nothing said so. */
    @Test
    fun aFieldThatBringsItsOwnDeckSaysSoAndGivesTheOtherBack() = prepared(PrepTab.PLAN) { h ->
        val web = h.webs.library.webs.single()
        val event = h.prep.active!!.copy(webId = null, deckId = "prep-owl")
        val library = runBlocking { h.deps.deckRepository.all() }
        runOnIdle { h.prep.putEvent(event); h.prep.chooseField(event, web, library, h.neue) }
        assertEquals("prep-fox", h.prep.active?.deckId)
        assertEquals("The event now goes by Fox in The field, a deck of its own", h.neue.note?.message)
        runOnIdle { h.neue.note!!.onAction() }
        assertEquals("prep-owl" to "w", h.prep.active?.deckId to h.prep.active?.webId)
        // The deck it had already, or none before it, is nothing to say.
        runOnIdle { h.neue.note = null; h.prep.chooseField(event.copy(deckId = "prep-fox"), web, library, h.neue); h.prep.chooseField(event.copy(deckId = null), web, library, h.neue) }
        assertEquals(null, h.neue.note)
    }

    /** The sheet a judge is handed was made of a deck that is not legal, and only Plan said so. */
    @Test
    fun theDecklistSaysTheDeckIsNotLegal() = prepared(PrepTab.DECKLIST) {
        waitUntil(timeoutMillis = 10_000) { onAllNodesWithText("The deck is not legal").fetchSemanticsNodes().isNotEmpty() }
    }
}
