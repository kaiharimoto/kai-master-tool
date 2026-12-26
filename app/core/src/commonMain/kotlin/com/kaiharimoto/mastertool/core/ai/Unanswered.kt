package com.kaiharimoto.mastertool.core.ai

import com.kaiharimoto.mastertool.core.sync.SyncState

/**
 * What is said under a conversation the app ended in the middle of (LATER 36): the question stands there, or some steps toward its
 * answer, and nothing is on its way any more. It is worked out from the turns alone; nothing is stored, and nothing asks again.
 */
object Unanswered {
    const val NONE = "No answer came to this, and none will. Send it again to ask."
    const val BROKE_OFF = "The answer broke off here. Say “go on” to have the rest."

    /** The conversations somebody has with Ai: never a study's step, a seat, the duel's own, an agent's or Heavy Swarm's. */
    private val TALKS = setOf(
        AiSession.MODE_CHAT, AiSession.MODE_TUNE, AiSession.MODE_STUDY, AiSession.MODE_PRINCIPLES, AiSession.MODE_PROFILE, AiSession.MODE_REFACTOR,
        AiSession.MODE_WRITE, AiSession.MODE_PRESENT, AiSession.MODE_RESTYLE, AiSession.MODE_WORLD, AiSession.MODE_RUBRIC, AiSession.MODE_EFFECTS,
        AiSession.MODE_SEMINAR,
    )

    /**
     * The words for [turns] of a conversation in [mode], or null where there is nothing to say. [opened] is when this app was opened:
     * where any turn from the question on was written since, this run has it: its answer is on its way, was stopped by the person, or
     * failed and said so. So nothing is ever said between two steps of an answer.
     */
    fun words(turns: List<ChatTurn>, mode: String, opened: Long): String? {
        if (mode !in TALKS) return null
        // Whose words it was to answer: the person's alone. Claude's, a schedule's, the app's own are answered to somebody else, and
        // context by itself (a correction the fact-check asks for) comes after an answer.
        val at = turns.indexOfLast { it.role == Role.USER && !it.isToolResults }
        val asked = turns.getOrNull(at) ?: return null
        if (asked.by.isNotEmpty() || asked.personWords.isEmpty() && asked.images.isEmpty()) return null
        if (turns.drop(at).any { it.at >= opened }) return null
        val last = turns.last()
        // Ended in the middle of a call by the model, a refusal's for one, or by the person's Stop: there is no rest of it.
        if (last.parts.any { it is Part.ToolResult && AgentLoop.endedThere(it) }) return null
        val steps = last.isToolResults || last.role == Role.ASSISTANT && last.toolUses.isNotEmpty()
        if (last.role == Role.ASSISTANT && !steps) return null
        // In a run the app began with a brief of its own, that brief is nobody's to send again.
        return if (steps || mode != AiSession.MODE_CHAT) BROKE_OFF else NONE
    }

    /** Some drives keep a file's time in steps of two seconds, and a version's time is its file's. */
    private const val STEP_MS = 2_000L

    /**
     * Whether another device wrote what is kept at [path], as sync [agreed] it: that one may still be at work on the answer, and says it
     * itself where it is true. Changed here since ([changed], by the conversation's own word), it is this device's again.
     */
    fun elsewhere(agreed: SyncState, path: String, changed: Long): Boolean {
        val wrote = agreed.items[path] ?: return false
        return !wrote.deleted && wrote.device.isNotEmpty() && wrote.device != agreed.device && changed <= wrote.at + STEP_MS
    }
}
