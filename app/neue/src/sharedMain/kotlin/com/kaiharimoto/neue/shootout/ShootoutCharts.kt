package com.kaiharimoto.neue.shootout

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.shootout.model.Estimate
import com.kaiharimoto.mastertool.core.shootout.teach.Range
import com.kaiharimoto.neue.theme.Nu

/*
 * Shootout's charts, named content (NEUE-UI §12; the lead's ruling, 2026-12-08). This file draws only these: the rule at
 * zero or at the base rate; an estimate's square with its 80 % range thick and its 95 % range thin; the turn's draw as a
 * hollow square on its 95 % range; and the agreement bar's two ranges and the person's bar. They are drawn in ink, quiet and
 * paper. The presses on a plot, and every word round it, belong to the views.
 */

/** The plot's rule at zero, the whole height of the cell — rows stack into one column, so it never breaks. */
private fun DrawScope.zeroRule(axis: Axis, zero: Color) {
    val x = axis.x(0.0) * size.width
    drawLine(zero, Offset(x, 0f), Offset(x, size.height), 1.dp.toPx())
}

/**
 * One cell of the plot, behind [PlotCell]'s two halves: the rule at zero, [open] (the opening hand: a filled square, the
 * 80 % range thick, the 95 % thin) and [drawn] (as the turn's draw: a hollow square on its 95 % range) below it.
 */
internal fun DrawScope.drawPlotCell(axis: Axis, open: Estimate?, drawn: Estimate?, ink: Color, quiet: Color, paper: Color) {
    zeroRule(axis, quiet)
    val w = size.width
    val d = 7.dp.toPx()
    open?.let { e ->
        val y = if (drawn != null) size.height * 0.36f else size.height / 2
        drawLine(quiet, Offset(axis.x(e.range95.start) * w, y), Offset(axis.x(e.range95.endInclusive) * w, y), 1.dp.toPx())
        drawLine(ink, Offset(axis.x(e.range80.start) * w, y), Offset(axis.x(e.range80.endInclusive) * w, y), 3.dp.toPx())
        drawRect(ink, Offset(axis.x(e.value) * w - d / 2, y - d / 2), Size(d, d))
    }
    drawn?.let { e ->
        val y = if (open != null) size.height * 0.74f else size.height / 2
        drawLine(quiet, Offset(axis.x(e.range95.start) * w, y), Offset(axis.x(e.range95.endInclusive) * w, y), 1.dp.toPx())
        val at = Offset(axis.x(e.value) * w - d / 2, y - d / 2)
        drawRect(paper, at, Size(d, d))
        drawRect(ink, at, Size(d, d), style = Stroke(1.5.dp.toPx()))
    }
}

/**
 * A win rate on 0–100 %, as the shared axis draws a card (`ShootoutAxis.kt`): a chart's marks, data drawn for reading
 * (NEUE-UI §6.19), in the two inks words have — the tick at 50 and the 95 % range thin and quiet, the 80 % thick in ink,
 * the value a square. The faint rule across was a wash and is gone: the cell's width is the 0 to 100.
 */
@Composable
internal fun RateBar(e: Estimate, modifier: Modifier) = RangeBar(e, 50.0, modifier)

/**
 * A rate on 0–100 % with its situation's [base] as a tick, as the shared axis draws a card (`ShootoutAxis.kt`): a chart's
 * marks (NEUE-UI §6.19) in the two inks words have — the tick and the 95 % range thin and quiet, the 80 % thick in ink, the
 * value a square. The faint rule across was a wash and is gone.
 */
@Composable
internal fun RangeBar(e: Estimate, base: Double, modifier: Modifier) {
    val c = Nu.colors
    Box(
        modifier.drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = (v / 100).coerceIn(0.0, 1.0).toFloat() * w
            drawLine(c.quiet, Offset(x(base), 0f), Offset(x(base), size.height), 1.dp.toPx())
            drawLine(c.quiet, Offset(x(e.range95.start), mid), Offset(x(e.range95.endInclusive), mid), 1.dp.toPx())
            drawLine(c.ink, Offset(x(e.range80.start), mid), Offset(x(e.range80.endInclusive), mid), 3.dp.toPx())
            val d = 6.dp.toPx()
            drawRect(c.ink, Offset(x(e.value) - d / 2, mid - d / 2), Size(d, d))
        },
    )
}

/**
 * Agreement, a chart's marks (NEUE-UI §6.19), as the shared axis draws a card: 50% to 100% across (the scale's head names
 * both ends and the bar's tick); the range thin and quiet, the range on the hands Ai was sure of thick in ink, the person's
 * bar a tick that the thick range's left end must clear. The faint rule across was a wash and is gone.
 */
@Composable
internal fun AgreementBar(all: Range, sure: Range, bar: Double) {
    val c = Nu.colors
    Box(
        Modifier.fillMaxWidth().height(14.dp).drawBehind {
            val w = size.width
            val mid = size.height / 2
            fun x(v: Double) = (((v - 0.5) / 0.5).coerceIn(0.0, 1.0) * w).toFloat()
            drawLine(c.quiet, Offset(x(all.lower), mid), Offset(x(all.upper), mid), 1.dp.toPx())
            if (sure.upper > sure.lower) drawLine(c.ink, Offset(x(sure.lower), mid), Offset(x(sure.upper), mid), 3.dp.toPx())
            val b = x(bar)
            drawRect(c.ink, Offset(b - 0.5.dp.toPx(), 0f), Size(1.dp.toPx(), size.height))
        },
    )
}
