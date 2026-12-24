package com.kaiharimoto.neue.ai.crew

import com.kaiharimoto.neue.ai.AiCodeTools
import com.kaiharimoto.mastertool.core.ai.code.AgentRecipe
import com.kaiharimoto.mastertool.core.ai.crew.Claim
import com.kaiharimoto.mastertool.core.ai.CrewTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.mastertool.core.ai.crew.RunProfile
import com.kaiharimoto.mastertool.core.ai.crew.TaskView
import com.kaiharimoto.mastertool.core.ai.web.Untrusted
import com.kaiharimoto.neue.ai.AiState
import com.kaiharimoto.neue.ai.MetaAnswer
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.serialization.json.JsonObject

/**
 * The crew's tools (Phase O, O.1): starting agents, waiting for them, talking with them. The caller is the panel's
 * conversation or an agent of its crew ([CrewRun] in the context); what it may start is the supervisor's to decide.
 */
internal class AiCrewTools(private val ai: AiState) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    suspend fun run(name: String, i: JsonObject): MetaAnswer? {
        if (name !in CrewTools.names) return null
        if (!ai.crews.here) return fail("Agents run on the desktop app only; on a phone or tablet, do the work yourself.")
        val me = currentCoroutineContext()[CrewRun]
        val conversation = me?.crew ?: ai.session?.id ?: return fail("Agents belong to a conversation: there is none yet.")
        val self = me?.task ?: CrewEntry.ROOT
        val crew = ai.crews.of(conversation)
        return when (name) {
            "agent_roles" -> MetaAnswer(
                Roles.ALL.joinToString("\n\n") { r ->
                    "${r.name}: ${r.summary} Rounds: ${r.steps} by default, at most ${r.mostSteps}. " +
                        "Starts agents: ${if (r.spawns.isEmpty()) "none" else r.spawns.joinToString()}. Tools: ${r.tools.sorted().joinToString()}."
                } + "\n\nagent:<name>: an agent package of the open deck's code library (code_list lists them), admitted on this " +
                    "device — it only looks, with the tools and packages its recipe names.",
                "Read the roles",
            )
            "agent_spawn" -> {
                val asked = ToolArgs.string(i, "role").orEmpty().trim()
                // An agent Ai wrote for the deck (W.4f): its recipe, admitted on this device, is the role.
                val role = if (asked.startsWith(AgentRecipe.PREFIX)) {
                    val deck = ai.h.builder.deckId ?: return fail("An agent of Ai's code belongs to a saved deck: open it in the builder.")
                    AiCodeTools.agentRole(ai.h, ai, deck, asked).getOrElse { return fail("Not started: ${it.message}") }
                } else {
                    Roles.named(asked)
                }
                val words = ToolArgs.strings(i, "claims")
                val claims = words.map { w -> Claim.parse(w) ?: return fail("“$w” names nothing a task can claim: 'write playbook:<deck>', 'write guide:<deck>', 'write brain:<deck>', 'write web:<id>'.") }
                if (claims.any { it.write } && role?.looksOnly == true) return fail("A ${role.name} only reads: start a worker to write.")
                val s = ai.crews.spawn(
                    me, conversation, role, ToolArgs.string(i, "brief").orEmpty(), ToolArgs.int(i, "steps"),
                    claims = claims, waitClaims = ToolArgs.bool(i, "wait") ?: true,
                )
                s.task?.let { MetaAnswer("Started $it (${role!!.name}). It works while you go on; agent_wait for its report.", "Started $it, a ${role.name}") }
                    ?: fail(s.refused ?: "Not started.")
            }
            "agent_wait" -> {
                val mine = crew.snapshot().children(self).map { it.id }
                val ids = ToolArgs.strings(i, "ids").ifEmpty { mine }.filter { it in mine }
                if (ids.isEmpty()) return fail("You have no agents to wait for.")
                val all = ToolArgs.string(i, "until") != "any"
                val seconds = (ToolArgs.int(i, "seconds") ?: 600).coerceIn(5, 1800)
                val got = crew.wait(ids, all, seconds * 1000L, waiter = self)
                // What the reports say is in this answer: read. A note is in no report, so it is handed over beside them (B442).
                val notes = crew.inbox(self).filter { it.kind == CrewEntry.NOTE }.map(::message)
                MetaAnswer((got.map(::report) + notes).joinToString("\n\n"), "${got.count { it.state.ended }} of ${got.size} agents ended")
            }
            "agent_send" -> {
                val to = ToolArgs.string(i, "to").orEmpty().trim()
                val now = crew.snapshot()
                // The one who started you (the root has none), or an agent you started.
                val allowed = to == now.task(self)?.parent || now.task(to)?.parent == self
                if (!allowed) return fail("You may write to the agents you started and to the one who started you.")
                // A note carries its sender's taint (the red team of O.4d): whoever reads it took in what the sender read. The
                // root is a task in the taint too (REDTEAM X2, S5), both ways.
                ai.crews.reviews.inherit(conversation, to, listOf(self))
                crew.send(self, to, ToolArgs.string(i, "text").orEmpty())?.let { fail(it) } ?: MetaAnswer("Sent to $to.", "Note to $to")
            }
            "agent_inbox" -> {
                val got = crew.inbox(self)
                if (got.isEmpty()) {
                    MetaAnswer("No new messages.", "No new messages")
                } else {
                    MetaAnswer(
                        got.joinToString("\n\n", transform = ::message),
                        "${got.size} new messages",
                    )
                }
            }
            "agent_status" -> {
                val s = crew.snapshot()
                val ids = ToolArgs.strings(i, "ids")
                val rows = s.tasks.filter { ids.isEmpty() || it.id in ids }
                MetaAnswer(
                    if (rows.isEmpty()) "No agents yet." else rows.joinToString("\n") { t ->
                        "${t.id} (${t.role}, from ${t.parent}): ${t.state.word}" +
                            (if (t.progress.isNotBlank() && !t.state.ended) " — ${t.progress}" else "") +
                            " — ${t.spent.read + t.spent.output} tokens" + (if (t.why.isNotBlank()) " — ${t.why}" else "")
                    },
                    "Swarm: ${s.active.size} working",
                )
            }
            "agent_cancel" -> {
                val mine = crew.snapshot().children(self).map { it.id }.toSet()
                val ids = ToolArgs.strings(i, "ids").filter { it in mine }
                if (ids.isEmpty()) return fail("Name agents you started.")
                val n = crew.cancel(ids)
                MetaAnswer("Stopped $n agent${if (n == 1) "" else "s"}.", "Stopped $n agents")
            }
            "profile_propose" -> {
                // The panel's conversation proposes to the person; an agent reports to its starter instead.
                if (me != null) return fail("Only the conversation the person is in proposes a swarm: say it in your report.")
                val brief = ToolArgs.string(i, "brief").orEmpty().trim()
                if (brief.isEmpty()) return fail("Say what the swarm should do.")
                ai.crewProposal = CrewProposal(
                    brief = brief,
                    preset = ToolArgs.string(i, "preset")?.takeIf { it in RunProfile.PRESETS } ?: RunProfile.LOOK_ONLY,
                    minutes = ToolArgs.int(i, "minutes"),
                    dollars = ToolArgs.double(i, "dollars"),
                )
                ai.crewStartOpen = true
                MetaAnswer(
                    "Shown to the person as the swarm's start, filled in. They start it, edit it or close it; you cannot start it. " +
                        "If they start it, a new conversation begins with it.",
                    "Proposed a swarm",
                )
            }
            else -> null
        }
    }

    /** One message as it is read, its sender's words in an envelope. */
    private fun message(e: CrewEntry): String = Untrusted.wrap("agent:${e.from}", "${e.kind} from ${e.from}: ${e.text}".trim())

    /** One agent's end as its starter reads it: its words in an envelope — a report, never a checked fact. */
    private fun report(t: TaskView): String = buildString {
        append("${t.id} (${t.role}): ${t.state.word}")
        if (t.why.isNotBlank()) append(" — ${t.why}")
        if (t.report.isNotBlank()) append("\n").append(Untrusted.wrap("agent:${t.id}", t.report))
        if (!t.state.ended && t.progress.isNotBlank()) append("\nLatest: ${t.progress}")
    }
}
