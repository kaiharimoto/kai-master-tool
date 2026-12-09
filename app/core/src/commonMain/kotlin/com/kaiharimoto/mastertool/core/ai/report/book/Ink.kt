package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.pdf.LineCap
import com.kaiharimoto.mastertool.core.pdf.PdfFont
import com.kaiharimoto.mastertool.core.pdf.PdfImage
import com.kaiharimoto.mastertool.core.pdf.PdfPage
import com.kaiharimoto.mastertool.core.pdf.TrueType

/**
 * What a guide's pictures are drawn with (1.0.67): one set of marks — rectangles, lines, shapes,
 * text, card art — painted three ways. The PDF paints them on its pages ([PdfInk]); the app and the
 * HTML read them back from a [Drawing] made by [RecordingInk]. A picture is laid out once, in core,
 * so a guide read in the app, shared as a PDF and opened in a browser is the same picture.
 *
 * Points from the top left. Grey levels only, 0 ink to 1 paper; card art the only colour.
 */
interface Ink {
    fun fillRect(x: Float, top: Float, w: Float, h: Float, gray: Float)
    fun strokeRect(x: Float, top: Float, w: Float, h: Float, gray: Float = 0f, line: Float = 1f, dash: Float? = null)
    fun line(x1: Float, top1: Float, x2: Float, top2: Float, gray: Float = 0f, width: Float = 1f, dash: Float? = null)
    fun fill(shape: Shape, gray: Float)
    fun stroke(shape: Shape, gray: Float = 0f, width: Float = 1f, dash: Float? = null, round: Boolean = false)
    fun text(face: Face, size: Float, x: Float, baseline: Float, text: String, gray: Float = 0f, tracking: Float = 0f)

    /** The card named [name], its art filling the box, or a quiet box with its name when there is none. */
    fun card(name: String, x: Float, top: Float, w: Float, h: Float)

    /** The art of the card named [name] alone, cut from its frame and cropped to cover the box. */
    fun artwork(name: String, x: Float, top: Float, w: Float, h: Float)

    /**
     * The back of a card filling the box: kai's own (`card_back.png`, the Duel table's), handed in by the painter's maker
     * (2026-12, kai: a set card "more recognizable than the lines"). Without one, a dark card. Card art: its colour is allowed.
     */
    fun back(x: Float, top: Float, w: Float, h: Float) = fillRect(x, top, w, h, 0.2f)

    /** A box in a card's own colour, [rgb] as 0xRRGGBB: a thumbnail's bands (FORMAT.md §6a), the only colour but art. */
    fun fillRgb(x: Float, top: Float, w: Float, h: Float, rgb: Int) = fillRect(x, top, w, h, 0f)

    /**
     * A box filled in a palette [role] of a designer's visual ([BookVisuals.Palette]: "xyz", "fusion", "theirs"), never a
     * colour (docs/guide/DESIGNER.md §2): each painter resolves the role in its own theme — the PDF its light step, the page
     * a CSS custom property, the reader its paper or ink. An ink that knows no roles fills it in ink.
     */
    fun paint(x: Float, top: Float, w: Float, h: Float, role: String) = fillRect(x, top, w, h, 0f)

    /**
     * What [draw] puts down, as one thing of a [kind]: "mark" (a thumbnail, a deck's stack, a term's symbol), "card" (a card
     * and its Set fade), "edges" (the engine graph's arrows). Frame A draws nothing else (§5): a test holds every line, box
     * and fill to one of these.
     */
    fun group(kind: String, draw: () -> Unit) = draw()

    fun clip(x: Float, top: Float, w: Float, h: Float, draw: () -> Unit)
    fun faded(alpha: Float, draw: () -> Unit)

    /** A place a reader can touch: a card, a step, a choke point. Nothing is drawn; the app hit-tests it. */
    fun tag(tag: String, x: Float, top: Float, w: Float, h: Float) {}

    fun shape(build: Shape.() -> Unit): Shape = Shape().apply(build)
}

/**
 * One of the guide's faces: the book's family ([BookType]) at three weights, and [MONO] — kept by that name, since every
 * drawing stores it — the figures' role, set in the family's regular face. No monospace enters the book.
 */
enum class Weight { REGULAR, MEDIUM, BOLD, MONO }

/**
 * A face and its metrics, so a picture can be measured the same wherever it is painted (2026-12: with [fallback], the
 * face a character the family lacks is set in — Inter for Instrument Sans's ☆ ★ Ω α ● ≥ ≤ ½, FORMAT.md §10).
 */
class Face(val weight: Weight, val metrics: TrueType, val fallback: TrueType? = null) {
    /** Whether the family itself draws [cp]. */
    fun has(cp: Int): Boolean = metrics.glyph(cp) != 0

    /** [text] as runs of one font each: the family's, or the fallback's for what the family lacks. */
    fun runs(text: String): List<Pair<String, TrueType>> {
        val t = normal(text)
        if (fallback == null) return listOf(t to metrics)
        val out = mutableListOf<Pair<String, TrueType>>()
        val run = StringBuilder()
        var font = metrics
        TrueType.codePoints(t).forEach { cp ->
            val f = if (has(cp) || fallback.glyph(cp) == 0) metrics else fallback
            if (f !== font && run.isNotEmpty()) {
                out += run.toString() to font
                run.clear()
            }
            font = f
            run.appendCodePoint(cp)
        }
        if (run.isNotEmpty()) out += run.toString() to font
        return out
    }

    fun width(text: String, size: Float, tracking: Float = 0f): Float =
        runs(text).fold(0f) { w, (t, f) -> w + f.width(t, size) } + if (tracking == 0f) 0f else tracking * TrueType.codePoints(normal(text)).size

    /** How far a capital's top stands above the baseline at [size]: what hangs a line of words from a grid line. */
    fun capHeight(size: Float): Float = metrics.capHeight * size / metrics.unitsPerEm

    companion object {
        /** What the guide writes for a character no face of it has: ・ (U+30FB) as · (FORMAT.md §10). */
        fun normal(text: String): String = if ('\u30FB' in text) text.replace('\u30FB', '·') else text

        private fun StringBuilder.appendCodePoint(cp: Int): StringBuilder =
            if (cp < 0x10000) append(cp.toChar()) else append(((cp - 0x10000) shr 10 or 0xD800).toChar()).append(((cp - 0x10000) and 0x3FF or 0xDC00).toChar())
    }
}

/** A shape in points from the top left: moves, lines, cubic curves. */
class Shape {
    sealed interface Seg
    data class Move(val x: Float, val y: Float) : Seg
    data class To(val x: Float, val y: Float) : Seg
    data class Curve(val x1: Float, val y1: Float, val x2: Float, val y2: Float, val x: Float, val y: Float) : Seg
    data object Close : Seg

    val segs = mutableListOf<Seg>()

    fun moveTo(x: Float, y: Float) = apply { segs += Move(x, y) }
    fun lineTo(x: Float, y: Float) = apply { segs += To(x, y) }
    fun curveTo(x1: Float, y1: Float, x2: Float, y2: Float, x: Float, y: Float) = apply { segs += Curve(x1, y1, x2, y2, x, y) }
    fun close() = apply { segs += Close }

    fun circle(cx: Float, cy: Float, r: Float) = apply {
        val k = 0.5523f * r
        moveTo(cx + r, cy)
        curveTo(cx + r, cy + k, cx + k, cy + r, cx, cy + r)
        curveTo(cx - k, cy + r, cx - r, cy + k, cx - r, cy)
        curveTo(cx - r, cy - k, cx - k, cy - r, cx, cy - r)
        curveTo(cx + k, cy - r, cx + r, cy - k, cx + r, cy)
        close()
    }

    fun polygon(points: List<Pair<Float, Float>>) = apply {
        points.forEachIndexed { i, (x, y) -> if (i == 0) moveTo(x, y) else lineTo(x, y) }
        close()
    }

    /** The same shape moved by ([dx], [dy]). */
    fun moved(dx: Float, dy: Float): Shape = Shape().also { s ->
        segs.forEach { g ->
            s.segs += when (g) {
                is Move -> Move(g.x + dx, g.y + dy)
                is To -> To(g.x + dx, g.y + dy)
                is Curve -> Curve(g.x1 + dx, g.y1 + dy, g.x2 + dx, g.y2 + dy, g.x + dx, g.y + dy)
                Close -> Close
            }
        }
    }
}

/** Paints on a PDF page: [fonts] for each weight, [art] for the pictures. */
class PdfInk(
    private val page: PdfPage,
    private val fonts: Map<Weight, PdfFont>,
    private val art: (String) -> PdfImage?,
    private val hero: (String) -> PdfImage? = art,
    private val placeholder: Face? = null,
    /** The card back, one picture however often it is drawn. */
    private val cardBack: PdfImage? = null,
    /** The fallback family's font for a weight, embedded the first time a document needs it (FORMAT.md §10). */
    private val fallback: (Weight) -> PdfFont? = { null },
) : Ink {
    override fun fillRgb(x: Float, top: Float, w: Float, h: Float, rgb: Int) = page.fillRgb(x, top, w, h, rgb)

    /** A visual's role in its light step: the PDF is paper and ink, printed or read on white. */
    override fun paint(x: Float, top: Float, w: Float, h: Float, role: String) = page.fillRgb(x, top, w, h, BookVisuals.Palette.light(role))

    override fun back(x: Float, top: Float, w: Float, h: Float) {
        if (cardBack != null) page.image(cardBack, x, top, w, h) else page.fillRect(x, top, w, h, 0.2f)
    }

    override fun fillRect(x: Float, top: Float, w: Float, h: Float, gray: Float) = page.fillRect(x, top, w, h, gray)
    override fun strokeRect(x: Float, top: Float, w: Float, h: Float, gray: Float, line: Float, dash: Float?) = page.strokeRect(x, top, w, h, gray, line, dash)
    override fun line(x1: Float, top1: Float, x2: Float, top2: Float, gray: Float, width: Float, dash: Float?) = page.line(x1, top1, x2, top2, gray, width, dash)
    override fun fill(shape: Shape, gray: Float) = page.fill(pdf(shape), gray)
    override fun stroke(shape: Shape, gray: Float, width: Float, dash: Float?, round: Boolean) =
        page.stroke(pdf(shape), gray, width, dash, if (round) LineCap.ROUND else LineCap.BUTT, round)

    /** Words in the face's family, a run in the fallback for each character the family lacks. */
    override fun text(face: Face, size: Float, x: Float, baseline: Float, text: String, gray: Float, tracking: Float) {
        val runs = face.runs(text)
        val primary = fonts.getValue(face.weight)
        var at = x
        runs.forEach { (t, metrics) ->
            val font = if (metrics === face.metrics) primary else fallback(face.weight) ?: primary
            page.text(font, size, at, baseline, t, gray, tracking)
            at += metrics.width(t, size) + tracking * TrueType.codePoints(t).size
        }
    }

    override fun card(name: String, x: Float, top: Float, w: Float, h: Float) {
        val picture = art(name)
        if (picture != null) {
            page.image(picture, x, top, w, h)
            return
        }
        page.fillRect(x, top, w, h, 0.95f)
        val medium = fonts[Weight.MEDIUM] ?: return
        Pen.placeholder(name, { t -> medium.width(t, Pen.PLACEHOLDER) }, w, h).forEachIndexed { i, l -> page.text(medium, Pen.PLACEHOLDER, x + 3, top + 13 + i * 16, l, 0f) }
    }

    override fun artwork(name: String, x: Float, top: Float, w: Float, h: Float) {
        val picture = hero(name) ?: art(name)
        if (picture == null) {
            page.fillRect(x, top, w, h, 0.95f)
            return
        }
        val box = Pen.coverArt(x, top, w, h)
        page.clip(x, top, w, h) { page.image(picture, box[0], box[1], box[2], box[3]) }
    }

    override fun clip(x: Float, top: Float, w: Float, h: Float, draw: () -> Unit) = page.clip(x, top, w, h, draw)
    override fun faded(alpha: Float, draw: () -> Unit) = page.faded(alpha, draw)

    private fun pdf(shape: Shape) = page.path {
        shape.segs.forEach { g ->
            when (g) {
                is Shape.Move -> moveTo(g.x, g.y)
                is Shape.To -> lineTo(g.x, g.y)
                is Shape.Curve -> curveTo(g.x1, g.y1, g.x2, g.y2, g.x, g.y)
                Shape.Close -> close()
            }
        }
    }
}

/**
 * A picture as marks, laid out once: what the app paints on a canvas, the HTML writes as SVG, and a
 * PDF page replays where its layout puts it. [width] and [height] are its size in points.
 */
data class Drawing(val width: Float, val height: Float, val ops: List<Op>) {
    sealed interface Op
    data class FillRect(val x: Float, val top: Float, val w: Float, val h: Float, val gray: Float) : Op
    data class StrokeRect(val x: Float, val top: Float, val w: Float, val h: Float, val gray: Float, val line: Float, val dash: Float?) : Op
    data class Line(val x1: Float, val top1: Float, val x2: Float, val top2: Float, val gray: Float, val width: Float, val dash: Float?) : Op
    data class Fill(val shape: Shape, val gray: Float) : Op
    data class Stroke(val shape: Shape, val gray: Float, val width: Float, val dash: Float?, val round: Boolean) : Op
    data class Text(val weight: Weight, val size: Float, val x: Float, val baseline: Float, val text: String, val gray: Float, val tracking: Float) : Op
    data class Card(val name: String, val x: Float, val top: Float, val w: Float, val h: Float) : Op
    data class Artwork(val name: String, val x: Float, val top: Float, val w: Float, val h: Float) : Op
    data class Back(val x: Float, val top: Float, val w: Float, val h: Float) : Op
    data class FillRgb(val x: Float, val top: Float, val w: Float, val h: Float, val rgb: Int) : Op

    /** A box filled in a visual's palette [role] (DESIGNER.md §2), which each painter resolves in its own theme. */
    data class Paint(val x: Float, val top: Float, val w: Float, val h: Float, val role: String) : Op
    data class Group(val kind: String, val ops: List<Op>) : Op
    data class Clip(val x: Float, val top: Float, val w: Float, val h: Float, val ops: List<Op>) : Op
    data class Faded(val alpha: Float, val ops: List<Op>) : Op
    data class Tag(val tag: String, val x: Float, val top: Float, val w: Float, val h: Float) : Op

    /** Every card drawn, with where: what an animation between two drawings moves. */
    fun cards(): List<Card> = buildList { fun walk(ops: List<Op>) { ops.forEach { o -> when (o) { is Card -> add(o); is Clip -> walk(o.ops); is Faded -> walk(o.ops); is Group -> walk(o.ops); else -> Unit } } }; walk(ops) }

    fun tags(): List<Tag> = buildList { fun walk(ops: List<Op>) { ops.forEach { o -> when (o) { is Tag -> add(o); is Clip -> walk(o.ops); is Faded -> walk(o.ops); is Group -> walk(o.ops); else -> Unit } } }; walk(ops) }

    /** Every op, groups and clips opened: what a test walks. */
    fun flat(): List<Op> = buildList { fun walk(ops: List<Op>) { ops.forEach { o -> add(o); when (o) { is Clip -> walk(o.ops); is Faded -> walk(o.ops); is Group -> walk(o.ops); else -> Unit } } }; walk(ops) }

    /** These marks painted with [ink], moved by ([dx], [dy]). */
    fun paint(ink: Ink, faces: Map<Weight, Face>, dx: Float = 0f, dy: Float = 0f) {
        fun go(ops: List<Op>) {
            ops.forEach { o ->
                when (o) {
                    is FillRect -> ink.fillRect(o.x + dx, o.top + dy, o.w, o.h, o.gray)
                    is StrokeRect -> ink.strokeRect(o.x + dx, o.top + dy, o.w, o.h, o.gray, o.line, o.dash)
                    is Line -> ink.line(o.x1 + dx, o.top1 + dy, o.x2 + dx, o.top2 + dy, o.gray, o.width, o.dash)
                    is Fill -> ink.fill(o.shape.moved(dx, dy), o.gray)
                    is Stroke -> ink.stroke(o.shape.moved(dx, dy), o.gray, o.width, o.dash, o.round)
                    is Text -> ink.text(faces.getValue(o.weight), o.size, o.x + dx, o.baseline + dy, o.text, o.gray, o.tracking)
                    is Card -> ink.card(o.name, o.x + dx, o.top + dy, o.w, o.h)
                    is Artwork -> ink.artwork(o.name, o.x + dx, o.top + dy, o.w, o.h)
                    is Back -> ink.back(o.x + dx, o.top + dy, o.w, o.h)
                    is FillRgb -> ink.fillRgb(o.x + dx, o.top + dy, o.w, o.h, o.rgb)
                    is Paint -> ink.paint(o.x + dx, o.top + dy, o.w, o.h, o.role)
                    is Group -> ink.group(o.kind) { go(o.ops) }
                    is Clip -> ink.clip(o.x + dx, o.top + dy, o.w, o.h) { go(o.ops) }
                    is Faded -> ink.faded(o.alpha) { go(o.ops) }
                    is Tag -> ink.tag(o.tag, o.x + dx, o.top + dy, o.w, o.h)
                }
            }
        }
        go(ops)
    }
}

/** Records marks instead of painting them: the [Drawing] a picture becomes. */
class RecordingInk : Ink {
    private val stack = ArrayDeque<MutableList<Drawing.Op>>().apply { addLast(mutableListOf()) }
    private val ops get() = stack.last()

    fun drawing(width: Float, height: Float) = Drawing(width, height, stack.first().toList())

    override fun fillRect(x: Float, top: Float, w: Float, h: Float, gray: Float) { ops += Drawing.FillRect(x, top, w, h, gray) }
    override fun strokeRect(x: Float, top: Float, w: Float, h: Float, gray: Float, line: Float, dash: Float?) { ops += Drawing.StrokeRect(x, top, w, h, gray, line, dash) }
    override fun line(x1: Float, top1: Float, x2: Float, top2: Float, gray: Float, width: Float, dash: Float?) { ops += Drawing.Line(x1, top1, x2, top2, gray, width, dash) }
    override fun fill(shape: Shape, gray: Float) { ops += Drawing.Fill(shape, gray) }
    override fun stroke(shape: Shape, gray: Float, width: Float, dash: Float?, round: Boolean) { ops += Drawing.Stroke(shape, gray, width, dash, round) }
    override fun text(face: Face, size: Float, x: Float, baseline: Float, text: String, gray: Float, tracking: Float) {
        if (text.isNotEmpty()) ops += Drawing.Text(face.weight, size, x, baseline, Face.normal(text), gray, tracking)
    }
    override fun card(name: String, x: Float, top: Float, w: Float, h: Float) { ops += Drawing.Card(name, x, top, w, h) }
    override fun artwork(name: String, x: Float, top: Float, w: Float, h: Float) { ops += Drawing.Artwork(name, x, top, w, h) }
    override fun back(x: Float, top: Float, w: Float, h: Float) { ops += Drawing.Back(x, top, w, h) }
    override fun fillRgb(x: Float, top: Float, w: Float, h: Float, rgb: Int) { ops += Drawing.FillRgb(x, top, w, h, rgb) }
    override fun paint(x: Float, top: Float, w: Float, h: Float, role: String) { ops += Drawing.Paint(x, top, w, h, role) }
    override fun group(kind: String, draw: () -> Unit) {
        stack.addLast(mutableListOf())
        draw()
        val inner = stack.removeLast()
        ops += Drawing.Group(kind, inner)
    }
    override fun clip(x: Float, top: Float, w: Float, h: Float, draw: () -> Unit) {
        stack.addLast(mutableListOf())
        draw()
        val inner = stack.removeLast()
        ops += Drawing.Clip(x, top, w, h, inner)
    }
    override fun faded(alpha: Float, draw: () -> Unit) {
        stack.addLast(mutableListOf())
        draw()
        val inner = stack.removeLast()
        ops += Drawing.Faded(alpha, inner)
    }
    override fun tag(tag: String, x: Float, top: Float, w: Float, h: Float) { ops += Drawing.Tag(tag, x, top, w, h) }
}
