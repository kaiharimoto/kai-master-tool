package com.kaiharimoto.mastertool.core.ai.operator

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role

/**
 * The operator's evidence scopes (`docs/operator/REDTEAM.md` S1, IMPROVEMENTS #20, #23): what Ai's tools answered Claude at
 * the desk, kept by the scope Claude names (`desk_ai_tool`'s `scope`, else [DEFAULT]) so a write under that scope is judged
 * on what Claude computed under it — a `hand_odds` or `calculate` result proves its number — and on nothing else: never the
 * panel's conversation, never another scope, never Claude's words (only tool calls and their answers are kept; an error proves
 * nothing and is not kept). In memory only: a restart forgets them, and a number is computed again.
 *
 * Bounded: a result lives [TTL_MS], a scope keeps its newest [PER_SCOPE], and at most [SCOPES] scopes are kept, the
 * least recently used let go first. Not thread-safe on its own: the operator calls it on the main thread.
 */
class OperatorEvidence(private val now: () -> Long) {
    private class Kept(val at: Long, val use: Part.ToolUse, val result: Part.ToolResult)

    /** In the order last used, oldest first (moved to the end by hand: the access-ordered map is the JVM's alone). */
    private val scopes = LinkedHashMap<String, ArrayDeque<Kept>>()

    private fun used(name: String): ArrayDeque<Kept>? = scopes.remove(name)?.also { scopes[name] = it }

    /** The turns a write under [scope] is judged on: each kept call, then its answer, oldest first. */
    fun turns(scope: String): List<ChatTurn> {
        val list = used(name(scope)) ?: return emptyList()
        val cut = now() - TTL_MS
        while (list.isNotEmpty() && list.first().at < cut) list.removeFirst()
        return list.flatMap { k ->
            listOf(ChatTurn(Role.ASSISTANT, listOf(k.use), k.at), ChatTurn(Role.USER, listOf(k.result), k.at))
        }
    }

    /** [result] of [use], kept under [scope] when it answered (an error proves nothing). */
    fun kept(scope: String, use: Part.ToolUse, result: Part.ToolResult) {
        if (result.isError) return
        val list = used(name(scope)) ?: ArrayDeque<Kept>().also { scopes[name(scope)] = it }
        list.addLast(Kept(now(), use, result.copy(queued = emptyList())))
        while (list.size > PER_SCOPE) list.removeFirst()
        while (scopes.size > SCOPES) scopes.remove(scopes.keys.first())
    }

    /** How many results [scope] holds now. */
    fun size(scope: String): Int = turns(scope).size / 2

    companion object {
        const val DEFAULT = "desk"
        const val TTL_MS = 6 * 60 * 60 * 1000L
        const val PER_SCOPE = 400
        const val SCOPES = 20
        private const val NAME_MAX = 64

        /** A scope's name as kept: trimmed, at most [NAME_MAX] characters, [DEFAULT] when blank. */
        fun name(scope: String?): String = scope?.trim()?.take(NAME_MAX)?.ifEmpty { null } ?: DEFAULT
    }
}
