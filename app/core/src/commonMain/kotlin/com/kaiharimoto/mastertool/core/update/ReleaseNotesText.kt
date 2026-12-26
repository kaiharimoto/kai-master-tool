package com.kaiharimoto.mastertool.core.update

import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.ChatMarkdown
import com.kaiharimoto.mastertool.core.ai.text.Inline

/**
 * A release's notes as the update window says them: they are written in markdown for the release's page, and here they are
 * plain words under their headings, with no star, `#` or backtick left (B1086).
 */
object ReleaseNotesText {
    /** One line of them. An empty one stands between two parts. */
    data class Line(val text: String, val heading: Boolean = false)

    fun lines(notes: String): List<Line> {
        val out = mutableListOf<Line>()
        ChatMarkdown.parse(notes).forEach { block ->
            val part = part(block)
            if (part.isEmpty()) return@forEach
            if (out.isNotEmpty()) out += Line("")
            out += part
        }
        return out
    }

    private fun part(block: Block): List<Line> = when (block) {
        is Block.Heading -> listOf(Line(plain(block.inlines), heading = true))
        // A paragraph that is one bold run is how the notes name a part of a part.
        is Block.Paragraph -> listOf(Line(plain(block.inlines), heading = block.inlines.singleOrNull() is Inline.Bold))
        is Block.Bullets -> block.items.map { Line("– " + plain(it)) }
        is Block.Numbered -> block.items.mapIndexed { n, item -> Line("${block.start + n}. " + plain(item)) }
        is Block.Code -> block.text.lines().map { Line(it) }
        is Block.Quote -> listOf(Line(plain(block.inlines)))
        is Block.Table -> (listOf(block.header) + block.rows).map { row -> Line(row.joinToString(" · ") { plain(it) }) }
        // A rule is the space between two parts, and a drawn block is a conversation's.
        else -> emptyList()
    }

    private fun plain(inlines: List<Inline>): String = inlines.joinToString("") {
        when (it) {
            is Inline.Text -> it.text
            // Code or italics inside a bold run keep no mark of their own.
            is Inline.Bold -> plain(ChatMarkdown.inline(it.text))
            is Inline.Italic -> plain(ChatMarkdown.inline(it.text))
            is Inline.Code -> it.text
            is Inline.Card -> it.name
        }
    }
}
