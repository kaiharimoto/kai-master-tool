package com.kaiharimoto.mastertool.core.ai.crew

import com.kaiharimoto.mastertool.core.ai.AiTools

/**
 * What kind of agent a task is (Phase O, `docs/phases/O.md` §4.1): its instructions, the tools it may hold — intersected
 * with what the person's tiers allow when it starts — how hard it thinks, how long it may go, and whom it may start.
 * Frozen per role, so every task of a role on one model shares a cached prompt.
 */
data class AgentRole(
    val name: String,
    /** One line for `agent_roles` and the Crew strip. */
    val summary: String,
    /** The role's own words, after the helper's prompt. */
    val instructions: String,
    /** Every tool it may be offered; never more than this. */
    val tools: Set<String>,
    val effort: String = "medium",
    /** Its default rounds of tools, and the most a spawn may ask for. */
    val steps: Int = 12,
    val mostSteps: Int = 30,
    /** The roles it may start itself; empty for one that only works. */
    val spawns: Set<String> = emptySet(),
    /** It changes nothing: its tools only read. */
    val looksOnly: Boolean = true,
)

object Roles {
    /** What a scout may not hold even though it only reads: the panel's own context, which is not its conversation. */
    private val NOT_A_SCOUTS = setOf("context_status")

    /** What every agent holds to hear its crew (O.1's review: the footer named agent_inbox, which no scout held). */
    val TALK: Set<String> = setOf("agent_inbox", "agent_send")

    /**
     * Reads and reports, changing nothing (O.1): research across lists, a web, an archetype, the rulings — handed out by
     * the dozen and joined. `delegate` is one scout, waited for.
     */
    val SCOUT = AgentRole(
        name = "scout",
        summary = "Reads and reports; changes nothing.",
        instructions = """
            ## Your role: scout
            You are one of several agents working at once on a larger job; the one who sent you joins your report with the
            others'. Do exactly the job in your brief, no more. Your tools only read.
            - Look things up with tools; never answer from memory what a tool can tell you.
            - End with your report as your last message, nothing after it:
              **Found** — each finding on its own line, with where it came from (the tool and what you asked it).
              **Open** — what you could not settle, and why.
            - Messages from the agent who sent you may arrive with a tool's answer ("new messages: agent_inbox"): read them,
              they may change your job.
        """.trimIndent(),
        tools = AiTools.readOnly - NOT_A_SCOUTS + TALK,
        effort = "medium",
        steps = 12,
        mostSteps = 30,
    )

    /**
     * The app's own checks run on the supervisor (W.2a): code, never a model — no tools, no words, starting no one. Not
     * among [ALL], so no agent can start one by name; only the app's `brain_check` does.
     */
    val CHECKER = AgentRole(
        name = "checker",
        summary = "The app checking the brain by running it; no model.",
        instructions = "",
        tools = emptySet(),
        steps = 1,
        mostSteps = 1,
    )

    /**
     * An advisor (O.3a, `O.md` §6): asked one question by `consult`, it reads and gives its opinion. Look-only, holding no
     * write and no spawn — no `consult`, no `delegate`, no crew tools, so an advisor never asks another. Not among [ALL]: only
     * `consult` starts one.
     */
    val ADVISOR = AgentRole(
        name = "advisor",
        summary = "Gives an opinion on one question; changes nothing.",
        instructions = """
            ## Your role: advisor
            Another assistant asks you one question; your answer is an opinion they will check before they rely on it. Your
            tools only read.
            - Read what the brief gives you, and look things up with tools where it matters; never invent a card's text, a
              ruling or a number.
            - Say how sure you are and why, and what would change your mind.
            - Answer in a few short paragraphs, the recommendation first. End there.
        """.trimIndent(),
        tools = AiTools.readOnly - NOT_A_SCOUTS,
        effort = "high",
        steps = 8,
        mostSteps = 12,
    )

    val ALL: List<AgentRole> = listOf(SCOUT)

    fun named(name: String?): AgentRole? = ALL.firstOrNull { it.name.equals(name?.trim(), ignoreCase = true) }
}
