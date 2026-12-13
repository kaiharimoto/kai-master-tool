package com.kaiharimoto.neue.ai.reader

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.ai.report.book.Drawing
import com.kaiharimoto.mastertool.core.deck.DeckGroups
import com.kaiharimoto.mastertool.core.deck.DeckLenses
import com.kaiharimoto.mastertool.core.deck.Lens
import com.kaiharimoto.mastertool.core.deck.LensKeying
import com.kaiharimoto.mastertool.core.layout.BandLayout
import com.kaiharimoto.mastertool.core.layout.GroupPieces
import com.kaiharimoto.mastertool.core.layout.PieceLayout
import com.kaiharimoto.mastertool.core.model.Card
import com.kaiharimoto.mastertool.core.model.CardId
import com.kaiharimoto.mastertool.core.model.Deck
import com.kaiharimoto.mastertool.core.model.DeckSection
import com.kaiharimoto.neue.builder.BandCache
import com.kaiharimoto.neue.builder.Labels
import com.kaiharimoto.neue.builder.drawPieces
import com.kaiharimoto.neue.cards.CARD_RATIO
import com.kaiharimoto.neue.cards.GroupMarkers
import com.kaiharimoto.neue.kit.Label
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType

/** A read-only view of the live deck. The guide owns neither the list nor its fitted order. */
internal class FittedGuideDeck(
    private val deck: Deck,
    private val groups: DeckGroups,
    private val shown: BandLayout? = null,
    private val name: (CardId) -> String?,
) {
    class Grid(val section: DeckSection, val keys: LensKeying, val pieces: PieceLayout, val drawing: Drawing)

    // Use the builder's solver, including its fallback for an awkward fixed column count. Keep
    // the guide's measurements out of the builder's memory of the user's last arrangement.
    private val bands = BandCache()

    fun grids(width: Float): List<Grid> = DeckSection.entries.mapNotNull { section ->
        val ids = deck[section]
        if (ids.isEmpty()) return@mapNotNull null
        val keys = DeckLenses.key(Lens.ROLES, ids, { null }, groups)
        val grouped = keys.keyOfCell.any { it != null }
        val main = section == DeckSection.MAIN
        val phone = width < 480f
        val columns = if (phone) 6 else if (main) 10 else 15
        val fitted = if (main && grouped) shown?.takeIf { !phone || it.columns <= columns } ?: bands.layout(
            null, ids.map { it.value }, keys.keyOfCell, keys.keyOrder,
            pane = if (phone) 360f to 640f else 1600f to 900f,
            otherRows = listOf(deck.extra, deck.side).count { it.isNotEmpty() },
            gaps = 12f to 24f, setOrder = groups.fitted.map { it.value },
            separate = false, columns = columns.takeIf { phone },
        ) else null
        val pieces = fitted?.pieces() ?: GroupPieces.of(keys.keyOfCell, columns)
        // Leave a tab above each group and keep even the outside edges inside the column.
        val pad = if (grouped) 4f else 0f
        val gap = minOf(width / columns * 0.24f, width * 0.4f / pieces.spanX.coerceAtLeast(1))
        val w = (width - 2 * pad - gap * pieces.spanX) / pieces.columns
        val h = w / CARD_RATIO
        val top = if (grouped) 24f else 0f
        val height = top + pieces.rowCount * h + pieces.spanY * 24f + pad
        val drawing = Drawing(width, height, buildList {
            ids.forEachIndexed { i, id ->
                val card = name(id)
                val x = pad + pieces.col(i) * w + pieces.shiftX[i] * gap
                val y = top + pieces.row(i) * h + pieces.shiftY[i] * 24f
                add(Drawing.Card(card ?: "#${id.value}", x, y, w, h))
                if (card != null) add(Drawing.Tag("card:$card", x, y, w, h))
            }
        })
        Grid(section, keys, pieces, drawing)
    }
}

@Composable
internal fun FittedDeckView(deck: FittedGuideDeck, cards: (String) -> Card?, open: (String) -> Unit) {
    val ink = Nu.colors.ink
    val measurer = rememberTextMeasurer()
    val style = NuType.label(LocalNuFonts.current)
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val width = maxWidth.value
        val grids = remember(deck, width) { deck.grids(width) }
        Column(verticalArrangement = Arrangement.spacedBy(24.dp)) {
            for (grid in grids) {
                val cells = remember(grid) { grid.drawing.cards() }
                val keys = grid.keys
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
                        Label("${grid.section.displayName} Deck")
                        Label(cells.size.toString())
                    }
                    Box {
                        Canvas(Modifier.matchParentSize()) {
                            val scale = density
                            val w = cells.first().w * scale
                            drawPieces(
                                keys.keyOfCell, grid.pieces, { i -> Offset(cells[i].x * scale, cells[i].top * scale) },
                                w, cells.first().h * scale, w * 0.035f,
                                colorOf = { id -> keys.keyById(id)?.let { GroupMarkers.paint(it.paint, ink) } ?: ink },
                                alphaOf = { 1f },
                                labels = Labels(measurer, style, 18f * scale) { id -> keys.keyById(id)?.label.orEmpty() },
                            )
                        }
                        DrawingView(grid.drawing, 1f, cards, onTag = open)
                    }
                }
            }
        }
    }
}
