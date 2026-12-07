package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.AiTools
import com.kaiharimoto.mastertool.core.ai.ClaudeTools
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.crew.CrewEntry
import com.kaiharimoto.mastertool.core.ai.evidence.Ledger
import com.kaiharimoto.mastertool.core.ai.usage.Spend
import com.kaiharimoto.mastertool.core.operator.ChannelAsk
import com.kaiharimoto.mastertool.core.operator.ChannelThread
import com.kaiharimoto.mastertool.core.operator.InboxMessage
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import com.kaiharimoto.neue.ai.course.StudyRun
import com.kaiharimoto.neue.ai.crew.CrewRun
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonObject

/**
 * Ai's word to Claude at the desk (`docs/operator/REDTEAM.md` §5a, S5). Ai gives a kind and its words; everything else in
 * the message is this code's (the envelope, C1.1): who spoke, what it had read from outside (the crew's taint, the root's
 * included), what it is about, its thread and hop, the deck and its print, the model, and what had changed. The app's
 * governor judges it before it is kept, and the target lock holds what it is about once it is (both the operator's).
 *
 * Only the panel's conversation and a crew's root speak: never an agent (its report goes to its starter), a study's step, a
 * seat at a table, or blind work.
 */
internal class AiClaudeTools(private val ai: AiState) {
    private fun fail(message: String) = MetaAnswer(message, message, isError = true)

    /** Answers its own tool by name, as every handler does (`ArchitectureLawTest` reads the branch); passes on the rest. */
    suspend fun run(name: String, i: JsonObject): MetaAnswer? = when (name) {
        "tell_claude" -> tell(i)
        else -> null
    }

    private suspend fun tell(i: JsonObject): MetaAnswer {
        val name = ClaudeTools.TELL
        val ctx = currentCoroutineContext()
        if (ctx[CrewRun] != null || ctx[StudyRun] != null) return fail("Only the conversation the person is in messages Claude: say it in your report.")
        val session = ai.session ?: return fail("There is no conversation to send from.")
        AiTools.barredWhy(session.mode, name)?.let { return fail(it) }
        val kind = ToolArgs.string(i, "kind")?.trim()?.lowercase()?.takeIf { it in ClaudeTools.KINDS }
            ?: return fail("kind is one of ${ClaudeTools.KINDS.joinToString()}.")
        val words = ToolArgs.string(i, "words")?.trim()?.takeIf { it.isNotEmpty() } ?: return fail("Say something: words is empty.")
        if (words.length > ClaudeTools.WORDS) return fail("At most ${ClaudeTools.WORDS} characters: Claude reads the run itself for the rest.")
        val draft = ai.claudeEnvelope(session, "ai_$kind", words)
        val said = ai.h.operator.fromAi(draft.first, draft.second)
        return MetaAnswer(said.text, said.summary, isError = !said.sent)
    }
}

/**
 * The envelope of a message of Ai's to Claude (S5, S6), every field of it this code's: who spoke, what it had read from outside
 * (the crew's taint, the root's included), what it is about, its thread and hop, the deck and its print, the model, what had
 * changed, and — for a reply — the time of Claude's turn it answers. With what the governor is asked about it.
 */
internal suspend fun AiState.claudeEnvelope(session: AiSession, kind: String, words: String, replyTo: Long = 0): Pair<InboxMessage, ChannelAsk> {
    val conversation = session.id
    // Read where the app's state lives (the panel's own thread): the deck, its print, the thread and the model.
    val deck = session.deckId ?: h.builder.deckId
    val print = if (deck != null && deck == h.builder.deckId) runCatching { Ledger.fingerprint(h.builder.deck, h.builder.index::byId) }.getOrDefault("") else ""
    val (thread, claude) = ChannelThread.of(conversation, session.turns)
    val connection = runConnection ?: prefs.connection
    val servedBy = served?.takeIf { it.first == connection?.id }?.third.orEmpty()
    val model = listOfNotNull(connection?.label?.ifBlank { null } ?: connection?.provider, servedBy.ifBlank { null } ?: connection?.model?.ifBlank { null }).joinToString(" · ")
    val writes = ChannelThread.writes(session.turns).toLong()
    val crew = if (crews.has(conversation)) crews.of(conversation).snapshot() else null
    return withContext(Dispatchers.IO) {
        // What the conversation had read from outside: its own reads, the reports it read, the provider's web it ran.
        val taint = crews.reviews.outsideOf(conversation, CrewEntry.ROOT)
        // What changed: its own writes, and its crew's agents started and ended and their writes (the no-change stop).
        val changes = writes + (crew?.tasks?.size ?: 0) + (crew?.tasks?.count { it.state.ended } ?: 0) + crews.reviews.of(conversation).size
        val message = InboxMessage(
            0, 0, kind, words, listOf("crew:$conversation"), from = "${OperatorInbox.AI_FROM}$conversation/${CrewEntry.ROOT}",
            taint = taint, thread = thread, deck = deck.orEmpty(), print = print, model = model, changes = changes, replyTo = replyTo,
        )
        val ran = runCatching { traces.read(7) }.getOrDefault(emptyList())
        val now = System.currentTimeMillis()
        fun tokens(span: Long) = Spend.window(ran, now, span).usage.let { it.read + it.output }
        val today = tokens(Spend.DAY)
        message to ChannelAsk(conversation, thread, claude, changes, spentToday = today, spentBefore = (tokens(Spend.WEEK) - today).coerceAtLeast(0))
    }
}

