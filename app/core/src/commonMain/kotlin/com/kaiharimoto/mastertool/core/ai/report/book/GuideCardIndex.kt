package com.kaiharimoto.mastertool.core.ai.report.book

import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray

/** Half-open offsets in the original string. Negative ids belong to this book's archetypes. */
data class GuideCardMatch(val cardId: Int, val start: Int, val end: Int, val name: String)
data class GuideCardMention(
    val cardId: Int, val chapterId: String, val sectionId: String, val blockId: String, val name: String, val excerpt: String,
)

/**
 * A guide's vocabulary comes from named cards, the deck, and the author's short forms.
 * A pool-wide substring search would turn ordinary words like "Return" and "Question" into cards.
 * Resolve each distinct name once, then match the longest complete phrase left to right.
 */
class GuideCardIndex private constructor(
    private val book: GuideBook,
    private val entries: Map<String, Entry>,
    val archetypes: Map<Int, String>,
    private val deck: List<String>,
    private val displayedRows: ((Block.Cells) -> List<Pair<String, List<String>>>)?,
) {
    private data class Entry(val key: String, val id: Int, val name: String)
    private val starts = entries.values.groupBy { it.key.first() }
        .mapValues { (_, list) -> list.sortedByDescending { it.key.length } }

    fun id(name: String): Int? = entries[guideNameKey(name)]?.id

    private fun word(c: Char) = c.isLetterOrDigit() || c == '_'
    private fun fold(c: Char) = if (c == '’' || c == '‘') '\'' else c.lowercaseChar()

    /** No regular expressions from authored names. Keep source offsets even around typographic punctuation. */
    fun matches(text: String): List<GuideCardMatch> = buildList {
        var i = 0
        while (i < text.length) {
            if (text.startsWith("[[", i)) {
                val end = text.indexOf("]]", i + 2)
                if (end >= 0) {
                    entries[guideNameKey(text.substring(i + 2, end))]?.let {
                        add(GuideCardMatch(it.id, i + 2, end, it.name))
                    }
                    i = end + 2
                    continue
                }
            }
            if (i > 0 && word(text[i - 1])) { i++; continue }
            val entry = starts[fold(text[i])]?.firstOrNull { item ->
                val end = i + item.key.length
                end <= text.length && (end == text.length || !word(text[end])) &&
                    item.key.indices.all { fold(text[i + it]) == item.key[it] }
            }
            if (entry == null) { i++; continue }
            val end = i + entry.key.length
            add(GuideCardMatch(entry.id, i, end, entry.name))
            i = end
        }
    }

    /** The native reader can jump by stable block id. HTML indexes its final rendered occurrences instead. */
    val mentions: List<GuideCardMention> by lazy {
        buildList<GuideCardMention> {
            for (chapter in book.chapters) {
                fun index(text: String, section: String = "", block: String = "") {
                    for (m in matches(text)) {
                        val a = (m.start - 46).coerceAtLeast(0)
                        val b = (m.end + 64).coerceAtMost(text.length)
                        val words = text.substring(a, b).replace("[[", "").replace("]]", "")
                            .replace("**", "").replace('\n', ' ').trim()
                        add(GuideCardMention(m.cardId, chapter.id, section, block, m.name,
                            (if (a == 0) "" else "…") + words + if (b == text.length) "" else "…"))
                    }
                }
                index(chapter.title)
                index(chapter.summary)
                for (section in chapter.sections) {
                    index(section.title, section.id)
                    for (block in section.blocks) {
                        if (block is Block.Unknown) continue
                        if (block is Block.Text && block.representativeCard.isNotBlank()) {
                            // Keep every occurrence in the visible words. A print adds one landing
                            // only when this paragraph does not already name its card or an alias.
                            val first = size
                            index(block.text, section.id, block.id)
                            index(block.label, section.id, block.id)
                            for (link in block.links) if (link.safe) index(link.label, section.id, block.id)
                            if (block.imageName != null) index(block.imageAlt, section.id, block.id)
                            val name = block.representativeName ?: continue
                            val card = entries[guideNameKey(name)] ?: continue
                            if (card.id > 0 && subList(first, size).none { it.cardId == card.id }) {
                                add(GuideCardMention(card.id, chapter.id, section.id, block.id, card.name, card.name))
                            }
                            continue
                        }
                        if (block is Block.Cells) {
                            if (block.hasGuideLayout && displayedRows != null) {
                                val rows = displayedRows(block)
                                rows.flatMap { it.second }.distinct().forEach { index(it, section.id, block.id) }
                                for ((name, _) in rows) index(block.caption(name), section.id, block.id)
                                continue
                            }
                            val names = if ((block.layout == "fitted" || block.hasGuideLayout) && deck.isNotEmpty()) deck
                                else book.roles.flatMap { role -> role.cards.map { it.card } } + deck
                            names.distinct()
                                .forEach { index(it, section.id, block.id) }
                            block.captions.values.forEach { index(it, section.id, block.id) }
                            continue
                        }
                        // Use the same block wire format as the writer. Index string fields, never ids or metadata.
                        fun collect(value: JsonElement) {
                            when (value) {
                                is JsonArray -> value.forEach { collect(it) }
                                is JsonObject -> value.forEach { (key, v) -> if (key !in hidden) collect(v) }
                                is JsonPrimitive -> if (value.isString) index(value.content, section.id, block.id)
                            }
                        }
                        collect(GuideBook.json.encodeToJsonElement(BlockList, listOf(block)).jsonArray.first())
                    }
                }
            }
        }
    }

    companion object {
        private val hidden = setOf("id", "type", "kind", "ref", "of", "compute", "role", "checked", "desk", "phone", "mobileCards")

        fun build(book: GuideBook, resolve: (String) -> Int?) = build(book, emptyList(), resolve)

        fun build(book: GuideBook, otherCards: List<String>, resolve: (String) -> Int?) =
            buildIndex(book, otherCards, resolve, null)

        /** In the reader use the visible groups. A removed role must not leave phantom references. */
        fun build(
            book: GuideBook, main: List<String>?, extra: List<String>?, side: List<String>?, resolve: (String) -> Int?,
        ): GuideCardIndex {
            val counts = main.orEmpty().groupingBy { it.lowercase() }.eachCount()
            return buildIndex(book, main.orEmpty() + extra.orEmpty() + side.orEmpty(), resolve) { block ->
                block.deckRows(book, { counts[it.lowercase()] ?: 0 }, extra, side, main)
            }
        }

        private fun buildIndex(
            book: GuideBook, otherCards: List<String>, resolve: (String) -> Int?,
            displayedRows: ((Block.Cells) -> List<Pair<String, List<String>>>)?,
        ): GuideCardIndex {
            val entries = linkedMapOf<String, Entry>()
            val groups = mutableMapOf<Int, String>()
            val names = mutableMapOf<Int, String>()
            fun put(name: String, id: Int, canonical: String) {
                val key = guideNameKey(name)
                if (key.isNotEmpty() && !key.startsWith('#') && !key.startsWith('^') && key !in entries)
                    entries[key] = Entry(key, id, canonical)
            }
            val explicit = Block.named(GuideBook.write(book.copy(
                home = GuideHome(), cardAliases = emptyMap(), archetypes = emptyMap(), writingStyle = "", methodology = "",
            )))
            (book.cards() + otherCards + explicit + book.cardAliases.values).distinct().forEach { name ->
                val id = resolve(name)?.takeIf { it > 0 } ?: return@forEach
                val canonical = names.getOrPut(id) { name.trim() }
                put(name, id, canonical)
            }
            book.archetypes.keys.forEachIndexed { i, name ->
                val id = -i - 1
                put(name, id, name)
                groups[id] = name
            }
            val aliases = book.cardAliases.entries.groupBy { guideNameKey(it.key) }
            aliases.forEach { (key, values) ->
                val targets = values.map { entries[guideNameKey(it.value)] }.distinct()
                targets.singleOrNull()?.let { put(key, it.id, it.name) }
            }
            return GuideCardIndex(book, entries, groups, otherCards, displayedRows)
        }
    }
}
