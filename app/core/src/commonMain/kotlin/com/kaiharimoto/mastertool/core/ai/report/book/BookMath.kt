package com.kaiharimoto.mastertool.core.ai.report.book

/**
 * The book's formulas (2026-12, docs/guide/TEXTBOOK.md §3.2): a small language, typeset on the guide's grid. Enough for
 * drawing without replacement — fractions, binomials, sums, subscripts — and no general TeX.
 *
 * The language: words and numbers as written; `frac(a, b)`; `binom(n, k)`; `sum(j = 1, 3, body)` (lower, upper, body);
 * `sub(x, i)`. Arguments are separated by a comma and a space — a comma between digits with three after it is a thousands
 * mark, so `frac(98,280, 658,008)` is two numbers. ` - ` is −, `*` is ×, `>=` ≥, `<=` ≤, `~=` ≈, `!=` ≠. Letters are upright:
 * the family has no italic, and frame A sets none.
 *
 * Set on an 8-point sub-grid of the lines, so every capital still hangs from the grid (FORMAT.md §2): a term at 16/24 its
 * capital 8 above the formula's axis; a fraction's parts a line above and below its bar; a binomial its two numbers 24
 * apart between tall brackets; a sum's sign at 24 with its limits at 12 Medium. What is not type — the bar and the
 * brackets — is drawn inside `Ink.group("math")`, and so are the formula's words (a formula is set by its own rules).
 */
object BookMath {
    sealed interface Node
    data class Words(val text: String) : Node
    data class Row(val items: List<Node>) : Node
    data class Frac(val num: Node, val den: Node) : Node
    data class Binom(val n: Node, val k: Node) : Node
    data class Sum(val lower: Node, val upper: Node, val body: Node) : Node
    data class Sub(val base: Node, val index: Node) : Node

    /** Why an expression did not read, and where (from 1). */
    class Fault(message: String, val at: Int) : IllegalArgumentException(message)

    private val FUNCTIONS = mapOf("frac" to 2, "binom" to 2, "sum" to 3, "sub" to 2)

    /** [text] as a tree, or a [Fault]. */
    fun parse(text: String): Node {
        val p = Parser(text)
        val n = p.row(top = true)
        if (p.i < text.length) throw Fault("A \")\" or \",\" with nothing open at column ${p.i + 1}.", p.i + 1)
        return n
    }

    /** Whether [text] reads, and if not, why: what the writer is told. */
    fun check(text: String): String? = try {
        parse(text); null
    } catch (f: Fault) {
        f.message
    }

    /** The deepest nesting read. Past it a formula is refused, where the parser would run out of its stack and close the app. */
    private const val DEPTH = 300

    private class Parser(val s: String) {
        var i = 0
        private var depth = 0

        /** A run of items until a top-level ", " or ")" closes it ([top]: until the end). */
        fun row(top: Boolean): Node {
            if (++depth > DEPTH) throw Fault("The formula nests past $DEPTH at column ${i + 1}.", i + 1)
            val items = mutableListOf<Node>()
            val words = StringBuilder()
            fun flush() {
                if (words.isNotEmpty()) items += Words(symbols(words.toString()))
                words.clear()
            }
            while (i < s.length) {
                val c = s[i]
                if (!top && c == ')') break
                if (!top && c == ',' && !thousands(i)) break
                val fn = FUNCTIONS.keys.firstOrNull { s.startsWith("$it(", i) && (i == 0 || !s[i - 1].isLetter()) }
                if (fn != null) {
                    flush()
                    val at = i
                    i += fn.length + 1
                    val args = mutableListOf<Node>()
                    while (true) {
                        args += row(top = false)
                        if (i >= s.length) throw Fault("$fn( at column ${at + 1} is never closed.", at + 1)
                        if (s[i] == ')') { i++; break }
                        i++ // the ", "
                        while (i < s.length && s[i] == ' ') i++
                    }
                    val want = FUNCTIONS.getValue(fn)
                    if (args.size != want) throw Fault("$fn( at column ${at + 1} takes $want parts, separated by \", \"; it has ${args.size}.", at + 1)
                    items += when (fn) {
                        "frac" -> Frac(args[0], args[1])
                        "binom" -> Binom(args[0], args[1])
                        "sum" -> Sum(args[0], args[1], args[2])
                        else -> Sub(args[0], args[1])
                    }
                    continue
                }
                if (c == '(') {
                    // A bracket of words: kept as words, its inside read as a row so functions inside it work.
                    flush()
                    val at = i
                    i++
                    val inner = row(top = false)
                    if (i >= s.length || s[i] != ')') throw Fault("\"(\" at column ${at + 1} is never closed.", at + 1)
                    i++
                    items += Words("(")
                    items += inner
                    items += Words(")")
                    continue
                }
                words.append(c)
                i++
            }
            flush()
            depth--
            return if (items.size == 1) items[0] else Row(items)
        }

        /** Whether the comma at [at] is a thousands mark: a digit before it, exactly three digits after it. */
        fun thousands(at: Int): Boolean {
            if (at == 0 || !s[at - 1].isDigit()) return false
            val next = s.substring(at + 1, minOf(s.length, at + 4))
            if (next.length != 3 || !next.all { it.isDigit() }) return false
            return at + 4 >= s.length || !s[at + 4].isDigit()
        }
    }

    /** [text] as words on one line, for where it cannot be set: "C(28, 5)/C(40, 5)". */
    fun plain(text: String): String = runCatching { flat(parse(text)) }.getOrElse { symbols(text) }

    /** The writer's ASCII as the book's signs. */
    fun symbols(t: String): String = t
        .replace(">=", "≥").replace("<=", "≤").replace("~=", "≈").replace("!=", "≠")
        .replace(" - ", " − ").replace("*", "×")
        .let { if (it.startsWith("- ")) "− " + it.drop(2) else it }

    // ---- setting it --------------------------------------------------------------------------------------------------

    /** A laid-out piece of a formula: its width and how far it stands above and below the axis (multiples of 8). */
    class Box(val w: Float, val up: Float, val down: Float, val draw: (Pen, Float, Float) -> Unit)

    private const val PAD = 3f
    private const val BRACKET = 7f

    /** [n] laid out with [pen]'s faces at the book's sizes: draw it with its left edge at x and its axis at y. */
    fun box(pen: Pen, n: Node): Box = when (n) {
        is Words -> words(pen, n.text, pen.grid.type.body)
        is Row -> {
            val parts = n.items.map { box(pen, it) }
            Box(parts.sumOf { it.w.toDouble() }.toFloat(), parts.maxOfOrNull { it.up } ?: 8f, parts.maxOfOrNull { it.down } ?: 8f) { p, x, y ->
                var at = x
                parts.forEach { b -> b.draw(p, at, y); at += b.w }
            }
        }
        is Frac -> {
            val num = box(pen, n.num)
            val den = box(pen, n.den)
            val numAxis = up8(num.down + 8f)
            // The denominator's capital at least 8 under the bar; a bracket may come to 7 under it.
            val denAxis = up8(den.up + 6f)
            val w = maxOf(num.w, den.w) + 2 * PAD
            Box(w, numAxis + num.up, denAxis + den.down) { p, x, y ->
                num.draw(p, x + (w - num.w) / 2, y - numAxis)
                den.draw(p, x + (w - den.w) / 2, y + denAxis)
                p.ink.line(x + 1f, y, x + w - 1f, y, Pen.INK, 1f)
            }
        }
        is Binom -> {
            val top = box(pen, n.n)
            val bot = box(pen, n.k)
            // The two numbers 24 apart, as two lines of words: the upper's capital 16 above the axis, the lower's 8 under it.
            val topAxis = up8(maxOf(8f, top.down + 0f))
            val botAxis = up8(maxOf(16f, bot.up + 8f))
            val inner = maxOf(top.w, bot.w)
            val w = inner + 2 * BRACKET + 2
            // The brackets reach a little past the numbers' capitals and descenders, and the box holds them.
            val up = topAxis + top.up + 2f
            val down = botAxis + bot.down
            Box(w, up, down) { p, x, y ->
                top.draw(p, x + BRACKET + 1 + (inner - top.w) / 2, y - topAxis)
                bot.draw(p, x + BRACKET + 1 + (inner - bot.w) / 2, y + botAxis)
                bracket(p.ink, x + BRACKET - 1.5f, y - up + 1f, y + down - 1f, left = true)
                bracket(p.ink, x + w - BRACKET + 1.5f, y - up + 1f, y + down - 1f, left = false)
            }
        }
        is Sum -> {
            val big = pen.grid.type.big
            val sign = words(pen, "Σ", big)
            val lo = words(pen, flat(n.lower), pen.grid.type.label)
            val hi = words(pen, flat(n.upper), pen.grid.type.label)
            val body = box(pen, n.body)
            val col = maxOf(sign.w, lo.w, hi.w)
            val gap = 4f
            Box(col + gap + body.w, maxOf(24f, body.up), maxOf(32f, body.down)) { p, x, y ->
                hi.draw(p, x + (col - hi.w) / 2, y - 16f)
                sign.draw(p, x + (col - sign.w) / 2, y)
                lo.draw(p, x + (col - lo.w) / 2, y + 24f)
                body.draw(p, x + col + gap, y)
            }
        }
        is Sub -> {
            val base = box(pen, n.base)
            val idx = words(pen, flat(n.index), pen.grid.type.label)
            Box(base.w + idx.w + 1f, base.up, maxOf(base.down, 16f)) { p, x, y ->
                base.draw(p, x, y)
                idx.draw(p, x + base.w + 1f, y + 8f)
            }
        }
    }

    /**
     * Words of [type] whose capital stands 8 above the axis (16 above for 24/32, so the big sign is centred on it). Its box
     * is 8 above and 8 below: the axis a little above the baseline, where a fraction's bar and the minus sign are.
     */
    private fun words(pen: Pen, text: String, type: BookGrid.Type): Box {
        val face = pen.face(type)
        val track = pen.tracking(type)
        val w = face.width(text, type.size, track)
        val capAbove = 8f
        return Box(w, capAbove, 8f) { p, x, y ->
            p.ink.text(face, type.size, x, y - capAbove + face.capHeight(type.size), text, Pen.INK, track)
        }
    }

    /** The words of a node with no structure, for a sum's limits and a subscript. */
    private fun flat(n: Node): String = when (n) {
        is Words -> n.text
        is Row -> n.items.joinToString("") { flat(it) }
        is Frac -> "${flat(n.num)}/${flat(n.den)}"
        is Binom -> "C(${flat(n.n)}, ${flat(n.k)})"
        is Sum -> "Σ ${flat(n.body)}"
        is Sub -> "${flat(n.base)}${flat(n.index)}"
    }

    private fun up8(v: Float): Float = kotlin.math.ceil(v / 8f - 1e-3f) * 8f

    /** A tall round bracket from [top] to [bottom], its belly toward the outside ([left] opens right). */
    private fun bracket(ink: Ink, x: Float, top: Float, bottom: Float, left: Boolean) {
        val bow = if (left) -4.5f else 4.5f
        val h = bottom - top
        ink.stroke(ink.shape { moveTo(x, top); curveTo(x + bow, top + h * 0.25f, x + bow, bottom - h * 0.25f, x, bottom) }, Pen.INK, 1.1f, round = true)
    }

    /**
     * A formula as rows: the whole, or — when wider than [room] — broken at its top-level signs: a row from the start to its
     * first "=", then as much as fits, each next row starting with its sign ("= …", "+ …", "− …") aligned under the first
     * "=". Null when one piece between two signs is still wider than [room]: the writer is told to split it.
     */
    fun rows(pen: Pen, text: String, room: Float): List<Pair<Box, Float>>? {
        val n = parse(text)
        val whole = box(pen, n)
        if (whole.w <= room) return listOf(whole to 0f)
        val items = (n as? Row)?.items ?: return null
        // The pieces between top-level signs, each starting with its sign; the first piece is what stands before the first "=".
        val pieces = mutableListOf<MutableList<Node>>(mutableListOf())
        items.forEach { item ->
            if (item !is Words) { pieces.last() += item; return@forEach }
            var rest = item.text
            while (true) {
                val at = SIGNS.map { it to rest.indexOf(it) }.filter { it.second >= 0 }.minByOrNull { it.second } ?: break
                val (sign, k) = at
                val before = rest.substring(0, k)
                if (before.isNotEmpty()) pieces.last() += Words("$before ")
                pieces += mutableListOf<Node>(Words(sign.trim() + " "))
                rest = rest.substring(k + sign.length)
            }
            if (rest.isNotEmpty()) pieces.last() += Words(rest)
        }
        if (pieces.size < 2) return null
        val firstEq = pieces.indexOfFirst { p -> (p.firstOrNull() as? Words)?.text?.startsWith("=") == true }.takeIf { it > 0 } ?: 1
        val lead = Row(pieces.take(firstEq).flatten())
        val eqX = box(pen, lead).w
        val out = mutableListOf<Pair<Box, Float>>()
        var row = pieces.take(firstEq).flatten().toMutableList()
        var x = 0f
        pieces.drop(firstEq).forEach { p ->
            val trial = box(pen, Row(row + p))
            if (row.isNotEmpty() && x + trial.w > room) {
                out += box(pen, Row(row)) to x
                row = p.toMutableList()
                x = eqX
            } else row = (row + p).toMutableList()
        }
        if (row.isNotEmpty()) out += box(pen, Row(row)) to x
        return if (out.all { (b, at) -> at + b.w <= room + 0.01f }) out else null
    }

    /** Where a formula too wide may break: before each of these at its top level. */
    private val SIGNS = listOf(" = ", " + ", " \u2212 ", " ≈ ")

    /**
     * [text] set from [x] at the grid line [lineTop] in [room], inside `group("math")`: its rows one under another, each
     * whole 8s apart. The height it took, whole lines. Null when it does not fit [room].
     */
    fun set(pen: Pen, text: String, x: Float, lineTop: Float, room: Float): Float? {
        val rows = rows(pen, text, room) ?: return null
        var y = lineTop
        pen.ink.group("math") {
            rows.forEachIndexed { i, (b, dx) ->
                if (i > 0) y += 8f
                val axis = y + up8(b.up)
                b.draw(pen, x + dx, axis)
                y = axis + b.down
            }
        }
        // Words hang from the next line by their capital: 8 under the last descender, as between two lines of words.
        return pen.grid.linesOf(y - lineTop + 8f) * pen.grid.line
    }

    /** Whether [text] fits a phone's words (column 2 on): what the writer is held to. */
    fun fitsPhone(pen: Pen, text: String): Boolean = rows(pen, text, BookGrid.PHONE.span(5)) != null
}
