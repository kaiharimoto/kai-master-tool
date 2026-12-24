package com.kaiharimoto.mastertool.core.ai.lab

import com.kaiharimoto.mastertool.core.ai.ChatTurn
import com.kaiharimoto.mastertool.core.ai.ToolArgs
import com.kaiharimoto.mastertool.core.ai.evidence.Evidence
import com.kaiharimoto.mastertool.core.ai.evidence.Numbers
import com.kaiharimoto.mastertool.core.ai.report.book.BookWriter
import com.kaiharimoto.mastertool.core.ai.report.book.GuideBook
import com.kaiharimoto.mastertool.core.ai.report.book.ReaderGuideTool
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * `reader_guide` in a lab run: the shipped tool ([ReaderGuideTool], which `AiMemoryTools.readerGuide` runs) on the run's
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

    /** The shipped tool's actions ([ReaderGuideTool]): a lab run is handed the very tool a shipped run is. */
    val ACTIONS = ReaderGuideTool.ACTIONS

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
        val action = ToolArgs.string(input, "action")
        val proven = proofs(book, ctx, transcript, notes, appFacts)
        // The shipped tool: its base check, its number check, its action. The lab's own part is only what it is handed: the
        // run's proofs, never the person's words.
        val r = ReaderGuideTool.run(book, input, ctx, { proven.sources }, { proven.calculated }, { proven.heard })
        val numbers = !r.ok && r.message.startsWith(ReaderGuideTool.NUMBERS_REFUSAL)
        // H5: a chapter refused for its numbers keeps the sections that pass.
        if (action == "write_chapter" && partial && numbers) return partially(book, ToolArgs.element(input, "chapter") as? JsonObject, ctx, proven)
        val sent = if (action == "write_chapter") sections(ToolArgs.element(input, "chapter")).size else 0
        val refused = when {
            r.ok || action !in WRITES -> null
            numbers -> NUMBERS
            else -> CHECK
        }
        return Outcome(r, refused, keptSections = if (r.ok) sent else 0, sentSections = sent)
    }

    /** The actions that change the book. */
    val WRITES = ReaderGuideTool.WRITES

    /**
     * What a number in the book may be proven by in this run: tools' answers (never the lab's own first message), the facts, the
     * notes; and what was only read, behind a line that says whose it is.
     */
    class Proofs(val sources: List<String>, val calculated: List<String>, val heard: List<String> = emptyList())

    fun proofs(book: GuideBook, ctx: BookWriter.Context, transcript: List<ChatTurn>, notes: List<String>, appFacts: List<String> = emptyList()): Proofs {
        val said = Evidence.sources(transcript).filter { it.tool != Evidence.PERSON }
        val held = Evidence.forBook(said, notes)
        return Proofs(held.sources + BookWriter.facts(book, ctx) + appFacts, held.calculated, held.heard)
    }

    /** The numbers in [chapter] nothing computed, estimates left alone: the shipped check, a written chart's values included. */
    fun unsourced(chapter: JsonElement?, p: Proofs): List<Numbers.Claimed> =
        Evidence.unsourced(BookWriter.numberTexts(chapter), p.sources, p.calculated, p.heard)

    private fun refusal(written: List<String>) = ReaderGuideTool.numbersRefusal(written)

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
            val numbersOnly = problems.values.all { list -> list.all { it.startsWith(ReaderGuideTool.NUMBERS_REFUSAL) } }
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

    private fun partialKind(problems: Map<Int, List<String>>) =
        if (problems.values.all { l -> l.all { it.startsWith(ReaderGuideTool.NUMBERS_REFUSAL) } }) NUMBERS else CHECK

    private fun sections(chapter: JsonElement?): List<JsonElement> = ((chapter as? JsonObject)?.get("sections") as? JsonArray).orEmpty()

    private fun titleOf(s: JsonElement): String = ((s as? JsonObject)?.get("title") as? JsonPrimitive)?.content.orEmpty().ifBlank { "untitled" }

    /** Every string in [e]: the words a measure reads (the numbers a check reads are [BookWriter.numberTexts]). */
    fun textsOf(e: JsonElement?): List<String> = when (e) {
        null -> emptyList()
        is JsonObject -> e.values.flatMap { textsOf(it) }
        is JsonArray -> e.flatMap { textsOf(it) }
        is JsonPrimitive -> if (e.isString) listOf(e.content) else emptyList()
    }
}
