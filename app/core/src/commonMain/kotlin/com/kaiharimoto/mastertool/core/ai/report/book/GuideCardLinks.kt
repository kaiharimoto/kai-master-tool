package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.attr
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.esc
import com.kaiharimoto.mastertool.core.model.Attribute
import com.kaiharimoto.mastertool.core.model.Card
import kotlinx.serialization.Serializable
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

/** One export, one list of details. Only names which actually appeared in the export acquire entries. */
class GuideCardLinks(
    private val book: GuideBook,
    other: List<String>,
    card: (String) -> Card?,
) {
    private val cards = mutableMapOf<Int, Card>()
    private val index = GuideCardIndex.build(book, other) { name ->
        card(name)?.let { cards[it.id.value] = it; it.id.value }
    }
    private val used = linkedSetOf<Int>()
    private var serial = 0

    @Serializable
    private data class Info(val id: Int, val name: String, val type: String, val details: String, val text: String, val picture: String)

    private fun info(id: Int, picture: (String) -> String): Info {
        val family = index.archetypes[id]
        if (family != null) return Info(id, family, "Archetype", "In this guide", book.archetypes.getValue(family), "")
        val card = cards.getValue(id)
        fun stat(value: Int) = if (value < 0) "?" else value.toString()
        val details = buildList {
            if (card.attribute != Attribute.UNKNOWN) add(card.attribute.name)
            card.race?.takeIf(String::isNotBlank)?.let { add(it) }
            card.level?.let { add((if ("xyz" in card.frameType.lowercase()) "Rank " else "Level ") + it) }
            card.linkValue?.let { add("Link $it") }
            if (card.linkMarkers.isNotEmpty()) add(card.linkMarkers.joinToString())
            card.pendulumScale?.let { add("Scale $it") }
            card.atk?.let { add("ATK " + stat(it)) }
            card.def?.let { add("DEF " + stat(it)) }
            add(id.toString().padStart(8, '0'))
        }
        return Info(id, card.name, card.type, details.joinToString(" · "), card.description, picture(card.name))
    }

    fun catalog(picture: (String) -> String): String {
        if (used.isEmpty()) return ""
        val data = Json.encodeToString(used.map { info(it, picture) }).replace("<", "\\u003c")
            .replace(">", "\\u003e").replace("&", "\\u0026")
        return "<script type=\"application/json\" id=\"cg-catalog\">$data</script>"
    }

    private fun attributes(id: Int): String {
        used.add(id)
        val title = index.archetypes[id] ?: cards.getValue(id).name
        return "class=\"cg-mention\" data-card-id=\"$id\" role=\"button\" tabindex=\"0\" id=\"cg-ref-${++serial}\" " +
            "aria-haspopup=\"dialog\" aria-label=\"${attr(title)}\""
    }

    /** Only the renderer supplies html. All original words are escaped before becoming nodes. */
    internal fun wrap(name: String, html: String, tag: String = "span"): String {
        val id = index.id(name) ?: return html
        return "<$tag ${attributes(id)}>$html</$tag>"
    }

    fun words(text: String, svg: Boolean = false): String = buildString {
        val tag = if (svg) "tspan" else "span"
        var start = 0
        for (match in index.matches(text)) {
            append(esc(text.substring(start, match.start)))
            append("<$tag ${attributes(match.cardId)}>")
            append(esc(text.substring(match.start, match.end)))
            append("</$tag>")
            start = match.end
        }
        append(esc(text.substring(start)))
    }
}
