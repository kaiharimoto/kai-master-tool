package com.kaiharimoto.neue.ai

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.SessionReport
import com.kaiharimoto.mastertool.core.duel.mapper.train.Elo
import com.kaiharimoto.mastertool.core.duel.search.ladder.LadderRating
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.ink12
import com.kaiharimoto.neue.theme.ink25

/*
 * The charts of Ai's scores, named content (NEUE-UI §6.19, §12; the lead's ruling, 2026-12-08). This file draws only these:
 * Test scores' puzzle scale (a 1px ink track, a tick at each mark, the score a 6px ink square), the ladder's bar (an ink25
 * track, a quiet tick at 1,000, the rating's range in 2px ink and its 6px square), and the living doc's session bars (ink,
 * quiet and ink25 bars on an ink baseline with ink12 rules at half and full) with their legend's swatches. Every word round
 * them is the dialogs' (`TrustDialog.kt`, `LivingDoc.kt`).
 */

/** The puzzles' scale: a 1px ink track from 0 to [n], a tick at each of [marks], and [score] a 6px ink square on it. */
@Composable
internal fun PuzzleTrack(marks: List<Int>, n: Int, score: Int?, modifier: Modifier) {
    val c = Nu.colors
    Canvas(modifier) {
        val y = size.height / 2
        drawLine(c.ink, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
        marks.forEach { v ->
            val tx = (size.width * v / n).coerceIn(0.5f, size.width - 0.5f)
            drawLine(c.ink, Offset(tx, y - 4.dp.toPx()), Offset(tx, y + 4.dp.toPx()), 1.dp.toPx())
        }
        if (score != null) {
            val s = 6.dp.toPx()
            val sx = (size.width * score / n).coerceIn(s / 2, size.width - s / 2)
            drawRect(c.ink, Offset(sx - s / 2, y - s / 2), Size(s, s))
        }
    }
}

/** One rating on the shared axis [lo]–[hi]: a 1px track, its range in 2px ink, a 6px square at the rating, 1,000 ticked. */
@Composable
internal fun LadderBar(r: LadderRating, lo: Double, hi: Double, modifier: Modifier) {
    val c = Nu.colors
    Canvas(modifier.height(12.dp)) {
        val y = size.height / 2
        fun x(v: Double) = (size.width * ((v - lo) / (hi - lo))).toFloat().coerceIn(0f, size.width)
        drawLine(c.ink25, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
        val base = x(Elo.BASE)
        drawLine(c.quiet, Offset(base, y - 5.dp.toPx()), Offset(base, y + 5.dp.toPx()), 1.dp.toPx())
        drawLine(c.ink, Offset(x(r.low), y), Offset(x(r.high), y), 2.dp.toPx())
        val s = 6.dp.toPx()
        val sx = x(r.elo).coerceIn(s / 2, size.width - s / 2)
        drawRect(c.ink, Offset(sx - s / 2, y - s / 2), Size(s, s))
    }
}

/** The three scores' fills, in the legend's order: understanding, playing it, the mirror match. */
private fun historyFills(c: NuColors): List<Color> = listOf(c.ink, c.quiet, c.ink25)

/** The scores session by session: three bars a session on an ink baseline, ink12 rules at half and full. */
@Composable
internal fun HistoryMarks(reports: List<SessionReport>, modifier: Modifier) {
    val c = Nu.colors
    val fills = historyFills(c)
    Canvas(modifier) {
        val slot = size.width / reports.size
        val bar = minOf(14.dp.toPx(), (slot - 16.dp.toPx()) / 3)
        listOf(0f, 0.5f, 1f).forEach { v ->
            val y = size.height * (1 - v)
            drawLine(if (v == 0f) c.ink else c.ink12, Offset(0f, y), Offset(size.width, y), 1.dp.toPx())
        }
        reports.forEachIndexed { i, r ->
            val x0 = i * slot + (slot - 3 * bar - 4.dp.toPx()) / 2
            listOf(r.understanding, r.playing, r.mirror).forEachIndexed { k, v ->
                val hgt = size.height * v / 100f
                drawRect(fills[k], Offset(x0 + k * (bar + 2.dp.toPx()), size.height - hgt), Size(bar, hgt))
            }
        }
    }
}

/** The legend's swatch for score [k], filled as its bars are. */
@Composable
internal fun HistorySwatch(k: Int) {
    Box(Modifier.size(8.dp).background(historyFills(Nu.colors)[k]))
}
