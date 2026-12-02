package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepProfile
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepAnswers
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepRecord
import com.kaiharimoto.mastertool.core.ai.brain.sleep.SleepWords
import com.kaiharimoto.mastertool.core.ai.playbook.Play
import com.kaiharimoto.mastertool.core.ai.playbook.Playbook
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookCodec
import com.kaiharimoto.mastertool.core.ai.playbook.PlaybookPaths
import com.kaiharimoto.mastertool.core.ai.playbook.Source
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.SleepBatches
import com.kaiharimoto.mastertool.core.ai.BlindWork
import com.kaiharimoto.neue.ai.deepEstimate
import com.kaiharimoto.neue.ai.sleepDeep
import com.kaiharimoto.neue.ai.sleepLight
import com.kaiharimoto.neue.ai.sleepWithAi
import com.kaiharimoto.neue.ai.sleepResume
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotNull
import kotlin.test.assertTrue

/**
 * W.3d through the app: Deep's answer probes asked inline or in a batch, each ask its side's own brain in one message; a
 * batch waits in the record and is resumed by its id, its results read by key whatever their order; an errored request is
 * asked once more inline, and one that fails twice counts neither way.
 */
class SleepDeepTest {
    private val cards = List(24) { "Card $it" }
    private val deck = "deep"
    private val decisions = cards.mapIndexed { i, c ->
        Play("decision-$i", Play.Kind.DECISION, "Answer number $i", situation = "facing threat $i", choice = "use $c", cards = listOf(c), sources = listOf(Source("chapter $i")), updatedAt = System.currentTimeMillis())
    }

    /** Answers only from the message it is given: the entry for the question's situation, and its card. */
    private fun answer(message: String): String? {
        if ("brain_search for the question returned" !in message) return null
        val situation = message.substringAfter("The question: ").substringAfter("“").substringBefore("”")
        val block = message.substringAfter("brain_search for the question returned:").split("\n\n").firstOrNull { b -> b.lines().any { it.trim().endsWith(situation) } }
        return "ANSWER: " + (block?.let { Regex("use (Card \\d+)").find(it)?.groupValues?.get(1) } ?: "unknown")
    }

    private val scripted = object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(answer(request.history.first().text) ?: "Nothing to tidy."), usage = Usage(input = 100, output = 10)))
        }
    }

    private fun holders(): NeueHolders {
        val h = TestHolders.make(CoroutineScope(SupervisorJob() + Dispatchers.Default))
        val conn = AiConnection("c-deep", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        h.ai.files.write(PlaybookPaths.of(deck), PlaybookCodec.write(Playbook(deck, decisions, 40)))
        return h
    }

    @Test
    fun inlineEachSideAnswersFromItsOwnBrainAndTheReadingIsKept(): Unit = runBlocking {
        val h = holders()
        val r = h.ai.sleepDeep(deck, 5, { scripted }, batches = null).getOrThrow()
        assertEquals(SleepRecord.DEEP, r.level)
        assertEquals(24, r.questions.size)
        assertEquals(24 * SleepAnswers.ASKS * 2, r.asked.size)
        val a = assertNotNull(r.answers)
        assertEquals(SleepAnswers.Verdict.PASSED.name, a.verdict, "$a")
        // The real brain_search decides what each side finds; with no change between them, both sides score the same.
        assertEquals(a.before, a.after)
    }

    @Test
    fun aBatchWaitsInTheRecordAndIsResumedByItsIdAndKeys(): Unit = runBlocking {
        val h = holders()
        var ended = false
        var asked: List<Pair<String, String>> = emptyList()
        val batches = object : SleepBatches {
            override fun create(model: String, system: String, asks: List<Pair<String, String>>): String { asked = asks; return "batch-1" }
            override fun ended(id: String) = ended && id == "batch-1"
            override fun results(id: String): Map<String, Pair<String?, Usage>> {
                // Shuffled, as a batch may return them; two errored: one answered when asked again inline, one not.
                val out = asked.shuffled(kotlin.random.Random(7)).associate { (k, m) -> k to (answer(m) to Usage(input = 100, output = 10)) }.toMutableMap()
                out[asked[0].first] = null to Usage()
                out[asked[4].first] = null to Usage()
                return out
            }
        }
        val flaky = object : ModelBackend {
            override val runsOwnLoop = false
            override fun turn(request: TurnRequest) = flow {
                val m = request.history.first().text
                // The second question's message is never answered inline: its errored ask fails twice.
                if (asked.getOrNull(4)?.second == m) emit(BackendEvent.Failed("busy"))
                else emit(BackendEvent.Finished(StopReason.END, ChatTurn.assistant(answer(m) ?: "Nothing to tidy."), usage = Usage(input = 100, output = 10)))
            }
        }
        val waiting = h.ai.sleepDeep(deck, 5, { flaky }, batches).getOrThrow()
        assertEquals("batch-1", waiting.batch)
        assertEquals(null, waiting.answers)
        assertTrue("Waiting for the batch" in SleepWords.summary(waiting))
        assertEquals(null, h.ai.sleepResume(deck, { flaky }, batches)?.answers, "not ended: still waiting")
        ended = true
        val done = assertNotNull(h.ai.sleepResume(deck, { flaky }, batches)?.answers)
        // Every ask but the one that failed twice is answered; that one counts neither way.
        assertEquals(1, done.notAnswered, "$done")
    }

    /** The review of W.3d: Codex can read the frozen probes on disk, so Sleep's Ai parts refuse it; the light sleep runs anywhere. */
    @Test
    fun codexGetsTheBlindWorkRefusalAndLightStillRuns(): Unit = runBlocking {
        val h = holders()
        val codex = AiConnection("c-codex", "codex", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(codex), active = codex.id)) }
        val withAi = h.ai.sleepWithAi(deck, 5) { scripted }.exceptionOrNull()?.message.orEmpty()
        val deep = h.ai.sleepDeep(deck, 5, { scripted }, batches = null).exceptionOrNull()?.message.orEmpty()
        assertEquals(BlindWork.refusal("codex", "Sleep with Ai"), withAi)
        assertEquals(BlindWork.refusal("codex", "A Deep sleep"), deep)
        assertEquals(BlindWork.refusal("codex", "A Deep sleep"), h.ai.deepEstimate(deck))
        assertTrue(h.ai.sleepLight(deck).isSuccess, "the light sleep is code alone")
    }

    /**
     * The review of the brain's finish: the profile's dollar cap covers Deep's answer probes too. Asked inline on a priced model,
     * they stop at the cap — the rest not answered, said in the reading — and what was spent stays within one ask of it.
     */
    @Test
    fun deepsProbesStopAtTheCap(): Unit = runBlocking {
        val h = holders()
        val priced = AiConnection("c-priced", "anthropic", model = "claude-opus-5-5")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(priced), active = priced.id)) }
        val cap = 0.02
        val r = h.ai.sleepDeep(deck, 5, { scripted }, batches = null, profile = SleepProfile(dollars = cap)).getOrThrow()
        assertTrue(r.asked.any { !it.answered }, "some asks past the cap were not asked")
        assertTrue(r.asked.any { it.answered }, "the ones before it were")
        assertTrue(r.spent <= cap + 0.01, "spent ${r.spent} against a cap of $cap")
    }
}
