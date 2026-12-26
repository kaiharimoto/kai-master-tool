package com.kaiharimoto.neue.cards

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import com.kaiharimoto.mastertool.core.board.CardPosition
import com.kaiharimoto.mastertool.core.duel.text.PositionGlyphs
import com.kaiharimoto.neue.kit.NuText
import com.kaiharimoto.neue.theme.LocalNuFonts
import com.kaiharimoto.neue.theme.Nu
import com.kaiharimoto.neue.theme.NuType
import com.kaiharimoto.neue.theme.ink06
import com.kaiharimoto.neue.theme.ink12
import com.kaiharimoto.neue.theme.widthOf
import kotlin.math.floor

/*
 * The marks on a card the duel's table draws (NEUE-UI §12, `22-play-marks`): they stay, redrawn to sit quietly in the
 * Neue type. A mark on a card is the card's, drawn here beside its face and its selected line, never in chrome. Two more
 * live here by the lead's ruling (2026-12-08): a card position's line drawing, and an empty zone's outline on a board Ai
 * draws in a reply.
 */

/**
 * The selected card's line (§12): one 2 dp ink line, 4 dp outside its edge, no paper ring — the line [NeueCard] draws for a
 * face, for what has no face of its own (a card's back, a token).
 */
@Composable
fun Modifier.selectedLine(selected: Boolean): Modifier {
    if (!selected) return this
    val ink = Nu.colors.ink
    return drawWithContent {
        drawContent()
        val line = 2.dp.toPx()
        val out = 4.dp.toPx() + line / 2
        drawRect(ink, topLeft = Offset(-out, -out), size = Size(size.width + 2 * out, size.height + 2 * out), style = Stroke(line))
    }
}

/**
 * A monster's numbers on its plate: [atk] and [def], and whether the second battles ([defense]). [alone]: the number that
 * battles by itself, where both do not fit whole; [text]: in Text Medium, else in Label ([plateRow]).
 */
data class PlateNumbers(val atk: String, val def: String?, val defense: Boolean, val alone: Boolean = false, val text: Boolean = true) {
    /** The number that battles: ATK in Attack Position, DEF in Defense. */
    val battles: String get() = if (defense && def != null) def else atk

    /** Both, as they stand on the plate. */
    val both: String get() = atk + (def?.let { " / $it" } ?: "")

    /** Both in words, for a screen reader, whatever the plate has room for. */
    val said: String get() = "$atk ATK" + (def?.let { ", $it DEF" } ?: "")
}

/**
 * How the monsters of one row show their numbers, each on a plate as many dp wide as it is paired with (B1065): both where
 * both fit whole in Label, the smallest words there are, else the one that battles alone; and all of the row in one size, so
 * its plates are of one height and on one line: Text where every one of them fits with a little room either side, else Label.
 */
@Composable
fun plateRow(row: List<Pair<PlateNumbers, Float>>): List<PlateNumbers> {
    val f = LocalNuFonts.current
    val shown = row.map { (n, width) -> n.copy(alone = n.def != null && NuType.widthOf(n.both, NuType.label(f)).value > width) to width }
    val fits = shown.map { (n, width) -> NuType.widthOf(if (n.alone) n.battles else n.both, NuType.textMedium(f)).value <= width - 8f }
    return shown.map { (n, _) -> n.copy(text = fits.all { it }) }
}

/**
 * A monster's ATK / DEF on the card's foot (§12: "the ATK/DEF plate in Text Medium on the card's foot"): an ink plate inside
 * the card's frame, paper numerals in Text Medium, or in Label where a card of its row is too narrow for Text. The number that
 * battles (ATK in Attack Position, DEF in Defense) in paper, the other at the quiet token's strength; where both do not fit,
 * the one that battles alone, and a screen reader is told both.
 *
 * It stands on the card's own printed numbers and inside its frame (1.0.87, kai: the old readout "cuts the bottom of the card
 * off and blends in with the background"; then, of a plate the card's full width, "it feels like the card is being cut off").
 */
@Composable
fun StatPlate(numbers: PlateNumbers, modifier: Modifier = Modifier) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    val style = if (numbers.text) NuType.textMedium(f) else NuType.label(f)
    val quiet = c.paper.copy(alpha = QUIET_ON_INK)
    val (atk, def, defense) = numbers
    Row(
        modifier.fillMaxWidth().background(c.ink)
            .then(if (numbers.alone) Modifier.clearAndSetSemantics { contentDescription = numbers.said } else Modifier)
            .padding(vertical = 1.dp),
        horizontalArrangement = Arrangement.Center,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        if (numbers.alone) {
            NuText(numbers.battles, style = style, color = c.paper, maxLines = 1)
        } else {
            NuText(atk, style = style, color = if (defense && def != null) quiet else c.paper, maxLines = 1)
            if (def != null) {
                NuText(" / ", style = style, color = quiet, maxLines = 1)
                NuText(def, style = style, color = if (defense) c.paper else quiet, maxLines = 1)
            }
        }
    }
}

/** "Set" on a card face-down that its controller may read: Label, paper on ink, in the card's corner. */
@Composable
fun SetTag(modifier: Modifier = Modifier) {
    val c = Nu.colors
    Box(modifier.background(c.ink).padding(horizontal = 4.dp)) {
        NuText("Set", style = NuType.label(LocalNuFonts.current), color = c.paper, maxLines = 1)
    }
}

/**
 * A count on a card (its counters, its materials): a figure in Label in the card's corner. [outline] (the materials) is ink on
 * paper with an ink edge, the counters paper on ink, so the two never read as one.
 */
@Composable
fun CountMark(text: String, modifier: Modifier = Modifier, outline: Boolean = false) {
    val c = Nu.colors
    Box(
        modifier
            .background(if (outline) c.paper else c.ink)
            .then(if (outline) Modifier.border(1.dp, c.ink) else Modifier)
            .sizeIn(minWidth = 16.dp, minHeight = 16.dp)
            .padding(horizontal = 3.dp),
        contentAlignment = Alignment.Center,
    ) {
        NuText(text, style = NuType.label(LocalNuFonts.current), color = if (outline) c.ink else c.paper, maxLines = 1)
    }
}

/**
 * A token with no picture: its face is paper with an ink edge, "Token" in Label quiet and its name in Text — in Label on a
 * card smaller than a pick's thumbnail is wide, where Text breaks a word in two.
 */
@Composable
fun TokenFace(name: String, modifier: Modifier, token: Boolean = true) {
    val c = Nu.colors
    val f = LocalNuFonts.current
    BoxWithConstraints(modifier.background(c.paper).border(1.dp, c.ink).padding(4.dp), contentAlignment = Alignment.Center) {
        val small = maxWidth < SMALL_FACE
        Column(horizontalAlignment = Alignment.CenterHorizontally) {
            if (token && !small) NuText("Token", style = NuType.label(f), color = c.quiet, maxLines = 1)
            NuText(name, style = if (small) NuType.label(f) else NuType.text(f), color = c.ink, maxLines = if (small) 4 else 3, align = TextAlign.Center)
        }
    }
}

/** A face narrower than this sets its name in Label. */
private val SMALL_FACE = 72.dp

/** The number that does not battle, on the ink plate: paper at the quiet token's strength. */
private const val QUIET_ON_INK = 0.6f

/**
 * A card position as a small line drawing (D.md §5¾.9, kai: "small visual graphics"): Attack stands up, Defense and Set lie
 * across; the hollow window is face-up, the solid fill the back. One `Canvas` of rectangles on whole pixels
 * ([PositionGlyphs.pixels]), no image assets, no colour — ink, or paper on an inverted chip. A glyph never stands alone:
 * its word goes beside it.
 */
@Composable
fun PositionGlyph(pos: CardPosition, size: Dp = 20.dp, color: Color = Nu.colors.ink, modifier: Modifier = Modifier) {
    Canvas(modifier.size(size)) {
        val px = floor(this.size.minDimension)
        PositionGlyphs.pixels(pos, px).forEach { m -> drawRect(color, Offset(m.l, m.t), Size(m.w, m.h)) }
    }
}

/**
 * A card's place left empty on a board Ai draws in a reply (`CardLayouts.kt`, ```board): the card's size outlined in ink12,
 * or in ink06 for the Field Zone, so an empty board still shows its shape and a card on it stands out.
 */
@Composable
fun EmptyZone(width: Dp, height: Dp, field: Boolean = false) {
    val c = Nu.colors
    Box(Modifier.width(width).height(height).border(1.dp, if (field) c.ink06 else c.ink12))
}
