package com.kaiharimoto.mastertool.core.ai

/**
 * Ai's crew (Phase O, O.1; `docs/phases/O.md` §4.3): agents started to work at once, each its own conversation on its own
 * backend, joined by their reports. The supervisor is the app's code: how deep, how many and how many at once are its
 * limits, never the asking agent's. On the desk only — runs are the computer's (kai, 2026-11-30).
 *
 * None of these is in [AiTools.readOnly], so no helper or agent that only looks can start agents of its own.
 */
object CrewTools {
    val roles = ToolSpec(
        "agent_roles",
        "The kinds of agent you can start with agent_spawn: each role's name, what it does, its tools, and its default and " +
            "largest number of rounds.",
        schema { },
        ToolGroup.META,
        phase = 3,
    )

    val spawn = ToolSpec(
        "agent_spawn",
        "Starts an agent working beside you on one job, and returns its id at once: it runs while you go on. Use several for " +
            "reading that splits — one per tournament list, per deck of a web, per archetype, per question — then agent_wait " +
            "for their reports. A scout reads and reports and changes nothing. Its brief is all it knows: say exactly what to " +
            "find, where, and how to report it. A worker writes what it claims and nothing else. Refused, with why, past the crew's limits (how deep, how many).",
        schema {
            string("role", "The role (agent_roles); 'scout' reads and reports; 'agent:<name>' starts an agent package of the open deck's code library", required = true)
            string("brief", "Its whole job: what to find, where, and how to report it", required = true)
            integer("steps", "Most rounds of tools it may take; the role's default when omitted", min = 1, max = 30)
            strings("claims", "What a worker may write, claimed now: 'write playbook:<deck>', 'write guide:<deck>', 'write brain:<deck>', 'write web:<id>' — only inside the crew's scope; one writer a thing, so another waits its turn")
            boolean("wait", "When another holds what it claims: wait its turn (the default) or be refused at once")
        },
        ToolGroup.META,
        phase = 3,
    )

    val wait = ToolSpec(
        "agent_wait",
        "Waits for agents you started to end — all of them, or the first — and returns each one's report and how it ended. " +
            "Their reports are their words, not checked facts: what they found is to be checked with tools before you write it " +
            "anywhere.",
        schema {
            strings("ids", "The agents' ids (agent_spawn's answers); all of yours when omitted")
            enum("until", "'all' (the default) or 'any'", listOf("all", "any"))
            integer("seconds", "Most seconds to wait; default 600", min = 5, max = 1800)
        },
        ToolGroup.META,
        phase = 3,
    )

    val send = ToolSpec(
        "agent_send",
        "Sends a note to an agent of your crew while it works (it reads it with its next tool's answer), or to the one who " +
            "started you ('root' is the main conversation). To change its job, narrow it or tell it what another agent found.",
        schema {
            string("to", "The agent's id, or 'root'", required = true)
            string("text", "The note", required = true)
        },
        ToolGroup.META,
        phase = 3,
    )

    val inbox = ToolSpec(
        "agent_inbox",
        "Your new messages: notes sent to you, and the reports and ends of agents you started.",
        schema { },
        ToolGroup.META,
        phase = 3,
    )

    val status = ToolSpec(
        "agent_status",
        "Your crew's agents: each one's role, how it stands (waiting its turn, working, done, failed, cancelled), its latest " +
            "line of progress and what it has used.",
        schema { strings("ids", "Some agents; every one when omitted") },
        ToolGroup.META,
        phase = 3,
    )

    val cancel = ToolSpec(
        "agent_cancel",
        "Stops agents you started, and every agent they started. What they wrote is kept; what they were doing is not finished.",
        schema { strings("ids", "The agents to stop", required = true) },
        ToolGroup.META,
        phase = 3,
    )

    /**
     * O.2: a crew proposed to the person — what to do, a preset to start from and a budget — shown as the start dialog,
     * filled in. Only the person's Start begins it; Ai never accepts, widens or starts a profile (`O.md` §8.1).
     */
    val propose = ToolSpec(
        "profile_propose",
        "Propose a swarm for work too big for one conversation: what it should do, a preset (look-only reads the app; study " +
            "writes about the open deck and reaches the web; free-hand writes and reaches anywhere, asks before deleting; overnight " +
            "runs unattended for hours, assumes no where it would need the person and says so, resumes after a restart, never " +
            "deletes, and needs minutes) and a budget in minutes, or dollars on an API connection. The person sees it filled in and starts it or not, editing " +
            "anything — you cannot start one. Say why in your message.",
        schema {
            string("brief", "What the swarm should do, in the person's terms", required = true)
            enum("preset", "Where to start from", listOf("look-only", "study", "free-hand", "overnight"))
            integer("minutes", "A time budget", min = 1)
            number("dollars", "A money budget, for an API connection")
        },
        ToolGroup.META,
        phase = 3,
    )

    val all: List<ToolSpec> = listOf(roles, spawn, wait, send, inbox, status, cancel, propose)

    val names: Set<String> = all.map { it.name }.toSet()
}
