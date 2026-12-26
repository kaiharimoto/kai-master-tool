package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.graphics.vector.toPath
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextLayoutResult
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import coil3.compose.AsyncImage
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.ai.report.book.GuideCardIndex
import com.kaiharimoto.mastertool.core.ai.report.book.Pen
import com.kaiharimoto.mastertool.core.ai.report.book.Shape
import com.kaiharimoto.mastertool.core.ai.report.book.Weight
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardArt
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.neue.cards.ClassicCardBack
import com.kaiharimoto.neue.cards.Foils
import com.kaiharimoto.neue.cards.LocalArtSource
import com.kaiharimoto.neue.cards.LocalArts
import com.kaiharimoto.neue.cards.LocalCustomPictures
import com.kaiharimoto.neue.cards.NeueCard
import com.kaiharimoto.neue.cards.artData
import com.kaiharimoto.neue.cursor.cursorPointer
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.muClickable
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors

/** A link's 24 × 17 monochrome artwork, shared with the exported guide. */
@Composable
internal fun GuideLinkMark(mark: String, modifier: Modifier) {
    val ink = Nu.colors.ink
    val path = remember(mark) { addPathNodes(mark).toPath().apply { fillType = PathFillType.EvenOdd } }
    Canvas(modifier) {
        scale(size.width / 24f, size.height / 17f, pivot = Offset.Zero) { drawPath(path, ink) }
    }
}

/**
 * A guide's picture painted in the app (1.0.67): the same [Drawing] the PDF places on its pages,
 * laid out once in core. Its marks are painted on canvases in ink — grey levels read between the
 * theme's ink and paper, so the picture turns with the theme — and its cards are real cards, in the
 * artwork the person chose. The marks are kept in their order: a run of marks is a canvas, a run of
 * cards a layer over it, so a set card's veil still lies over its art.
 *
 * [z] is how many dp a point is. Its tags are places to touch: [onTag] hears which. A card that
 * moves between two pictures ([from], where each card was, and [t], how far it has come) slides
 * from its old place to its new one; the marks that are new fade in with it.
 */
@Composable
internal fun DrawingView(
    drawing: Drawing,
    z: Float,
    cards: (String) -> Card?,
    modifier: Modifier = Modifier,
    onTag: ((String) -> Unit)? = null,
    from: Map<String, Rect>? = null,
    t: () -> Float = { 1f },
    overlay: (DrawScope.(scale: Float) -> Unit)? = null,
) {
    val c = Nu.colors
    val fonts = rememberGuideFamily()
    val measurer = rememberTextMeasurer(cacheSize = 128)
    val layers = remember(drawing) { layers(drawing) }
    val refs = LocalGuideReferences.current
    val units = LocalDensity.current
    val density = units.density
    val tags = remember(drawing, refs, fonts, density, z, measurer, onTag != null) {
        val placed = drawing.tags()
        val words = if (refs == null || onTag == null) emptyList() else {
            val scale = density * z
            guideWordTargets(layers, placed, refs.index) { o, start, end ->
                // Exactly the same shaping as the canvas, including kerning and the reader's fixed type scale.
                val layout = textLayout(o, scale, density, fonts, measurer)
                val first = layout.getBoundingBox(start)
                val last = layout.getBoundingBox(end - 1)
                Rect(
                    o.x + minOf(first.left, last.left) / scale,
                    o.baseline + (first.top - layout.firstBaseline) / scale,
                    o.x + maxOf(first.right, last.right) / scale,
                    o.baseline + (first.bottom - layout.firstBaseline) / scale,
                )
            }
        }
        (placed + words).sortedByDescending { it.w * it.h }
    }
    Box(modifier.size((drawing.width * z).dp, (drawing.height * z).dp)) {
        layers.forEachIndexed { k, layer ->
            when (layer) {
                is Layer.Marks -> {
                    // The marks after the first cards are what changed with them: they fade in as the cards land.
                    val fades = from != null && k > 0
                    Canvas(Modifier.fillMaxSize().graphicsLayer { if (fades) alpha = t() }) {
                        val s = z * density
                        layer.marks.forEach { m -> paint(m, s, c, fonts, measurer, this) }
                    }
                }
                is Layer.Tiles -> layer.tiles.forEach { tile -> Tile(tile, z, cards, from, t) }
            }
        }
        if (overlay != null) Canvas(Modifier.fillMaxSize()) { overlay(z * density) }
        if (onTag != null) {
            tags.forEach { tag ->
                val kind = tag.tag.substringBefore(':')
                val area = units.tileBounds(tag.x, tag.top, tag.w, tag.h, z)
                val topic = remember(refs, tag.tag) { refs?.topic(tag.tag) }
                if (refs != null && topic != null) {
                    GuideTarget(area, refs, topic)
                } else {
                    Box(
                        area.cursorPointer(caption = when (kind) {
                            "card" -> "Open"
                            "check" -> "Tick"
                            else -> "Show"
                        }).muClickable { onTag(tag.tag) },
                    )
                }
            }
        }
    }
}

/**
 * A wrapped name is still one reference. Match the paper's words in reading order, then project each match
 * back onto its own runs. Existing chapter links, cross-references and explicit card targets keep priority.
 */
internal fun guideWordTargets(
    layers: List<Layer>, placed: List<Drawing.Tag>, index: GuideCardIndex,
    bounds: (Drawing.Text, Int, Int) -> Rect,
): List<Drawing.Tag> = buildList {
    val text = StringBuilder()
    val runs = mutableListOf<Pair<Int, Mark>>()
    var last: Drawing.Text? = null
    for (layer in layers) if (layer is Layer.Marks) for (mark in layer.marks) {
        val op = mark.op as? Drawing.Text ?: continue
        if (op.text.isBlank() || mark.alpha <= 0f) continue
        val prev = last
        if (prev != null) {
            val dy = op.baseline - prev.baseline
            val continuous = op.size == prev.size && dy in 0f..(op.size * 2f) &&
                (dy > 0f || op.x > prev.x)
            text.append(if (continuous) ' ' else '\n')
        }
        runs += text.length to mark
        text.append(op.text)
        last = op
    }
    val fixed = placed.filter { it.tag.startsWith("chapter:") || it.tag.startsWith("link:") || it.tag.startsWith("card:") }
    var i = 0
    for (match in index.matches(text.toString())) {
        while (i + 1 < runs.size && runs[i + 1].first <= match.start) i++
        var j = i
        while (j < runs.size && runs[j].first < match.end) {
            val (offset, mark) = runs[j++]
            val op = mark.op as Drawing.Text
            val a = maxOf(match.start - offset, 0)
            val b = minOf(match.end - offset, op.text.length)
            if (a >= b) continue
            val area = bounds(op, a, b)
            val rect = mark.clip?.intersect(area) ?: area
            if (rect.isEmpty || fixed.any { rect.center.x in it.x..(it.x + it.w) && rect.center.y in it.top..(it.top + it.h) }) continue
            add(Drawing.Tag("entry:" + match.cardId, rect.left, rect.top, rect.width, rect.height))
        }
    }
}

/** A drawing's marks in order, as runs: marks to paint, cards to place. */
internal sealed interface Layer {
    class Marks(val marks: List<Mark>) : Layer
    class Tiles(val tiles: List<Tile>) : Layer
}

/** One mark, flattened out of its groups: the alpha of the faded groups round it, the clip of its clips. */
internal class Mark(val op: Drawing.Op, val alpha: Float, val clip: Rect?)

/** A card or an artwork, [id] its name and which copy of it in the picture: what an animation follows. */
internal class Tile(val op: Drawing.Op, val id: String, val alpha: Float, val clip: Rect?)

internal fun layers(d: Drawing): List<Layer> {
    val out = mutableListOf<Layer>()
    val marks = mutableListOf<Mark>()
    val tiles = mutableListOf<Tile>()
    val seen = HashMap<String, Int>()
    fun flushMarks() { if (marks.isNotEmpty()) { out += Layer.Marks(marks.toList()); marks.clear() } }
    fun flushTiles() { if (tiles.isNotEmpty()) { out += Layer.Tiles(tiles.toList()); tiles.clear() } }
    fun walk(ops: List<Drawing.Op>, alpha: Float, clip: Rect?) {
        ops.forEach { o ->
            when (o) {
                is Drawing.Card, is Drawing.Artwork, is Drawing.Back -> {
                    flushMarks()
                    val name = when (o) {
                        is Drawing.Card -> o.name
                        is Drawing.Artwork -> o.name
                        else -> "\u0000back"
                    }
                    val n = seen.getOrElse(name) { 0 }
                    seen[name] = n + 1
                    tiles += Tile(o, "$name#$n", alpha, clip)
                }
                is Drawing.Faded -> walk(o.ops, alpha * o.alpha, clip)
                is Drawing.Clip -> {
                    val r = Rect(o.x, o.top, o.x + o.w, o.top + o.h)
                    walk(o.ops, alpha, clip?.intersect(r) ?: r)
                }
                is Drawing.Tag -> Unit
                // A group is what it holds: a card, a mark, the engine's edges (§5).
                is Drawing.Group -> walk(o.ops, alpha, clip)
                else -> {
                    flushTiles()
                    marks += Mark(o, alpha, clip)
                }
            }
        }
    }
    walk(d.ops, 1f, null)
    flushMarks()
    flushTiles()
    return out
}

/** Where each card of [d] is, by its id, in points: what the next picture's cards slide from. */
internal fun cardPlaces(d: Drawing): Map<String, Rect> = buildMap {
    layers(d).filterIsInstance<Layer.Tiles>().flatMap { it.tiles }.forEach { t ->
        val o = t.op
        if (o is Drawing.Card) put(t.id, Rect(o.x, o.top, o.x + o.w, o.top + o.h))
    }
}

/** Neighbouring cards share a rounded edge. Rounding their sizes separately leaves one-pixel seams. */
private fun Density.tileBounds(x: Float, top: Float, w: Float, h: Float, z: Float): Modifier {
    val left = (x * z).dp
    val y = (top * z).dp
    val width = ((x + w) * z).dp.roundToPx() - left.roundToPx()
    val height = ((top + h) * z).dp.roundToPx() - y.roundToPx()
    return Modifier.offset(left, y).size(width.toDp(), height.toDp())
}

@Composable
private fun Tile(tile: Tile, z: Float, cards: (String) -> Card?, from: Map<String, Rect>?, t: () -> Float) {
    when (val o = tile.op) {
        is Drawing.Card -> {
            val card = remember(o.name, cards) { cards(o.name) }
            val was = from?.get(tile.id)
            val fresh = from != null && was == null
            val clip = tile.clip
            val inner: @Composable () -> Unit = {
                Box(
                    LocalDensity.current.tileBounds(o.x, o.top, o.w, o.h, z)
                        .graphicsLayer {
                            val p = t()
                            if (was != null && p < 1f) {
                                translationX = (was.left - o.x) * z * density * (1 - p)
                                translationY = (was.top - o.top) * z * density * (1 - p)
                            }
                            alpha = tile.alpha * if (fresh) p else 1f
                            if (fresh) translationY = 10f * density * (1 - p)
                        },
                ) {
                    if (card != null) {
                        NeueCard(card, Modifier.fillMaxSize(), foil = "off")
                    } else {
                        // A card the pool does not know: its name in its place, quiet, no wash.
                        Box(Modifier.fillMaxSize().padding(2.dp)) { Words(o.name, quiet = true, maxLines = 5) }
                    }
                }
            }
            if (clip != null) {
                Box(Modifier.offset((clip.left * z).dp, (clip.top * z).dp).size((clip.width * z).dp, (clip.height * z).dp).clipToBounds()) {
                    Box(Modifier.offset((-clip.left * z).dp, (-clip.top * z).dp)) { inner() }
                }
            } else {
                inner()
            }
        }
        is Drawing.Artwork -> Box(
            Modifier.offset((o.x * z).dp, (o.top * z).dp).size((o.w * z).dp, (o.h * z).dp).clipToBounds().graphicsLayer { alpha = tile.alpha },
        ) { Artwork(o.name, o.w * z, o.h * z, cards) }
        // kai's card back, as the Duel table draws a set card (2026-12): over the card's art at the alpha its group gives it.
        is Drawing.Back -> {
            val clip = tile.clip
            val back: @Composable () -> Unit = {
                Box(Modifier.offset((o.x * z).dp, (o.top * z).dp).size((o.w * z).dp, (o.h * z).dp).graphicsLayer { alpha = tile.alpha }) {
                    ClassicCardBack(Modifier.fillMaxSize(), foil = Foils.OFF)
                }
            }
            if (clip != null) {
                Box(Modifier.offset((clip.left * z).dp, (clip.top * z).dp).size((clip.width * z).dp, (clip.height * z).dp).clipToBounds()) {
                    Box(Modifier.offset((-clip.left * z).dp, (-clip.top * z).dp)) { back() }
                }
            } else {
                back()
            }
        }
        else -> Unit
    }
}

/** A card's art alone, cut from its frame and cropped to cover a box [w] by [h] dp. */
@Composable
internal fun Artwork(name: String, w: Float, h: Float, cards: (String) -> Card?) {
    val card = remember(name, cards) { cards(name) }
    if (card == null) {
        // Art the pool does not have: its room kept as space.
        Box(Modifier.size(w.dp, h.dp))
        return
    }
    val box = Pen.coverArt(0f, 0f, w, h)
    Box(Modifier.size(w.dp, h.dp).clipToBounds()) {
        // The picture itself, not a whole NeueCard: the art library's original when it has one, else the card's own image
        // (the small render for a small box), placed so its art window covers the box.
        // The artwork the person chose for the card, or their own picture, as NeueCard draws it.
        val choice = LocalArts.current[card.id.value]
        val custom = LocalCustomPictures.current
        val drawn = remember(card, choice, custom?.version) { custom?.drawn(card, choice) ?: CardArt.show(card, choice?.let(::CardId)) }
        val library = LocalArtSource.current
        val model = remember(drawn, library, w, library?.version) {
            artData(library?.fileFor(drawn.id.value) ?: if (w <= 60f) (drawn.imageUrlSmall ?: drawn.imageUrl) else (drawn.imageUrl ?: drawn.imageUrlSmall))
        }
        Box(
            Modifier.layout { m, _ ->
                val p = m.measure(Constraints.fixed(box[2].dp.roundToPx(), box[3].dp.roundToPx()))
                layout(w.dp.roundToPx(), h.dp.roundToPx()) { p.place(box[0].dp.roundToPx(), box[1].dp.roundToPx()) }
            },
        ) {
            AsyncImage(model = model, contentDescription = card.name, contentScale = ContentScale.FillBounds, filterQuality = FilterQuality.High, modifier = Modifier.fillMaxSize())
        }
    }
}

/** A grey level, 0 ink to 1 paper, in the theme's own ink and paper. */
internal fun NuColors.gray(g: Float, alpha: Float = 1f): Color = lerp(ink, paper, g.coerceIn(0f, 1f)).let { if (alpha < 1f) it.copy(alpha = it.alpha * alpha) else it }

private fun paint(m: Mark, s: Float, c: NuColors, fonts: FontFamily, measurer: TextMeasurer, scope: DrawScope) {
    val clip = m.clip
    if (clip != null) {
        scope.clipRect(clip.left * s, clip.top * s, clip.right * s, clip.bottom * s) { mark(m, s, c, fonts, measurer, this) }
    } else {
        mark(m, s, c, fonts, measurer, scope)
    }
}

private fun mark(m: Mark, s: Float, c: NuColors, fonts: FontFamily, measurer: TextMeasurer, d: DrawScope) {
    val a = m.alpha
    when (val o = m.op) {
        is Drawing.FillRect -> d.drawRect(c.gray(o.gray, a), Offset(o.x * s, o.top * s), Size(o.w * s, o.h * s))
        is Drawing.StrokeRect -> d.drawRect(
            c.gray(o.gray, a), Offset(o.x * s, o.top * s), Size(o.w * s, o.h * s),
            style = Stroke(o.line * s, pathEffect = o.dash?.let { PathEffect.dashPathEffect(floatArrayOf(it * s, it * s)) }),
        )
        is Drawing.Line -> d.drawLine(
            c.gray(o.gray, a), Offset(o.x1 * s, o.top1 * s), Offset(o.x2 * s, o.top2 * s), o.width * s,
            pathEffect = o.dash?.let { PathEffect.dashPathEffect(floatArrayOf(it * s, it * s)) },
        )
        is Drawing.Fill -> d.drawPath(path(o.shape, s), c.gray(o.gray, a))
        is Drawing.Stroke -> d.drawPath(
            path(o.shape, s), c.gray(o.gray, a),
            style = Stroke(
                o.width * s,
                cap = if (o.round) StrokeCap.Round else StrokeCap.Butt,
                join = if (o.round) StrokeJoin.Round else StrokeJoin.Miter,
                pathEffect = o.dash?.let { PathEffect.dashPathEffect(floatArrayOf(it * s, it * s)) },
            ),
        )
        is Drawing.Text -> text(o, s, c.gray(o.gray, a), fonts, measurer, d)
        is Drawing.FillRgb -> d.drawRect(GuideInk.band(o.rgb).copy(alpha = a), Offset(o.x * s, o.top * s), Size(o.w * s, o.h * s))
        is Drawing.Paint -> d.drawRect(GuideInk.paint(o.role, c.paper.luminance() < 0.5f).copy(alpha = a), Offset(o.x * s, o.top * s), Size(o.w * s, o.h * s))
        else -> Unit
    }
}

private fun path(shape: Shape, s: Float): Path = Path().apply {
    shape.segs.forEach { g ->
        when (g) {
            is Shape.Move -> moveTo(g.x * s, g.y * s)
            is Shape.To -> lineTo(g.x * s, g.y * s)
            is Shape.Curve -> cubicTo(g.x1 * s, g.y1 * s, g.x2 * s, g.y2 * s, g.x * s, g.y * s)
            Shape.Close -> close()
        }
    }
}

/**
 * Words set as the PDF sets them, in Instrument Sans Regular or Medium (§10) — its figures tabular by default — and never at
 * the system's text scale, since the picture was measured without it.
 */
private fun text(o: Drawing.Text, s: Float, color: Color, fonts: FontFamily, measurer: TextMeasurer, d: DrawScope) {
    val layout = textLayout(o, s, d.density, fonts, measurer)
    d.drawText(layout, color, Offset(o.x * s, o.baseline * s - layout.firstBaseline))
}

private fun textLayout(o: Drawing.Text, s: Float, pixels: Float, fonts: FontFamily, measurer: TextMeasurer): TextLayoutResult {
    val density = Density(pixels, 1f)
    val style = with(density) {
        TextStyle(
            fontFamily = fonts,
            fontWeight = when (o.weight) {
                Weight.BOLD, Weight.MEDIUM -> FontWeight.Medium
                else -> FontWeight.Normal
            },
            fontSize = (o.size * s).toSp(),
            letterSpacing = (o.tracking * s).toSp(),
        )
    }
    return measurer.measure(o.text, style, softWrap = false, maxLines = 1, density = density)
}

