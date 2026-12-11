package com.kaiharimoto.mastertool.core.ai.crew

/**
 * The limits on a crew, enforced by code and never by a prompt (`O.md` §3 rule 1, §4.4): how deep, how many in all, how
 * many at once on one connection, how long a task may go. A refusal is words the asking agent reads, never a silent drop.
 */
data class CrewBounds(
    /** The root is 0; a task it starts is 1. */
    val depth: Int = 3,
    /** Tasks of one crew not yet ended: past this many, a spawn waits for reports (O.1's review: a conversation's 25th `delegate` was refused for ever). */
    val tasks: Int = 24,
    /** Tasks in one crew in all, ended ones included: a guard against a loop of spawning, far above any real run. */
    val lifetime: Int = 400,
    /** At once on an API connection, and on a plan's command-line app (whose limits are unknown and low). */
    val atOnceApi: Int = 4,
    val atOnceCli: Int = 1,
    /** No log entry from a running task for this long and it is failed as stalled. */
    val stallMs: Long = 10 * 60_000L,
    /** At most one progress line a task this often. */
    val progressMs: Long = 20_000L,
)

object CrewRules {
    /**
     * Why [parent] may not start a [role] now, or null if it may. [parentRole] is null for the root, which may start any
     * role; an agent may start only the roles its own names.
     */
    fun refusal(crew: CrewSnapshot, parent: String, parentRole: AgentRole?, role: AgentRole?, bounds: CrewBounds): String? = when {
        role == null -> "There is no such role. agent_roles lists them."
        parent != CrewEntry.ROOT && crew.task(parent) == null -> "There is no task $parent in this swarm."
        parentRole != null && role.name !in parentRole.spawns ->
            "A ${parentRole.name} may not start agents of its own${if (parentRole.spawns.isEmpty()) "" else " other than ${parentRole.spawns.joinToString()}"}."
        crew.depth(parent) + 1 > bounds.depth -> "That would be ${crew.depth(parent) + 1} agents deep; a swarm goes at most ${bounds.depth}."
        crew.active.size >= bounds.tasks -> "${crew.active.size} agents are working, the most at once. Wait for their reports (agent_wait) and work with them."
        crew.tasks.size >= bounds.lifetime -> "This conversation has started ${crew.tasks.size} agents, its most. Start a new conversation for more."
        else -> null
    }

    /** The rounds a spawn gets: what it asked for, within the role's own limit; the role's default when it asked none. */
    fun steps(role: AgentRole, asked: Int?): Int = (asked ?: role.steps).coerceIn(1, role.mostSteps)

    /** Whether a task calling the same tool with the same input three times running is going round in circles. */
    fun circling(lastCalls: List<String>): Boolean = lastCalls.size >= 3 && lastCalls.takeLast(3).toSet().size == 1
}
