package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.brain.BrainCheck
import com.kaiharimoto.mastertool.core.ai.brain.BrainChecks
import com.kaiharimoto.mastertool.core.ai.brain.BrainState
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepCodec
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepOp
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepPaths
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.ai.memory.MemoryKind
import com.kaiharimoto.mastertool.core.ai.playbook.Check
import com.kaiharimoto.mastertool.core.ai.playbook.LinePrint
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.ai.playbook.Step
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.search.CardIndex
import com.kaiharimoto.neue.ai.AiLearn
import com.kaiharimoto.neue.ai.guideForPrompt
import com.kaiharimoto.neue.ai.playbookStored
import com.kaiharimoto.neue.ai.sleepDecide
import com.kaiharimoto.neue.ai.sleepLight
import com.kaiharimoto.neue.ai.sleeps
import java.util.UUID
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/** A line proven on its deck keeps its proof while the app has not read its cards, for no line can be followed without them. */
class ChecksBeforeCardsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val cards = listOf("Lantern Fox", "Quiet Reed").mapIndexed { i, name -> Card(CardId(900_000_001 + i), name, "Effect Monster", "effect", alternateIds = listOf(CardId(900_000_011 + i))) }

    private suspend fun proven(): Pair<NeueHolders, String> {
        val h = TestHolders.make(scope, cards = emptyList())
        val id = "proven-" + UUID.randomUUID().toString().take(8)
        val deck = Deck(List(3) { CardId(900_000_011) } + List(37) { cards[1].id }, emptyList(), emptyList())
        h.deps.deckRepository.save(id, "Fox", deck)
        val line = Play(id = "line-1", kind = Play.Kind.LINE, title = "A line", body = "It opens.", needs = listOf("Lantern Fox"), steps = listOf(Step("Lantern Fox", "Normal Summon it", "It is on the field")), endBoard = "Lantern Fox", sources = listOf(Source("course 1")), confidence = Play.Confidence.VERIFIED)
        val check = Check(Check.ENGINE, at = 5, entry = LinePrint.of(line), deck = Ledger.fingerprint(deck, CardIndex.build(cards)::byId))
        AiLearn(h, h.ai).save(Playbook(id, listOf(line.copy(check = check)), next = 2))
        h.neue.update { it.copy(ai = it.ai.copy(enabled = true, heavySwarm = true)) }
        return h to id
    }

    @Test
    fun aCheckAskedForTakesNoProofAway() = runBlocking<Unit> {
        val (h, id) = proven()
        h.swarm.checkLines(id, "swarm-check/x", listOf("line-1"))
        assertNotNull(h.ai.playbookStored(id)!!.entry("line-1")!!.check)
    }

    private suspend fun NeueHolders.open(id: String) {
        builder.load(id)
        withTimeout(5_000) { while (builder.deckId != id) delay(10) }
    }

    @Test
    fun aBrainsRecordsStay() = runBlocking<Unit> {
        val (h, id) = proven()
        val measured = listOf(BrainCheck("p:line-1", "line", "x", state = BrainState.MEASURED.word, why = "it got there", at = 5))
        h.ai.files.write(BrainChecks.path(id), BrainChecks.write(measured))
        val said = h.ai.host.run(Part.ToolUse("b", "brain_check", JsonObject(mapOf("deck_id" to JsonPrimitive(id), "ids" to JsonArray(listOf(JsonPrimitive("p:line-1")))))))
        assertEquals(AiLearn.NO_CARDS to true, said.content to said.isError)
        assertEquals(measured, BrainChecks.read(h.ai.files.read(BrainChecks.path(id))))
    }

    @Test
    fun aSleepIsNeitherMadeNorKept() = runBlocking<Unit> {
        val (h, id) = proven()
        assertEquals(AiLearn.NO_CARDS, h.ai.sleepLight(id).exceptionOrNull()?.message)
        assertEquals(emptyList(), h.ai.sleeps(id))
        val op = SleepOp(1, SleepOp.COOL, listOf("p:line-1"), why = "not read for long")
        h.ai.files.write(SleepPaths.record(id, 1), SleepCodec.write(SleepRecord(1, id, at = 5, ops = listOf(op))))
        assertEquals(AiLearn.NO_CARDS, h.ai.sleepDecide(id, 1, 1, keep = true).exceptionOrNull()?.message)
        assertEquals(SleepOp.PROPOSED, h.ai.sleeps(id).single().ops.single().status)
    }

    /** Its first card stands in another printing, which only the cards can tell: the deck is the one the number is of. */
    @Test
    fun aGuidesNumberIsNotCalledStale() = runBlocking<Unit> {
        val (h, id) = proven()
        h.open(id)
        val entry = "Odds: the fox opens 33.76% of the time."
        val number = Proven(entry, listOf(Proof("goldfish", "{}", deck = Ledger.fingerprint(h.builder.deck, CardIndex.build(cards)::byId))), Proven.Status.CHECKED)
        h.ai.files.write(AiMemory.path(MemoryKind.GUIDE, id), "# Guide\n\n- $entry\n")
        h.ai.files.write(Ledger.path(id), Ledger.write(listOf(number)))
        assertTrue(entry in h.ai.guideForPrompt(id))
        assertEquals(listOf(number), Ledger.read(h.ai.files.read(Ledger.path(id))))
    }
}
