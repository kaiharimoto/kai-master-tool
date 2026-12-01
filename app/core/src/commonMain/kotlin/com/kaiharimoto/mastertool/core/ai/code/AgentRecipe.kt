package com.kaiharimoto.mastertool.core.ai.code

import com.kaiharimoto.mastertool.core.ai.crew.AgentRole
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.intOrNull

/**
 * An `agent` package (W.4f, `W.md` §5.6): a recipe — instructions, the tools it may use from **an allow-list for agents**
 * (never drawn from `AiTools.readOnly`, which holds outward tools), the library packages it may run, and a step limit of at
 * most 30 — read from the package's answer and pinned by its admitted file. Admitted, it is a role in Phase O: `agent_spawn`
 * starts "agent:<name>". It only looks: it writes no knowledge, code or check; what it finds the calling conversation writes,
 * through the same refusals.
 */
data class AgentRecipe(val instructions: String, val tools: Set<String>, val packages: Set<String>, val steps: Int) {
    /** The role it is: look-only, its tools the recipe's within the allow-list, and its agents' talk. */
    fun role(name: String, summary: String): AgentRole = AgentRole(
        name = PREFIX + name,
        summary = "Ai's own agent: $summary",
        instructions = "## Your role: ${PREFIX + name}\nYou are an agent Ai wrote for this deck. Your tools only read.\n\n" + instructions +
            "\n\nEnd with your report as your last message: **Found**, each with the tool it came from; **Open**, what you could not settle.",
        tools = tools + Roles.TALK,
        steps = steps,
        mostSteps = steps,
        packages = packages,
    )

    companion object {
        const val PREFIX = "agent:"
        const val MOST_STEPS = 30

        /** What an agent of Ai's may use: look-ups and the app's own computations, nothing outward, nothing that writes. */
        val ALLOW: Set<String> = setOf(
            "card_info", "search_cards", "list_decks", "get_deck", "analyze_deck",
            "playbook_search", "playbook_read", "brain_search", "brain_read",
            "run_instrument", "code_run", "calculate", "hand_odds",
        )

        /**
         * The recipe in [answer] ({instructions, tools, packages, steps}), or why not: an unknown tool or one off the allow-list
         * is refused by name, never silently dropped.
         */
        fun read(answer: JsonElement?): Result<AgentRecipe> = runCatching {
            val o = answer as? JsonObject ?: error("an agent answers {instructions, tools, packages, steps}")
            val instructions = (o["instructions"] as? JsonPrimitive)?.takeIf { it.isString }?.content?.trim().orEmpty()
            require(instructions.isNotEmpty()) { "an agent's instructions are its job, in words" }
            require(instructions.length <= 6_000) { "an agent's instructions are at most 6,000 characters" }
            fun strings(key: String) = (o[key] as? JsonArray).orEmpty().map { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content?.trim() ?: error("$key is a list of names") }.toSet()
            val tools = strings("tools")
            require(tools.isNotEmpty()) { "an agent names the tools it uses, from: ${ALLOW.sorted().joinToString()}" }
            (tools - ALLOW).takeIf { it.isNotEmpty() }?.let { error("not tools an agent may hold: ${it.sorted().joinToString()} (only ${ALLOW.sorted().joinToString()})") }
            val packages = strings("packages")
            packages.firstOrNull { !CodePackage.validName(it) }?.let { error("“$it” is not a package's name") }
            require(packages.isEmpty() || "code_run" in tools) { "an agent that runs packages holds code_run" }
            val steps = (o["steps"] as? JsonPrimitive)?.intOrNull ?: 12
            require(steps in 1..MOST_STEPS) { "an agent's steps are 1 to $MOST_STEPS" }
            AgentRecipe(instructions, tools, packages, steps)
        }
    }
}
