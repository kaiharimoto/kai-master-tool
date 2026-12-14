package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.attr
import com.kaiharimoto.mastertool.core.ai.report.book.BookHtml.esc

/** Shared by both HTML editions. The public text never passes through guide markup, card indexing or personal marks. */
object GuideMethodologyHtml {
    // A chapter called "Guide methodology" may already own the default fragment in the standard edition.
    private fun anchor(book: GuideBook, prefix: String): String {
        var id = "guide-methodology"
        while (book.chapters.any { c -> c.id == id || c.sections.any { s -> s.id == id || s.blocks.any { it.id == id } } }) {
            id += "-note"
        }
        return attr(prefix + id)
    }

    /** Keep this after the ordered list so it never becomes a numbered chapter or a bookmark. */
    fun link(book: GuideBook, prefix: String = ""): String {
        if (book.methodology.isBlank()) return ""
        return """<a href="#${anchor(book, prefix)}" style="display:inline-flex;align-items:center;min-height:44px;margin-top:12px;color:inherit;font-size:14px;font-weight:500;text-decoration:underline;text-underline-offset:4px">Methodology</a>"""
    }

    internal fun section(book: GuideBook, prefix: String = ""): String {
        if (book.methodology.isBlank()) return ""
        val id = anchor(book, prefix)
        return buildString {
            append("""<section aria-labelledby="$id" style="grid-column:1/-1;max-width:65ch;min-width:0;margin-top:var(--rhythm,48px);line-height:1.55;overflow-wrap:anywhere">""")
            append("""<h3 id="$id" tabindex="-1" style="scroll-margin-top:var(--nav-offset,96px);margin:0 0 1em;font-size:1em;font-weight:500">Methodology</h3>""")
            append("""<p style="margin:0;white-space:pre-wrap">""")
            // Only a complete HTTPS address on its own line becomes a link. Keep its real destination visible.
            book.methodology.lineSequence().forEachIndexed { index, line ->
                if (index != 0) append('\n')
                val url = line.trim()
                if (GuideLink("Source", url).safe) {
                    append("""<a href="${attr(url)}" target="_blank" rel="noopener noreferrer" style="color:inherit;text-underline-offset:3px">${esc(url)}</a>""")
                } else append(esc(line))
            }
            append("</p></section>")
        }
    }
}
