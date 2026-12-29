package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AgentEvent
import com.kaiharimoto.mastertool.core.ai.AgentLoop
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.CardWords
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Resolved
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolRunner
import com.kaiharimoto.mastertool.core.ai.ToolTiers
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.check.FactCheck
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.prompt.PromptBuilder
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import kotlinx.coroutines.launch
import com.kaiharimoto.mastertool.core.ai.crew.ConsultBrief
import com.kaiharimoto.mastertool.core.ai.crew.Roles
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.util.UUID

// Helpers with a fresh mind, on [AiState]: the fact-check pass after an answer (1.0.58) and `delegate` (1.0.47).

/**
 * The last answer checked (1.0.58, kai's pick for "frontier level"): a helper with a fresh
 * mind and only the tools that look up card text, rulings and numbers lists every claim and
 * checks it. The result is kept with the conversation and drawn under the answer; if a claim
 * was wrong, the model is told what the check found and writes a short correction. API
 * connections only — a plan's command-line app runs its own loop.
 */
internal fun AiState.checkLastAnswer() {
    if (correcting) {
        correcting = false
        return
    }
    if (!prefs.factCheck || AiState.PHASE < 3) return
    val s = session ?: return
    // At the duel table (F.2) only an answer to the person's own words is coaching; a cue's answer is Ai's play.
    val table = s.mode == AiSession.MODE_DUEL && duelAsked
    if (s.mode != AiSession.MODE_CHAT && !table) return
    val at = s.turns.indexOfLast { it.role == Role.ASSISTANT && it.text.isNotBlank() }
    if (at < 0 || s.checks.any { it.turn == at }) return
    val reply = s.turns[at].text
    if (!(if (table) FactCheck.worthCheckingCoach(reply) else FactCheck.worthChecking(reply))) return
    val connection = prefs.connection ?: return
    val model = runCatching { backendFor(connection) }.getOrNull() ?: return
    if (model.runsOwnLoop) return
    checking = true
    backgroundJobs.removeAll { it.isCompleted }
    backgroundJobs += scope.launch {
        try {
            val (claims, spent, complete) = runChecker(model, connection, reply, table)
            if (claims.isEmpty()) return@launch
            // A pass that ran out of steps says so (H14): its line under the answer, and the check kept with it.
            val check = FactCheck.Check(at, claims, complete = complete)
            val now = session?.takeIf { it.id == s.id } ?: return@launch
            val next = now.copy(checks = now.checks + check, usage = now.usage + spent)
            commit(next)
            // Wrong: the model says so itself, briefly, in a reply of its own (the answer above is never rewritten).
            if (check.wrong.isNotEmpty() && !running) {
                correcting = true
                val ask = ChatTurn(Role.USER, listOf(Part.Context(FactCheck.correction(check, table))), System.currentTimeMillis())
                val corrected = next.copy(turns = next.turns + ask, updatedAt = System.currentTimeMillis())
                commit(corrected)
                // At the table it is a word to the player: offered only the tools that look and talk (R11).
                respond(corrected, connection, correction = true)
            }
        } finally {
            checking = false
        }
    }
}

/**
 * [s]'s checks as they are shown: the ones made, and the word that none was under each answer of a plan's command-line app that
 * would have had one (B1397). The switch says on, so an answer nothing checked is never left to look like one that was.
 */
internal fun AiState.checksShown(s: AiSession): List<FactCheck.Check> {
    val table = s.mode == AiSession.MODE_DUEL
    val on = prefs.connections.firstOrNull { it.id == s.connection }
    if (!prefs.factCheck || AiState.PHASE < 3 || (s.mode != AiSession.MODE_CHAT && !table) || on == null || !runsAsCli(on)) return s.checks
    val none = FactCheck.notRun(s.turns, s.checks, running && session?.id == s.id, table)
    return if (none.isEmpty()) s.checks else s.checks + none
}

/**
 * The checker run on [reply] (1.0.58; one function since 1.0.99, so Test scores' planted errors test exactly the checker the
 * chat uses): a fresh mind with the look-up tools only, its "ok"s held to what it looked up ([FactCheck.ground]).
 */
internal suspend fun AiState.runChecker(
    model: ModelBackend,
    connection: AiConnection,
    reply: String,
    /** Coaching at the duel table (F.2): checked against the table, its rules and the app's own search too, and opinions said. */
    table: Boolean = false,
): CheckerResult {
    val index = h.builder.index
    val cards = ChatMarkdown.cards(reply).mapNotNull { name ->
        (index.byName(name) ?: (CardWords.resolve(name, index) as? Resolved.Found)?.card)
            ?.let { it.name to it.description }
    }
    val look = if (table) FactCheck.DUEL_LOOK else FactCheck.LOOK
    // What the checker's look-ups said: its "ok"s are held to these (FactCheck.ground), not taken on its word.
    val looked = mutableListOf<String>()
    // A calculation's answer is a bare number, read as one (Numbers.values); anything else's only as it is written.
    val calculated = mutableListOf<String>()
    val runner = ToolRunner { call ->
        val name = call.name.removePrefix("mcp__neue__")
        if (name !in look) {
            Part.ToolResult(call.id, call.name, if (table) "A checker can only look: cards, rulings, numbers, the table and the search." else "A checker can only look up cards, rulings and numbers.", isError = true)
        } else {
            host.run(call).also { if (!it.isError) (if (name in Numbers.BARE_TOOLS) calculated else looked) += it.content }
        }
    }
    var said = ""
    var spent = Usage()
    var outOfSteps = false
    var failed: String? = null
    AgentLoop(model, runner, maxSteps = CHECKER_STEPS, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(
            TurnRequest(
                if (table) FactCheck.DUEL_CHECKER else FactCheck.CHECKER,
                listOf(ChatTurn.user(FactCheck.brief(reply, cards))),
                tools.filter { it.name in look },
                connection.model,
                "low",
            ),
        )
        .tracedFor(this, "fact-check", session?.id.orEmpty(), connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Done -> {
                    spent = e.usage
                    outOfSteps = e.outOfSteps
                }
                is AgentEvent.Failed -> failed = e.message
                else -> Unit
            }
        }
    val grounded = FactCheck.ground(FactCheck.parse(said), looked, cards.map { it.second }, calculated)
    // Out of steps (H14): what it finished stands, what it did not reach is listed as unchecked, never as ok, never dropped.
    if (outOfSteps) return CheckerResult(FactCheck.unfinished(reply, grounded), spent, complete = false)
    return CheckerResult(grounded.ifEmpty { FactCheck.unreadable(said) }, spent, complete = true, failed)
}

/** The checker's claims, what it spent, whether it finished within its steps (H14), and why its model failed if it did. */
internal data class CheckerResult(val claims: List<FactCheck.Claim>, val spent: Usage, val complete: Boolean, val failed: String? = null)

/** The checker's rounds: unchanged by H14 (a larger cap is a lab question, the orchestrator, 2026-12-08). */
internal const val CHECKER_STEPS = 8

// ---- a helper with a fresh mind (1.0.47) --------------------------------------

/**
 * A big reading job handed to a helper (`delegate`, after DeepSeek Harness's and Claude
 * Code's sub-agents): the same model, a fresh history holding only [task], and only the
 * tools that look — it reads twenty lists or a whole web and hands back one report, so
 * the conversation carries the report, not the reading. API connections only: a CLI
 * runs its own loop and has its own helpers.
 */
suspend fun AiState.delegate(task: String, steps: Int): Result<String> {
    // On the desk a helper is one scout of the conversation's crew (Phase O, O.1): on every connection, a plan's
    // command-line app included, through a tool server of its own.
    if (crews.here) return crews.delegate(session?.id ?: "delegate", task, steps)
    return delegateHere(task, steps)
}

/** A helper run in this loop, on an API connection: the phone's and tablet's, where agents do not run. */
private suspend fun AiState.delegateHere(task: String, steps: Int): Result<String> = runCatching {
    val connection = prefs.connection ?: error("No connection is set up.")
    val model = backendFor(connection)
    if (model.runsOwnLoop) error("A helper needs an API connection; on a plan's command-line app, do the reading yourself.")
    // The tools that look, as the person's tiers allow them on the connection the run began on (the red team, 2026-10):
    // with the outside off the helper has no web, and the provider's own web only when it is allowed without asking.
    val on = runConnection ?: prefs.connection
    val look = ToolTiers.offered(tools.filter { it.name in AiTools.readOnly }, prefs, on)
    val lookNames = look.map { it.name }.toSet()
    // Its own lean prompt: the conversation's carries its mode (an interview, a study), which is not the helper's job.
    val system = PromptBuilder.helper(name, files.soul(name))
    val ask = ChatTurn.user("The job: " + task.trim())
    var report = ""
    var cutShort = false
    val runner = ToolRunner { call ->
        if (call.name.removePrefix("mcp__neue__") !in lookNames) {
            Part.ToolResult(call.id, call.name, "A helper can only look; ${call.name} is not one of its tools.", isError = true)
        } else {
            host.run(call)
        }
    }
    AgentLoop(model, runner, maxSteps = steps, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(TurnRequest(system, listOf(ask), look, connection.model, "medium", serverWeb = ToolTiers.serverWeb(prefs, on)))
        .tracedFor(this, "delegate", session?.id.orEmpty(), connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) report = e.turn.text
                is AgentEvent.Failed -> error(e.message)
                is AgentEvent.Done -> cutShort = e.outOfSteps
                else -> Unit
            }
        }
    // Stopped at its cap, its last words are a note on the way, not a report: the assistant is told so.
    if (cutShort) {
        "${PromptBuilder.HELPER_CUT_SHORT}\n\n" + report.ifBlank { "(Nothing written yet.)" }
    } else {
        report.ifBlank { error("The helper came back without a report.") }
    }
}

// ---- an advisor (Phase O, O.3a) ------------------------------------------------

/**
 * `consult` (O.3a, `O.md` §6): an advisor's opinion on [question], given [refs] read whole — never this conversation. On the
 * desk an advisor task of the conversation's crew (its cap per asking task from the crew's profile, debited from its budget);
 * elsewhere a request of its own in this loop, a few a run. Its answer comes back labelled an opinion.
 */
suspend fun AiState.consult(question: String, refs: List<String>): Result<String> = runCatching {
    if (question.isBlank()) error("Say the question in full.")
    val caller = currentCoroutineContext()[CrewRun]
    val brief = ConsultBrief.build(question, readRefs(refs.take(ConsultBrief.MOST_REFS)), caller?.let { "a ${it.role.name} of the person's crew" }.orEmpty())
    val said = if (crews.here) {
        crews.consult(caller?.crew ?: session?.id ?: "consult", caller, brief).getOrThrow()
    } else {
        if (consultsInRun >= ConsultBrief.DEFAULT_CAP) error("No more consults in this answer: ${ConsultBrief.DEFAULT_CAP} were asked. Decide with what you have.")
        consultsInRun++
        adviseHere(brief)
    }
    ConsultBrief.answer(said)
}

/**
 * The refs, each read whole by the tools that read it: a brain entry of the open deck (`brain_read`), else a card
 * (`card_info`). A replay is never a ref: its own tools read it, and they keep a held-out one back (`ReplayExam.heldFor`).
 */
private suspend fun AiState.readRefs(refs: List<String>): List<ConsultBrief.Ref> = refs.map { it.trim() }.filter { it.isNotEmpty() }.map { r ->
    val deck = h.builder.deckId
    when {
        r.startsWith("replay", ignoreCase = true) -> ConsultBrief.Ref(r, null, "a replay is not given to an advisor; replay_library reads it, and keeps held-out ones back")
        r.startsWith("p:") || r.startsWith("g:") -> if (deck == null) ConsultBrief.Ref(r, null, "no deck is open") else {
            val got = host.run(Part.ToolUse("ref-" + UUID.randomUUID(), "brain_read", buildJsonObject { put("deck_id", deck); put("ids", JsonArray(listOf(JsonPrimitive(r)))) }))
            if (got.isError || "no such entry" in got.content) ConsultBrief.Ref(r, null, "no such entry in the open deck's brain") else ConsultBrief.Ref(r, got.content)
        }
        else -> {
            val got = host.run(Part.ToolUse("ref-" + UUID.randomUUID(), "card_info", buildJsonObject { put("cards", JsonArray(listOf(JsonPrimitive(r)))) }))
            if (got.isError) ConsultBrief.Ref(r, null, "no card or entry by that name") else ConsultBrief.Ref(r, got.content)
        }
    }
}

/** An advisor in this loop, on an API connection: the phone's and tablet's, where agents do not run. */
private suspend fun AiState.adviseHere(brief: String): String {
    val connection = runConnection ?: prefs.connection ?: error("No connection is set up.")
    val model = backendFor(connection)
    if (model.runsOwnLoop) error("An advisor needs an API connection here; on a plan's command-line app, think it through yourself.")
    val look = ToolTiers.offered(tools.filter { it.name in Roles.ADVISOR.tools }, prefs, connection)
    val lookNames = look.map { it.name }.toSet()
    val system = PromptBuilder.helper(name, files.soul(name)) + "\n\n" + Roles.ADVISOR.instructions
    var said = ""
    val runner = ToolRunner { call ->
        if (call.name.removePrefix("mcp__neue__") !in lookNames) Part.ToolResult(call.id, call.name, "An advisor can only look; ${call.name} is not one of its tools.", isError = true)
        else host.run(call)
    }
    AgentLoop(model, runner, maxSteps = Roles.ADVISOR.steps, now = System::currentTimeMillis, budget = budgetFor(connection))
        .run(TurnRequest(system, listOf(ChatTurn.user(brief)), look, connection.model, Roles.ADVISOR.effort, serverWeb = ToolTiers.serverWeb(prefs, connection)))
        .tracedFor(this, "consult", session?.id.orEmpty(), connection).collect { e ->
            when (e) {
                is AgentEvent.Appended -> if (e.turn.role == Role.ASSISTANT && e.turn.text.isNotBlank()) said = e.turn.text
                is AgentEvent.Failed -> error(e.message)
                else -> Unit
            }
        }
    return said.ifBlank { error("The advisor came back without an answer.") }
}
