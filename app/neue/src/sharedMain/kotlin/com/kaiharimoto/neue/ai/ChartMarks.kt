package com.kaiharimoto.neue.ai

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.text.ChatChart
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuColors
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.ink12

/*
 * The marks of a chart Ai writes in a reply (```chart, `ChatChart`), named content (NEUE-UI §6.19, §12; the lead's ruling,
 * 2026-12-08). This file draws only these: the bars, the lines and their points, the fourth series' hatching, the value
 * rules across and the bars' baseline, the ticks' and labels' numbers, and the legend's swatches. The series run solid ink,
 * quiet outlined, ink12 outlined, then hatched; the rules are ink12. The chart's title and the legend's names are the reply's
 * words, in `ChatBlocks.kt`.
 */

/** A series' fill: solid ink, quiet, ink12, then none (hatched). */
private fun fills(c: NuColors): List<Color> = listOf(c.ink, c.quiet, c.ink12, Color.Transparent)

/** The chart's marks, sized by [modifier]; its numbers and labels in the kit's label (12 Medium, tabular figures). */
@Composable
internal fun ChartMarks(chart: ChatChart.Chart, modifier: Modifier) {
    val c = Nu.colors
    val measurer = rememberTextMeasurer()
    val words = NuType.label(LocalNuFonts.current)
    val fills = fills(c)
    Canvas(modifier) {
        val labelStyle = words.copy(color = c.ink)
        when (chart.type) {
            ChatChart.Type.HBAR -> horizontal(chart, fills, c.ink, c.ink12, labelStyle, measurer)
            else -> vertical(chart, fills, c.ink, c.ink12, labelStyle, measurer)
        }
    }
}

/** The legend's swatch for series [index], filled as its bars are. */
@Composable
internal fun ChartSwatch(index: Int) {
    val c = Nu.colors
    val fills = fills(c)
    Box(Modifier.size(10.dp).background(fills[index % fills.size]).border(1.dp, c.ink).drawBehind { if (index % fills.size == 3) hatch(Offset.Zero, size, c.ink) })
}

private fun DrawScope.hatch(at: Offset, size: Size, ink: Color) {
    val step = 5.dp.toPx()
    var x = -size.height
    while (x < size.width) {
        val x0 = (at.x + x).coerceAtLeast(at.x)
        val y0 = at.y + size.height - (x0 - (at.x + x))
        val x1 = (at.x + x + size.height).coerceAtMost(at.x + size.width)
        val y1 = at.y + size.height - (x1 - (at.x + x))
        drawLine(ink, Offset(x0, y0), Offset(x1, y1), 1.dp.toPx())
        x += step
    }
}

private fun DrawScope.bar(at: Offset, size: Size, fill: Color, ink: Color, index: Int) {
    if (size.width <= 0f || size.height <= 0f) return
    if (fill != Color.Transparent) drawRect(fill, at, size)
    if (index % 4 == 3) hatch(at, size, ink)
    if (index > 0) drawRect(ink, at, size, style = Stroke(1.dp.toPx()))
}

private fun DrawScope.vertical(
    chart: ChatChart.Chart,
    fills: List<Color>,
    ink: Color,
    grid: Color,
    label: TextStyle,
    measurer: TextMeasurer,
) {
    val ticks = ChatChart.ticks(chart.max)
    val top = ticks.last().takeIf { it > 0 } ?: 1.0
    val axisWidth = ticks.maxOf { measurer.measure(ChatChart.label(it, chart.unit), label).size.width } + 6.dp.toPx()
    val bottomRoom = 16.dp.toPx()
    val plotH = size.height - bottomRoom - 6.dp.toPx()
    val plotW = size.width - axisWidth
    fun y(v: Double) = 6.dp.toPx() + (plotH * (1 - v / top)).toFloat()
    ticks.forEach { t ->
        val yy = y(t)
        drawLine(grid, Offset(axisWidth, yy), Offset(size.width, yy), 1.dp.toPx())
        val tl = measurer.measure(ChatChart.label(t, chart.unit), label)
        drawText(tl, topLeft = Offset(axisWidth - tl.size.width - 6.dp.toPx(), yy - tl.size.height / 2f))
    }
    val n = chart.labels.size
    val slot = plotW / n
    chart.labels.forEachIndexed { i, name ->
        val tl = measurer.measure(name, label, maxLines = 1, constraints = Constraints(maxWidth = slot.toInt().coerceAtLeast(1)))
        drawText(tl, topLeft = Offset(axisWidth + slot * i + (slot - tl.size.width) / 2f, size.height - tl.size.height))
    }
    when (chart.type) {
        ChatChart.Type.LINE -> chart.series.forEachIndexed { s, series ->
            val path = Path()
            series.values.forEachIndexed { i, v ->
                val p = Offset(axisWidth + slot * i + slot / 2f, y(v))
                if (i == 0) path.moveTo(p.x, p.y) else path.lineTo(p.x, p.y)
            }
            val dash = when (s) {
                0 -> null
                1 -> PathEffect.dashPathEffect(floatArrayOf(8.dp.toPx(), 4.dp.toPx()))
                2 -> PathEffect.dashPathEffect(floatArrayOf(2.dp.toPx(), 3.dp.toPx()))
                else -> PathEffect.dashPathEffect(floatArrayOf(10.dp.toPx(), 3.dp.toPx(), 2.dp.toPx(), 3.dp.toPx()))
            }
            drawPath(path, ink, style = Stroke(2.dp.toPx(), pathEffect = dash))
            series.values.forEachIndexed { i, v ->
                val p = Offset(axisWidth + slot * i + slot / 2f, y(v))
                val d = 5.dp.toPx()
                drawRect(if (s == 0) ink else fills[1], Offset(p.x - d / 2, p.y - d / 2), Size(d, d))
            }
        }
        ChatChart.Type.STACKED -> chart.labels.indices.forEach { i ->
            var base = 0.0
            val w = slot * 0.6f
            chart.series.forEachIndexed { s, series ->
                val v = series.values[i].coerceAtLeast(0.0)
                val y0 = y(base + v)
                bar(Offset(axisWidth + slot * i + (slot - w) / 2f, y0), Size(w, y(base) - y0), fills[s % fills.size], ink, s)
                base += v
            }
        }
        else -> {
            val groupW = slot * 0.72f
            val w = groupW / chart.series.size
            chart.series.forEachIndexed { s, series ->
                series.values.forEachIndexed { i, v ->
                    val x = axisWidth + slot * i + (slot - groupW) / 2f + w * s
                    val y0 = y(maxOf(v, 0.0))
                    val y1 = y(minOf(v, 0.0).coerceAtLeast(0.0))
                    bar(Offset(x + 1f, y0), Size(w - 2f, y1 - y0), fills[s % fills.size], ink, s)
                    if (chart.series.size == 1 && n <= 12) {
                        val tl = measurer.measure(ChatChart.label(v, chart.unit), label)
                        drawText(tl, topLeft = Offset(x + (w - tl.size.width) / 2f, y0 - tl.size.height - 2.dp.toPx()))
                    }
                }
            }
        }
    }
}

private fun DrawScope.horizontal(
    chart: ChatChart.Chart,
    fills: List<Color>,
    ink: Color,
    grid: Color,
    label: TextStyle,
    measurer: TextMeasurer,
) {
    val top = chart.max.takeIf { it > 0 } ?: 1.0
    val labelW = (chart.labels.maxOf { measurer.measure(it, label, maxLines = 1).size.width } + 8.dp.toPx())
        .coerceAtMost(size.width * 0.4f)
    val valueRoom = 44.dp.toPx()
    val plotW = size.width - labelW - valueRoom
    val rowH = size.height / chart.labels.size
    chart.labels.forEachIndexed { i, name ->
        val y = rowH * i
        val tl = measurer.measure(name, label, maxLines = 1, constraints = Constraints(maxWidth = (labelW - 8.dp.toPx()).toInt().coerceAtLeast(1)))
        drawText(tl, topLeft = Offset(0f, y + (rowH - tl.size.height) / 2f))
        val barH = (rowH - 6.dp.toPx()) / chart.series.size
        chart.series.forEachIndexed { s, series ->
            val v = series.values[i]
            val w = (plotW * (v.coerceAtLeast(0.0) / top)).toFloat()
            val by = y + 3.dp.toPx() + barH * s
            bar(Offset(labelW, by), Size(w, barH - 1f), fills[s % fills.size], ink, s)
            val vl = measurer.measure(ChatChart.label(v, chart.unit), label)
            drawText(vl, topLeft = Offset(labelW + w + 4.dp.toPx(), by + (barH - vl.size.height) / 2f))
        }
    }
    drawLine(grid, Offset(labelW, 0f), Offset(labelW, size.height), 1.dp.toPx())
}
