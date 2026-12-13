package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put

/**
 * The guide read a page at a time, never cut (`docs/operator/REDTEAM.md` S3, IMPROVEMENTS #10, #17). A chapter is read in
 * pages of whole blocks, each page under [PAGE] characters, and the chapter's [stamp] is given only on the last one: a whole
 * chapter is rewritten only with that stamp as its `base`, so a rewrite is never made from a read that stopped short — and
 * never over a chapter that changed since it was read. A one-block fix is `replace_block`, which needs no stamp; a section
 * added (`add_section`, IMPROVEMENTS #73) names the stamp and sends nothing else of the chapter back.
 *
 * Pure: the tool (`reader_guide`) and the operator's `desk_guide` both page through it.
 */
object GuidePages {
    /** A page's room, under every cap a result meets (`Compaction.RESULT_CAP`, the operator's 15,000). */
    const val PAGE = 12_000

    /** What a chapter is, as written: a short hash of its whole JSON. Any change to any block changes it. */
    fun stamp(c: GuideBook.Chapter): String {
        val text = GuideBook.json.encodeToString(GuideBook.Chapter.serializer(), c)
        var h = -0x340d631b7bdddcdbL
        for (ch in text) {
            h = h xor ch.code.toLong()
            h *= 0x100000001b3L
        }
        return h.toULong().toString(16).padStart(16, '0')
    }

    /** The chapter whose id or title is [id], or null. */
    fun find(book: GuideBook, id: String): GuideBook.Chapter? =
        book.chapters.firstOrNull { it.id == id } ?: book.chapters.firstOrNull { it.title.equals(id, ignoreCase = true) }

    /** One page: the blocks [from] until [next] (null on the last page) of [total], and its words. */
    class Page(val text: String, val from: Int, val next: Int?, val total: Int)

    private class Unit(val section: GuideBook.Section, val block: Block, val json: JsonElement)

    private fun units(c: GuideBook.Chapter): List<Unit> = c.sections.flatMap { s ->
        s.blocks.map { b -> Unit(s, b, GuideBook.json.encodeToJsonElement(Block.serializer(), b)) }
    }

    /** The blocks from [from] that fit [room] measured by [size]; at least one, so a page always moves on. */
    private fun take(all: List<Unit>, from: Int, room: Int, size: (Unit) -> Int): List<Unit> {
        val out = mutableListOf<Unit>()
        var used = 0
        for (u in all.drop(from)) {
            val n = size(u)
            if (out.isNotEmpty() && used + n > room) break
            out += u
            used += n
        }
        return out
    }

    /**
     * `read_chapter`'s page: the chapter's head and the blocks from [from] as JSON, grouped by their sections, with the page's
     * place; the last page carries `base`, the stamp a whole rewrite must name.
     */
    fun json(c: GuideBook.Chapter, from: Int = 0, reserve: Int = 0): Page {
        val all = units(c)
        val start = from.coerceIn(0, all.size)
        val page = take(all, start, PAGE - 600 - reserve) { it.json.toString().length + 2 }
        val end = start + page.size
        val last = end >= all.size
        val body = buildJsonObject {
            put("id", c.id)
            put("title", c.title)
            if (c.part.isNotBlank()) put("part", c.part)
            put("summary", c.summary)
            put("sections", buildJsonArray {
                page.groupBy { it.section.id.ifBlank { it.section.title } }.values.forEach { us ->
                    add(buildJsonObject {
                        put("id", us.first().section.id)
                        put("title", us.first().section.title)
                        put("blocks", JsonArray(us.map { it.json }))
                    })
                }
            })
            put("page", "blocks ${start + 1}–$end of ${all.size}")
            if (last) put("base", stamp(c)) else put("next_from", end)
        }
        return Page(body.toString(), start, if (last) null else end, all.size)
    }

    /** The same page in words, for a person or for Claude: each block's kind and id, then every string it holds. */
    fun text(c: GuideBook.Chapter, from: Int = 0): Page {
        val all = units(c)
        val start = from.coerceIn(0, all.size)
        val page = take(all, start, PAGE - 400) { words(it).length + 1 }
        val end = start + page.size
        val last = end >= all.size
        val text = buildString {
            append("# ${c.title} [${c.id}]\n")
            if (start == 0 && c.summary.isNotBlank()) append(c.summary).append('\n')
            var section: GuideBook.Section? = null
            page.forEach { u ->
                if (u.section !== section) {
                    section = u.section
                    append("\n## ${u.section.title} [${u.section.id}]\n")
                }
                append(words(u)).append('\n')
            }
            append(
                if (last) "\n[Blocks ${start + 1}–$end of ${all.size}: the end. base: ${stamp(c)}]"
                else "\n[Blocks ${start + 1}–$end of ${all.size}. Continue with from=$end.]",
            )
        }
        return Page(text, start, if (last) null else end, all.size)
    }

    /** The book's plan with each chapter's size in characters of words, for choosing what to read. */
    fun outline(book: GuideBook): String = buildString {
        append("# ${book.title}\n")
        appendLine(tagline(book))
        appendLine(BookStyle.preference(book))
        appendLine(home(book))
        appendLine(names(book))
        book.chapters.forEachIndexed { i, c ->
            val us = units(c)
            val chars = us.sumOf { words(it).length }
            append("${i + 1}. [${c.id}] ${c.title} — ")
            append(if (c.written) "${c.sections.size} sections, ${us.size} blocks, $chars characters" else "planned")
            append('\n')
        }
    }.trim()

    internal fun home(book: GuideBook): String = "Guide home " +
        (if (book.home.enabled) "enabled (${book.home.artwork})" else "off") +
        ". Use reader_guide read_home for the design or set_front with home to edit it."

    /** Keep long indexes out of the chapter list. An explicit read is paged just like a home design. */
    internal fun names(book: GuideBook): String {
        val text = nameIndex(book)
        return if (text.length <= 2_000) "Guide names $text" else
            "Guide names (${book.cardAliases.size} card_aliases, ${book.archetypes.size} archetypes). Use reader_guide outline with for=\"names\"."
    }

    private fun nameIndex(book: GuideBook): String = buildJsonObject {
        put("card_aliases", JsonObject(book.cardAliases.mapValues { JsonPrimitive(it.value) }))
        put("archetypes", JsonObject(book.archetypes.mapValues { JsonPrimitive(it.value) }))
    }.toString()

    internal fun namesJson(book: GuideBook, from: Int): String = pageJson(nameIndex(book), from)

    internal fun homeJson(home: GuideHome, from: Int): String = pageJson(GuideHome.write(home), from)

    /** Return small objects as plain JSON. Large ones carry UTF-16 offsets and slices of the same JSON.
     * Account for the second layer of quoting and never split a supplementary character across results. */
    private fun pageJson(text: String, from: Int): String {
        if (text.length <= PAGE) return text
        fun boundary(at: Int): Int = if (at in 1 until text.length && text[at].isLowSurrogate() && text[at - 1].isHighSurrogate()) at - 1 else at
        val start = boundary(from.coerceIn(0, text.length))
        val end = boundary(minOf(text.length, start + (PAGE - 200) / 2))
        return buildJsonObject {
            put("from", start)
            put("chunk", text.substring(start, end))
            if (end < text.length) put("next_from", end)
        }.toString()
    }

    internal fun tagline(book: GuideBook): String = "Key tagline (key_tagline): " + buildJsonObject {
        put("template", book.keyTagline.template)
        if (book.keyTagline.text.isNotBlank()) put("text", book.keyTagline.text)
        if (book.keyTagline.value.isNotBlank()) put("value", book.keyTagline.value)
    }

    private fun words(u: Unit): String {
        val block = u.block
        // The caption keys carry meaning. A flat list of values loses which group each sentence explains.
        if (block is Block.Cells && block.hasGuideLayout) return buildString {
            append("- (cells ${block.id}) layout=${block.layout.ifBlank { "roles" }} · overview=${block.overview}")
            for ((role, caption) in block.captions) append("\n  $role — $caption")
        }
        return "- (${(u.json as? JsonObject)?.get("type")?.let { (it as? JsonPrimitive)?.content } ?: "block"} ${block.id}) " +
            strings(u.json).filter { it.isNotBlank() && it != block.id }.joinToString(" · ")
    }

    private fun strings(e: JsonElement): List<String> = when (e) {
        is JsonObject -> e.entries.filter { it.key != "type" && it.key != "id" }.flatMap { strings(it.value) }
        is JsonArray -> e.flatMap { strings(it) }
        is JsonPrimitive -> if (e.isString) listOf(e.content) else listOf(e.content)
    }

    /**
     * [c] with its block [blockId] replaced by [with] (given the same id), or why not. The chapter keeps every other block as
     * it was: a one-word fix never rewrites a chapter (IMPROVEMENTS #17).
     */
    fun replaceBlock(c: GuideBook.Chapter, blockId: String, with: Block): Pair<GuideBook.Chapter?, String> {
        var hit = false
        val sections = c.sections.map { s ->
            s.copy(blocks = s.blocks.map { b -> if (b.id == blockId) { hit = true; with.withId(blockId) } else b })
        }
        return if (!hit) null to "No block $blockId in \"${c.title}\": read_chapter gives each block's id."
        else c.copy(sections = sections) to "Replaced block $blockId in \"${c.title}\"."
    }
}
