package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiModes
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
import kotlin.coroutines.AbstractCoroutineContextElement
import kotlin.coroutines.CoroutineContext

/**
 * Ai's word to Claude at the desk (`docs/operator/REDTEAM.md` §5a, S5). Ai gives a kind and its words; everything else in
 * the message is this code's (the envelope, C1.1): who spoke, what it had read from outside (the crew's taint, the root's
 * included), what it is about, its thread and hop, the deck and its print, the model, and what had changed. The app's
 * governor judges it before it is kept, and the target lock holds what it is about once it is (both the operator's).
 *
 * Only the panel's own run of a conversation Claude opened speaks, and only while it carries [ClaudeLine], put there by the
 * code that starts that run (the review of S5, finding 4): never an agent (its report goes to its starter), a study's step, a
 * helper, a seat at a table, the Lounge, Ai vs Ai or blind work, and never on what the screen shows.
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
        if (ctx[CrewRun] != null || ctx[StudyRun] != null) return fail("Only the conversation Claude opened messages Claude: say it in your report.")
        // Positive, never inferred (finding 4): the run that carries the line is the one its conversation is the sender.
        val line = ctx[ClaudeLine] ?: return fail("Only a conversation Claude opened, in its own run, messages Claude.")
        val session = ai.session?.takeIf { it.id == line.session } ?: return fail("This run's conversation is not open any more: nothing was sent.")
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
 * The panel's own run for a conversation Claude opened (the review of S5, finding 4): put in that run's context by the code
 * that starts it ([respond]: its launch, and on a plan's command-line app the MCP server of that run's own), and by nothing
 * else (the second review, L6). Ai's word to Claude is offered and answered only where it is: its absence means not offered
 * and not answered.
 */
class ClaudeLine(val session: String) : AbstractCoroutineContextElement(Key) {
    companion object Key : CoroutineContext.Key<ClaudeLine>
}

/**
 * Whether [start]'s run may send Claude a word: a conversation Claude opened ([ChannelThread.claudeOpened]), in a mode that
 * says so ([com.kaiharimoto.mastertool.core.ai.AiModes.tellsClaude]), on the desk, while Claude at your desk is on.
 */
internal fun AiState.claudeLine(start: AiSession): Boolean =
    AiDesk.canRunCli && h.neue.prefs.operator.on && AiModes.tellsClaude(start.mode) && ChannelThread.claudeOpened(start.turns)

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
    return withContext(Dispatchers.IO) {
        // What the conversation had read from outside: its own reads, the reports it read, the provider's web it ran.
        // Its real reads and what this desk does not know of it (the review of G2, C (b)): Claude reads both.
        val taint = crews.reviews.forClaude(conversation)
        // What changed: its crew's writes kept (the no-change stop asks it to rise; the second review, L9).
        val changes = keptWork(session)
        val message = InboxMessage(
            0, 0, kind, words, listOf("crew:$conversation"), from = "${OperatorInbox.AI_FROM}$conversation/${CrewEntry.ROOT}",
            taint = taint, thread = thread, deck = deck.orEmpty(), print = print, model = model, changes = changes, replyTo = replyTo,
            // Whether Claude opened this thread: only such an answer may hold less (the review of G2, C(d)).
            opened = ChannelThread.claudeOpened(session.turns),
        )
        // Spend that cannot be read pauses the channel (finding 5): never read as none.
        val ran = runCatching { traces.readKnown(7).getOrThrow() }
        val now = System.currentTimeMillis()
        fun tokens(span: Long) = Spend.window(ran.getOrDefault(emptyList()), now, span).usage.let { it.read + it.output }
        val today = tokens(Spend.DAY)
        message to ChannelAsk(
            conversation, thread, claude, changes, spentToday = today, spentBefore = (tokens(Spend.WEEK) - today).coerceAtLeast(0),
            spendKnown = ran.isSuccess,
        )
    }
}

