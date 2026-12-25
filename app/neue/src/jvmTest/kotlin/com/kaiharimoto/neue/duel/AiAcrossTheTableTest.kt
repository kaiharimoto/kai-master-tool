package com.kaiharimoto.neue.duel

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.duel.DuelAction
import com.kaiharimoto.mastertool.core.duel.DuelHeader
import com.kaiharimoto.mastertool.core.duel.Provenance
import com.kaiharimoto.mastertool.core.duel.SeatSetup
import com.kaiharimoto.mastertool.core.duel.ai.Combo
import com.kaiharimoto.mastertool.core.duel.ai.DuelBrief
import com.kaiharimoto.mastertool.core.duel.coach.Judged
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.ReviewBook
import com.kaiharimoto.mastertool.core.duel.coach.Way
import com.kaiharimoto.mastertool.core.duel.search.Prior
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ydk.YdkDocument
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import kotlin.test.AfterTest
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertTrue
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/** Ai across the table from the person, knowing its own seat alone, is never handed the person's deck (B449). */
class AiAcrossTheTableTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    /** Nothing of these apps works on under the tests after them. */
    @AfterTest
    fun over() = scope.cancel()
    private val lanterns = List(40) { if (it < 20) 1 else 2 }

    private suspend fun table(knowledge: String): NeueHolders {
        val h = TestHolders.make(scope, fill = { decks, _ ->
            decks.saveImported("deck-lanterns", "Lantern Parade", YdkDocument(Deck(main = lanterns.map(::CardId))))
            decks.saveImported("deck-copy", "Lantern Parade again", YdkDocument(Deck(main = lanterns.reversed().map(::CardId))))
            decks.saveImported("deck-other", "Quiet Harbour", YdkDocument(Deck(main = List(40) { CardId(3) })))
        })
        val conn = AiConnection("c-across", "anthropic", model = "scripted")
        h.ai.backend = "${conn.id}:${conn.model}:${conn.baseUrl}:${conn.program}" to object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow { emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant("Yes."), Usage(input = 10, output = 1))) }
        }
        withContext(Dispatchers.Main) {
            h.neue.update { it.copy(ai = it.ai.copy(enabled = true, factCheck = false, connections = listOf(conn), active = conn.id), duel = it.duel.copy(aiPlays = false, aiSeat = 1, aiKnowledge = knowledge)) }
            h.builder.load("deck-lanterns")
        }
        withTimeout(20_000) { while (h.builder.deckId != "deck-lanterns") delay(20) }
        withContext(Dispatchers.Main) {
            h.duel.start(DuelHeader("e1", 3, listOf(SeatSetup("Sam", lanterns, deckId = "deck-lanterns", deckName = "Lantern Parade"), SeatSetup("Ai", List(40) { 4 }))))
        }
        return h
    }

    /** Ai cued at the table, then spoken to in the same conversation from the panel: what each turn told it. */
    private suspend fun told(knowledge: String): List<String> {
        val h = table(knowledge)
        withContext(Dispatchers.Main) { askAiToPlay(h) }
        withTimeout(20_000) { while (h.ai.running) delay(20) }
        withContext(Dispatchers.Main) { h.ai.send("How do you like your hand?") }
        withTimeout(20_000) { while (h.ai.running) delay(20) }
        val turns = h.ai.session!!.turns.mapNotNull { t -> t.parts.filterIsInstance<Part.Context>().singleOrNull()?.text }
        assertEquals(2, turns.size)
        return turns
    }

    /** B181: Ai was once set to take its seat's turns; a later duel for two says that it still does, and gives a way out. */
    @Test
    fun aDuelForTwoDealtWhileAiStillPlaysSaysSo() = runBlocking {
        val h = table(DuelBrief.SELF)
        withContext(Dispatchers.Main) {
            testHand(h, solo = false)
            assertEquals(null, h.neue.note, "both seats are the person's")
            for ((player, who) in listOf("model" to h.ai.name, "search" to "Search")) {
                h.neue.update { it.copy(duel = it.duel.copy(aiPlays = true, aiPlayer = player)) }
                testHand(h)
                assertEquals(null, h.neue.note, "one player's table has no seat for it")
                testHand(h, solo = false)
                val said = h.neue.note!!
                assertEquals("$who plays Player 2 in this duel." to "Play both seats", said.message to said.action)
                said.onAction()
                assertFalse(h.neue.prefs.duel.aiPlays)
                h.neue.note = null
            }
            h.neue.update { it.copy(ai = it.ai.copy(enabled = false), duel = it.duel.copy(aiPlays = true)) }
            testHand(h, solo = false)
            assertEquals(null, h.neue.note, "Ai is off")
        }
    }

    /** What the builder shows is the person's, most often the very deck they play. */
    @Test
    fun aCueNamesNothingOfTheBuilders() = runBlocking {
        for (knowledge in listOf(DuelBrief.SELF, DuelBrief.AUTO)) for (turn in told(knowledge)) {
            assertFalse("Lantern Parade" in turn || "deck-lanterns" in turn || "Open deck" in turn, turn)
        }
        assertTrue("deck-lanterns" in told(DuelBrief.FULL).first(), "full knowledge reads it all")
    }

    private suspend fun NeueHolders.name(id: String): String = withContext(Dispatchers.Main) {
        ai.host.run(Part.ToolUse("o1", "duel_opponent", JsonObject(mapOf("deck_id" to JsonPrimitive(id))))).content
    }

    /** Named rightly, the deck brings the matchup's notes and never its list; and nothing said tells that it was right. */
    @Test
    fun theirVeryListIsNeverRead() = runBlocking {
        val h = table(DuelBrief.SELF)
        val game = h.duel.game!!
        val field = h.searchSeat.prior(game, 1, DuelBrief.SELF)
        val right = h.name("deck-lanterns")
        assertEquals("deck-lanterns", knownOpponent(h, 1))
        assertEquals(field, h.searchSeat.prior(game, 1, DuelBrief.SELF))
        h.name("deck-copy")
        assertEquals(field, h.searchSeat.prior(game, 1, DuelBrief.SELF), "a copy of it is the same list")
        val wrong = h.name("deck-other")
        assertEquals(Prior.Decklist(List(40) { 3 }), h.searchSeat.prior(game, 1, DuelBrief.SELF), "any other deck is Ai's own guess")
        assertNotEquals(right, wrong)
        assertEquals(right.replace("Lantern Parade", "Quiet Harbour"), wrong, "said alike, right or wrong")
        assertEquals(Prior.Decklist(lanterns), h.searchSeat.prior(game, 1, DuelBrief.FULL))
    }

    private suspend fun NeueHolders.combos(vararg more: Pair<String, String>): Part.ToolResult = withContext(Dispatchers.Main) {
        ai.host.run(Part.ToolUse("c1", "duel_combo", JsonObject((listOf("action" to "list") + more).associate { (k, v) -> k to JsonPrimitive(v) })))
    }

    /** B450: the person's deck's combos are its plan; any other deck's id is answered as that one is, or as one that is none. */
    @Test
    fun itsOwnDecksCombosAlone() = runBlocking {
        suspend fun with(knowledge: String, own: String?): NeueHolders = table(knowledge).also { h ->
            withContext(Dispatchers.Main) {
                h.duel.start(DuelHeader("e2", 3, listOf(SeatSetup("Sam", lanterns, deckId = "deck-lanterns"), SeatSetup("Ai", List(40) { 3 }, deckId = own))))
                h.duel.changeCombos("deck-lanterns") { it.copy(combos = listOf(Combo("c-1", "Light the way", "deck-lanterns", listOf("Lantern"), listOf("draw"), "", 1))) }
                h.duel.changeCombos("deck-other") { it.copy(combos = listOf(Combo("c-2", "Drop anchor", "deck-other", listOf("Anchor"), listOf("draw"), "", 1))) }
            }
            assertTrue("Light the way" in h.combos("deck_id" to "deck-lanterns").content, "in another conversation the person may ask of any deck")
            withContext(Dispatchers.Main) { askAiToPlay(h) }
            withTimeout(20_000) { while (h.ai.running) delay(20) }
        }
        val h = with(DuelBrief.SELF, "deck-other")
        assertTrue("Drop anchor" in h.combos().content)
        assertTrue("Drop anchor" in h.combos("deck_id" to "deck-other").content)
        val others = listOf("deck-lanterns", "deck-copy", "deck-gone").map { h.combos("deck_id" to it) }
        assertTrue(others.all { it.isError && it.content == others.first().content }, others.joinToString { it.content })
        val unsaved = with(DuelBrief.SELF, null).combos()
        assertTrue(unsaved.isError && "Light the way" !in unsaved.content, unsaved.content)
        assertTrue("Light the way" in with(DuelBrief.FULL, "deck-other").combos("deck_id" to "deck-lanterns").content)
    }

    private suspend fun NeueHolders.asks(tool: String, vararg more: Pair<String, String>): Part.ToolResult = withContext(Dispatchers.Main) {
        ai.host.run(Part.ToolUse("r1", tool, JsonObject(more.associate { (k, v) -> k to JsonPrimitive(v) })))
    }

    /** B453: what is kept of the person's deck, and its odds, are no more Ai's to read there than its combos. */
    @Test
    fun itReadsItsOwnDeckAlone() = runBlocking {
        suspend fun with(knowledge: String, own: String?): NeueHolders = table(knowledge).also { h ->
            withContext(Dispatchers.Main) {
                h.duel.start(DuelHeader("e3", 3, listOf(SeatSetup("Sam", lanterns, deckId = "deck-lanterns"), SeatSetup("Ai", List(40) { 3 }, deckId = own))))
            }
            withContext(Dispatchers.Main) { askAiToPlay(h) }
            withTimeout(20_000) { while (h.ai.running) delay(20) }
        }
        val h = with(DuelBrief.SELF, "deck-other")
        val tools = listOf("playbook_search" to "query", "playbook_gaps" to "deck_id", "course_search" to "query", "course_open" to "ref", "hand_odds" to "condition")
        for ((tool, needs) in tools) {
            val others = listOf("deck-lanterns", "deck-copy", "deck-gone").map { h.asks(tool, needs to "x", "deck_id" to it) }
            assertTrue(others.all { it.isError && "your own seat's deck alone" in it.content && it.content == others.first().content }, "$tool: ${others.map { it.content }}")
            assertFalse("your own seat's deck alone" in h.asks(tool, needs to "x", "deck_id" to "deck-other").content, tool)
        }
        // Nothing named: its own seat's deck, never the one the builder has open.
        val odds = h.asks("hand_odds", "condition" to "Ungrouped>=1").content
        assertTrue("Quiet Harbour" in odds && "Lantern Parade" !in odds, odds)
        assertTrue(with(DuelBrief.SELF, null).asks("hand_odds", "condition" to "Ungrouped>=1").isError)
        assertTrue("Lantern Parade" in with(DuelBrief.FULL, "deck-other").asks("hand_odds", "condition" to "Ungrouped>=1", "deck_id" to "deck-lanterns").content)
    }

    /** B437: a review of a replay kept of the duel in play names what the person holds and has Set. */
    @Test
    fun aReviewOfTheDuelInPlayIsReadOnceItEnds() = runBlocking {
        val h = table(DuelBrief.SELF)
        val set = Judged(4, 0, Provenance.PERSON, played = "Set the Kettle", best = "Attack", drop = 22.0, mark = Mark.BLUNDER.name, ways = listOf(Way("Attack", 0.0), Way("Set the Kettle", 22.0)))
        withContext(Dispatchers.Main) {
            h.duel.aiEngaged = true
            h.reviews.put(ReviewBook("r9", duel = "e1", decisions = listOf(set)))
            h.reviews.put(ReviewBook("r8", duel = "another", decisions = listOf(set)))
        }
        val now = h.asks("duel_review", "replay" to "r9")
        assertTrue(now.isError && "Kettle" !in now.content, now.content)
        assertTrue("Kettle" in h.asks("duel_review", "replay" to "r8").content, "another duel's is read")
        withContext(Dispatchers.Main) { h.duel.act(DuelAction.Concede(0), 0) }
        assertTrue("Kettle" in h.asks("duel_review", "replay" to "r9").content)
    }
}
