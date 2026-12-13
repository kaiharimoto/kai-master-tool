package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.attr
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.esc

/** Reflowing guides use the same card windows and one-copy picture library as the fixed guide. */
internal class GuideCardArt(
    private val art: (String) -> String?,
    private val marks: BookMarks,
    back: String?,
    private val links: GuideCardLinks?,
) {
    private val pictures = SvgInk.Pictures()
    private val resolved = mutableMapOf<String, String>()
    private val backId by lazy { pictureId(back) }
    private val crop = Pen.coverArt(0f, 0f, 1f, 1f)

    fun library(): String = links?.catalog(::id).orEmpty() + pictures.library()

    fun words(text: String): String = links?.words(text) ?: esc(text)
    fun mention(name: String, html: String) = links?.wrap(name, html) ?: html

    // No network loads or active content in the offline book. An unavailable picture takes no space.
    private fun pictureId(uri: String?): String {
        if (uri == null || !(uri.startsWith("data:image/jpeg;base64,") || uri.startsWith("data:image/png;base64,") ||
                uri.startsWith("data:image/webp;base64,")) || uri.endsWith(',')) return ""
        return pictures.id(uri)
    }

    private fun id(name: String): String = resolved.getOrPut(name) {
        val key = when (val mark = marks.resolve(name)) {
            is BookMark.Card -> mark.card
            is BookMark.Deck -> mark.cover
            else -> name
        }
        pictureId(art(key) ?: if (key != name) art(name) else null)
    }

    /** Keep the printed name in the text. Only a picture standing on its own needs an accessible name. */
    private fun image(name: String, style: String, full: Boolean, standalone: Boolean = false, down: Boolean = false): String {
        if (name.isBlank()) return ""
        val id = id(name)
        if (id.isEmpty()) return ""
        val alt = if (standalone) "role=\"img\" aria-label=\"${attr(name)}\"" else "aria-hidden=\"true\""
        val transform = if (full) "" else " transform=\"translate(${crop[0]} ${crop[1]}) scale(${crop[2]} ${crop[3]})\""
        val overlay = if (down && backId.isNotEmpty()) "<use class=\"cg-down\" href=\"#$backId\"/>" else ""
        return "<svg class=\"cg-art $style\" data-card=\"${attr(name)}\" $alt viewBox=\"0 0 1 1\" preserveAspectRatio=\"none\">" +
            "<use href=\"#$id\"$transform/>$overlay</svg>"
    }

    fun tile(name: String) = image(name, "cg-tile", full = false)
    fun inline(name: String) = image(name, "cg-inline", full = false)
    fun named(name: String) = mention(name, inline(name) + esc(name))
    fun entry(name: String) = mention(name, tile(name) + esc(name))

    fun setMark(): String = if (!marks.marksTerms || backId.isEmpty()) "" else
        "<svg class=\"cg-art cg-set\" aria-hidden=\"true\" viewBox=\"0 0 1 1\" preserveAspectRatio=\"none\"><use href=\"#$backId\"/></svg>"

    /** The list stays readable if only some of its pictures are available. Never lose an unpictured copy. */
    fun strip(names: List<String>, full: Boolean = true, down: Boolean = false, keepMissing: Boolean = false): String {
        if (names.isEmpty()) return ""
        val items = names.joinToString("") { name ->
            val item = image(name, if (full) "cg-print" else "cg-icon", full, standalone = true, down = down).ifEmpty {
                if (keepMissing) "<span class=\"cg-no-art\" title=\"${attr(name)}\">${esc(name)}</span>" else ""
            }
            if (item.isBlank()) "" else mention(name, item)
        }
        if (items.isEmpty()) return ""
        return "<span class=\"cg-strip\">$items</span>"
    }
}
