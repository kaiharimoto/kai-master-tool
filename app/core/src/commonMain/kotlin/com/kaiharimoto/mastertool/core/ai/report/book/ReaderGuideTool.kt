package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.intOrNull
import kotlinx.serialization.json.put

/**
 * One call of `reader_guide` on a book, as the app runs it (2026-12): the path the app's handler and a test's scripted model
 * both take, so a refusal shown passable in a test is the one Ai meets. A whole rewrite of a written chapter names the base
 * its read gave (REDTEAM S3); a chapter's or block's numbers are held to the deck's facts, to what was computed in the
 * conversation ([run]'s `sources`, `calculated`), to the notes on the deck and to what the chapter it replaces held — then
 * the action is [BookWriter]'s. The book's file, its lock and the person's marks stay the app's.
 */
object ReaderGuideTool {
    const val REVIEW_QUEUE = "review_queue"

    val ACTIONS = listOf(
        "outline", "set_outline", "set_front", "write_chapter", "read_chapter", "replace_block", "add_section", "remove_chapter", "facts", "revise_prose",
        "plan_upgrade", "read_home", REVIEW_QUEUE,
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
     * The writer sees only open items and stale decisions. Use an explicit projection from [GuideReview.scan].
     * Never serialize the review record, its revision (which includes private scope), notes, or the book itself.
     */
    private fun queue(book: GuideBook, input: JsonObject, ctx: BookWriter.Context, notes: BookNotes): BookWriter.Result {
        fun fail(why: String) = BookWriter.Result(book, why, false)
        if (input.keys.any { it != "action" && it != "id" && it != "from" })
            return fail("review_queue is read-only. Only id and from are optional.")
        if (!notes.reviewStorageReadable) return fail("The review file needs attention in the app. Nothing changed.")
        val chapter = if ("id" in input) {
            val id = ToolArgs.string(input, "id") ?: return fail("Supply a chapter id or omit id for the whole guide.")
            GuidePages.find(book, id) ?: return fail("No such chapter. Check the outline for its id.")
        } else null
        val start = if ("from" !in input) 0 else (input["from"] as? JsonPrimitive)?.intOrNull
            ?.takeIf { it >= 0 } ?: return fail("Use the previous page’s next_from or omit from to start.")
        val open = GuideReview.scan(book, notes, ctx.deckPrint.ifBlank { book.deckPrint }, ctx.reviewDeck, ctx.notesHash).filter {
            (it.stale || !it.complete) && (chapter == null || it.chapterId == chapter.id)
        }
        if (start > open.size) return fail("The queue may have changed. Start again without from.")
        val page = mutableListOf<JsonObject>()
        var room = GuidePages.PAGE - 200
        // Page whole findings, with short excerpts only. Read the chapter again before editing a block.
        for (index in start until open.size) {
            val item = open[index]
            val entry = buildJsonObject {
                put("key", item.key)
                if (item.chapterId.isNotBlank()) {
                    put("id", item.chapterId)
                    if (item.blockId.isNotBlank()) put("block", item.blockId)
                }
                put("location", excerpt(item.location, 180))
                put("signals", JsonArray(item.signals.map { JsonPrimitive(it) }))
                put("stale", item.stale)
                put("text", excerpt(item.text, 350))
            }
            room -= entry.toString().length + 1
            if (room < 0) {
                if (page.isEmpty()) return fail("A review identifier is too long to show. Check the guide in the app.")
                break
            }
            page += entry
        }
        val result = buildJsonObject {
            put(REVIEW_QUEUE, true)
            put("total", open.size)
            put("from", start)
            if (start + page.size < open.size) put("next_from", start + page.size)
            put("items", JsonArray(page))
        }
        return BookWriter.Result(book, result.toString())
    }

    private fun excerpt(s: String, limit: Int): String =
        if (s.length <= limit) s else s.take(limit - 1).trimEnd { it.isHighSurrogate() } + "…"

    /**
     * [input]'s action on [book]. [sources] are what tools computed and the notes on the deck say (read only for a write);
     * [calculated] the answers of tools whose whole answer is a number (`Numbers.BARE_TOOLS`); [heard] what was only read
     * outside or read back, which stands behind a line that says whose number it is (`Evidence.forBook`).
     */
    fun run(
        book: GuideBook,
        input: JsonObject,
        ctx: BookWriter.Context,
        sources: () -> List<String> = { emptyList() },
        calculated: () -> List<String> = { emptyList() },
        heard: () -> List<String> = { emptyList() },
    ): BookWriter.Result = run(book, input, ctx, null, sources, calculated, heard)

    /** The app supplies [reviewNotes] from the selected deck only for a queue read, never from tool input. */
    fun run(
        book: GuideBook,
        input: JsonObject,
        ctx: BookWriter.Context,
        reviewNotes: BookNotes?,
        sources: () -> List<String> = { emptyList() },
        calculated: () -> List<String> = { emptyList() },
        heard: () -> List<String> = { emptyList() },
    ): BookWriter.Result {
        val w = BookWriter
        val action = ToolArgs.string(input, "action")
        if ("methodology" in input || "reviews" in input || "reviewScope" in input || "review_scope" in input)
            return BookWriter.Result(book, "Only the author can change reviews or methodology in the app.", false)
        if (action == REVIEW_QUEUE) return queue(book, input, ctx, reviewNotes ?: BookNotes())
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
            // Old imports may reuse a block id. A single finding must never change multiple passages.
            if (action == "replace_block" && replaced != null) {
                val block = ToolArgs.string(input, "block")
                if (block == null || replaced.sections.sumOf { section -> section.blocks.count { it.id == block } } > 1)
                    return BookWriter.Result(book, "A single edit needs a unique block id. Read the full chapter and fix its ids first.", false)
            }
            // One that said it was an estimate, or whose it was, passes only where the new words say so too.
            val (carried, marked) = replaced?.let { w.numberTexts(GuideBook.json.encodeToJsonElement(GuideBook.Chapter.serializer(), it)) }.orEmpty().partition(Evidence::plain)
            val all = sources() + w.facts(book, ctx) + carried
            val sent = ToolArgs.element(input, when (action) { "replace_block" -> "with"; "add_section" -> "section"; else -> "chapter" })
            val unsourced = Evidence.unsourced(w.numberTexts(sent), all, calculated(), heard() + marked)
            if (unsourced.isNotEmpty()) {
                return BookWriter.Result(book, numbersRefusal(unsourced.map { it.written }), false)
            }
        }
        return when (action) {
            "outline" -> BookWriter.Result(book, when (ToolArgs.string(input, "for")) {
                "names" -> GuidePages.namesJson(book, ToolArgs.int(input, "from") ?: 0)
                "writing_style" -> GuidePages.styleJson(book, ToolArgs.int(input, "from") ?: 0)
                else -> w.outline(book, ctx)
            })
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
