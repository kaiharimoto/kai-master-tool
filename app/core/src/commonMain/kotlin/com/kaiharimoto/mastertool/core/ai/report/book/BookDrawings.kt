package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.ai.report.ReaderGuide
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.CARD
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK06
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK12
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK25
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK45
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.INK70
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.PAPER
import com.kaiharimoto.mastertool.core.ai.report.book.Pen.Companion.two

/**
 * A book's blocks as pictures (1.0.67): each picture block laid out for a width as [Drawing]s — the
 * PDF places them on its pages, the app paints them and animates between them. A block that can run
 * long comes as several drawings (a line a step each, its frames one each), so a page can break
 * between them.
 */
class BookArt(
    val faces: Faces,
    val book: GuideBook,
    val facts: GuideFacts,
    val kind: CardKind,
    /** How many copies of a card the deck runs: the deck's own count, or the roles'. */
    val copies: (String) -> Int,
    /** Who the names in the words are (2026-12): their marks set before them. */
    val marks: BookMarks = BookMarks.NONE,
    /** The grid the pictures' words and gutters are set on: the phone's, or the slides' larger type. */
    val grid: BookGrid = BookGrid.PHONE,
    /**
     * The tallest one drawing may be (2026-12): a page's room under a section's head, so a head never parts from its
     * picture. A tall picture lays itself out within it — the hub graph's tiles smaller, a table split between rows.
     */
    val maxHeight: Float = Float.MAX_VALUE,
) {
    private val pen = Pen(faces, RecordingInk(), book.title, grid).also { it.marks = marks }

    /** One frame of a line's board, with which card each tile is: what an animation moves. */
    data class Frame(val step: Int, val drawing: Drawing)

    /**
     * The block's drawings at [width], under a section's [head]: a ledger under a head that names its matchup does not
     * name it again (the review, 2026-12); [keyCard] false where the page shows their key card large itself.
     */
    fun drawings(block: Block, width: Float, head: String, keyCard: Boolean = true): List<Drawing> =
        if (block is Block.Ledger) listOf(
            pen.record(width) {
                val titled = !head.contains(block.side.matchup, ignoreCase = true)
                ledger(block.side, GuideFacts.Side(block.side.matchup, GuideFacts.counted(block.side.sideIn), GuideFacts.counted(block.side.sideOut)), 0f, 0f, width, titled, keyCard)
            },
        ) else drawings(block, width)

    /** The block's drawings at [width]; empty for words, which each painter sets itself. */
    fun drawings(block: Block, width: Float): List<Drawing> = when (block) {
        is Block.Text -> emptyList()
        is Block.Lesson -> listOf(pen.record(width) { lessonHead(block, width) })
        is Block.Odds -> listOf(odds(block, width))
        is Block.Cells -> if (facts.deckSize > 0) listOf(pen.record(width) { unitChart(facts, 0f, 0f, width) }) else emptyList()
        is Block.Engine -> if (block.edges.isEmpty()) emptyList() else listOf(pen.record(width) { engineMap(EngineLayout.of(block.edges), 0f, 0f, width, maxHeight) })
        is Block.Line -> lineRows(block.line, width)
        is Block.Lanes -> listOf(pen.record(width) { lanes(block.line, 0f, 0f, width) })
        is Block.Board -> listOf(pen.record(width) {
            // The five zones on columns 2–6, as a line's board after each play stands: column 1 is the step's.
            var h = board(block.up, block.down, colX(width, 2), 0f, cols(width, 5))
            if (block.caption.isNotBlank()) h = grid.snap(h) + grid.unit + set(block.caption, 0f, grid.snap(h) + grid.unit, width, grid.type.caption, gray = INK70)
            h
        })
        is Block.Ledger -> listOf(pen.record(width) {
            // The matchup with its deck's art (FORMAT.md §3), when the name is a deck the app knows.
            ledger(block.side, GuideFacts.Side(block.side.matchup, GuideFacts.counted(block.side.sideIn), GuideFacts.counted(block.side.sideOut)), 0f, 0f, width)
        })
        is Block.Hands -> if (block.hands.isEmpty()) listOf(pen.record(width) { hands(facts, 0f, 0f, width) }) else block.hands.map { h -> pen.record(width) { puzzle(h, width) } }
        is Block.Checklist -> listOf(pen.record(width) { checklistBlock(block, width) })
        is Block.Table -> tableParts(block, width)
        is Block.CardNotes -> block.cards.map { c -> pen.record(width) { cardNote(c, width) } }
        is Block.Callout -> listOf(pen.record(width) { callout(block, width) })
        is Block.Unknown -> emptyList()
    }

    /** A table as drawings no taller than [maxHeight]: split between rows, the header over each part. */
    private fun tableParts(t: Block.Table, width: Float): List<Drawing> {
        val whole = pen.record(width) { table(t, width) }
        if (whole.height <= maxHeight || t.rows.size < 2) return listOf(whole)
        val parts = mutableListOf<Drawing>()
        var rows = t.rows
        while (rows.isNotEmpty()) {
            var n = rows.size
            var d = pen.record(width) { table(t.copy(rows = rows.take(n)), width) }
            while (d.height > maxHeight && n > 1) {
                n--
                d = pen.record(width) { table(t.copy(rows = rows.take(n)), width) }
            }
            parts += d
            rows = rows.drop(n)
        }
        return parts
    }

    /** A puzzle hand on its own, with its answer or with the question alone ([Pen.puzzle]). */
    fun puzzle(h: Block.Hands.Hand, width: Float, answer: Boolean): Drawing = pen.record(width) { puzzle(h, width, answer) }

    /** The board after each play of [line], a frame each, [width] wide. */
    fun frames(line: ReaderGuide.Line, width: Float): List<Frame> =
        frameStates(line, kind).mapIndexed { i, f -> Frame(i, pen.record(width) { frame(line, f, i, width) }) }

    /** A line as rows a step each, its choke points with them: a page can break between steps. */
    fun lineRows(line: ReaderGuide.Line, width: Float): List<Drawing> {
        val rows = mutableListOf<Drawing>()
        var lastPhase = ""
        line.steps.forEachIndexed { i, s ->
            val showPhase = s.phase.isNotBlank() && s.phase != lastPhase
            if (showPhase) lastPhase = s.phase
            rows += pen.record(width) { flowRow(line, i, showPhase, width) }
        }
        return rows
    }

    companion object {
        /**
         * The pictures of [book] worked out from [deck] (its main deck by name) when there is one, else
         * from the book's roles; [kind] from the card pool, else guessed.
         */
        fun of(
            faces: Faces, book: GuideBook, deck: List<String>? = null, kind: CardKind? = null, marks: BookMarks = BookMarks.NONE,
            grid: BookGrid = BookGrid.PHONE, maxHeight: Float = Float.MAX_VALUE,
        ): BookArt {
            val facts = GuideFacts.of(book.roles, deck)
            val counts: (String) -> Int = if (deck != null) {
                val byName = deck.groupingBy { it.lowercase() }.eachCount()
                ({ byName[it.lowercase()] ?: 0 })
            } else {
                val byName = book.roles.flatMap { it.cards }.associate { it.card.lowercase() to it.copies.coerceAtLeast(1) }
                ({ byName[it.lowercase()] ?: 0 })
            }
            val guessed = guess(book)
            return BookArt(faces, book, facts, { name -> kind?.invoke(name) ?: guessed(name) }, counts, marks, grid, maxHeight)
        }

        /** Without the card pool: a set card, or a card in a role named for traps, is a trap; the rest monsters. */
        fun guess(book: GuideBook): CardKind {
            val sets = book.chapters.flatMap { c -> c.sections.flatMap { s -> s.blocks.filterIsInstance<Block.Line>().flatMap { it.line.endSet } } }.toSet()
            val traps = sets + book.roles.filter { it.name.contains("trap", ignoreCase = true) }.flatMap { r -> r.cards.map { it.card } }
            return { name -> if (name in traps || name.contains("Welcome")) 'T' else 'M' }
        }
    }

    private fun odds(block: Block.Odds, width: Float): Drawing {
        fun count(row: Block.Odds.Row): Int =
            if (row.role.isNotBlank()) facts.roles.firstOrNull { it.name.equals(row.role, ignoreCase = true) }?.count ?: 0
            else row.cards.distinct().sumOf { copies(it) }
        val values = block.rows.map { it.label to GuideFacts.odds(count(it), facts.deckSize, block.hand) }
        return pen.record(width) {
            var y = 0f
            if (block.title.isNotBlank()) {
                microLine(block.title, 0f, y, INK45)
                y += grid.type.micro.lead + grid.unit
            }
            y + if (values.size == 1) bigNumber(values[0].second, values[0].first, 0f, y, width) else compareBars(values, 0f, y, width)
        }
    }
}

// ---- the pieces the blocks are made of -------------------------------------------------------

/** A lesson's head: its maxim at the chapter's size, its card beside it on a column, its number under a rule. */
fun Pen.lessonHead(l: Block.Lesson, width: Float): Float {
    val t = grid.type
    val tile = col(width)
    val textW = if (l.card.isNotBlank()) width - tile - grid.gutter else width
    var y = set(l.maxim, 0f, 0f, textW, t.chapter, bold, tracking = -t.chapter.size * 0.02f)
    if (l.card.isNotBlank()) {
        card(l.card, width - tile, 0f, tile)
        y = maxOf(y, tile * CARD)
    }
    y = grid.snap(y) + 2 * grid.unit
    if (l.number.isNotBlank()) {
        ink.fillRect(0f, y, width, 2f, INK)
        y += grid.unit
        // On the scale: display when it fits the width, else the chapter's size — never fitted to an odd size.
        val size = if (mono.width(l.number, t.display.size, -t.display.size * 0.035f) <= width) t.display.size else t.chapter.size
        ink.text(mono, size, -1f, y + size * 0.86f, l.number, INK, tracking = -size * 0.035f)
        val nw = mono.width(l.number, size, -size * 0.035f)
        val lw = width - nw - 2 * grid.gutter
        if (l.label.isBlank()) {
            y += size + grid.unit
        } else if (lw > 120f) {
            val h = set(l.label, nw + 2 * grid.gutter, y + (size - t.caption.lead) / 2, lw, t.caption, gray = INK70)
            y += maxOf(size, h) + grid.unit
        } else {
            y += size + grid.unit
            y += set(l.label, 0f, y, width, t.caption, gray = INK70) + grid.unit
        }
    }
    return y
}

/**
 * One step of a line: column 1 its card with its number on it, the rest its words; their turn shaded; its choke point
 * under it, a heavy bar across.
 */
fun Pen.flowRow(line: ReaderGuide.Line, i: Int, showPhase: Boolean, w: Float): Float {
    val t = grid.type
    val s = line.steps[i]
    val tile = col(w)
    val th = tile * CARD
    val textX = colX(w, 2)
    val textW = w - textX
    val theirs = s.phase.startsWith("Their", ignoreCase = true)
    val phaseH = if (showPhase) t.micro.lead + grid.unit else 0f
    val rowH = grid.snap(maxOf(th, setHeight(s.action, textW, t.body, medium))) + 2 * grid.unit
    val chokeH = if (s.stoppedBy.isNotEmpty()) chokeHeightAt(s, w) else 0f
    val total = phaseH + rowH + chokeH
    if (theirs) ink.fillRect(0f, 0f, w, total, INK06)
    // The spine: through this row's column, from the first card and to the last.
    val spineX = tile / 2
    val spineTop = if (i == 0) phaseH + th / 2 else 0f
    val spineBottom = if (i == line.steps.lastIndex) phaseH + th / 2 else total
    if (spineBottom > spineTop) ink.line(spineX, spineTop, spineX, spineBottom, INK25, 1f)
    if (showPhase) microLine(s.phase, 0f, 0f, if (theirs) INK else INK45)
    val ry = phaseH
    card(s.card, 0f, ry, tile)
    // The number on the card's corner, ink on paper — paper on ink for their turn.
    val num = two(i + 1)
    val nw = mono.width(num, t.micro.size) + 8f
    ink.fillRect(0f, ry, nw, t.micro.lead, if (theirs) INK else PAPER)
    ink.strokeRect(0f, ry, nw, t.micro.lead, INK, 1f)
    centre(mono, t.micro.size, nw / 2, grid.baseline(ry, t.micro), num, if (theirs) PAPER else INK)
    set(s.action, textX, ry, textW, t.body, medium)
    ink.tag("step:$i", 0f, 0f, w, phaseH + rowH)
    if (chokeH > 0) {
        chokeAt(s, ry + rowH, w)
        ink.tag("choke:$i", 0f, ry + rowH, w, chokeH)
    }
    return total
}

/** Where a choke point's words begin: after its stoppers, a column each from column 2. */
private fun Pen.chokeText(s: ReaderGuide.Step, w: Float): Float = colX(w, 2 + minOf(s.stoppedBy.size, 3))

private fun Pen.chokeHeightAt(s: ReaderGuide.Step, w: Float): Float {
    val t = grid.type
    val tx = chokeText(s, w)
    val words = setHeight(stoppers(s), w - tx, t.caption, bold) + if (s.ifStopped.isBlank()) 0f else setHeight("If stopped: " + s.ifStopped, w - tx, t.caption)
    return grid.snap(t.micro.lead + maxOf(col(w) * CARD, words)) + 3 * grid.unit
}

private fun Pen.chokeAt(s: ReaderGuide.Step, top: Float, w: Float) {
    val t = grid.type
    val tile = col(w)
    ink.fillRect(0f, top, w, 3f, INK)
    microLine("Choke point", colX(w, 2), top + grid.unit, INK)
    val y = top + grid.unit + t.micro.lead
    s.stoppedBy.take(3).forEachIndexed { k, c -> card(c, colX(w, 2 + k), y, tile) }
    val tx = chokeText(s, w)
    // The stoppers' names wrap rather than cut: a reader needs every one.
    val names = set(stoppers(s), tx, y, w - tx, t.caption, bold)
    if (s.ifStopped.isNotBlank()) set("If stopped: " + s.ifStopped, tx, y + names, w - tx, t.caption, gray = INK70)
}

private fun Pen.stoppers(s: ReaderGuide.Step) = s.stoppedBy.joinToString(" · ") { short(it) }

/** The field after one step, as one frame of a line's small multiples. */
data class FrameState(val up: List<String>, val down: List<String>, val active: List<String>, val changed: Set<String>)

/** The field after each step of [line]: what is face up, what is set, what resolves, what changed. */
fun frameStates(line: ReaderGuide.Line, kind: CardKind): List<FrameState> {
    val up = mutableListOf<String>()
    val down = mutableListOf<String>()
    var before = emptySet<String>()
    return line.steps.mapIndexed { i, s ->
        val trap = kind(s.card).let { it == 'T' || it == 'S' }
        var active = emptyList<String>()
        if (trap) {
            if (s.card in down) {
                down.remove(s.card)
                active = listOf(s.card)
            } else {
                down += s.card
            }
        } else if (s.card !in up) {
            up += s.card
        }
        val last = i == line.steps.lastIndex
        val showUp = if (last && line.endBoard.isNotEmpty()) up.filter { it in line.endBoard } + line.endBoard.filter { it !in up } else up.toList()
        val showDown = if (last && line.endSet.isNotEmpty()) down.filter { it in line.endSet } + line.endSet.filter { it !in down } else down.toList()
        val now = (showUp + showDown).toSet()
        val changed = (now - before).ifEmpty { setOf(s.card) }
        before = now
        FrameState(showUp, showDown, if (last) emptyList() else active, changed)
    }
}

/** One frame: its number and the card that moved on a line, the field, the step's words under it. */
fun Pen.frame(line: ReaderGuide.Line, f: FrameState, i: Int, w: Float): Float {
    val t = grid.type
    val s = line.steps[i]
    label(two(i + 1), 0f, 0f, t.caption, mono)
    val nx = mono.width("00", t.caption.size) + grid.gutter
    label(fit(short(s.card), medium, t.caption.size, w - nx), nx, 0f, t.caption, medium, INK70)
    val boardTop = t.caption.lead + grid.unit
    val bh = board(f.up, f.down, 0f, boardTop, w, mark = f.changed, active = f.active)
    val wordsTop = grid.snap(boardTop + bh) + grid.unit
    val words = set(s.action, 0f, wordsTop, w, t.caption, gray = INK70, max = 3)
    return wordsTop + words
}

/**
 * A hand written out: its cards a column each, its verdict, and the answer to "what do you do with it?" — or, with
 * [answer] false, the question alone (the reader keeps the answer back until the person asks for it, H.6).
 */
fun Pen.puzzle(h: Block.Hands.Hand, w: Float, answer: Boolean = true): Float {
    val t = grid.type
    val tile = col(w)
    h.cards.take(6).forEachIndexed { i, c -> card(c, colX(w, i + 1), 0f, tile) }
    var y = grid.snap(tile * CARD) + grid.unit
    if (!answer) {
        microLine("What do you do with it?", 0f, y, INK)
        return y + t.micro.lead
    }
    if (h.verdict.isNotBlank()) {
        chip(h.verdict, 0f, y, solid = h.verdict.equals("brick", ignoreCase = true))
        y += t.micro.lead + grid.unit
    }
    if (h.answer.isNotBlank()) {
        microLine("The answer", 0f, y, INK)
        y += t.micro.lead
        y += set(h.answer, 0f, y, w, t.body)
    }
    return y + grid.unit
}

/** The side of a checklist's box, and where it sits in its item's first line: the reader draws a tick in the same place. */
const val CHECK_BOX = 14f
fun checkBoxTop(lead: Float): Float = (lead - CHECK_BOX) / 2

/** "Before you pass": boxes to tick, a hairline between them, its title over them. */
fun Pen.checklistBlock(c: Block.Checklist, w: Float): Float {
    val t = grid.type
    var y = 0f
    if (c.title.isNotBlank()) {
        microLine(c.title, 0f, y, INK45)
        y += t.micro.lead + grid.unit
    }
    val textX = CHECK_BOX + grid.gutter + 2f
    c.items.forEachIndexed { i, item ->
        ink.strokeRect(0f, y + checkBoxTop(t.body.lead), CHECK_BOX, CHECK_BOX, INK, 1f)
        val h = set(item, textX, y, w - textX, t.body)
        ink.tag("check:$i", 0f, y, w, h)
        y += h + grid.unit
        if (i < c.items.lastIndex) ink.line(textX, y - grid.unit / 2, w, y - grid.unit / 2, INK12, 0.5f)
    }
    return y
}

/**
 * A table: a heavy rule on top, its header in micro caps, rows at the caption's size at least 32 points tall with hairlines
 * between. Where its columns cannot each have room on a phone, a row stacks: its first cell, then the rest under it.
 */
fun Pen.table(t: Block.Table, w: Float): Float {
    val type = grid.type
    // A slide's table is set at its body size: the caption reads small on a slide (kai's mockup).
    val cell = if (grid == BookGrid.SLIDES) type.body else type.caption
    val cols = maxOf(t.header.size, t.rows.maxOfOrNull { it.size } ?: 0)
    if (cols == 0) return 0f
    val gap = grid.gutter
    val natural = (0 until cols).map { c -> (listOf(t.header.getOrElse(c) { "" }) + t.rows.map { it.getOrElse(c) { "" } }).maxOf { regular.width(Pen.clean(it), cell.size) } + 2f }
    val room = w - gap * (cols - 1)
    val stacks = cols > 2 && room / cols < 72f && natural.sum() > room
    val rowMin = 4 * grid.unit
    var y = 0f
    ink.fillRect(0f, y, w, 2f, INK)
    y += grid.unit
    if (stacks) {
        microLine(t.header.firstOrNull().orEmpty(), 0f, y, INK45)
        y += type.micro.lead + grid.unit
        t.rows.forEach { row ->
            val top = y
            y += set(row.firstOrNull().orEmpty(), 0f, y, w, cell, medium)
            val rest = (1 until cols).mapNotNull { c -> row.getOrNull(c)?.takeIf { it.isNotBlank() }?.let { v -> t.header.getOrNull(c)?.takeIf { it.isNotBlank() }?.let { "$it: $v" } ?: v } }
            if (rest.isNotEmpty()) y += set(rest.joinToString(" · "), 0f, y, w, cell, gray = INK70)
            y = maxOf(y + grid.unit, top + rowMin)
            ink.line(0f, y, w, y, INK12, 0.5f)
        }
        return y
    }
    val widths = if (natural.sum() <= room) natural.map { it * room / natural.sum() } else natural.map { maxOf(48f, it * room / natural.sum()) }.let { ws -> ws.map { it * room / ws.sum() } }
    fun x(c: Int) = widths.take(c).sum() + gap * c
    t.header.forEachIndexed { c, h -> microLine(fit(h.uppercase(), regular, type.micro.size, widths[c]), x(c), y, INK45) }
    y += type.micro.lead + grid.unit
    t.rows.forEach { row ->
        val h = (0 until cols).maxOf { c -> setHeight(row.getOrElse(c) { "" }, widths[c], cell) }
        val rowH = maxOf(rowMin, h + 2 * grid.unit)
        val top = y + (rowH - h) / 2
        (0 until cols).forEach { c -> set(row.getOrElse(c) { "" }, x(c), top, widths[c], cell, if (c == 0) medium else regular) }
        y += rowH
        ink.line(0f, y, w, y, INK12, 0.5f)
    }
    return y
}

/** A card as a museum label: its tile on column 1, its name and copies, what it is for. */
fun Pen.cardNote(c: ReaderGuide.RoleCard, w: Float): Float {
    val t = grid.type
    val tile = col(w)
    val textX = colX(w, 2)
    val copies = if (c.copies > 0) "×${c.copies}" else ""
    val cw = if (copies.isEmpty()) 0f else mono.width(copies, t.caption.size) + grid.gutter
    var y = set(c.card, textX, 0f, w - textX - cw, t.body, medium)
    if (copies.isNotEmpty()) right(mono, t.caption.size, w, grid.baseline(0f, t.body), copies, INK)
    y += set(c.note, textX, y, w - textX, t.caption, gray = INK70)
    card(c.card, 0f, 0f, tile)
    return grid.snap(maxOf(tile * CARD, y)) + grid.unit
}

/** A boxed aside: a thick rule on its left, its kind in micro caps, its card beside it on a column. */
fun Pen.callout(c: Block.Callout, w: Float): Float {
    val t = grid.type
    val tile = if (c.card.isNotBlank()) col(w) else 0f
    val textX = 2 * grid.gutter + if (tile > 0) tile + grid.gutter else 0f
    val name = when (c.kind.lowercase()) {
        "misplay" -> "Common misplay"
        "ruling" -> "Ruling"
        "choke" -> "Choke point"
        "note" -> "Note"
        else -> "Tip"
    }
    var y = grid.unit
    microLine(name, textX, y, INK)
    y += t.micro.lead
    if (c.card.isNotBlank()) y += set(c.card, textX, y, w - textX, t.body, bold)
    y += set(c.text, textX, y, w - textX, t.body, gray = INK70) + grid.unit
    if (tile > 0) {
        card(c.card, 2 * grid.gutter, grid.unit, tile)
        y = maxOf(y, grid.unit + tile * CARD + grid.unit)
    }
    ink.fillRect(0f, 0f, 3f, y, INK)
    return y
}
