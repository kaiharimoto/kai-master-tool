package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.crew.ConsultBrief
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.eval.AdvisorTrial
import com.kaiharimoto.mastertool.core.ai.eval.EvalSet
import com.kaiharimoto.mastertool.core.ai.eval.ItemOutcome
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.prefs.AiConnection

/**
 * O.3's measurement run (`O.md` §11, [AdvisorTrial]): every item of [sets] asked twice on [connection] — by [executor] with
 * `consult` offered, its advisor a loop of [advisor]'s with the same look-ups, and by [alone] with nothing more — each
 * answer graded by code, and the two arms read as pairs. Each arm runs on backends of its own ([make]: `newBackend`, never
 * the panel's kept one), closed after. The advised arm's dollars are its executor's and its advisor's together, each at its
 * own [price]; an advisor asked more than [ConsultBrief.DEFAULT_CAP] times in an item is told to decide.
 *
 * Kept nowhere but the reading: it measures the app's design, not the person's connection, so it never joins Test scores'
 * runs. The live run is `AdvisorLiveTrial`, behind [AdvisorTrial.ENV].
 */
suspend fun AiState.advisorTrial(
    sets: List<EvalSet>,
    connection: AiConnection,
    executor: String,
    advisor: String,
    alone: String,
    make: (AiConnection) -> ModelBackend = { newBackend(it) },
    price: (String) -> Prices.Price? = { Prices.of(connection.provider, it) },
): Pair<AdvisorTrial.Arm, AdvisorTrial.Arm> {
    val execModel = make(connection.copy(model = executor))
    val advModel = make(connection.copy(model = advisor))
    val aloneModel = make(connection.copy(model = alone))
    try {
        val advised = mutableListOf<ItemOutcome>()
        val single = mutableListOf<ItemOutcome>()
        var execUsage = Usage()
        var advUsage = Usage()
        var aloneUsage = Usage()
        var consults = 0
        for (item in sets.flatMap { it.items }) {
            var asked = 0
            val t0 = System.currentTimeMillis()
            val (g, said, spent) = answer(execModel, connection, item, executor, listOf(AiTools.consult)) { call ->
                if (call.name.removePrefix("mcp__neue__") != "consult") return@answer null
                if (asked >= ConsultBrief.DEFAULT_CAP) {
                    return@answer Part.ToolResult(call.id, call.name, "No more consults for this question: decide with what you have.", isError = true)
                }
                asked++
                consults++
                val question = ToolArgs.string(call.input, "question").orEmpty()
                val refs = ToolArgs.strings(call.input, "refs")
                val brief = ConsultBrief.build(question + if (refs.isEmpty()) "" else "\n\nCards it names: " + refs.joinToString(", "), emptyList(), "someone answering a test question")
                val (advice, used) = advise(advModel, connection, advisor, brief)
                advUsage += used
                Part.ToolResult(call.id, call.name, ConsultBrief.answer(advice))
            }
            execUsage += spent
            advised += ItemOutcome(item.id, if (g.pass) 1 else 0, 1, g.pass, g.read.take(200), said.takeLast(400), System.currentTimeMillis() - t0)
            val t1 = System.currentTimeMillis()
            val (g2, said2, spent2) = answer(aloneModel, connection, item, alone)
            aloneUsage += spent2
            single += ItemOutcome(item.id, if (g2.pass) 1 else 0, 1, g2.pass, g2.read.take(200), said2.takeLast(400), System.currentTimeMillis() - t1)
        }
        return AdvisorTrial.Arm("advised", advised, Prices.total(listOf(price(executor) to execUsage, price(advisor) to advUsage)), consults) to
            AdvisorTrial.Arm("alone", single, Prices.total(listOf(price(alone) to aloneUsage)))
    } finally {
        listOf(execModel, advModel, aloneModel).forEach { closeBackend(it) }
    }
}

/** An advisor's loop for the trial: the look-ups only, the advisor's own instructions, its answer and what it spent. */
private suspend fun AiState.advise(model: ModelBackend, connection: AiConnection, modelName: String, brief: String): Pair<String, Usage> {
    val look = tools.filter { it.name in EVAL_TOOLS }
    var said = ""
    var spent = Usage()
    val runner = ToolRunner { call ->
        if (call.name.removePrefix("mcp__neue__") in EVAL_TOOLS) host.run(call)
        else Part.ToolResult(call.id, call.name, "An advisor here can only look up.", isError = true)
    }
    AgentLoop(model, runner, maxSteps = Roles.ADVISOR.steps, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(TurnRequest(PromptBuilder.helper(name, files.soul(name)) + "\n\n" + Roles.ADVISOR.instructions, listOf(ChatTurn.user(brief)), look, modelName, Roles.ADVISOR.effort))
        .tracedFor(this, "consult", "advisor-trial", connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Done -> spent = e.usage
                is AgentEvent.Failed -> said = "(the advisor failed: ${e.message})"
                else -> Unit
            }
        }
    return said.ifBlank { "(the advisor gave no answer)" } to spent
}
