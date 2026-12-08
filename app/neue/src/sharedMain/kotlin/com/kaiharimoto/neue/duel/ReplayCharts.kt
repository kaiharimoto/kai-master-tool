package com.kaiharimoto.neue.duel

import androidx.compose.foundation.layout.Box
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.duel.DuelEntry
import com.kaiharimoto.mastertool.core.duel.coach.Mark
import com.kaiharimoto.mastertool.core.duel.coach.MisplayRate
import com.kaiharimoto.mastertool.core.duel.replay.Replays
import com.kaiharimoto.neue.theme.Nu

/*
 * The replay's charts, named content (NEUE-UI §6.19, §12; the lead's ruling, 2026-12-08). This file draws only these: the
 * timeline's baseline, a tick a step (ink once played, quiet after; a struck step shorter), the turn, phase and note marks,
 * the review's marks (a blunder a filled square, a mistake an open one, an inaccuracy a short bar) and where the replay
 * stands; and the misplays' monthly bar with its range and baseline. In ink and quiet. The presses on the timeline and every
 * word round the charts are `DuelReplay.kt`'s.
 */

/** The timeline of [e], [at] steps in: [refused] steps struck, [marks] the turns, phases and notes, [review]'s marks. */
internal fun DrawScope.drawTimeline(
    e: List<DuelEntry>,
    at: Int,
    refused: Set<Int>,
    marks: List<Replays.Mark>,
    review: Map<Int, Mark>,
    ink: Color,
    quiet: Color,
) {
    val n = maxOf(e.size, 1)
    val step = size.width / n
    val base = size.height
    drawLine(quiet, Offset(0f, base - 0.5f), Offset(size.width, base - 0.5f), 1.dp.toPx())
    // Played steps in ink, the rest in grey; a struck step a short tick.
    e.forEachIndexed { i, entry ->
        if (entry.seat == null) return@forEachIndexed
        val x = i * step + step / 2f
        val h = if (i in refused) base * 0.2f else base * 0.35f
        drawLine(if (i < at) ink else quiet, Offset(x, base), Offset(x, base - h), 1.dp.toPx())
    }
    marks.forEach { m ->
        val x = m.at * step
        when (m.kind) {
            Replays.Mark.TURN -> drawLine(ink, Offset(x, 0f), Offset(x, base), 2.dp.toPx())
            Replays.Mark.PHASE -> drawLine(quiet, Offset(x, base * 0.3f), Offset(x, base), 1.dp.toPx())
            Replays.Mark.NOTE -> drawRect(ink, Offset(x - 3.dp.toPx(), 0f), Size(6.dp.toPx(), 6.dp.toPx()))
        }
    }
    // The review's marks (F.1): a blunder a filled square, a mistake an open one, an inaccuracy a short bar, over its step.
    review.forEach { (i, m) ->
        val mx = i * step + step / 2f
        val r = 3.dp.toPx()
        when (m) {
            Mark.BLUNDER -> drawRect(ink, Offset(mx - r, 0f), Size(2 * r, 2 * r))
            Mark.MISTAKE -> drawRect(ink, Offset(mx - r, 0f), Size(2 * r, 2 * r), style = Stroke(1.dp.toPx()))
            Mark.INACCURACY -> drawLine(ink, Offset(mx, 0f), Offset(mx, 2 * r), 2.dp.toPx())
        }
    }
    // Where the replay stands.
    val x = at * step
    drawLine(ink, Offset(x, 0f), Offset(x, base), 3.dp.toPx())
}

/** A month's misplays per 100 decisions against [top]: an ink bar, its 95 % range a quiet line beside it, a quiet baseline. */
@Composable
internal fun MisplayBar(m: MisplayRate.Month, top: Double, modifier: Modifier) {
    val c = Nu.colors
    Box(
        modifier.drawBehind {
            val h = size.height
            fun y(v: Double) = (h - (v / top) * h).toFloat()
            val bw = size.width * 0.5f
            val x0 = (size.width - bw) / 2f
            drawRect(c.ink, Offset(x0, y(m.rate)), Size(bw, h - y(m.rate)))
            val cx = size.width / 2f
            val (lo, hi) = m.range
            drawLine(c.quiet, Offset(cx + bw / 2f + 4.dp.toPx(), y(lo)), Offset(cx + bw / 2f + 4.dp.toPx(), y(hi)), 1.dp.toPx())
            drawLine(c.quiet, Offset(0f, h), Offset(size.width, h), 1.dp.toPx())
        },
    )
}
