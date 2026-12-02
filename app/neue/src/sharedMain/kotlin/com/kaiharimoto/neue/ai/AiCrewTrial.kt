package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.eval.CrewTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock

/**
 * O.md §11's fan-out measure run ([CrewTrial], 2026-12): every item of [sets] asked twice on [connection]'s model — by a lead
 * offered [CrewTrial.SPEC], its scouts look-only loops of their own run at once, and by one loop with the look-ups alone —
 * each item held to [CrewTrial.BUDGET] tokens, lead and scouts together, graded by code, and the two arms read as pairs. Each
 * arm runs on backends of its own ([make]), closed after; every loop is traced. The reading is kept nowhere: it measures the
 * app's design. API connections only.
 */
suspend fun AiState.crewTrial(
    sets: List<EvalSet>,
    connection: AiConnection,
    make: (AiConnection) -> ModelBackend = { newBackend(it) },
    price: Prices.Price? = Prices.of(connection.provider, connection.model),
): Pair<CrewTrial.Arm, CrewTrial.Arm> {
    val lead = make(connection)
    val scoutModel = make(connection)
    val alone = make(connection)
    try {
        val crew = mutableListOf<ItemOutcome>()
        val single = mutableListOf<ItemOutcome>()
        var crewUsage = Usage()
        var aloneUsage = Usage()
        var scouts = 0
        var overCrew = 0
        var overLoop = 0
        for (item in sets.flatMap { it.items }) {
            val lock = Mutex()
            var scoutsSpent = Usage()
            val t0 = System.currentTimeMillis()
            val (g, said, spent) = answer(lead, connection, item, extra = listOf(CrewTrial.SPEC)) { call ->
                if (call.name.removePrefix("mcp__neue__") != CrewTrial.SPEC.name) return@answer null
                if (CrewTrial.tokens(scoutsSpent) > CrewTrial.BUDGET) {
                    return@answer Part.ToolResult(call.id, call.name, "The budget for this question is spent: answer with what you have.", isError = true)
                }
                val questions = ToolArgs.strings(call.input, "questions").filter { it.isNotBlank() }.take(CrewTrial.SCOUTS)
                if (questions.isEmpty()) return@answer Part.ToolResult(call.id, call.name, "Give each scout a question.", isError = true)
                val reports = coroutineScope {
                    questions.map { q ->
                        async {
                            val (report, used) = scout(scoutModel, connection, q)
                            lock.withLock { scoutsSpent += used }
                            q to report
                        }
                    }.awaitAll()
                }
                scouts += questions.size
                Part.ToolResult(call.id, call.name, reports.joinToString("\n\n") { (q, r) -> "Scout asked: $q\n$r" })
            }
            val whole = spent + scoutsSpent
            crewUsage += whole
            val out = ItemOutcome(item.id, if (g.pass) 1 else 0, 1, g.pass, g.read.take(200), said.takeLast(400), System.currentTimeMillis() - t0)
            if (CrewTrial.tokens(whole) > CrewTrial.BUDGET) overCrew++
            crew += CrewTrial.held(out, CrewTrial.tokens(whole))
            val t1 = System.currentTimeMillis()
            val (g2, said2, spent2) = answer(alone, connection, item)
            aloneUsage += spent2
            val out2 = ItemOutcome(item.id, if (g2.pass) 1 else 0, 1, g2.pass, g2.read.take(200), said2.takeLast(400), System.currentTimeMillis() - t1)
            if (CrewTrial.tokens(spent2) > CrewTrial.BUDGET) overLoop++
            single += CrewTrial.held(out2, CrewTrial.tokens(spent2))
        }
        return CrewTrial.Arm("crew", crew, Prices.total(listOf(price to crewUsage)), CrewTrial.tokens(crewUsage), scouts, overCrew) to
            CrewTrial.Arm("loop", single, Prices.total(listOf(price to aloneUsage)), CrewTrial.tokens(aloneUsage), overBudget = overLoop)
    } finally {
        listOf(lead, scoutModel, alone).forEach { closeBackend(it) }
    }
}

/** One scout of the trial: the look-ups only, the scout's own instructions, its report and what it spent. */
private suspend fun AiState.scout(model: ModelBackend, connection: AiConnection, question: String): Pair<String, Usage> {
    val look = tools.filter { it.name in EVAL_TOOLS }
    var said = ""
    var spent = Usage()
    val runner = ToolRunner { call ->
        if (call.name.removePrefix("mcp__neue__") in EVAL_TOOLS) host.run(call)
        else Part.ToolResult(call.id, call.name, "A scout here can only look up.", isError = true)
    }
    AgentLoop(model, runner, maxSteps = Roles.SCOUT.steps, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(TurnRequest(PromptBuilder.helper(name, files.soul(name)) + "\n\n" + Roles.SCOUT.instructions, listOf(ChatTurn.user(question)), look, connection.model, Roles.SCOUT.effort))
        .tracedFor(this, "scout", "crew-trial", connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                // Every call's usage, a failed ask's too (the review of the brain's finish), not only a finished one's.
                is AgentEvent.Round -> spent += e.usage
                is AgentEvent.Failed -> said = "(the scout failed: ${e.message})"
                else -> Unit
            }
        }
    return said.ifBlank { "(the scout gave no report)" } to spent
}
