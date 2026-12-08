package com.kaiharimoto.neue.ai

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.text.Align
import com.kaiharimoto.mastertool.core.ai.text.Block
import com.kaiharimoto.mastertool.core.ai.text.ChatChart
import com.kaiharimoto.mastertool.core.ai.text.Inline
import com.kaiharimoto.mastertool.core.ai.text.TableFit
import com.kaiharimoto.mastertool.core.ai.text.TableLayout
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.kit.Words
import com.kaiharimoto.neue.kit.Working
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/**
 * The blocks a reply draws beyond words (1.0.46, kai: "I want the AI to draw tables and
 * charts"): a table laid out to the panel's width, a chart in ink (the family has no colour to spare — shades and hatching tell the
 * series apart), and a strip of card art for a list of cards.
 */

/**
 * A table, laid out to the room there is (1.0.65, `TableFit`): each column's width on one line and
 * its longest word are measured in the chat's own type; side by side when they fit, the wide columns
 * wrapped when that is enough, and a row at a time when even the longest words will not sit side by
 * side. Never scrolled out of sight. Numbers are set right.
 */
@Composable
internal fun TableBlock(block: Block.Table, styled: @Composable (List<Inline>) -> androidx.compose.ui.text.AnnotatedString) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val all = listOf(block.header) + block.rows
    val columns = all.maxOf { it.size }
    val plain = all.map { row -> row.map { cell -> cell.joinToString("") { text(it) } } }
    val numeric = (0 until columns).map { col ->
        block.rows.isNotEmpty() && plain.drop(1).all { r -> r.getOrNull(col)?.trim().orEmpty().let { it.isEmpty() || NUMBER.matches(it) } }
    }
    // NEUE-UI §6.14: the header as labels, the rows in text; no rules, no zebra.
    val headStyle = NuType.label(f)
    val bodyStyle = NuType.text(f)
    val measurer = rememberTextMeasurer()
    val density = androidx.compose.ui.platform.LocalDensity.current
    // One cell's padding each side; a little over for card names set in medium weight.
    val pad = with(density) { 16.dp.toPx() }
    // Each cell and word measured once (1.0.92): a table streaming in was measured whole at every
    // word, far more texts than the measurer's own small cache keeps.
    val measured = remember(measurer, headStyle, bodyStyle) { HashMap<Pair<Boolean, String>, Float>() }
    val (natural, minimum) = remember(plain, f) {
        fun width(t: String, style: TextStyle) = if (t.isBlank()) {
            0f
        } else {
            measured.getOrPut((style === headStyle) to t) { measurer.measure(t, style, maxLines = 1, softWrap = false).size.width * 1.04f }
        }
        val nat = (0 until columns).map { col -> plain.withIndex().maxOf { (r, row) -> width(row.getOrNull(col).orEmpty(), if (r == 0) headStyle else bodyStyle) } + pad }
        val min = (0 until columns).map { col ->
            plain.withIndex().maxOf { (r, row) -> row.getOrNull(col).orEmpty().split(' ').maxOfOrNull { w -> width(w, if (r == 0) headStyle else bodyStyle) } ?: 0f } + pad
        }
        nat to min
    }
    androidx.compose.foundation.layout.BoxWithConstraints(Modifier.fillMaxWidth()) {
        val full = maxWidth
        val room = with(density) { full.toPx() } - with(density) { 2.dp.toPx() }
        when (val fit = TableFit.fit(natural, minimum, room)) {
            is TableLayout.Widths -> Column(Modifier) {
                all.forEachIndexed { r, cells ->
                    Row(Modifier.padding(vertical = 6.dp)) {
                        (0 until columns).forEach { col ->
                            val align = when (block.align.getOrNull(col)) {
                                Align.RIGHT -> TextAlign.End
                                Align.CENTER -> TextAlign.Center
                                else -> if (numeric[col] && r > 0) TextAlign.End else TextAlign.Start
                            }
                            NuText(
                                styled(cells.getOrNull(col).orEmpty()),
                                Modifier.width(with(density) { fit.widths[col].toDp() }).padding(horizontal = 8.dp),
                                style = (if (r == 0) headStyle else bodyStyle).copy(textAlign = align),
                                color = c.ink,
                            )
                        }
                    }
                }
            }
            TableLayout.Stacked -> Column(Modifier.fillMaxWidth()) {
                // A row at a time: its first cell the title, each other one under its header.
                val label = minOf(full * 0.38f, 132.dp)
                block.rows.forEachIndexed { r, cells ->
                    Column(
                        Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 10.dp, vertical = 8.dp),
                        verticalArrangement = Arrangement.spacedBy(3.dp),
                    ) {
                        NuText(styled(cells.getOrNull(0).orEmpty()), style = NuType.textMedium(f), color = c.ink)
                        (1 until columns).forEach { col ->
                            val cell = cells.getOrNull(col).orEmpty()
                            // An if, never a return@ out of this composable lambda (NonLocalReturnTest).
                            if (cell.isNotEmpty()) {
                                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                    NuText(styled(block.header.getOrNull(col).orEmpty()), Modifier.width(label), style = headStyle, color = c.quiet)
                                    NuText(styled(cell), Modifier.weight(1f), style = bodyStyle, color = c.ink)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

private val NUMBER = Regex("^[−+-]?[\\d.,]+\\s*%?$|^[−+-]?[\\d.,]+\\s*(x|×|cards?|games?)$")

private fun text(i: Inline): String = when (i) {
    is Inline.Text -> i.text
    is Inline.Bold -> i.text
    is Inline.Italic -> i.text
    is Inline.Code -> i.text
    is Inline.Card -> i.name
}

/**
 * A chart Ai wrote, on the page's own paper: its title, its marks (`ChartMarks.kt`, named content) and the legend's names
 * in the kit's words. No colour: charts are content Ai writes, not the places the family lets colour in.
 */
@OptIn(ExperimentalLayoutApi::class)
@Composable
internal fun ChartBlock(chart: ChatChart.Chart) {
    Column(Modifier.fillMaxWidth().padding(12.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        if (chart.title.isNotBlank()) Words(chart.title, medium = true)
        val height: Dp = when (chart.type) {
            ChatChart.Type.HBAR -> (chart.labels.size * (14 + 8 * chart.series.size) + 8).coerceAtLeast(60).dp
            else -> 176.dp
        }
        ChartMarks(chart, Modifier.fillMaxWidth().height(height))
        if (chart.series.size > 1 || chart.series.first().name.isNotBlank()) {
            FlowRow(horizontalArrangement = Arrangement.spacedBy(12.dp), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                chart.series.forEachIndexed { i, s ->
                    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        ChartSwatch(i)
                        Words(s.name.ifBlank { "Series ${i + 1}" })
                    }
                }
            }
        }
    }
}

/** A chart or strip still being written: what it is doing, in words (NEUE-UI §6.15), not raw JSON. */
@Composable
internal fun PendingBlock(block: Block.Pending) {
    Working("${block.what}…")
}
