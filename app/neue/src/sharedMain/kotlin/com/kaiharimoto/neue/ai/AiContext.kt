package com.kaiharimoto.neue.ai

import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext
import kotlinx.coroutines.Job
import com.kaiharimoto.mastertool.core.ai.crew.KnowledgeReach
import com.kaiharimoto.mastertool.core.ai.providers.Prices
import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.BackendEvent
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Compaction
import com.kaiharimoto.mastertool.core.ai.ContextBreakdown
import com.kaiharimoto.mastertool.core.ai.ContextWindows
import com.kaiharimoto.mastertool.core.ai.ModelBackend
import com.kaiharimoto.mastertool.core.ai.TurnRequest
import com.kaiharimoto.mastertool.core.ai.Usage
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.memory.MemoryBudget
import com.kaiharimoto.mastertool.core.ai.providers.ConnectKind
import com.kaiharimoto.mastertool.core.ai.providers.Providers
import com.kaiharimoto.mastertool.core.ai.providers.Wire
import com.kaiharimoto.mastertool.core.prefs.AiConnection
import com.kaiharimoto.mastertool.core.ai.skills.DeckSkills
import com.kaiharimoto.neue.duel.duelGuide
import kotlinx.coroutines.launch

// A long conversation (1.0.47, 1.0.56), on [AiState]: the model's window, how full it is, summarising the start to
// fit, and the Context panel's Compact now, Clear old tool results and Start fresh.

/**
 * How much a connection's model can read, in tokens (1.0.56: read off the model's name,
 * `ContextWindows`, unless the person said): past most of it the oldest turns are summarised.
 */
fun AiState.windowOf(connection: AiConnection): Int = connection.window?.takeIf { it > 0 } ?: ContextWindows.of(
    connection.provider,
    connection.model,
    local = Providers.byId(connection.provider)?.kind == ConnectKind.LOCAL,
)

internal fun AiState.budgetFor(connection: AiConnection): Int = windowOf(connection)

/** Whether the connection in use keeps its own history — a plan's command-line app — so the app cannot compact it. */
val AiState.ownsContext: Boolean
    get() = prefs.connection?.let { Providers.byId(it.provider)?.wire.let { w -> w == Wire.CLAUDE_CLI || w == Wire.CODEX_CLI } } == true

/** The model's window for the connection in use, in tokens. */
val AiState.window: Int get() = prefs.connection?.let(::windowOf) ?: 0

/** What fills the conversation now, in tokens: the provider's count when it gave one, else an estimate. */
val AiState.contextUsed: Long
    get() = session?.let { ContextBreakdown.total(it, tools) } ?: 0

/** Whether [contextUsed] is the provider's own count rather than an estimate. */
val AiState.contextMeasured: Boolean get() = (session?.context ?: 0) > 0

/**
 * [s] with its oldest turns folded into a summary the model writes, once they no longer
 * fit — or now, when [force]d, keeping only the last few exchanges; [focus] says what the
 * summary must keep. The summary is kept with the conversation, so it is written once.
 */
internal suspend fun AiState.summarizedIfLong(
    s: AiSession,
    model: ModelBackend,
    connection: AiConnection,
    budget: Int,
    force: Boolean = false,
    focus: String? = null,
): AiSession {
    // What the provider measured last round, plus the newest turns since, where there is a measure (1.0.98, the red team):
    // the estimate alone counted too much and summarised — lossily — far too early.
    val used = if (s.context > 0) s.context.toInt() + Compaction.estimate("", s.sent.takeLast(2)) else Compaction.estimate(s.system, s.sent, tools)
    if (!force && used <= budget * Compaction.SUMMARIZE_AT) return s
    val keep = if (force) minOf((budget * 0.3).toInt(), used / 4) else (budget * 0.3).toInt()
    val cut = Compaction.cutAt(s.turns, keep, from = s.summarized) ?: return s
    if (cut <= s.summarized) return s
    val summary = summarise(s, model, connection, cut, focus, root = !force) ?: return s
    // What stood in the summarised turns' context and must not leave with them (1.0.98, the red team): the deck's guide
    // and the scope's notes, read afresh, so a long run never writes them again from nothing.
    // Of the conversation as it is now: the summary's own cost was put into it while it was made (B443).
    val now = session?.takeIf { it.id == s.id } ?: s
    val next = now.copy(summary = summary + standingContext(s), summarized = cut, context = 0)
    commit(next)
    notice = null
    return next
}

/**
 * The conversation's turns before [cut], with what was summarised before, in the model's own summary. [root]: made inside the
 * conversation's own answer, so its crew's budget, when it has one, is spent by it as by a round (B443).
 */
private suspend fun AiState.summarise(s: AiSession, model: ModelBackend, connection: AiConnection, cut: Int, focus: String?, root: Boolean = false): String? {
    status = "Summarising the start of this conversation to fit"
    val keep = focus?.trim()?.takeIf { it.isNotEmpty() }?.let { "\n\nThe person asked that the summary keep: $it" }.orEmpty()
    // A piece at a time, the summary carried along (1.0.98): never a transcript with its middle cut away.
    val pieces = Compaction.chunks(s.turns.subList(s.summarized.coerceAtMost(cut), cut))
    var carried = s.summary.trim()
    for ((i, piece) in pieces.withIndex()) {
        if (pieces.size > 1) status = "Summarising the start of this conversation to fit (${i + 1} of ${pieces.size})"
        val earlier = buildString {
            if (carried.isNotBlank()) appendLine("Summary so far: $carried\n")
            append(Compaction.transcript(piece))
        }
        val ask = ChatTurn.user(Compaction.SUMMARY_ASK + keep + "\n\n" + earlier)
        var summary = ""
        var used: Usage? = null
        runCatching {
            // A run of its own in the traces (the red team, 2026-10: a summary's cost and time were never traced).
            model.turn(TurnRequest(s.system, listOf(ask), emptyList(), connection.model, "low")).turnTracedFor(this, "compact", s.id, connection).collect { e ->
                if (e is BackendEvent.Finished) {
                    summary = e.turn?.text?.ifBlank { null } ?: e.text
                    // Priced when the conversation's rounds are (an advisor's, the review of 1cab99a6): unpriced beside priced rounds
                    // it counted as nothing. A conversation counted in tokens alone stays so, never priced by its summary alone.
                    e.usage?.let { u ->
                        used = u
                        session?.let { s ->
                            val priced = if (u.costUsd == null && s.usage.costUsd != null) u.copy(costUsd = Prices.of(connection)?.let { p -> Prices.cost(p, u) }) else u
                            commit(s.copy(usage = s.usage + priced))
                        }
                    }
                }
            }
        }
        if (root) used?.let { crews.rootSpent(s.id, it, connection) }
        // A piece that could not be summarised ends it: no summary rather than one with a hole in it.
        if (summary.isBlank()) {
            status = null
            return null
        }
        carried = summary.trim()
    }
    status = null
    return carried.takeIf { it.isNotEmpty() }
}

/**
 * The guide and the scope's notes as they stand (1.0.98): put after a summary, because the turns that carried them
 * are summarised away and the conversation's `guideShown`/`scopeShown` say they were already given.
 */
internal fun AiState.standingContext(s: AiSession): String {
    // At the table the guide is the duel's own block (Phase C stage 2): the deck Ai plays, within its budget.
    if (s.mode == AiSession.MODE_DUEL) {
        val guide = duelGuide(h)?.second?.invoke()?.takeIf { it.isNotBlank() } ?: return ""
        return "\n\n(Still in force after the summary.)\n\n$guide"
    }
    val deckId = s.deckId?.takeIf { s.pinsGuide } ?: s.guideShown
    val deckName = s.deckName ?: h.builder.deckName.takeIf { deckId == h.builder.deckId } ?: "the deck"
    // Within their rooms, as they were given (1.1.11): the most relevant entries to what the person asked last, and the
    // index line for the rest — a summary never loses the line that says the rest is there.
    val last = s.turns.lastOrNull { it.role == Role.USER && it.personText.isNotBlank() }?.personText.orEmpty()
    val guide = deckId?.let { guideBlock(it, deckName, last) }
    val style = guideWritingStyle(s.mode, deckId)
    val scope = host.scope()
    val notes = scope?.let { host.notes(it, last) }?.takeIf { it.isNotBlank() }
    // A matchup studied with the deck (wave 1): its half of the run begins late, so the opponent and the skill's section on it
    // are said again after a summary — the first message and the skill's text are summarised away with the turns.
    val matchup = s.againstId?.takeIf { s.mode in AiSession.DECK_MODES }?.let { id ->
        "This run also studies the matchup against “${s.againstName.orEmpty()}” (deck_id $id); entries about it say against: " +
            "“${s.againstName.orEmpty()}”. The skill's section on it:\n" + DeckSkills.MATCHUP_STEP.trim()
    }
    if (guide == null && notes == null && matchup == null && style == null) return ""
    if (guide != null) gave(s.id, KnowledgeReach.of("guide:$deckId"))
    if (style != null) gave(s.id, KnowledgeReach.of("deck:$deckId"))
    if (notes != null) gave(s.id, KnowledgeReach.of(scope.resource))
    return buildString {
        append("\n\n(Still in force after the summary.)")
        matchup?.let { append("\n\n").append(it) }
        guide?.let { append("\n\n").append(it) }
        style?.let { append("\n\n").append(it) }
        notes?.let { append("\n\nNotes for ${scope.name}:\n").append(MemoryBudget.tagged(scope.path, it)) }
    }
}

/** Why nothing here can sum up the conversation's start, in words for Ai, which was told it would be (B695); null when it can. */
fun AiState.compactRefusal(): String? = when {
    session == null -> "There is no conversation to summarise."
    prefs.connection == null -> "Nothing can summarise the conversation: no connection is set up."
    ownsContext -> "${Providers.byId(prefs.connection?.provider.orEmpty())?.label ?: "The command-line app"} keeps its own history and compacts it itself: nothing here can."
    else -> null
}

/**
 * The start of the conversation summarised now (1.0.56, the Context panel's Compact now, or
 * Ai's own `compact`): all but the last few exchanges, keeping [focus]. Waits for an answer
 * under way to finish first.
 */
fun AiState.compactNow(focus: String? = null) {
    if (running) {
        pendingCompact = focus.orEmpty()
        return
    }
    val s = session ?: return
    val connection = prefs.connection ?: return
    if (ownsContext) {
        notice = "${Providers.byId(connection.provider)?.label ?: "The command-line app"} keeps its own history and compacts it itself."
        return
    }
    val model = runCatching { backendFor(connection) }.getOrElse {
        problem = (it.message ?: "Could not connect.") to true
        return
    }
    running = true
    job = scope.launch {
        try {
            val next = summarizedIfLong(s, model, connection, budgetFor(connection), force = true, focus = focus)
            notice = if (next.summarized > s.summarized) "The start of the conversation was summarised: ${next.summarized} messages in a few paragraphs." else "There was not enough to summarise yet."
        } finally {
            running = false
            status = null
            job = null
            // Words sent while it summarised (2026-12) go now, as the next message — unless Stop ended it, which gave them
            // back to the box and asked for nothing to start. A summary is no run: Stop's mark is cleared here.
            if (currentCoroutineContext()[Job]?.isCancelled == true) stopping = false else sendQueuedNext()
        }
    }
}

/** Every old tool result sent cut short from now on (1.0.56): the fastest room there is, and it costs nothing. */
fun AiState.clearToolResults() {
    val s = session ?: return
    commit(s.copy(clearedBefore = s.turns.size, context = 0))
    notice = "Old tool results are sent cut short from now on; the conversation keeps them whole."
}

/**
 * A new conversation that carries this one's summary (1.0.56): the room of a fresh start
 * without losing the thread.
 */
fun AiState.startFresh() {
    val s = session ?: return
    val connection = prefs.connection ?: return
    if (s.turns.isEmpty() || running) return
    if (ownsContext) {
        newChat()
        return
    }
    val model = runCatching { backendFor(connection) }.getOrElse {
        problem = (it.message ?: "Could not connect.") to true
        return
    }
    running = true
    job = scope.launch {
        try {
            val summary = summarise(s, model, connection, s.turns.size, null)
            running = false
            newChat()
            if (summary != null) session?.let {
                commit(it.copy(summary = summary, carriedFrom = s.id))
                // What the old conversation had read from outside is the new one's too (the review of G2, C(b)).
                if (crews.here) withContext(Dispatchers.IO) { runCatching { crews.reviews.carry(s.id, it.id) } }
            }
            notice = if (summary != null) "A fresh conversation, carrying a summary of the last one." else "A fresh conversation; the summary could not be written."
        } finally {
            running = false
            status = null
            job = null
            // Words sent while it summarised (2026-12) go now, as the next message — unless Stop ended it, which gave them
            // back to the box and asked for nothing to start. A summary is no run: Stop's mark is cleared here.
            if (currentCoroutineContext()[Job]?.isCancelled == true) stopping = false else sendQueuedNext()
        }
    }
}

/** What `context_status` tells Ai, and the Context panel shows in words. */
fun AiState.contextReport(): String {
    val s = session ?: return "No conversation yet."
    val used = contextUsed
    val w = window
    val words = ContextWindows::words
    return buildString {
        if (ownsContext) {
            appendLine("This connection's app keeps its own history and compacts it itself; the numbers below are the app's estimate.")
        }
        appendLine(
            "Context: ${words(used)} of ${words(w.toLong())} tokens" + (if (w > 0) " (${used * 100 / w}%)" else "") +
                if (contextMeasured) ", as the provider counted last round." else ", estimated.",
        )
        ContextBreakdown.of(s, tools, s.context).forEach { appendLine("- ${it.label}: ${words(it.tokens)}") }
        // What memory is in reach (1.1.11): the files have no cap, so say how much of each is in front of Ai.
        memoryReport().takeIf { it.isNotEmpty() }?.let { lines ->
            appendLine("Memory in reach:")
            lines.forEach(::appendLine)
        }
        if (s.summarized > 0) appendLine("The first ${s.summarized} messages are summarised (${s.summary.length} characters); recall finds their words.")
        if (s.carriedFrom != null) appendLine("This conversation carries on from an earlier one, whose summary it holds.")
        if (s.clearedBefore > 0) appendLine("Tool results before message ${s.clearedBefore} are sent cut short.")
        appendLine("Spent in this conversation: ${words(s.usage.read)} read, ${words(s.usage.output)} written" + (s.usage.costUsd?.let { ", about $" + "%.2f".format(it) }.orEmpty()) + ".")
    }.trimEnd()
}
