package com.kaiharimoto.neue

import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.StopReason
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.eval.CrewTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalItem
import com.kaiharimoto.mastertool.core.ai.eval.EvalSets
import com.kaiharimoto.mastertool.core.ai.eval.Grader
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.neue.ai.crewTrial
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.runBlocking
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import java.util.Collections
import java.util.Locale
import java.util.concurrent.atomic.AtomicInteger
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/**
 * O.md §11's crew against one loop, on scripted models in CI (2026-12): a lead that knows nothing but sends scouts, scouts
 * that look the answer up, and one loop that knows half. The crew passes only when the scouts' reports really crossed, the
 * scouts tool is the lead's alone, and an item past the budget is never a pass.
 */
class CrewTrialRunTest {
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)
    private val set = EvalSets.handOdds()

    private fun itemOf(asked: String): EvalItem = set.items.filter { asked.contains(it.prompt) }.maxBy { it.prompt.length }

    private fun key(item: EvalItem): String {
        val g = item.grader as Grader.Percent
        return "ANSWER: " + String.format(Locale.ROOT, "%.${g.decimals}f", g.expected * 100) + "%"
    }

    private fun said(text: String, used: Usage = Usage(input = 1_000, output = 100)) = BackendEvent.Finished(StopReason.END, ChatTurn.assistant(text), usage = used)

    private val offered = Collections.synchronizedMap(mutableMapOf<String, MutableSet<String>>())

    private fun scripted(name: String, answer: (TurnRequest) -> BackendEvent) = object : ModelBackend {
        override val runsOwnLoop = false
        override fun turn(request: TurnRequest) = flow {
            offered.getOrPut(name) { Collections.synchronizedSet(mutableSetOf()) } += request.tools.map { it.name }
            emit(answer(request))
        }
    }

    private fun lead(leadUsage: Usage) = scripted("lead") { r ->
        val result = r.history.flatMap { it.parts }.filterIsInstance<Part.ToolResult>().lastOrNull()
        if (result == null) {
            val q = r.history.first().text
            BackendEvent.Finished(
                StopReason.TOOL_USE,
                ChatTurn(Role.ASSISTANT, listOf(Part.ToolUse("s1", CrewTrial.SPEC.name, buildJsonObject { put("questions", JsonArray(listOf(JsonPrimitive(q), JsonPrimitive(q)))) }))),
                usage = Usage(input = 1_000, output = 50),
            )
        } else said(Regex("ANSWER: [0-9.]+%").findAll(result.content).lastOrNull()?.value ?: "ANSWER: none", leadUsage)
    }

    private val scoutModel = scripted("scout") { r -> said("**Found** " + key(itemOf(r.history.first().text))) }
    private val alone = scripted("alone") { r ->
        val item = itemOf(r.history.first().text)
        said(if (set.items.indexOf(item) % 2 == 0) key(item) else "ANSWER: 1.0%")
    }

    private fun models(lead: ModelBackend): (AiConnection) -> ModelBackend {
        val n = AtomicInteger()
        return { _ -> when (n.getAndIncrement()) { 0 -> lead; 1 -> scoutModel; else -> alone } }
    }

    @Test
    fun theScoutsReportsCrossAndTheArmsAreReadAsPairs(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-crew", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val (crew, loop) = h.ai.crewTrial(listOf(set), conn, make = models(lead(Usage(input = 1_000, output = 100))), price = Prices.Price(1.0, 5.0))
        val n = set.items.size
        assertEquals(n, crew.items.count { it.firstPass }, "every crew answer came from its scouts: ${crew.items.filter { !it.firstPass }.map { it.read }}")
        assertEquals(2 * n, crew.scouts)
        assertEquals((n + 1) / 2, loop.items.count { it.firstPass })
        assertTrue(CrewTrial.SPEC.name in offered["lead"].orEmpty())
        assertTrue(CrewTrial.SPEC.name !in offered["alone"].orEmpty() && CrewTrial.SPEC.name !in offered["scout"].orEmpty(), "$offered")
        assertTrue(crew.dollars!! > loop.dollars!!, "the scouts' spend is the crew's")
        val r = CrewTrial.read(crew, loop)
        assertEquals(n / 2, r.onlyCrew)
        assertEquals(0, r.onlyLoop)
        assertTrue(r.words().isNotEmpty())
    }

    @Test
    fun aCrewPastTheBudgetPassesNothing(): Unit = runBlocking {
        val h = TestHolders.make(scope)
        val conn = AiConnection("c-crew", "anthropic", model = "scripted")
        h.neue.update { it.copy(ai = it.ai.copy(connections = listOf(conn), active = conn.id)) }
        val (crew, _) = h.ai.crewTrial(listOf(set), conn, make = models(lead(Usage(input = CrewTrial.BUDGET, output = 1))), price = null)
        assertEquals(0, crew.items.count { it.firstPass })
        assertEquals(set.items.size, crew.overBudget)
        assertEquals(null, crew.dollars, "unpriced, never free")
    }
}
