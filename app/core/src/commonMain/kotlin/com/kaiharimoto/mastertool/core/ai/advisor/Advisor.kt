package com.kaiharimoto.mastertool.core.ai.advisor

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.providers.Prices

/**
 * O.3b: Anthropic's advisor tool (`advisor_20260301`, beta `advisor-tool-2026-03-01`) — a stronger model the executor may
 * consult mid-turn. Offered only where both ends are Anthropic, the pair is valid by [PAIRS], both models are priced (so its
 * cost is never uncounted), and — once a conversation has used one — only that same advisor, on every later request
 * (an edit to the tool is a 400 on Fable/Mythos 5.2, and a pending call needs the tool).
 */
object Advisor {
    const val TYPE = "advisor_20260301"
    const val NAME = "advisor"
    const val BETA = "advisor-tool-2026-03-01"

    /** Where the advisor's own block is kept in a turn: the beta wire's opaque, never the plain wire's. */
    const val PROVIDER = "anthropic-beta"

    /** The iteration type the API reports an advisor call's tokens under. */
    const val ITERATION = "advisor_message"

    // The valid pairs, copied exactly from the Claude API reference (shared/tool-use-concepts.md, "Server-Side Tools:
    // Advisor"), as read on 2026-12-01. Executor (the request's model) → the advisors it accepts; anything else is a 400.
    private val UP_TO_SONNET_4_6 = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5", "claude-opus-4-8", "claude-opus-4-7", "claude-opus-4-6", "claude-sonnet-5-5",
        "claude-sonnet-5", "claude-haiku-5-5", "claude-sonnet-4-6",
    )
    private val SONNET_5 = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5", "claude-opus-4-8", "claude-opus-4-7", "claude-sonnet-5-5", "claude-sonnet-5",
        "claude-haiku-5-5",
    )
    private val OPUS_4_6 = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5", "claude-opus-4-8", "claude-opus-4-7", "claude-opus-4-6", "claude-sonnet-5-5",
        "claude-sonnet-5", "claude-haiku-5-5",
    )
    private val OPUS_4_7 = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5", "claude-opus-4-8", "claude-opus-4-7", "claude-sonnet-5-5",
    )
    private val FIVE = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5",
    )
    private val FIVE_ONE = listOf("claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1")
    private val FIVE_TWO = listOf("claude-mythos-5-2", "claude-fable-5-2")
    private val SONNET_5_5 = listOf(
        "claude-mythos-5-2", "claude-fable-5-2", "claude-mythos-5-1", "claude-fable-5-1", "claude-mythos-5", "claude-fable-5",
        "claude-opus-5-5", "claude-opus-5", "claude-sonnet-5-5",
    )

    val PAIRS: Map<String, List<String>> = mapOf(
        "claude-haiku-4-5" to UP_TO_SONNET_4_6,
        "claude-sonnet-4-6" to UP_TO_SONNET_4_6,
        "claude-sonnet-5" to SONNET_5,
        "claude-haiku-5-5" to SONNET_5,
        "claude-opus-4-6" to OPUS_4_6,
        "claude-opus-4-7" to OPUS_4_7,
        "claude-opus-4-8" to OPUS_4_7,
        "claude-opus-5-5" to FIVE,
        "claude-opus-5" to FIVE,
        "claude-fable-5" to FIVE,
        "claude-mythos-5" to FIVE,
        "claude-fable-5-1" to FIVE_ONE,
        "claude-mythos-5-1" to FIVE_ONE,
        "claude-fable-5-2" to FIVE_TWO,
        "claude-mythos-5-2" to FIVE_TWO,
        "claude-sonnet-5-5" to SONNET_5_5,
    )

    /** A model id as the table names it: a date suffix or a context-window mark ("[1m]") taken off. */
    fun base(model: String): String = model.trim().substringBefore('[').replace(Regex("-\\d{8}$"), "")

    /** Whether [executor] accepts [advisor], by the table; a model the table does not hold is never paired. */
    fun valid(executor: String, advisor: String): Boolean = PAIRS[base(executor)]?.contains(base(advisor)) == true

    /**
     * The advisor to put on a request, or null for none. [chosen] is the connection's setting ("" for none); [used] is the
     * advisor the conversation already sent (set once: never another, never dropped while it is valid — a pending call
     * needs the tool). [priced] says whether a model's calls can be priced.
     */
    fun offer(
        provider: String,
        executor: String,
        chosen: String,
        used: String?,
        mode: String,
        /** Whether the model has answered in this conversation yet. */
        answered: Boolean = false,
        priced: (String) -> Boolean,
    ): String? {
        // The advisor reads the executor's whole transcript (h2b's review): never where something is held out or a seat is
        // alone — a course study, first principles, a match or the table, a crew's task.
        if (mode in NEVER) return null
        if (provider != "anthropic") return null
        // Set once, from the start (the review of 46658159): a tool added to a conversation the model has already answered in
        // changes its tools mid-way — its thinking blocks no longer stand, and some models refuse the request. A conversation
        // begun without it carries on without it; the next one begins with it.
        val advisor = used?.takeIf { it.isNotBlank() } ?: (if (answered) null else chosen.trim().takeIf { it.isNotEmpty() }) ?: return null
        if (!valid(executor, advisor)) return null
        if (!priced(executor) || !priced(advisor)) return null
        return advisor
    }

    /** The advisors Settings offers for [executor]: the table's, those with a price; empty off Anthropic. */
    fun choices(provider: String, executor: String, priced: (String) -> Boolean): List<String> =
        if (provider != "anthropic") emptyList() else PAIRS[base(executor)].orEmpty().filter(priced)

    /** Why [chosen] cannot advise [executor] here, in words for Settings; null when it can. */
    fun refusal(provider: String, executor: String, chosen: String, priced: (String) -> Boolean): String? = when {
        chosen.isBlank() -> null
        provider != "anthropic" -> "The advisor is Anthropic's own tool: it needs an Anthropic connection."
        !valid(executor, chosen) -> "$chosen cannot advise $executor: the advisor must be at least as capable, by Anthropic's table."
        !priced(executor) || !priced(chosen) -> "The app has no price for one of these models, so the advisor's cost could not be counted."
        else -> null
    }

    /**
     * The modes the advisor is never offered in, whatever the setting: a course study (its held-out replays), first
     * principles (no outside help), Ai vs Ai and the duel table (a seat's hidden hand), a crew's agent.
     */
    val NEVER: Set<String> = setOf(
        AiSession.MODE_COURSE, AiSession.MODE_PRINCIPLES, AiSession.MODE_MATCH, AiSession.MODE_DUEL, AiSession.MODE_AGENT,
    )

    /** One advisor call's tokens, as the API reports it in the round's iterations. */
    data class Iteration(val model: String, val usage: Usage)

    /**
     * The round's use with the advisor's calls folded in (the review of the plan, 1): tokens summed, and its cost the
     * executor's at its price plus each advisor call's at the advisor's. Null cost when any part has no price.
     */
    fun fold(provider: String, executor: String, own: Usage, advisors: List<Iteration>): Usage {
        // Every round priced, the advisor called in it or not (the review of 46658159): a round left unpriced beside priced
        // ones counted as nothing in every total the rounds are added into.
        val tokens = advisors.fold(own.copy(costUsd = null)) { acc, it -> acc + it.usage.copy(costUsd = null) }
        val parts = listOf(executor to own) + advisors.map { it.model to it.usage }
        val costs = parts.map { (m, u) -> u.costUsd ?: Prices.of(provider, m)?.let { Prices.cost(it, u) } }
        return tokens.copy(
            costUsd = if (costs.any { it == null }) null else costs.sumOf { it!! },
            // The advisor's reading is its own, never the executor's window.
            advisorRead = advisors.sumOf { it.usage.read },
        )
    }
}
