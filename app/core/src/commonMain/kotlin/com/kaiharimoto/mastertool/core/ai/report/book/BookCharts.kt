package com.kaiharimoto.mastertool.core.ai.report.book

import kotlin.math.floor
import kotlin.math.round

/**
 * The book's charts (2026-12, docs/guide/TEXTBOOK.md §3.1), in ink on frame A's grid. Nothing is drawn to organise them:
 * no axis line, no tick, no gridline, no legend box, no fill behind anything. The data are the marks — a bar, a dot, the
 * line joining a series' dots, a range's whisker — inside `Ink.group("figure")`, and every value is written in words where
 * it is read. The grid is the axis: a bar's height is measured from the line the chart stands on, the whole field's height
 * standing for one whole (100 %), so two charts of chances are compared honestly.
 */
object BookCharts {
    enum class Shape { COLUMNS, ROWS, LINE }

    /** A series: its name, a value a category (0 to 1 of the whole; null where it has none), drawn [outlined] or solid. */
    class Series(val name: String, val values: List<Double?>, val outlined: Boolean, val low: List<Double?> = emptyList(), val high: List<Double?> = emptyList())

    /** What a chart draws: its categories along the grid, its series, the category [marked] with [markWord], its proof's word. */
    class Model(
        val shape: Shape,
        val title: String,
        val categories: List<String>,
        val series: List<Series>,
        val proof: String,
        val marked: Int? = null,
        val markWord: String = "",
        /** For a line: each category's place along the x axis. */
        val xs: List<Double> = emptyList(),
        val xName: String = "",
    )

    /**
     * [b] as a model: a computed kind from the deck's [deck] cards and the [count] of the role or cards it names ([name]:
     * "of the starters", "Mulcharmy Fuwalos"; [most] the copies it may run — three of one card); a written
     * kind from its values. Null when there is nothing to draw (no deck, no values).
     */
    fun model(b: Block.Chart, deck: Int, count: Int, name: String, most: Int = deck): Model? {
        val lower = name.ifBlank { "the cards" }
        return when (b.kind) {
            "copies" -> {
                if (deck <= 0 || count <= 0) return null
                // Never more copies than a deck may run ([most]: three of one card), never more columns than the grid has.
                val top = minOf(deck, most)
                val from = (b.from ?: maxOf(1, count - 2)).coerceIn(0, top)
                val to = (b.to ?: (from + 5)).coerceIn(from, minOf(top, from + 5))
                val range = (from..to).toList()
                Model(
                    Shape.COLUMNS,
                    b.title.ifBlank { "At least one $lower, by copies run (%)" },
                    range.map { it.toString() },
                    listOf(
                        Series("Five cards, going first", range.map { GuideFacts.atLeast(1, it, deck, 5).p }, outlined = false),
                        Series("Six cards, going second", range.map { GuideFacts.atLeast(1, it, deck, 6).p }, outlined = true),
                    ),
                    "Computed", marked = range.indexOf(count).takeIf { it >= 0 }, markWord = "Now", xName = "Copies",
                )
            }
            "distribution" -> {
                if (deck <= 0 || count <= 0) return null
                val top = minOf(count, 6, 5)
                val ks = (0..top).toList()
                Model(
                    Shape.COLUMNS,
                    b.title.ifBlank { "How many $lower a hand holds (%)" },
                    ks.map { it.toString() },
                    listOf(
                        Series("Five cards", ks.map { GuideFacts.exactly(it, count, deck, 5).p }, outlined = false),
                        Series("Six cards", ks.map { GuideFacts.exactly(it, count, deck, 6).p }, outlined = true),
                    ),
                    "Computed", xName = "In the hand",
                )
            }
            "hand" -> {
                if (deck <= 0 || count <= 0) return null
                val from = (b.from ?: 5).coerceIn(1, deck)
                val to = (b.to ?: (from + 5)).coerceIn(from, minOf(deck, from + 5))
                val range = (from..to).toList()
                Model(
                    Shape.COLUMNS,
                    b.title.ifBlank { "At least one $lower, by cards seen (%)" },
                    range.map { it.toString() },
                    listOf(Series("At least one", range.map { GuideFacts.atLeast(1, count, deck, it).p }, outlined = false)),
                    "Computed", xName = "Cards seen",
                )
            }
            "bars" -> {
                if (b.bars.isEmpty()) return null
                val share = share(b.unit)
                Model(
                    Shape.ROWS, b.title, b.bars.map { it.label },
                    listOf(Series("", b.bars.map { share(it.value) }, outlined = false, b.bars.map { it.low?.let(share) }, b.bars.map { it.high?.let(share) })),
                    b.source,
                )
            }
            "line" -> {
                val series = b.series.filter { it.points.isNotEmpty() }.take(MAX_SERIES)
                if (series.isEmpty()) return null
                val share = share(b.unit)
                val xs = series.flatMap { s -> s.points.mapNotNull { it.getOrNull(0) } }.distinct().sorted()
                Model(
                    Shape.LINE, b.title, xs.map { label(it) },
                    series.mapIndexed { i, s ->
                        val at = s.points.mapNotNull { p -> p.getOrNull(0)?.let { x -> p.getOrNull(1)?.let { y -> x to y } } }.toMap()
                        Series(s.name, xs.map { x -> at[x]?.let(share) }, outlined = i % 2 == 1)
                    },
                    b.source, xs = xs, xName = b.x,
                )
            }
            else -> null
        }
    }

    const val MAX_BARS = 12
    const val MAX_SERIES = 4
    const val MAX_POINTS = 12

    /** A value as a share of one: a percentage's 62 is 0.62; a share stays. */
    private fun share(unit: String): (Double) -> Double = if (unit.trim() == "%") { v -> v / 100.0 } else { v -> v }

    /** A share written as the whole percentage it is, without its sign: "62". */
    fun whole(p: Double): String = round(p * 100).toInt().toString()

    private fun label(x: Double): String = if (x == floor(x)) x.toLong().toString() else x.toString()

    // ---- drawing ------------------------------------------------------------------------------------------------------

    private const val L = BookGrid.LINE

    /** [m] drawn by [pen] from the grid line [top] across the flow's [width]. The height it took, whole lines. */
    fun draw(pen: Pen, m: Model, top: Float, width: Float): Float {
        val g = pen.grid
        var y = top
        if (m.title.isNotBlank()) y += pen.label(m.title, g.col(2), y, width - g.col(2))
        y = when (m.shape) {
            Shape.COLUMNS -> columns(pen, m, y)
            Shape.ROWS -> rows(pen, m, y, width)
            Shape.LINE -> line(pen, m, y, width)
        }
        if (m.proof.isNotBlank()) {
            pen.right(m.proof, width, y, g.type.label)
            y += L
        }
        return y - top
    }

    /** The cap top for words of [type] standing just above [above] on the 8-point grid. */
    private fun capAbove(pen: Pen, type: BookGrid.Type, above: Float, gap: Float = 3f): Float =
        floor((above - gap - pen.face(type).capHeight(type.size)) / 8f) * 8f

    private fun text(pen: Pen, words: String, x: Float, capTop: Float, type: BookGrid.Type) {
        val face = pen.face(type)
        pen.ink.text(face, type.size, x, capTop + face.capHeight(type.size), words, Pen.INK, pen.tracking(type))
    }

    /**
     * Columns: a category a grid column (from column 2, or column 1 with six), each series a bar from the column's left edge,
     * the value over it; the category under it, the marked one's word under that; the series named under the chart.
     */
    private fun columns(pen: Pen, m: Model, from: Float): Float {
        val g = pen.grid
        val label = g.type.label
        val n = m.categories.size.coerceAtMost(g.columns)
        val start = if (n >= g.columns) 1 else 2
        val plot = from + L
        val h = g.fieldLines * L
        val base = plot + h
        val k = m.series.size
        val bw = if (k <= 1) g.column / 2 else (g.column - 4f * (k - 1)) / k
        pen.ink.group("figure") {
            (0 until n).forEach { i ->
                val cx = g.col(start + i)
                m.series.forEachIndexed { s, series ->
                    val v = series.values.getOrNull(i) ?: return@forEachIndexed
                    val bx = cx + s * (bw + 4f)
                    val bh = (v.coerceIn(0.0, 1.0) * h).toFloat()
                    if (bh >= 0.5f) {
                        if (series.outlined) pen.ink.strokeRect(bx + 0.75f, base - bh + 0.75f, bw - 1.5f, bh - 1.5f, Pen.INK, 1.5f)
                        else pen.ink.fillRect(bx, base - bh, bw, bh, Pen.INK)
                    }
                    text(pen, whole(v), bx, capAbove(pen, label, base - bh), label)
                }
                text(pen, m.categories[i], cx, base + 8f, label)
                if (m.marked == i && m.markWord.isNotBlank()) text(pen, m.markWord, cx, base + 24f, label)
            }
        }
        var y = base + L + if (m.marked != null) L else 0f
        if (m.xName.isNotBlank()) {
            // What the categories are, under them: words at column 2 (or 1, with the chart).
            pen.ink.group("figure") { text(pen, m.xName, g.col(start), y + 8f, label) }
            y += L
        }
        return legend(pen, m, y)
    }

    /** The series named under a chart with more than one, each beside a small mark drawn as its bars are. */
    private fun legend(pen: Pen, m: Model, from: Float): Float {
        if (m.series.size < 2) return from
        val g = pen.grid
        val label = g.type.label
        val face = pen.face(label)
        pen.ink.group("figure") {
            m.series.forEachIndexed { i, s ->
                val x = g.col(2)
                val cap = face.capHeight(label.size)
                // A label's lines 16 apart (§3), the first hanging 8 under the line.
                val top = from + 8f + 16f * i
                if (s.outlined) pen.ink.strokeRect(x + 0.75f, top + 0.75f, cap - 1.5f, cap - 1.5f, Pen.INK, 1.5f) else pen.ink.fillRect(x, top, cap, cap, Pen.INK)
                text(pen, s.name, x + cap + 6f, top, label)
            }
        }
        val used = 8f + 16f * (m.series.size - 1) + 12f
        return from + kotlin.math.ceil(used / L) * L
    }

    /**
     * Rows: a bar a row — its label in words at column 2, the bar across columns 4–5 from its left edge, the value right in
     * column 6, a range written under its value and drawn as a whisker through the bar's end.
     */
    private fun rows(pen: Pen, m: Model, from: Float, width: Float): Float {
        val g = pen.grid
        val body = g.type.body
        val label = g.type.label
        val s = m.series.first()
        val barX = g.col(4)
        val barW = g.span(2)
        var y = from
        m.categories.take(MAX_BARS).forEachIndexed { i, name ->
            val v = s.values.getOrNull(i)
            val words = pen.set(name, g.col(2), y, g.span(2), body)
            var h = maxOf(words, L)
            if (v != null) {
                val mid = y + 12f
                val lo = s.low.getOrNull(i)
                val hi = s.high.getOrNull(i)
                pen.ink.group("figure") {
                    val bw = (v.coerceIn(0.0, 1.0) * barW).toFloat()
                    if (bw >= 0.5f) pen.ink.fillRect(barX, mid - 5f, bw, 10f, Pen.INK)
                    if (lo != null && hi != null) {
                        val x1 = barX + (lo.coerceIn(0.0, 1.0) * barW).toFloat()
                        val x2 = barX + (hi.coerceIn(0.0, 1.0) * barW).toFloat()
                        pen.ink.line(x1, mid, x2, mid, Pen.INK, 1f)
                        pen.ink.line(x1, mid - 5f, x1, mid + 5f, Pen.INK, 1f)
                        pen.ink.line(x2, mid - 5f, x2, mid + 5f, Pen.INK, 1f)
                    }
                }
                pen.right("${whole(v)}%", width, y, body)
                if (lo != null && hi != null) {
                    pen.right("${whole(lo)}–${whole(hi)}%", width, y + L, label)
                    h = maxOf(h, 2 * L)
                }
            }
            y += h
        }
        return y
    }

    /**
     * A line: each series' dots at its values, joined by a line (the second and fourth hollow and dashed), across columns 2–6;
     * each x under its place; each series named under the chart with its first and last value — words, not a legend box.
     */
    private fun line(pen: Pen, m: Model, from: Float, width: Float): Float {
        val g = pen.grid
        val label = g.type.label
        val left = g.col(2) + 4f
        val right = width - 4f
        val plot = from + L
        val h = g.fieldLines * L
        val base = plot + h
        val xs = m.xs.take(MAX_POINTS)
        val lo = xs.minOrNull() ?: 0.0
        val hi = xs.maxOrNull() ?: 1.0
        fun px(x: Double) = if (hi == lo) (left + right) / 2 else left + ((x - lo) / (hi - lo) * (right - left)).toFloat()
        fun py(v: Double) = base - (v.coerceIn(0.0, 1.0) * h).toFloat()
        pen.ink.group("figure") {
            m.series.forEachIndexed { si, s ->
                val pts = xs.indices.mapNotNull { i -> s.values.getOrNull(i)?.let { px(xs[i]) to py(it) } }
                if (pts.size > 1) pen.ink.stroke(pen.ink.shape { pts.forEachIndexed { k, (x, yy) -> if (k == 0) moveTo(x, yy) else lineTo(x, yy) } }, Pen.INK, 1.5f, if (s.outlined) 4f else null)
                pts.forEach { (x, yy) ->
                    val dot = pen.ink.shape { circle(x, yy, 3f) }
                    if (s.outlined) {
                        pen.ink.fill(dot, Pen.PAPER)
                        pen.ink.stroke(dot, Pen.INK, 1.2f)
                    } else pen.ink.fill(dot, Pen.INK)
                }
            }
            // Each x under its place, left-aligned there; one that would run into the last is left out.
            var free = -1f
            xs.forEachIndexed { i, x ->
                val at = px(x) - 3f
                val w = pen.face(label).width(m.categories[i], label.size)
                if (at >= free && at + w <= width) {
                    text(pen, m.categories[i], at, base + 8f, label)
                    free = at + w + 8f
                }
            }
        }
        var y = base + L
        if (m.xName.isNotBlank()) {
            pen.ink.group("figure") { text(pen, m.xName, g.col(2), y + 8f, label) }
            y += L
        }
        // The series in words: its name, its first and last value.
        m.series.forEach { s ->
            val firstAt = s.values.indexOfFirst { it != null }
            val lastAt = s.values.indexOfLast { it != null }
            if (firstAt < 0) return@forEach
            val name = s.name.ifBlank { "The values" }
            val words = "$name: ${whole(s.values[firstAt]!!)}% at ${m.categories[firstAt]}" + if (lastAt != firstAt) ", ${whole(s.values[lastAt]!!)}% at ${m.categories[lastAt]}." else "."
            y += pen.set(words, g.col(2), y, width - g.col(2), g.type.body)
        }
        return y
    }
}
