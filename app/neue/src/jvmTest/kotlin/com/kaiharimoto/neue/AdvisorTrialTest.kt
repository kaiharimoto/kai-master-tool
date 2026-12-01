package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.AdvisorTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.advisorTrial
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.util.Collections
import java.util.Locale
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * O.3's measurement on scripted models, in CI (`O.md` §11; the live run is [AdvisorTrial.ENV]'s): an executor that knows
 * nothing but asks, an advisor that knows the key, and a model alone that knows half. The advised arm passes only if the
 * advice really crossed — the executor's answer is read off the consult's result — and `consult` is offered to the
 * executor alone; the reading pairs the arms and calls the difference.
 */
class AdvisorTrialTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val set = EvalSets.handOdds()

    private fun itemOf(asked: String): EvalItem = set.items.filter { asked.contains(it.prompt) }.maxBy { it.prompt.length }

    private fun key(item: EvalItem): String {
        val g = item.grader as Grader.Percent
        return "ANSWER: " + String.format(Locale.ROOT, "%.${g.decimals}f", g.expected * 100) + "%"
    }

    private fun said(text: String) = BackendEvent.Finished(StopReason.END, ChatTurn.assistant(text), usage = Usage(input = 1_000, output = 100))

    private val offered = Collections.synchronizedMap(mutableMapOf<String, MutableSet<String>>())

    private fun scripted(name: String, answer: (TurnRequest) -> BackendEvent) = object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            offered.getOrPut(name) { Collections.synchronizedSet(mutableSetOf()) } += request.tools.map { it.name }
            emit(answer(request))
        }
    }

    @Test
    fun theAdviceCrossesAndTheArmsAreReadAsPairs(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-trial", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val executor = scripted("executor") { r ->
            val result = r.history.flatMap { it.parts }.filterIsInstance<Part.ToolResult>().lastOrNull()
            if (result == null) {
                val question = r.history.first().text
                BackendEvent.Finished(StopReason.TOOL_USE, ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("c1", "consult", buildJsonObject { put("question", JsonPrimitive(question)) }))), usage = Usage(input = 1_000, output = 50))
            } else {
                // What it answers is only what the advisor said: no advice, no answer.
                said(Regex("ANSWER: [0-9.]+%").find(result.content)?.value ?: "ANSWER: none")
            }
        }
        val advisor = scripted("advisor") { r -> said("I worked it out.\n" + key(itemOf(r.history.first().text))) }
        val alone = scripted("alone") { r ->
            val item = itemOf(r.history.first().text)
            said(if (set.items.indexOf(item) % 2 == 0) key(item) else "ANSWER: 1.0%")
        }
        val (advised, single) = h.ai.advisorTrial(
            listOf(set), conn, "exec", "adv", "solo",
            make = { c -> when (c.model) { "exec" -> executor; "adv" -> advisor; else -> alone } },
            price = { Prices.Price(1.0, 5.0) },
        )
        val n = set.items.size
        assertEquals(n, advised.items.count { it.firstPass }, "every advised answer came from the advice: ${advised.items.filter { !it.firstPass }.map { it.read }}")
        assertEquals(n, advised.consults)
        assertEquals((n + 1) / 2, single.items.count { it.firstPass })
        assertTrue("consult" in offered["executor"].orEmpty())
        assertTrue("consult" !in offered["alone"].orEmpty() && "consult" !in offered["advisor"].orEmpty(), "$offered")
        // Executor and advisor together, each call at its price: dollars counted for both models of the advised arm.
        assertTrue(advised.dollars!! > single.dollars!!)
        val r = AdvisorTrial.read(advised, single)
        assertEquals(n, r.n)
        assertEquals(n / 2, r.onlyAdvised)
        assertEquals(0, r.onlyAlone)
        if (n / 2 >= 6) assertEquals(AdvisorTrial.Call.ADVISED_BETTER, r.call)
        assertTrue(r.words("Sonnet + advisor", "Opus alone").isNotEmpty())
    }
}
