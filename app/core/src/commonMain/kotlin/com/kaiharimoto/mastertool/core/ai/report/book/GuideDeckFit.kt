package com.kaiharimoto.mastertool.core.ai.report.book

import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckLenses
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.layout.BandLayout
import com.kaiharimoto.mastertool.core.layout.GroupBands
import com.kaiharimoto.mastertool.core.layout.GroupPieces
import com.kaiharimoto.mastertool.core.layout.GroupRows
import com.kaiharimoto.mastertool.core.model.CardId
import kotlin.math.pow
import kotlin.math.roundToInt

/** Transient builder state for this export. Never inferred from guide roles or stored on the book. */
data class GuideDeckFit(
    val groups: DeckGroups,
    val ids: Map<String, Int>,
    val palette: Map<Int, Int>,
    val shown: BandLayout? = null,
    val shownIds: List<Int> = emptyList(),
) {
    /** A single drawing scales down with its container. Keep every print as a real card link. */
    internal fun html(names: List<String>, main: Boolean, otherRows: Int, art: GuideCardArt): String? {
        if (names.isEmpty() || groups.isEmpty) return null
        val codes = names.map { ids[it] ?: return null }
        val keys = DeckLenses.key(Lens.ROLES, codes.map(::CardId), { null }, groups)
        if (keys.isEmpty) return null
        val cells = keys.keyOfCell
        val pane = 1600f to 900f
        val order = groups.fitted.map { it.value }
        val bands = if (!main) null else shown?.takeIf { shownIds == codes && it.row.size == codes.size }
            ?: GroupBands.layout(codes, cells, keys.keyOrder, pane, otherRows, gapX = 12f, gapY = 24f, setOrder = order)
            ?: GroupRows.layout(codes, cells, keys.keyOrder, pane, otherRows, gapY = 24f, setOrder = order)
        val pieces = bands?.pieces() ?: GroupPieces.of(cells, if (main) guideOverviewColumns(codes.size) else 15)
        val width = 560f
        val pad = 3f
        val gap = 7f
        val bandGap = 26f
        val w = (width - 2 * pad - gap * pieces.spanX) / pieces.columns
        if (w <= 0f) return null
        val h = w * 76f / 52f
        val height = 20f + h * pieces.rowCount + pieces.spanY * bandGap + pad
        val frame = w * .035f
        fun x(i: Int) = pad + pieces.col(i) * w + pieces.shiftX[i] * gap
        fun y(i: Int) = 20f + pieces.row(i) * h + pieces.shiftY[i] * bandGap
        fun pct(v: Float, total: Float) = ((v * 1000000f / total).roundToInt() / 10000.0).toString() + "%"
        fun box(left: Float, top: Float, wide: Float, tall: Float) =
            "left:${pct(left, width)};top:${pct(top, height)};width:${pct(wide, width)};height:${pct(tall, height)}"
        fun color(key: String) = palette[groups.byId(key)?.color] ?: 0x222222
        fun hex(rgb: Int) = "#" + (rgb and 0xffffff).toString(16).padStart(6, '0')
        return buildString {
            append("<span class=\"cg-fit-zone\" style=\"aspect-ratio:$width/$height\">")
            // As in drawPieces, paint only the outside of each piece, behind the prints.
            for (i in names.indices) {
                val key = cells[i] ?: continue
                val edges = pieces.outerSides(i)
                if (edges.none { it }) continue
                val left = if (edges[0]) frame else 0f
                val top = if (edges[1]) frame else 0f
                val bounds = box(x(i) - left, y(i) - top, w + left + (if (edges[2]) frame else 0f),
                    h + top + (if (edges[3]) frame else 0f))
                append("<span class=\"cg-fit-edge\" aria-hidden=\"true\" style=\"$bounds;background:${hex(color(key))}\"></span>")
            }
            for (key in cells.filterNotNull().distinct()) {
                val group = keys.keyById(key) ?: continue
                val name = group.label
                val edge = pieces.labelEdge(cells, key, (name.length * 6f + 14f) / w) ?: continue
                val rgb = color(key)
                // One card leaves room for the builder's short mark. Retain the full accessible name.
                val tab = if (edge.cells == 1 && name.length > 3) group.mark.ifBlank { name } else name
                val bounds = box(x(edge.first) - frame, y(edge.first) - 18f, edge.cells * w + 2 * frame, 18f)
                append("<span class=\"cg-fit-tab\" role=\"img\" aria-label=\"${BookHtml.attr(name)}\" ")
                append("title=\"${BookHtml.attr(name)}\" style=\"$bounds;color:${ink(rgb)}\">")
                append("<span style=\"background:${hex(rgb)}\">${BookHtml.esc(tab)}</span></span>")
            }
            for (i in names.indices.sortedWith(compareBy({ y(it) }, { x(it) }))) {
                append("<span class=\"cg-fit-cell\" style=\"${box(x(i), y(i), w, h)}\">")
                append(art.strip(listOf(names[i]), keepMissing = true))
                append("</span>")
            }
            append("</span>")
        }
    }

    /** Match the builder's Color.luminance() threshold in sRGB. */
    private fun ink(rgb: Int): String {
        fun channel(shift: Int): Double {
            val v = (rgb shr shift and 255) / 255.0
            return if (v <= .04045) v / 12.92 else ((v + .055) / 1.055).pow(2.4)
        }
        return if (.2126 * channel(16) + .7152 * channel(8) + .0722 * channel(0) > .5) "#000" else "#fff"
    }
}
