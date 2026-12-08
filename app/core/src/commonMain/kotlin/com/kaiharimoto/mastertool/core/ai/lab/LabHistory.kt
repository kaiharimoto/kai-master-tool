package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.Part
import com.kaiharimoto.mastertool.core.ai.Role
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * The lab's history edits (gap H3, `docs/harness/AI-HARNESS.md`): a chapter the book kept, once [after] newer turns stand after
 * it, stays in the history as a line naming it — its words are on disk, and `reader_guide read_chapter` reads them — instead
 * of the whole chapter re-read every round. Only the call's input changes; the call, its id and its result stay, so every
 * wire still pairs them. A turn carrying a provider's own blocks ([Part.Opaque], Anthropic's) is left whole: those blocks are
 * what is sent, and are never edited.
 */
object LabHistory {
    const val KEPT_LINE = "kept in the book: its words are on disk, read_chapter reads them"

    fun clearWritten(turns: List<ChatTurn>, after: Int = LoopOptions.CLEAR_AFTER): List<ChatTurn> {
        val until = turns.size - after
        if (until <= 0) return turns
        // The calls whose result says the chapter was kept.
        val kept = turns.flatMap { it.toolResults }.filter { !it.isError && it.content.startsWith("Kept ") }.map { it.id }.toSet()
        return turns.mapIndexed { i, t ->
            if (i >= until || t.role != Role.ASSISTANT || t.parts.any { it is Part.Opaque }) return@mapIndexed t
            if (t.toolUses.none { it.id in kept && written(it) }) return@mapIndexed t
            t.copy(parts = t.parts.map { p -> if (p is Part.ToolUse && p.id in kept && written(p)) stub(p) else p })
        }
    }

    private fun written(p: Part.ToolUse): Boolean =
        p.name.removePrefix("mcp__neue__") == "reader_guide" && ToolArgs.string(p.input, "action") == "write_chapter" && p.input["chapter"] is JsonObject

    private fun stub(p: Part.ToolUse): Part.ToolUse {
        val chapter = p.input["chapter"] as JsonObject
        val title = (chapter["title"] as? JsonPrimitive)?.content.orEmpty()
        return p.copy(
            input = JsonObject(
                mapOf(
                    "action" to JsonPrimitive("write_chapter"),
                    "chapter" to JsonObject(mapOf("title" to JsonPrimitive(title), "note" to JsonPrimitive(KEPT_LINE))),
                ),
            ),
        )
    }
}
