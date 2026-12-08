package com.kaiharimoto.neue.mapper

import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import kotlin.math.sqrt

/*
 * The Mapper's charts (NEUE-UI §6.19, the lead's ruling of 2026-12-08): data drawn for reading, in ink, named in
 * NeueUiLawTest for their lines and squares alone. The words round them (axes' figures, keys, choices) stay in the pages.
 */

/** A point of the board map: [count] boards at ([x], [y]), [unbeaten] when one of them is. */
internal class PlotPoint(val x: Int, val y: Int, val count: Int, val unbeaten: Boolean)

/**
 * The map's squares on a grid of whole numbers to [maxX] × [maxY]: larger where more boards share a point (against [most]),
 * filled where one is unbeaten, outlined otherwise, ringed where the chosen board stands ([at]).
 */
internal fun DrawScope.drawBoardPoints(points: List<PlotPoint>, maxX: Int, maxY: Int, most: Int, at: Pair<Int, Int>?, ink: Color) {
    val cw = size.width / (maxX + 1)
    val ch = size.height / (maxY + 1)
    points.forEach { p ->
        val side = (8.dp.toPx() + 18.dp.toPx() * sqrt(p.count.toFloat() / most)).coerceAtMost(minOf(cw, ch) * 0.8f)
        val center = Offset(cw * (p.x + 0.5f), size.height - ch * (p.y + 0.5f))
        val tl = center - Offset(side / 2, side / 2)
        if (p.unbeaten) drawRect(ink, tl, Size(side, side)) else drawRect(ink, tl, Size(side, side), style = Stroke(1.dp.toPx()))
        if (p.x to p.y == at) drawRect(ink, tl - Offset(4.dp.toPx(), 4.dp.toPx()), Size(side + 8.dp.toPx(), side + 8.dp.toPx()), style = Stroke(2.dp.toPx()))
    }
}

/**
 * The training curves over steps 0 to [last], values [lo] to [hi]: the loss ([steps], step to value) as a line, a square a
 * step while there are too few for one, and the held-out objective ([evals]) as open squares.
 */
internal fun DrawScope.drawTrainingCurves(steps: List<Pair<Int, Double>>, evals: List<Pair<Int, Double>>, lo: Double, hi: Double, last: Int, ink: Color, paper: Color) {
    fun x(step: Int) = size.width * step / last
    fun y(v: Double) = (size.height * (1 - (v - lo) / (hi - lo).coerceAtLeast(1e-9))).toFloat()
    if (steps.size >= 2) {
        val path = Path()
        steps.forEachIndexed { i, (s, v) -> if (i == 0) path.moveTo(x(s), y(v)) else path.lineTo(x(s), y(v)) }
        drawPath(path, ink, style = Stroke(1.5.dp.toPx()))
    } else {
        steps.forEach { (s, v) -> drawRect(ink, Offset(x(s) - 2.dp.toPx(), y(v) - 2.dp.toPx()), Size(4.dp.toPx(), 4.dp.toPx())) }
    }
    val side = 7.dp.toPx()
    evals.forEach { (s, v) ->
        val tl = Offset(x(s) - side / 2, y(v) - side / 2)
        drawRect(paper, tl, Size(side, side))
        drawRect(ink, tl, Size(side, side), style = Stroke(1.5.dp.toPx()))
    }
}
