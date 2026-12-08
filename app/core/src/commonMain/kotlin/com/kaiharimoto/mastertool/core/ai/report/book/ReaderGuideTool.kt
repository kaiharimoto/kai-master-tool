package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import kotlinx.serialization.json.JsonObject

/**
 * One call of `reader_guide` on a book, as the app runs it (2026-12): the path the app's handler and a test's scripted model
 * both take, so a refusal shown passable in a test is the one Ai meets. A chapter's numbers are held first — to the deck's
 * facts, to what was computed in the conversation ([run]'s `sources`, `calculated`) and to the notes on the deck — then the
 * action is [BookWriter]'s. The book's file, its lock and the person's marks stay the app's.
 */
object ReaderGuideTool {
    val ACTIONS = listOf("outline", "set_outline", "set_front", "write_chapter", "read_chapter", "remove_chapter", "facts", "revise_prose", "plan_upgrade")

    /**
     * [input]'s action on [book]. [sources] are what tools computed and the notes on the deck say (read only for a write);
     * [calculated] the answers of tools whose whole answer is a number (`Numbers.BARE_TOOLS`).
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
        // A chapter's percentages and odds are the deck's facts or a check's (1.0.98, the evidence ledger), like the guide's;
        // every string, and a written chart's values as the percentages they are (TEXTBOOK.md §7).
        if (action == "write_chapter") {
            val all = sources() + w.facts(book, ctx)
            val unsourced = w.numberTexts(ToolArgs.element(input, "chapter")).filter { !Numbers.isEstimate(it) }.flatMap { Numbers.unsourced(it, all, calculated()) }
            if (unsourced.isNotEmpty()) {
                return BookWriter.Result(
                    book,
                    "Not written: the book's numbers are the deck's facts (the facts action) or a check's, and nothing computed " +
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
            "read_chapter" -> w.readChapter(book, ToolArgs.string(input, "id").orEmpty(), forProse = ToolArgs.string(input, "for") == "prose")
            "remove_chapter" -> w.removeChapter(book, ToolArgs.string(input, "id").orEmpty())
            "facts" -> BookWriter.Result(book, w.facts(book, ctx))
            // The prose pass (DECISIONS 2026-12-08): the words only; every number, card and proof held as it was (BookProse).
            "revise_prose" -> w.reviseProse(book, ToolArgs.element(input, "chapter"), ctx)
            // The upgrade pass planned, never written: what the textbook's blocks would add to chapters written before them.
            "plan_upgrade" -> BookWriter.Result(
                book,
                BookUpgrade.words(BookUpgrade.plan(book, ToolArgs.string(input, "id")?.takeIf { it.isNotBlank() }?.let { listOf(it) } ?: BookUpgrade.TEXTBOOK_TITLES)),
            )
            else -> BookWriter.Result(book, "Actions: ${ACTIONS.joinToString()}.", false)
        }
    }
}
