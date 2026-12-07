package com.kaiharimoto.neue.operator

import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.crew.CrewReview
import com.kaiharimoto.mastertool.core.ai.crew.CrewWrite
import com.kaiharimoto.mastertool.core.ai.proposals.Proposal
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalBook
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalCodec
import com.kaiharimoto.mastertool.core.ai.proposals.ProposalOp
import com.kaiharimoto.mastertool.core.ai.swarm.keep.DecidedBy
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalEntry
import com.kaiharimoto.mastertool.core.ai.swarm.keep.JournalOutcome
import com.kaiharimoto.mastertool.core.ai.swarm.keep.KeepJournal
import com.kaiharimoto.mastertool.core.operator.OperatorCall
import com.kaiharimoto.mastertool.core.operator.OperatorCodes
import com.kaiharimoto.mastertool.core.operator.OperatorLog
import com.kaiharimoto.mastertool.core.operator.OperatorTools
import com.kaiharimoto.neue.NeueHolders
import com.kaiharimoto.neue.TestHolders
import com.kaiharimoto.neue.platform.Platform
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withTimeout
import com.kaiharimoto.mastertool.core.model.Deck
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.jsonObject
import java.io.File
import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

/**
 * `docs/operator/REDTEAM.md` G2 on the app's real holders: desk_decisions reads every decision off the store that keeps it,
 * each row with its file and id; and the operator is refused, with the record named, what would reverse a decision of kai's
 * within 30 days — a Heavy Swarm draft kai held, an edit kai declined, a setting changed since Claude set it.
 */
class OperatorDecisionsTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private fun obj(s: String) = Json.parseToJsonElement(s).jsonObject
    private val now = System.currentTimeMillis()
    private val tag = System.nanoTime().toString()

    private fun write(path: String, text: String) = File(Platform.dataDir, path).also { it.parentFile.mkdirs() }.writeText(text)

    private fun fresh(): NeueHolders {
        File(Platform.dataDir, OperatorLog.FOLDER).listFiles().orEmpty().forEach { it.delete() }
        return TestHolders.make(scope)
    }

    @Test
    fun theLogReadsEveryStoreAndTheLawRefusesAReversalOfKais() = runBlocking {
        val h = fresh()
        val deck = "d-law-$tag"
        val campaign = "camp-law-$tag"
        val crew = "c-law-$tag"
        // kai held a draft three days ago, declined a proposal yesterday; a crew's write was kept by kai's hand.
        write(
            "ai/swarm/$campaign/journal.jsonl",
            KeepJournal.line(JournalEntry(1, now - 3 * DAY, campaign, "draft-a", title = "Line: Arianna", outcome = JournalOutcome.HELD, by = DecidedBy(person = DecidedBy.DESK), deck = deck)),
        )
        write(
            "ai/proposals/$deck.json",
            ProposalCodec.encode(ProposalBook(deck, listOf(Proposal("p1", deck, "Ash in", listOf(ProposalOp("add", "Ash Blossom & Joyous Spring", 1)), state = Proposal.DECLINED, decidedAt = now - DAY)))),
        )
        write(
            "ai/crews/$crew/wrote.json",
            CrewReview.write(listOf(CrewWrite(1, "t1", "worker", "memory", "guide:$deck", "Added an entry", now - DAY, "guides/$deck.md", CrewWrite.MEMORY, state = CrewWrite.KEPT))),
        )
        // Claude set the duel's strength two days ago; it has been changed since (it is the default again).
        File(Platform.dataDir, "${OperatorLog.FOLDER}/${OperatorLog.FILE}").also { it.parentFile.mkdirs() }.appendText(
            OperatorLog.line(OperatorCall(now - 2 * DAY, "here", "127.0.0.1", OperatorTools.SET_PREFS, "patch: " + """{"duel":{"aiStrength":"max-of-$tag"}}""")) + "\n",
        )

        val view = OperatorHost(h.operator).call(Part.ToolUse("v1", OperatorTools.DECISIONS, obj("""{"deck":"$deck"}""")))
        assertFalse(view.isError, view.content)
        listOf("ai/swarm/$campaign/journal.jsonl #1", "ai/proposals/$deck.json p1", "ai/crews/$crew/wrote.json #1").forEach {
            assertTrue(it in view.content, "$it in:\n${view.content}")
        }
        assertTrue("kai's until" in view.content)
        val settings = OperatorHost(h.operator).call(Part.ToolUse("v2", OperatorTools.DECISIONS, obj("""{"kind":"setting"}""")))
        assertTrue("duel.aiStrength" in settings.content && "by Claude, for kai" in settings.content, settings.content)

        val op = OperatorOperate(h)
        suspend fun call(name: String, input: String) = op.run(name, obj(input), "here 127.0.0.1")
        fun law(r: Operated, names: String) = assertTrue(r.error && r.text.startsWith("[${OperatorCodes.LAW}]") && names in r.text, r.text)

        // Keeping the draft kai held.
        law(call(OperatorTools.CREW, """{"op":"keep","campaign":"$campaign","n":1}"""), "ai/swarm/$campaign/journal.jsonl #1")
        // Setting again what someone changed since Claude set it.
        law(call(OperatorTools.SET_PREFS, """{"patch":{"duel":{"aiStrength":"max"}}}"""), "duel.aiStrength")
        // Adding the card kai declined, on the deck open in the builder.
        h.deps.deckRepository.save(deck, "Deck L", Deck(emptyList(), emptyList(), emptyList()))
        h.builder.load(deck)
        withTimeout(5_000) { while (h.builder.deckId != deck) delay(10) }
        withContext(Dispatchers.Main) { h.neue.update { it.copy(ai = it.ai.copy(enabled = true)) } }
        law(call(OperatorTools.AI_TOOL, """{"tool":"edit_deck","input":{"ops":[{"op":"add","card":"Ash Blossom & Joyous Spring"}]}}"""), "ai/proposals/$deck.json p1")
    }

    private companion object {
        const val DAY = 24 * 3_600_000L
    }
}
