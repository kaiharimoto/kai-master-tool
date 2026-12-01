package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.evidence.Proof
import com.kaiharimoto.mastertool.core.ai.evidence.Proven
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.neue.ai.recheckGuide
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import java.util.UUID
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * The review of 7e31419e (5): a proof written off the builder's deck carries that deck's own print, so it goes stale with
 * it; a recheck never revives a number of Ai's code; turning Ai's code off as a proof stales what it vouched for.
 */
class CodeProofStaleTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    private suspend fun open(h: NeueHolders, id: String) {
        h.builder.load(id)
        withTimeout(5_000) { while (h.builder.deckId != id) delay(10) }
    }

    @Test
    fun aProofOffTheBuildersDeckCarriesThatDecksPrint() = runBlocking {
        val h = TestHolders.make(scope)
        val run = UUID.randomUUID().toString().take(8)
        val pinned = Deck(listOf(CardId(14558127), CardId(14558127)), emptyList(), emptyList())
        h.deps.deckRepository.save("pinned-$run", "Pinned", pinned)
        h.deps.deckRepository.save("open-$run", "Open", Deck(emptyList(), emptyList(), emptyList()))
        open(h, "open-$run")
        // A Fine Tuning run pinned to the other deck, which computed the number.
        val odds = listOf(
            ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("o1", "hand_odds", JsonObject(mapOf("copies" to JsonPrimitive(3)))))),
            ChatTurn(Role.USER, listOf(Part.ToolResult("o1", "hand_odds", "At least one: 33.76%"))),
        )
        h.ai.session = AiSession("s-$run", turns = listOf(ChatTurn.user("go")) + odds, mode = AiSession.MODE_TUNE, deckId = "pinned-$run", deckName = "Pinned")
        val r = h.ai.host.run(Part.ToolUse("m", "memory", JsonObject(mapOf(
            "action" to JsonPrimitive("add"), "scope" to JsonPrimitive("guide"), "text" to JsonPrimitive("Odds: Ash in the opener 33.76% of the time."),
        ))))
        assertTrue(!r.isError, r.content)
        val proof = Ledger.read(h.ai.files.read(Ledger.path("pinned-$run"))).single().proofs.single()
        assertEquals(Ledger.fingerprint(pinned, h.builder.index::byId), proof.deck, "the pinned deck's own print, never blank")
    }

    @Test
    fun aRecheckNeverRevivesCodeAndTurningItOffStalesIt() = runBlocking {
        val h = TestHolders.make(scope)
        val deck = "code-$" + UUID.randomUUID().toString().take(8)
        h.deps.deckRepository.save(deck, "Code", Deck(emptyList(), emptyList(), emptyList()))
        open(h, deck)
        val stale = Proven("Stale 30%.", listOf(Proof("code_run", "{}", deck = "", code = "odds@1#1a2b3c4d5e6f")), Proven.Status.STALE)
        val checked = Proven("Checked 40%.", listOf(Proof("code_run", "{}", deck = "x", code = "odds@1#1a2b3c4d5e6f")), Proven.Status.CHECKED)
        h.ai.files.write(Ledger.path(deck), Ledger.write(listOf(stale, checked)))
        h.neue.update { it.copy(ai = it.ai.copy(codeProofs = false)) }
        h.ai.recheckGuide(deck)
        withTimeout(10_000) { while (h.ai.rechecking) delay(20) }
        val after = Ledger.read(h.ai.files.read(Ledger.path(deck)))
        assertEquals(Proven.Status.STALE, after.single { it.entry == stale.entry }.status, "never revived")
        assertEquals(Proven.Status.STALE, after.single { it.entry == checked.entry }.status, "switched off: stale")
    }
}
