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
    /** W.4f: an agent of Ai's code runs only these packages of the deck's library with `code_run`. */
    val packages: Set<String> = emptySet(),
)

object Roles {
    /** What a scout may not hold even though it only reads: the panel's own context, which is not its conversation. */
    private val NOT_A_SCOUTS = setOf("context_status")

    /** What every agent holds to hear its crew (O.1's review: the footer named agent_inbox, which no scout held). */
    val TALK: Set<String> = setOf("agent_inbox", "agent_send")

    /** What a worker may write, each under a claim (`ClaimScope.needed`): the brain's knowledge, and proposals. */
    val WRITES: Set<String> = setOf("playbook_write", "playbook_check", "memory", "brain_check", "code_propose", "code_admit", "deck_propose", "fx_request")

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

    /**
     * Works on the brain (O.4b): reads like a scout and writes **only what it claimed at its start** — a playbook, a guide,
     * a brain, a web's notes — the host checking each write against its claims and its claims against the crew's scope. A
     * change to a deck's cards is a proposal for the person. It never drives the screen.
     */
    val WORKER = AgentRole(
        name = "worker",
        summary = "Writes what it claimed at its start (a playbook, a guide, a brain); proposes deck changes; never the screen.",
        instructions = """
            ## Your role: worker
            You are one of several agents working at once on a larger job; the one who sent you joins your report with the
            others'. Do exactly the job in your brief. You may write only what you claimed when you were started — anything
            else is refused, with why.
            - Look things up with tools before you write; a number goes in only as a tool computed it, else "(estimate)".
            - A change to a deck's cards is never yours to make: deck_propose it; the person applies it.
            - You work without the screen: read decks with the tools, never by opening them.
            - End with your report as your last message, nothing after it:
              **Wrote** — each thing you wrote, where, and why.
              **Proposed** — each deck change you proposed.
              **Open** — what you could not settle, and why.
        """.trimIndent(),
        tools = AiTools.readOnly - NOT_A_SCOUTS - ClaimScope.HEADLESS + TALK + WRITES,
        effort = "medium",
        steps = 16,
        mostSteps = 30,
        looksOnly = false,
    )

    /**
     * Sleep with Ai and Deep (W.3, as a role in O.5a): the app's own run of a sleep on the supervisor — its model reached
     * only through the sleep's one tool, served by a tool server of its own; every op judged by `SleepGate` and waiting for
     * the person's Keep. Not among [ALL]: only the brain's Sleep starts one.
     */
    val SLEEPER = AgentRole(
        name = "sleeper",
        summary = "Ai tidying one deck's brain for the person's review.",
        instructions = "",
        tools = emptySet(),
        steps = 1,
        mostSteps = 1,
    )

    /**
     * A course study run as a crew's task (h2b, behind `AiPrefs.studyAsCrew`): the study's own steps, each its own
     * conversation as before, under the crew's profile and mode as well as the study's rule. Its tools are the study step's,
     * judged by the host as a study's; it starts no one. Not among [ALL]: only the course study starts one.
     */
    val STUDENT = AgentRole(
        name = "student",
        summary = "Ai studying one course into one deck's guide, notes and playbook.",
        instructions = "",
        tools = emptySet(),
        steps = 1,
        mostSteps = 1,
        looksOnly = false,
    )

    /**
     * Shootout's requests (O.5b): a hand judged, the deck read — the app's own task, its model holding only that request's
     * one tool, served by a server of its own on a plan. Not among [ALL]: only Shootout starts one; never on Codex where
     * its test is held out (`BlindWork`).
     */
    val JUDGE = AgentRole(
        name = "judge",
        summary = "Ai judging one Shootout hand, or reading the deck, for the person's ratings.",
        instructions = "",
        tools = emptySet(),
        steps = 1,
        mostSteps = 1,
    )

    /**
     * O.5c: one seat of an Ai vs Ai match, each of its cues run as the app's own task of the match's crew — seen in its block
     * and stopped by its Stop. The seat is still its own session under `MatchReferee`: this role holds no tool of the crew's,
     * claims nothing and runs under no profile, and nothing of it is shown to the other seat or kept as crew history. Not
     * among [ALL]: only a match starts one.
     */
    /** The start of a match's crew id (O.5c). */
    const val MATCH_CREW = "match-"

    val SEAT = AgentRole(
        name = "match-seat",
        summary = "One seat of an Ai vs Ai match, playing its own deck through the table alone.",
        instructions = "",
        tools = emptySet(),
        steps = 1,
        mostSteps = 1,
    )

    /**
     * The critic of Ai's code (W.4c): handed a package that passed the gates, it may only veto. Its one tool is its verdict,
     * served by a tool server of its own; it reads nothing else, writes nothing, starts no one. Not among [ALL]: only
     * `code_propose` and `code_admit` start one (never `code_run`, which only reads). Never on Codex.
     */
    val CRITIC = AgentRole(
        name = "critic",
        summary = "Reads a package of Ai's code that passed the tests, and may only veto it.",
        instructions = "",
        tools = emptySet(),
        effort = "high",
        steps = 3,
        mostSteps = 3,
    )

    /**
     * The advisor's Keep (Phase X, `X.md` §5.4; kai's word for it is "the advisor"): in a Heavy Swarm campaign it decides keep,
     * undo or hold on a draft that passed the code gates, through its one tool `swarm_verdict`, served by a tool server of
     * its own. It reaches nothing outside the app, writes nothing, starts no one, and its Keep never raises a state. Not
     * `consult`'s advisor, and not among [ALL]: only a campaign starts one. Never on Codex for blind work.
     */
    val KEEPER = AgentRole(
        name = "keeper",
        summary = "The advisor: keeps, undoes or holds what a Heavy Swarm campaign drafted, after the app's gates.",
        instructions = "",
        tools = emptySet(),
        effort = "high",
        steps = 3,
        mostSteps = 3,
    )

    /**
     * Heavy Swarm's planner (`X.md` §8): once a cycle it reads the app's board and proposes work through `swarm_propose`, on a
     * tool server of its own; code admits or refuses each item. It reads nothing else, writes nothing, starts no one. Not
     * among [ALL]: only a campaign starts one.
     */
    val PLANNER = AgentRole(
        name = "planner",
        summary = "Proposes a Heavy Swarm cycle's work from the app's board; the app admits or refuses each item.",
        instructions = "",
        tools = emptySet(),
        effort = "high",
        steps = 3,
        mostSteps = 3,
    )

    val ALL: List<AgentRole> = listOf(SCOUT, WORKER)

    fun named(name: String?): AgentRole? = ALL.firstOrNull { it.name.equals(name?.trim(), ignoreCase = true) }
}
