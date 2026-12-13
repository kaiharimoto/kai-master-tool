package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * The guide's grid (FORMAT.md §2, frame A "Fields", kai's choice): a Müller-Brockmann grid of columns and lines, three
 * sizes of one family. Pages are drawn in fields of lines with one line between; a capital's top and a picture's top hang
 * from a line, so a picture and the words beside it start level.
 *
 * All in points from the page's top left — the phone's points are the phone's pixels. Lines are numbered from 1; a line's
 * top is [lineY]. A drawing that holds a block is laid out with its own origin at column 1's left edge and a line's top:
 * [col] gives a column's left edge in that drawing.
 */
data class BookGrid(
    val name: String,
    val width: Float,
    val height: Float,
    val columns: Int,
    /** One column's width. */
    val column: Float,
    val gutter: Float,
    /** Left and right. */
    val margin: Float,
    /** Line 1's top. */
    val top: Float,
    /** How many lines a page holds: 0 for a scroll, which never ends. */
    val lines: Int,
    /** The line the running head stands on. */
    val headLine: Float,
    /** The line the folio stands on, when it is not in the head. */
    val folioLine: Float? = null,
    /** A field's lines; one line stands between two fields. */
    val fieldLines: Int,
    val type: Scale,
) {
    /** One size, its leading, the weight it is always set in and the leading a wrapped line takes. */
    data class Type(val size: Float, val lead: Float, val weight: Weight, val wrapLead: Float = lead)

    /** Three sizes (§3): a label, the words read, and a page's subject, figure or number. */
    data class Scale(val label: Type, val body: Type, val big: Type) {
        val all: List<Pair<String, Type>> get() = listOf("label" to label, "body" to body, "big" to big)
    }

    /** A line of the grid: every space is a whole number of them. */
    val line: Float get() = type.body.lead

    /** The width between the margins. */
    val content: Float get() = width - 2 * margin

    /** The width of [n] columns and the gutters between them. */
    fun span(n: Int): Float = n * column + (n - 1) * gutter

    /** Column [n]'s left edge (1-based) on the page. */
    fun x(n: Int): Float = margin + col(n)

    /** Column [n]'s left edge (1-based) in a block's own drawing, whose origin is column 1. */
    fun col(n: Int): Float = (n - 1) * (column + gutter)

    /** Line [n]'s top (1-based) on a page. */
    fun lineY(n: Int): Float = top + (n - 1) * line

    /** The field line [n] stands in, from 1, and the line each field starts on: 1, 1 + (field + 1), … */
    fun nextField(n: Int): Int {
        val step = fieldLines + 1
        return if ((n - 1) % step == 0) n else ((n - 1) / step + 1) * step + 1
    }

    /** [h] points as the lines it takes, rounded up: what a block occupies. */
    fun linesOf(h: Float): Int = kotlin.math.ceil(h / line - 1e-3f).toInt().coerceAtLeast(0)

    companion object {
        const val LINE = 24f

        private val THREE = Scale(
            label = Type(12f, 24f, Weight.MEDIUM, wrapLead = 16f),
            body = Type(16f, 24f, Weight.REGULAR),
            big = Type(24f, 32f, Weight.REGULAR),
        )

        /** The phone: the PDF's page and the scroll (§2): 6 columns of 52, margins 24, 29 lines from 72 to 768. */
        val PHONE = BookGrid(
            "phone", 400f, 866f, columns = 6, column = 52f, gutter = 8f, margin = 24f, top = 72f, lines = 29,
            headLine = 24f, fieldLines = 4, type = THREE,
        )

        /** The slides (§2): 1280 × 720, 10 columns of 104, margins 48, 23 lines from 96 to 648, the folio at 672. */
        val SLIDES = BookGrid(
            "slides", 1280f, 720f, columns = 10, column = 104f, gutter = 16f, margin = 48f, top = 96f, lines = 23,
            headLine = 48f, folioLine = 672f, fieldLines = 7, type = THREE,
        )

        /**
         * The scroll at a desk (§2, kai, 4 Dec: "the layout should accommodate both"): the slides' six word columns, 6 of 104
         * with gutters 16 — 704 between margins of 48 — and the same three sizes. Its field is the two-column square's: 224
         * and its gutter are 240, ten lines, so nine lines with one between. Squares, cards, boards and the engine are twice
         * the phone's; words run from column 2 to 6 (584). A scroll, so [lines] only bounds what one piece may hold.
         */
        val DESK = BookGrid(
            "desk", 800f, 866f, columns = 6, column = 104f, gutter = 16f, margin = 48f, top = 72f, lines = 29,
            headLine = 24f, fieldLines = 9, type = THREE,
        )

        /**
         * The wide desk's scroll (kai's board B, 2026-12-08; FORMAT.md §2): the slides' ten columns of 104 with the desk's
         * lines — the words still in columns 2 to 6 (584), the margin in 7 to 10 (464), and a block too wide for the words'
         * columns (a table, the deck, card entries two across, the engine) across all ten. Its normal pieces are the desk's.
         */
        val WIDE = BookGrid(
            "wide", 1280f, 866f, columns = 10, column = 104f, gutter = 16f, margin = 48f, top = 72f, lines = 29,
            headLine = 24f, fieldLines = 9, type = THREE,
        )

        /** The wide desk's margin (columns 7–10 of [WIDE], 464): what stands there is laid out on its own four columns. */
        val MARGIN = BookGrid(
            "margin", 560f, 866f, columns = 4, column = 104f, gutter = 16f, margin = 48f, top = 72f, lines = 29,
            headLine = 24f, fieldLines = 9, type = THREE,
        )

        /** The wide desk's first margin column: where [MARGIN]'s column 1 stands on [WIDE]. */
        const val MARGIN_FROM = 7

        val ALL = listOf(PHONE, SLIDES)

        /** A card's height for its width: the printed card's 813 : 1185, the thumbnail's 1 : 1.4583 (§6). */
        fun cardHeight(w: Float): Float = w * Pen.CARD

        /** How much tighter a big line is set (§3: −0.01 em). */
        const val BIG_TRACKING = -0.01f
    }
}
