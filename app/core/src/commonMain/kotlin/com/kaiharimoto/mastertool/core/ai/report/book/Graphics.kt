package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK06
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK12
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK25
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK45
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK70
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK80
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.PAPER
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two
import kotlin.math.atan2
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.sin

/**
 * The reader's guide's pictures of its ideas (1.0.67), each drawn from data with a [Pen] at a place
 * and a width, each returning the height it took. Lines, rectangles, curves and type; card art the
 * only colour. What each shows:
 *
 * - [unitChart] — the forty cards as forty cells, one fill a role (Isotype: more is more cells);
 * - [bigNumber] — one number to remember, on a 0–100 bar with its target marked (Karsten);
 * - [engineMap] — how the cards find each other, rows down the page, hubs heavier;
 * - [flowRow] — a line step by step, its choke points a bar across it with what to do instead;
 * - [lanes] — a turn in two lanes, yours and theirs: where the deck's plays really happen;
 * - [board] — the field: zones, the cards face up, the sets face down; small multiples of it;
 * - [ledger] — a matchup's siding as signed counts, their key card, your plan;
 * - [hands] — sample opening hands, each judged;
 * - [checklistBlock] — boxes to tick before you pass (Gawande's do-confirm).
 *
 * Since 2026-12 every picture is set on the page's grid ([BookGrid]): laid out at the width it is drawn (the phone's six
 * columns, 368 points), its cards a whole number of its columns wide, its words at the grid's sizes — none under 11.
 */

/** Which kind of card a name is, when the guide draws a field: M, S or T; null when unknown. */
typealias CardKind = (String) -> Char?

// ---- the grid inside a picture ----------------------------------------------------------------

/** A picture's columns: [w] cut into [n] on the grid's gutter (2026-12, every picture laid on the page's columns). */
fun Pen.col(w: Float, n: Int = grid.columns.coerceAtMost(6)): Float = (w - (n - 1) * grid.gutter) / n

/** Where a picture's column [i] (1-based) of [n] begins. */
fun Pen.colX(w: Float, i: Int, n: Int = grid.columns.coerceAtMost(6)): Float = (i - 1) * (col(w, n) + grid.gutter)

/** The width of [k] of a picture's [n] columns and the gutters between them. */
fun Pen.cols(w: Float, k: Int, n: Int = grid.columns.coerceAtMost(6)): Float = k * col(w, n) + (k - 1) * grid.gutter

/** One line of words in the line box from [top] at [type]: its capitals centred on the leading, like every line on the page. */
fun Pen.label(text: String, x: Float, top: Float, type: BookGrid.Type, face: Face = regular, gray: Float = INK, tracking: Float = 0f) =
    ink.text(face, type.size, x, grid.baseline(top, type), text, gray, tracking)

/** Micro caps in the line box from [top], at the grid's micro size. */
fun Pen.microAt(text: String, x: Float, top: Float, gray: Float = INK45) = microLine(text, x, top, gray)

private val Pen.cap get() = grid.type.caption
private val Pen.mic get() = grid.type.micro
private val Pen.bod get() = grid.type.body

// ---- marks ----------------------------------------------------------------------------------

/** A straight arrow from (x1, y1) to (x2, y2), its head filled. */
fun Pen.arrow(x1: Float, y1: Float, x2: Float, y2: Float, gray: Float = INK, width: Float = 1f, head: Float = 6f, dash: Float? = null) {
    val a = atan2(y2 - y1, x2 - x1)
    val bx = x2 - head * cos(a)
    val by = y2 - head * sin(a)
    ink.line(x1, y1, bx, by, gray, width, dash)
    arrowHead(ink, x2, y2, a, head, gray)
}

/** A curved arrow: down from (x1, y1) and into (x2, y2) from above, its head filled. */
fun Pen.curve(x1: Float, y1: Float, x2: Float, y2: Float, gray: Float = INK, width: Float = 1f, head: Float = 6f) {
    val bend = (y2 - y1) * 0.5f
    // The curve stops at the head's base, coming straight down into it.
    val endY = y2 - head
    ink.stroke(ink.shape { moveTo(x1, y1); curveTo(x1, y1 + bend, x2, endY - bend, x2, endY) }, gray, width)
    arrowHead(ink, x2, y2, (kotlin.math.PI / 2).toFloat(), head, gray)
}

private fun arrowHead(ink: Ink, x: Float, y: Float, a: Float, head: Float, gray: Float) {
    val spread = 0.42f
    val l = x - head * cos(a - spread) to y - head * sin(a - spread)
    val r = x - head * cos(a + spread) to y - head * sin(a + spread)
    ink.fill(ink.shape { polygon(listOf(x to y, l, r)) }, gray)
}

/** A small framed label: [text] in micro caps, ink on paper or, [solid], paper on ink; one micro line high. The width it took. */
fun Pen.chip(text: String, x: Float, top: Float, solid: Boolean = false): Float {
    val w = microWidth(text, mic.size) + 12f
    if (solid) ink.fillRect(x, top, w, mic.lead, INK) else ink.strokeRect(x, top, w, mic.lead, INK, 1f)
    microLine(text, x + 6f, top, if (solid) PAPER else INK)
    return w
}

// ---- the deck at a glance -------------------------------------------------------------------

/** The forty cards as forty card-shaped cells, filled by role, with the key under them. */
fun Pen.unitChart(facts: GuideFacts, x: Float, top: Float, w: Float, key: Boolean = true): Float {
    val across = if (facts.cells.size > 20) 20 else 10
    val gap = 2f
    val cw = (w - (across - 1) * gap) / across
    val ch = cw * CARD
    facts.cells.forEachIndexed { i, role ->
        val cx = x + (i % across) * (cw + gap)
        val cy = top + (i / across) * (ch + gap)
        cell(facts.roles.getOrNull(role)?.fill ?: GuideFacts.Fill.DOT, cx, cy, cw, ch)
    }
    val rows = (facts.cells.size + across - 1) / across
    var y = grid.snap(top + rows * (ch + gap) - gap) + grid.unit
    if (key && facts.roles.isNotEmpty()) {
        // Two to a row on a phone's column, four where there is room: never a name cut to nothing.
        val per = minOf(facts.roles.size, if (w < 480f) 2 else 4)
        val kw = w / per
        facts.roles.forEachIndexed { i, r ->
            val kx = x + (i % per) * kw
            val ky = y + (i / per) * (cap.lead + grid.unit)
            cell(r.fill, kx, ky + 1f, 10f, 14f)
            label(r.count.toString(), kx + 18f, ky, cap, mono)
            val nx = kx + 18f + mono.width(r.count.toString(), cap.size) + 6f
            label(fit(r.name, regular, cap.size, kx + kw - nx - grid.gutter), nx, ky, cap, gray = INK70)
        }
        y += ((facts.roles.size + per - 1) / per) * (cap.lead + grid.unit)
    }
    return y - top
}

private fun Pen.cell(fill: GuideFacts.Fill, x: Float, y: Float, w: Float, h: Float) {
    when (fill) {
        GuideFacts.Fill.SOLID -> ink.fillRect(x, y, w, h, INK)
        GuideFacts.Fill.HATCH -> hatch(x, y, w, h, INK, 0.7f)
        GuideFacts.Fill.OUTLINE -> ink.strokeRect(x, y, w, h, INK, 1.1f)
        GuideFacts.Fill.CROSS -> {
            ink.strokeRect(x, y, w, h, INK45, 0.6f)
            ink.line(x + 2, y + 2, x + w - 2, y + h - 2, INK45, 0.6f)
            ink.line(x + w - 2, y + 2, x + 2, y + h - 2, INK45, 0.6f)
        }
        GuideFacts.Fill.DOT -> {
            ink.strokeRect(x, y, w, h, INK25, 0.5f)
            ink.fill(ink.shape { circle(x + w / 2, y + h / 2, minOf(w, h) / 6) }, INK45)
        }
    }
}

/** Diagonal hatching over a box, framed: an estimate, a set card, a role — never a colour. */
fun Pen.hatch(x: Float, y: Float, w: Float, h: Float, gray: Float = INK, width: Float = 0.7f, step: Float = 3.2f) {
    ink.clip(x, y, w, h) {
        var i = -h
        while (i < w) {
            ink.line(x + i, y + h, x + i + h, y, gray, width)
            i += step
        }
    }
    ink.strokeRect(x, y, w, h, gray, width)
}

/** One number to remember: its label, the numeral, a 0–100 bar with a tick at 50 and [target] marked. */
fun Pen.bigNumber(value: Double, label: String, x: Float, top: Float, w: Float, target: Double? = 0.75): Float {
    microLine(label, x, top, INK45)
    val text = GuideFacts.percent(value)
    val numTop = top + mic.lead
    val size = numberSize(text, w)
    ink.text(mono, size, x - size * 0.04f, numTop + size * 0.86f, text, INK, tracking = -size * 0.04f)
    val by = grid.snap(numTop + size) + grid.unit
    axis(x, by, w, value, target)
    return by + 4f + grid.unit + mic.lead - top
}

/** A number to remember at the scale's display size when it fits [w], else the chapter's: never a size fitted to the width. */
fun Pen.numberSize(text: String, w: Float): Float {
    val display = grid.type.display.size
    return if (mono.width(text, display, -display * 0.04f) <= w) display else grid.type.chapter.size
}

/** A 0–100 axis: the bar to [value], a tick at 50, the [target] marked and named under it. */
private fun Pen.axis(x: Float, by: Float, w: Float, value: Double, target: Double?) {
    ink.fillRect(x, by, w, 4f, INK12)
    ink.fillRect(x, by, (w * value.toFloat()).coerceIn(0f, w), 4f, INK)
    ink.line(x + w / 2, by - 3f, x + w / 2, by + 7f, INK45, 1f)
    if (target != null) {
        val tx = x + w * target.toFloat()
        ink.line(tx, by - 6f, tx, by + 10f, INK, 1f)
        val words = "target ${GuideFacts.percent(target)}"
        val ww = mono.width(words, mic.size)
        label(words, (tx + 3f).coerceAtMost(x + w - ww), by + 4f + grid.unit, mic, mono, INK45)
    }
}

/** Bars to compare — "9 starters 74%", "14 starters 90%" — with a target line through them. */
fun Pen.compareBars(rows: List<Pair<String, Double>>, x: Float, top: Float, w: Float, target: Double? = 0.75, bar: Float = 16f): Float {
    val numW = mono.width("100%", cap.size) + grid.gutter
    val labelW = minOf(w * 0.4f, (rows.maxOfOrNull { regular.width(it.first, cap.size) } ?: 0f) + grid.gutter)
    val barW = w - labelW - numW
    var y = top
    rows.forEachIndexed { i, (name, v) ->
        val strong = i == rows.lastIndex
        val face = if (strong) medium else regular
        // A label too long for its column wraps under itself: a reader needs all of it.
        val words = setHeight(name, labelW - grid.gutter, cap, face)
        val rowTop = y + maxOf(0f, (bar - cap.lead) / 2)
        set(name, x, rowTop, labelW - grid.gutter, cap, face, if (strong) INK else INK70)
        ink.fillRect(x + labelW, y, barW, bar, INK06)
        ink.fillRect(x + labelW, y, barW * v.toFloat().coerceIn(0f, 1f), bar, if (strong) INK else INK45)
        right(mono, cap.size, x + w, grid.baseline(y + (bar - cap.lead) / 2, cap), GuideFacts.percent(v), if (strong) INK else INK70)
        y += grid.snap(maxOf(bar, rowTop - y + words)) + 2 * grid.unit
    }
    if (target != null) {
        val tx = x + labelW + barW * target.toFloat()
        ink.line(tx, top - 4f, tx, y - grid.unit, INK, 1f, dash = 2f)
        label("target ${GuideFacts.percent(target)}", tx + 3f, y - grid.unit, mic, mono, INK45)
        y += mic.lead
    }
    return y - top
}

// ---- the engine -----------------------------------------------------------------------------

/** How the cards find each other: rows of tiles down the page, arrows with their verbs, hubs heavier. */
fun Pen.engineMap(layout: EngineLayout, x: Float, top: Float, w: Float, maxHeight: Float = Float.MAX_VALUE): Float {
    val widest = maxOf(1, layout.rows.maxOfOrNull { it.size } ?: 1)
    val labelH = 3 * mic.lead
    val rows = maxOf(1, layout.rows.size)
    // Within [maxHeight] (a page under its head): the tiles smaller, never the words — they stay at the grid's sizes. Past
    // a dozen rows or so the tiles reach their least (12) and it can run over; the lanes and the ledger are not bounded
    // yet either (FORMAT.md §2 notes it).
    val roomTh = ((maxHeight + 3 * grid.unit) / rows - labelH - 5 * grid.unit).let { if (it.isFinite()) it else Float.MAX_VALUE }
    val tile = minOf(col(w), w / widest - grid.gutter, roomTh / CARD).coerceAtLeast(12f)
    val th = tile * CARD
    val fits = (maxHeight + 3 * grid.unit) / rows
    val rowH = grid.snap(th + labelH + 5 * grid.unit).let { if (it > fits) floor(fits / grid.unit) * grid.unit else it }
    val at = HashMap<String, Pair<Float, Float>>()
    layout.rows.forEachIndexed { r, row ->
        val slot = w / row.size
        row.forEachIndexed { i, name ->
            val cx = x + slot * i + slot / 2
            at[name] = cx to top + r * rowH
        }
    }
    // Arrows under the tiles, verbs on paper over the arrows.
    layout.edges.forEach { e ->
        val (fx, fy) = at[e.from] ?: return@forEach
        val (tx, ty) = at[e.to] ?: return@forEach
        if (ty > fy) curve(fx, fy + th + labelH + 4f, tx, ty - 2f, INK45, 1f, 6f)
    }
    layout.edges.forEach { e ->
        val (fx, fy) = at[e.from] ?: return@forEach
        val (tx, ty) = at[e.to] ?: return@forEach
        if (ty <= fy || e.verb.isBlank()) return@forEach
        val mx = (fx + tx) / 2
        val my = (fy + th + labelH + 4f + ty) / 2
        val verb = fit(e.verb, mono, mic.size, w / 2)
        val vw = mono.width(verb, mic.size)
        ink.fillRect(mx - vw / 2 - 3, my - mic.lead / 2, vw + 6, mic.lead, PAPER)
        centre(mono, mic.size, mx, grid.baseline(my - mic.lead / 2, mic), verb, INK70)
    }
    at.forEach { (name, pos) ->
        val (cx, cy) = pos
        val hub = name in layout.hubs
        card(name, cx - tile / 2, cy, tile, line = if (hub) 3f else 0.5f, gray = if (hub) INK else INK12)
        // A name wraps to three lines; one longer ends with "…" — never cut to another card's name.
        val all = wrap(short(name), if (hub) bold else regular, mic.size, w / widest - 4f)
        val lines = if (all.size <= 3) all else all.take(2) + fit(all.drop(2).joinToString(" ") + " …", if (hub) bold else regular, mic.size, w / widest - 4f)
        lines.forEachIndexed { i, l -> centre(if (hub) bold else regular, mic.size, cx, grid.baseline(cy + th + i * mic.lead, mic), l, INK) }
    }
    return layout.rows.size * rowH - 3 * grid.unit
}

/**
 * A turn in two lanes, yours and theirs: each step in its lane, joined in order. The lanes' weight
 * is the lesson — this deck plays on their turn.
 */
fun Pen.lanes(line: ReaderGuide.Line, x: Float, top: Float, w: Float): Float {
    val laneW = (w - grid.gutter) / 2
    val tile = minOf(col(w), laneW / 3)
    val th = tile * CARD
    microLine("Your turn", x, top, INK)
    microLine("Their turn", x + laneW + grid.gutter, top, INK)
    ink.fillRect(x, top + mic.lead, laneW, 2f, INK)
    ink.fillRect(x + laneW + grid.gutter, top + mic.lead, laneW, 2f, INK)
    var y = top + mic.lead + grid.unit
    val shadeTop = y
    var prev: Pair<Float, Float>? = null
    val textW = laneW - tile - 2 * grid.gutter
    val heights = line.steps.map { s -> grid.snap(maxOf(th, mic.lead + setHeight(s.action, textW, cap))) + 2 * grid.unit }
    ink.fillRect(x + laneW + grid.gutter, shadeTop, laneW, heights.sum(), INK06)
    line.steps.forEachIndexed { i, s ->
        val theirs = s.phase.startsWith("Their", ignoreCase = true)
        val lx = if (theirs) x + laneW + grid.gutter else x
        val cx = lx + grid.gutter
        val cy = y + grid.unit
        prev?.let { (px, py) -> arrow(px, py, cx + tile / 2, cy - 1f, INK45, 1f, 6f) }
        card(s.card, cx, cy, tile)
        label(two(i + 1), cx + tile + grid.gutter, cy, mic, mono, INK45)
        set(s.action, cx + tile + grid.gutter, cy + mic.lead, textW, cap)
        prev = cx + tile / 2 to cy + th
        y += heights[i]
    }
    return y - top
}

// ---- the field --------------------------------------------------------------------------------

/**
 * The field: five Monster Zones over five Spell & Trap Zones (the Extra Monster row only when a card is in it, and the
 * guide never puts one there). [up] are placed face up in the Monster Zones from the middle out, [down] set in the Spell &
 * Trap Zones, the card back over their art at half opacity and tagged; [mark] is framed 3 points and the rest quieter, so a frame of a sequence
 * shows what changed.
 */
fun Pen.board(
    up: List<String>, down: List<String>, x: Float, top: Float, w: Float,
    mark: Set<String>? = null, active: List<String> = emptyList(),
): Float {
    val gap = maxOf(3f, w * 0.02f)
    val zw = (w - 4 * gap) / 5
    val zh = zw * CARD
    val order = listOf(2, 1, 3, 0, 4)
    fun zone(i: Int, y: Float) = x + i * (zw + gap) to y
    val rows = listOf(top, top + zh + gap * 1.6f)
    (0 until 5).forEach { i ->
        val (mx, my) = zone(i, rows[0])
        ink.strokeRect(mx, my, zw, zh, INK25, 0.5f)
        val (sx, sy) = zone(i, rows[1])
        ink.strokeRect(sx, sy, zw, zh, INK25, 0.5f)
    }
    fun quiet(name: String) = mark != null && name !in mark
    up.take(5).forEachIndexed { k, name ->
        val (mx, my) = zone(order[k], rows[0])
        if (quiet(name)) ink.faded(0.35f) { card(name, mx, my, zw) } else card(name, mx, my, zw, line = if (mark != null) 3f else 0.5f, gray = if (mark != null) INK else INK12)
    }
    down.take(5).forEachIndexed { k, name ->
        val (sx, sy) = zone(order[k], rows[1])
        // Set: kai's card back over the card's art at half opacity, as the Duel table draws a set card — so the reader still
        // knows which card it is (kai, 2026-12: "more recognizable than the lines"); tagged at its foot.
        val draw = {
            card(name, sx, sy, zw)
            ink.faded(0.5f) { ink.back(sx, sy, zw, zh) }
            tag("SET", sx, sy + zh, zw)
        }
        if (quiet(name)) ink.faded(0.35f) { draw() } else draw()
        if (!quiet(name) && mark != null) ink.strokeRect(sx, sy, zw, zh, INK, 3f)
    }
    // A trap activated this step: face up in its zone, as it resolves, its foot inked.
    active.take(5 - minOf(5, down.size)).forEachIndexed { k, name ->
        val (sx, sy) = zone(order[down.size + k], rows[1])
        card(name, sx, sy, zw, line = 3f, gray = INK)
        tag("ON", sx, sy + zh, zw)
    }
    return rows[1] + zh - top
}

/** A tag at a zone's foot, paper on ink, when its word fits the zone; a bar alone when it does not. */
private fun Pen.tag(word: String, x: Float, bottom: Float, w: Float) {
    val size = mic.size
    val ww = mono.width(word, size)
    val h = size + 3f
    ink.fillRect(x, bottom - h, w, h, INK)
    if (ww <= w - 2f) centre(mono, size, x + w / 2, bottom - 3f, word, PAPER)
}

// ---- siding, hands -----------------------------------------------------------------------------

/** A matchup's siding: its name, the signed counts in and out, their key card, your plan. */
fun Pen.ledger(
    side: ReaderGuide.Side, facts: GuideFacts.Side, x: Float, top: Float, w: Float,
    /** False under a head that already names the matchup: it is never said twice (the review, 2026-12). */
    titled: Boolean = true,
    /** False where the page shows their key card's art large beside the ledger (a slide's columns 9–12). */
    keyCard: Boolean = true,
): Float {
    val head = grid.type.head
    ink.fillRect(x, top, w, 2f, INK)
    var y = top + grid.unit
    val moved = "±${facts.moved}"
    val mw = mono.width(moved, cap.size) + grid.gutter
    if (titled) {
        // The matchup with its deck's art before it (2026-12), when the pen knows who names are and the matchup is one.
        val title = if (marks !== BookMarks.NONE && marks.resolve(side.matchup) != null) "[[${side.matchup}]]" else side.matchup
        y += set(title, x, y, w - mw, head, bold, tracking = -0.3f)
        right(mono, cap.size, x + w, grid.baseline(top + grid.unit, head), moved, INK45)
    } else {
        microLine("Siding", x, y, INK45)
        right(mono, cap.size, x + w, grid.baseline(y, mic), moved, INK45)
        y += mic.lead
    }
    y += grid.unit
    val base = y
    val colW = (w - grid.gutter) / 2
    listOf("In" to facts.ins, "Out" to facts.outs).forEachIndexed { k, (name, cards) ->
        val cx = x + k * (colW + grid.gutter)
        microLine(name, cx, base, INK)
        var cy = base + mic.lead
        cards.forEach { (card, n) ->
            val sign = if (k == 0) "+$n" else "−$n"
            label(sign, cx, cy, cap, mono, if (k == 0) INK else INK45)
            cy += set(card, cx + 28f, cy, colW - 28f, cap, gray = if (k == 0) INK else INK70)
        }
        y = maxOf(y, cy)
    }
    y += grid.unit
    if (side.theirChoke.isNotBlank() || side.plan.isNotBlank()) {
        ink.line(x, y, x + w, y, INK12, 0.5f)
        y += grid.unit
        val shown = keyCard && side.theirChoke.isNotBlank()
        val tile = if (shown) col(w) else 0f
        val textX = if (shown) x + tile + grid.gutter else x
        var ty = y
        if (side.theirChoke.isNotBlank()) {
            if (shown) card(side.theirChoke, x, y, tile)
            microLine("Their key card", textX, ty, INK45)
            ty += mic.lead
            ty += set(side.theirChoke, textX, ty, x + w - textX, cap, medium)
            ty += grid.unit
        }
        if (side.plan.isNotBlank()) ty += set(side.plan, textX, ty, x + w - textX, bod)
        y = maxOf(if (shown) y + tile * CARD else y, ty) + grid.unit
    }
    if (side.why.isNotBlank()) y += set(side.why, x, y, w, cap, gray = INK70) + grid.unit
    return y - top
}

/** Sample opening hands: each its verdict on a line, its five cards a column each under it. */
fun Pen.hands(facts: GuideFacts, x: Float, top: Float, w: Float): Float {
    val tile = col(w)
    var y = top
    facts.hands.forEach { hand ->
        val cw = chip(hand.verdict.label, x, y, solid = hand.verdict == GuideFacts.Verdict.BRICK)
        val verdict = when (hand.verdict) {
            GuideFacts.Verdict.STARTS -> "Starts with ${short(hand.starter.orEmpty())}."
            GuideFacts.Verdict.SECOND -> "No starter: it plays going second."
            // Named by the guide's first role, which is what the number counts (the starters, as the guide is told).
            GuideFacts.Verdict.BRICK -> "No ${facts.roles.firstOrNull()?.name?.lowercase() ?: "starter"}. ${GuideFacts.percent(facts.brick)} of hands."
        }
        val said = set(verdict, x + cw + grid.gutter, y, w - cw - grid.gutter, cap, gray = INK70)
        y += maxOf(mic.lead, said) + grid.unit
        hand.cards.take(6).forEachIndexed { i, c ->
            val cx = x + colX(w, i + 1)
            if (hand.verdict != GuideFacts.Verdict.BRICK && c == hand.starter) card(c, cx, y, tile, line = 3f, gray = INK) else card(c, cx, y, tile)
        }
        y = grid.snap(y + tile * CARD) + 2 * grid.unit
    }
    return y - top
}
