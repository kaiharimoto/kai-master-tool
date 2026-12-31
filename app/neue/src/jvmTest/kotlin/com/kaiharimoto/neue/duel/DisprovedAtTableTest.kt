package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.match.MatchRules
import com.kaiharimoto.mastertool.core.duel.match.MatchSeat
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.tablePlaybook
import com.kaiharimoto.neue.lounge.NeueLoungeAi
import com.kaiharimoto.neue.tools.DeckToolScenes
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.add
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonArray
import java.io.File
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * What the engine disproved on the deck as it is does not reach Ai where it plays (B1395): at its own table, in Ai vs Ai and in
 * the Lounge, in the cue and through the playbook's tools, whatever the retrieval's switch says.
 */
class DisprovedAtTableTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    @AfterTest
    fun over() = scope.cancel()

    private val cards = DeckToolScenes.cards
    private val deck = Deck(cards.take(20).flatMap { c -> List(2) { c.id } }, emptyList(), emptyList())

    private fun entry(id: String, title: String) = Play(
        id, Play.Kind.CARD, title, body = "What the card is for.", cards = cards.take(20).map { it.name },
    )

    private val right = entry("card-1", "The line that works")
    private val wrong = entry("card-2", "The line that does not")

    private suspend fun made(on: String? = null): NeueHolders = TestHolders.make(scope, cards = cards).also { h ->
        h.deps.deckRepository.save(MINE, "The made-up deck", deck)
        AiLearn(h, h.ai).save(Playbook(MINE, listOf(right, wrong), next = 3))
        val print = on ?: Ledger.fingerprint(deck, h.builder.index::byId)
        val check = BrainCheck("p:card-2", "card", LinePrint.of(wrong), print, BrainState.CONTRADICTED.word, "it stops at its first step", 5)
        h.ai.files.write(BrainChecks.path(MINE), BrainChecks.write(listOf(check)))
        h.neue.update { it.copy(ai = it.ai.copy(brainRetrieval = false), duel = it.duel.copy(aiSeat = 1, aiKnowledge = DuelBrief.SELF, openingRoll = false)) }
    }

    private fun held(words: String, wrong: Boolean = false, where: String) {
        assertTrue(right.title in words, "$where: $words")
        assertTrue((this.wrong.title in words) == wrong, "$where: $words")
    }

    private suspend fun NeueHolders.tool(name: String, input: JsonObject) = ai.host.run(Part.ToolUse("t-$name", name, input))

    @Test
    fun itsOwnTableNeverTellsIt() = runBlocking {
        val h = made()
        withContext(Dispatchers.Main) {
            h.tool("duel_setup", buildJsonObject { put("deck_id", MINE); put("opponent_deck_id", MINE) }).let { assertFalse(it.isError, it.content) }
            held(cueContext(h, "Your move.", "Your move.").joinToString("\n"), where = "the cue")
            h.neue.update { it.copy(ai = it.ai.copy(brainRetrieval = true)) }
            held(cueContext(h, "Your move.", "Your move.").joinToString("\n"), where = "the cue, the switch on")
            h.neue.update { it.copy(ai = it.ai.copy(brainRetrieval = false)) }
            h.ai.session = AiSession("s-table", mode = AiSession.MODE_DUEL)
            held(h.tool("playbook_search", JsonObject(emptyMap())).content, where = "searched at the table")
            val read = h.tool("playbook_read", buildJsonObject { putJsonArray("ids") { add("card-2") } }).content
            assertTrue("a check on this deck contradicts it" in read && wrong.title !in read, read)
            // Away from the table it is still there to be read, and mended.
            h.ai.session = AiSession("s-chat", mode = AiSession.MODE_CHAT)
            held(h.tool("playbook_search", buildJsonObject { put("deck_id", MINE) }).content, wrong = true, where = "a conversation")
        }
    }

    @Test
    fun aMatchAndTheLoungeNeverTellIt() = runBlocking {
        val h = made()
        val main = deck.main.map { it.value }
        val choice = MatchChoice(listOf("One", "Two").map { MatchSeat(it, MINE, "The made-up deck", main) }, emptyList(), 21, MatchRules())
        val (id, dealt) = choice.played(0)!!
        held(h.ai.tablePlaybook(id, dealt)!!.entries.joinToString { it.title }, where = "a match's cue")
        held(studied(h, choice, 1, "playbook_search", JsonObject(emptyMap())).orEmpty(), where = "a match's tool")
        val seat = SeatSetup("Ai", main, emptyList(), MINE)
        val lounge = NeueLoungeAi(h, File(System.getProperty("java.io.tmpdir"), "made-up-lounge"))
        held(lounge.playbook(MINE, seat)!!.entries.joinToString { it.title }, where = "the Lounge's cue")
        held(lounge.knowledge(MINE, seat, "playbook_search", JsonObject(emptyMap())).orEmpty(), where = "the Lounge's tool")
    }

    @Test
    fun aCheckOnAnotherVersionOfTheDeckSaysNothing() = runBlocking {
        val h = made(on = "another version")
        val seat = SeatSetup("Ai", deck.main.map(CardId::value), emptyList(), MINE)
        held(h.ai.tablePlaybook(MINE, seat)!!.entries.joinToString { it.title }, wrong = true, where = "another version")
    }

    private companion object {
        const val MINE = "made-up"
    }
}
