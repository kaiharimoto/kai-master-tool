package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * One call of `reader_guide` on a book, as the app runs it (2026-12): the path the app's handler and a test's scripted model
 * both take, so a refusal shown passable in a test is the one Ai meets. A whole rewrite of a written chapter names the base
 * its read gave (REDTEAM S3); a chapter's or block's numbers are held to the deck's facts, to what was computed in the
 * conversation ([run]'s `sources`, `calculated`), to the notes on the deck and to what the chapter it replaces held — then
 * the action is [BookWriter]'s. The book's file, its lock and the person's marks stay the app's.
 */
object ReaderGuideTool {
    val ACTIONS = listOf(
        "outline", "set_outline", "set_front", "write_chapter", "read_chapter", "replace_block", "add_section", "remove_chapter", "facts", "revise_prose",
        "plan_upgrade", "read_home",
    )

    /** The actions that change the book: the app's handler and the harness lab read this one list. */
    val WRITES = setOf("set_outline", "set_front", "write_chapter", "replace_block", "add_section", "remove_chapter", "revise_prose")

    /** How a refusal of a number nothing computed begins, for a reader that counts such refusals (the harness lab). */
    const val NUMBERS_REFUSAL = "Not written: the book's numbers"

    /** The refusal of [written], numbers nothing computed, in the words Ai meets. */
    fun numbersRefusal(written: List<String>): String =
        "$NUMBERS_REFUSAL are the deck's facts (the facts action) or a check's, and nothing computed " +
            written.distinct().joinToString { "“$it”" } + ". Compute it first, or leave the number out, or mark the line “(estimate)”."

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
        // A written chapter is rewritten whole only from a read to its end (REDTEAM S3, IMPROVEMENTS #17) — the prose pass
        // too, which rewrites a whole chapter's words.
        if (action == "write_chapter" || action == "revise_prose") {
            w.baseRefusal(book, ToolArgs.element(input, "chapter"), ToolArgs.string(input, "base"))?.let { return BookWriter.Result(book, it, false) }
        }
        // A section is added to a written chapter by a writer who read it: the chapter's stamp, nothing more (IMPROVEMENTS #73).
        if (action == "add_section") {
            w.addBaseRefusal(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.string(input, "base"))?.let { return BookWriter.Result(book, it, false) }
        }
        // A chapter's percentages and odds are the deck's facts or a check's (1.0.98, the evidence ledger), like the guide's;
        // every string, and a written chart's values as the percentages they are (TEXTBOOK.md §7). A number the chapter it
        // replaces already held was judged when it was written, and passes again unchanged (IMPROVEMENTS #23); so does one the
        // chapter a section is added to holds (#73).
        if (action == "write_chapter" || action == "replace_block" || action == "add_section") {
            val whole = action == "write_chapter"
            val wrote = if (whole) ToolArgs.element(input, "chapter") as? JsonObject else null
            val id = if (whole) (wrote?.get("id") as? JsonPrimitive)?.content.orEmpty() else ToolArgs.string(input, "id").orEmpty()
            val title = (wrote?.get("title") as? JsonPrimitive)?.content.orEmpty()
            val replaced = if (whole) book.chapters.firstOrNull { (id.isNotBlank() && it.id == id) || (title.isNotBlank() && it.title.equals(title, ignoreCase = true)) }
            else GuidePages.find(book, id)
            val carried = replaced?.let { w.numberTexts(GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), it)) }.orEmpty()
            val all = sources() + w.facts(book, ctx) + carried
            val sent = ToolArgs.element(input, when (action) { "replace_block" -> "with"; "add_section" -> "section"; else -> "chapter" })
            val unsourced = w.numberTexts(sent).filter { !Numbers.isEstimate(it) }.flatMap { Numbers.unsourced(it, all, calculated()) }
            if (unsourced.isNotEmpty()) {
                return BookWriter.Result(book, numbersRefusal(unsourced.map { it.written }), false)
            }
        }
        return when (action) {
            "outline" -> BookWriter.Result(book, if (ToolArgs.string(input, "for") == "names")
                GuidePages.namesJson(book, ToolArgs.int(input, "from") ?: 0) else w.outline(book, ctx))
            "read_home" -> BookWriter.Result(book, GuidePages.homeJson(book.home, ToolArgs.int(input, "from") ?: 0))
            "set_outline" -> w.setOutline(book, ToolArgs.objects(input, "chapters"))
            "set_front" -> w.setFront(book, input, ctx)
            "write_chapter" -> w.writeChapter(book, ToolArgs.element(input, "chapter"), ctx)
            "read_chapter" -> w.readChapter(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.int(input, "from") ?: 0, forProse = ToolArgs.string(input, "for") == "prose")
            "replace_block" -> w.replaceBlock(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.string(input, "block").orEmpty(), ToolArgs.element(input, "with"), ctx)
            "add_section" -> w.addSection(book, ToolArgs.string(input, "id").orEmpty(), ToolArgs.string(input, "after"), ToolArgs.element(input, "section"), ctx)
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
