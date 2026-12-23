package com.kaiharimoto.neue.present

import androidx.compose.foundation.border
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.present.edit.Guide
import com.kaiharimoto.mastertool.core.present.edit.Transform
import com.kaiharimoto.mastertool.core.present.stage.Box
import com.kaiharimoto.mastertool.core.present.stage.WebcamLayout
import com.kaiharimoto.neue.theme.Nu

/*
 * The editor's marks over a slide (NEUE-UI §12, as the duel's table has its own): a slide is content, and what the editor
 * draws on it to work it is a mark on a play surface, not chrome. Named in the law, this file alone, with what each may
 * draw; kai decides whether they stay (the coordinator, 2026-12-08), and until then they are drawn as they were:
 *
 * - the safe margin: a dashed ink line at 45 % over a paper line at 50 %, so it reads on a dark slide and a light one;
 * - a selected element's outline: 3 px of paper under 1.5 px of ink, turned with the element;
 * - the eight resize handles: paper squares with a 1.5 px ink edge (and the camera's, when it is picked);
 * - the turning handle: an ink stem from the top edge to a paper knob with an ink ring;
 * - the picked camera's frame: 3 px of paper under a dashed 1.5 px ink line;
 * - the snapping guides while something moves: 3 px of paper under 1 px of ink;
 * - the marquee being dragged: an ink wash at 8 % and a 1 px ink line;
 * - a slide's edge wherever it stands on the page ([slideEdge]): one 1 dp line, quiet, or ink for the slide in view.
 */

/** The two tokens the marks are drawn in, and the canvas's scale from slide units to pixels. */
internal class SlideMarks(val ink: Color, val paper: Color, val scale: Float) {
    val dash: PathEffect = PathEffect.dashPathEffect(floatArrayOf(6f, 6f))
}

/** The safe margin round the slide's own edge (R5). */
internal fun DrawScope.safeMargin(m: SlideMarks) {
    val safe = WebcamLayout.safe
    val s = m.scale
    drawRect(m.paper.copy(alpha = 0.5f), Offset(safe.x * s, safe.y * s), Size(safe.w * s, safe.h * s), style = Stroke(2.5f))
    drawRect(m.ink.copy(alpha = 0.45f), Offset(safe.x * s, safe.y * s), Size(safe.w * s, safe.h * s), style = Stroke(1f, pathEffect = m.dash))
}

/** A selected element's outline, turned with it. */
internal fun DrawScope.selectionOutline(m: SlideMarks, b: Box, rotation: Float) {
    val s = m.scale
    rotate(rotation, Offset(b.cx * s, b.cy * s)) {
        drawRect(m.paper, Offset(b.x * s - 1f, b.y * s - 1f), Size(b.w * s + 2f, b.h * s + 2f), style = Stroke(3f))
        drawRect(m.ink, Offset(b.x * s - 1f, b.y * s - 1f), Size(b.w * s + 2f, b.h * s + 2f), style = Stroke(1.5f))
    }
}

/** The eight resize handles of [b], turned by [rotation]. */
internal fun DrawScope.resizeHandles(m: SlideMarks, b: Box, rotation: Float) {
    val s = m.scale
    val hs = HANDLE
    for (handle in Transform.Handle.entries) {
        val (hx, hy) = Transform.handlePoint(b, rotation, handle)
        drawRect(m.paper, Offset(hx * s - hs / 2f, hy * s - hs / 2f), Size(hs, hs))
        drawRect(m.ink, Offset(hx * s - hs / 2f, hy * s - hs / 2f), Size(hs, hs), style = Stroke(1.5f))
    }
}

/** The same selection outline and four paper handles on the picture's resizable corners. */
internal fun DrawScope.pictureSelection(m: SlideMarks, x: Float, y: Float, r: Float, b: Float) {
    val dim = m.ink.copy(alpha = .52f)
    drawRect(dim, size = Size(size.width, y))
    drawRect(dim, Offset(0f, b), Size(size.width, size.height - b))
    drawRect(dim, Offset(0f, y), Size(x, b - y))
    drawRect(dim, Offset(r, y), Size(size.width - r, b - y))
    selectionOutline(m, Box(x, y, r - x, b - y), 0f)
    val half = 5.dp.toPx()
    val handle = Size(half * 2f, half * 2f)
    for (ox in listOf(x, r)) for (oy in listOf(y, b)) {
        val corner = Offset(ox - half, oy - half)
        drawRect(m.paper, corner, handle)
        drawRect(m.ink, corner, handle, style = Stroke(1.5f))
    }
}

/** The turning handle: a stem from the top edge's middle ([top]) to the knob ([knob]), both in slide units. */
internal fun DrawScope.turnHandle(m: SlideMarks, top: Pair<Float, Float>, knob: Pair<Float, Float>) {
    val s = m.scale
    val (tx, ty) = top
    val (rx, ry) = knob
    drawLine(m.ink, Offset(tx * s, ty * s), Offset(rx * s, ry * s), 1.5f)
    drawCircle(m.paper, 7f, Offset(rx * s, ry * s))
    drawCircle(m.ink, 7f, Offset(rx * s, ry * s), style = Stroke(1.5f))
}

/** The camera picked on this slide: framed and handled like an element, without the turn. */
internal fun DrawScope.cameraFrame(m: SlideMarks, z: Box) {
    val s = m.scale
    drawRect(m.paper, Offset(z.x * s - 1f, z.y * s - 1f), Size(z.w * s + 2f, z.h * s + 2f), style = Stroke(3f))
    drawRect(m.ink, Offset(z.x * s - 1f, z.y * s - 1f), Size(z.w * s + 2f, z.h * s + 2f), style = Stroke(1.5f, pathEffect = m.dash))
    resizeHandles(m, z, 0f)
}

/** The snapping guides while something moves. */
internal fun DrawScope.snapGuides(m: SlideMarks, guides: List<Guide>) {
    val s = m.scale
    for (g in guides) {
        val a = if (g.vertical) Offset(g.at * s, g.from * s) else Offset(g.from * s, g.at * s)
        val b = if (g.vertical) Offset(g.at * s, g.to * s) else Offset(g.to * s, g.at * s)
        drawLine(m.paper, a, b, 3f)
        drawLine(m.ink, a, b, 1f)
    }
}

/** The box being dragged to pick what it touches. */
internal fun DrawScope.marqueeBox(m: SlideMarks, box: Box) {
    val s = m.scale
    drawRect(m.ink.copy(alpha = 0.08f), Offset(box.x * s, box.y * s), Size(box.w * s, box.h * s))
    drawRect(m.ink, Offset(box.x * s, box.y * s), Size(box.w * s, box.h * s), style = Stroke(1f))
}

/**
 * A slide's edge wherever it stands on the page (the canvas, the list of slides, the presenter's two, the library, an
 * export's preview): a slide is content, and one of paper — the default look's — has no other edge on a page of paper.
 * One line, 1 dp, quiet, or ink for the slide in view and those picked ([chosen]).
 */
@Composable
internal fun Modifier.slideEdge(chosen: Boolean = false): Modifier = this.border(1.dp, if (chosen) Nu.colors.ink else Nu.colors.quiet)

/** A resize handle's side, in pixels. */
private const val HANDLE = 9f
