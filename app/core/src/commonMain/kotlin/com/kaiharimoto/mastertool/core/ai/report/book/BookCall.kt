package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * A stand-in, until checkpoint 3 (the orchestrator, 2026-12-08): `reader_guide` on a book as `main`'s handler runs it
 * (`AiMemoryTools.readerGuide` at checkpoint 2), for the harness lab, which must hand a lab run the shipped tool. Its [run] has
 * the signature of `claude/guide-textbook`'s `ReaderGuideTool.run`, the one home of this logic once that branch lands; then the
 * lab calls `ReaderGuideTool.run` in its place and this file is deleted. Build nothing further on it.
 */
object BookCall {
    val ACTIONS = listOf("outline", "set_outline", "set_front", "write_chapter", "read_chapter", "replace_block", "remove_chapter", "facts")

    /** The actions that change the book. */
    val WRITES = setOf("set_outline", "set_front", "write_chapter", "replace_block", "remove_chapter")

    /** The refusal of a number nothing computed starts so, as the shipped handler words it. */
    const val NUMBERS_REFUSAL = "Not written: the book's numbers"

    /**
     * [input]'s action on [book], as the shipped handler runs it: a whole rewrite of a written chapter needs its base; a
     * chapter's or block's numbers are held to [sources], [calculated], the deck's facts and what the chapter it replaces held.
     */
    fun run(
        book: GuideBook,
        input: JsonObject,
        ctx: BookWriter.Context,
        sources: () -> List<String> = { emptyList() },
        calculated: () -> List<String> = { emptyList() },
    ): BookWriter.Result {
        val w = BookWriter
        val action = ToolArgs.string(input, "action")
        if (action == "write_chapter") {
            w.baseRefusal(book, ToolArgs.element(input, "chapter"), ToolArgs.string(input, "base"))?.let { return BookWriter.Result(book, it, false) }
        }
        if (action == "write_chapter" || action == "replace_block") {
            val block = action == "replace_block"
            val wrote = if (block) null else ToolArgs.element(input, "chapter") as? JsonObject
            val id = if (block) ToolArgs.string(input, "id").orEmpty() else (wrote?.get("id") as? JsonPrimitive)?.content.orEmpty()
            val title = (wrote?.get("title") as? JsonPrimitive)?.content.orEmpty()
            val replaced = book.chapters.firstOrNull { (id.isNotBlank() && it.id == id) || (title.isNotBlank() && it.title.equals(title, ignoreCase = true)) }
            val carried = replaced?.let { textsOf(GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), it)) }.orEmpty()
            val all = sources() + w.facts(book, ctx) + carried
            val unsourced = textsOf(ToolArgs.element(input, if (block) "with" else "chapter")).filter { !Numbers.isEstimate(it) }.flatMap { Numbers.unsourced(it, all, calculated()) }
            if (unsourced.isNotEmpty()) {
                return BookWriter.Result(
                    book,
                    "$NUMBERS_REFUSAL are the deck's facts (the facts action) or a check's, and nothing computed " +
                        unsourced.distinctBy { it.written }.joinToString { "“${it.written}”" } + ". Compute it first, or leave the number out, or mark the line “(estimate)”.",
                    false,
                )
            }
        }
        return when (action) {
            "outline" -> BookWriter.Result(book, w.outline(book, ctx))
            "set_outline" -> w.setOutline(book, ToolArgs.objects(input, "chapters"))
            "set_front" -> w.setFront(book, input, ctx)
            "write_chapter" -> w.writeChapter(book, ToolArgs.element(input, "chapter"), ctx)
            "read_chapter" -> w.readChapter(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.int(input, "from") ?: 0)
            "replace_block" -> w.replaceBlock(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.string(input, "block").orEmpty(), ToolArgs.element(input, "with"), ctx)
            "remove_chapter" -> w.removeChapter(book, ToolArgs.string(input, "id").orEmpty())
            "facts" -> BookWriter.Result(book, w.facts(book, ctx))
            else -> BookWriter.Result(book, "Actions: ${ACTIONS.joinToString()}.", false)
        }
    }

    /** Every string in [e], for the number check. */
    fun textsOf(e: JsonElement?): List<String> = when (e) {
        null -> emptyList()
        is JsonObject -> e.values.flatMap { textsOf(it) }
        is JsonArray -> e.flatMap { textsOf(it) }
        is JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
    }
}
