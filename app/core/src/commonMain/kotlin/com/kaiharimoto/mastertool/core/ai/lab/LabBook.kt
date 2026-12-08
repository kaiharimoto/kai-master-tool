package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * `reader_guide` in a lab run: the shipped tool's actions and checks (`AiMemoryTools.readerGuide`, `BookWriter`) on the run's
 * own book, which the lab keeps in its own folder. Pure: the caller stores what comes back.
 *
 * Two differences, both a lab's: a run has no person, so the words of its first message never prove a number (the shipped
 * check counts the person's words; in a lab the brief is the lab's, and a variant's brief must not smuggle numbers in), and
 * with [HarnessVariant.loop]'s `partial_chapters` a chapter keeps the sections that pass (gap H5).
 */
object LabBook {
    /** Why a write was refused, for the run's counts: [NUMBERS] (a number nothing computed), [CHECK] (BookWriter's checks). */
    const val NUMBERS = "numbers"
    const val CHECK = "check"

    class Outcome(val result: BookWriter.Result, val refused: String? = null, val keptSections: Int = 0, val sentSections: Int = 0)

    val ACTIONS = listOf("outline", "set_outline", "set_front", "write_chapter", "read_chapter", "remove_chapter", "facts")

    /**
     * One `reader_guide` call: [input] as the model sent it, on [book], judged with [ctx] (the run's deck, its print and its
     * notes' hash), [transcript] (the run's own turns: what its tools computed) and [notes] (the run's copy of the guide's
     * entries, which the shipped check also reads).
     */
    fun run(
        input: JsonObject,
        book: GuideBook,
        ctx: BookWriter.Context,
        transcript: List<ChatTurn>,
        notes: List<String>,
        partial: Boolean = false,
        /** Numbers the app itself put in the run's first message (H7, [LabFacts]): computed by the app, so they prove. */
        appFacts: List<String> = emptyList(),
    ): Outcome {
        val w = BookWriter
        val action = ToolArgs.string(input, "action")
        if (action == "write_chapter") {
            val chapter = ToolArgs.element(input, "chapter")
            val proven = proofs(book, ctx, transcript, notes, appFacts)
            val unsourced = unsourced(chapter, proven)
            if (!partial || unsourced.isEmpty()) {
                if (unsourced.isNotEmpty()) return Outcome(BookWriter.Result(book, refusal(unsourced.map { it.written }), false), NUMBERS)
                val r = w.writeChapter(book, chapter, ctx)
                return Outcome(r, if (r.ok) null else CHECK, sentSections = sections(chapter).size, keptSections = if (r.ok) sections(chapter).size else 0)
            }
            return partially(book, chapter as? JsonObject, ctx, proven)
        }
        val r = when (action) {
            "outline" -> BookWriter.Result(book, w.outline(book, ctx))
            "set_outline" -> w.setOutline(book, ToolArgs.objects(input, "chapters"))
            "set_front" -> w.setFront(book, input, ctx)
            "read_chapter" -> w.readChapter(book, ToolArgs.string(input, "id").orEmpty())
            "remove_chapter" -> w.removeChapter(book, ToolArgs.string(input, "id").orEmpty())
            "facts" -> BookWriter.Result(book, w.facts(book, ctx))
            else -> BookWriter.Result(book, "Actions: ${ACTIONS.joinToString()}.", false)
        }
        return Outcome(r, if (r.ok || action !in WRITES) null else CHECK)
    }

    /** The actions that change the book. */
    val WRITES = setOf("set_outline", "set_front", "write_chapter", "remove_chapter")

    /** What a number in the book may be proven by in this run: tools' answers (never the lab's own first message), the facts, the notes. */
    class Proofs(val sources: List<String>, val calculated: List<String>)

    fun proofs(book: GuideBook, ctx: BookWriter.Context, transcript: List<ChatTurn>, notes: List<String>, appFacts: List<String> = emptyList()): Proofs {
        val said = Evidence.sources(transcript).filter { it.tool != Evidence.PERSON }
        return Proofs(
            said.filter { it.tool !in Numbers.BARE_TOOLS }.map { it.content } + BookWriter.facts(book, ctx) + notes + appFacts,
            said.filter { it.tool in Numbers.BARE_TOOLS }.map { it.content },
        )
    }

    /** The numbers in [chapter] nothing computed, estimates left alone: the shipped check. */
    fun unsourced(chapter: JsonElement?, p: Proofs): List<Numbers.Claimed> =
        textsOf(chapter).filter { !Numbers.isEstimate(it) }.flatMap { Numbers.unsourced(it, p.sources, p.calculated) }

    private fun refusal(written: List<String>) =
        "Not written: the book's numbers are the deck's facts (the facts action) or a check's, and nothing computed " +
            written.distinct().joinToString { "“$it”" } + ". Compute it first, or leave the number out, or mark the line “(estimate)”."

    /** H5: the sections that pass kept, the rest named with what to fix. None passing is the whole refusal, as shipped. */
    private fun partially(book: GuideBook, chapter: JsonObject?, ctx: BookWriter.Context, p: Proofs): Outcome {
        val all = sections(chapter)
        if (chapter == null || all.isEmpty()) {
            val r = BookWriter.writeChapter(book, chapter, ctx)
            return Outcome(r, if (r.ok) null else CHECK)
        }
        val problems = LinkedHashMap<Int, List<String>>()
        all.forEachIndexed { i, s ->
            val numbers = unsourced(s, p).map { it.written }
            val one = JsonObject(chapter + ("sections" to JsonArray(listOf(s))))
            val read = runCatching { GuideBook.json.decodeFromJsonElement(GuideBook.Chapter.serializer(), one) }.getOrNull()
            val checks = read?.let { BookWriter.check(it, ctx) } ?: listOf("this section did not read as a section of blocks")
            val found = (if (numbers.isEmpty()) emptyList() else listOf(refusal(numbers))) + checks
            if (found.isNotEmpty()) problems[i] = found
        }
        val kept = all.filterIndexed { i, _ -> i !in problems }
        if (kept.isEmpty()) {
            val numbersOnly = problems.values.all { list -> list.all { it.startsWith("Not written") } }
            return Outcome(
                BookWriter.Result(book, "Not kept — fix these and write it again:\n" + problems.values.flatten().joinToString("\n") { "- $it" }, false),
                if (numbersOnly) NUMBERS else CHECK, sentSections = all.size,
            )
        }
        val r = BookWriter.writeChapter(book, JsonObject(chapter + ("sections" to JsonArray(kept))), ctx)
        if (!r.ok) return Outcome(r, CHECK, sentSections = all.size)
        val title = (chapter["title"] as? JsonPrimitive)?.content.orEmpty()
        val left = if (problems.isEmpty()) "" else "\n\nKept ${kept.size} of ${all.size} sections. Not kept — fix these and write \"$title\" again with every section:\n" +
            problems.entries.joinToString("\n") { (i, list) -> "- Section ${i + 1} (${titleOf(all[i])}): " + list.joinToString(" ") }
        return Outcome(BookWriter.Result(r.book, r.message + left), if (problems.isEmpty()) null else partialKind(problems), kept.size, all.size)
    }

    private fun partialKind(problems: Map<Int, List<String>>) = if (problems.values.all { l -> l.all { it.startsWith("Not written") } }) NUMBERS else CHECK

    private fun sections(chapter: JsonElement?): List<JsonElement> = ((chapter as? JsonObject)?.get("sections") as? JsonArray).orEmpty()

    private fun titleOf(s: JsonElement): String = ((s as? JsonObject)?.get("title") as? JsonPrimitive)?.content.orEmpty().ifBlank { "untitled" }

    /** Every string in [e], for the number check (as the shipped tool reads a chapter). */
    fun textsOf(e: JsonElement?): List<String> = when (e) {
        null -> emptyList()
        is JsonObject -> e.values.flatMap { textsOf(it) }
        is JsonArray -> e.flatMap { textsOf(it) }
        is JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
    }
}
