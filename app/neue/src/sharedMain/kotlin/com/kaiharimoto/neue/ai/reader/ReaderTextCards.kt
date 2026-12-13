package com.kaiharimoto.neue.ai.reader

import com.kaiharimoto.mastertool.core.ai.report.book.Block
import com.kaiharimoto.mastertool.core.ai.report.book.BookFlow
import com.kaiharimoto.mastertool.core.ai.report.book.BookGrid
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.model.Card

/** A representative print shares the same card targets, references and text sizes as the surrounding guide. */
internal class ReaderTextCards(private val flow: BookFlow, private val cards: (String) -> Card?) {
    private val gap = 12f
    private val inlineWidth = minOf(flow.width * .21f, 96f, flow.width - gap - 252f)

    // One narrower measure shared by all illustrated paragraphs on this phone or preview.
    // Reuse the book so references and first-use emphasis survive the change in line breaks.
    private val inset by lazy {
        val width = flow.width - gap - inlineWidth
        val grid = flow.grid
        val column = (width - (grid.columns - 1) * grid.gutter) / grid.columns
        BookFlow(
            flow.faces, flow.book, flow.facts, flow.kind, flow.copies, flow.marks,
            grid.copy(width = width, column = column), extra = flow.extra, side = flow.side,
            main = flow.main, scroll = flow.scroll,
        )
    }

    fun withCard(item: BookFlow.Item): BookFlow.Item {
        val block = item.block as? Block.Text ?: return item
        val name = block.representativeName ?: return item
        if (item.side != null || cards(name) == null) return item
        val margin = flow.margin
        val stack = margin == null && inlineWidth < 52f
        val size = when {
            margin != null -> minOf(margin.width, flow.scroll?.reading?.cardWidth ?: 130f, 148f)
            stack -> 64f
            else -> inlineWidth
        }
        val print = flow.pen.record(margin?.width ?: flow.width) {
            printed(name, if (margin == null && !stack) flow.width - size else 0f, 0f, size)
            BookGrid.cardHeight(size) + if (stack) gap else 0f
        }
        fun piece(d: Drawing) = BookFlow.Piece(d, flow.grid.linesOf(d.height))
        if (margin != null) return item.beside(BookFlow.Item(listOf(piece(print)), BookFlow.Gap.NONE))
        // At the smallest widths the card leads the paragraph, leaving its full measure intact.
        val pieces = if (stack) listOf(piece(print)) + item.pieces else {
            val text = inset.block(block).singleOrNull()?.pieces ?: return item
            val first = text.firstOrNull()?.drawing ?: return item
            val lead = Drawing(flow.width, maxOf(first.height, print.height), first.ops + print.ops)
            listOf(piece(lead)) + text.drop(1)
        }
        return BookFlow.Item(pieces, item.gap, block, item.id, item.wide)
    }
}
