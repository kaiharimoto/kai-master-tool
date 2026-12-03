package com.kaiharimoto.mastertool.core.ai.report.book

import kotlin.math.ceil

/**
 * The reader's guide's one Swiss grid (2026-12, kai's "Column", `docs/guide/FORMAT.md` §2): one structure in three
 * shapes. A board row is five zones, and with a column for the step it is six — so six columns on the phone, twelve at
 * the desk and on a slide. Every leading is a whole number of [unit]s, so a page's lines sit on one baseline grid; on the
 * phone and the desk three caption lines are two body lines.
 *
 * [width] and [height] are the page's; a scroll's height is the window's and given as 0. All in points, which on the
 * phone's PDF are the phone's pixels (1 pt = 1 px): what kai reads on a phone and what he shares are the same page.
 */
data class BookGrid(
    val name: String,
    val width: Float,
    val height: Float,
    val columns: Int,
    val gutter: Float,
    /** Left and right. */
    val margin: Float,
    val marginTop: Float,
    val marginBottom: Float,
    val unit: Float,
    val type: Scale,
) {
    /** One size of type and the leading it is set on. */
    data class Type(val size: Float, val lead: Float)

    /** The six sizes, each with its leading; weights are 400, 500 and 700 and never 600. */
    data class Scale(
        val body: Type,
        val caption: Type,
        val micro: Type,
        /** The lead and a section's head. */
        val head: Type,
        val chapter: Type,
        val display: Type,
    ) {
        val all: List<Pair<String, Type>> get() = listOf("body" to body, "caption" to caption, "micro" to micro, "head" to head, "chapter" to chapter, "display" to display)
    }

    /** The width words and pictures are set in: the page less its two margins. */
    val content: Float get() = width - 2 * margin

    /** One column's width. */
    val column: Float get() = (content - (columns - 1) * gutter) / columns

    /** The width of [n] columns and the gutters between them. */
    fun span(n: Int): Float = n.coerceIn(1, columns).let { it * column + (it - 1) * gutter }

    /** Where column [n] (1-based) begins. */
    fun x(n: Int): Float = margin + (n.coerceIn(1, columns) - 1) * (column + gutter)

    /** [y] moved down to the next line of the baseline grid. */
    fun snap(y: Float): Float = ceil(y / unit - 1e-3f) * unit + 0f // + 0f: never −0

    /** [h] rounded up to whole units: what a picture of that height takes on the page. */
    fun units(h: Float): Float = snap(h)

    /** Where words set at [type] in a line box from [top] have their baseline: the capitals centred on the leading. */
    fun baseline(top: Float, type: Type): Float = top + type.lead / 2 + type.size * HALF_CAP

    companion object {
        /** Half Inter's capital height as a share of the size: a baseline this far below a line's middle centres its capitals. */
        const val HALF_CAP = 0.364f

        private val SCREEN = Scale(
            body = Type(16f, 24f),
            caption = Type(13f, 16f),
            micro = Type(11f, 16f),
            head = Type(20f, 24f),
            chapter = Type(32f, 40f),
            display = Type(56f, 56f),
        )

        /** The phone's scroll and the phone's PDF: today's 400 × 866 pt page, six columns. */
        val PHONE = BookGrid("phone", 400f, 866f, columns = 6, gutter = 8f, margin = 16f, marginTop = 48f, marginBottom = 48f, unit = 8f, type = SCREEN)

        /** The desk's scroll: twelve columns, the rail in the first three; [width] is the window's, this its reading width. */
        val DESK = BookGrid("desk", 1200f, 0f, columns = 12, gutter = 16f, margin = 32f, marginTop = 32f, marginBottom = 32f, unit = 8f, type = SCREEN)

        /** The slides: 1280 × 720 pt, 16 : 9, the desk's twelve columns on a landscape page. */
        val SLIDES = BookGrid(
            "slides", 1280f, 720f, columns = 12, gutter = 16f, margin = 48f, marginTop = 40f, marginBottom = 40f, unit = 8f,
            type = Scale(
                body = Type(24f, 32f),
                caption = Type(16f, 24f),
                micro = Type(13f, 16f),
                head = Type(32f, 40f),
                chapter = Type(48f, 56f),
                display = Type(72f, 72f),
            ),
        )

        val ALL = listOf(PHONE, DESK, SLIDES)

        /** A card's height for its width: the card keeps its shape (1 : 1.4583). */
        fun cardHeight(w: Float): Float = w * Pen.CARD
    }
}
