package com.kaiharimoto.neue.art

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp

/*
 * The crop box over a picture, named content (NEUE-UI §12; the lead's ruling, 2026-12-08). This file draws only these: paper
 * at 72 % over the picture outside the box, the box's 2px ink edge with a 1px paper line inside it, and its four corner
 * handles (ink squares with paper hearts), so the box reads over any art. The dialog's words and presses are
 * `ArtCropDialog.kt`'s.
 */

/** The crop box from ([x0], [y0]) to ([x1], [y1]) in the view, its corner handles [handle] px square. */
internal fun DrawScope.drawCropMarks(x0: Float, y0: Float, x1: Float, y1: Float, handle: Float, ink: Color, paper: Color) {
    val veil = paper.copy(alpha = 0.72f)
    drawRect(veil, Offset.Zero, Size(size.width, y0))
    drawRect(veil, Offset(0f, y1), Size(size.width, size.height - y1))
    drawRect(veil, Offset(0f, y0), Size(x0, y1 - y0))
    drawRect(veil, Offset(x1, y0), Size(size.width - x1, y1 - y0))
    val line = 2.dp.toPx()
    drawRect(ink, Offset(x0 - line / 2, y0 - line / 2), Size(x1 - x0 + line, y1 - y0 + line), style = Stroke(line))
    val inner = 1.dp.toPx()
    drawRect(paper, Offset(x0 + inner / 2 + line / 2, y0 + inner / 2 + line / 2), Size(x1 - x0 - inner - line, y1 - y0 - inner - line), style = Stroke(inner))
    listOf(x0 to y0, x1 to y0, x1 to y1, x0 to y1).forEach { (x, y) ->
        drawRect(ink, Offset(x - handle / 2, y - handle / 2), Size(handle, handle))
        drawRect(paper, Offset(x - handle / 2 + inner, y - handle / 2 + inner), Size(handle - 2 * inner, handle - 2 * inner))
    }
}
