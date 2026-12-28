package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive

/**
 * The prose pass (kai, 2026-12-08: the writing must not "feel overtly ai generated … eloquent and reading flow/rhythm
 * should not be monotonous"; docs/harness/DECISIONS.md): once a chapter's facts are settled, Ai may rewrite its prose for
 * how it reads — and code holds everything else identical. A rewrite is kept only when:
 *
 * - the chapter has the same sections and blocks, the same kinds, in the same order, under the same ids (the person's
 *   notes are kept by block id, so a pass never orphans one);
 * - every field that is not prose is the same JSON (a line's steps, a chart's data, a formula, a card, a count);
 * - in each prose field, the same numbers, the same `[[cards]]`, the same references and the same quoted words, each as
 *   often as before — so no fact, proof or card name changes for style.
 *
 * Prose is the words a reader reads as argument or explanation: listed in [PROSE] by block kind. Titles and the chapter's
 * summary are prose too. Pure: the app stores what passes.
 */
object BookProse {
    /** A block kind's prose fields, by their JSON names (a nested list's items by the list's name). */
    val PROSE: Map<String, Set<String>> = mapOf(
        "text" to setOf("text"),
        "callout" to setOf("text"),
        "lesson" to setOf("maxim"),
        "claim" to setOf("claim", "mechanism", "evidence", "consequence"),
        "choice" to setOf("why", "count"),
        "abstract" to setOf("text"),
        "objectives" to setOf("items"),
        "term" to setOf("definition"),
        "caption" to setOf("text"),
        "note" to setOf("text"),
        "formula" to setOf("words"),
        "hands" to setOf("verdict", "answer"),
        "cards" to setOf("note"),
        "ledger" to setOf("plan", "why"),
        "line" to setOf("note"),
        "checklist" to setOf("items"),
    )

    /**
     * What stops [after] replacing [before] as a pass over its prose: each a sentence saying what changed that may not.
     * Empty when the rewrite may be kept.
     */
    fun check(before: GuideBook.Chapter, after: GuideBook.Chapter): List<String> = buildList {
        if (after.sections.size != before.sections.size) {
            add("the pass changed the sections: ${before.sections.size} before, ${after.sections.size} after. Rewrite the words only.")
            return@buildList
        }
        if (after.title.isNotBlank()) prose("the chapter's title", before.title, after.title)?.let { add(it) }
        prose("the chapter's summary", before.summary, after.summary)?.let { add(it) }
        before.sections.zip(after.sections).forEachIndexed { si, (a, b) ->
            val where = "section ${si + 1} (\"${a.title.take(50)}\")"
            if (a.id != b.id && b.id.isNotBlank()) add("$where: its id changed from ${a.id} to ${b.id}.")
            prose("$where's title", a.title, b.title)?.let { add(it) }
            if (a.blocks.size != b.blocks.size) {
                add("$where: ${a.blocks.size} blocks before, ${b.blocks.size} after. A pass keeps every block, in its place.")
                return@forEachIndexed
            }
            a.blocks.zip(b.blocks).forEachIndexed { bi, (x, y) -> addAll(block("$where, block ${bi + 1}", x, y)) }
        }
    }

    /**
     * A chapter's prose as paragraphs, in reading order: the summary, then each section's title and its blocks' prose
     * fields. What the style measures read ([BookStyle.measure]); a block this build cannot read gives none.
     */
    fun paragraphs(c: GuideBook.Chapter): List<String> = buildList {
        if (c.summary.isNotBlank()) add(c.summary)
        c.sections.forEach { s ->
            s.blocks.forEach { b ->
                if (b is Block.Unknown) return@forEach
                val j = GuideBook.json.encodeToJsonElement(Block.serializer(), b) as? JsonObject ?: return@forEach
                val kind = (j["type"] as? JsonPrimitive)?.content.orEmpty()
                PROSE[kind].orEmpty().forEach { f -> addAll(proseOf(j, f)) }
            }
        }
    }.filter { it.isNotBlank() }

    /** [after] as [before] would be kept: every id and stamp the chapter had, the prose rewritten. */
    fun kept(before: GuideBook.Chapter, after: GuideBook.Chapter): GuideBook.Chapter = after.copy(
        id = before.id,
        // A title is prose too (B22); one left out is no title taken away.
        title = after.title.ifBlank { before.title },
        part = before.part,
        deckPrint = before.deckPrint,
        notesHash = before.notesHash,
        sections = after.sections.zip(before.sections).map { (s, was) ->
            s.copy(id = was.id, blocks = s.blocks.zip(was.blocks).map { (b, wb) ->
                // The prose pass owns the words alone. Keep the author's links, illustration and alternative text.
                if (b is Block.Text && wb is Block.Text) wb.copy(text = b.text)
                else if (b.id == wb.id) b else b.withId(wb.id)
            })
        },
    )

    private fun block(where: String, a: Block, b: Block): List<String> {
        val ja = GuideBook.json.encodeToJsonElement(Block.serializer(), a) as? JsonObject ?: return emptyList()
        val jb = GuideBook.json.encodeToJsonElement(Block.serializer(), b) as? JsonObject ?: return emptyList()
        val kind = (ja["type"] as? JsonPrimitive)?.content.orEmpty()
        if (a is Block.Unknown || b is Block.Unknown) return if (ja == jb) emptyList() else listOf("$where: a block this version cannot read is kept as it was.")
        if (kind != (jb["type"] as? JsonPrimitive)?.content) return listOf("$where: its kind changed from $kind. A pass keeps every block's kind.")
        if (b.id.isNotBlank() && a.id != b.id) return listOf("$where: its id changed from ${a.id} to ${b.id}; the person's notes are kept by it.")
        val fields = PROSE[kind].orEmpty()
        val out = mutableListOf<String>()
        // Everything that is not prose, the same JSON.
        val fixedA = strip(ja, fields)
        val fixedB = strip(jb, fields)
        if (fixedA != fixedB) out += "$where ($kind): only its words may change, never its ${changed(fixedA, fixedB).joinToString()}."
        // Each prose field: the same facts in it.
        fields.forEach { f -> proseOf(ja, f).zip(proseOf(jb, f)).forEachIndexed { k, (x, y) -> prose("$where ($kind) $f${if (k > 0) " ${k + 1}" else ""}", x, y)?.let { out += it } } }
        fields.forEach { f -> if (proseOf(ja, f).size != proseOf(jb, f).size) out += "$where ($kind): $f has ${proseOf(ja, f).size} items before, ${proseOf(jb, f).size} after." }
        return out
    }

    /** [o] with its prose fields taken out, at any depth (a line's note, a ledger's plan, a role card's note). */
    private fun strip(e: JsonElement, fields: Set<String>): JsonElement = when (e) {
        is JsonObject -> JsonObject(e.filterKeys { it !in fields && it != "id" }.mapValues { (_, v) -> strip(v, fields) })
        is JsonArray -> JsonArray(e.map { strip(it, fields) })
        else -> e
    }

    /** The strings under every [field] of [e], at any depth, in order. */
    private fun proseOf(e: JsonElement, field: String): List<String> = when (e) {
        is JsonObject -> e.flatMap { (k, v) ->
            if (k == field) when (v) {
                is JsonPrimitive -> listOf(v.content)
                is JsonArray -> v.mapNotNull { (it as? JsonPrimitive)?.content }
                else -> emptyList()
            } else proseOf(v, field)
        }
        is JsonArray -> e.flatMap { proseOf(it, field) }
        else -> emptyList()
    }

    /** The top-level keys whose values differ: what a refusal names. */
    private fun changed(a: JsonElement, b: JsonElement): List<String> {
        val x = a as? JsonObject ?: return listOf("content")
        val y = b as? JsonObject ?: return listOf("content")
        return (x.keys + y.keys).filter { x[it] != y[it] }.ifEmpty { listOf("content") }
    }

    /** Why [after] may not stand for [before] as the same prose: a number, a card, a reference or a quote not kept. */
    fun prose(where: String, before: String, after: String): String? {
        if (before == after) return null
        val lost = mutableListOf<String>()
        fun compare(what: String, a: List<String>, b: List<String>) {
            val ca = a.groupingBy { it }.eachCount()
            val cb = b.groupingBy { it }.eachCount()
            val gone = ca.filter { (k, n) -> (cb[k] ?: 0) < n }.keys
            val new = cb.filter { (k, n) -> (ca[k] ?: 0) < n }.keys
            if (gone.isNotEmpty()) lost += "$what ${gone.joinToString { "“$it”" }} gone"
            if (new.isNotEmpty()) lost += "$what ${new.joinToString { "“$it”" }} added"
        }
        compare("the number", numbers(before), numbers(after))
        compare("the name", names(before), names(after))
        compare("the quote", quotes(before), quotes(after))
        if (before.isNotBlank() && after.isBlank()) lost += "its words removed"
        if (Regex("""\(estimate\)""", RegexOption.IGNORE_CASE).findAll(before).count() != Regex("""\(estimate\)""", RegexOption.IGNORE_CASE).findAll(after).count()) {
            lost += "an \"(estimate)\" mark changed"
        }
        return if (lost.isEmpty()) null else "$where: ${lost.joinToString("; ")}. A pass keeps every number, card, reference and quote as written."
    }

    /** Every number in [t], as written ("74", "0.1494", "658,008", "3"); the words "one" to "ten" are words, free to change. */
    fun numbers(t: String): List<String> = NUMBER.findAll(names(t).fold(t) { acc, n -> acc.replace("[[$n]]", " ") }).map { it.value.trimEnd('.', ',') }.toList()

    /** Every `[[…]]` in [t]: cards, decks, terms, references and notes, as written. */
    fun names(t: String): List<String> = NAME.findAll(t).map { it.groupValues[1].trim() }.toList()

    /** Every quotation in [t] (a card's words, a ruling's), as written. */
    fun quotes(t: String): List<String> = QUOTE.findAll(t).map { it.groupValues[1] }.toList()

    // `*+` gives nothing back: with `*` Java goes a call deeper for each part, and thousands joined by commas close the app.
    private val NUMBER = Regex("""\d+(?:[.,]\d+)*+""")
    private val NAME = Regex("""\[\[([^\]]+)]]""")
    private val QUOTE = Regex("""["“]([^"”]{4,})["”]""")
}
