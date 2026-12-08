package com.kaiharimoto.neue.ai

import com.kaiharimoto.mastertool.core.ai.AiSession
import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.OperatorWords
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.memory.AiMemory
import com.kaiharimoto.mastertool.core.operator.ChannelThread
import com.kaiharimoto.mastertool.core.operator.OperatorInbox
import kotlinx.coroutines.launch

/**
 * Turns between Claude and Ai (`docs/operator/REDTEAM.md` §5b, S6). Claude's words go into the conversation marked as
 * Claude's ([ChatTurn.by], led by [OperatorWords.LEAD]) — never the person's, never evidence — and Ai answers under the
 * person's own tiers and asks, never "as kai". Its answer goes back to Claude's inbox as [OperatorInbox.AI_REPLY], in the
 * envelope and under the governor every message of Ai's has. One speaker at a time: nothing is queued, and the person
 * speaking there closes Claude's thread.
 */

/**
 * Claude's [words] written in the panel's conversation (or a new one, [fresh]); the turn, or null when none was. No answer
 * starts yet: Claude's turn takes its hold first, then [answerClaude] starts Ai's answer (the review of G2, D).
 */
internal fun AiState.claudeSays(words: String, fresh: Boolean): ChatTurn? {
    if (running) return null
    if (fresh) newChat()
    return sendTurn(words, OperatorWords.BY, start = false)
}

/** Ai's answer to the turn just written in [conversation] started; false when it cannot be (the person spoke, a run began). */
internal fun AiState.answerClaude(conversation: String): Boolean {
    val s = session?.takeIf { it.id == conversation } ?: return false
    val connection = prefs.connection ?: return false
    if (running || s.turns.lastOrNull()?.by != OperatorWords.BY) return false
    respond(s, connection)
    return true
}

/**
 * The person spoke in [current] (S6): if Claude had taken turns in its thread since the person's last words, that thread is
 * closed, and Claude is told so by the app's code.
 */
internal fun AiState.personSpoke(current: AiSession) {
    val (_, claude) = ChannelThread.of(current.id, current.turns)
    if (claude > 0) h.operator.tell(OperatorInbox.NOTICE, "The person spoke in conversation ${current.id}: your thread there is closed.", listOf("crew:${current.id}"))
}

/**
 * The run in [runSession] has ended: if it answered a turn of Claude's, the answer goes to Claude's inbox (S6) — its first
 * words and where the whole of it is, or why there was none. Judged by the governor as any message of Ai's is.
 */
internal fun AiState.replyToClaude(runSession: String, stopped: Boolean, why: String?) {
    // A turn of Claude's held there (the review of G2, D): whatever this run comes to, Claude hears of it, so its hold ends.
    val held = h.operator.pendingTurn(runSession)
    // The run's own conversation, even when the panel has moved on to another since.
    val s = session?.takeIf { it.id == runSession } ?: stored(runSession)
    if (s == null) {
        held?.let { h.operator.turnEnded(runSession, it, "its conversation could not be read.") }
        return
    }
    val asked = s.turns.indexOfLast { it.role == Role.USER && !it.isToolResults && it.text.isNotBlank() }
    val turn = s.turns.getOrNull(asked)?.takeIf { it.by == OperatorWords.BY }
    if (turn == null) {
        held?.let { h.operator.turnEnded(runSession, it, "the person spoke in the conversation after it, so Ai answered them.") }
        return
    }
    val answer = s.turns.drop(asked + 1).lastOrNull { it.role == Role.ASSISTANT && it.text.isNotBlank() }?.text?.trim().orEmpty()
    val file = "ai/sessions/${AiMemory.safeId(s.id)}.json"
    val words = when {
        answer.isEmpty() && stopped -> "(Stopped before it answered.)"
        answer.isEmpty() -> "(No answer${why?.let { ": $it" } ?: ""}.)"
        answer.length <= REPLY_HEAD -> answer
        else -> answer.take(REPLY_HEAD).trimEnd() + " … (${answer.length} characters in all: desk_read $file)"
    }
    scope.launch {
        val (draft, ask) = claudeEnvelope(s, OperatorInbox.AI_REPLY, words, replyTo = turn.at)
        val said = h.operator.fromAi(draft, ask)
        // Refused (or nobody listening): no answer will come, so the app says so, and the turn's hold ends when that is read.
        if (!said.sent) h.operator.turnEnded(s.id, turn.at, "Ai's answer was not sent (${said.text.take(200)})")
        else h.operator.turnAnswered(s.id)
    }
}

/** How much of an answer the reply carries: the rest is read from the conversation's file. */
private const val REPLY_HEAD = 480
